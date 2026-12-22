import { describeDestination } from '../shared/destination';
import type { ScreenOffer } from '../shared/generated/ScreenOffer';
import './screen.css';

interface Props {
  offer: ScreenOffer;
  onAccept: () => void;
  onDrop: () => void;
}

/** 보내기 전에 무엇이 어디로 가는지 확인하는 카드. */
export function ScreenCard({ offer, onAccept, onDrop }: Props) {
  return (
    <div className="screen-card">
      <img src={offer.preview.dataUrl} alt="보낼 화면 미리 보기" />
      <p>이 화면을 보여 줄까요?</p>
      <p className="bubble-hint">{describeDestination(offer.destination, '그림')}</p>
      <div className="bubble-actions">
        <button type="button" onClick={onAccept}>
          보여 주기
        </button>
        <button type="button" onClick={onDrop}>
          그만두기
        </button>
      </div>
    </div>
  );
}
