import path from 'node:path';
import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite';

export default defineConfig(({ mode }) => ({
  build: {
    rollupOptions: {
      input: {
        app: path.resolve(import.meta.dirname, 'index.html'),
        companion: path.resolve(import.meta.dirname, 'companion.html'),
        ...(mode === 'lab' ? { design: path.resolve(import.meta.dirname, 'design-lab.html') } : {}),
      },
      output: {
        // A group takes its modules' dependencies with it, so the graph views' group would
        // otherwise carry React and the store library and load with the first paint. The
        // higher priority keeps those in their own chunk; the graph chunk then loads lazily.
        codeSplitting: {
          groups: [
            {
              name: 'vendor-react',
              test: /node_modules[\\/](react|react-dom|scheduler|zustand|use-sync-external-store)[\\/]/,
              priority: 20,
            },
            {
              name: 'vendor-xyflow',
              test: /node_modules[\\/](@xyflow|@dagrejs)[\\/]/,
              priority: 10,
            },
          ],
        },
      },
    },
  },

  worker: { format: 'es' },
  plugins: [react(), tailwindcss()],
  resolve: {
    alias: [
      {
        find: /^shiki$/,
        replacement: path.resolve(import.meta.dirname, './src/lib/highlighter-bundle.ts'),
      },
      { find: '@', replacement: path.resolve(import.meta.dirname, './src') },
    ],
  },
  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  // 1. prevent vite from obscuring rust errors
  clearScreen: false,
  // 2. tauri expects a fixed port, fail if that port is not available
  server: {
    watch: { ignored: ['**/src-tauri/**'] },
    port: 5173,
    strictPort: true,
    host: true,
  },
}));
