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

test('기본 음성으로 읽어 주거나, 한국어 음성이 없으면 이유를 알리고 글로 답한다', async (t) => {
  await app.say('안녕하세요');
  await app.reply('이렇게 이야기 나누니까 좋네요');
  const { frames } = await app.watchMouth();
  const bubble = await app.bubble();
  const spoke = frames.length > 1;
  assert.ok(spoke || bubble.includes('한국어 음성'), `${frames} / ${bubble}`);
  t.diagnostic(`참고: ${spoke ? '소리 내어 읽었다' : '한국어 음성이 없어서 글로만 답했다'}`);
});

test('소리를 재생하는 동안 입이 움직이고 끝나면 다문다', async () => {
  await app.connect(server);
  await app.say('합격했어요');
  await app.reply('저도 같이 기뻐요');
  const { frames, closed } = await app.watchMouth();
  assert.deepEqual(frames, [0, 1, 2]);
  assert.ok(closed);
  assert.equal(server.speeches.at(-1).body.input, '와, 정말 잘됐네요! 저도 같이 기뻐요.');
});

test('음성 서버가 실패해도 글로 대화가 이어진다', async () => {
  server.failNextSpeechWith(500);
  await app.say('그냥 그래요');
  await app.reply('음성 서버에 문제가 생겼거나');
  const text = await app.reply('듣고 있어요');
  assert.match(text, /글로는 계속 대화할 수 있어요/);
  await app.say('안녕');
  await app.reply('저도 같이 기뻐요');
});

test('소리를 끄면 음성을 요청하지 않는다', async () => {
  await app.configure({ tts: { provider: 'off' } });
  const before = server.speeches.length;
  await app.say('안녕');
  await app.reply('저도 같이 기뻐요');
  await new Promise((resolve) => setTimeout(resolve, 300));
  assert.equal(server.speeches.length, before);
});
