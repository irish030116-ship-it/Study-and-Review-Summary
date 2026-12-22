import { useCallback, useEffect, useId, useState } from 'react';
import { events } from '../../shared/events';
import type { ErrorPayload } from '../../shared/generated/ErrorPayload';
import type { WhisperModel } from '../../shared/generated/WhisperModel';
import { commands, toErrorPayload } from '../../shared/ipc';
import { useTauriEvent } from '../../shared/useTauriEvent';
import { ConfirmButton } from '../ConfirmButton';

interface Props {
  selected: string;
  onSelect: (id: string) => void;
}

/** 이 PC에서 쓸 음성 인식 모델을 고르고 내려받는다. */
export function WhisperModelPicker({ selected, onSelect }: Props) {
  const name = useId();
  const [models, setModels] = useState<WhisperModel[]>([]);
  const [problem, setProblem] = useState<ErrorPayload | null>(null);
  const fail = useCallback((reason: unknown) => setProblem(toErrorPayload(reason)), []);

  useEffect(() => {
    commands.listWhisperModels().then(setModels, fail);
  }, [fail]);
  useTauriEvent<WhisperModel[]>(events.whisperModels, setModels);

  const downloading = models.some((model) => model.progress !== null);
  const download = (id: string) => {
    setProblem(null);
    onSelect(id);
    commands.downloadWhisperModel(id).catch(fail);
  };

  return (
    <fieldset className="field">
      <legend>인식 모델</legend>
      <ul className="models">
        {models.map((model) => (
          <li key={model.id}>
            <label>
              <input
                type="radio"
                name={name}
                checked={model.id === selected}
                onChange={() => onSelect(model.id)}
              />
              <span>
                <strong>{model.label}</strong>
                <small>
                  {model.description} {model.sizeMb.toLocaleString()}MB
                </small>
              </span>
            </label>
            {model.progress !== null ? (
              <span className="row">
                <progress value={model.progress} aria-label={`${model.label} 내려받는 중`} />
                <span>{Math.floor(model.progress * 100)}%</span>
                <button type="button" onClick={() => void commands.cancelModelDownload().catch(fail)}>
                  그만 받기
                </button>
              </span>
            ) : model.installed ? (
              <ConfirmButton
                label="지우기"
                description={`${model.label} 지우기`}
                question="모델 파일을 지울까요?"
                confirmLabel="지우기"
                onConfirm={() => void commands.removeWhisperModel(model.id).catch(fail)}
              />
            ) : (
              <button
                type="button"
                aria-label={`${model.label} 내려받기`}
                disabled={downloading}
                onClick={() => download(model.id)}
              >
                내려받기
              </button>
            )}
          </li>
        ))}
      </ul>
      {models.length > 0 && (
        <p className="hint">
          whisper.cpp 프로젝트가 huggingface.co에 올려 둔 파일을 받아요. 받은 뒤에는 인터넷 없이도 인식해요.
        </p>
      )}
      {problem && (
        <p className="problem" role="alert">
          {problem.message} {problem.hint}
        </p>
      )}
    </fieldset>
  );
}
