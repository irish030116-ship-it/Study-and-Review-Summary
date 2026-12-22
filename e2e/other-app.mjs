/** 캐릭터 말고 다른 앱을 화면 맨 앞에 두는 도구. 앱 감지를 확인할 때 쓴다. */
import { execFile, spawn } from 'node:child_process';
import { promisify } from 'node:util';

const run = promisify(execFile);
const WINDOWS = process.platform === 'win32';

/** 앞으로 가져오고 입력을 한 번 만든다. 입력이 오래 없으면 자리를 비운 것으로 보기 때문이다. */
const WINDOWS_FOCUS = (pid) => `
  $shell = New-Object -ComObject WScript.Shell
  while (-not $shell.AppActivate(${pid})) { Start-Sleep -Milliseconds 200 }
  $shell.SendKeys('{F15}')`;

async function focus(pid) {
  if (WINDOWS) {
    await run('powershell', ['-NoProfile', '-Command', WINDOWS_FOCUS(pid)], { timeout: 20_000 });
    return;
  }
  const search = ['search', '--sync', '--onlyvisible', '--class', 'xmessage'];
  await run('xdotool', [...search, 'windowactivate', '--sync'], { timeout: 5_000 });
  await run('xdotool', ['mousemove_relative', '1', '0']);
}

export async function openOtherApp() {
  const [command, args] = WINDOWS ? ['charmap.exe', []] : ['xmessage', ['other app']];
  const child = spawn(command, args, { stdio: 'ignore' });
  await new Promise((resolve, reject) => {
    child.once('spawn', resolve);
    child.once('error', reject);
  });
  return {
    /** 목록에 나오는 이름. Windows에서는 실행 파일의 설명이라 언어마다 다르다. */
    name: WINDOWS ? /character map|문자표/i : /xmessage/i,
    focus: () => focus(child.pid),
    close: () => child.kill(),
  };
}
