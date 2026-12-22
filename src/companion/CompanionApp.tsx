import { getCurrentWindow } from '@tauri-apps/api/window';
import { useCallback, useEffect, useRef, useState } from 'react';
import { loadCharacter } from '../character/loadCharacter';
import type { CharacterRenderer } from '../character/renderer';
import type { Expression } from '../shared/generated/Expression';
import { usePressOrDrag } from './usePressOrDrag';

const EXPRESSIONS: Expression[] = ['neutral', 'joy', 'surprise', 'sleepy', 'worry', 'shy'];

export function CompanionApp() {
  const stage = useRef<HTMLDivElement>(null);
  const renderer = useRef<CharacterRenderer | null>(null);
  const [index, setIndex] = useState(0);

  useEffect(() => {
    let cancelled = false;
    void loadCharacter('morak').then((loaded) => {
      if (cancelled) return loaded.dispose();
      renderer.current = loaded;
      stage.current?.append(loaded.element);
    });
    return () => {
      cancelled = true;
      renderer.current?.dispose();
      renderer.current = null;
    };
  }, []);

  useEffect(() => {
    renderer.current?.setEmotion({ expression: EXPRESSIONS[index] ?? 'neutral', intensity: 0.8 });
  }, [index]);

  const press = useCallback(() => setIndex((current) => (current + 1) % EXPRESSIONS.length), []);
  const drag = useCallback(() => void getCurrentWindow().startDragging(), []);
  const pointer = usePressOrDrag({ onPress: press, onDragStart: drag });

  return <div className="stage" ref={stage} {...pointer} />;
}
