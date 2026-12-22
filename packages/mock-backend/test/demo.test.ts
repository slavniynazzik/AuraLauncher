import { describe, expect, it } from 'vitest';
import { DemoBackend } from '../src/index';

describe('DemoBackend', () => {
  const backend = new DemoBackend();

  it('issues a session that can be refreshed after a restart', async () => {
    const session = await backend.login('  aura_player', 'secret');
    expect(session.profile.name).toBe('Aura_player');
    expect(session.profile.uuid).toMatch(/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-a[0-9a-f]{3}-[0-9a-f]{12}$/);
    expect(session.yggdrasilRoot).toBeNull();
    expect(session.expiresAt).toBeGreaterThan(Date.now());

    const refreshed = await backend.refresh(session.refreshToken);
    expect(refreshed.profile).toEqual(session.profile);
    expect(refreshed.accessToken).not.toBe(session.accessToken);
    expect(refreshed.refreshToken).not.toBe(session.refreshToken);
  });

  it('is deterministic for the same login (case-insensitive uuid)', async () => {
    const a = await backend.login('Steve', 'secret');
    const b = await backend.login('steve', 'secret');
    expect(a.profile.uuid).toBe(b.profile.uuid);
  });

  it('rejects bad credentials and broken refresh tokens', async () => {
    await expect(backend.login('a', 'secret')).rejects.toThrow(/Логин/);
    await expect(backend.login('Steve', '123')).rejects.toThrow(/Пароль/);
    await expect(backend.refresh('garbage')).rejects.toThrow(/Сессия истекла/);
    await expect(backend.refresh('demo.%%%.uuid')).rejects.toThrow(/Сессия истекла/);
  });

  it('serves server, news and config data', async () => {
    const server = await backend.getServer();
    expect(server.name).toBe('AuraCraft');
    expect(server.version).toBe('1.21.11');
    expect(server.host).toBe('play.aura-craft.example');
    expect(server.port).toBe(25565);
    expect(server.players.length).toBeGreaterThanOrEqual(5);
    // Returned objects are copies.
    server.players[0]!.name = 'Mutated';
    expect((await backend.getServer()).players[0]!.name).not.toBe('Mutated');

    const news = await backend.getNews();
    expect(news.length).toBe(4);
    for (const item of news) {
      expect(item.accent).toHaveLength(2);
      expect(item.body.length).toBeGreaterThan(20);
    }

    expect(await backend.getLauncherConfig()).toEqual({ version: '1.21.11', javaMajor: 21, memoryMb: 4096 });
    expect(await backend.getClientManifest('token')).toEqual({ version: '1.21.11', files: [] });
    await expect(backend.getClientManifest('')).rejects.toThrow(/авторизация/);
  });
});
