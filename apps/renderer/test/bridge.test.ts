import { beforeEach, describe, expect, it, vi } from 'vitest';
import { CHANNELS } from '@aura/shared';

const invoke = vi.fn();
type Handler = (event: { payload: unknown }) => void;
const listeners = new Map<string, Set<Handler>>();
const listen = vi.fn(async (channel: string, handler: Handler) => {
  let handlers = listeners.get(channel);
  if (!handlers) {
    handlers = new Set();
    listeners.set(channel, handlers);
  }
  handlers.add(handler);
  return () => handlers?.delete(handler);
});

vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
vi.mock('@tauri-apps/api/event', () => ({
  listen: (channel: string, handler: Handler) => listen(channel, handler),
}));

import { createTauriBridge } from '../src/app/bridge';

describe('Tauri bridge', () => {
  beforeEach(() => {
    invoke.mockReset();
    invoke.mockResolvedValue(undefined);
    listen.mockClear();
    listeners.clear();
  });

  it('maps auth, profile and settings calls to Rust commands with validated payloads', async () => {
    const bridge = createTauriBridge();
    invoke.mockResolvedValueOnce({ uuid: 'u', name: 'Admin', role: 'admin' });

    await expect(bridge.login({ login: 'Admin', password: 'AuraAdmin2026!' })).resolves.toMatchObject({
      name: 'Admin',
    });
    expect(invoke).toHaveBeenCalledWith('auth_login', {
      payload: { login: 'Admin', password: 'AuraAdmin2026!' },
    });

    await bridge.register({ login: 'Steve_1', password: 'secret1' });
    expect(invoke).toHaveBeenLastCalledWith('auth_register', {
      payload: { login: 'Steve_1', password: 'secret1' },
    });

    await bridge.changePassword('old-password', 'new-password');
    expect(invoke).toHaveBeenLastCalledWith('auth_password', { password: 'old-password', next: 'new-password' });

    await bridge.updateProfile({ skinModel: 'slim' });
    expect(invoke).toHaveBeenLastCalledWith('profile_update', { payload: { skinModel: 'slim' } });

    await bridge.updateSettings({ memoryMb: 4096 });
    expect(invoke).toHaveBeenLastCalledWith('settings_update', { payload: { memoryMb: 4096 } });

    await bridge.bootstrap();
    await bridge.logout();
    await bridge.refreshSession();
    await bridge.refreshServer();
    await bridge.play();
    await bridge.stop();
    await bridge.getLogs();
    expect(invoke.mock.calls.map((call) => call[0])).toEqual(
      expect.arrayContaining([
        'app_bootstrap',
        'auth_logout',
        'auth_refresh',
        'server_refresh',
        'launch_play',
        'launch_stop',
        'launch_logs',
      ]),
    );
  });

  it('maps admin panel calls to validated Rust commands', async () => {
    const bridge = createTauriBridge();

    await bridge.getClientFiles();
    expect(invoke).toHaveBeenLastCalledWith('admin_client_files');

    await bridge.addClientFile({ path: 'mods/a.jar', url: 'https://cdn.example/a.jar' });
    expect(invoke).toHaveBeenLastCalledWith('admin_add_client_file', {
      payload: { path: 'mods/a.jar', url: 'https://cdn.example/a.jar' },
    });

    await bridge.removeClientFile('mods/a.jar');
    expect(invoke).toHaveBeenLastCalledWith('admin_remove_client_file', {
      payload: { path: 'mods/a.jar' },
    });

    await bridge.getServerStats();
    expect(invoke).toHaveBeenLastCalledWith('admin_server_stats');

    await bridge.getWhitelist();
    expect(invoke).toHaveBeenLastCalledWith('admin_whitelist');

    await bridge.addWhitelistEntry('Steve_1');
    expect(invoke).toHaveBeenLastCalledWith('admin_whitelist_add', { payload: { name: 'Steve_1' } });

    await bridge.removeWhitelistEntry('Steve_1');
    expect(invoke).toHaveBeenLastCalledWith('admin_whitelist_remove', { payload: { name: 'Steve_1' } });

    expect(CHANNELS).toMatchObject({
      adminClientFiles: 'admin:client-files',
      adminAddClientFile: 'admin:add-client-file',
      adminRemoveClientFile: 'admin:remove-client-file',
      adminServerStats: 'admin:server-stats',
      adminWhitelist: 'admin:whitelist',
      adminWhitelistAdd: 'admin:whitelist-add',
      adminWhitelistRemove: 'admin:whitelist-remove',
    });
  });

  it('exposes window controls and drag start as fire-and-forget commands', async () => {
    const bridge = createTauriBridge();
    bridge.windowMinimize();
    bridge.windowToggleMaximize();
    bridge.windowClose();
    bridge.windowStartDragging();
    expect(invoke.mock.calls.map((call) => call[0])).toEqual([
      'window_minimize',
      'window_toggle_maximize',
      'window_close',
      'window_start_dragging',
    ]);
    invoke.mockRejectedValueOnce(new Error('boom'));
    expect(() => bridge.windowClose()).not.toThrow();
  });

  it('delivers Tauri event payloads and unsubscribes', async () => {
    const bridge = createTauriBridge();
    const launchStates: unknown[] = [];
    const stops: Array<() => void> = [];

    stops.push(bridge.onLaunchEvent((state) => launchStates.push(state)));
    stops.push(bridge.onLog(() => undefined));
    stops.push(bridge.onServerEvent(() => undefined));
    stops.push(bridge.onStats(() => undefined));
    stops.push(bridge.onWindowMaximized(() => undefined));
    await vi.waitFor(() => expect(listen).toHaveBeenCalledTimes(5));
    expect(listen.mock.calls.map((call) => call[0])).toEqual([
      CHANNELS.launchEvent,
      CHANNELS.logEvent,
      CHANNELS.serverEvent,
      CHANNELS.statsEvent,
      CHANNELS.windowMaximizedEvent,
    ]);

    listeners.get(CHANNELS.launchEvent)?.forEach((handler) => handler({ payload: { status: 'running' } }));
    expect(launchStates).toEqual([{ status: 'running' }]);

    stops.forEach((stop) => stop());
    expect(listeners.get(CHANNELS.launchEvent)?.size ?? 0).toBe(0);
  });

  it('installs the bridge on window.aura', async () => {
    const target = globalThis as unknown as { window?: { aura?: unknown } };
    const previous = target.window;
    target.window = {};
    try {
      const { installAuraBridge } = await import('../src/app/bridge');
      installAuraBridge();
      expect(target.window.aura).toBeTruthy();
    } finally {
      target.window = previous;
    }
  });
});
