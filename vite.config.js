import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import corners from './vite.corners.js';

export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  css: { postcss: { plugins: [corners] } },
  server: { port: 1420, strictPort: true },
  build: { target: 'es2022', chunkSizeWarningLimit: 600 },
});
