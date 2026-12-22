import { useEffect, useState } from 'react';
import type { EndpointInfo } from '../shared/generated/EndpointInfo';
import type { ErrorPayload } from '../shared/generated/ErrorPayload';
import { commands, toErrorPayload } from '../shared/ipc';

export type EndpointResult = { info: EndpointInfo } | { error: ErrorPayload };

/** 서버 주소가 어디를 가리키는지 확인한다. 확인하기 전에는 `null`이다. */
export function useEndpoint(url: string): EndpointResult | null {
  const [result, setResult] = useState<EndpointResult | null>(null);
  useEffect(() => {
    let stale = false;
    commands.describeEndpoint(url).then(
      (info) => !stale && setResult({ info }),
      (reason: unknown) => !stale && setResult({ error: toErrorPayload(reason) }),
    );
    return () => {
      stale = true;
    };
  }, [url]);
  return result;
}
