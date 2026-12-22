import { getCurrentWindow } from '@tauri-apps/api/window';
import { useCallback, useRef, useState } from 'react';
import type { CharacterRenderer } from '../character/renderer';
import type { SettingsTab } from '../shared/generated/SettingsTab';
import { commands } from '../shared/ipc';
import { CharacterStage } from './CharacterStage';
import { InputBar } from './InputBar';
import { SpeechBubble } from './SpeechBubble';
import { useCompanion } from './useCompanion';

const CHARACTER_LOAD_FAILED = {
  code: 'internal',
  message: '캐릭터 그림을 불러오지 못했어요.',
  hint: '설정에서 다른 캐릭터를 고르거나 앱을 다시 설치해 주세요.',
  settingsTab: 'character',
} as const;

export function CompanionApp() {
  const { state, settings, send, stop, dismiss, setHovered, report } = useCompanion();
  const [inputOpen, setInputOpen] = useState(false);
  const renderer = useRef<CharacterRenderer | null>(null);

  const toggleInput = useCallback(() => setInputOpen((open) => !open), []);
  const closeInput = useCallback(() => setInputOpen(false), []);
  const startDragging = useCallback(() => void getCurrentWindow().startDragging(), []);
  const openSettings = useCallback(
    (tab?: SettingsTab) => void commands.openSettings(tab).catch(report),
    [report],
  );

  if (!settings) return null;
  const { name, packId } = settings.character;
  const busy = state.phase !== 'idle';

  return (
    <main className="companion">
      {state.bubbleOpen && (
        <SpeechBubble
          phase={state.phase}
          said={state.said}
          reply={state.reply}
          notice={state.notice}
          canRetry={state.retryText !== null}
          onRetry={() => state.retryText && send(state.retryText)}
          onOpenSettings={openSettings}
          onClose={dismiss}
          onHoverChange={setHovered}
        />
      )}
      <CharacterStage
        packId={packId}
        name={name}
        emotion={state.emotion}
        rendererRef={renderer}
        onPress={toggleInput}
        onDragStart={startDragging}
        onLoadFailed={() => report(CHARACTER_LOAD_FAILED)}
      />
      <div className="input-slot">
        {inputOpen && <InputBar name={name} busy={busy} onSend={send} onStop={stop} onClose={closeInput} />}
      </div>
    </main>
  );
}
