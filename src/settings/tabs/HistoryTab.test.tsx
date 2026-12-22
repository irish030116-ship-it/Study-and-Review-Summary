import { mockIPC, mockWindows } from '@tauri-apps/api/mocks';
import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, it, vi } from 'vitest';
import type { MessagePage } from '../../shared/generated/MessagePage';
import type { StoredMessage } from '../../shared/generated/StoredMessage';
import { defaultSettings } from '../../test/fixtures';
import { HistoryTab } from './HistoryTab';

const at = (day: number, hour: number) => new Date(2026, 11, day, hour, 5).getTime();
const message = (id: number, content: string, extra: Partial<StoredMessage> = {}): StoredMessage => ({
  id,
  role: 'user',
  origin: 'chat',
  content,
  emotion: null,
  createdAt: at(21, 9),
  ...extra,
});

const calls = vi.fn<(command: string, args: unknown) => void>();
/** `before` 번호별로 돌려줄 대화 */
let pages: Map<number | null, MessagePage>;

function start() {
  mockWindows('settings');
  mockIPC((command, args) => {
    calls(command, args);
    if (command === 'list_messages') return pages.get((args as { before: number | null }).before);
  });
  render(<HistoryTab settings={defaultSettings} update={vi.fn()} />);
}

beforeEach(() => {
  vi.clearAllMocks();
  pages = new Map([
    [
      null,
      {
        messages: [
          message(8, '내일 발표예요', { createdAt: at(21, 22) }),
          message(9, '잘하실 거예요!', { role: 'assistant', createdAt: at(21, 22) }),
          message(10, '잠깐 쉬어요', { role: 'assistant', origin: 'proactive', createdAt: at(22, 15) }),
        ],
        hasOlder: true,
      },
    ],
    [8, { messages: [message(7, '처음 뵙겠습니다', { createdAt: at(20, 9) })], hasOlder: false }],
  ]);
});

const log = () => screen.findByRole('log', { name: '저장된 대화' });
const spoken = async () =>
  within(await log())
    .getAllByRole('paragraph')
    .map((element) => element.textContent);

it('날짜별로 묶어서 누가 언제 한 말인지 보여 준다', async () => {
  start();
  expect(await spoken()).toEqual(['내일 발표예요', '잘하실 거예요!', '잠깐 쉬어요']);
  const days = within(await log()).getAllByRole('heading');
  expect(days.map((day) => day.textContent)).toEqual([
    expect.stringContaining('12월 21일'),
    expect.stringContaining('12월 22일'),
  ]);
  expect(screen.getByText(/모락 · 오후 3:05 · 먼저 건넨 말/)).toBeInTheDocument();
  expect(screen.getByText(/나 · 오후 10:05/)).toBeInTheDocument();
});

it('이전 대화를 이어서 불러온다', async () => {
  start();
  await userEvent.click(await screen.findByRole('button', { name: '이전 대화 더 보기' }));
  await waitFor(async () => expect((await spoken())[0]).toBe('처음 뵙겠습니다'));
  expect(await spoken()).toHaveLength(4);
  expect(screen.queryByRole('button', { name: '이전 대화 더 보기' })).not.toBeInTheDocument();
});

it('지우기 전에 한 번 더 묻는다', async () => {
  start();
  await userEvent.click(await screen.findByRole('button', { name: '모두 지우기' }));
  expect(calls).not.toHaveBeenCalledWith('clear_messages', expect.anything());
  const question = screen.getByRole('group', { name: /모두 지울까요\?/ });
  await userEvent.click(within(question).getByRole('button', { name: '모두 지우기' }));
  expect(calls).toHaveBeenCalledWith('clear_messages', {});
  expect(await screen.findByText('아직 나눈 대화가 없어요.')).toBeInTheDocument();
});
