import type { Settings } from '../shared/generated/Settings';
import { withJosa } from '../shared/korean';

/** 처음 켰을 때 한 번만 하는 인사. 눈에 보이지 않는 조작 방법을 알려 준다. */
export function firstGreeting({ character, llm }: Settings): string {
  const hello = `안녕하세요, ${withJosa(character.name, '이에요/예요')}!`;
  const howTo = '저를 누르면 이야기할 수 있고, 끌면 자리를 옮겨요. 설정은 오른쪽 클릭으로 열어요.';
  const demo = '지금은 체험 모드라서 준비된 말만 해요. 설정에서 대화 모델을 연결해 주세요.';
  return [hello, howTo, ...(llm.provider === 'demo' ? [demo] : [])].join('\n');
}
