import { useEffect, useRef } from 'react';
import { ListeningStatus } from '../listening/ListeningStatus';
import type { Listening } from '../listening/useListening';
import { ScreenCard } from '../screen/ScreenCard';
import type { ErrorPayload } from '../shared/generated/ErrorPayload';
import type { ScreenOffer } from '../shared/generated/ScreenOffer';
import type { SettingsTab } from '../shared/generated/SettingsTab';
import type { Phase } from './state';

interface Props {
  phase: Phase;
  /** 듣는 동안에는 지난 대화 대신 듣는 상태를 보여 준다. */
  listening: Pick<Listening, 'stage' | 'level'>;
  /** 보낼지 고르고 있는 화면. 있으면 대화보다 먼저 보여 준다. */
  screen: ScreenOffer | null;
  said: string;
  reply: string;
  notice: ErrorPayload | null;
  speaking: boolean;
  canRetry: boolean;
  onRetry: () => void;
  onOpenSettings: (tab: SettingsTab) => void;
  onHush: () => void;
  onAcceptScreen: () => void;
  onDropScreen: () => void;
  onClose: () => void;
  onHoverChange: (hovered: boolean) => void;
}

export function SpeechBubble(props: Props) {
  const { phase, listening, screen, said, reply, notice, speaking, canRetry } = props;
  const { onRetry, onOpenSettings, onHush, onAcceptScreen, onDropScreen, onClose, onHoverChange } = props;
  const scroller = useRef<HTMLDivElement>(null);

  // 글자가 늘어나면 마지막 줄이 보이게 한다. 보낼 화면은 위에서부터 확인해야 해서 내리지 않는다.
  useEffect(() => {
    const element = scroller.current;
    if (element && !screen) element.scrollTop = element.scrollHeight;
  }, [reply, notice, screen]);

  return (
    <section
      className="bubble"
      data-hit
      aria-label="말풍선"
      onPointerEnter={() => onHoverChange(true)}
      onPointerLeave={() => onHoverChange(false)}
    >
      <div className="bubble-buttons">
        {speaking && (
          <button type="button" aria-label="소리 멈추기" title="소리 멈추기" onClick={onHush}>
            <SpeakerIcon />
          </button>
        )}
        <button type="button" aria-label="말풍선 닫기" onClick={onClose}>
          ×
        </button>
      </div>
      <div className="bubble-scroll" ref={scroller} role="status" aria-busy={phase !== 'idle'}>
        <ListeningStatus {...listening} />
        {screen && listening.stage === 'off' && (
          <ScreenCard offer={screen} onAccept={onAcceptScreen} onDrop={onDropScreen} />
        )}
        {said && <p className="bubble-said">{said}</p>}
        {phase === 'thinking' && <TypingDots />}
        {reply && <p className="bubble-reply">{reply}</p>}
        {notice && (
          <div className="bubble-notice">
            <p>{notice.message}</p>
            {notice.hint && <p className="bubble-hint">{notice.hint}</p>}
            {(canRetry || notice.settingsTab) && (
              <div className="bubble-actions">
                {canRetry && (
                  <button type="button" onClick={onRetry}>
                    다시 보내기
                  </button>
                )}
                {notice.settingsTab && (
                  <button
                    type="button"
                    onClick={() => notice.settingsTab && onOpenSettings(notice.settingsTab)}
                  >
                    설정 열기
                  </button>
                )}
              </div>
            )}
          </div>
        )}
      </div>
    </section>
  );
}

function TypingDots() {
  return (
    <span className="typing" role="img" aria-label="생각하는 중">
      <i />
      <i />
      <i />
    </span>
  );
}

function SpeakerIcon() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <path d="M4 9.5v5h3.5L12 18.5v-13L7.5 9.5z" fill="currentColor" />
      <path d="M15 9.5a3.5 3.5 0 0 1 0 5M17.5 7a7 7 0 0 1 0 10" fill="none" stroke="currentColor" />
    </svg>
  );
}
