import type { Settings } from '../shared/generated/Settings';

/** Rust의 `Settings::default()`와 같은 값. */
export const defaultSettings: Settings = {
  character: {
    packId: 'morak',
    name: '모락',
    userNickname: '',
    personality: '따뜻하고 차분하다.',
    speechStyle: 'polite',
    customSpeechStyle: '',
  },
  window: { scale: 1, alwaysOnTop: true, clickThrough: true },
  llm: {
    provider: 'demo',
    baseUrl: 'http://localhost:11434/v1',
    model: '',
    temperature: null,
    maxOutputTokens: null,
    think: false,
  },
  stt: {
    provider: 'local_whisper',
    whisperModel: 'small',
    baseUrl: 'https://api.openai.com/v1',
    model: 'gpt-transcribe',
    silenceMs: 1200,
  },
  tts: {
    provider: 'system',
    systemVoice: null,
    baseUrl: 'http://localhost:8000/v1',
    model: '',
    voice: '',
    rate: 1,
    volume: 0.8,
  },
  proactive: {
    enabled: true,
    frequency: 'normal',
    customThresholdMinutes: 45,
    customCooldownMinutes: 60,
    speakAloud: true,
    useLlm: false,
  },
  memory: { enabled: true, autoExtract: true },
  screen: { enabled: false },
};
