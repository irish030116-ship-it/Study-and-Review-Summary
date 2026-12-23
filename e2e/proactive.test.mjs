import assert from 'node:assert/strict';
import { after, before, test } from 'node:test';
import { setTimeout as sleep } from 'node:timers/promises';
import { TestApp } from './app.mjs';
import { cannotUseDesktop, startDesktop } from './desktop/index.mjs';
import { startMockServer } from './mock-openai-server.mjs';

const skip = cannotUseDesktop();

let app;
let desktop;
let other;
let server;

before(async () => {
  if (skip) return;
  server = await startMockServer();
  // 함께 도는 다른 테스트의 창이 앞으로 나오지 않게 화면을 따로 쓴다.
  desktop = await startDesktop();
  other = await desktop.openApp();
  // 1초를 1분으로 센다.
  app = await TestApp.launch({ COMPANION_CLOCK_SPEED: '60', ...desktop.env });
});
after(async () => {
  await app?.close();
  desktop?.close();
  await server?.close();
});

const timesSpoken = () => app.logs().split('먼저 말을 걸었습니다').length - 1;
const status = () => app.session.run(() => window.__TAURI_INTERNALS__.invoke('proactive_status'));

test('꺼 두면 어떤 앱을 쓰는지 확인하지 않는다', { skip }, async () => {
  await app.configure({ proactive: { enabled: false } });
  await other.use();
  await sleep(1000);
  assert.deepEqual((await status()).apps, []);
});

test('같은 앱을 오래 쓰면 한 번 말을 걸고 쿨다운 동안 조용하다', { skip }, async () => {
  await app.configure({
    proactive: {
      enabled: true,
      frequency: 'custom',
      customThresholdMinutes: 2,
      customCooldownMinutes: 6,
      speakAloud: false,
    },
  });
  await app.character();
  await other.use();
  const first = await app.session.waitFor('먼저 거는 말', app.bubble);
  const spokenAt = performance.now();
  assert.equal(timesSpoken(), 1);

  await app.settings('proactive');
  const { apps } = await status();
  assert.ok(
    apps.some(({ name, seconds }) => other.name.test(name) && seconds >= 60),
    JSON.stringify(apps),
  );
  await other.use();

  // 쿨다운이 끝난 다음에야 다시 말을 걸고, 같은 말을 되풀이하지 않는다.
  await app.session.waitFor('두 번째 말', () => timesSpoken() === 2, { timeoutMs: 15_000 });
  const rested = performance.now() - spokenAt;
  assert.ok(rested > 5_000, `${Math.round(rested)}ms 만에 다시 말함`);
  await app.character();
  const second = await app.bubble();
  assert.notEqual(second, first);
});

const windowsOnly = skip || (process.platform !== 'win32' && '전체 화면인지는 Windows에서만 본다');

test('전체 화면으로 쓰는 앱에는 말을 걸지 않는다', { skip: windowsOnly }, async () => {
  // 설정 창이 앞으로 나오므로 다른 앱을 누르기 전에 바꾼다.
  await app.configure({ proactive: { customCooldownMinutes: 1 } });
  // 다른 앱은 왼쪽 위에, 캐릭터는 오른쪽 아래에 있어서 비켜 누른다.
  const spot = { x: desktop.size.width - 300, y: 200 };
  const fullScreen = await desktop.openWindow({ x: 0, y: 0, ...desktop.size });
  await desktop.click(spot);
  const spoken = timesSpoken();
  await sleep(5_000);
  const [used] = (await status()).apps.filter(({ active }) => active);
  assert.ok(used?.seconds >= 180, `앞에 있는 앱을 쓴 시간: ${used?.seconds}초`);
  assert.equal(timesSpoken(), spoken);

  // 같은 앱의 작은 창으로 돌아오면 바로 말을 건다.
  await desktop.closeWindow(fullScreen);
  await app.session.waitFor('창 닫기', async () => (await desktop.window('behind')) === null);
  await desktop.openWindow({ x: spot.x - 100, y: spot.y - 100, width: 200, height: 200 });
  await desktop.click(spot);
  await app.session.waitFor('작은 창에서 거는 말', () => timesSpoken() > spoken);
});

test('설정에서 미리 볼 수 있다', { skip }, async () => {
  await app.configure({ proactive: { enabled: true, frequency: 'rare' } });
  const spoken = timesSpoken();
  await app.settings('proactive');
  await (await app.session.button('지금 말 걸어 보기')).click();
  await app.character();
  await app.session.waitFor('미리 보기', app.bubble);
  // 미리 본 것은 진짜로 말을 건 것으로 치지 않는다.
  assert.equal(timesSpoken(), spoken);
});

test('켰을 때만 대화 모델로 문장을 만들고, 앱 이름을 보낸다', { skip }, async () => {
  await app.connect(server);
  await app.settings('proactive');
  await (await app.session.button('지금 말 걸어 보기')).click();
  await app.character();
  await app.session.waitFor('준비된 말', app.bubble);
  assert.equal(server.chats.length, 0);

  await app.configure({ proactive: { useLlm: true } });
  await app.settings('proactive');
  await (await app.session.button('지금 말 걸어 보기')).click();
  await app.character();
  await app.reply('저 방금 구름 모양 구경했어요');
  assert.equal(await app.expression(), 'surprise');
  assert.match(server.chats.at(-1).body.messages.at(-1).content, /네가 먼저 말을 건다/);
});
