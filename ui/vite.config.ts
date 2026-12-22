import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'

// https://vite.dev/config/
export default defineConfig({
  plugins: [react()],
  cacheDir: '../.local/vite',
  build: { outDir: '../.local/dist', emptyOutDir: true },
  server: { port: 5173, strictPort: true },
})
