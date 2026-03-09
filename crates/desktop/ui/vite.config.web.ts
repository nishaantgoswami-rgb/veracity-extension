/**
 * Vite config for the standalone web build.
 *
 * Usage:
 *   VITE_API_URL=https://api.veracity.life bun run build:web
 *
 * Env vars (set in .env or at build time):
 *   VITE_API_URL      - API server base URL (default: http://localhost:3000)
 *   VITE_GOTRUE_URL   - GoTrue base URL (default: resolved from VITE_API_URL + /auth/gotrue)
 */
import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';

export default defineConfig({
  plugins: [svelte()],

  build: {
    target: ['es2022', 'chrome110', 'safari16'],
    minify: 'esbuild',
    sourcemap: false,
    outDir: 'dist/web',
  },

  // Remove Tauri-specific settings
  clearScreen: false,
});
