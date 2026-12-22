import { cp, rm } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { build as viteBuild } from 'vite';
import { buildDesktop } from '../apps/desktop/esbuild.config.mjs';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const rendererDir = join(root, 'apps', 'renderer');
const rendererDist = join(rendererDir, 'dist');
const desktopDist = join(root, 'apps', 'desktop', 'dist');
const targetRenderer = join(desktopDist, 'renderer');

async function main() {
  const started = Date.now();
  console.log('[build] renderer…');
  await viteBuild({
    root: rendererDir,
    configFile: join(rendererDir, 'vite.config.ts'),
    mode: 'production',
    logLevel: 'warn',
  });

  console.log('[build] copying renderer → apps/desktop/dist/renderer');
  await rm(targetRenderer, { recursive: true, force: true });
  await cp(rendererDist, targetRenderer, { recursive: true });

  console.log('[build] electron main/preload…');
  await buildDesktop({ dev: false });

  console.log(`[build] готово за ${((Date.now() - started) / 1000).toFixed(1)} с`);
}

main().catch((error) => {
  console.error('[build] ошибка:', error);
  process.exit(1);
});
