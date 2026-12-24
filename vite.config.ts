import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'

const target = 'es2022'

/** `--mode app` makes the one page that comes with the phone app. Everything else a phone shows is on the PC. */
export default defineConfig(({ mode }) => ({
  plugins: [react()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  base: mode === 'app' ? './' : '/',
  // the libraries for creations are handed out by the PC, so the app doesn't carry them too
  publicDir: mode === 'app' ? false : 'public',
  build: mode === 'app'
    ? { target, outDir: 'android/app/src/main/assets/start', emptyOutDir: true, rolldownOptions: { input: 'start.html' } }
    : { target, chunkSizeWarningLimit: 1500 },
}))
