import { fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, it, vi } from 'vitest';
import { InputBar } from './InputBar';

const onSend = vi.fn();
const onStop = vi.fn();
const onClose = vi.fn();

beforeEach(() => vi.clearAllMocks());

function show(busy = false) {
  render(<InputBar name="모락" busy={busy} onSend={onSend} onStop={onStop} onClose={onClose} />);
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
  const field = show(true);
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
