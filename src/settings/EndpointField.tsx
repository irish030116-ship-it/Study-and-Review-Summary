import { useEffect, useState } from 'react';
import type { EndpointInfo } from '../shared/generated/EndpointInfo';
import type { ErrorPayload } from '../shared/generated/ErrorPayload';
import { commands, toErrorPayload } from '../shared/ipc';
import { withJosa } from '../shared/korean';
import { TextField } from './fields';

export interface EndpointPreset {
  label: string;
  url: string;
}

interface Props {
  value: string;
  presets: EndpointPreset[];
  /** 이 서버로 보내는 데이터. "대화 내용과 관련 기억" */
  sends: string;
  onCommit: (url: string) => Promise<void> | void;
}

/** 서버 주소 입력칸. 데이터가 어디로 가는지 항상 함께 보여 준다. */
export function EndpointField({ value, presets, sends, onCommit }: Props) {
  const [result, setResult] = useState<{ info: EndpointInfo } | { error: ErrorPayload } | null>(null);
  useEffect(() => {
    let stale = false;
    commands.describeEndpoint(value).then(
      (info) => !stale && setResult({ info }),
      (reason: unknown) => !stale && setResult({ error: toErrorPayload(reason) }),
    );
    return () => {
      stale = true;
    };
  }, [value]);

  return (
    <>
      <TextField
        label="서버 주소"
        value={value}
        onCommit={onCommit}
        placeholder="http://localhost:11434/v1"
      />
      <div className="row presets">
        {presets.map((preset) => (
          <button
            key={preset.url}
            type="button"
            aria-pressed={preset.url === value}
            onClick={() => void onCommit(preset.url)}
          >
            {preset.label}
          </button>
        ))}
      </div>
      {result && 'info' in result && (
        <p className="hint destination" data-locality={result.info.locality}>
          {describeDestination(result.info, sends)}
        </p>
      )}
      {result && 'info' in result && result.info.insecure && (
        <p className="problem">암호화되지 않은 http 주소예요. 전송 중에 다른 사람이 내용을 볼 수 있어요.</p>
      )}
      {result && 'error' in result && (
        <p className="problem" role="alert">
          {result.error.message} {result.error.hint}
        </p>
      )}
    </>
  );
}

export function describeDestination({ host, locality }: EndpointInfo, sends: string): string {
  switch (locality) {
    case 'this_device':
      return `${withJosa(sends, '은/는')} 이 PC 안에서만 처리되고 밖으로 나가지 않아요.`;
    case 'local_network':
      return `${withJosa(sends, '이/가')} 같은 네트워크의 ${host}(으)로 전송돼요.`;
    case 'internet':
      return `${withJosa(sends, '이/가')} 인터넷을 통해 ${host}(으)로 전송돼요.`;
  }
}
