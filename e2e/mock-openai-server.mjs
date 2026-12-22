/**
 * OpenAI 호환 모의 서버. 테스트와 수동 확인에서 진짜 API나 로컬 LLM 대신 쓴다.
 *
 *   node e2e/mock-openai-server.mjs [포트]
 *
 * - POST /v1/chat/completions : 사용자의 말에 맞는 표정과 대사를 조금씩 보낸다.
 *                               기억을 골라 달라는 요청에는 JSON 배열로 답한다.
 * - GET  /v1/models           : 모델 목록
 *
 * 받은 요청은 `server.chats`와 `server.extractions`에 남겨서 테스트가 무엇이 전송되었는지 확인할 수 있게 한다.
 */
import { createServer } from 'node:http';
import { pathToFileURL } from 'node:url';

const RULES = [
  [/합격|성공|기뻐|안녕/, 'joy', 0.9, '와, 정말 잘됐네요! 저도 같이 기뻐요.'],
  [/깜짝|대박/, 'surprise', 0.9, '앗, 정말요? 깜짝 놀랐어요!'],
  [/졸려|피곤/, 'sleepy', 0.7, '하암, 저도 졸려지네요. 잠깐 쉬어 갈까요?'],
  [/힘들|걱정/, 'worry', 0.8, '많이 힘드셨겠어요. 천천히 이야기해 주세요.'],
  [/귀여워|좋아해/, 'shy', 0.8, '그렇게 말씀하시면 부끄러워요….'],
];

/** 모델이 골라낸 기억이라고 할 내용 */
const MEMORIES = [
  [/매운/, { kind: 'preference', content: '매운 음식을 못 먹는다', due: null, importance: 0.7 }],
  [/재즈/, { kind: 'preference', content: '재즈를 좋아한다', due: null, importance: 0.6 }],
];

const extractFrom = (text) =>
  JSON.stringify(MEMORIES.filter(([pattern]) => pattern.test(text)).map(([, memory]) => memory));

function replyTo(text) {
  const [, expression, intensity, line] = RULES.find(([pattern]) => pattern.test(text)) ?? [
    null,
    'neutral',
    0.4,
    '네, 듣고 있어요. 조금 더 이야기해 주세요.',
  ];
  return `{"expression":"${expression}","intensity":${intensity}}\n${line}`;
}

const lastUserText = (messages) => {
  const content = messages.findLast((message) => message.role === 'user')?.content ?? '';
  return typeof content === 'string' ? content : (content.find((part) => part.type === 'text')?.text ?? '');
};

async function readBody(request) {
  const chunks = [];
  for await (const chunk of request) chunks.push(chunk);
  return Buffer.concat(chunks);
}

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

export async function startMockServer({ port = 0, delayMs = 12 } = {}) {
  const chats = [];
  const extractions = [];
  /** 다음 대화 요청에 대신 쓸 응답. `{ status, body }` 또는 `{ text }` */
  const overrides = [];

  async function chat(request, response) {
    const body = JSON.parse((await readBody(request)).toString('utf8'));
    const extraction = body.messages[0].content.includes('JSON 배열');
    (extraction ? extractions : chats).push({ authorization: request.headers.authorization, body });
    const override = extraction ? undefined : overrides.shift();
    if (override?.status) {
      response.writeHead(override.status, { 'content-type': 'application/json' });
      return response.end(JSON.stringify(override.body ?? { error: { message: 'mock error' } }));
    }
    const said = lastUserText(body.messages);
    const text = override?.text ?? (extraction ? extractFrom(said) : replyTo(said));
    response.writeHead(200, { 'content-type': 'text/event-stream; charset=utf-8' });
    for (const piece of text.match(/[\s\S]{1,3}/gu) ?? []) {
      if (response.destroyed) return;
      response.write(`data: ${JSON.stringify({ choices: [{ index: 0, delta: { content: piece } }] })}\n\n`);
      await sleep(override?.delayMs ?? delayMs);
    }
    response.end('data: [DONE]\n\n');
  }

  const server = createServer((request, response) => {
    const route = `${request.method} ${new URL(request.url, 'http://mock').pathname}`;
    const handle = async () => {
      switch (route) {
        case 'POST /v1/chat/completions':
          return chat(request, response);
        case 'GET /v1/models':
          response.writeHead(200, { 'content-type': 'application/json' });
          return response.end(JSON.stringify({ data: [{ id: 'mock-chat' }, { id: 'mock-vision' }] }));
        default:
          response.writeHead(404);
          return response.end();
      }
    };
    handle().catch(() => response.destroy());
  });
  await new Promise((resolve) => server.listen(port, '127.0.0.1', resolve));
  return {
    url: `http://127.0.0.1:${server.address().port}/v1`,
    chats,
    extractions,
    /** 다음 대화 요청 하나에 정해진 응답을 돌려준다. */
    answerNextWith: (override) => overrides.push(override),
    close: () => {
      server.closeAllConnections();
      return new Promise((resolve) => server.close(resolve));
    },
  };
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const { url } = await startMockServer({ port: Number(process.argv[2] ?? 8787), delayMs: 40 });
  console.log(`모의 서버: ${url}  (모델: mock-chat)`);
}
