import { useCallback, useEffect, useState } from 'react';
import type { ErrorPayload } from '../shared/generated/ErrorPayload';
import type { MessagePage } from '../shared/generated/MessagePage';
import { commands, toErrorPayload } from '../shared/ipc';

const EMPTY: MessagePage = { messages: [], hasOlder: false };

/** 저장된 대화. 처음에는 최근 것만 읽고, 위로 올라가면서 더 읽는다. */
export function useHistory() {
  const [history, setHistory] = useState<MessagePage | null>(null);
  const [error, setError] = useState<ErrorPayload | null>(null);

  const show = useCallback((next: MessagePage) => {
    setHistory(next);
    setError(null);
  }, []);
  const fail = useCallback((reason: unknown) => setError(toErrorPayload(reason)), []);

  // 다른 창에서 이야기하고 돌아오면 새 대화가 보이게 한다.
  useEffect(() => {
    const refresh = () => void commands.listMessages().then(show, fail);
    refresh();
    window.addEventListener('focus', refresh);
    return () => window.removeEventListener('focus', refresh);
  }, [show, fail]);

  const loadOlder = useCallback(() => {
    const shown = history ?? EMPTY;
    const add = (older: MessagePage) => show({ ...older, messages: [...older.messages, ...shown.messages] });
    return commands.listMessages(shown.messages[0]?.id).then(add, fail);
  }, [history, show, fail]);
  const clear = useCallback(() => commands.clearMessages().then(() => show(EMPTY), fail), [show, fail]);

  return { history, error, loadOlder, clear };
}
