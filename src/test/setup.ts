import '@testing-library/jest-dom/vitest';
import { clearMocks } from '@tauri-apps/api/mocks';
import { cleanup } from '@testing-library/react';
import { afterEach, vi } from 'vitest';

afterEach(async () => {
  vi.useRealTimers();
  cleanup();
  // 화면이 사라지면서 하는 이벤트 구독 해제가 끝난 다음에 가짜 IPC를 치운다.
  await new Promise((resolve) => setTimeout(resolve));
  clearMocks();
});
