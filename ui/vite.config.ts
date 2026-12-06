import { readFileSync } from 'node:fs'
import vue from '@vitejs/plugin-vue'
import { defineConfig } from 'vite'

// One version for every form of the app: the one release tags must match.
const tauriConfig = new URL('../src-tauri/tauri.conf.json', import.meta.url)
const { version } = JSON.parse(readFileSync(tauriConfig, 'utf8')) as { version: string }

export default defineConfig({
  plugins: [vue()],
  define: {
    __APP_VERSION__: JSON.stringify(version),
  },
  base: '/',
  build: {
    outDir: '../dist',
    emptyOutDir: true,
  },
  server: {
    host: '0.0.0.0',
    port: 1420,
    strictPort: true,
    proxy: {
      '/api': 'http://localhost:5174',
      '/health': 'http://localhost:5174',
    },
  },
})
