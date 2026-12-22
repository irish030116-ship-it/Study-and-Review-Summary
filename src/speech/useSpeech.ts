import { useCallback, useEffect, useRef, useState } from 'react';
import type { ErrorPayload } from '../shared/generated/ErrorPayload';
import { commands, toErrorPayload } from '../shared/ipc';
import { SpeechPlayer } from './SpeechPlayer';

/** 소리로 바꾸는 데는 성공했지만 이 PC에서 재생하지 못했을 때 */
const PLAYBACK_FAILED: ErrorPayload = {
  code: 'tts_failed',
  message: '목소리를 재생하지 못했어요.',
  hint: '스피커나 이어폰 연결을 확인해 주세요. 답변은 글로 계속 보여 드릴게요.',
  settingsTab: null,
};

interface Options {
  /** 0~1 */
  volume: number;
  onMouth?: (openness: number) => void;
  onFailure: (error: ErrorPayload) => void;
}

/** 글을 소리로 들려준다. 실패해도 예외를 던지지 않고 `onFailure`로만 알린다. */
export function useSpeech(options: Options) {
  const latest = useRef(options);
  useEffect(() => {
    latest.current = options;
  });
  const player = useRef<SpeechPlayer | null>(null);
  /** 마지막으로 읽기 시작한 번호. 소리를 만드는 동안 새 말이 시작되면 앞의 것은 버린다. */
  const turn = useRef(0);
  const [speaking, setSpeaking] = useState(false);

  const hush = useCallback(() => {
    turn.current += 1;
    player.current?.stop();
    setSpeaking(false);
  }, []);

  const speak = useCallback(
    async (text: string) => {
      hush();
      const mine = turn.current;
      setSpeaking(true);
      let failure: ErrorPayload | null = null;
      try {
        const audio = await commands.synthesizeSpeech(text);
        if (mine !== turn.current) return;
        if (audio.byteLength > 0) {
          player.current ??= new SpeechPlayer((openness) => latest.current.onMouth?.(openness));
          await player.current.play(audio, latest.current.volume).catch(() => {
            failure = PLAYBACK_FAILED;
          });
        }
      } catch (reason) {
        failure = toErrorPayload(reason);
      }
      if (mine !== turn.current) return;
      setSpeaking(false);
      if (failure) latest.current.onFailure(failure);
    },
    [hush],
  );

  useEffect(
    () => () => {
      turn.current += 1;
      player.current?.dispose();
      player.current = null;
    },
    [],
  );

  return { speaking, speak, hush };
}
