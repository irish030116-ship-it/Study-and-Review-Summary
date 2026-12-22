import { useCallback, useEffect, useReducer, useState } from 'react';
import type { Settings } from '../shared/generated/Settings';
import type { TurnEvent } from '../shared/generated/TurnEvent';
import { commands, toErrorPayload } from '../shared/ipc';
import { events } from '../shared/events';
import { useTauriEvent } from '../shared/useTauriEvent';
import { bubbleLifetimeMs, companionReducer, initialState } from './state';

/** Rust와 주고받는 일을 맡고, 화면에는 상태와 동작만 내보낸다. */
export function useCompanion() {
  const [state, dispatch] = useReducer(companionReducer, initialState);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [hovered, setHovered] = useState(false);

  const report = useCallback((error: unknown) => {
    dispatch({ type: 'notice', error: toErrorPayload(error) });
  }, []);

  useTauriEvent<TurnEvent>(events.turn, (event) => dispatch({ type: 'turn', event }));
  useTauriEvent<Settings>(events.settingsChanged, setSettings);

  useEffect(() => {
    commands.bootstrap().then((bootstrap) => {
      setSettings(bootstrap.settings);
      const notice = bootstrap.notices[0];
      if (notice) dispatch({ type: 'notice', error: notice });
    }, report);
  }, [report]);

  const { phase, bubbleOpen, reply, notice } = state;
  useEffect(() => {
    if (!bubbleOpen || phase !== 'idle' || hovered) return;
    const timer = setTimeout(() => dispatch({ type: 'dismiss' }), bubbleLifetimeMs({ reply, notice }));
    return () => clearTimeout(timer);
  }, [bubbleOpen, phase, hovered, reply, notice]);

  const send = useCallback(
    (text: string) => {
      dispatch({ type: 'send', text });
      commands.sendMessage(text).catch(report);
    },
    [report],
  );
  const stop = useCallback(() => void commands.cancelReply().catch(report), [report]);
  /** 말풍선을 닫는다. 답변하는 중이었다면 답변도 멈춘다. */
  const dismiss = useCallback(() => {
    if (phase !== 'idle') stop();
    setHovered(false);
    dispatch({ type: 'dismiss' });
  }, [phase, stop]);

  return { state, settings, send, stop, dismiss, setHovered, report };
}
