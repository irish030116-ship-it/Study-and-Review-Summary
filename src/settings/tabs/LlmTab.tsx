import { useState } from 'react';
import type { LlmProviderKind } from '../../shared/generated/LlmProviderKind';
import { commands, toErrorPayload } from '../../shared/ipc';
import { ApiKeyField } from '../ApiKeyField';
import { EndpointField, type EndpointPreset } from '../EndpointField';
import { Choice, NumberField, Section, TextField, Toggle } from '../fields';
import type { TabProps } from '../SettingsApp';

const PROVIDERS: { value: LlmProviderKind; label: string; description: string }[] = [
  {
    value: 'demo',
    label: '체험 모드',
    description: '아무 곳에도 연결하지 않고 정해진 말로만 답해요. 표정과 말풍선을 미리 볼 수 있어요.',
  },
  {
    value: 'openai_compatible',
    label: '대화 모델 연결',
    description: 'Ollama, LM Studio, OpenAI처럼 OpenAI 호환 API를 쓰는 서버에 연결해요.',
  },
];

const PRESETS: EndpointPreset[] = [
  { label: 'Ollama (이 PC)', url: 'http://localhost:11434/v1' },
  { label: 'LM Studio (이 PC)', url: 'http://localhost:1234/v1' },
  { label: 'OpenAI', url: 'https://api.openai.com/v1' },
];

type Check = { state: 'running' } | { state: 'ok' | 'failed'; message: string };

export function LlmTab({ settings, update }: TabProps) {
  const { llm } = settings;
  const [models, setModels] = useState<string[]>([]);
  const [check, setCheck] = useState<Check | null>(null);

  const checkConnection = async () => {
    setCheck({ state: 'running' });
    try {
      const found = await commands.listLlmModels();
      setModels(found);
      setCheck({ state: 'ok', message: describeModels(found, llm.model) });
    } catch (reason) {
      const { message, hint } = toErrorPayload(reason);
      setCheck({ state: 'failed', message: [message, hint].filter(Boolean).join(' ') });
    }
  };

  return (
    <>
      <Section>
        <Choice
          label="답변을 만드는 방법"
          value={llm.provider}
          options={PROVIDERS}
          onChange={(provider) => void update({ llm: { provider } })}
        />
      </Section>
      {llm.provider === 'openai_compatible' && (
        <>
          <Section title="서버">
            <EndpointField
              value={llm.baseUrl}
              presets={PRESETS}
              sends="대화 내용과 관련 기억"
              onCommit={async (baseUrl) => {
                setCheck(null);
                await update({ llm: { baseUrl } });
              }}
            />
            <TextField
              label="모델 이름"
              value={llm.model}
              placeholder="서버에 있는 모델 이름"
              suggestions={models}
              onCommit={(model) => update({ llm: { model } })}
            />
            <ApiKeyField slot="llm" endpoint={llm.baseUrl} />
            <div className="row">
              <button
                type="button"
                disabled={check?.state === 'running'}
                onClick={() => void checkConnection()}
              >
                {check?.state === 'running' ? '확인하는 중…' : '연결 확인'}
              </button>
              {check && check.state !== 'running' && (
                <p className={check.state === 'ok' ? 'hint' : 'problem'} role="status">
                  {check.message}
                </p>
              )}
            </div>
            {models.length > 0 && (
              <ul className="chips" aria-label="서버에 있는 모델">
                {models.slice(0, 40).map((model) => (
                  <li key={model}>
                    <button
                      type="button"
                      aria-pressed={model === llm.model}
                      onClick={() => void update({ llm: { model } })}
                    >
                      {model}
                    </button>
                  </li>
                ))}
              </ul>
            )}
          </Section>
          <details className="section">
            <summary>고급 옵션</summary>
            <Toggle
              label="답하기 전에 생각하기"
              hint="생각하는 과정이 있는 모델이 더 깊이 생각하는 대신 첫 마디가 늦어져요. 이 과정을 끌 수 없는 모델도 있어요."
              checked={llm.think}
              onChange={(think) => void update({ llm: { think } })}
            />
            <NumberField
              label="온도"
              value={llm.temperature}
              min={0}
              max={2}
              step={0.1}
              optional
              placeholder="모델 기본값"
              hint="높을수록 다양한 말을, 낮을수록 안정적인 말을 해요."
              onCommit={(temperature) => update({ llm: { temperature } })}
            />
            <NumberField
              label="최대 답변 길이(토큰)"
              value={llm.maxOutputTokens}
              min={64}
              max={32000}
              step={64}
              optional
              placeholder="제한 없음"
              hint="생각하는 과정이 있는 모델은 값이 작으면 빈 답을 줄 수 있어요."
              onCommit={(maxOutputTokens) => update({ llm: { maxOutputTokens } })}
            />
          </details>
        </>
      )}
    </>
  );
}

function describeModels(models: string[], current: string): string {
  if (models.length === 0) return '연결했지만 쓸 수 있는 모델이 없어요. 서버에 모델을 먼저 받아 주세요.';
  if (current && !models.includes(current)) {
    return `연결됐어요. 그런데 '${current}' 모델은 목록에 없어요. 아래에서 골라 주세요.`;
  }
  return current ? '연결됐어요.' : '연결됐어요. 아래에서 모델을 골라 주세요.';
}
