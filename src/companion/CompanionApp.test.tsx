import { emit } from '@tauri-apps/api/event';
import { mockIPC, mockWindows } from '@tauri-apps/api/mocks';
import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, it, vi } from 'vitest';
import type { CharacterRenderer } from '../character/renderer';
import type { ErrorPayload } from '../shared/generated/ErrorPayload';
import type { TurnEvent } from '../shared/generated/TurnEvent';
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

function start(notices: ErrorPayload[] = []) {
  mockWindows('character');
  mockIPC(
    (command, args) => {
      calls(command, args);
      return command === 'bootstrap' ? { settings: defaultSettings, notices } : undefined;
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

beforeEach(() => vi.clearAllMocks());

it('캐릭터를 눌러 말을 걸면 답변과 표정이 화면에 나온다', async () => {
  start();
  await say('안녕');
  expect(calls).toHaveBeenCalledWith('send_message', { text: '안녕' });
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
  expect(calls).toHaveBeenCalledWith('send_message', { text: '안녕' });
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
