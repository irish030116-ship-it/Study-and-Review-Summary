import { useState, type ComponentType } from 'react';
import { events } from '../shared/events';
import type { Settings } from '../shared/generated/Settings';
import type { SettingsTab } from '../shared/generated/SettingsTab';
import { useTauriEvent } from '../shared/useTauriEvent';
import { AboutTab } from './tabs/AboutTab';
import { CharacterTab } from './tabs/CharacterTab';
import { HistoryTab } from './tabs/HistoryTab';
import { LlmTab } from './tabs/LlmTab';
import { MemoryTab } from './tabs/MemoryTab';
import { ProactiveTab } from './tabs/ProactiveTab';
import { ScreenTab } from './tabs/ScreenTab';
import { VoiceTab } from './tabs/VoiceTab';
import { useSettings, type UpdateSettings } from './useSettings';

export interface TabProps {
  settings: Settings;
  update: UpdateSettings;
}

const TABS: { id: SettingsTab; label: string; content: ComponentType<TabProps> }[] = [
  { id: 'character', label: '캐릭터', content: CharacterTab },
  { id: 'llm', label: '대화 모델', content: LlmTab },
  { id: 'voice', label: '음성', content: VoiceTab },
  { id: 'proactive', label: '먼저 말 걸기', content: ProactiveTab },
  { id: 'screen', label: '화면', content: ScreenTab },
  { id: 'memory', label: '기억', content: MemoryTab },
  { id: 'history', label: '대화 기록', content: HistoryTab },
  { id: 'about', label: '정보', content: AboutTab },
];

export function SettingsApp() {
  const { settings, update, error } = useSettings();
  const [active, setActive] = useState<string>(() => window.location.hash.slice(1));
  useTauriEvent<SettingsTab>(events.settingsTab, setActive);

  const tab = TABS.find(({ id }) => id === active) ?? TABS[0];
  if (!tab) return null;
  const Content = tab.content;

  return (
    <div className="settings">
      <nav aria-label="설정 종류">
        {TABS.map(({ id, label }) => (
          <button
            key={id}
            type="button"
            aria-current={id === tab.id ? 'page' : undefined}
            onClick={() => setActive(id)}
          >
            {label}
          </button>
        ))}
      </nav>
      <main key={tab.id}>
        <h1>{tab.label}</h1>
        {error && (
          <p className="problem" role="alert">
            {error.message} {error.hint}
          </p>
        )}
        {settings && <Content settings={settings} update={update} />}
      </main>
    </div>
  );
}
