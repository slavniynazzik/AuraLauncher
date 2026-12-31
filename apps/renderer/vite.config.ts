import { fileURLToPath, URL } from 'node:url';
import { defineConfig, type Plugin } from 'vite';
import vue from '@vitejs/plugin-vue2';

/**
 * Injects a strict Content-Security-Policy. The WebView fetches project icons, screenshots and requested translations. Other
 * API traffic lives in the Rust core, and Tauri IPC uses
 * only the local IPC protocol (`ipc:` / `http://ipc.localhost` on Windows).
 * Keep in sync with `app.security.csp` / `devCsp` in `tauri.conf.json`.
 */
function cspPlugin(): Plugin {
  return {
    name: 'aura-csp',
    transformIndexHtml(html, ctx) {
      const dev = Boolean(ctx.server);
      const ipc = "ipc: http://ipc.localhost";
      const policy = [
        "default-src 'self'",
        dev ? "script-src 'self' 'unsafe-inline'" : "script-src 'self'",
        "style-src 'self' 'unsafe-inline'",
        "img-src 'self' data: https://cdn.modrinth.com",
        "font-src 'self' data:",
        dev
          ? `connect-src 'self' https://translate.googleapis.com/translate_a/single ${ipc} ws://localhost:5173 http://localhost:5173`
          : `connect-src 'self' https://translate.googleapis.com/translate_a/single ${ipc}`,
        "object-src 'none'",
        "base-uri 'none'",
        "form-action 'none'",
        "frame-src 'none'",
      ].join('; ');
      return html.replace('__AURA_CSP__', policy);
    },
  };
}

/**
 * Vuetify's modular ESM build (vuetify/lib) imports its SASS sources per
 * component. We ship the prebuilt vuetify.min.css instead, so every SASS import
 * that originates inside vuetify/lib is replaced with an empty module.
 */
function vuetifyCssOnly(): Plugin {
  const STUB = '\0aura-vuetify-style-stub';
  return {
    name: 'aura-vuetify-css-only',
    enforce: 'pre',
    resolveId(source, importer) {
      if (importer && /[\\/]vuetify[\\/]lib[\\/]/.test(importer) && /\.(sass|scss)$/.test(source)) {
        return STUB;
      }
      return null;
    },
    load(id) {
      return id === STUB ? '' : null;
    },
  };
}

export default defineConfig({
  base: './',
  plugins: [vuetifyCssOnly(), vue(), cspPlugin()],
  resolve: {
    alias: {
      '@': fileURLToPath(new URL('./src', import.meta.url)),
    },
  },
  server: {
    port: 5173,
    strictPort: true,
  },
  // Serve vuetify/lib as source in dev so vuetifyCssOnly() can stub its SASS
  // imports; the esbuild dep optimizer would otherwise hide them from the plugin.
  optimizeDeps: {
    exclude: ['vuetify/lib', 'vuetify/lib/components'],
  },
  build: {
    outDir: 'dist',
    emptyOutDir: true,
    target: 'chrome156',
    sourcemap: false,
    chunkSizeWarningLimit: 1500,
  },
});
