import { useId, useState } from 'react';
import type { MemoryDraft } from '../shared/generated/MemoryDraft';
import type { MemoryKind } from '../shared/generated/MemoryKind';

export const MEMORY_KINDS: { value: MemoryKind; label: string; example: string }[] = [
  { value: 'preference', label: '취향', example: '매운 음식을 못 먹는다' },
  { value: 'appointment', label: '약속', example: '치과 예약' },
  { value: 'profile', label: '내 정보', example: '사는 곳: 서울' },
  { value: 'fact', label: '그 밖의 사실', example: '고양이 이름: 나비' },
];

interface Props {
  initial?: MemoryDraft;
  submitLabel: string;
  /** 저장에 성공했으면 `true`를 돌려준다. */
  onSubmit: (draft: MemoryDraft) => Promise<boolean>;
  onCancel?: () => void;
}

const EMPTY: MemoryDraft = { kind: 'preference', content: '', importance: 0.7, dueAt: null };

export function MemoryForm({ initial = EMPTY, submitLabel, onSubmit, onCancel }: Props) {
  const id = useId();
  const [kind, setKind] = useState(initial.kind);
  const [content, setContent] = useState(initial.content);
  const [date, setDate] = useState(initial.dueAt?.slice(0, 10) ?? '');
  const [time, setTime] = useState(initial.dueAt?.slice(11) ?? '');
  const appointment = kind === 'appointment';
  const ready = content.trim() !== '' && (!appointment || date !== '');

  const submit = async () => {
    const dueAt = appointment ? (time ? `${date}T${time}` : date) : null;
    const saved = await onSubmit({ kind, content: content.trim(), importance: initial.importance, dueAt });
    if (!saved) return;
    setContent('');
    setDate('');
    setTime('');
  };

  return (
    <form
      className="memory-form"
      onSubmit={(event) => {
        event.preventDefault();
        if (ready) void submit();
      }}
    >
      <label htmlFor={`${id}-kind`}>종류</label>
      <select id={`${id}-kind`} value={kind} onChange={(event) => setKind(event.target.value as MemoryKind)}>
        {MEMORY_KINDS.map(({ value, label }) => (
          <option key={value} value={value}>
            {label}
          </option>
        ))}
      </select>
      <label htmlFor={`${id}-content`}>내용</label>
      <input
        id={`${id}-content`}
        type="text"
        maxLength={120}
        value={content}
        placeholder={`예: ${MEMORY_KINDS.find(({ value }) => value === kind)?.example}`}
        onChange={(event) => setContent(event.target.value)}
      />
      {appointment && (
        <>
          <label htmlFor={`${id}-date`}>날짜</label>
          <input
            id={`${id}-date`}
            type="date"
            value={date}
            onChange={(event) => setDate(event.target.value)}
          />
          <label htmlFor={`${id}-time`}>시간 (선택)</label>
          <input
            id={`${id}-time`}
            type="time"
            value={time}
            onChange={(event) => setTime(event.target.value)}
          />
        </>
      )}
      <div className="row">
        <button type="submit" disabled={!ready}>
          {submitLabel}
        </button>
        {onCancel && (
          <button type="button" onClick={onCancel}>
            취소
          </button>
        )}
      </div>
    </form>
  );
}
