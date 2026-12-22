import type {
  BackendApi,
  ClientManifest,
  LauncherConfig,
  NewsItem,
  ServerInfo,
  Session,
} from '@aura/shared';

interface AuthResponse {
  accessToken: string;
  refreshToken: string;
  /** Lifetime of the access token in seconds. */
  expiresIn: number;
  profile: Session['profile'];
  yggdrasilRoot: string | null;
}

export class BackendError extends Error {
  constructor(
    message: string,
    public readonly status: number,
  ) {
    super(message);
    this.name = 'BackendError';
  }
}

/**
 * HTTP client for the AuraCraft backend. The contract lives in the repository
 * (see README): auth, server info, news, client manifest and launcher config.
 */
export class HttpBackendApi implements BackendApi {
  readonly mode = 'http' as const;
  private readonly baseUrl: string;

  constructor(
    baseUrl: string,
    private readonly fetchImpl: typeof fetch = fetch,
  ) {
    this.baseUrl = baseUrl.replace(/\/+$/, '');
  }

  private async request<T>(path: string, init: RequestInit = {}, token?: string): Promise<T> {
    const headers = new Headers(init.headers);
    headers.set('accept', 'application/json');
    if (init.body) headers.set('content-type', 'application/json');
    if (token) headers.set('authorization', `Bearer ${token}`);

    let response: Response;
    try {
      response = await this.fetchImpl(`${this.baseUrl}${path}`, {
        ...init,
        headers,
        signal: init.signal ?? AbortSignal.timeout(15_000),
      });
    } catch {
      throw new BackendError('Сервер авторизации недоступен. Проверьте подключение и адрес API в настройках.', 0);
    }

    if (!response.ok) {
      let message = `Ошибка API (HTTP ${response.status})`;
      try {
        const body = (await response.json()) as { message?: string; error?: string };
        message = body.message || body.error || message;
      } catch {
        // non-JSON error body
      }
      throw new BackendError(message, response.status);
    }
    if (response.status === 204) return undefined as T;
    return (await response.json()) as T;
  }

  private toSession(raw: AuthResponse): Session {
    if (!raw?.accessToken || !raw.refreshToken || !raw.profile?.uuid || !raw.profile?.name) {
      throw new BackendError('Некорректный ответ сервера авторизации', 500);
    }
    const lifetime = Number.isFinite(raw.expiresIn) ? raw.expiresIn : 3600;
    return {
      accessToken: raw.accessToken,
      refreshToken: raw.refreshToken,
      expiresAt: Date.now() + lifetime * 1000,
      profile: { uuid: raw.profile.uuid, name: raw.profile.name, skinUrl: raw.profile.skinUrl },
      yggdrasilRoot: raw.yggdrasilRoot ?? null,
    };
  }

  async login(login: string, password: string): Promise<Session> {
    const raw = await this.request<AuthResponse>('/v1/auth/login', {
      method: 'POST',
      body: JSON.stringify({ login, password }),
    });
    return this.toSession(raw);
  }

  async refresh(refreshToken: string): Promise<Session> {
    const raw = await this.request<AuthResponse>('/v1/auth/refresh', {
      method: 'POST',
      body: JSON.stringify({ refreshToken }),
    });
    return this.toSession(raw);
  }

  async logout(accessToken: string): Promise<void> {
    try {
      await this.request<void>('/v1/auth/logout', { method: 'POST' }, accessToken);
    } catch {
      // Logout is best-effort: the local session is cleared regardless.
    }
  }

  getServer(): Promise<ServerInfo> {
    return this.request<ServerInfo>('/v1/server');
  }

  getNews(): Promise<NewsItem[]> {
    return this.request<NewsItem[]>('/v1/news');
  }

  getClientManifest(accessToken: string): Promise<ClientManifest> {
    return this.request<ClientManifest>('/v1/client/manifest', {}, accessToken);
  }

  getLauncherConfig(): Promise<LauncherConfig> {
    return this.request<LauncherConfig>('/v1/launcher/config');
  }
}
