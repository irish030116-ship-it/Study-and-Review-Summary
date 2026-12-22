import { useEffect, useRef, useState, type KeyboardEvent } from 'react';

const MAX_LENGTH = 4000;

interface Props {
  name: string;
  busy: boolean;
  onSend: (text: string) => void;
  onStop: () => void;
  onClose: () => void;
}

export function InputBar({ name, busy, onSend, onStop, onClose }: Props) {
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
      onClose();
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
      {busy && !canSend ? (
        <button type="button" className="round-button" aria-label="답변 멈추기" onClick={onStop}>
          <StopIcon />
        </button>
      ) : (
        <button type="button" className="round-button" aria-label="보내기" disabled={!canSend} onClick={send}>
          <SendIcon />
        </button>
      )}
    </div>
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
