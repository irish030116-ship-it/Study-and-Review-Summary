/**
 * OpenAI 호환 모의 서버. 테스트와 수동 확인에서 진짜 API나 로컬 LLM 대신 쓴다.
 *
 *   node e2e/mock-openai-server.mjs [포트]
 *
 * - POST /v1/chat/completions : 사용자의 말에 맞는 표정과 대사를 조금씩 보낸다.
 *                               기억을 골라 달라는 요청에는 JSON 배열로 답한다.
 * - POST /v1/audio/speech     : 말소리처럼 커졌다 작아지는 1.2초짜리 소리(WAV)
 * - POST /v1/audio/transcriptions : 녹음을 받고 정해진 말을 들은 것처럼 답한다.
 * - GET  /v1/models           : 모델 목록
 *
 * 받은 요청은 `server.chats`, `server.extractions`, `server.speeches`, `server.recordings`에 남겨서 테스트가 무엇이 전송되었는지 확인할 수 있게 한다.
 */
import { createServer } from 'node:http';
import { pathToFileURL } from 'node:url';

const RULES = [
  [/네가 먼저 말을 건다/, 'surprise', 0.4, '저 방금 구름 모양 구경했어요. 토끼 같더라고요.'],
  [/내 화면/, 'joy', 0.5, '우와, 같이 보니까 재미있네요. 어떤 부분이 궁금하세요?'],
  [/합격|성공|기뻐|안녕/, 'joy', 0.9, '와, 정말 잘됐네요! 저도 같이 기뻐요.'],
  [/깜짝|대박/, 'surprise', 0.9, '앗, 정말요? 깜짝 놀랐어요!'],
  [/졸려|피곤/, 'sleepy', 0.7, '하암, 저도 졸려지네요. 잠깐 쉬어 갈까요?'],
  [/힘들|걱정/, 'worry', 0.8, '많이 힘드셨겠어요. 천천히 이야기해 주세요.'],
  [/귀여워|좋아해/, 'shy', 0.8, '그렇게 말씀하시면 부끄러워요….'],
  [/길게/, 'joy', 0.4, '오늘은 창밖 구름을 한참 봤어요. 양처럼 생긴 구름이 천천히 지나갔거든요. '.repeat(6)],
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

/** 녹음을 받으면 언제나 이렇게 들었다고 답한다. */
export const HEARD = '내일 발표라서 걱정이에요';

/** 초당 네 번 커졌다 작아지는 소리. 음절처럼 끊어져서 입이 움직이는지 확인할 수 있다. */
export function speechWav(seconds = 1.2, rate = 16_000) {
  const count = Math.round(seconds * rate);
  const wav = Buffer.alloc(44 + count * 2);
  wav.write('RIFF', 0);
  wav.writeUInt32LE(36 + count * 2, 4);
  wav.write('WAVEfmt ', 8);
  wav.writeUInt32LE(16, 16);
  wav.writeUInt16LE(1, 20); // PCM
  wav.writeUInt16LE(1, 22); // 모노
  wav.writeUInt32LE(rate, 24);
  wav.writeUInt32LE(rate * 2, 28);
  wav.writeUInt16LE(2, 32);
  wav.writeUInt16LE(16, 34);
  wav.write('data', 36);
  wav.writeUInt32LE(count * 2, 40);
  for (let i = 0; i < count; i += 1) {
    const time = i / rate;
    const syllable = Math.max(0, Math.sin(2 * Math.PI * 4 * time));
    wav.writeInt16LE(Math.round(9000 * syllable * Math.sin(2 * Math.PI * 220 * time)), 44 + i * 2);
  }
  return wav;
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
  const speeches = [];
  const recordings = [];
  /** 다음 대화 요청에 대신 쓸 응답. `{ status, body }` 또는 `{ text }` */
  const overrides = [];
  const speechOverrides = [];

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

  async function speech(request, response) {
    const body = JSON.parse((await readBody(request)).toString('utf8'));
    speeches.push({ authorization: request.headers.authorization, body });
    const override = speechOverrides.shift();
    response.writeHead(override?.status ?? 200, { 'content-type': 'audio/wav' });
    response.end(override ? '' : speechWav());
  }

  async function transcribe(request, response) {
    const body = await readBody(request);
    const form = await new Response(body, { headers: { 'content-type': request.headers['content-type'] } });
    const fields = await form.formData();
    recordings.push({
      wav: Buffer.from(await fields.get('file').arrayBuffer()),
      languages: fields.getAll('languages[]'),
      model: fields.get('model'),
    });
    response.writeHead(200, { 'content-type': 'application/json' });
    response.end(JSON.stringify({ text: HEARD }));
  }

  const server = createServer((request, response) => {
    const route = `${request.method} ${new URL(request.url, 'http://mock').pathname}`;
    const handle = async () => {
      switch (route) {
        case 'POST /v1/chat/completions':
          return chat(request, response);
        case 'POST /v1/audio/speech':
          return speech(request, response);
        case 'POST /v1/audio/transcriptions':
          return transcribe(request, response);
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
    speeches,
    recordings,
    /** 다음 대화 요청 하나에 정해진 응답을 돌려준다. */
    answerNextWith: (override) => overrides.push(override),
    failNextSpeechWith: (status) => speechOverrides.push({ status }),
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
