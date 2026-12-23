import { useCallback, useRef, type MouseEvent } from 'react';
import type { Grip } from '../shared/generated/Grip';

const DRAG_THRESHOLD_PX = 5;
const LEFT_BUTTON = 1;

interface Handlers {
  onPress: () => void;
  /** 처음 누른 곳을 넘긴다. 그곳이 포인터에 붙어 있어야 끌기가 늦게 시작해도 어긋나지 않는다. */
  onDragStart: (grip: Grip) => void;
}

/**
 * 같은 버튼으로 "누르기"와 "끌기"를 구분한다.
 *
 * 끄는 동안 창이 포인터를 따라 움직이므로, 버튼을 뗀 것을 웹뷰가 놓칠 수 있다. 그러면 다음에 누를 때
 * pointerdown이 오지 않아서, 실제로 누를 때마다 오는 mousedown과 click을 쓴다.
 */
export function usePressOrDrag({ onPress, onDragStart }: Handlers) {
  const dragged = useRef(false);

  const onMouseDown = useCallback(
    ({ button, screenX, screenY, clientX, clientY }: MouseEvent) => {
      dragged.current = false;
      if (button !== 0) return;
      const pressed = new AbortController();
      const { signal } = pressed;
      const onMove = (event: globalThis.MouseEvent) => {
        if (!(event.buttons & LEFT_BUTTON)) return pressed.abort();
        if (Math.hypot(event.screenX - screenX, event.screenY - screenY) < DRAG_THRESHOLD_PX) return;
        pressed.abort();
        dragged.current = true;
        onDragStart({ x: clientX, y: clientY });
      };
      // 빠르게 끌면 첫 움직임부터 캐릭터 밖에서 일어나므로 창 전체에서 듣는다.
      window.addEventListener('mousemove', onMove, { signal });
      window.addEventListener('mouseup', () => pressed.abort(), { signal });
    },
    [onDragStart],
  );

  const onClick = useCallback(() => {
    if (!dragged.current) onPress();
  }, [onPress]);

  return { onMouseDown, onClick };
}
