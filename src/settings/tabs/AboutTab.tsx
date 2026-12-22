import { useEffect, useState, type ReactNode } from 'react';
import { describeDestination } from '../../shared/destination';
import type { AppInfo } from '../../shared/generated/AppInfo';
import type { ErrorPayload } from '../../shared/generated/ErrorPayload';
import type { Settings } from '../../shared/generated/Settings';
import { commands, toErrorPayload } from '../../shared/ipc';
import { Section } from '../fields';
import type { TabProps } from '../SettingsApp';
import { useEndpoint } from '../useEndpoint';

export function AboutTab({ settings }: TabProps) {
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [error, setError] = useState<ErrorPayload | null>(null);
  const fail = (reason: unknown) => setError(toErrorPayload(reason));
  useEffect(() => void commands.appInfo().then(setInfo, fail), []);

  return (
    <>
      <Section title="지금 설정으로 오가는 정보">
        <dl className="facts">
          {describeTraffic(settings).map(({ label, value }) => (
            <div key={label}>
              <dt>{label}</dt>
              <dd>{value}</dd>
            </div>
          ))}
        </dl>
      </Section>
      <Section title="저장하는 곳">
        <p>
          대화, 기억, 설정, 로그는 이 폴더에만 저장해요. API 키는 Windows 자격 증명 관리자에 따로 저장해요.
        </p>
        <div className="row">
          <code>{info?.dataDir}</code>
          <button type="button" onClick={() => void commands.openDataFolder().catch(fail)}>
            폴더 열기
          </button>
        </div>
        {error && (
          <p className="problem" role="alert">
            {error.message} {error.hint}
          </p>
        )}
      </Section>
      <p className="hint">Desk Companion {info?.version}</p>
    </>
  );
}

/** 켜 둔 기능마다 무엇이 어디로 가는지 정리한다. */
function describeTraffic({ llm, stt, tts, screen, proactive }: Settings) {
  const demo = llm.provider === 'demo';
  const speechToText = {
    off: '꺼져 있어요.',
    local_whisper: '이 PC에서 알아들어요. 녹음은 저장하지 않아요.',
    openai_compatible: <Destination url={stt.baseUrl} sends="녹음한 목소리" />,
  } satisfies Record<typeof stt.provider, ReactNode>;
  const textToSpeech = {
    off: '꺼져 있어요.',
    system: '이 PC에 들어 있는 음성으로 읽어요.',
    openai_compatible: <Destination url={tts.baseUrl} sends="읽을 글" />,
  } satisfies Record<typeof tts.provider, ReactNode>;
  const activity = !proactive.enabled
    ? '꺼져 있어요. 어떤 앱을 쓰는지 확인하지 않아요.'
    : proactive.useLlm && !demo
      ? '먼저 말을 걸 때 앱 이름과 사용 시간을 대화 서버로 보내요.'
      : '이 PC에서만 재고, 어떤 앱을 썼는지는 저장하지 않아요.';
  return [
    {
      label: '대화',
      value: demo ? (
        '체험 모드라서 아무것도 보내지 않아요.'
      ) : (
        <Destination url={llm.baseUrl} sends="대화와 관련 기억" />
      ),
    },
    { label: '음성 인식', value: speechToText[stt.provider] },
    { label: '음성 출력', value: textToSpeech[tts.provider] },
    { label: '쓰는 앱', value: activity },
    {
      label: '화면',
      value: screen.enabled ? '“보여 주기”를 누른 그림만 대화 서버로 보내요.' : '꺼져 있어요.',
    },
  ];
}

function Destination({ url, sends }: { url: string; sends: string }) {
  const endpoint = useEndpoint(url);
  if (!endpoint) return null;
  return 'info' in endpoint ? describeDestination(endpoint.info, sends) : endpoint.error.message;
}
