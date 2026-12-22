import { useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from 'react';
import type { ListeningStage } from '../listening/useListening';

const MAX_LENGTH = 4000;

interface Props {
  name: string;
  busy: boolean;
  /** 음성 입력을 껐으면 `null` */
  listening: ListeningStage | null;
  onSend: (text: string) => void;
  onStop: () => void;
  onListen: () => void;
  onFinishListening: () => void;
  onCancelListening: () => void;
  onClose: () => void;
}

export function InputBar(props: Props) {
  const { name, busy, listening, onSend, onStop, onClose } = props;
  const { onListen, onFinishListening, onCancelListening } = props;
  const hearing = listening !== null && listening !== 'off';
  const field = useRef<HTMLTextAreaElement>(null);
  const [text, setText] = useState('');
  const canSend = text.trim() !== '';

  useEffect(() => field.current?.focus(), []);

  // 줄 수에 맞춰 높이를 늘린다. 최대 높이는 CSS가 정한다.
  useEffect(() => {
    const element = field.current;
    if (!element) return;
    element.style.height = 'auto';
    element.style.height = `${element.scrollHeight}px`;
  }, [text]);

  const send = () => {
    if (!canSend) return;
    onSend(text.trim());
    setText('');
  };

  const onKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    // 한글을 조합하는 중에 누른 Enter는 글자를 확정하는 키다. 여기서 보내면 마지막 글자가 두 번 들어간다.
    if (event.nativeEvent.isComposing || event.keyCode === 229) return;
    if (event.key === 'Enter' && !event.shiftKey) {
      event.preventDefault();
      send();
    } else if (event.key === 'Escape') {
      if (hearing) onCancelListening();
      else onClose();
    }
  };

  return (
    <div className="input-bar">
      <textarea
        ref={field}
        rows={1}
        value={text}
        maxLength={MAX_LENGTH}
        placeholder={`${name}에게 말하기`}
        aria-label={`${name}에게 할 말`}
        onChange={(event) => setText(event.target.value)}
        onKeyDown={onKeyDown}
      />
      {/* 버튼은 하나만 두고 지금 할 수 있는 일로 바꾼다. 적은 글이 있으면 언제나 보내기다. */}
      {canSend ? (
        <RoundButton label="보내기" onClick={send} icon={<SendIcon />} />
      ) : listening === 'opening' || listening === 'transcribing' ? (
        <RoundButton label="그만두기" onClick={onCancelListening} icon={<StopIcon />} />
      ) : listening === 'listening' ? (
        <RoundButton label="다 말했어요" onClick={onFinishListening} icon={<CheckIcon />} />
      ) : busy ? (
        <RoundButton label="답변 멈추기" onClick={onStop} icon={<StopIcon />} />
      ) : listening === 'off' ? (
        <RoundButton label="말로 하기" onClick={onListen} icon={<MicIcon />} />
      ) : (
        <RoundButton label="보내기" icon={<SendIcon />} />
      )}
    </div>
  );
}

function RoundButton({ label, icon, onClick }: { label: string; icon: ReactNode; onClick?: () => void }) {
  return (
    <button
      type="button"
      className="round-button"
      aria-label={label}
      title={label}
      disabled={!onClick}
      onClick={onClick}
    >
      {icon}
    </button>
  );
}

function SendIcon() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <path d="M12 19V6M6 11.5 12 5.5l6 6" fill="none" stroke="currentColor" strokeWidth="2.4" />
    </svg>
  );
}

function StopIcon() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <rect x="7" y="7" width="10" height="10" rx="2" fill="currentColor" />
    </svg>
  );
}

function MicIcon() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <rect x="9" y="3.5" width="6" height="11" rx="3" fill="currentColor" />
      <path d="M5.5 11.5a6.5 6.5 0 0 0 13 0M12 18v3" fill="none" stroke="currentColor" strokeWidth="2" />
    </svg>
  );
}

function CheckIcon() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <path d="m5.5 12.5 4.5 4.5 8.5-9.5" fill="none" stroke="currentColor" strokeWidth="2.6" />
    </svg>
  );
}
