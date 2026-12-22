import { useCallback, useEffect, useReducer, useRef, useState, type RefObject } from 'react';
import type { CharacterRenderer } from '../character/renderer';
import { useListening } from '../listening/useListening';
import type { ErrorCode } from '../shared/generated/ErrorCode';
import type { ErrorPayload } from '../shared/generated/ErrorPayload';
import type { Settings } from '../shared/generated/Settings';
import type { TurnEvent } from '../shared/generated/TurnEvent';
import { commands, toErrorPayload } from '../shared/ipc';
import { events } from '../shared/events';
import { useTauriEvent } from '../shared/useTauriEvent';
import { useSpeech } from '../speech/useSpeech';
import { bubbleLifetimeMs, companionReducer, initialState } from './state';

/** Rust와 주고받는 일을 맡고, 화면에는 상태와 동작만 내보낸다. */
export function useCompanion(renderer: RefObject<CharacterRenderer | null>) {
  const [state, dispatch] = useReducer(companionReducer, initialState);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [hovered, setHovered] = useState(false);

  const report = useCallback((error: unknown) => {
    dispatch({ type: 'notice', error: toErrorPayload(error) });
  }, []);

  /** 이미 알린 음성 문제. 답할 때마다 같은 안내를 되풀이하지 않는다. */
  const toldVoiceProblems = useRef(new Set<ErrorCode>());
  const { speaking, speak, hush } = useSpeech({
    volume: settings?.tts.volume ?? 1,
    onMouth: (openness) => renderer.current?.setMouthOpenness(openness),
    onFailure: (error: ErrorPayload) => {
      if (toldVoiceProblems.current.has(error.code)) return;
      toldVoiceProblems.current.add(error.code);
      dispatch({ type: 'voice_failed', error });
    },
  });

  const listening = useListening();
  const { listen, cancel: cancelListening } = listening;

  useTauriEvent<TurnEvent>(events.turn, (event) => {
    dispatch({ type: 'turn', event });
    if (event.type === 'started') hush();
    if (event.type === 'completed' && event.speak) void speak(event.text);
  });
  useTauriEvent<Settings>(events.settingsChanged, (next) => {
    toldVoiceProblems.current.clear();
    setSettings(next);
  });

  useEffect(() => {
    commands.bootstrap().then((bootstrap) => {
      setSettings(bootstrap.settings);
      const notice = bootstrap.notices[0];
      if (notice) dispatch({ type: 'notice', error: notice });
    }, report);
  }, [report]);

  const { phase, bubbleOpen, reply, notice } = state;
  useEffect(() => {
    if (!bubbleOpen || phase !== 'idle' || hovered || speaking) return;
    const timer = setTimeout(() => dispatch({ type: 'dismiss' }), bubbleLifetimeMs({ reply, notice }));
    return () => clearTimeout(timer);
  }, [bubbleOpen, phase, hovered, speaking, reply, notice]);

  const send = useCallback(
    (text: string) => {
      cancelListening();
      hush();
      dispatch({ type: 'send', text });
      commands.sendMessage(text).catch(report);
    },
    [cancelListening, hush, report],
  );
  const stop = useCallback(() => void commands.cancelReply().catch(report), [report]);
  /** 말풍선을 닫는다. 듣거나 답변하거나 읽는 중이었다면 그것도 멈춘다. */
  const dismiss = useCallback(() => {
    cancelListening();
    if (phase !== 'idle') stop();
    hush();
    setHovered(false);
    dispatch({ type: 'dismiss' });
  }, [cancelListening, phase, stop, hush]);
  /** 말을 듣고 그대로 대화로 보낸다. 알아듣지 못하면 이유를 알리고, 글로는 계속 대화할 수 있다. */
  const talk = useCallback(() => {
    // 캐릭터의 목소리가 마이크로 다시 들어가지 않게 먼저 조용히 한다.
    dismiss();
    listen().then((heard) => {
      if (heard) send(heard);
    }, report);
  }, [dismiss, listen, send, report]);

  return { state, settings, speaking, listening, send, stop, hush, dismiss, talk, setHovered, report };
}
