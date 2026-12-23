import {
  useEffect,
  useEffectEvent,
  useRef,
  useState,
  type KeyboardEvent,
  type RefObject,
  type WheelEvent,
} from 'react';
import { loadCharacter } from '../character/loadCharacter';
import type { HitArea } from '../character/manifest';
import type { CharacterRenderer } from '../character/renderer';
import type { Emotion } from '../shared/generated/Emotion';
import type { Grip } from '../shared/generated/Grip';
import { usePressOrDrag } from './usePressOrDrag';

/** 휠 한 칸이 100픽셀쯤이다. 터치패드의 작은 움직임은 모아서 센다. */
const WHEEL_STEP_PX = 60;

interface Props {
  packId: string;
  name: string;
  emotion: Emotion;
  /** 입 모양은 초당 수십 번 바뀌기 때문에 React를 거치지 않고 렌더러를 직접 부른다. */
  rendererRef: RefObject<CharacterRenderer | null>;
  onPress: () => void;
  onDragStart: (grip: Grip) => void;
  /** Ctrl을 누르고 휠을 굴렸다. 1이면 크게, -1이면 작게 */
  onZoom: (direction: 1 | -1) => void;
  onMenu: () => void;
  onLoadFailed: () => void;
}

export function CharacterStage(props: Props) {
  const { packId, name, emotion, rendererRef, onPress, onDragStart, onZoom, onMenu } = props;
  const stage = useRef<HTMLDivElement>(null);
  const [hitArea, setHitArea] = useState<HitArea | null>(null);
  const onLoadFailed = useEffectEvent(props.onLoadFailed);
  const latestEmotion = useEffectEvent(() => emotion);

  useEffect(() => {
    let disposed = false;
    let current: CharacterRenderer | null = null;
    loadCharacter(packId).then(
      (renderer) => {
        if (disposed) return renderer.dispose();
        current = renderer;
        rendererRef.current = renderer;
        renderer.setEmotion(latestEmotion());
        stage.current?.prepend(renderer.element);
        setHitArea(renderer.hitArea);
      },
      () => {
        if (!disposed) onLoadFailed();
      },
    );
    return () => {
      disposed = true;
      current?.dispose();
      rendererRef.current = null;
    };
  }, [packId, rendererRef]);

  useEffect(() => {
    rendererRef.current?.setEmotion(emotion);
  }, [emotion, rendererRef]);

  const pointer = usePressOrDrag({ onPress, onDragStart });
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key !== 'Enter' && event.key !== ' ') return;
    event.preventDefault();
    onPress();
  };

  const scrolled = useRef(0);
  const onWheel = (event: WheelEvent) => {
    if (!event.ctrlKey) return;
    scrolled.current += event.deltaY;
    if (Math.abs(scrolled.current) < WHEEL_STEP_PX) return;
    onZoom(scrolled.current < 0 ? 1 : -1);
    scrolled.current = 0;
  };

  return (
    <div className="stage" ref={stage}>
      {hitArea && (
        <div
          className="stage-hit"
          data-hit
          role="button"
          tabIndex={0}
          aria-label={`${name}에게 말 걸기`}
          style={{
            left: percent(hitArea.x),
            top: percent(hitArea.y),
            width: percent(hitArea.width),
            height: percent(hitArea.height),
          }}
          onKeyDown={onKeyDown}
          onWheel={onWheel}
          onContextMenu={onMenu}
          {...pointer}
        />
      )}
    </div>
  );
}

const percent = (ratio: number) => `${ratio * 100}%`;
