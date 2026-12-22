import { useCallback, useEffect, useState } from 'react';
import type { KeyStatus } from '../shared/generated/KeyStatus';
import type { SecretSlot } from '../shared/generated/SecretSlot';
import { commands } from '../shared/ipc';

/** 서버 주소가 바뀌면 쓰는 키도 달라질 수 있어서 `endpoint`가 바뀔 때마다 다시 확인한다. */
export function useKeyStatus(slot: SecretSlot, endpoint: string) {
  const [status, setStatus] = useState<KeyStatus | null>(null);
  const refresh = useCallback(() => {
    commands.keyStatus().then(
      (all) => setStatus(all.find((entry) => entry.slot === slot) ?? null),
      () => setStatus(null),
    );
  }, [slot]);
  useEffect(refresh, [refresh, endpoint]);
  return { status, refresh };
}
