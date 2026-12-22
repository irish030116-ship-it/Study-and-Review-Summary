import type { TabProps } from '../SettingsApp';
import { SpeechOutputSection } from '../voice/SpeechOutputSection';

export function VoiceTab({ settings, update }: TabProps) {
  return <SpeechOutputSection settings={settings} update={update} />;
}
