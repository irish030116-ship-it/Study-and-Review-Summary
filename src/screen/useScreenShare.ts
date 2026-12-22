import { useCallback, useRef, useState } from 'react';
import type { ScreenOffer } from '../shared/generated/ScreenOffer';
import { commands } from '../shared/ipc';

export interface ScreenShare {
  /** 보낼지 고르고 있는 화면 */
  offer: ScreenOffer | null;
  /** 화면을 한 장 가져와서 보여 준다. */
  look: () => Promise<void>;
  /** 보내지 않고 지운다. */
  drop: () => void;
  /** 보내기로 하고 번호를 꺼낸다. 고르고 있는 화면이 없으면 `null`이다. */
  accept: () => number | null;
}

/** 화면을 가져와서 보내기 전까지의 일을 맡는다. 그림은 Rust가 들고 있고 여기서는 미리 보기만 보여 준다. */
export function useScreenShare(onFailure: (reason: unknown) => void): ScreenShare {
  const [offer, setOffer] = useState<ScreenOffer | null>(null);
  /** 가장 최근에 가져오기 시작한 순서. 그사이 그만두었으면 늦게 도착한 그림을 버린다. */
  const latest = useRef(0);

  const look = useCallback(async () => {
    const current = ++latest.current;
    try {
      const next = await commands.captureScreen();
      if (current === latest.current) setOffer(next);
      else await commands.discardScreen();
    } catch (reason) {
      if (current === latest.current) onFailure(reason);
    }
  }, [onFailure]);

  const drop = useCallback(() => {
    latest.current += 1;
    setOffer(null);
    // 지우지 못해도 시간이 지나면 Rust가 알아서 지운다.
    void commands.discardScreen().catch(() => undefined);
  }, []);

  const accept = useCallback(() => {
    latest.current += 1;
    setOffer(null);
    return offer?.preview.id ?? null;
  }, [offer]);

  return { offer, look, drop, accept };
}
