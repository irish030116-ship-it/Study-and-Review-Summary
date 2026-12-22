import type { SpeechStyle } from '../../shared/generated/SpeechStyle';
import { Choice, Section, TextField } from '../fields';
import type { TabProps } from '../SettingsApp';

const SPEECH_STYLES: { value: SpeechStyle; label: string; description: string }[] = [
  { value: 'polite', label: '존댓말', description: '“오늘도 고생 많으셨어요.”' },
  { value: 'casual', label: '반말', description: '“오늘도 고생 많았어.”' },
  { value: 'custom', label: '직접 적기', description: '원하는 말투를 글로 설명해요.' },
];

export function CharacterTab({ settings, update }: TabProps) {
  const { character } = settings;
  return (
    <>
      <Section>
        <TextField
          label="이름"
          value={character.name}
          maxLength={20}
          onCommit={(name) => update({ character: { name } })}
        />
        <TextField
          label="나를 부르는 말"
          value={character.userNickname}
          maxLength={20}
          placeholder="비워 두면 특별한 호칭 없이 말해요"
          onCommit={(userNickname) => update({ character: { userNickname } })}
        />
        <TextField
          label="성격"
          value={character.personality}
          maxLength={600}
          multiline
          hint="어떤 성격이면 좋을지 자유롭게 적어 주세요. 비우면 기본 성격으로 돌아가요."
          onCommit={(personality) => update({ character: { personality } })}
        />
      </Section>
      <Section title="말투">
        <Choice
          label="기본 말투"
          value={character.speechStyle}
          options={SPEECH_STYLES}
          onChange={(speechStyle) => void update({ character: { speechStyle } })}
        />
        {character.speechStyle === 'custom' && (
          <TextField
            label="말투 설명"
            value={character.customSpeechStyle}
            maxLength={300}
            multiline
            placeholder="예: 차분한 해요체를 쓰고, 가끔 짧은 농담을 섞는다."
            onCommit={(customSpeechStyle) => update({ character: { customSpeechStyle } })}
          />
        )}
      </Section>
    </>
  );
}
