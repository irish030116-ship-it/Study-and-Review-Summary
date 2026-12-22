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

const memoryRow = (content) => `//li[contains(., '${content}')]`;
const lastPrompt = () => server.chats.at(-1).body.messages[0].content;

test('체험 모드에서도 약속을 알아듣고 바로 기억 목록에 보여 준다', async () => {
  await app.say('내일 오후 3시에 치과 예약이 있어요');
  await app.settings('memory');
  await app.session.waitForElement(memoryRow('치과 예약'));
  assert.match(await (await app.session.find(memoryRow('치과 예약'))).text(), /오후 3/);
});

test('연결한 모델이 골라 준 취향을 저장한다', async () => {
  await app.connect(server);
  await app.say('저는 매운 음식을 못 먹어요');
  await app.reply('듣고 있어요');
  await app.say('그리고 재즈를 좋아해요');
  await app.settings('memory');
  await app.session.waitForElement(memoryRow('매운 음식을 못 먹는다'));
  await app.session.waitForElement(memoryRow('재즈를 좋아한다'));
});

test('앱을 다시 켠 뒤에도 기억하고, 지금 말과 관련 있는 기억만 모델에 보낸다', async () => {
  await app.restart();
  await app.say('오늘 저녁 뭐 먹을까요?');
  await app.reply('듣고 있어요');
  assert.match(lastPrompt(), /매운 음식을 못 먹는다/);
  assert.match(lastPrompt(), /치과 예약 - 내일/);
  assert.doesNotMatch(lastPrompt(), /재즈/);
});

test('잡담은 기억을 고르는 요청을 보내지 않는다', async () => {
  const before = server.extractions.length;
  await app.say('안녕! 반가워');
  await app.reply('저도 같이 기뻐요');
  await new Promise((resolve) => setTimeout(resolve, 300));
  assert.equal(server.extractions.length, before);
});

test('기억을 직접 적고 고치고 지울 수 있다', async () => {
  const { session } = app;
  await app.settings('memory');
  await (await session.field('내용')).type('고양이 이름: 나비');
  await (await session.button('기억 추가')).click();
  await session.waitForElement(memoryRow('고양이 이름: 나비'));

  await (await session.button('재즈를 좋아한다 지우기')).click();
  await (await session.waitForElement(`${memoryRow('재즈를 좋아한다')}//button[.='지우기']`)).click();
  await session.waitFor('지워진 기억', async () => {
    const list = await (await session.find('main')).text();
    return !list.includes('재즈');
  });
});

test('기억을 끄면 저장된 기억을 모델에 보내지 않는다', async () => {
  const { session } = app;
  await (await session.field('기억 사용하기')).click();
  await session.waitForElement("//input[@role='switch' and @disabled]");
  await app.say('저녁 뭐 먹지?');
  await app.reply('듣고 있어요');
  assert.doesNotMatch(lastPrompt(), /매운 음식/);
  assert.match(lastPrompt(), /기억 기능을 꺼 두었다/);
});
