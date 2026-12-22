import { mockIPC, mockWindows } from '@tauri-apps/api/mocks';
import { render, screen } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import type { EndpointInfo } from '../../shared/generated/EndpointInfo';
import type { Settings } from '../../shared/generated/Settings';
import { defaultSettings } from '../../test/fixtures';
import { AboutTab } from './AboutTab';

const endpoints: Record<string, EndpointInfo> = {
  'http://localhost:11434/v1': { host: 'localhost', locality: 'this_device', insecure: false },
  'https://api.example.com/v1': { host: 'api.example.com', locality: 'internet', insecure: false },
};

function start(settings: Settings) {
  mockWindows('settings');
  mockIPC((command, args) => {
    if (command === 'app_info') return { version: '1.2.3', dataDir: 'C:\\Users\\me\\AppData' };
    if (command === 'describe_endpoint') return endpoints[(args as { url: string }).url];
  });
  render(<AboutTab settings={settings} update={vi.fn()} />);
}

const about = async (label: string) =>
  (await screen.findByText(label, { selector: 'dt' })).nextElementSibling?.textContent;

it('처음에는 아무것도 밖으로 보내지 않는다고 알려 준다', async () => {
  start(defaultSettings);
  expect(await screen.findByText('C:\\Users\\me\\AppData')).toBeInTheDocument();
  expect(screen.getByText('Desk Companion 1.2.3')).toBeInTheDocument();
  expect(await about('대화')).toMatch(/아무것도 보내지 않아요/);
  expect(await about('음성 인식')).toMatch(/이 PC에서/);
  expect(await about('음성 출력')).toMatch(/이 PC에/);
  expect(await about('쓰는 앱')).toMatch(/이 PC에서만/);
  expect(await about('화면')).toMatch(/꺼져/);
});

it('연결한 서버로 무엇을 보내는지 기능마다 알려 준다', async () => {
  start({
    ...defaultSettings,
    llm: { ...defaultSettings.llm, provider: 'openai_compatible', baseUrl: 'https://api.example.com/v1' },
    stt: { ...defaultSettings.stt, provider: 'openai_compatible', baseUrl: 'http://localhost:11434/v1' },
    tts: { ...defaultSettings.tts, provider: 'off' },
    proactive: { ...defaultSettings.proactive, useLlm: true },
    screen: { enabled: true },
  });
  expect(await screen.findByText(/대화와 관련 기억이 인터넷을 통해 api\.example\.com/)).toBeInTheDocument();
  expect(await screen.findByText(/녹음한 목소리는 이 PC 안에서만/)).toBeInTheDocument();
  expect(await about('음성 출력')).toBe('꺼져 있어요.');
  expect(await about('쓰는 앱')).toMatch(/앱 이름과 사용 시간을 대화 서버로/);
  expect(await about('화면')).toMatch(/누른 그림만/);
});
