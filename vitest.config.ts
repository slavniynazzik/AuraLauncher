import { fileURLToPath, URL } from 'node:url';
import { defineConfig } from 'vitest/config';

const pkg = (name: string) => fileURLToPath(new URL(`./packages/${name}/src/index.ts`, import.meta.url));

export default defineConfig({
  resolve: {
    alias: {
      '@aura/shared': pkg('shared'),
      '@aura/downloader': pkg('downloader'),
      '@aura/minecraft-core': pkg('minecraft-core'),
      '@aura/java': pkg('java'),
      '@aura/authlib': pkg('authlib'),
      '@aura/auth': pkg('auth'),
      '@aura/mock-backend': pkg('mock-backend'),
    },
  },
  test: {
    include: ['packages/*/test/**/*.test.ts', 'apps/*/test/**/*.test.ts'],
    environment: 'node',
    testTimeout: 20_000,
  },
});
