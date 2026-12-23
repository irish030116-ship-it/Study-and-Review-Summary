import * as linux from './linux.mjs';
import * as windows from './windows.mjs';

/** 테스트를 돌릴 수 없는 이유. 돌릴 수 있으면 `false`라서 `skip`에 바로 넣을 수 있다. */
export function cannotUseDesktop({ scale = 1 } = {}) {
  if (process.platform === 'win32') return windows.cannotUse({ scale });
  if (process.platform === 'linux') return linux.cannotUse();
  return 'Windows와 Linux에서만 돌린다';
}

/** `scale`은 화면 배율이다. Windows에서는 지금 쓰는 배율을 그대로 쓴다. */
export const startDesktop = (options) =>
  process.platform === 'win32' ? windows.WindowsDesktop.start() : linux.LinuxDesktop.start(options);
