import { fileURLToPath, URL } from 'node:url';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  resolve: {
    alias: {
      '@aura/shared': fileURLToPath(new URL('./packages/shared/src/index.ts', import.meta.url)),
    },
  },
  test: {
    include: ['packages/shared/test/**/*.test.ts', 'apps/renderer/test/**/*.test.ts'],
    environment: 'node',
    testTimeout: 20_000,
  },
});
