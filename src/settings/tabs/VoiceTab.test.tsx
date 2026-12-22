import { emit } from '@tauri-apps/api/event';
import { mockIPC, mockWindows } from '@tauri-apps/api/mocks';
import { act, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, it, vi } from 'vitest';
import type { WhisperModel } from '../../shared/generated/WhisperModel';
import { defaultSettings } from '../../test/fixtures';
import { VoiceTab } from './VoiceTab';

const calls = vi.fn<(command: string, args: unknown) => void>();
const update = vi.fn(() => Promise.resolve());
let listen: () => Promise<string | null>;
let listModels: () => WhisperModel[];

const model = (id: string, patch: Partial<WhisperModel> = {}): WhisperModel => ({
  id,
  label: `모델 ${id}`,
  description: '',
  sizeMb: 100,
  installed: false,
  progress: null,
  ...patch,
});

beforeEach(() => {
  vi.clearAllMocks();
  listModels = () => [model('base'), model('small')];
  mockWindows('settings');
  mockIPC(
    (command, args) => {
      calls(command, args);
      switch (command) {
        case 'list_system_voices':
          return [{ id: 'heami', name: 'Heami', language: 'ko-KR' }];
        case 'list_whisper_models':
          return listModels();
        case 'listen':
          return listen();
      }
    },
    { shouldMockEvents: true },
  );
});

function show() {
  render(<VoiceTab settings={defaultSettings} update={update} />);
}

const row = async (name: string) => within((await screen.findByText(name)).closest('li')!);

it('음성 인식 모델을 내려받고 진행률을 보여 준다', async () => {
  show();
  await userEvent.click(await screen.findByRole('button', { name: '모델 base 내려받기' }));
  expect(update).toHaveBeenCalledWith({ stt: { whisperModel: 'base' } });
  expect(calls).toHaveBeenCalledWith('download_whisper_model', { id: 'base' });

  await act(() => emit('whisper-models', [model('base', { progress: 0.42 }), model('small')]));
  expect((await row('모델 base')).getByText('42%')).toBeInTheDocument();
  expect(screen.getByRole('button', { name: '모델 small 내려받기' })).toBeDisabled();
  await userEvent.click(screen.getByRole('button', { name: '그만 받기' }));
  expect(calls).toHaveBeenCalledWith('cancel_model_download', {});

  await act(() => emit('whisper-models', [model('base', { installed: true }), model('small')]));
  await userEvent.click(screen.getByRole('button', { name: '모델 base 지우기' }));
  expect(calls).not.toHaveBeenCalledWith('remove_whisper_model', { id: 'base' });
  await userEvent.click((await row('모델 base')).getByRole('button', { name: '지우기' }));
  expect(calls).toHaveBeenCalledWith('remove_whisper_model', { id: 'base' });
});

it('PC 안 음성 인식을 빼고 빌드했으면 모델을 받기 전에 알려 준다', async () => {
  listModels = () => {
    // eslint-disable-next-line @typescript-eslint/only-throw-error -- 명령이 돌려주는 오류와 같은 모양
    throw { code: 'stt_not_included', message: '빼고 빌드했어요.', hint: null, settingsTab: 'voice' };
  };
  show();
  expect(await screen.findByText(/빼고 빌드했어요/)).toBeInTheDocument();
  expect(screen.queryByRole('button', { name: /내려받기/ })).not.toBeInTheDocument();
});

it('마이크 확인은 들은 말을 보여 주기만 하고 대화로 보내지 않는다', async () => {
  listen = () => Promise.resolve('잘 들리나요');
  show();
  await userEvent.click(await screen.findByRole('button', { name: '마이크 확인' }));
  expect(await screen.findByText('이렇게 들었어요: “잘 들리나요”')).toBeInTheDocument();
  expect(calls).not.toHaveBeenCalledWith('send_message', expect.anything());
});

it('마이크에 문제가 있으면 이유를 알려 준다', async () => {
  const problem = { code: 'mic_muted', message: '소리가 들어오지 않아요.', hint: null, settingsTab: null };
  // eslint-disable-next-line @typescript-eslint/prefer-promise-reject-errors -- Rust 명령이 돌려주는 오류와 같은 모양
  listen = () => Promise.reject(problem);
  show();
  await userEvent.click(await screen.findByRole('button', { name: '마이크 확인' }));
  expect(await screen.findByText('소리가 들어오지 않아요.')).toBeInTheDocument();
  expect(screen.getByRole('button', { name: '마이크 확인' })).toBeInTheDocument();
});
