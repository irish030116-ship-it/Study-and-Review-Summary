import { useState } from 'react';
import type { AppUsage } from '../../shared/generated/AppUsage';
import type { ErrorPayload } from '../../shared/generated/ErrorPayload';
import type { ProactiveFrequency } from '../../shared/generated/ProactiveFrequency';
import type { Settings } from '../../shared/generated/Settings';
import { describeDestination } from '../../shared/destination';
import { commands, toErrorPayload } from '../../shared/ipc';
import { Choice, NumberField, Section, Toggle } from '../fields';
import type { TabProps } from '../SettingsApp';
import { useEndpoint } from '../useEndpoint';
import { useProactiveStatus } from '../useProactiveStatus';

const FREQUENCIES: { value: ProactiveFrequency; label: string; description: string }[] = [
  { value: 'rare', label: '가끔', description: '한참 동안 집중했을 때만 말을 걸어요.' },
  { value: 'normal', label: '보통', description: '잊을 만하면 한 번씩 말을 걸어요.' },
  { value: 'often', label: '자주', description: '짧게 자주 쉬고 싶을 때 좋아요.' },
  { value: 'custom', label: '직접 정하기', description: '시간을 분 단위로 정해요.' },
];

export function ProactiveTab({ settings, update }: TabProps) {
  const { proactive, tts } = settings;
  const { enabled } = proactive;
  const status = useProactiveStatus(proactive);
  const canSpeak = tts.provider !== 'off';

  return (
    <>
      <Section>
        <Toggle
          label="먼저 말 걸기"
          hint="같은 앱을 오래 쓰면 캐릭터가 가볍게 말을 걸어요. 끄면 어떤 앱을 쓰는지도 확인하지 않아요."
          checked={enabled}
          onChange={(next) => void update({ proactive: { enabled: next } })}
        />
        <Toggle
          label="소리 내어 말하기"
          hint={
            canSpeak ? '끄면 말풍선으로만 말을 걸어요.' : '음성 출력이 꺼져 있어서 말풍선으로만 말을 걸어요.'
          }
          checked={proactive.speakAloud && canSpeak}
          disabled={!enabled || !canSpeak}
          onChange={(speakAloud) => void update({ proactive: { speakAloud } })}
        />
        <LlmLines settings={settings} onChange={(useLlm) => void update({ proactive: { useLlm } })} />
      </Section>
      {enabled && (
        <>
          <Section title="얼마나 자주">
            <Choice
              label="빈도"
              value={proactive.frequency}
              options={FREQUENCIES}
              onChange={(frequency) => void update({ proactive: { frequency } })}
            />
            {proactive.frequency === 'custom' && (
              <div className="row">
                <NumberField
                  label="같은 앱을 쓴 시간(분)"
                  value={proactive.customThresholdMinutes}
                  min={1}
                  max={600}
                  onCommit={(minutes) => {
                    if (minutes !== null) return update({ proactive: { customThresholdMinutes: minutes } });
                  }}
                />
                <NumberField
                  label="말한 뒤 조용히 있는 시간(분)"
                  value={proactive.customCooldownMinutes}
                  min={1}
                  max={1440}
                  onCommit={(minutes) => {
                    if (minutes !== null) return update({ proactive: { customCooldownMinutes: minutes } });
                  }}
                />
              </div>
            )}
            {status && (
              <p className="hint">
                같은 앱을 {describeMinutes(status.timing.thresholdMinutes)} 넘게 쓰면 한 번 말을 걸고, 그 뒤로{' '}
                {describeMinutes(status.timing.cooldownMinutes)} 동안은 조용히 있어요. 전체 화면으로 게임이나
                발표를 할 때는 끝날 때까지 기다려요.
              </p>
            )}
            <Preview />
          </Section>
          <Section title="지금까지 잰 시간">
            {status?.problem && (
              <p className="problem" role="alert">
                {status.problem.message} {status.problem.hint}
              </p>
            )}
            {status && <UsageList apps={status.apps} />}
            <p className="hint">
              앱 이름과 시간만 재고, 창 제목이나 내용은 보지 않아요. 5분 넘게 쓰지 않은 앱은 목록에서
              사라지고, 앱을 끄면 모두 지워져요.
            </p>
          </Section>
        </>
      )}
    </>
  );
}

/** 켜면 앱 이름이 모델 서버로 나가기 때문에 어디로 가는지 함께 보여 준다. */
function LlmLines({ settings, onChange }: { settings: Settings; onChange: (useLlm: boolean) => void }) {
  const { llm, proactive } = settings;
  const connected = llm.provider !== 'demo';
  const endpoint = useEndpoint(llm.baseUrl);
  const destination =
    endpoint && 'info' in endpoint ? describeDestination(endpoint.info, '앱 이름과 사용 시간') : '';
  return (
    <Toggle
      label="대화 모델로 문장 만들기"
      hint={
        connected
          ? `준비된 말 대신 그때그때 새로운 말을 건네요. ${destination}`
          : '대화 모델을 연결하면 켤 수 있어요. 지금은 준비된 말 중에서 골라요.'
      }
      checked={proactive.useLlm && connected}
      disabled={!proactive.enabled || !connected}
      onChange={onChange}
    />
  );
}

function Preview() {
  const [waiting, setWaiting] = useState(false);
  const [error, setError] = useState<ErrorPayload | null>(null);
  const preview = async () => {
    setWaiting(true);
    setError(null);
    try {
      await commands.previewProactive();
    } catch (reason) {
      setError(toErrorPayload(reason));
    }
    setWaiting(false);
  };
  return (
    <div className="row">
      <button type="button" disabled={waiting} onClick={() => void preview()}>
        {waiting ? '할 말을 고르는 중' : '지금 말 걸어 보기'}
      </button>
      {error && (
        <p className="problem" role="alert">
          {error.message} {error.hint}
        </p>
      )}
    </div>
  );
}

function UsageList({ apps }: { apps: AppUsage[] }) {
  if (apps.length === 0) return <p className="hint">아직 잰 앱이 없어요.</p>;
  return (
    <ul className="usage" aria-label="앱별 사용 시간">
      {apps.map(({ name, seconds, active }) => (
        <li key={name}>
          <span>{name}</span>
          <span>
            {describeMinutes(Math.floor(seconds / 60))}
            {active && ' · 지금 쓰는 중'}
          </span>
        </li>
      ))}
    </ul>
  );
}

function describeMinutes(minutes: number): string {
  if (minutes < 1) return '1분 미만';
  const hours = Math.floor(minutes / 60);
  const rest = minutes % 60;
  return [hours > 0 && `${hours}시간`, rest > 0 && `${rest}분`].filter(Boolean).join(' ');
}
