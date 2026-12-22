import { useId, useState } from 'react';
import type { KeyStatus } from '../shared/generated/KeyStatus';
import type { SecretSlot } from '../shared/generated/SecretSlot';
import { commands, toErrorPayload } from '../shared/ipc';
import { useKeyStatus } from './useKeyStatus';

/** API 키 입력칸. 저장한 키는 다시 보여 주지 않고, 어디에 있는 키를 쓰는지만 알려 준다. */
export function ApiKeyField({ slot, endpoint }: { slot: SecretSlot; endpoint: string }) {
  const id = useId();
  const { status, refresh } = useKeyStatus(slot, endpoint);
  const [draft, setDraft] = useState('');
  const [problem, setProblem] = useState<string | null>(null);

  const run = (work: Promise<void>) => {
    work.then(
      () => {
        setDraft('');
        setProblem(null);
        refresh();
      },
      (reason: unknown) => setProblem(toErrorPayload(reason).message),
    );
  };

  return (
    <form
      className="field"
      onSubmit={(event) => {
        event.preventDefault();
        if (draft.trim()) run(commands.saveApiKey(slot, draft));
      }}
    >
      <label htmlFor={id}>API 키</label>
      <div className="row">
        <input
          id={id}
          type="password"
          autoComplete="off"
          value={draft}
          placeholder={status?.source.type === 'settings' ? '새 키로 바꾸려면 입력하세요' : '키 붙여 넣기'}
          onChange={(event) => setDraft(event.target.value)}
        />
        <button type="submit" disabled={!draft.trim()}>
          저장
        </button>
        {status?.source.type === 'settings' && (
          <button type="button" onClick={() => run(commands.deleteApiKey(slot))}>
            지우기
          </button>
        )}
      </div>
      {status && <p className="hint">{describeKey(status)}</p>}
      {problem && (
        <p className="problem" role="alert">
          {problem}
        </p>
      )}
    </form>
  );
}

export function describeKey({ source, envVar, persistent }: KeyStatus): string {
  switch (source.type) {
    case 'settings':
      return persistent
        ? '저장한 키를 사용하고 있어요. 키는 Windows 자격 증명 관리자에 보관돼요.'
        : '저장한 키를 사용하고 있어요. 이 환경에서는 앱을 끄면 키가 사라져요.';
    case 'environment':
      return `환경 변수 ${source.variable}의 키를 사용하고 있어요.`;
    case 'shared_with_llm':
      return '같은 서버를 쓰는 대화 모델의 키를 함께 사용하고 있어요.';
    case 'none':
      return `키가 없어요. 이 PC에서 실행하는 서버는 보통 키가 필요 없어요. 환경 변수 ${envVar}로 넣을 수도 있어요.`;
  }
}
