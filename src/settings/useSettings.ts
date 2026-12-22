import { useCallback, useEffect, useState } from 'react';
import { events } from '../shared/events';
import type { ErrorPayload } from '../shared/generated/ErrorPayload';
import type { Settings } from '../shared/generated/Settings';
import { commands, toErrorPayload, type SettingsPatch } from '../shared/ipc';
import { useTauriEvent } from '../shared/useTauriEvent';

export type UpdateSettings = (patch: SettingsPatch) => Promise<void>;

/** 설정은 바꾸는 즉시 저장한다. 저장에 실패하면 이유를 알리고 화면은 저장된 값으로 돌아간다. */
export function useSettings() {
  const [settings, setSettings] = useState<Settings | null>(null);
  const [error, setError] = useState<ErrorPayload | null>(null);

  useTauriEvent<Settings>(events.settingsChanged, setSettings);
  useEffect(() => {
    commands.getSettings().then(setSettings, (reason: unknown) => setError(toErrorPayload(reason)));
  }, []);

  const update = useCallback<UpdateSettings>(async (patch) => {
    try {
      setSettings(await commands.updateSettings(patch));
      setError(null);
    } catch (reason) {
      setError(toErrorPayload(reason));
    }
  }, []);

  return { settings, update, error };
}
