import { z } from 'zod';

export const APP_NAME = 'AuraLauncher';
/** Kept in sync with the root package.json; used for UI and the launcher_version JVM property. */
export const APP_VERSION = '1.11.2';
export const DEFAULT_SERVER_VERSION = '26.3';
export const DEFAULT_JAVA_MAJOR = 25;
export const MIN_MEMORY_MB = 1024;
export const MAX_MEMORY_MB = 16384;
export const DEFAULT_MEMORY_MB = 4096;

/* ------------------------------------------------------------------ */
/* Domain models                                                       */
/* ------------------------------------------------------------------ */

export type UserRole = 'player' | 'admin';
export type SkinModel = 'classic' | 'slim';

export interface Profile {
  uuid: string;
  name: string;
  /** `admin` unlocks the admin section; assigned by the backend, never by the renderer. */
  role: UserRole;
  /** Data URL (PNG 64×64) or an https URL of the player's skin. */
  skinUrl?: string;
  skinModel?: SkinModel;
}

export interface ProfilePatch {
  /** Empty string removes the custom skin. */
  skinUrl?: string;
  skinModel?: SkinModel;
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
  pingMs?: number | null;
  skin?: string | null;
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

/** Input of `addClientFile`: either a direct URL or uploaded bytes (base64). */
export interface NewClientFile {
  path: string;
  url?: string;
  contentBase64?: string;
}

export interface OnlinePlayer {
  name: string;
  pingMs: number;
}

/** Server telemetry aggregated from the Newspaper plugin (simulated in demo mode). */
export interface ServerStats {
  source: string;
  simulated: boolean;
  connected: boolean;
  tps: number;
  mspt: number;
  uptimeSeconds: number;
  online: number;
  maxOnline: number;
  players: OnlinePlayer[];
  memoryUsedMb: number;
  memoryMaxMb: number;
  javaVersion: string;
  serverVersion: string;
  /** Unix epoch (ms) of the sample. */
  updatedAt: number;
}

export interface WhitelistEntry {
  name: string;
  uuid: string;
  /** Unix epoch (ms). */
  addedAt: number;
}

export interface Whitelist {
  enabled: boolean;
  entries: WhitelistEntry[];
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
  register(input: RegisterInput): Promise<Session>;
  refresh(refreshToken: string): Promise<Session>;
  logout(accessToken: string): Promise<void>;
  updateProfile(accessToken: string, patch: ProfilePatch): Promise<Profile>;
  getServer(): Promise<ServerInfo>;
  getNews(): Promise<NewsItem[]>;
  getClientManifest(accessToken: string): Promise<ClientManifest>;
  getLauncherConfig(): Promise<LauncherConfig>;
  getClientFiles(accessToken: string): Promise<ClientManifest>;
  addClientFile(accessToken: string, input: NewClientFile): Promise<ClientManifest>;
  removeClientFile(accessToken: string, path: string): Promise<ClientManifest>;
  getServerStats(accessToken: string): Promise<ServerStats>;
  getWhitelist(accessToken: string): Promise<Whitelist>;
  addWhitelistEntry(accessToken: string, name: string): Promise<Whitelist>;
  removeWhitelistEntry(accessToken: string, name: string): Promise<Whitelist>;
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
  login: z.string().trim().min(3, 'Логин слишком короткий').max(16, 'Логин слишком длинный'),
  password: z.string().min(6, 'Пароль должен быть не короче 6 символов').max(128),
});

export const registerSchema = z.object({
  invite: z.string().max(64).optional(),
  login: z
    .string()
    .trim()
    .regex(/^[A-Za-z0-9_]{3,16}$/, 'Логин: 3–16 символов, буквы, цифры и «_»'),
  password: z.string().min(6, 'Пароль должен быть не короче 6 символов').max(128, 'Слишком длинный пароль'),
});

const MAX_SKIN_DATA_URL = 400_000;

export const profilePatchSchema = z
  .object({
    skinUrl: z
      .string()
      .max(MAX_SKIN_DATA_URL, 'Файл скина слишком большой')
      .refine(
        (value) =>
          value === '' ||
          /^data:image\/png;base64,[A-Za-z0-9+/=]+$/.test(value) ||
          /^https:\/\/[^\s]+$/i.test(value),
        'Скин должен быть PNG-файлом или https-ссылкой',
      ),
    skinModel: z.enum(['classic', 'slim']),
  })
  .partial()
  .strict();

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
export type RegisterInput = z.infer<typeof registerSchema>;
export type SettingsPatch = z.infer<typeof settingsPatchSchema>;

/* ------------------------------------------------------------------ */
/* Admin validation schemas (IPC boundary)                             */
/* ------------------------------------------------------------------ */

export const MAX_CLIENT_FILE_UPLOAD_BYTES = 32 * 1024 * 1024;
export const MAX_CLIENT_FILE_BASE64_LENGTH = Math.ceil(MAX_CLIENT_FILE_UPLOAD_BYTES / 3) * 4;

const CLIENT_FILE_EXT: Record<string, string> = { mods: '.jar', resourcepacks: '.zip' };

/** Mirrors `is_valid_client_file_path` in `crates/shared`. */
export function isValidClientFilePath(path: string): boolean {
  if (path.length < 6 || path.length > 200 || path.includes('\\')) return false;
  const slash = path.indexOf('/');
  if (slash < 0) return false;
  const dir = path.slice(0, slash);
  const file = path.slice(slash + 1);
  const ext = CLIENT_FILE_EXT[dir];
  if (!ext || !file || file.includes('/')) return false;
  if (!file.toLowerCase().endsWith(ext)) return false;
  const stem = file.slice(0, file.length - ext.length);
  if (!stem || stem.startsWith('.') || stem.endsWith('.') || stem.endsWith(' ')) return false;
  return /^[A-Za-z0-9_\-.+() ]+$/.test(stem);
}

const clientFilePathSchema = z
  .string()
  .trim()
  .refine(isValidClientFilePath, 'Путь файла: mods/<имя>.jar или resourcepacks/<имя>.zip');

export const newClientFileSchema = z
  .object({
    path: clientFilePathSchema,
    url: z
      .string()
      .trim()
      .max(2048, 'Слишком длинная ссылка')
      .url('Некорректная ссылка')
      .refine((value) => /^https?:\/\//i.test(value), 'Ссылка должна начинаться с http:// или https://')
      .optional(),
    contentBase64: z
      .string()
      .min(1, 'Некорректные данные файла')
      .max(MAX_CLIENT_FILE_BASE64_LENGTH, 'Файл больше 32 МБ — загрузите его по ссылке')
      .regex(/^[A-Za-z0-9+/]+={0,2}$/, 'Некорректные данные файла')
      .optional(),
  })
  .strict()
  .refine((value) => Boolean(value.url) !== Boolean(value.contentBase64), {
    message: 'Укажите ссылку на файл или его содержимое',
  });

export const clientFilePathPayloadSchema = z.object({ path: clientFilePathSchema }).strict();

export const whitelistPayloadSchema = z
  .object({
    name: z
      .string()
      .trim()
      .regex(/^[A-Za-z0-9_]{3,16}$/, 'Ник: 3–16 символов, латинские буквы, цифры и «_»'),
  })
  .strict();

/* ------------------------------------------------------------------ */
/* IPC channels                                                        */
/* ------------------------------------------------------------------ */

export const CHANNELS = {
  bootstrap: 'app:bootstrap',
  login: 'auth:login',
  register: 'auth:register',
  logout: 'auth:logout',
  refreshSession: 'auth:refresh',
  updateProfile: 'profile:update',
  refreshServer: 'server:refresh',
  play: 'launch:play',
  stop: 'launch:stop',
  updateSettings: 'settings:update',
  adminClientFiles: 'admin:client-files',
  adminAddClientFile: 'admin:add-client-file',
  adminRemoveClientFile: 'admin:remove-client-file',
  adminServerStats: 'admin:server-stats',
  adminWhitelist: 'admin:whitelist',
  adminWhitelistAdd: 'admin:whitelist-add',
  adminWhitelistRemove: 'admin:whitelist-remove',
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

/** API exposed to the renderer through the Tauri bridge (`src/app/bridge.ts`). */
export interface AuraBridge {
  bootstrap(): Promise<BootstrapData>;
  login(input: LoginInput): Promise<Profile>;
  register(input: RegisterInput): Promise<Profile>;
  logout(): Promise<void>;
  refreshSession(): Promise<Profile | null>;
  changePassword(password: string, next: string): Promise<void>;
  updateProfile(patch: ProfilePatch): Promise<Profile>;
  refreshServer(): Promise<{ server: ServerInfo | null; news: NewsItem[] }>;
  play(): Promise<void>;
  stop(): Promise<void>;
  updateSettings(patch: SettingsPatch): Promise<Settings>;
  getClientFiles(): Promise<ClientManifest>;
  addClientFile(input: NewClientFile): Promise<ClientManifest>;
  removeClientFile(path: string): Promise<ClientManifest>;
  getServerStats(): Promise<ServerStats>;
  getWhitelist(): Promise<Whitelist>;
  addWhitelistEntry(name: string): Promise<Whitelist>;
  removeWhitelistEntry(name: string): Promise<Whitelist>;
  getLogs(): Promise<LogLine[]>;
  onLaunchEvent(callback: (state: LaunchState) => void): () => void;
  onLog(callback: (line: LogLine) => void): () => void;
  onServerEvent(callback: (payload: { server: ServerInfo | null; news: NewsItem[] }) => void): () => void;
  onStats(callback: (stats: Stats) => void): () => void;
  windowMinimize(): void;
  windowToggleMaximize(): void;
  windowClose(): void;
  windowIsMaximized(): Promise<boolean>;
  windowStartDragging(): void;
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
