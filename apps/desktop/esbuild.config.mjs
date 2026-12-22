import { build, context } from 'esbuild';
import { copyFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));

/** @param {{ dev?: boolean }} [opts] */
export function createBuildOptions({ dev = false } = {}) {
  /** @type {import('esbuild').BuildOptions} */
  const shared = {
    absWorkingDir: here,
    bundle: true,
    platform: 'node',
    target: 'node24',
    format: 'cjs',
    sourcemap: true,
    external: ['electron'],
    logLevel: 'info',
    define: { 'process.env.NODE_ENV': JSON.stringify(dev ? 'development' : 'production') },
  };
  return [
    { ...shared, entryPoints: ['src/main/index.ts'], outfile: 'dist/main.cjs' },
    { ...shared, entryPoints: ['src/preload/index.ts'], outfile: 'dist/preload.cjs' },
  ];
}

export async function buildDesktop({ dev = false } = {}) {
  await Promise.all(createBuildOptions({ dev }).map((options) => build(options)));
  // Window icon for the unpackaged/dev run; the packaged exe gets it from electron-builder.
  await copyFile(join(here, 'build', 'icon.ico'), join(desktopDist, 'icon.ico'));
}

/**
 * Starts esbuild watch mode. `onRebuild` is called after every successful rebuild.
 * @param {() => void} [onRebuild]
 */
export async function watchDesktop(onRebuild) {
  const contexts = await Promise.all(
    createBuildOptions({ dev: true }).map((options) =>
      context({
        ...options,
        logLevel: 'warning',
        plugins: [
          {
            name: 'aura-notify',
            setup(pluginBuild) {
              // The first onEnd is the initial build; only react to actual rebuilds.
              let initial = true;
              pluginBuild.onEnd((result) => {
                if (initial) {
                  initial = false;
                  return;
                }
                if (result.errors.length === 0) onRebuild?.();
              });
            },
          },
        ],
      }),
    ),
  );
  await Promise.all(contexts.map((ctx) => ctx.watch()));
  return contexts;
}

export const desktopDist = join(here, 'dist');
