import { app, BrowserWindow, ipcMain, shell, type IpcMainInvokeEvent } from 'electron';
import { join } from 'node:path';
import {
  APP_NAME,
  APP_VERSION,
  CHANNELS,
  DEFAULT_MEMORY_MB,
  MAX_MEMORY_MB,
  MIN_MEMORY_MB,
  loginSchema,
  settingsPatchSchema,
  type BackendApi,
  type BootstrapData,
  type LaunchState,
  type LogLine,
  type NewsItem,
  type ServerInfo,
  type Session,
  type Settings,
  type SettingsPatch,
  type Stats,
} from '@aura/shared';
import { createBackend } from './backend';
import { LauncherService } from './launcher';
import { getPaths, type AppPaths } from './paths';
import { clearStoredSession, loadStoredSession, saveStoredSession } from './session-store';
import { addPlaySession, EMPTY_STATS, sanitizeStats } from './stats';
import { readJson, writeJsonAtomic } from './store';

const isDev = Boolean(process.env.VITE_DEV_SERVER_URL);
const DEFAULT_SETTINGS: Settings = {
  memoryMb: DEFAULT_MEMORY_MB,
  apiBaseUrl: '',
  javaPath: '',
  minimizeOnLaunch: true,
};

let mainWindow: BrowserWindow | null = null;
let paths: AppPaths;
let settings: Settings = { ...DEFAULT_SETTINGS };
let session: Session | null = null;
let stats: Stats = { ...EMPTY_STATS, daily: {} };
let serverInfo: ServerInfo | null = null;
let news: NewsItem[] = [];
let launcher: LauncherService;

/* ------------------------------------------------------------------ */
/* Helpers                                                             */
/* ------------------------------------------------------------------ */

function normalizeSettings(input: Partial<Settings>): Settings {
  const merged = { ...DEFAULT_SETTINGS, ...input };
  const memory = Number(merged.memoryMb);
  return {
    memoryMb: Number.isFinite(memory) ? Math.min(MAX_MEMORY_MB, Math.max(MIN_MEMORY_MB, Math.round(memory))) : DEFAULT_MEMORY_MB,
    apiBaseUrl: typeof merged.apiBaseUrl === 'string' && /^https?:\/\//.test(merged.apiBaseUrl.trim())
      ? merged.apiBaseUrl.trim().replace(/\/+$/, '')
      : '',
    javaPath: typeof merged.javaPath === 'string' ? merged.javaPath.trim() : '',
    minimizeOnLaunch: Boolean(merged.minimizeOnLaunch),
  };
}

function getBackend(): BackendApi {
  return createBackend(settings);
}

function send(channel: string, payload: unknown): void {
  if (mainWindow && !mainWindow.isDestroyed()) mainWindow.webContents.send(channel, payload);
}

function assertSender(event: IpcMainInvokeEvent): void {
  if (!mainWindow || mainWindow.isDestroyed() || event.sender !== mainWindow.webContents) {
    throw new Error('Недостоверный источник запроса');
  }
}

function getSenderWindow(event: Electron.IpcMainEvent): BrowserWindow | null {
  if (!mainWindow || mainWindow.isDestroyed() || event.sender !== mainWindow.webContents) return null;
  return mainWindow;
}

async function refreshPublicData(notify = false): Promise<void> {
  const backend = getBackend();
  try {
    const [server, items] = await Promise.all([backend.getServer(), backend.getNews()]);
    serverInfo = server;
    news = items;
  } catch (error) {
    if (!serverInfo) {
      serverInfo = null;
      news = [];
    }
    console.warn('[aura] Не удалось обновить данные сервера:', error);
  }
  if (notify) send(CHANNELS.serverEvent, { server: serverInfo, news });
}

async function persistSettings(): Promise<void> {
  await writeJsonAtomic(paths.settingsFile, settings);
}

async function setSession(next: Session | null): Promise<void> {
  session = next;
  if (next) await saveStoredSession(paths.sessionFile, next);
  else await clearStoredSession(paths.sessionFile);
}

async function addPlaytime(seconds: number): Promise<void> {
  stats = addPlaySession(stats, seconds);
  await writeJsonAtomic(paths.statsFile, stats);
  send(CHANNELS.statsEvent, stats);
}

/* ------------------------------------------------------------------ */
/* Window                                                              */
/* ------------------------------------------------------------------ */

function createWindow(): void {
  mainWindow = new BrowserWindow({
    width: 1320,
    height: 860,
    minWidth: 1120,
    minHeight: 740,
    frame: false,
    show: false,
    backgroundColor: '#2A0F17',
    title: APP_NAME,
    icon: join(__dirname, 'icon.ico'),
    webPreferences: {
      preload: join(__dirname, 'preload.cjs'),
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: true,
      spellcheck: false,
      webSecurity: true,
    },
  });

  mainWindow.setMenu(null);
  mainWindow.once('ready-to-show', () => mainWindow?.show());
  mainWindow.on('maximize', () => send(CHANNELS.windowMaximizedEvent, true));
  mainWindow.on('unmaximize', () => send(CHANNELS.windowMaximizedEvent, false));
  mainWindow.on('closed', () => {
    mainWindow = null;
  });

  // Renderer is a local SPA: never navigate away or open arbitrary windows.
  mainWindow.webContents.setWindowOpenHandler(({ url }) => {
    if (/^https:\/\//i.test(url)) void shell.openExternal(url);
    return { action: 'deny' };
  });
  mainWindow.webContents.on('will-navigate', (event, url) => {
    if (url !== mainWindow?.webContents.getURL()) event.preventDefault();
  });

  if (isDev && process.env.VITE_DEV_SERVER_URL) {
    void mainWindow.loadURL(process.env.VITE_DEV_SERVER_URL);
  } else {
    void mainWindow.loadFile(join(__dirname, 'renderer', 'index.html'));
  }
}

/* ------------------------------------------------------------------ */
/* IPC                                                                 */
/* ------------------------------------------------------------------ */

function registerIpc(): void {
  ipcMain.handle(CHANNELS.bootstrap, (event): BootstrapData => {
    assertSender(event);
    return {
      profile: session?.profile ?? null,
      mode: getBackend().mode,
      server: serverInfo,
      news,
      config: { version: serverInfo?.version ?? '1.21.11', javaMajor: 21, memoryMb: settings.memoryMb },
      settings,
      stats,
      launch: launcher.getState(),
      logs: launcher.getLogs(),
      appVersion: APP_VERSION,
      dataDir: paths.userData,
      cacheDir: paths.cacheDir,
    };
  });

  ipcMain.handle(CHANNELS.login, async (event, payload: unknown) => {
    assertSender(event);
    const parsed = loginSchema.safeParse(payload);
    if (!parsed.success) throw new Error(parsed.error.issues[0]?.message ?? 'Некорректные данные для входа');
    const next = await getBackend().login(parsed.data.login, parsed.data.password);
    await setSession(next);
    void refreshPublicData(true);
    return next.profile;
  });

  ipcMain.handle(CHANNELS.logout, async (event) => {
    assertSender(event);
    const current = session;
    await setSession(null);
    if (current) void getBackend().logout(current.accessToken).catch(() => undefined);
  });

  ipcMain.handle(CHANNELS.refreshSession, async (event) => {
    assertSender(event);
    if (!session) return null;
    try {
      const next = await getBackend().refresh(session.refreshToken);
      await setSession(next);
      return next.profile;
    } catch {
      await setSession(null);
      return null;
    }
  });

  ipcMain.handle(CHANNELS.refreshServer, async (event) => {
    assertSender(event);
    await refreshPublicData(true);
    return { server: serverInfo, news };
  });

  ipcMain.handle(CHANNELS.play, async (event) => {
    assertSender(event);
    await launcher.play();
  });

  ipcMain.handle(CHANNELS.stop, async (event) => {
    assertSender(event);
    await launcher.stop();
  });

  ipcMain.handle(CHANNELS.updateSettings, async (event, payload: unknown) => {
    assertSender(event);
    const parsed = settingsPatchSchema.safeParse(payload);
    if (!parsed.success) throw new Error(parsed.error.issues[0]?.message ?? 'Некорректные настройки');
    const patch = parsed.data as SettingsPatch;
    const previousApi = settings.apiBaseUrl;
    settings = normalizeSettings({ ...settings, ...patch });
    await persistSettings();
    if (settings.apiBaseUrl !== previousApi) await refreshPublicData(true);
    return settings;
  });

  ipcMain.handle(CHANNELS.getLogs, (event): LogLine[] => {
    assertSender(event);
    return launcher.getLogs();
  });

  ipcMain.handle(CHANNELS.windowIsMaximized, (event) => {
    assertSender(event);
    return mainWindow?.isMaximized() ?? false;
  });

  ipcMain.on(CHANNELS.windowMinimize, (event) => getSenderWindow(event)?.minimize());
  ipcMain.on(CHANNELS.windowToggleMaximize, (event) => {
    const win = getSenderWindow(event);
    if (!win) return;
    if (win.isMaximized()) win.unmaximize();
    else win.maximize();
  });
  ipcMain.on(CHANNELS.windowClose, (event) => {
    if (mainWindow && mainWindow.isMaximized()) mainWindow.unmaximize();
    getSenderWindow(event)?.close();
  });
}

/* ------------------------------------------------------------------ */
/* Bootstrap                                                           */
/* ------------------------------------------------------------------ */

async function bootstrap(): Promise<void> {
  paths = getPaths();
  settings = normalizeSettings(await readJson<Partial<Settings>>(paths.settingsFile, {}));
  session = await loadStoredSession(paths.sessionFile);
  stats = sanitizeStats(await readJson<Partial<Stats>>(paths.statsFile, EMPTY_STATS));

  launcher = new LauncherService({
    paths,
    appVersion: APP_VERSION,
    getSettings: () => settings,
    getBackend,
    getSession: () => session,
    setSession,
    emitState: (state: LaunchState) => send(CHANNELS.launchEvent, state),
    emitLog: (line: LogLine) => send(CHANNELS.logEvent, line),
    addPlaytime,
    onRunning: () => {
      if (settings.minimizeOnLaunch && mainWindow && !mainWindow.isDestroyed()) mainWindow.minimize();
    },
  });

  await refreshPublicData(false);
  registerIpc();
  createWindow();

  // Validate a restored session in the background; the UI re-renders on completion.
  if (session) {
    const current = session;
    void getBackend()
      .refresh(current.refreshToken)
      .then(async (next) => {
        if (session === current) {
          await setSession(next);
        }
      })
      .catch(() => undefined);
  }
}

// Keep %APPDATA%\AuraLauncher regardless of how the app was started: an unpackaged
// Electron run would otherwise use %APPDATA%\Electron and lose the saved session.
app.setName(APP_NAME);
app.setPath('userData', join(app.getPath('appData'), APP_NAME));

const gotLock = app.requestSingleInstanceLock();
if (!gotLock) {
  app.quit();
} else {
  app.setAppUserModelId('ru.auracraft.launcher');
  app.on('second-instance', () => {
    if (!mainWindow) return;
    if (mainWindow.isMinimized()) mainWindow.restore();
    mainWindow.focus();
  });

  app.whenReady().then(bootstrap).catch((error) => {
    console.error('[aura] Ошибка запуска приложения:', error);
    app.quit();
  });

  app.on('before-quit', () => {
    const status = launcher?.getState().status;
    if (status && status !== 'idle' && status !== 'error') void launcher.stop();
  });

  app.on('window-all-closed', () => {
    app.quit();
  });
}
