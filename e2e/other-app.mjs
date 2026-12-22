/** 캐릭터 말고 다른 앱을 화면 맨 앞에 두는 도구. 앱 감지를 확인할 때 쓴다. */
import { execFile, spawn } from 'node:child_process';
import { once } from 'node:events';
import { promisify } from 'node:util';
import { Desktop, cannotUseDesktop } from './desktop.mjs';

const run = promisify(execFile);
const WINDOWS = process.platform === 'win32';

/** 테스트를 돌릴 수 없는 이유. 돌릴 수 있으면 `false`다. */
export const cannotUseOtherApp = () => !WINDOWS && cannotUseDesktop();

/**
 * 앱을 띄우고 앞으로 가져올 수 있게 한다.
 *
 * - `env`: 같은 화면에 다른 앱을 띄우는 환경 변수
 * - `name`: 설정 창의 목록에 나오는 이름
 * - `focus`: 앞으로 가져오고 입력을 한 번 만든다. 입력이 오래 없으면 자리를 비운 것으로 본다.
 */
export const openOtherApp = () => (WINDOWS ? openOnWindows() : openOnDesktop());

async function openOnWindows() {
  const child = spawn('charmap.exe', { stdio: 'ignore' });
  await once(child, 'spawn');
  const script = `
    $shell = New-Object -ComObject WScript.Shell
    while (-not $shell.AppActivate(${child.pid})) { Start-Sleep -Milliseconds 200 }
    $shell.SendKeys('{F15}')`;
  return {
    env: {},
    // 실행 파일의 설명이라 언어마다 다르다.
    name: /character map|문자표/i,
    focus: () => run('powershell', ['-NoProfile', '-Command', script], { timeout: 20_000 }),
    close: () => child.kill(),
  };
}

/** 함께 도는 다른 테스트의 창이 앞으로 나오지 않게 화면을 따로 쓴다. */
async function openOnDesktop() {
  const desktop = await Desktop.start();
  const { id } = await desktop.openWindow({ x: 0, y: 0, width: 200, height: 100 });
  return {
    env: desktop.env,
    name: /xmessage/i,
    focus: async () => {
      await desktop.xdotool('windowactivate', '--sync', id);
      await desktop.xdotool('mousemove_relative', 1, 0);
    },
    close: () => desktop.close(),
  };
}
