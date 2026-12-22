import type { CSSProperties } from 'react';
import './listening.css';
import type { ListeningStage } from './useListening';

const LABELS: Record<Exclude<ListeningStage, 'off'>, string> = {
  opening: '마이크를 켜고 있어요',
  listening: '듣고 있어요. 편하게 말씀하세요.',
  transcribing: '말씀을 글로 옮기고 있어요',
};

/** 지금 듣고 있는지, 소리가 들어오는지 보여 준다. */
export function ListeningStatus({ stage, level }: { stage: ListeningStage; level: number }) {
  if (stage === 'off') return null;
  return (
    <p className="listening" data-stage={stage}>
      <span className="listening-meter" aria-hidden="true" style={{ '--level': level } as CSSProperties}>
        <i />
        <i />
        <i />
        <i />
        <i />
      </span>
      {LABELS[stage]}
    </p>
  );
}
