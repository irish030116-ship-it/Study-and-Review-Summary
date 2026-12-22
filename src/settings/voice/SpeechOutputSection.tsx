import { useEffect, useState } from 'react';
import type { ErrorPayload } from '../../shared/generated/ErrorPayload';
import type { TtsProviderKind } from '../../shared/generated/TtsProviderKind';
import type { Voice } from '../../shared/generated/Voice';
import { commands, toErrorPayload } from '../../shared/ipc';
import { useSpeech } from '../../speech/useSpeech';
import { ApiKeyField } from '../ApiKeyField';
import { EndpointField } from '../EndpointField';
import { Choice, RangeField, Section, SelectField, TextField } from '../fields';
import type { TabProps } from '../SettingsApp';

const PROVIDERS: { value: TtsProviderKind; label: string; description: string }[] = [
  {
    value: 'system',
    label: 'Windows 음성',
    description: '이 PC에 설치된 한국어 음성으로 읽어요. 인터넷이 필요 없어요.',
  },
  {
    value: 'openai_compatible',
    label: '음성 서버 연결',
    description: 'OpenAI 호환 음성 서버를 써요. 더 자연스러운 목소리를 고를 수 있어요.',
  },
  { value: 'off', label: '소리 끄기', description: '답변을 글로만 보여 줘요.' },
];

const SERVER_DEFAULT = '비워 두면 서버 기본값';

const SAMPLE = '안녕하세요. 앞으로 이런 목소리로 이야기할게요.';

export function SpeechOutputSection({ settings, update }: TabProps) {
  const { tts } = settings;
  const [problem, setProblem] = useState<ErrorPayload | null>(null);
  const { speaking, speak, hush } = useSpeech({ volume: tts.volume, onFailure: setProblem });

  const listen = () => {
    setProblem(null);
    void speak(SAMPLE);
  };

  return (
    <Section title="캐릭터 목소리">
      <Choice
        label="목소리를 만드는 방법"
        value={tts.provider}
        options={PROVIDERS}
        onChange={(provider) => {
          hush();
          setProblem(null);
          void update({ tts: { provider } });
        }}
      />
      {tts.provider === 'system' && (
        <SystemVoiceField
          selected={tts.systemVoice}
          onSelect={(systemVoice) => void update({ tts: { systemVoice } })}
        />
      )}
      {tts.provider === 'openai_compatible' && (
        <>
          <EndpointField
            value={tts.baseUrl}
            sends="캐릭터의 답변 글"
            onCommit={(baseUrl) => update({ tts: { baseUrl } })}
          />
          <TextField
            label="음성 모델"
            value={tts.model}
            placeholder={SERVER_DEFAULT}
            onCommit={(model) => update({ tts: { model } })}
          />
          <TextField
            label="목소리 이름"
            value={tts.voice}
            placeholder={SERVER_DEFAULT}
            onCommit={(voice) => update({ tts: { voice } })}
          />
          <ApiKeyField slot="tts" endpoint={tts.baseUrl} />
        </>
      )}
      {tts.provider !== 'off' && (
        <>
          <RangeField
            label="말하는 속도"
            value={tts.rate}
            min={0.5}
            max={2}
            step={0.1}
            format={(rate) => `${rate.toFixed(1)}배`}
            onCommit={(rate) => update({ tts: { rate } })}
          />
          <RangeField
            label="소리 크기"
            value={tts.volume}
            min={0}
            max={1}
            step={0.05}
            format={(volume) => `${Math.round(volume * 100)}%`}
            onCommit={(volume) => update({ tts: { volume } })}
          />
          <div className="row">
            <button type="button" onClick={speaking ? hush : listen}>
              {speaking ? '멈추기' : '들어 보기'}
            </button>
            {problem && (
              <p className="problem" role="alert">
                {problem.message} {problem.hint}
              </p>
            )}
          </div>
        </>
      )}
    </Section>
  );
}

function SystemVoiceField(props: { selected: string | null; onSelect: (id: string) => void }) {
  const [voices, setVoices] = useState<Voice[] | null>(null);
  const [error, setError] = useState<ErrorPayload | null>(null);
  useEffect(() => {
    commands.listSystemVoices().then(setVoices, (reason: unknown) => setError(toErrorPayload(reason)));
  }, []);

  if (error) {
    return (
      <p className="problem" role="alert">
        {error.message} {error.hint}
      </p>
    );
  }
  const first = voices?.[0];
  if (!voices) return null;
  if (!first) {
    return (
      <p className="problem">
        이 PC에 한국어 음성이 없어요. Windows 설정 &gt; 시간 및 언어 &gt; 음성 &gt; 음성 추가에서 한국어를
        설치하면 쓸 수 있어요. 그동안은 답변을 글로 보여 줘요.
      </p>
    );
  }
  const selected = voices.find(({ id }) => id === props.selected) ?? first;
  return (
    <SelectField
      label="목소리"
      value={selected.id}
      options={voices.map(({ id, name }) => ({ value: id, label: name }))}
      onChange={props.onSelect}
    />
  );
}
