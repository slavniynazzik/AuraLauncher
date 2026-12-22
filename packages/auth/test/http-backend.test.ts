import { describe, expect, it } from 'vitest';
import { BackendError, HttpBackendApi } from '../src/index';

interface Call {
  url: string;
  method: string;
  headers: Headers;
  body: unknown;
}

function makeFetch(handler: (call: Call) => Response | Promise<Response>): { fetchImpl: typeof fetch; calls: Call[] } {
  const calls: Call[] = [];
  const fetchImpl = (async (input: string | URL | Request, init?: RequestInit) => {
    const call: Call = {
      url: String(input),
      method: init?.method ?? 'GET',
      headers: new Headers(init?.headers),
      body: typeof init?.body === 'string' ? JSON.parse(init.body) : undefined,
    };
    calls.push(call);
    return handler(call);
  }) as typeof fetch;
  return { fetchImpl, calls };
}

const json = (body: unknown, status = 200) =>
  new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } });

describe('HttpBackendApi', () => {
  it('logs in, refreshes and maps the auth response to a Session', async () => {
    const { fetchImpl, calls } = makeFetch((call) => {
      if (call.url.endsWith('/v1/auth/login') || call.url.endsWith('/v1/auth/refresh')) {
        return json({
          accessToken: 'access-1',
          refreshToken: 'refresh-1',
          expiresIn: 3600,
          profile: { uuid: 'u-1', name: 'Steve', skinUrl: 'https://x/skin.png' },
          yggdrasilRoot: null,
        });
      }
      return json({ message: 'not found' }, 404);
    });
    const api = new HttpBackendApi('https://api.example///', fetchImpl);
    expect(api.mode).toBe('http');

    const before = Date.now();
    const session = await api.login('Steve', 'secret');
    expect(session.accessToken).toBe('access-1');
    expect(session.refreshToken).toBe('refresh-1');
    expect(session.profile).toEqual({ uuid: 'u-1', name: 'Steve', skinUrl: 'https://x/skin.png' });
    expect(session.expiresAt).toBeGreaterThanOrEqual(before + 3600 * 1000);
    expect(session.yggdrasilRoot).toBeNull();

    expect(calls[0]).toMatchObject({
      url: 'https://api.example/v1/auth/login',
      method: 'POST',
      body: { login: 'Steve', password: 'secret' },
    });
    expect(calls[0]!.headers.get('content-type')).toBe('application/json');

    const refreshed = await api.refresh('refresh-1');
    expect(refreshed.accessToken).toBe('access-1');
    expect(calls[1]).toMatchObject({ url: 'https://api.example/v1/auth/refresh', body: { refreshToken: 'refresh-1' } });
  });

  it('defaults expiresIn to an hour and tolerates a missing yggdrasilRoot', async () => {
    const { fetchImpl } = makeFetch(() =>
      json({ accessToken: 'a', refreshToken: 'r', profile: { uuid: 'u', name: 'n' } }),
    );
    const api = new HttpBackendApi('https://api.example', fetchImpl);
    const before = Date.now();
    const session = await api.login('Steve', 'secret');
    expect(session.expiresAt).toBeGreaterThanOrEqual(before + 3600 * 1000);
    expect(session.yggdrasilRoot).toBeNull();
  });

  it('rejects malformed auth responses', async () => {
    const { fetchImpl } = makeFetch(() => json({ accessToken: 'a' }));
    const api = new HttpBackendApi('https://api.example', fetchImpl);
    await expect(api.login('Steve', 'secret')).rejects.toMatchObject({
      name: 'BackendError',
      message: expect.stringMatching(/Некорректный ответ/),
    });
  });

  it('surfaces JSON error messages and falls back for plain-text errors', async () => {
    let mode: 'json' | 'text' = 'json';
    const { fetchImpl } = makeFetch(() =>
      mode === 'json' ? json({ message: 'Неверный пароль' }, 401) : new Response('oops', { status: 502 }),
    );
    const api = new HttpBackendApi('https://api.example', fetchImpl);

    await expect(api.login('Steve', 'wrong')).rejects.toMatchObject({ message: 'Неверный пароль', status: 401 });
    mode = 'text';
    await expect(api.getServer()).rejects.toMatchObject({ message: 'Ошибка API (HTTP 502)', status: 502 });
  });

  it('reports a friendly error when the network is unreachable', async () => {
    const fetchImpl = (async () => {
      throw new TypeError('fetch failed');
    }) as typeof fetch;
    const api = new HttpBackendApi('https://api.example', fetchImpl);
    const error = await api.getServer().catch((e: unknown) => e);
    expect(error).toBeInstanceOf(BackendError);
    expect((error as BackendError).status).toBe(0);
    expect((error as Error).message).toMatch(/недоступен/);
  });

  it('sends the bearer token for manifest and auth-scoped calls; logout is best-effort', async () => {
    let logoutStatus = 200;
    const { fetchImpl, calls } = makeFetch((call) => {
      if (call.url.endsWith('/v1/auth/logout')) {
        return logoutStatus === 200 ? new Response(null, { status: 204 }) : new Response('no', { status: 500 });
      }
      if (call.url.endsWith('/v1/client/manifest')) return json({ version: '1.21.11', files: [] });
      if (call.url.endsWith('/v1/server')) {
        return json({ name: 'AuraCraft', tagline: '', description: '', host: 'h', port: 1, version: '1.21.11', online: 1, maxOnline: 2, tags: [], players: [] });
      }
      if (call.url.endsWith('/v1/news')) return json([]);
      if (call.url.endsWith('/v1/launcher/config')) return json({ version: '1.21.11', javaMajor: 21, memoryMb: 4096 });
      return json({}, 404);
    });
    const api = new HttpBackendApi('https://api.example', fetchImpl);

    await expect(api.getClientManifest('tok-123')).resolves.toEqual({ version: '1.21.11', files: [] });
    expect(calls[0]!.headers.get('authorization')).toBe('Bearer tok-123');
    expect(calls[0]!.headers.get('accept')).toBe('application/json');

    await expect(api.getServer()).resolves.toMatchObject({ name: 'AuraCraft' });
    await expect(api.getNews()).resolves.toEqual([]);
    await expect(api.getLauncherConfig()).resolves.toMatchObject({ javaMajor: 21 });
    expect(calls[1]!.headers.get('authorization')).toBeNull();

    await expect(api.logout('tok-123')).resolves.toBeUndefined();
    expect(calls.at(-1)).toMatchObject({ url: 'https://api.example/v1/auth/logout', method: 'POST' });
    expect(calls.at(-1)!.headers.get('authorization')).toBe('Bearer tok-123');

    logoutStatus = 500;
    await expect(api.logout('tok-123')).resolves.toBeUndefined();
  });
});
