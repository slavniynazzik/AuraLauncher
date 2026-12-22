import { z } from 'zod';

export const APP_NAME = 'AuraLauncher';
/** Kept in sync with the root package.json; used for UI and the launcher_version JVM property. */
export const APP_VERSION = '0.1.0';
export const DEFAULT_SERVER_VERSION = '1.21.11';
export const MIN_MEMORY_MB = 1024;
export const MAX_MEMORY_MB = 16384;
export const DEFAULT_MEMORY_MB = 4096;

/* ------------------------------------------------------------------ */
/* Domain models                                                       */
/* ------------------------------------------------------------------ */

export interface Profile {
  uuid: string;
  name: string;
  skinUrl?: string;
}

export interface Session {
  accessToken: string;
  refreshToken: string;
  /** Unix epoch, ms */
  expiresAt: number;
  profile: Profile;
  /** Yggdrasil API root for authlib-injector. Empty/null means "launch without the agent" (demo). */
  yggdrasilRoot: string | null;
}

export interface PlayerInfo {
  name: string;
  role: string;
  hours: number;
  hue: number;
  online: boolean;
}

export interface ServerInfo {
  name: string;
  tagline: string;
  description: string;
  host: string;
  port: number;
  version: string;
  online: number;
  maxOnline: number;
  players: PlayerInfo[];
  tags: string[];
}

export interface NewsItem {
  id: string;
  title: string;
  excerpt: string;
  body: string;
  tag: string;
  date: string;
  accent: [string, string];
  icon: 'star' | 'sword' | 'crown' | 'spark' | 'leaf';
}

export interface ClientFile {
  /** Relative path inside the game directory. Validated to stay inside it. */
  path: string;
  url: string;
  sha1: string;
  size: number;
}

export interface ClientManifest {
  version: string;
  files: ClientFile[];
}

export interface LauncherConfig {
  version: string;
  javaMajor: number;
  memoryMb: number;
}

export interface Settings {
  memoryMb: number;
  /** Empty string = built-in demo backend. */
  apiBaseUrl: string;
  /** Optional override for the Java executable. */
  javaPath: string;
  minimizeOnLaunch: boolean;
}

export interface Stats {
  totalSeconds: number;
  sessions: number;
  /** ISO date (YYYY-MM-DD) -> seconds played that day. */
  daily: Record<string, number>;
}

export type BackendMode = 'demo' | 'http';

export interface BackendApi {
  readonly mode: BackendMode;
  login(login: string, password: string): Promise<Session>;
  refresh(refreshToken: string): Promise<Session>;
  logout(accessToken: string): Promise<void>;
  getServer(): Promise<ServerInfo>;
  getNews(): Promise<NewsItem[]>;
  getClientManifest(accessToken: string): Promise<ClientManifest>;
  getLauncherConfig(): Promise<LauncherConfig>;
}

/* ------------------------------------------------------------------ */
/* Launch state                                                        */
/* ------------------------------------------------------------------ */

export type LaunchStatus =
  | 'idle'
  | 'preparing'
  | 'downloading'
  | 'launching'
  | 'running'
  | 'stopping'
  | 'error';

export interface LaunchProgress {
  label: string;
  current: number;
  total: number;
}

export interface LaunchState {
  status: LaunchStatus;
  message: string;
  progress: LaunchProgress | null;
  error: string | null;
  startedAt: number | null;
  /** Unix epoch (ms) when the game process actually started; null unless running. */
  runningSince: number | null;
  /** Server address for quick play, shown while running. */
  address: string | null;
}

export interface LogLine {
  ts: number;
  stream: 'stdout' | 'stderr' | 'system';
  line: string;
}

export interface BootstrapData {
  profile: Profile | null;
  mode: BackendMode;
  server: ServerInfo | null;
  news: NewsItem[];
  config: LauncherConfig;
  settings: Settings;
  stats: Stats;
  launch: LaunchState;
  logs: LogLine[];
  appVersion: string;
  dataDir: string;
  cacheDir: string;
}

/* ------------------------------------------------------------------ */
/* Validation schemas (IPC boundary)                                   */
/* ------------------------------------------------------------------ */

export const loginSchema = z.object({
  login: z.string().trim().min(2, 'Логин слишком короткий').max(32, 'Логин слишком длинный'),
  password: z.string().min(4, 'Пароль должен быть не короче 4 символов').max(128),
});

export const settingsPatchSchema = z
  .object({
    memoryMb: z.number().int().min(MIN_MEMORY_MB).max(MAX_MEMORY_MB),
    apiBaseUrl: z.union([z.literal(''), z.url().refine((v) => /^https?:\/\//.test(v), 'Только http(s)')]),
    javaPath: z.string().max(512),
    minimizeOnLaunch: z.boolean(),
  })
  .partial()
  .strict();

export type LoginInput = z.infer<typeof loginSchema>;
export type SettingsPatch = z.infer<typeof settingsPatchSchema>;

/* ------------------------------------------------------------------ */
/* IPC channels                                                        */
/* ------------------------------------------------------------------ */

export const CHANNELS = {
  bootstrap: 'app:bootstrap',
  login: 'auth:login',
  logout: 'auth:logout',
  refreshSession: 'auth:refresh',
  refreshServer: 'server:refresh',
  play: 'launch:play',
  stop: 'launch:stop',
  updateSettings: 'settings:update',
  getLogs: 'launch:logs',
  launchEvent: 'launch:event',
  logEvent: 'launch:log',
  serverEvent: 'server:updated',
  statsEvent: 'stats:updated',
  windowMinimize: 'window:minimize',
  windowToggleMaximize: 'window:toggle-maximize',
  windowClose: 'window:close',
  windowIsMaximized: 'window:is-maximized',
  windowMaximizedEvent: 'window:maximized',
} as const;

/** API exposed to the renderer through the preload script. */
export interface AuraBridge {
  bootstrap(): Promise<BootstrapData>;
  login(input: LoginInput): Promise<Profile>;
  logout(): Promise<void>;
  refreshSession(): Promise<Profile | null>;
  refreshServer(): Promise<{ server: ServerInfo | null; news: NewsItem[] }>;
  play(): Promise<void>;
  stop(): Promise<void>;
  updateSettings(patch: SettingsPatch): Promise<Settings>;
  getLogs(): Promise<LogLine[]>;
  onLaunchEvent(callback: (state: LaunchState) => void): () => void;
  onLog(callback: (line: LogLine) => void): () => void;
  onServerEvent(callback: (payload: { server: ServerInfo | null; news: NewsItem[] }) => void): () => void;
  onStats(callback: (stats: Stats) => void): () => void;
  windowMinimize(): void;
  windowToggleMaximize(): void;
  windowClose(): void;
  windowIsMaximized(): Promise<boolean>;
  onWindowMaximized(callback: (maximized: boolean) => void): () => void;
}

export const IDLE_LAUNCH_STATE: LaunchState = {
  status: 'idle',
  message: 'Готов к запуску',
  progress: null,
  error: null,
  startedAt: null,
  runningSince: null,
  address: null,
};
