import { fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, it, vi } from 'vitest';
import type { ListeningStage } from '../listening/useListening';
import { InputBar } from './InputBar';

const onSend = vi.fn();
const onStop = vi.fn();
const onClose = vi.fn();
const onListen = vi.fn();
const onFinishListening = vi.fn();
const onCancelListening = vi.fn();

beforeEach(() => vi.clearAllMocks());

interface Shown {
  busy?: boolean;
  listening?: ListeningStage | null;
}

function show({ busy = false, listening = 'off' }: Shown = {}) {
  const handlers = { onSend, onStop, onClose, onListen, onFinishListening, onCancelListening };
  render(<InputBar name="모락" busy={busy} listening={listening} {...handlers} />);
  return screen.getByRole<HTMLTextAreaElement>('textbox', { name: '모락에게 할 말' });
}

it('열리면 바로 입력할 수 있고 Enter로 보낸다', async () => {
  const field = show();
  expect(field).toHaveFocus();
  await userEvent.type(field, '  안녕{Enter}');
  expect(onSend).toHaveBeenCalledExactlyOnceWith('안녕');
  expect(field).toHaveValue('');
});

it('한글을 조합하는 중에 누른 Enter로는 보내지 않는다', () => {
  const field = show();
  fireEvent.change(field, { target: { value: '안녕하세요' } });
  fireEvent.keyDown(field, { key: 'Enter', isComposing: true });
  fireEvent.keyDown(field, { key: 'Enter', keyCode: 229 });
  expect(onSend).not.toHaveBeenCalled();
  fireEvent.keyDown(field, { key: 'Enter', keyCode: 13 });
  expect(onSend).toHaveBeenCalledExactlyOnceWith('안녕하세요');
});

it('Shift+Enter는 줄을 바꾸고, 빈 말은 보내지 않는다', async () => {
  const field = show();
  await userEvent.type(field, '{Enter}');
  expect(onSend).not.toHaveBeenCalled();
  await userEvent.type(field, '첫 줄{Shift>}{Enter}{/Shift}둘째 줄');
  expect(field).toHaveValue('첫 줄\n둘째 줄');
});

it('답변하는 중에는 멈출 수 있고, 새 말을 적으면 보낼 수 있다', async () => {
  const field = show({ busy: true });
  await userEvent.click(screen.getByRole('button', { name: '답변 멈추기' }));
  expect(onStop).toHaveBeenCalledOnce();
  await userEvent.type(field, '아니 그게 아니라');
  await userEvent.click(screen.getByRole('button', { name: '보내기' }));
  expect(onSend).toHaveBeenCalledExactlyOnceWith('아니 그게 아니라');
});

it('Esc로 닫는다', async () => {
  await userEvent.type(show(), '{Escape}');
  expect(onClose).toHaveBeenCalledOnce();
});

const press = (name: string) => userEvent.click(screen.getByRole('button', { name }));

it('적은 글이 없으면 말로 할 수 있고, 적으면 보내기로 바뀐다', async () => {
  const field = show();
  await press('말로 하기');
  expect(onListen).toHaveBeenCalledOnce();
  await userEvent.type(field, '글로 할래요');
  expect(screen.queryByRole('button', { name: '말로 하기' })).not.toBeInTheDocument();
  await press('보내기');
  expect(onSend).toHaveBeenCalledExactlyOnceWith('글로 할래요');
});

it('듣는 중에는 바로 끝내거나 Esc로 그만둘 수 있다', async () => {
  const field = show({ listening: 'listening' });
  await press('다 말했어요');
  expect(onFinishListening).toHaveBeenCalledOnce();
  await userEvent.type(field, '{Escape}');
  expect(onCancelListening).toHaveBeenCalledOnce();
  expect(onClose).not.toHaveBeenCalled();
});

it('음성 입력을 끄면 마이크 버튼을 보여 주지 않는다', () => {
  show({ listening: null });
  expect(screen.getByRole('button', { name: '보내기' })).toBeDisabled();
});
