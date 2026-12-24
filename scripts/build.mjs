import { spawn } from 'node:child_process';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { resolveTauriToolchain } from './tauri-env.mjs';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const appDir = join(root, 'apps', 'desktop');
const cli = join(root, 'node_modules', '@tauri-apps', 'cli', 'tauri.js');

const { cross, env, extraArgs } = resolveTauriToolchain(process.env);
const passthrough = process.argv.slice(2);
const args = [cli, 'build', ...extraArgs, ...passthrough];

console.log(`[build] tauri build${cross ? ' (cargo-xwin + llvm-mingw, x86_64-pc-windows-msvc)' : ''}…`);
console.log('[build] beforeBuildCommand собирает renderer (Vite), затем Rust-ядро и NSIS-установщик.');

const child = spawn(process.execPath, args, {
  cwd: appDir,
  stdio: 'inherit',
  env,
});

child.on('error', (error) => {
  console.error('[build] ошибка запуска tauri:', error);
  process.exit(1);
});
child.on('exit', (code, signal) => {
  if (signal) {
    process.kill(process.pid, signal);
    return;
  }
  process.exit(code ?? 1);
});
