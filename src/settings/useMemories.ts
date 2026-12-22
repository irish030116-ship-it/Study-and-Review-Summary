import { useCallback, useEffect, useState } from 'react';
import { events } from '../shared/events';
import type { ErrorPayload } from '../shared/generated/ErrorPayload';
import type { Memory } from '../shared/generated/Memory';
import { commands, toErrorPayload } from '../shared/ipc';
import { useTauriEvent } from '../shared/useTauriEvent';

/** 저장된 기억. 대화하면서 새로 생긴 기억도 바로 보인다. */
export function useMemories() {
  const [memories, setMemories] = useState<Memory[] | null>(null);
  const [error, setError] = useState<ErrorPayload | null>(null);

  const refresh = useCallback(
    () => commands.listMemories().then(setMemories, (reason: unknown) => setError(toErrorPayload(reason))),
    [],
  );
  useEffect(() => void refresh(), [refresh]);
  useTauriEvent(events.memoriesChanged, () => void refresh());

  /** 기억을 바꾸고 목록을 다시 읽는다. 성공했으면 `true`. */
  const change = useCallback(
    async (work: Promise<unknown>): Promise<boolean> => {
      try {
        await work;
        setError(null);
        await refresh();
        return true;
      } catch (reason) {
        setError(toErrorPayload(reason));
        return false;
      }
    },
    [refresh],
  );

  return { memories, error, change };
}
