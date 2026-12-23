import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { copyFileSync, mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { after, before, test } from 'node:test';
import { promisify } from 'node:util';
import { TestApp } from './app.mjs';
import { HEARD, speechWav, startMockServer } from './mock-openai-server.mjs';

/** 가상 마이크로 WAV 파일을 흘려보내는 명령. 없으면 마이크가 필요한 테스트를 건너뛴다. */
const PLAY = process.env.E2E_MIC_PLAYER?.split(' ');
/** whisper.cpp가 시험용으로 배포하는 빈 모델(for-tests-ggml-*.bin) */
const EMPTY_MODEL = process.env.E2E_WHISPER_MODEL;

let app;
let server;
let voice;

before(async () => {
  server = await startMockServer();
  app = await TestApp.launch();
  voice = path.join(app.dataDir, 'voice.wav');
  writeFileSync(voice, speechWav(1.6));
});
after(async () => {
  await app?.close();
  await server?.close();
});

/** 마이크 버튼을 누르고 듣기 시작할 때까지 기다린다. 시작하지 못하면 캐릭터가 말한 이유를 알려 준다. */
async function startListening() {
  await app.talk();
  try {
    await app.session.waitForElement('[data-stage="listening"]');
  } catch {
    assert.fail(`듣지 못함: ${await app.bubble()}`);
  }
}

const speak = () => promisify(execFile)(PLAY[0], [...PLAY.slice(1), voice]);

test('음성 인식을 쓸 수 없으면 이유를 알리고 글로 이어서 대화한다', async () => {
  await app.talk();
  await app.reply('음성 인식 모델을 아직 내려받지 않았어요');
  await app.say('안녕하세요');
  await app.reply('이렇게 이야기 나누니까 좋네요');
});

test('마이크로 말하면 알아듣고 답한다', { skip: !PLAY }, async () => {
  await app.connect(server);
  await startListening();
  await speak();
  const bubble = await app.reply('천천히 이야기해 주세요');
  assert.ok(bubble.includes(HEARD), bubble);
  assert.equal(await app.expression(), 'worry');

  const { wav, model, languages } = server.recordings.at(-1);
  assert.deepEqual([model, languages], ['gpt-transcribe', ['ko']]);
  assert.equal(wav.readUInt32LE(24), 16_000);
  // 말한 1.6초의 앞뒤로 0.3초씩만 남기고, 끝나기를 기다린 침묵은 보내지 않는다.
  const seconds = (wav.length - 44) / 32_000;
  assert.ok(seconds > 1.5 && seconds < 2.4, `${seconds}초`);
});

test('듣는 도중에 그만두면 아무것도 보내지 않는다', { skip: !PLAY }, async () => {
  const [recordings, chats] = [server.recordings.length, server.chats.length];
  await startListening();
  await (await app.session.button('말풍선 닫기')).click();
  await app.session.waitFor('말풍선이 닫힘', () =>
    app.session.run(() => document.querySelector('.bubble') === null),
  );
  await speak();
  assert.deepEqual([server.recordings.length, server.chats.length], [recordings, chats]);
});

test('이 PC의 Whisper로 인식한다', { skip: !PLAY || !EMPTY_MODEL }, async () => {
  mkdirSync(path.join(app.dataDir, 'models'), { recursive: true });
  copyFileSync(EMPTY_MODEL, path.join(app.dataDir, 'models', 'ggml-small.bin'));
  await app.configure({ stt: { provider: 'local_whisper' } });
  const recordings = server.recordings.length;
  await app.character();
  await startListening();
  await speak();
  await app.session.waitForElement('[data-stage="transcribing"]');
  // 빈 모델은 제대로 알아듣지 못한다. 인식기가 끝까지 돌고 대화가 이어지는지만 본다.
  await app.session.waitFor(
    '인식이 끝남',
    () => app.session.run(() => document.querySelector('[data-stage]') === null),
    { timeoutMs: 30_000 },
  );
  const bubble = await app.bubble();
  assert.ok(!bubble.includes('글자로 바꾸지 못했어요') && !bubble.includes('시작하지 못했어요'), bubble);
  assert.match(app.logs(), /음성 인식 완료/);
  assert.equal(server.recordings.length, recordings);
  await app.say('안녕');
  await app.reply('저도 같이 기뻐요');
});
