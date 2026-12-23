/** 이 PC에 저장하는 것과 설정 창에서 다루는 방법. */
import assert from 'node:assert/strict';
import { after, before, test } from 'node:test';
import { TestApp } from './app.mjs';
import { startMockServer } from './mock-openai-server.mjs';

let app;
let server;

before(async () => {
  server = await startMockServer();
  app = await TestApp.launch();
});
after(async () => {
  await app?.close();
  await server?.close();
});

/** 설정 창에 보이는 글 */
const page = () => app.session.run(() => document.querySelector('main').innerText);
const shows = (text) => app.session.waitFor(`"${text}"`, async () => (await page()).includes(text));

test('설정을 연달아 눌러도 창은 하나만 뜬다', async () => {
  await app.session.run(() => {
    const open = () => window.__TAURI_INTERNALS__.invoke('open_settings', { tab: null });
    return Promise.all([open(), open(), open()]).then(() => null);
  });
  assert.equal((await app.session.windows()).length, 2);
  await app.session.switchToWindow('settings.html');
  await shows('캐릭터');
});

test('정보 탭에서 저장하는 곳과 밖으로 나가는 정보를 알려 준다', async () => {
  await app.settings('about');
  await shows(app.dataDir);
  assert.match(await page(), /체험 모드라서 아무것도 보내지 않아요/);
  await app.connect(server);
  await app.settings('about');
  await shows('대화와 관련 기억은 이 PC 안에서만 처리되고');
});

test('지난 대화를 다시 보고, 모두 지우면 모델에도 보내지 않는다', async () => {
  await app.say('합격했어요');
  await app.reply('저도 같이 기뻐요');
  await app.settings('history');
  await shows('합격했어요');
  await shows('저도 같이 기뻐요');

  await (await app.session.button('모두 지우기')).click();
  await shows('되돌릴 수 없어요');
  await (await app.session.button('모두 지우기')).click();
  await shows('아직 나눈 대화가 없어요');

  await app.say('안녕하세요');
  await app.reply('정말 잘됐네요');
  const sent = JSON.stringify(server.chats.at(-1).body.messages);
  assert.ok(sent.includes('안녕하세요') && !sent.includes('합격했어요'), sent);
});

test('설정에서 크기를 바꾸면 바로 커지고, 다시 켜도 그대로다', async () => {
  const size = () => app.session.run(() => [window.innerWidth, window.innerHeight]);
  await app.character();
  assert.deepEqual(await size(), [340, 600]);
  await app.configure({ window: { scale: 1.5 } });
  await app.character();
  await app.session.waitFor('커지기', async () => String(await size()) === '460,720');
  await app.restart();
  assert.deepEqual(await size(), [460, 720]);
});
