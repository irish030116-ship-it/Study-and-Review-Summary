import { describeDestination } from '../../shared/destination';
import { Section, Toggle } from '../fields';
import type { TabProps } from '../SettingsApp';
import { useEndpoint } from '../useEndpoint';

export function ScreenTab({ settings, update }: TabProps) {
  const { screen, llm } = settings;
  const connected = llm.provider !== 'demo';
  const endpoint = useEndpoint(llm.baseUrl);
  return (
    <>
      <Section>
        <Toggle
          label="화면 보여 주기"
          hint="켜면 입력칸에 화면 버튼이 생겨요. 켜 두어도 캐릭터가 알아서 화면을 보는 일은 없어요."
          checked={screen.enabled}
          onChange={(enabled) => void update({ screen: { enabled } })}
        />
        {screen.enabled && !connected && (
          <p className="problem">
            체험 모드는 그림을 볼 수 없어요. 대화 모델 탭에서 이미지를 볼 수 있는 모델을 연결해 주세요.
          </p>
        )}
      </Section>
      <Section title="이렇게 동작해요">
        <ol className="steps">
          <li>화면 버튼을 누르면 캐릭터가 있는 모니터를 한 장 가져와서 먼저 보여 드려요.</li>
          <li>그림을 확인하고 “보여 주기”를 눌러야 대화 모델에 전송돼요.</li>
          <li>
            그림은 어디에도 저장하지 않아요. 보내거나 그만두면 바로 지우고, 그냥 두어도 3분 뒤에 지워요.
          </li>
        </ol>
        {connected && endpoint && 'info' in endpoint && (
          <p className="hint">{describeDestination(endpoint.info, '보여 준 화면')}</p>
        )}
        <p className="hint">
          비밀번호나 다른 사람의 정보가 보이는 화면은 보내지 않는 것이 좋아요. 모델이 이미지를 볼 수 없으면
          보낸 뒤에 알려 드려요.
        </p>
      </Section>
    </>
  );
}
