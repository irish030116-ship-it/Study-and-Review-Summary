import { useState } from 'react';
import type { Memory } from '../../shared/generated/Memory';
import type { MemoryDraft } from '../../shared/generated/MemoryDraft';
import { commands } from '../../shared/ipc';
import { ConfirmButton } from '../ConfirmButton';
import { Section, Toggle } from '../fields';
import { MEMORY_KINDS, MemoryForm } from '../MemoryForm';
import type { TabProps } from '../SettingsApp';
import { useMemories } from '../useMemories';

export function MemoryTab({ settings, update }: TabProps) {
  const { enabled, autoExtract } = settings.memory;
  const { memories, error, change } = useMemories();
  const [editing, setEditing] = useState<number | null>(null);

  const save = async (id: number, draft: MemoryDraft) => {
    const saved = await change(commands.editMemory(id, draft));
    if (saved) setEditing(null);
    return saved;
  };

  return (
    <>
      <Section>
        <Toggle
          label="기억 사용하기"
          hint="대화할 때 관련 있는 기억만 골라서 참고해요. 끄면 저장된 기억을 쓰지 않고, 새로 기억하지도 않아요."
          checked={enabled}
          onChange={(next) => void update({ memory: { enabled: next } })}
        />
        <Toggle
          label="알아서 기억하기"
          hint="취향이나 약속을 말하면 저장해 둬요. 꺼 두어도 “기억해 줘”라고 부탁한 것은 저장해요."
          checked={autoExtract}
          disabled={!enabled}
          onChange={(next) => void update({ memory: { autoExtract: next } })}
        />
      </Section>
      <Section title={memories?.length ? `저장된 기억 ${memories.length}개` : '저장된 기억'}>
        {error && (
          <p className="problem" role="alert">
            {error.message} {error.hint}
          </p>
        )}
        {memories?.length === 0 && (
          <p className="hint">아직 없어요. 대화하면서 하나씩 쌓이고, 아래에서 직접 적을 수도 있어요.</p>
        )}
        {memories &&
          MEMORY_KINDS.map(({ value, label }) => {
            const items = sortForReading(memories.filter(({ kind }) => kind === value));
            if (items.length === 0) return null;
            return (
              <div key={value} className="memory-group">
                <h3>{label}</h3>
                <ul>
                  {items.map((memory) => (
                    <li key={memory.id}>
                      {editing === memory.id ? (
                        <MemoryForm
                          initial={memory}
                          submitLabel="저장"
                          onSubmit={(draft) => save(memory.id, draft)}
                          onCancel={() => setEditing(null)}
                        />
                      ) : (
                        <MemoryRow
                          memory={memory}
                          onEdit={() => setEditing(memory.id)}
                          onDelete={() => void change(commands.deleteMemory(memory.id))}
                        />
                      )}
                    </li>
                  ))}
                </ul>
              </div>
            );
          })}
        {memories && memories.length > 0 && (
          <ConfirmButton
            label="모두 지우기"
            question="저장된 기억을 모두 지울까요? 되돌릴 수 없어요."
            confirmLabel="모두 지우기"
            onConfirm={() => void change(commands.clearMemories())}
          />
        )}
      </Section>
      <Section title="직접 적기">
        <MemoryForm submitLabel="기억 추가" onSubmit={(draft) => change(commands.addMemory(draft))} />
      </Section>
    </>
  );
}

function MemoryRow(props: { memory: Memory; onEdit: () => void; onDelete: () => void }) {
  const { memory, onEdit, onDelete } = props;
  return (
    <div className="memory-row">
      <p>
        {memory.content}
        {memory.dueAt && <small>{describeDue(memory.dueAt)}</small>}
      </p>
      <button type="button" aria-label={`${memory.content} 고치기`} onClick={onEdit}>
        고치기
      </button>
      <ConfirmButton
        label="지우기"
        description={`${memory.content} 지우기`}
        question="지울까요?"
        confirmLabel="지우기"
        onConfirm={onDelete}
      />
    </div>
  );
}

/** 다가오는 약속을 가까운 순서로 먼저, 지난 약속은 최근 순서로 뒤에 둔다. */
function sortForReading(memories: Memory[]): Memory[] {
  const now = Date.now();
  const upcoming = (memory: Memory) => dueTime(memory.dueAt) >= now;
  return memories.toSorted((a, b) => {
    if (!a.dueAt || !b.dueAt) return 0;
    if (upcoming(a) !== upcoming(b)) return upcoming(a) ? -1 : 1;
    const later = a.dueAt.localeCompare(b.dueAt);
    return upcoming(a) ? later : -later;
  });
}

/** 시간이 없는 약속은 그날이 끝날 때까지 다가오는 것으로 본다. */
function dueTime(dueAt: string | null): number {
  if (!dueAt) return 0;
  return new Date(dueAt.includes('T') ? dueAt : `${dueAt}T23:59`).getTime();
}

function describeDue(dueAt: string): string {
  const [day = '', time] = dueAt.split('T');
  const date = new Date(`${day}T${time ?? '00:00'}`);
  const format = (options: Intl.DateTimeFormatOptions) => date.toLocaleString('ko-KR', options);
  const parts = [
    date.getFullYear() !== new Date().getFullYear() && `${date.getFullYear()}년`,
    `${format({ month: 'long', day: 'numeric' })}(${format({ weekday: 'short' })})`,
    time && format({ hour: 'numeric', minute: '2-digit' }),
    dueTime(dueAt) < Date.now() && '· 지난 약속',
  ];
  return parts.filter(Boolean).join(' ');
}
