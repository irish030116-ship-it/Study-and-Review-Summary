import assert from 'node:assert/strict';
import { readdirSync, readFileSync, statSync } from 'node:fs';
import path from 'node:path';
import { after, before, test } from 'node:test';
import { TestApp } from './app.mjs';
import { startMockServer } from './mock-openai-server.mjs';

let app;
let server;

before(async () => {
  server = await startMockServer();
  app = await TestApp.launch();
  await app.connect(server);
});
after(async () => {
  await app?.close();
  await server?.close();
});

const sentImages = () =>
  server.chats
    .flatMap(({ body }) => body.messages)
    .flatMap(({ content }) => (Array.isArray(content) ? content : []))
    .filter(({ type }) => type === 'image_url')
    .map(({ image_url: { url } }) => url);

/** 데이터 폴더에 있는 모든 파일. 데이터베이스와 로그가 들어 있다. */
const savedFiles = () =>
  readdirSync(app.dataDir, { recursive: true })
    .map((name) => path.join(app.dataDir, name))
    .filter((file) => statSync(file).isFile());

async function look() {
  await app.openInput();
  await (await app.session.button('화면 보여 주기')).click();
  await app.session.waitForElement('.screen-card img');
}

test('켜기 전에는 버튼도 없고, 명령을 직접 불러도 화면을 가져오지 않는다', async () => {
  await app.openInput();
  assert.equal(await app.session.run(() => document.querySelector('.screen-button')), null);
  const code = await app.session.run(() =>
    window.__TAURI_INTERNALS__.invoke('capture_screen').then(
      () => 'captured',
      (error) => error.code,
    ),
  );
  assert.equal(code, 'screen_disabled');
});

test('미리 보고 보여 주기를 눌러야 전송되고, 어디에도 저장하지 않는다', async () => {
  await app.configure({ screen: { enabled: true } });
  await look();
  assert.equal(server.chats.length, 0);
  assert.match(await app.bubble(), /이 PC 안에서만/);

  await (await app.session.button('보여 주기')).click();
  await app.reply('같이 보니까 재미있네요');
  const [image] = sentImages();
  assert.match(image, /^data:image\/jpeg;base64,/);

  const base64 = image.split(',')[1];
  const jpeg = Buffer.from(base64, 'base64');
  const middle = Math.floor(jpeg.length / 2);
  const traces = [jpeg.subarray(middle, middle + 24), Buffer.from(base64.slice(4000, 4040))];
  assert.ok(jpeg.length > 4000);
  for (const file of savedFiles()) {
    const saved = readFileSync(file);
    assert.ok(!traces.some((trace) => saved.includes(trace)), `${path.basename(file)}에 그림이 남았습니다`);
  }
});

test('다음 말에는 그림을 다시 보내지 않는다', async () => {
  await app.say('안녕하세요');
  await app.reply('정말 잘됐네요');
  assert.equal(sentImages().length, 1);
});

test('그만두면 보내지 않는다', async () => {
  await look();
  await (await app.session.button('그만두기')).click();
  await app.session.waitFor('카드 닫힘', async () => (await app.bubble()) === '');
  assert.equal(sentImages().length, 1);
});

test('이미지를 볼 수 없는 모델이면 이유를 알려 준다', async () => {
  server.answerNextWith({
    status: 400,
    body: { error: { message: 'this model does not support image input' } },
  });
  await look();
  await (await app.session.button('보여 주기')).click();
  await app.reply('화면 이미지를 볼 수 없는 것 같아요');
});
