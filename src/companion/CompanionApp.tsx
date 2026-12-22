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

/** 화면만 보내고 따로 적은 말이 없을 때 */
const DEFAULT_SCREEN_TEXT = '지금 내 화면이에요. 같이 봐 주세요.';

export function CompanionApp() {
  const renderer = useRef<CharacterRenderer | null>(null);
  const companion = useCompanion(renderer);
  const { state, settings, speaking, listening, screen } = companion;
  const { send, stop, hush, dismiss, talk, showScreen, setHovered, report } = companion;
  const [inputOpen, setInputOpen] = useState(false);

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
  // 체험 모드는 그림을 볼 수 없어서 화면 버튼을 보여 주지 않는다.
  const canShowScreen = settings.screen.enabled && settings.llm.provider !== 'demo';

  return (
    <main className="companion">
      {(state.bubbleOpen || listening.stage !== 'off' || screen.offer) && (
        <SpeechBubble
          phase={state.phase}
          listening={listening}
          screen={screen.offer}
          said={state.said}
          reply={state.reply}
          notice={state.notice}
          speaking={speaking}
          canRetry={state.retryText !== null}
          onRetry={() => state.retryText && send(state.retryText)}
          onOpenSettings={openSettings}
          onHush={hush}
          onAcceptScreen={() => send(DEFAULT_SCREEN_TEXT)}
          onDropScreen={screen.drop}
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
        {inputOpen && (
          <InputBar
            name={name}
            busy={busy}
            listening={settings.stt.provider === 'off' ? null : listening.stage}
            screen={!canShowScreen ? 'unavailable' : screen.offer ? 'attached' : 'available'}
            onShowScreen={showScreen}
            onDropScreen={screen.drop}
            onSend={(text) => send(text || DEFAULT_SCREEN_TEXT)}
            onStop={stop}
            onListen={talk}
            onFinishListening={listening.finish}
            onCancelListening={listening.cancel}
            onClose={closeInput}
          />
        )}
      </div>
    </main>
  );
}
