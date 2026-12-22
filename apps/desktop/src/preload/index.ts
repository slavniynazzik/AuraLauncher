import { contextBridge, ipcRenderer, type IpcRendererEvent } from 'electron';
import {
  CHANNELS,
  type AuraBridge,
  type BootstrapData,
  type LaunchState,
  type LogLine,
  type NewsItem,
  type Profile,
  type ServerInfo,
  type Settings,
  type Stats,
} from '@aura/shared';

function subscribe<T>(channel: string, callback: (payload: T) => void): () => void {
  const listener = (_event: IpcRendererEvent, payload: T) => callback(payload);
  ipcRenderer.on(channel, listener);
  return () => ipcRenderer.removeListener(channel, listener);
}

const bridge: AuraBridge = {
  bootstrap: () => ipcRenderer.invoke(CHANNELS.bootstrap) as Promise<BootstrapData>,
  login: (input) => ipcRenderer.invoke(CHANNELS.login, input) as Promise<Profile>,
  logout: () => ipcRenderer.invoke(CHANNELS.logout) as Promise<void>,
  refreshSession: () => ipcRenderer.invoke(CHANNELS.refreshSession) as Promise<Profile | null>,
  refreshServer: () =>
    ipcRenderer.invoke(CHANNELS.refreshServer) as Promise<{ server: ServerInfo | null; news: NewsItem[] }>,
  play: () => ipcRenderer.invoke(CHANNELS.play) as Promise<void>,
  stop: () => ipcRenderer.invoke(CHANNELS.stop) as Promise<void>,
  updateSettings: (patch) => ipcRenderer.invoke(CHANNELS.updateSettings, patch) as Promise<Settings>,
  getLogs: () => ipcRenderer.invoke(CHANNELS.getLogs) as Promise<LogLine[]>,
  onLaunchEvent: (callback) => subscribe<LaunchState>(CHANNELS.launchEvent, callback),
  onLog: (callback) => subscribe<LogLine>(CHANNELS.logEvent, callback),
  onServerEvent: (callback) =>
    subscribe<{ server: ServerInfo | null; news: NewsItem[] }>(CHANNELS.serverEvent, callback),
  onStats: (callback) => subscribe<Stats>(CHANNELS.statsEvent, callback),
  windowMinimize: () => ipcRenderer.send(CHANNELS.windowMinimize),
  windowToggleMaximize: () => ipcRenderer.send(CHANNELS.windowToggleMaximize),
  windowClose: () => ipcRenderer.send(CHANNELS.windowClose),
  windowIsMaximized: () => ipcRenderer.invoke(CHANNELS.windowIsMaximized) as Promise<boolean>,
  onWindowMaximized: (callback) => subscribe<boolean>(CHANNELS.windowMaximizedEvent, callback),
};

contextBridge.exposeInMainWorld('aura', bridge);
