import { emit } from '@tauri-apps/api/event';
import { mockIPC, mockWindows } from '@tauri-apps/api/mocks';
import { act, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, it, vi } from 'vitest';
import type { Memory } from '../shared/generated/Memory';
import type { MemoryDraft } from '../shared/generated/MemoryDraft';
import { defaultSettings } from '../test/fixtures';
import { MemoryTab } from './tabs/MemoryTab';

let memories: Memory[];
let failure: unknown;
const added = vi.fn<(draft: MemoryDraft) => void>();

const memory = (id: number, content: string, extra: Partial<Memory> = {}): Memory => ({
  id,
  kind: 'preference',
  content,
  importance: 0.6,
  dueAt: null,
  source: 'auto',
  createdAt: id,
  updatedAt: id,
  ...extra,
});

function start() {
  mockWindows('settings');
  mockIPC(
    (command, args) => {
      // eslint-disable-next-line @typescript-eslint/only-throw-error -- Rust 명령이 돌려주는 오류와 같은 모양
      if (failure) throw failure;
      const { id, draft } = args as { id: number; draft: MemoryDraft };
      switch (command) {
        case 'list_memories':
          return structuredClone(memories);
        case 'add_memory':
          added(draft);
          memories.push(memory(99, draft.content, draft));
          return memories.at(-1);
        case 'edit_memory':
          memories = memories.map((item) => (item.id === id ? { ...item, ...draft } : item));
          return null;
        case 'delete_memory':
          memories = memories.filter((item) => item.id !== id);
          return null;
        case 'clear_memories':
          memories = [];
          return null;
      }
    },
    { shouldMockEvents: true },
  );
  render(<MemoryTab settings={defaultSettings} update={() => Promise.resolve()} />);
}

const contents = () => screen.queryAllByRole('listitem').map((item) => item.querySelector('p')?.textContent);

beforeEach(() => {
  vi.clearAllMocks();
  failure = undefined;
  memories = [memory(1, '커피를 좋아한다'), memory(2, '재즈를 좋아한다')];
});

it('다가오는 약속을 먼저, 지난 약속을 뒤에 보여 준다', async () => {
  vi.setSystemTime('2026-12-22T14:00');
  const appointment = (id: number, content: string, dueAt: string) =>
    memory(id, content, { kind: 'appointment', dueAt });
  memories = [
    appointment(1, '지난 회의', '2026-12-01'),
    appointment(2, '여행', '2027-01-15'),
    appointment(3, '치과 예약', '2026-12-23T15:00'),
    appointment(4, '오늘 저녁 약속', '2026-12-22'),
  ];
  start();
  await screen.findByText(/치과 예약/);
  expect(contents()).toEqual([
    '오늘 저녁 약속12월 22일(화)',
    '치과 예약12월 23일(수) 오후 3:00',
    '여행2027년 1월 15일(금)',
    '지난 회의12월 1일(화) · 지난 약속',
  ]);
});

it('약속은 날짜를 골라야 추가할 수 있다', async () => {
  start();
  await userEvent.selectOptions(screen.getByLabelText('종류'), '약속');
  await userEvent.type(screen.getByLabelText('내용'), '치과 예약');
  const submit = screen.getByRole('button', { name: '기억 추가' });
  expect(submit).toBeDisabled();
  await userEvent.type(screen.getByLabelText('날짜'), '2026-12-25');
  await userEvent.type(screen.getByLabelText('시간 (선택)'), '15:00');
  await userEvent.click(submit);
  expect(added).toHaveBeenCalledWith({
    kind: 'appointment',
    content: '치과 예약',
    importance: 0.7,
    dueAt: '2026-12-25T15:00',
  });
  await waitFor(() => expect(screen.getByLabelText('내용')).toHaveValue(''));
});

it('기억을 고친다', async () => {
  start();
  await userEvent.click(await screen.findByRole('button', { name: '커피를 좋아한다 고치기' }));
  const row = screen.getAllByRole('listitem')[0]!;
  const field = within(row).getByLabelText('내용');
  await userEvent.clear(field);
  await userEvent.type(field, '녹차를 좋아한다');
  await userEvent.click(within(row).getByRole('button', { name: '저장' }));
  expect(await screen.findByText('녹차를 좋아한다')).toBeInTheDocument();
});

it('지우기 전에 한 번 더 묻는다', async () => {
  start();
  const row = () => screen.getByText('커피를 좋아한다').closest('li')!;
  await userEvent.click(await screen.findByRole('button', { name: '커피를 좋아한다 지우기' }));
  await userEvent.click(within(row()).getByRole('button', { name: '그만두기' }));
  expect(contents()).toHaveLength(2);
  await userEvent.click(screen.getByRole('button', { name: '커피를 좋아한다 지우기' }));
  await userEvent.click(within(row()).getByRole('button', { name: '지우기' }));
  await waitFor(() => expect(contents()).toEqual(['재즈를 좋아한다']));
});

it('대화하면서 생긴 기억을 바로 보여 준다', async () => {
  start();
  await screen.findByText('커피를 좋아한다');
  memories.push(memory(3, '등산을 좋아한다'));
  await act(() => emit('memories-changed'));
  expect(await screen.findByText('등산을 좋아한다')).toBeInTheDocument();
});

it('저장할 수 없는 내용이면 이유를 알리고 입력을 지우지 않는다', async () => {
  start();
  await screen.findByText('커피를 좋아한다');
  failure = {
    code: 'memory_sensitive',
    message: '비밀번호나 신분증 번호 같은 정보는 안전을 위해 기억하지 않아요.',
    hint: null,
    settingsTab: null,
  };
  await userEvent.type(screen.getByLabelText('내용'), '비밀번호 1234');
  await userEvent.click(screen.getByRole('button', { name: '기억 추가' }));
  expect(await screen.findByRole('alert')).toHaveTextContent('기억하지 않아요');
  expect(screen.getByLabelText('내용')).toHaveValue('비밀번호 1234');
});
