import { emit } from '@tauri-apps/api/event';
import { mockIPC, mockWindows } from '@tauri-apps/api/mocks';
import { act, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, it, vi } from 'vitest';
import type { KeyStatus } from '../shared/generated/KeyStatus';
import type { Settings } from '../shared/generated/Settings';
import type { SettingsPatch } from '../shared/ipc';
import { defaultSettings } from '../test/fixtures';
import { SettingsApp } from './SettingsApp';

const updates = vi.fn<(patch: SettingsPatch) => void>();
const calls = vi.fn<(command: string, args: unknown) => void>();
let settings: Settings;
let keys: KeyStatus[];
let answers: Record<string, () => unknown>;

function merge(patch: SettingsPatch): Settings {
  const next = structuredClone(settings);
  for (const [section, values] of Object.entries(patch)) {
    Object.assign(next[section as keyof Settings], values);
  }
  return next;
}

function start(tab = '') {
  window.location.hash = tab;
  mockWindows('settings');
  mockIPC(
    (command, args) => {
      calls(command, args);
      if (command === 'update_settings') {
        const { patch } = args as { patch: SettingsPatch };
        updates(patch);
        settings = merge(patch);
        return settings;
      }
      return answers[command]?.();
    },
    { shouldMockEvents: true },
  );
  render(<SettingsApp />);
}

beforeEach(() => {
  vi.clearAllMocks();
  settings = structuredClone(defaultSettings);
  keys = [{ slot: 'llm', source: { type: 'none' }, envVar: 'COMPANION_LLM_API_KEY', persistent: true }];
  answers = {
    get_settings: () => settings,
    key_status: () => keys,
    describe_endpoint: () => ({ host: 'api.openai.com', locality: 'internet', insecure: false }),
  };
});

it('이름을 고치고 칸을 벗어나면 저장한다', async () => {
  start();
  const name = await screen.findByLabelText('이름');
  await userEvent.clear(name);
  await userEvent.type(name, '단풍');
  await userEvent.tab();
  expect(updates).toHaveBeenLastCalledWith({ character: { name: '단풍' } });
});

it('서버를 연결하면 데이터가 어디로 가는지 알려 준다', async () => {
  start('llm');
  expect(await screen.findByRole('heading', { name: '대화 모델', level: 1 })).toBeInTheDocument();
  expect(screen.queryByLabelText('서버 주소')).not.toBeInTheDocument();
  await userEvent.click(screen.getByRole('radio', { name: /대화 모델 연결/ }));
  expect(updates).toHaveBeenCalledWith({ llm: { provider: 'openai_compatible' } });
  await userEvent.click(await screen.findByRole('button', { name: 'OpenAI' }));
  expect(await screen.findByText(/인터넷을 통해 api\.openai\.com/)).toBeInTheDocument();
});

it('연결을 확인하고 서버에 있는 모델을 고른다', async () => {
  settings.llm.provider = 'openai_compatible';
  answers.list_llm_models = () => ['qwen3:8b', 'gemma'];
  start('llm');
  await userEvent.click(await screen.findByRole('button', { name: '연결 확인' }));
  await userEvent.click(await screen.findByRole('button', { name: 'qwen3:8b' }));
  expect(updates).toHaveBeenCalledWith({ llm: { model: 'qwen3:8b' } });
});

it('연결에 실패하면 이유와 해결 방법을 보여 준다', async () => {
  settings.llm.provider = 'openai_compatible';
  answers.list_llm_models = () => {
    // Rust 명령이 돌려주는 오류와 같은 모양
    // eslint-disable-next-line @typescript-eslint/only-throw-error
    throw {
      code: 'llm_unreachable',
      message: '연결하지 못했어요.',
      hint: '서버를 켜 주세요.',
      settingsTab: 'llm',
    };
  };
  start('llm');
  await userEvent.click(await screen.findByRole('button', { name: '연결 확인' }));
  expect(await screen.findByText('연결하지 못했어요. 서버를 켜 주세요.')).toBeInTheDocument();
});

it('API 키는 저장한 뒤 화면에 남기지 않는다', async () => {
  settings.llm.provider = 'openai_compatible';
  start('llm');
  const field = await screen.findByLabelText('API 키');
  expect(field).toHaveAttribute('type', 'password');
  await userEvent.type(field, 'sk-test-1234');
  keys = [{ ...keys[0]!, source: { type: 'settings' } }];
  await userEvent.click(screen.getByRole('button', { name: '저장' }));
  expect(calls).toHaveBeenCalledWith('save_api_key', { slot: 'llm', key: 'sk-test-1234' });
  await waitFor(() => expect(field).toHaveValue(''));
  expect(await screen.findByText(/Windows 자격 증명 관리자/)).toBeInTheDocument();
});

it('다른 창에서 요청하면 탭을 바꾼다', async () => {
  start();
  await screen.findByRole('heading', { name: '캐릭터', level: 1 });
  await act(() => emit('settings-tab', 'llm'));
  expect(screen.getByRole('heading', { name: '대화 모델', level: 1 })).toBeInTheDocument();
});
