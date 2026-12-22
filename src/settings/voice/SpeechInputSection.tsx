import { useState } from 'react';
import { ListeningStatus } from '../../listening/ListeningStatus';
import { useListening } from '../../listening/useListening';
import type { ErrorPayload } from '../../shared/generated/ErrorPayload';
import type { SttProviderKind } from '../../shared/generated/SttProviderKind';
import { toErrorPayload } from '../../shared/ipc';
import { ApiKeyField } from '../ApiKeyField';
import { EndpointField, type EndpointPreset } from '../EndpointField';
import { Choice, RangeField, Section, TextField } from '../fields';
import type { TabProps } from '../SettingsApp';
import { WhisperModelPicker } from './WhisperModelPicker';

const PROVIDERS: { value: SttProviderKind; label: string; description: string }[] = [
  {
    value: 'local_whisper',
    label: '이 PC에서 인식 (Whisper)',
    description: '녹음이 PC 밖으로 나가지 않아요. 처음 한 번 모델을 내려받아야 해요.',
  },
  {
    value: 'openai_compatible',
    label: '음성 서버 연결',
    description: 'OpenAI 호환 음성 서버로 녹음을 보내서 인식해요.',
  },
  { value: 'off', label: '음성 입력 끄기', description: '마이크를 쓰지 않고 글로만 대화해요.' },
];

const PRESETS: EndpointPreset[] = [{ label: 'OpenAI', url: 'https://api.openai.com/v1' }];

export function SpeechInputSection({ settings, update }: TabProps) {
  const { stt } = settings;
  return (
    <Section title="음성 입력">
      <Choice
        label="말을 알아듣는 방법"
        value={stt.provider}
        options={PROVIDERS}
        onChange={(provider) => void update({ stt: { provider } })}
      />
      {stt.provider === 'local_whisper' && (
        <WhisperModelPicker
          selected={stt.whisperModel}
          onSelect={(whisperModel) => void update({ stt: { whisperModel } })}
        />
      )}
      {stt.provider === 'openai_compatible' && (
        <>
          <EndpointField
            value={stt.baseUrl}
            presets={PRESETS}
            sends="녹음한 목소리"
            onCommit={(baseUrl) => update({ stt: { baseUrl } })}
          />
          <TextField label="인식 모델" value={stt.model} onCommit={(model) => update({ stt: { model } })} />
          <ApiKeyField slot="stt" endpoint={stt.baseUrl} />
        </>
      )}
      {stt.provider !== 'off' && (
        <>
          <RangeField
            label="말이 끝났다고 보는 침묵"
            hint="말하다가 잠깐 쉴 때 끊기면 늘려 주세요."
            value={stt.silenceMs}
            min={600}
            max={3000}
            step={200}
            format={(ms) => `${(ms / 1000).toFixed(1)}초`}
            onCommit={(silenceMs) => update({ stt: { silenceMs } })}
          />
          <MicrophoneTest key={stt.provider} />
        </>
      )}
    </Section>
  );
}

/** 대화로 보내지 않고 마이크와 인식이 되는지만 확인한다. */
function MicrophoneTest() {
  const { stage, level, listen, finish, cancel } = useListening();
  const [heard, setHeard] = useState('');
  const [problem, setProblem] = useState<ErrorPayload | null>(null);

  const start = () => {
    setHeard('');
    setProblem(null);
    listen().then(
      (text) => setHeard(text ?? ''),
      (reason: unknown) => setProblem(toErrorPayload(reason)),
    );
  };

  return (
    <div className="field microphone-test">
      <div className="row">
        {stage === 'off' && (
          <button type="button" onClick={start}>
            마이크 확인
          </button>
        )}
        {stage === 'listening' && (
          <button type="button" onClick={finish}>
            다 말했어요
          </button>
        )}
        {stage !== 'off' && (
          <button type="button" onClick={cancel}>
            그만두기
          </button>
        )}
        <ListeningStatus stage={stage} level={level} />
      </div>
      <div role="status">
        {heard && <p>이렇게 들었어요: “{heard}”</p>}
        {problem && (
          <p className="problem">
            {problem.message} {problem.hint}
          </p>
        )}
      </div>
    </div>
  );
}
