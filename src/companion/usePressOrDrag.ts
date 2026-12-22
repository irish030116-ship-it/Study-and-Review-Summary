import { useCallback, useRef, type PointerEvent } from 'react';

const DRAG_THRESHOLD_PX = 5;

interface Handlers {
  onPress: () => void;
  onDragStart: () => void;
}

/**
 * 같은 버튼으로 "누르기"와 "끌기"를 구분한다.
 *
 * 창 이동은 운영체제가 이어받기 때문에 끌기가 시작되면 웹뷰에는 pointerup이 오지 않을 수 있다.
 * 그래서 끌기를 시작하는 순간 상태를 비운다.
 */
export function usePressOrDrag({ onPress, onDragStart }: Handlers) {
  const origin = useRef<{ x: number; y: number } | null>(null);

  const onPointerDown = useCallback((event: PointerEvent) => {
    if (event.button === 0) origin.current = { x: event.screenX, y: event.screenY };
  }, []);

  const onPointerMove = useCallback(
    (event: PointerEvent) => {
      if (!origin.current) return;
      const distance = Math.hypot(event.screenX - origin.current.x, event.screenY - origin.current.y);
      if (distance < DRAG_THRESHOLD_PX) return;
      origin.current = null;
      onDragStart();
    },
    [onDragStart],
  );

  const onPointerUp = useCallback(() => {
    if (!origin.current) return;
    origin.current = null;
    onPress();
  }, [onPress]);

  const onPointerCancel = useCallback(() => {
    origin.current = null;
  }, []);

  return { onPointerDown, onPointerMove, onPointerUp, onPointerCancel };
}
