import { mockIPC, mockWindows } from '@tauri-apps/api/mocks';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, it, vi } from 'vitest';
import type { ProactiveSettings } from '../../shared/generated/ProactiveSettings';
import type { ProactiveStatus } from '../../shared/generated/ProactiveStatus';
import type { Settings } from '../../shared/generated/Settings';
import { defaultSettings } from '../../test/fixtures';
import { ProactiveTab } from './ProactiveTab';

const update = vi.fn(() => Promise.resolve());
let status: ProactiveStatus;
let preview: () => Promise<void>;

beforeEach(() => {
  vi.clearAllMocks();
  status = { timing: { thresholdMinutes: 45, cooldownMinutes: 90 }, apps: [], problem: null };
  preview = () => Promise.resolve();
  mockWindows('settings');
  mockIPC((command) => {
    switch (command) {
      case 'proactive_status':
        return status;
      case 'preview_proactive':
        return preview();
      case 'describe_endpoint':
        return { host: 'api.example.com', locality: 'internet', insecure: false };
    }
  });
});

function show(proactive: Partial<ProactiveSettings> = {}, patch: Partial<Settings> = {}) {
  const settings = {
    ...defaultSettings,
    ...patch,
    proactive: { ...defaultSettings.proactive, ...proactive },
  };
  render(<ProactiveTab settings={settings} update={update} />);
}

const connected: Partial<Settings> = {
  llm: { ...defaultSettings.llm, provider: 'openai_compatible' },
};

it('언제 말을 거는지와 앱별 사용 시간을 보여 준다', async () => {
  status.apps = [
    { name: 'Visual Studio Code', seconds: 3_900, active: true },
    { name: 'KakaoTalk', seconds: 30, active: false },
  ];
  show();
  expect(
    await screen.findByText(/45분 넘게 쓰면 한 번 말을 걸고, 그 뒤로 1시간 30분 동안/),
  ).toBeInTheDocument();
  const rows = within(screen.getByRole('list', { name: '앱별 사용 시간' })).getAllByRole('listitem');
  expect(rows.map((row) => row.textContent)).toEqual([
    'Visual Studio Code1시간 5분 · 지금 쓰는 중',
    'KakaoTalk1분 미만',
  ]);
});

it('끄면 앱을 확인하지 않는다고 알려 주고 나머지 설정을 감춘다', async () => {
  show({ enabled: false });
  expect(screen.getByText(/끄면 어떤 앱을 쓰는지도 확인하지 않아요/)).toBeInTheDocument();
  expect(screen.queryByText('지금까지 잰 시간')).not.toBeInTheDocument();
  await userEvent.click(screen.getByRole('switch', { name: '먼저 말 걸기' }));
  expect(update).toHaveBeenCalledWith({ proactive: { enabled: true } });
});

it('시간을 직접 정할 수 있다', async () => {
  show({ frequency: 'custom' });
  const field = screen.getByRole('spinbutton', { name: '같은 앱을 쓴 시간(분)' });
  await userEvent.clear(field);
  await userEvent.type(field, '30{Enter}');
  expect(update).toHaveBeenCalledWith({ proactive: { customThresholdMinutes: 30 } });
});

it('대화 모델로 문장을 만들면 앱 이름이 어디로 가는지 알려 준다', async () => {
  show({}, connected);
  expect(
    await screen.findByText(/앱 이름과 사용 시간이 인터넷을 통해 api\.example\.com\(으\)로 전송돼요/),
  ).toBeInTheDocument();
  await userEvent.click(screen.getByRole('switch', { name: '대화 모델로 문장 만들기' }));
  expect(update).toHaveBeenCalledWith({ proactive: { useLlm: true } });
});

it('체험 모드에서는 대화 모델로 문장을 만들 수 없다', () => {
  show({ useLlm: true });
  const toggle = screen.getByRole('switch', { name: '대화 모델로 문장 만들기' });
  expect(toggle).toBeDisabled();
  expect(toggle).not.toBeChecked();
});

it('앱을 확인하지 못하거나 미리 보기에 실패하면 이유를 보여 준다', async () => {
  status.problem = {
    code: 'activity_unavailable',
    message: '지금 쓰는 앱을 확인하지 못했어요.',
    hint: null,
    settingsTab: null,
  };
  // eslint-disable-next-line @typescript-eslint/prefer-promise-reject-errors -- Rust는 이런 모양으로 실패를 알린다.
  preview = () => Promise.reject({ code: 'companion_busy', message: '지금은 이야기하는 중이에요.' });
  show();
  expect(await screen.findByText(/지금 쓰는 앱을 확인하지 못했어요/)).toBeInTheDocument();
  await userEvent.click(screen.getByRole('button', { name: '지금 말 걸어 보기' }));
  expect(await screen.findByText(/지금은 이야기하는 중이에요/)).toBeInTheDocument();
});
