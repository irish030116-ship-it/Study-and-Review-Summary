import { useEffect, useRef } from 'react';
import type { ErrorPayload } from '../shared/generated/ErrorPayload';
import type { SettingsTab } from '../shared/generated/SettingsTab';
import type { Phase } from './state';

interface Props {
  phase: Phase;
  said: string;
  reply: string;
  notice: ErrorPayload | null;
  canRetry: boolean;
  onRetry: () => void;
  onOpenSettings: (tab: SettingsTab) => void;
  onClose: () => void;
  onHoverChange: (hovered: boolean) => void;
}

export function SpeechBubble(props: Props) {
  const { phase, said, reply, notice, canRetry, onRetry, onOpenSettings, onClose, onHoverChange } = props;
  const scroller = useRef<HTMLDivElement>(null);

  // 글자가 늘어나면 마지막 줄이 보이게 한다.
  useEffect(() => {
    const element = scroller.current;
    if (element) element.scrollTop = element.scrollHeight;
  }, [reply, notice]);

  return (
    <section
      className="bubble"
      aria-label="말풍선"
      onPointerEnter={() => onHoverChange(true)}
      onPointerLeave={() => onHoverChange(false)}
    >
      <button type="button" className="bubble-close" aria-label="말풍선 닫기" onClick={onClose}>
        ×
      </button>
      <div className="bubble-scroll" ref={scroller} role="status" aria-busy={phase !== 'idle'}>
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
