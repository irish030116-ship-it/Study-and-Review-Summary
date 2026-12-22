import { describeDestination } from '../shared/destination';
import { TextField } from './fields';
import { useEndpoint } from './useEndpoint';

export interface EndpointPreset {
  label: string;
  url: string;
}

interface Props {
  value: string;
  presets?: EndpointPreset[];
  /** 이 서버로 보내는 데이터. "대화 내용과 관련 기억" */
  sends: string;
  onCommit: (url: string) => Promise<void> | void;
}

/** 서버 주소 입력칸. 데이터가 어디로 가는지 항상 함께 보여 준다. */
export function EndpointField({ value, presets = [], sends, onCommit }: Props) {
  const result = useEndpoint(value);
  return (
    <>
      <TextField
        label="서버 주소"
        value={value}
        onCommit={onCommit}
        placeholder="http://localhost:11434/v1"
      />
      {presets.length > 0 && (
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
      )}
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
