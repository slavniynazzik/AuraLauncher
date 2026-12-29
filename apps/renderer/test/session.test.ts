import { afterEach, expect, test, vi } from 'vitest';
import { initApp, state } from '../src/app/store';

const auth = vi.hoisted(() => ({ expired: (_event: {payload: string}) => {} }));
vi.mock('@tauri-apps/api/event', () => ({
  listen: async (name: string, handler: typeof auth.expired) => {
    if (name === 'session-expired') auth.expired = handler;
    return () => {};
  },
}));
const profile = { name: 'Example', uuid: 'test', role: 'admin' };
function setup(refreshSession: () => Promise<unknown>) {
  vi.stubGlobal('window', { aura: {
    bootstrap: async () => ({ ...state, profile, mode: 'http' }),
    onLaunchEvent: vi.fn(), onLog: vi.fn(), onServerEvent: vi.fn(), onStats: vi.fn(),
    onWindowMaximized: vi.fn(), windowIsMaximized: async () => false, refreshSession,
  } });
}
afterEach(() => vi.unstubAllGlobals());

test('rejected session at startup returns to sign in', async () => {
  setup(async () => null);
  await initApp();
  expect(state.bootError).toBe('');
  expect(state.profile).toBeNull();
});
test('network failure preserves profile, expiry clears admin data', async () => {
  setup(async () => { throw new Error('offline'); });
  await initApp();
  expect(state.profile?.name).toBe('Example');
  state.page = 'admin';
  state.adminFiles = { version: '1', files: [] };
  auth.expired({ payload: 'Войдите снова' });
  expect(state.profile).toBeNull();
  expect(state.adminFiles).toBeNull();
  expect(state.page).toBe('home');
  expect(state.loginError).toBe('Войдите снова');
});
