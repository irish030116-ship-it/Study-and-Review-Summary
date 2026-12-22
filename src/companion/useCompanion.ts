import { useCallback, useEffect, useReducer, useRef, useState, type RefObject } from 'react';
import type { CharacterRenderer } from '../character/renderer';
import { useListening } from '../listening/useListening';
import { useScreenShare } from '../screen/useScreenShare';
import type { ErrorCode } from '../shared/generated/ErrorCode';
import type { ErrorPayload } from '../shared/generated/ErrorPayload';
import type { Insets } from '../shared/generated/Insets';
import type { Settings } from '../shared/generated/Settings';
import type { TurnEvent } from '../shared/generated/TurnEvent';
import { commands, toErrorPayload } from '../shared/ipc';
import { events } from '../shared/events';
import { useTauriEvent } from '../shared/useTauriEvent';
import { useSpeech } from '../speech/useSpeech';
import { firstGreeting } from './greeting';
import { bubbleLifetimeMs, companionReducer, initialState } from './state';

const NO_INSETS: Insets = { top: 0, right: 0, bottom: 0, left: 0 };

/** Rust와 주고받는 일을 맡고, 화면에는 상태와 동작만 내보낸다. */
export function useCompanion(renderer: RefObject<CharacterRenderer | null>) {
  const [state, dispatch] = useReducer(companionReducer, initialState);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [insets, setInsets] = useState<Insets>(NO_INSETS);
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
  const screen = useScreenShare(report);
  const { look, drop: dropScreen, accept: acceptScreen } = screen;

  useTauriEvent<TurnEvent>(events.turn, (event) => {
    dispatch({ type: 'turn', event });
    if (event.type === 'started') hush();
    if (event.type === 'completed' && event.speak) void speak(event.text);
  });
  useTauriEvent<Settings>(events.settingsChanged, (next) => {
    toldVoiceProblems.current.clear();
    setSettings(next);
  });

  useTauriEvent<Insets>(events.insets, setInsets);

  useEffect(() => {
    commands.bootstrap().then((bootstrap) => {
      setSettings(bootstrap.settings);
      setInsets(bootstrap.insets);
      const notice = bootstrap.notices[0];
      if (notice) dispatch({ type: 'notice', error: notice });
      else if (bootstrap.firstRun) dispatch({ type: 'greet', text: firstGreeting(bootstrap.settings) });
    }, report);
  }, [report]);

  const { phase, bubbleOpen, reply, notice } = state;
  useEffect(() => {
    if (!bubbleOpen || phase !== 'idle' || hovered || speaking) return;
    const timer = setTimeout(() => dispatch({ type: 'dismiss' }), bubbleLifetimeMs({ reply, notice }));
    return () => clearTimeout(timer);
  }, [bubbleOpen, phase, hovered, speaking, reply, notice]);

  /** 보낼지 고르던 화면이 있으면 함께 보낸다. */
  const send = useCallback(
    (text: string) => {
      cancelListening();
      hush();
      dispatch({ type: 'send', text });
      commands.sendMessage(text, acceptScreen()).catch(report);
    },
    [cancelListening, hush, acceptScreen, report],
  );
  const stop = useCallback(() => void commands.cancelReply().catch(report), [report]);
  /** 듣거나 답변하거나 읽는 중이었다면 멈추고 말풍선을 비운다. */
  const settle = useCallback(() => {
    cancelListening();
    if (phase !== 'idle') stop();
    hush();
    setHovered(false);
    dispatch({ type: 'dismiss' });
  }, [cancelListening, phase, stop, hush]);
  /** 말풍선을 닫는다. 보낼지 고르던 화면도 지운다. */
  const dismiss = useCallback(() => {
    settle();
    dropScreen();
  }, [settle, dropScreen]);
  /** 말을 듣고 그대로 대화로 보낸다. 알아듣지 못하면 이유를 알리고, 글로는 계속 대화할 수 있다. */
  const talk = useCallback(() => {
    // 캐릭터의 목소리가 마이크로 다시 들어가지 않게 먼저 조용히 한다.
    settle();
    listen().then((heard) => {
      if (heard) send(heard);
    }, report);
  }, [settle, listen, send, report]);
  /** 화면을 한 장 가져와서 보낼지 묻는다. */
  const showScreen = useCallback(() => {
    settle();
    void look();
  }, [settle, look]);

  return {
    state,
    settings,
    insets,
    speaking,
    listening,
    screen,
    send,
    stop,
    hush,
    dismiss,
    talk,
    showScreen,
    setHovered,
    report,
  };
}
