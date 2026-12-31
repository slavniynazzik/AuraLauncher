import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import {
  CHANNELS,
  type AuraBridge,
  type BootstrapData,
  type ClientManifest,
  type LaunchState,
  type LogLine,
  type NewsItem,
  type NewClientFile,
  type Profile,
  type ProfilePatch,
  type RegisterInput,
  type ServerInfo,
  type ServerStats,
  type Settings,
  type SettingsPatch,
  type Stats,
  type Whitelist,
} from '@aura/shared';

/**
 * Tauri commands registered in `apps/desktop/src-tauri/src/app.rs`. The Rust
 * core owns tokens, files and the game process; the renderer only sees the
 * validated domain models declared in `@aura/shared`.
 */
const COMMANDS = {
  bootstrap: 'app_bootstrap',
  login: 'auth_login',
  register: 'auth_register',
  changePassword: 'auth_password',
  logout: 'auth_logout',
  refreshSession: 'auth_refresh',
  updateProfile: 'profile_update',
  refreshServer: 'server_refresh',
  play: 'launch_play',
  stop: 'launch_stop',
  updateSettings: 'settings_update',
  adminClientFiles: 'admin_client_files',
  adminAddClientFile: 'admin_add_client_file',
  adminRemoveClientFile: 'admin_remove_client_file',
  adminServerStats: 'admin_server_stats',
  adminWhitelist: 'admin_whitelist',
  adminWhitelistAdd: 'admin_whitelist_add',
  adminWhitelistRemove: 'admin_whitelist_remove',
  getLogs: 'launch_logs',
  windowMinimize: 'window_minimize',
  windowToggleMaximize: 'window_toggle_maximize',
  windowClose: 'window_close',
  windowIsMaximized: 'window_is_maximized',
  windowStartDragging: 'window_start_dragging',
} as const;

/**
 * Subscribes to a Tauri event with the same synchronous unsubscribe contract
 * the renderer used before. The listener registration is async, so an early
 * unsubscribe is applied as soon as the handle resolves.
 */
function subscribe<T>(channel: string, callback: (payload: T) => void): () => void {
  let disposed = false;
  let unlisten: UnlistenFn | null = null;
  void listen<T>(channel, (event) => {
    if (!disposed) callback(event.payload);
  })
    .then((stop) => {
      if (disposed) stop();
      else unlisten = stop;
    })
    .catch(() => undefined);
  return () => {
    disposed = true;
    if (unlisten) {
      unlisten();
      unlisten = null;
    }
  };
}

function fireAndForget(command: string): void {
  void invoke(command).catch(() => undefined);
}

export function createTauriBridge(): AuraBridge {
  return {
    bootstrap: () => invoke<BootstrapData>(COMMANDS.bootstrap),
    login: (input) => invoke<Profile>(COMMANDS.login, { payload: input }),
    register: (input: RegisterInput) => invoke<Profile>(COMMANDS.register, { payload: input }),
    changePassword: (password, next) => invoke<void>(COMMANDS.changePassword, { password, next }),
    logout: () => invoke<void>(COMMANDS.logout),
    refreshSession: () => invoke<Profile | null>(COMMANDS.refreshSession),
    updateProfile: (patch: ProfilePatch) => invoke<Profile>(COMMANDS.updateProfile, { payload: patch }),
    refreshServer: () =>
      invoke<{ server: ServerInfo | null; news: NewsItem[] }>(COMMANDS.refreshServer),
    play: () => invoke<void>(COMMANDS.play),
    stop: () => invoke<void>(COMMANDS.stop),
    updateSettings: (patch: SettingsPatch) => invoke<Settings>(COMMANDS.updateSettings, { payload: patch }),
    getClientFiles: () => invoke<ClientManifest>(COMMANDS.adminClientFiles),
    addClientFile: (input: NewClientFile) => invoke<ClientManifest>(COMMANDS.adminAddClientFile, { payload: input }),
    removeClientFile: (path: string) =>
      invoke<ClientManifest>(COMMANDS.adminRemoveClientFile, { payload: { path } }),
    getServerStats: () => invoke<ServerStats>(COMMANDS.adminServerStats),
    getWhitelist: () => invoke<Whitelist>(COMMANDS.adminWhitelist),
    addWhitelistEntry: (name: string) =>
      invoke<Whitelist>(COMMANDS.adminWhitelistAdd, { payload: { name } }),
    removeWhitelistEntry: (name: string) =>
      invoke<Whitelist>(COMMANDS.adminWhitelistRemove, { payload: { name } }),
    getLogs: () => invoke<LogLine[]>(COMMANDS.getLogs),
    onLaunchEvent: (callback) => subscribe<LaunchState>(CHANNELS.launchEvent, callback),
    onLog: (callback) => subscribe<LogLine>(CHANNELS.logEvent, callback),
    onServerEvent: (callback) =>
      subscribe<{ server: ServerInfo | null; news: NewsItem[] }>(CHANNELS.serverEvent, callback),
    onStats: (callback) => subscribe<Stats>(CHANNELS.statsEvent, callback),
    windowMinimize: () => fireAndForget(COMMANDS.windowMinimize),
    windowToggleMaximize: () => fireAndForget(COMMANDS.windowToggleMaximize),
    windowClose: () => fireAndForget(COMMANDS.windowClose),
    windowIsMaximized: () => invoke<boolean>(COMMANDS.windowIsMaximized),
    windowStartDragging: () => fireAndForget(COMMANDS.windowStartDragging),
    onWindowMaximized: (callback) => subscribe<boolean>(CHANNELS.windowMaximizedEvent, callback),
  };
}

/** Installs `window.aura` before the Vue app mounts (there is no preload script in Tauri). */
export function installAuraBridge(): void {
  window.aura = createTauriBridge();
}
