/**
 * 진짜 마우스와 키보드로 조작하는 바탕 화면. 사람이 하는 동작을 모아 두었다.
 *
 * 운영체제마다 다른 부분은 하위 클래스가 구현한다.
 *
 * - `point(x, y)`, `button(이름, 'down' | 'up')`, `wheel(칸 수)`, `key(이름, 'down' | 'up')`
 * - `window(제목)`: 보이는 창의 `{ id, x, y, width, height, onTop }`. 없으면 `null`
 * - `frontWindow()`: 맨 앞에 있는 창의 번호
 * - `openWindow({ x, y, width, height })`: 뒤에 놓아둘 다른 창
 * - `openApp()`: 캐릭터 말고 쓰고 있을 다른 앱. `name`은 앱 감지에 나올 이름이고, `use()`는 맨 앞으로 가져와서
 *   입력을 한 번 만든다. 입력이 오래 없으면 자리를 비운 것으로 본다.
 */
export const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

export class Desktop {
  /** 앱과 도구가 이 화면을 쓰게 하는 환경 변수 */
  env = {};
  /** 주 모니터의 크기. 실제 픽셀이다. */
  size;
  /** 화면 배율. 2면 모든 것이 두 배로 크게 그려진다. */
  scale;

  /** 사람처럼 조금 머물렀다가 누른다. */
  async move({ x, y }) {
    await this.point(Math.round(x), Math.round(y));
    await sleep(250);
  }

  /** 테스트가 실패했을 때 화면에 무엇이 있었는지. 다른 사람의 창이 끼어들 수 없는 화면에서는 비어 있다. */
  async describe() {
    return [];
  }

  /** 바로 떼면 GTK가 막 연 메뉴를 다시 닫을 때가 있어서 사람만큼 누르고 있는다. */
  async click(point, button = 'left') {
    await this.move(point);
    await this.button(button, 'down');
    await sleep(80);
    await this.button(button, 'up');
  }

  /** 누르고, 이 자리를 받은 창의 번호를 돌려준다. */
  async clickedWindow(point) {
    await this.click(point);
    await sleep(200);
    return this.frontWindow();
  }

  async drag(from, to) {
    await this.move(from);
    await this.button('left', 'down');
    const steps = 10;
    for (let step = 1; step <= steps; step += 1) {
      const at = (axis) => Math.round(from[axis] + ((to[axis] - from[axis]) * step) / steps);
      await this.point(at('x'), at('y'));
      await sleep(20);
    }
    await this.button('left', 'up');
  }

  async press(...names) {
    for (const name of names) {
      await this.key(name, 'down');
      await this.key(name, 'up');
    }
  }

  /** Ctrl을 누르고 휠을 위로 굴린다. */
  async zoomIn(point, clicks) {
    await this.move(point);
    await this.key('Control', 'down');
    for (let click = 0; click < clicks; click += 1) await this.wheel(1);
    await this.key('Control', 'up');
  }
}
