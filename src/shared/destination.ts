import type { EndpointInfo } from './generated/EndpointInfo';
import { withJosa } from './korean';

/** `sends`는 보내는 데이터의 이름이다. "대화 내용과 관련 기억" */
export function describeDestination({ host, locality }: EndpointInfo, sends: string): string {
  switch (locality) {
    case 'this_device':
      return `${withJosa(sends, '은/는')} 이 PC 안에서만 처리되고 밖으로 나가지 않아요.`;
    case 'local_network':
      return `${withJosa(sends, '이/가')} 같은 네트워크의 ${host}(으)로 전송돼요.`;
    case 'internet':
      return `${withJosa(sends, '이/가')} 인터넷을 통해 ${host}(으)로 전송돼요.`;
  }
}
