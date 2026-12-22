import { listen } from '@tauri-apps/api/event';
import { useEffect, useEffectEvent } from 'react';

/** Rust가 보내는 이벤트를 화면이 떠 있는 동안 받는다. */
export function useTauriEvent<T>(name: string, handler: (payload: T) => void): void {
  const onEvent = useEffectEvent(handler);
  useEffect(() => {
    const subscription = listen<T>(name, (event) => onEvent(event.payload));
    return () => {
      void subscription.then((unlisten) => unlisten());
    };
  }, [name]);
}
