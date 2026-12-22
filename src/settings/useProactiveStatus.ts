import { useEffect, useState } from 'react';
import type { ProactiveSettings } from '../shared/generated/ProactiveSettings';
import type { ProactiveStatus } from '../shared/generated/ProactiveStatus';
import { commands } from '../shared/ipc';

const REFRESH_MS = 3000;

/** 화면을 보고 있는 동안 앱 사용 시간을 계속 새로 읽는다. 설정을 바꾸면 바로 다시 읽는다. */
export function useProactiveStatus(settings: ProactiveSettings): ProactiveStatus | null {
  const [status, setStatus] = useState<ProactiveStatus | null>(null);
  useEffect(() => {
    let stale = false;
    const refresh = () => {
      commands.proactiveStatus().then(
        (next) => !stale && setStatus(next),
        // 잠깐 읽지 못해도 보던 값을 그대로 두고 다음에 다시 읽는다.
        () => undefined,
      );
    };
    refresh();
    const timer = setInterval(refresh, REFRESH_MS);
    return () => {
      stale = true;
      clearInterval(timer);
    };
  }, [settings]);
  return status;
}
