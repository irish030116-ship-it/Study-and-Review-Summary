import type { TabProps } from '../SettingsApp';
import { SpeechInputSection } from '../voice/SpeechInputSection';
import { SpeechOutputSection } from '../voice/SpeechOutputSection';

export function VoiceTab({ settings, update }: TabProps) {
  return (
    <>
      <SpeechOutputSection settings={settings} update={update} />
      <SpeechInputSection settings={settings} update={update} />
    </>
  );
}
