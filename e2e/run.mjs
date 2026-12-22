// E2E를 돌린다. 실행: npm run e2e, 일부만 돌리려면 npm run e2e -- e2e/chat.test.mjs
import { spawnSync } from 'node:child_process';

// Windows에서는 모두 한 화면을 써서, 다른 테스트가 연 창이 앞을 가리지 않게 차례로 돌린다.
const concurrency = process.platform === 'win32' ? 1 : 3;
const wanted = process.argv.slice(2);
const files = wanted.length > 0 ? wanted : ['e2e/*.test.mjs'];
const command = [process.execPath, '--test', `--test-concurrency=${concurrency}`, ...files];

// 화면이 없는 Linux 서버에는 세션 버스도 없다. 그대로 두면 앱을 켤 때마다 버스가 하나씩 생겨서 남는다.
if (process.platform === 'linux' && !process.env.DBUS_SESSION_BUS_ADDRESS) {
  command.unshift('dbus-run-session', '--');
}

const { status, error } = spawnSync(command[0], command.slice(1), { stdio: 'inherit' });
if (error) throw error;
process.exitCode = status ?? 1;
