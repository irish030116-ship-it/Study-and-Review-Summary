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

test('처음 켤 때만 인사하면서 조작 방법을 알려 준다', async () => {
  assert.match(app.greeting, /모락이에요.*저를 누르면.*오른쪽 클릭.*체험 모드/s);
  await app.restart();
  assert.equal(await app.bubble(), '');
});

test('연결 설정 없이도 체험 모드로 대화하고 표정이 바뀐다', async () => {
  assert.equal(await app.expression(), 'neutral');
  await app.say('안녕하세요! 반가워요');
  await app.reply('이렇게 이야기 나누니까 좋네요');
  assert.equal(await app.expression(), 'joy');
});

test('설정 창에서 서버와 모델과 API 키를 넣으면 그 서버로 대화한다', async () => {
  const { session } = app;
  await app.settings('llm');
  await (await session.waitForElement("//label[contains(., '대화 모델 연결')]")).click();
  const address = await session.field('서버 주소');
  await address.fill(server.url);
  await (await session.field('API 키')).type('test-key-123456');
  await (await session.button('저장')).click();
  await session.waitForElement("//*[contains(text(), '저장한 키를 사용하고 있어요')]");
  await (await session.button('연결 확인')).click();
  await (await session.button('mock-chat')).click();
  await session.waitForElement("//button[normalize-space()='mock-chat' and @aria-pressed='true']");

  await app.say('드디어 시험에 합격했어요');
  await app.reply('저도 같이 기뻐요');
  assert.equal(await app.expression(), 'joy');

  const { authorization, body } = server.chats.at(-1);
  assert.equal(authorization, 'Bearer test-key-123456');
  assert.equal(body.model, 'mock-chat');
  assert.equal(body.stream, true);
  assert.equal(body.messages.at(-1).content, '드디어 시험에 합격했어요');
  assert.match(body.messages[0].content, /모락/);
});

test('답변에 따라 표정이 달라진다', async () => {
  for (const [text, expression] of [
    ['깜짝 놀랄 소식이 있어요', 'surprise'],
    ['너무 졸려요', 'sleepy'],
    ['요즘 힘들어요', 'worry'],
    ['모락이 정말 귀여워요', 'shy'],
    ['그냥 그래요', 'neutral'],
  ]) {
    await app.say(text);
    await app.session.waitFor(`${expression} 표정`, async () => (await app.expression()) === expression);
  }
});

test('오류가 나면 이유를 한국어로 알리고 다시 보낼 수 있다', async () => {
  server.answerNextWith({ status: 401 });
  await app.say('오류가 나는 말');
  await app.reply('API 키가 맞지 않아서');
  await (await app.session.button('다시 보내기')).click();
  await app.reply('듣고 있어요');
});

test('앱을 다시 켜도 설정과 대화가 이어진다', async () => {
  await app.settings('character');
  const name = await app.session.field('이름');
  await name.fill('단풍');
  await (await app.session.field('성격')).click();
  await app.character();
  await app.session.waitForElement("[aria-label='단풍에게 말 걸기']");

  await app.restart();
  await app.session.waitForElement("[aria-label='단풍에게 말 걸기']");
  await app.say('내가 아까 뭐라고 했는지 기억해?');
  await app.reply('듣고 있어요');
  const { messages } = server.chats.at(-1).body;
  assert.ok(messages.some(({ content }) => content.includes('드디어 시험에 합격했어요')));
  assert.match(messages[0].content, /단풍/);
});

test('로그에 대화 원문과 API 키를 남기지 않는다', () => {
  const logs = app.logs();
  assert.match(logs, /LLM 응답 완료/);
  for (const secret of ['합격', '기뻐요', '기억해', 'test-key-123456']) {
    assert.ok(!logs.includes(secret), `로그에 '${secret}'이(가) 있다`);
  }
});
