import { emit } from '@tauri-apps/api/event';
import { mockIPC, mockWindows } from '@tauri-apps/api/mocks';
import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import type { CharacterRenderer } from '../character/renderer';
import type { ErrorPayload } from '../shared/generated/ErrorPayload';
import type { ListenEvent } from '../shared/generated/ListenEvent';
import type { ScreenOffer } from '../shared/generated/ScreenOffer';
import type { Settings } from '../shared/generated/Settings';
import type { TurnEvent } from '../shared/generated/TurnEvent';
import { installFakeAudio } from '../test/fakeAudio';
import { defaultSettings } from '../test/fixtures';
import { CompanionApp } from './CompanionApp';

const renderer = {
  element: document.createElement('div'),
  hitArea: { x: 0, y: 0, width: 1, height: 1 },
  load: () => Promise.resolve(),
  setEmotion: vi.fn(),
  setMouthOpenness: vi.fn(),
  dispose: vi.fn(),
} satisfies CharacterRenderer;

vi.mock('../character/loadCharacter', () => ({ loadCharacter: () => Promise.resolve(renderer) }));

const calls = vi.fn<(command: string, args: unknown) => void>();
const unreachable: ErrorPayload = {
  code: 'llm_unreachable',
  message: '대화 서버에 연결하지 못했어요.',
  hint: '로컬 LLM 서버가 켜져 있는지 확인해 주세요.',
  settingsTab: 'llm',
};

let synthesize: () => ArrayBuffer;
/** 듣기를 끝낸다. */
let heard: PromiseWithResolvers<string | null>;

const offer: ScreenOffer = {
  preview: { id: 7, dataUrl: 'data:image/jpeg;base64,AAAA' },
  destination: { host: 'api.example.com', locality: 'internet', insecure: false },
};
const withScreen: Settings = {
  ...defaultSettings,
  llm: { ...defaultSettings.llm, provider: 'openai_compatible' },
  screen: { enabled: true },
};

function start(notices: ErrorPayload[] = [], settings = defaultSettings, firstRun = false) {
  mockWindows('character');
  mockIPC(
    (command, args) => {
      calls(command, args);
      switch (command) {
        case 'bootstrap':
          return { settings, insets: { top: 0, right: 0, bottom: 0, left: 0 }, firstRun, notices };
        case 'synthesize_speech':
          return synthesize();
        case 'listen':
          heard = Promise.withResolvers();
          return heard.promise;
        case 'capture_screen':
          return offer;
      }
    },
    { shouldMockEvents: true },
  );
  render(<CompanionApp />);
}

const turn = (event: TurnEvent) => act(() => emit('turn', event));

async function say(text: string) {
  await userEvent.click(await screen.findByRole('button', { name: '모락에게 말 걸기' }));
  await userEvent.type(screen.getByRole('textbox'), `${text}{Enter}`);
}

let audio: ReturnType<typeof installFakeAudio>;

beforeEach(() => {
  vi.clearAllMocks();
  audio = installFakeAudio();
  synthesize = () => new ArrayBuffer(8);
});
afterEach(() => vi.unstubAllGlobals());

it('캐릭터를 눌러 말을 걸면 답변과 표정이 화면에 나온다', async () => {
  start();
  await say('안녕');
  expect(calls).toHaveBeenCalledWith('send_message', { text: '안녕', screen: null });
  expect(screen.getByRole('img', { name: '생각하는 중' })).toBeInTheDocument();

  const joy = { expression: 'joy', intensity: 0.8 } as const;
  await turn({ type: 'started', turnId: 1, origin: 'chat' });
  await turn({ type: 'emotion', turnId: 1, emotion: joy });
  await turn({ type: 'text', turnId: 1, delta: '반가워요!' });
  expect(screen.getByRole('status')).toHaveTextContent('반가워요!');
  expect(renderer.setEmotion).toHaveBeenLastCalledWith(joy);
});

it('서버에 연결하지 못하면 한국어로 알리고 다시 보내거나 설정을 열 수 있다', async () => {
  start();
  await say('안녕');
  await turn({ type: 'started', turnId: 1, origin: 'chat' });
  await turn({ type: 'failed', turnId: 1, error: unreachable });
  expect(screen.getByRole('status')).toHaveTextContent(unreachable.message);

  await userEvent.click(screen.getByRole('button', { name: '설정 열기' }));
  expect(calls).toHaveBeenCalledWith('open_settings', { tab: 'llm' });

  calls.mockClear();
  await userEvent.click(screen.getByRole('button', { name: '다시 보내기' }));
  expect(calls).toHaveBeenCalledWith('send_message', { text: '안녕', screen: null });
});

it('답변 도중에 말풍선을 닫으면 답변도 멈추고 다시 열리지 않는다', async () => {
  start();
  await say('길게 말해 줘');
  await turn({ type: 'started', turnId: 1, origin: 'chat' });
  await turn({ type: 'text', turnId: 1, delta: '그러니까' });
  await userEvent.click(screen.getByRole('button', { name: '말풍선 닫기' }));
  expect(calls).toHaveBeenCalledWith('cancel_reply', {});
  await turn({ type: 'text', turnId: 1, delta: ' 말이죠' });
  await turn({ type: 'cancelled', turnId: 1 });
  expect(screen.queryByRole('status')).not.toBeInTheDocument();
});

it('시작할 때 생긴 문제를 알려 준다', async () => {
  start([{ ...unreachable, message: '저장소를 열지 못했어요.', settingsTab: null }]);
  expect(await screen.findByRole('status')).toHaveTextContent('저장소를 열지 못했어요.');
});

it('설정에서 이름을 바꾸면 바로 반영된다', async () => {
  start();
  await screen.findByRole('button', { name: '모락에게 말 걸기' });
  const character = { ...defaultSettings.character, name: '단풍' };
  await act(() => emit('settings-changed', { ...defaultSettings, character }));
  expect(screen.getByRole('button', { name: '단풍에게 말 걸기' })).toBeInTheDocument();
});

const neutral = { expression: 'neutral', intensity: 0.4 } as const;

async function answer(turnId: number, text: string) {
  await turn({ type: 'started', turnId, origin: 'chat' });
  await turn({ type: 'completed', turnId, text, emotion: neutral, speak: true, interrupted: null });
}

const lastMouth = () => renderer.setMouthOpenness.mock.lastCall?.[0] as number | undefined;

it('답변을 소리로 들려주는 동안 입이 움직이고 끝나면 멈춘다', async () => {
  start();
  await say('안녕');
  await answer(1, '반가워요!');
  expect(calls).toHaveBeenCalledWith('synthesize_speech', { text: '반가워요!' });
  await vi.waitFor(() => expect(lastMouth()).toBeGreaterThan(0));
  act(() => audio.finish());
  expect(lastMouth()).toBe(0);
  await vi.waitFor(() => {
    expect(screen.queryByRole('button', { name: '소리 멈추기' })).not.toBeInTheDocument();
  });
});

it('새로 말을 걸거나 소리 멈추기를 누르면 읽던 것을 멈춘다', async () => {
  start();
  await say('안녕');
  await answer(1, '아주 긴 이야기');
  await vi.waitFor(() => expect(audio.isPlaying()).toBe(true));
  await userEvent.click(screen.getByRole('button', { name: '소리 멈추기' }));
  expect(audio.isPlaying()).toBe(false);
  expect(screen.getByRole('status')).toHaveTextContent('아주 긴 이야기');

  await answer(2, '또 다른 이야기');
  await vi.waitFor(() => expect(audio.isPlaying()).toBe(true));
  await userEvent.type(screen.getByRole('textbox'), '잠깐만{Enter}');
  expect(audio.isPlaying()).toBe(false);
});

it('목소리를 만들지 못해도 답변은 글로 보여 주고, 같은 안내는 한 번만 한다', async () => {
  synthesize = () => {
    // eslint-disable-next-line @typescript-eslint/only-throw-error -- Rust 명령이 돌려주는 오류와 같은 모양
    throw {
      code: 'tts_korean_voice_missing',
      message: '이 PC에 한국어 음성이 설치되어 있지 않아요.',
      hint: null,
      settingsTab: 'voice',
    };
  };
  start();
  await say('안녕');
  await answer(1, '반가워요!');
  const bubble = await screen.findByRole('status');
  expect(await screen.findByText('이 PC에 한국어 음성이 설치되어 있지 않아요.')).toBeInTheDocument();
  expect(bubble).toHaveTextContent('반가워요!');

  await answer(2, '또 만났네요!');
  expect(await screen.findByText('또 만났네요!')).toBeInTheDocument();
  expect(screen.queryByText('이 PC에 한국어 음성이 설치되어 있지 않아요.')).not.toBeInTheDocument();
});

const listening = (event: ListenEvent) => act(() => emit('listening', event));
/** 듣기가 끝난 것이 화면에 반영될 때까지 기다린다. */
const settle = (finish: () => void) =>
  act(() => {
    finish();
    return Promise.resolve();
  });

async function talk() {
  if (!screen.queryByRole('textbox')) {
    await userEvent.click(await screen.findByRole('button', { name: '모락에게 말 걸기' }));
  }
  await userEvent.click(screen.getByRole('button', { name: '말로 하기' }));
}

it('말을 알아들으면 그대로 대화로 보낸다', async () => {
  start();
  await talk();
  const bubble = screen.getByRole('status');
  expect(bubble).toHaveTextContent('마이크를 켜고 있어요');
  await listening({ type: 'ready' });
  await listening({ type: 'level', level: 0.7 });
  expect(bubble).toHaveTextContent('듣고 있어요');
  await listening({ type: 'transcribing' });
  expect(bubble).toHaveTextContent('글로 옮기고 있어요');
  await settle(() => heard.resolve('오늘 날씨 어때요?'));
  expect(calls).toHaveBeenCalledWith('send_message', { text: '오늘 날씨 어때요?', screen: null });
  expect(bubble).toHaveTextContent('오늘 날씨 어때요?');
  expect(bubble).not.toHaveTextContent('글로 옮기고 있어요');
});

it('말을 알아듣지 못하면 이유를 알리고 글로 이어서 대화할 수 있다', async () => {
  start();
  await talk();
  await settle(() =>
    heard.reject({
      code: 'mic_not_found',
      message: '마이크를 찾지 못했어요.',
      hint: '마이크 연결을 확인해 주세요. 글로도 대화할 수 있어요.',
      settingsTab: null,
    }),
  );
  expect(screen.getByRole('status')).toHaveTextContent('마이크를 찾지 못했어요.');
  await userEvent.type(screen.getByRole('textbox'), '그럼 글로 할게요{Enter}');
  expect(calls).toHaveBeenCalledWith('send_message', { text: '그럼 글로 할게요', screen: null });
});

it('듣는 중에 글을 보내면 듣기를 그만두고, 늦게 온 결과는 버린다', async () => {
  start();
  await talk();
  await listening({ type: 'ready' });
  const abandoned = heard;
  await userEvent.type(screen.getByRole('textbox'), '아니에요{Enter}');
  expect(calls).toHaveBeenCalledWith('cancel_listening', {});
  await settle(() => abandoned.resolve('늦게 도착한 말'));
  await listening({ type: 'transcribing' });
  const sent = calls.mock.calls.filter(([command]) => command === 'send_message');
  expect(sent).toEqual([['send_message', { text: '아니에요', screen: null }]]);
  expect(screen.getByRole('status')).not.toHaveTextContent('글로 옮기고 있어요');
});

it('캐릭터가 말하는 중에 마이크를 켜면 먼저 조용히 한다', async () => {
  start();
  await say('안녕');
  await answer(1, '아주 긴 이야기');
  await vi.waitFor(() => expect(audio.isPlaying()).toBe(true));
  await talk();
  expect(audio.isPlaying()).toBe(false);
  expect(screen.getByRole('status')).not.toHaveTextContent('아주 긴 이야기');
});

async function pressScreenButton() {
  await userEvent.click(await screen.findByRole('button', { name: '모락에게 말 걸기' }));
  await userEvent.click(screen.getByRole('button', { name: '화면 보여 주기' }));
  return screen.findByRole('img', { name: '보낼 화면 미리 보기' });
}

it('화면은 미리 보고 보여 주기를 눌러야 보낸다', async () => {
  start([], withScreen);
  expect(await pressScreenButton()).toHaveAttribute('src', offer.preview.dataUrl);
  expect(screen.getByText(/인터넷을 통해 api\.example\.com/)).toBeInTheDocument();
  expect(calls).not.toHaveBeenCalledWith('send_message', expect.anything());

  await userEvent.click(screen.getByRole('button', { name: '보여 주기' }));
  expect(calls).toHaveBeenCalledWith('send_message', {
    text: '지금 내 화면이에요. 같이 봐 주세요.',
    screen: 7,
  });
  expect(screen.queryByRole('img', { name: '보낼 화면 미리 보기' })).not.toBeInTheDocument();
});

it('화면을 붙이고 궁금한 것을 적어 보낼 수 있다. 다음 말에는 붙지 않는다', async () => {
  start([], withScreen);
  await pressScreenButton();
  await userEvent.type(screen.getByRole('textbox'), '이 오류가 뭐예요?{Enter}');
  await userEvent.type(screen.getByRole('textbox'), '고마워요{Enter}');
  const sent = calls.mock.calls.filter(([command]) => command === 'send_message').map(([, args]) => args);
  expect(sent).toEqual([
    { text: '이 오류가 뭐예요?', screen: 7 },
    { text: '고마워요', screen: null },
  ]);
});

it('보내지 않기로 하면 그림을 지운다', async () => {
  start([], withScreen);
  await pressScreenButton();
  await userEvent.click(screen.getByRole('button', { name: '그만두기' }));
  expect(calls).toHaveBeenCalledWith('discard_screen', {});
  expect(screen.queryByRole('img', { name: '보낼 화면 미리 보기' })).not.toBeInTheDocument();
  expect(calls).not.toHaveBeenCalledWith('send_message', expect.anything());
});

it('체험 모드에서는 켜 두어도 화면 버튼이 없다', async () => {
  start([], { ...withScreen, llm: defaultSettings.llm });
  await userEvent.click(await screen.findByRole('button', { name: '모락에게 말 걸기' }));
  expect(screen.queryByRole('button', { name: '화면 보여 주기' })).not.toBeInTheDocument();
});

const character = () => screen.findByRole('button', { name: '모락에게 말 걸기' });

it('처음 켜면 인사하면서 조작 방법을 알려 준다', async () => {
  start([], defaultSettings, true);
  const bubble = await screen.findByRole('region', { name: '말풍선' });
  expect(bubble).toHaveTextContent('안녕하세요, 모락이에요!');
  expect(bubble).toHaveTextContent('설정은 오른쪽 클릭으로 열어요');
  expect(bubble).toHaveTextContent('체험 모드');
  expect(renderer.setEmotion).toHaveBeenLastCalledWith({ expression: 'joy', intensity: 0.7 });
});

it('시작하면서 문제가 생겼으면 인사보다 먼저 알린다', async () => {
  start([unreachable], defaultSettings, true);
  const bubble = await screen.findByRole('region', { name: '말풍선' });
  expect(bubble).toHaveTextContent('대화 서버에 연결하지 못했어요.');
  expect(bubble).not.toHaveTextContent('안녕하세요');
});

it('메뉴에서 말 걸기를 고르면 입력칸을 열고, 숨기면 하던 일을 멈춘다', async () => {
  start();
  await character();
  await act(() => emit('character-request', 'talk'));
  expect(screen.getByRole('textbox')).toHaveFocus();
  await userEvent.type(screen.getByRole('textbox'), '안녕{Enter}');
  await act(() => emit('character-request', 'quiet'));
  expect(calls).toHaveBeenCalledWith('cancel_reply', {});
  expect(screen.queryByRole('textbox')).not.toBeInTheDocument();
  expect(screen.queryByRole('region', { name: '말풍선' })).not.toBeInTheDocument();
});

it('메뉴에서 시킨 일을 하지 못하면 이유를 말풍선으로 알린다', async () => {
  start();
  await character();
  await act(() => emit('problem', unreachable));
  expect(screen.getByRole('region', { name: '말풍선' })).toHaveTextContent(unreachable.message);
});

it('조금 흔들려도 누른 것으로 보고, 끌면 창을 옮긴다', async () => {
  start();
  const target = await character();
  const drags = () => calls.mock.calls.filter(([command]) => command === 'start_dragging');
  fireEvent.mouseDown(target, { screenX: 100, screenY: 100 });
  fireEvent.mouseMove(target, { screenX: 102, screenY: 101, buttons: 1 });
  fireEvent.mouseUp(target);
  fireEvent.click(target);
  expect(screen.getByRole('textbox')).toBeInTheDocument();
  expect(drags()).toEqual([]);

  fireEvent.mouseDown(target, { screenX: 100, screenY: 100, clientX: 40, clientY: 30 });
  // 빠르게 끌면 첫 움직임부터 캐릭터 밖이다.
  fireEvent.mouseMove(document.body, { screenX: 180, screenY: 100, buttons: 1 });
  fireEvent.mouseMove(document.body, { screenX: 260, screenY: 100, buttons: 1 });
  fireEvent.click(target);
  expect(drags()).toEqual([['start_dragging', { grip: { x: 40, y: 30 } }]]);
  expect(screen.getByRole('textbox')).toBeInTheDocument();
});

it('버튼을 뗀 것을 놓쳤으면 움직여도 끌지 않는다', async () => {
  start();
  fireEvent.mouseDown(await character(), { screenX: 100, screenY: 100 });
  fireEvent.mouseMove(document.body, { screenX: 180, screenY: 100, buttons: 0 });
  fireEvent.mouseMove(document.body, { screenX: 260, screenY: 100, buttons: 1 });
  expect(calls).not.toHaveBeenCalledWith('start_dragging', expect.anything());
});

it('Ctrl을 누르고 휠을 굴리면 크기를 바꾼다', async () => {
  start([], { ...defaultSettings, window: { ...defaultSettings.window, scale: 1.2 } });
  const target = await character();
  fireEvent.wheel(target, { deltaY: -100 });
  expect(calls).not.toHaveBeenCalledWith('set_character_scale', expect.anything());
  fireEvent.wheel(target, { deltaY: -100, ctrlKey: true });
  expect(calls).toHaveBeenLastCalledWith('set_character_scale', { scale: 1.3 });
  // 터치패드는 조금씩 여러 번 보낸다.
  for (let i = 0; i < 6; i += 1) fireEvent.wheel(target, { deltaY: 10, ctrlKey: true });
  expect(calls).toHaveBeenLastCalledWith('set_character_scale', { scale: 1.1 });
});

it('캐릭터를 오른쪽 클릭하면 메뉴를 연다', async () => {
  start();
  fireEvent.contextMenu(await character());
  expect(calls).toHaveBeenCalledWith('show_menu', {});
});

it('눌러야 하는 곳만 알려 줘서 나머지는 마우스가 통과하게 한다', async () => {
  const rect = vi.spyOn(Element.prototype, 'getBoundingClientRect');
  rect.mockImplementation(function (this: Element) {
    return new DOMRect(this.className.length, 0, 10, 10);
  });
  const at = (className: string) => ({ x: className.length, y: 0, width: 10, height: 10 });
  start();
  await userEvent.click(await character());
  await waitFor(() =>
    expect(calls).toHaveBeenLastCalledWith('set_hit_regions', {
      regions: [at('stage-hit'), at('input-bar')],
    }),
  );
});
