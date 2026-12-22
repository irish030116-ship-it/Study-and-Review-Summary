import { useCallback, useRef, type MouseEvent } from 'react';

const DRAG_THRESHOLD_PX = 5;
const LEFT_BUTTON = 1;

interface Handlers {
  onPress: () => void;
  onDragStart: () => void;
}

/**
 * 같은 버튼으로 "누르기"와 "끌기"를 구분한다.
 *
 * 끌기가 시작되면 운영체제가 창을 옮기고, 웹뷰는 버튼을 뗀 것을 모를 수 있다. 그러면 다음에 누를 때
 * pointerdown이 오지 않으므로, 실제로 누를 때마다 오는 mousedown과 click을 쓴다.
 */
export function usePressOrDrag({ onPress, onDragStart }: Handlers) {
  const dragged = useRef(false);

  const onMouseDown = useCallback(
    ({ button, screenX, screenY }: MouseEvent) => {
      dragged.current = false;
      if (button !== 0) return;
      const pressed = new AbortController();
      const { signal } = pressed;
      const onMove = (event: globalThis.MouseEvent) => {
        if (!(event.buttons & LEFT_BUTTON)) return pressed.abort();
        if (Math.hypot(event.screenX - screenX, event.screenY - screenY) < DRAG_THRESHOLD_PX) return;
        pressed.abort();
        dragged.current = true;
        onDragStart();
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
