import { diagnose } from './diagnosis'
import {recommendations} from './library'
import { reactive } from 'vue';
import { listen } from '@tauri-apps/api/event';
import {
  APP_VERSION,
  IDLE_LAUNCH_STATE,
  type BackendMode,
  type ClientManifest,
  type LaunchState,
  type LauncherConfig,
  type LogLine,
  type NewClientFile,
  type NewsItem,
  type Profile,
  type ProfilePatch,
  type ServerInfo,
  type ServerStats,
  type Settings,
  type Stats,
  type Whitelist,
} from '@aura/shared';

export type PageId = 'map' | 'pack' | 'home' | 'news' | 'downloads' | 'settings' | 'profile' | 'admin';

export interface Toast {
  id: number;
  text: string;
  tone: 'ok' | 'error';
}

export interface AppState {
  ready: boolean;
  bootError: string;
  page: PageId;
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
  loginPending: boolean;
  loginError: string;
  registerError: string;
  profileSaving: boolean;
  profileError: string;
  loggingOut: boolean;
  serverRefreshing: boolean;
  settingsSaving: boolean;
  settingsError: string;
  searchQuery: string;
  activeNewsId: string | null;
  toast: Toast | null;
  maximized: boolean;
  adminFiles: ClientManifest | null;
  adminFilesLoading: boolean;
  adminFilesBusy: boolean;
  adminFilesError: string;
  adminStats: ServerStats | null;
  adminStatsLoading: boolean;
  adminStatsError: string;
  adminWhitelist: Whitelist | null;
  adminWhitelistLoading: boolean;
  adminWhitelistBusy: boolean;
  adminWhitelistError: string;
}

export const state = reactive<AppState>({
  ready: false,
  bootError: '',
  page: 'home',
  profile: null,
  mode: 'demo',
  server: null,
  news: [],
  config: { version: '26.3', javaMajor: 25, memoryMb: 4096 },
  settings: { memoryMb: 4096, apiBaseUrl: '', javaPath: '', minimizeOnLaunch: true },
  stats: { totalSeconds: 0, sessions: 0, daily: {} },
  launch: { ...IDLE_LAUNCH_STATE },
  logs: [],
  appVersion: APP_VERSION,
  dataDir: '',
  cacheDir: '',
  loginPending: false,
  loginError: '',
  registerError: '',
  profileSaving: false,
  profileError: '',
  loggingOut: false,
  serverRefreshing: false,
  settingsSaving: false,
  settingsError: '',
  searchQuery: '',
  activeNewsId: null,
  toast: null,
  maximized: false,
  adminFiles: null,
  adminFilesLoading: false,
  adminFilesBusy: false,
  adminFilesError: '',
  adminStats: null,
  adminStatsLoading: false,
  adminStatsError: '',
  adminWhitelist: null,
  adminWhitelistLoading: false,
  adminWhitelistBusy: false,
  adminWhitelistError: '',
});

let toastTimer: ReturnType<typeof setTimeout> | null = null;

export function showToast(text: string, tone: Toast['tone'] = 'ok'): void {
  const id = Date.now();
  state.toast = { id, text, tone };
  if (toastTimer) clearTimeout(toastTimer);
  toastTimer = setTimeout(() => {
    if (state.toast?.id === id) state.toast = null;
  }, 3600);
}

/**
 * Tauri rejects commands with the plain error string from Rust. Keep stripping
 * legacy `Error invoking remote method …` / `Error:` prefixes as a safety net.
 */
export function cleanError(error: unknown): string {
  const raw = error instanceof Error ? error.message : String(error ?? 'Неизвестная ошибка');
  return raw
    .replace(/^Error invoking remote method '[^']+':\s*/i, '')
    .replace(/^Error:\s*/i, '')
    .trim();
}

export async function initApp(): Promise<void> {
  const aura = window.aura;
  if (!aura) {
    state.bootError = 'Мост Tauri недоступен. Запустите приложение через AuraLauncher.';
    return;
  }

  aura.onLaunchEvent((launch) => {
    if(launch.status==='preparing' && !isBusy(state.launch))state.logs=[]
    if(launch.status==='error'){
      const issue=diagnose(state.logs.map(l=>l.line).join('\n')+'\n'+(launch.error||''))
      if(issue.category!=='unknown')launch={...launch,error:issue.title+' · '+issue.message}
    }
    state.launch = launch;
  });
  aura.onLog((line) => {
    state.logs.push(line);
    if (state.logs.length > 400) state.logs.splice(0, state.logs.length - 400);
  });
  aura.onServerEvent(({ server, news }) => {
    state.server = server;
    state.news = news;
  });
  aura.onStats((stats) => {
    state.stats = stats;
  });
  aura.onWindowMaximized((maximized) => {
    state.maximized = maximized;
  });

  try {
    const data = await aura.bootstrap();
    await listen<string>('session-expired', ({ payload }) => {
      state.profile = null;
      state.page = 'home';
      resetAdminState();
      state.loginError = payload;
      state.registerError = state.profileError = '';
    });
    state.profile = data.profile;
    if (data.mode === 'http' && data.profile) {
      try {
        state.profile = await aura.refreshSession();
      } catch (error) {
        showToast(cleanError(error), 'error');
      }
    }
    state.mode = data.mode;
    state.server = data.server;
    state.news = data.news;
    state.config = data.config;
    state.settings = data.settings;
    state.stats = data.stats;
    state.launch = data.launch;
    state.logs = data.logs.slice(-400);
    state.appVersion = data.appVersion;
    state.dataDir = data.dataDir;
    state.cacheDir = data.cacheDir;
    state.maximized = await aura.windowIsMaximized().catch(() => false);
    state.ready = true;
  } catch (error) {
    state.bootError = cleanError(error);
  }
}

export function isAdmin(profile: Profile | null = state.profile): boolean {
  return profile?.role === 'admin';
}

export function setPage(page: PageId): void {
  if ((page === 'profile' || page === 'admin') && !state.profile) {
    page = 'home';
  }
  if (page === 'admin' && !isAdmin()) page = 'home';
  state.page = page;
  if (page !== 'news') state.searchQuery = '';
}

export function openNews(id: string): void {
  state.activeNewsId = id;
}

export function closeNews(): void {
  state.activeNewsId = null;
}

export async function submitLogin(login: string, password: string): Promise<boolean> {
  if (state.loginPending) return false;
  state.loginError = '';
  state.registerError = '';
  state.loginPending = true;
  try {
    const profile = await window.aura.login({ login, password });
    state.profile = profile;
    if (state.launch.status === 'error') state.launch = { ...IDLE_LAUNCH_STATE };
    showToast(`С возвращением, ${profile.name}!`);
    return true;
  } catch (error) {
    state.loginError = cleanError(error);
    return false;
  } finally {
    state.loginPending = false;
  }
}

export async function submitRegister(login: string, password: string, invite?: string): Promise<boolean> {
  if (state.loginPending) return false;
  state.loginError = '';
  state.registerError = '';
  state.loginPending = true;
  try {
    const profile = await window.aura.register({ login, password, invite });
    state.profile = profile;
    showToast(`Аккаунт создан — добро пожаловать, ${profile.name}!`);
    return true;
  } catch (error) {
    state.registerError = cleanError(error);
    return false;
  } finally {
    state.loginPending = false;
  }
}

export async function saveProfile(patch: ProfilePatch): Promise<boolean> {
  if (state.profileSaving) return false;
  state.profileSaving = true;
  state.profileError = '';
  try {
    const profile = await window.aura.updateProfile(patch);
    state.profile = profile;
    showToast('Профиль обновлён');
    return true;
  } catch (error) {
    state.profileError = cleanError(error);
    return false;
  } finally {
    state.profileSaving = false;
  }
}

function resetAdminState(): void {
  state.adminFiles = null;
  state.adminFilesLoading = false;
  state.adminFilesBusy = false;
  state.adminFilesError = '';
  state.adminStats = null;
  state.adminStatsLoading = false;
  state.adminStatsError = '';
  state.adminWhitelist = null;
  state.adminWhitelistLoading = false;
  state.adminWhitelistBusy = false;
  state.adminWhitelistError = '';
}

export async function logout(): Promise<void> {
  if (state.loggingOut) return;
  state.loggingOut = true;
  try {
    await window.aura.logout();
    state.profile = null;
    state.loginError = '';
    state.registerError = '';
    state.profileError = '';
    resetAdminState();
    if (state.page === 'profile' || state.page === 'admin') state.page = 'home';
    showToast('Вы вышли из аккаунта');
  } catch (error) {
    showToast(cleanError(error), 'error');
  } finally {
    state.loggingOut = false;
  }
}

export async function refreshServer(): Promise<void> {
  if (state.serverRefreshing) return;
  state.serverRefreshing = true;
  try {
    const { server, news } = await window.aura.refreshServer();
    state.server = server;
    state.news = news;
    if (!server) showToast('Сервер не ответил. Проверьте адрес API в настройках.', 'error');
  } catch (error) {
    showToast(cleanError(error), 'error');
  } finally {
    state.serverRefreshing = false;
  }
}

export async function play(): Promise<void> {
  try {
    if(await recommendations())await window.aura.play();
  } catch (error) {
    showToast(cleanError(error), 'error');
  }
}

export async function stopGame(): Promise<void> {
  try {
    await window.aura.stop();
  } catch (error) {
    showToast(cleanError(error), 'error');
  }
}

export async function saveSettings(patch: Partial<Settings>): Promise<boolean> {
  if (state.settingsSaving) return false;
  state.settingsSaving = true;
  state.settingsError = '';
  try {
    const next = await window.aura.updateSettings(patch);
    state.settings = next;
    showToast('Настройки сохранены');
    return true;
  } catch (error) {
    state.settingsError = cleanError(error);
    return false;
  } finally {
    state.settingsSaving = false;
  }
}

export function isBusy(launch: LaunchState = state.launch): boolean {
  return launch.status !== 'idle' && launch.status !== 'error';
}

/* ------------------------------------------------------------------ */
/* Admin panel                                                         */
/* ------------------------------------------------------------------ */

function adminGuard(): boolean {
  return Boolean(state.profile) && isAdmin();
}

export async function loadAdminClientFiles(): Promise<void> {
  if (!adminGuard() || state.adminFilesLoading) return;
  state.adminFilesLoading = true;
  state.adminFilesError = '';
  try {
    state.adminFiles = await window.aura.getClientFiles();
  } catch (error) {
    state.adminFilesError = cleanError(error);
  } finally {
    state.adminFilesLoading = false;
  }
}

export async function addAdminClientFile(input: NewClientFile): Promise<boolean> {
  if (!adminGuard() || state.adminFilesBusy) return false;
  state.adminFilesBusy = true;
  state.adminFilesError = '';
  try {
    state.adminFiles = await window.aura.addClientFile(input);
    showToast('Файл добавлен в манифест клиента');
    return true;
  } catch (error) {
    state.adminFilesError = cleanError(error);
    return false;
  } finally {
    state.adminFilesBusy = false;
  }
}

export async function removeAdminClientFile(path: string): Promise<boolean> {
  if (!adminGuard() || state.adminFilesBusy) return false;
  state.adminFilesBusy = true;
  state.adminFilesError = '';
  try {
    state.adminFiles = await window.aura.removeClientFile(path);
    showToast(`Файл ${path} удалён из манифеста`);
    return true;
  } catch (error) {
    state.adminFilesError = cleanError(error);
    return false;
  } finally {
    state.adminFilesBusy = false;
  }
}

export async function loadAdminStats(): Promise<void> {
  if (!adminGuard() || state.adminStatsLoading) return;
  state.adminStatsLoading = true;
  state.adminStatsError = '';
  try {
    state.adminStats = await window.aura.getServerStats();
  } catch (error) {
    state.adminStatsError = cleanError(error);
  } finally {
    state.adminStatsLoading = false;
  }
}

export async function loadAdminWhitelist(): Promise<void> {
  if (!adminGuard() || state.adminWhitelistLoading) return;
  state.adminWhitelistLoading = true;
  state.adminWhitelistError = '';
  try {
    state.adminWhitelist = await window.aura.getWhitelist();
  } catch (error) {
    state.adminWhitelistError = cleanError(error);
  } finally {
    state.adminWhitelistLoading = false;
  }
}

export async function addAdminWhitelistEntry(name: string): Promise<boolean> {
  if (!adminGuard() || state.adminWhitelistBusy) return false;
  state.adminWhitelistBusy = true;
  state.adminWhitelistError = '';
  try {
    state.adminWhitelist = await window.aura.addWhitelistEntry(name);
    showToast(`Игрок ${name} добавлен в whitelist`);
    return true;
  } catch (error) {
    state.adminWhitelistError = cleanError(error);
    return false;
  } finally {
    state.adminWhitelistBusy = false;
  }
}

export async function removeAdminWhitelistEntry(name: string): Promise<boolean> {
  if (!adminGuard() || state.adminWhitelistBusy) return false;
  state.adminWhitelistBusy = true;
  state.adminWhitelistError = '';
  try {
    state.adminWhitelist = await window.aura.removeWhitelistEntry(name);
    showToast(`Игрок ${name} удалён из whitelist`);
    return true;
  } catch (error) {
    state.adminWhitelistError = cleanError(error);
    return false;
  } finally {
    state.adminWhitelistBusy = false;
  }
}
