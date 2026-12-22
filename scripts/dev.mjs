import { spawn } from 'node:child_process';
import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { createServer } from 'vite';
import { buildDesktop, watchDesktop } from '../apps/desktop/esbuild.config.mjs';

const require = createRequire(import.meta.url);
const electronBinary = require('electron');
const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const rendererDir = join(root, 'apps', 'renderer');
const mainEntry = join(root, 'apps', 'desktop', 'dist', 'main.cjs');

/** @type {import('node:child_process').ChildProcess | null} */
let electron = null;
let restarting = false;
let restartTimer = null;
let shuttingDown = false;
let serverUrl = '';

function startElectron() {
  if (shuttingDown || !serverUrl) return;
  electron = spawn(electronBinary, [mainEntry], {
    cwd: root,
    stdio: 'inherit',
    env: { ...process.env, VITE_DEV_SERVER_URL: serverUrl, ELECTRON_ENABLE_LOGGING: '1' },
  });
  electron.on('exit', (code) => {
    if (restarting || shuttingDown) return;
    console.log(`[dev] Electron завершился (код ${code ?? 'null'}), выходим.`);
    void shutdown(code ?? 0);
  });
}

function stopElectron() {
  return new Promise((resolve) => {
    if (!electron || electron.killed) {
      resolve();
      return;
    }
    const proc = electron;
    electron = null;
    const timer = setTimeout(() => {
      try {
        proc.kill();
      } catch {
        /* already gone */
      }
      resolve();
    }, 3000);
    proc.once('exit', () => {
      clearTimeout(timer);
      resolve();
    });
    proc.kill();
  });
}

async function restartElectron() {
  if (restarting) return;
  restarting = true;
  try {
    await stopElectron();
    startElectron();
  } finally {
    restarting = false;
  }
}

function scheduleRestart() {
  if (shuttingDown) return;
  if (restartTimer) clearTimeout(restartTimer);
  restartTimer = setTimeout(() => {
    restartTimer = null;
    console.log('[dev] main/preload пересобраны — перезапускаем Electron');
    void restartElectron();
  }, 250);
}

async function shutdown(code = 0) {
  if (shuttingDown) return;
  shuttingDown = true;
  if (restartTimer) clearTimeout(restartTimer);
  restarting = true;
  await stopElectron();
  process.exit(code);
}

async function main() {
  const server = await createServer({
    root: rendererDir,
    configFile: join(rendererDir, 'vite.config.ts'),
    mode: 'development',
    server: { port: 5173, strictPort: true },
  });
  await server.listen();
  serverUrl = server.resolvedUrls?.local?.[0] ?? 'http://localhost:5173/';
  console.log(`[dev] renderer: ${serverUrl}`);

  await buildDesktop({ dev: true });
  await watchDesktop(scheduleRestart);
  startElectron();

  process.on('SIGINT', () => void shutdown(0));
  process.on('SIGTERM', () => void shutdown(0));
}

main().catch((error) => {
  console.error('[dev] ошибка:', error);
  process.exit(1);
});
