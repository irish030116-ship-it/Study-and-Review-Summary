import { useEffect } from 'react';
import { commands } from '../shared/ipc';

/**
 * 말풍선, 캐릭터, 입력칸처럼 눌러야 하는 곳(`data-hit`)의 위치를 Rust에 알린다.
 * 나머지 투명한 곳은 마우스가 통과해서 뒤에 있는 창이 눌린다.
 */
export function useHitRegions(root: HTMLElement | null): void {
  useEffect(() => {
    if (!root) return;
    let reported = '';
    const report = () => {
      const regions = Array.from(root.querySelectorAll('[data-hit]'), (element) => {
        const { x, y, width, height } = element.getBoundingClientRect();
        return { x, y, width, height };
      });
      const summary = JSON.stringify(regions);
      if (summary === reported) return;
      reported = summary;
      // 실패하면 다음에 배치가 바뀔 때 다시 알린다.
      commands.setHitRegions(regions).catch(() => (reported = ''));
    };

    const resized = new ResizeObserver(report);
    const watch = () => {
      resized.disconnect();
      resized.observe(root);
      for (const element of root.querySelectorAll('[data-hit]')) resized.observe(element);
      report();
    };
    // 말풍선과 입력칸은 생겼다 사라지고, 화면 끝에서는 자리를 옮긴다.
    const changed = new MutationObserver(watch);
    changed.observe(root, { childList: true, subtree: true, attributeFilter: ['style'] });
    // 나타나는 동안에는 조금 움직이므로 다 나타난 다음에 한 번 더 잰다.
    root.addEventListener('animationend', report);
    watch();
    return () => {
      resized.disconnect();
      changed.disconnect();
      root.removeEventListener('animationend', report);
    };
  }, [root]);
}
