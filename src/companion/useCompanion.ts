import { useCallback, useEffect, useReducer, useRef, useState, type RefObject } from 'react';
import type { CharacterRenderer } from '../character/renderer';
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
      hush();
      dispatch({ type: 'send', text });
      commands.sendMessage(text).catch(report);
    },
    [hush, report],
  );
  const stop = useCallback(() => void commands.cancelReply().catch(report), [report]);
  /** 말풍선을 닫는다. 답변하는 중이었다면 답변도, 읽는 중이었다면 소리도 멈춘다. */
  const dismiss = useCallback(() => {
    if (phase !== 'idle') stop();
    hush();
    setHovered(false);
    dispatch({ type: 'dismiss' });
  }, [phase, stop, hush]);

  return { state, settings, speaking, send, stop, hush, dismiss, setHovered, report };
}
