import { useCallback, useEffect, useRef, useState } from 'react';
import type { ListenEvent } from '../shared/generated/ListenEvent';
import { events } from '../shared/events';
import { commands } from '../shared/ipc';
import { useTauriEvent } from '../shared/useTauriEvent';

/** 마이크를 여는 중 → 듣는 중 → 글로 바꾸는 중 */
export type ListeningStage = 'off' | 'opening' | 'listening' | 'transcribing';

/** 마이크로 한 번 듣는다. 녹음과 인식은 Rust가 하고 여기서는 진행 상태만 따라간다. */
export function useListening() {
  const [stage, setStage] = useState<ListeningStage>('off');
  const [level, setLevel] = useState(0);
  /** 마지막으로 듣기 시작한 번호. 그만둔 뒤에 도착한 결과를 버리는 데 쓴다. */
  const turn = useRef(0);
  const active = useRef(false);

  useTauriEvent<ListenEvent>(events.listening, (event) => {
    if (!active.current) return;
    switch (event.type) {
      case 'ready':
        return setStage('listening');
      case 'level':
        return setLevel(event.level);
      case 'transcribing':
        setLevel(0);
        return setStage('transcribing');
    }
  });

  /** 말이 끝나면 들은 글을, 그만두면 `null`을 돌려준다. 실패하면 예외를 던진다. */
  const listen = useCallback(async (): Promise<string | null> => {
    const mine = (turn.current += 1);
    active.current = true;
    setLevel(0);
    setStage('opening');
    try {
      const text = await commands.listen();
      return mine === turn.current ? text : null;
    } catch (error) {
      if (mine !== turn.current) return null;
      throw error;
    } finally {
      if (mine === turn.current) {
        active.current = false;
        setStage('off');
      }
    }
  }, []);

  /** 침묵을 기다리지 않고 지금까지 한 말을 글로 바꾼다. */
  const finish = useCallback(() => void commands.finishListening().catch(() => {}), []);

  const cancel = useCallback(() => {
    if (!active.current) return;
    active.current = false;
    turn.current += 1;
    setStage('off');
    commands.cancelListening().catch(() => {});
  }, []);

  // 창이 닫히면 마이크를 켜 둔 채로 남기지 않는다.
  useEffect(() => cancel, [cancel]);

  return { stage, level, listen, finish, cancel };
}

export type Listening = ReturnType<typeof useListening>;
