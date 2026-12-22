import path from 'node:path';
import react from '@vitejs/plugin-react';
import { defineConfig } from 'vitest/config';

const fromRoot = (file: string) => path.resolve(import.meta.dirname, file);

export default defineConfig({
  plugins: [react()],
  // Rust 컴파일 오류가 화면에서 지워지지 않게 한다.
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    watch: { ignored: ['**/src-tauri/**', '**/crates/**', '**/target/**'] },
  },
  build: {
    // Windows는 WebView2(Chromium), 개발용 Linux는 WebKitGTK에서 실행된다.
    target: ['chrome120', 'safari17'],
    rolldownOptions: {
      input: {
        character: fromRoot('index.html'),
        settings: fromRoot('settings.html'),
      },
    },
  },
  test: {
    environment: 'jsdom',
    include: ['src/**/*.test.{ts,tsx}'],
    setupFiles: ['src/test/setup.ts'],
    restoreMocks: true,
  },
});
