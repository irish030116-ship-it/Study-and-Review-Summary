import { useEffect, useRef, useState } from 'react';

interface Props {
  label: string;
  /** 스크린 리더가 읽을 이름. 같은 버튼이 여러 개일 때 무엇을 지우는지 구별해 준다. */
  description?: string;
  question: string;
  confirmLabel: string;
  onConfirm: () => void;
}

/** 되돌릴 수 없는 일은 같은 자리에서 한 번 더 묻는다. */
export function ConfirmButton({ label, description, question, confirmLabel, onConfirm }: Props) {
  const [asking, setAsking] = useState(false);
  const cancel = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (asking) cancel.current?.focus();
  }, [asking]);

  if (!asking) {
    return (
      <button type="button" aria-label={description} onClick={() => setAsking(true)}>
        {label}
      </button>
    );
  }
  return (
    <span className="confirm" role="group" aria-label={question}>
      <span>{question}</span>
      <button
        type="button"
        className="danger"
        onClick={() => {
          setAsking(false);
          onConfirm();
        }}
      >
        {confirmLabel}
      </button>
      <button ref={cancel} type="button" onClick={() => setAsking(false)}>
        그만두기
      </button>
    </span>
  );
}
