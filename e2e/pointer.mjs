/** 진짜 마우스로 캐릭터 창을 다루는 테스트. 화면 배율마다 파일을 따로 두고 함께 돌린다. */
import assert from 'node:assert/strict';
import { after, afterEach, before, test } from 'node:test';
import { setTimeout as sleep } from 'node:timers/promises';
import { TestApp } from './app.mjs';
import { cannotUseDesktop, startDesktop } from './desktop/index.mjs';

const WINDOWS = process.platform === 'win32';

/** `scale`은 화면 배율이다. Windows에서 200%로 맞춘 화면이 2다. */
export function testPointer({ scale: wanted }) {
  const skip = cannotUseDesktop({ scale: wanted });
  let app;
  let desktop;
  let scale;

  before(async () => {
    if (skip) return;
    desktop = await startDesktop({ scale: wanted });
    scale = desktop.scale;
    app = await TestApp.launch(desktop.env);
  });
  // 다른 창이 가려서 실패했는지 알 수 있게 남긴다.
  afterEach(async (context) => {
    if (context.passed) return;
    for (const line of await desktop.describe()) context.diagnostic(`참고 ${line}`);
  });
  after(async () => {
    await app?.close();
    desktop?.close();
  });

  const characterWindow = () => desktop.window('Desk Companion');
  const feet = ({ x, y, width, height }) => ({ x: x + width / 2, y: y + height });

  function assertNear(actual, expected, tolerance = 2 * scale) {
    for (const axis of ['x', 'y']) {
      const off = Math.abs(actual[axis] - expected[axis]);
      assert.ok(
        off <= tolerance,
        `${JSON.stringify(actual)}이(가) ${JSON.stringify(expected)} 근처가 아니다`,
      );
    }
  }

  /** 창이 자리를 잡을 때까지 기다린다. */
  async function settled() {
    let last = await characterWindow();
    for (;;) {
      await sleep(350);
      const now = await characterWindow();
      if (JSON.stringify(now) === JSON.stringify(last)) return now;
      last = now;
    }
  }

  const isInputClosed = () => app.session.run(() => document.querySelector('.input-bar') === null);

  /** 캐릭터의 왼쪽 볼. 화면 끝에 두거나 입력칸을 열어도 가려지지 않는 곳이다. */
  async function cheek() {
    const window = await characterWindow();
    const spot = await app.session.run(() => {
      const { x, y, width, height } = document.querySelector('.stage-hit').getBoundingClientRect();
      return { x: x + width * 0.35, y: y + height * 0.35 };
    });
    return { x: window.x + spot.x * scale, y: window.y + spot.y * scale };
  }

  test('끌어서 옮긴 자리를 다시 켜도 기억한다', { skip }, async () => {
    const start = await settled();
    const from = await cheek();
    const [left, up] = [desktop.size.width * 0.35, desktop.size.height * 0.2];
    await desktop.drag(from, { x: from.x - left, y: from.y - up });
    const moved = await settled();
    assertNear(moved, { x: start.x - left, y: start.y - up });

    await app.restart();
    // GTK는 배율이 2면 짝수 자리에만 창을 놓는다.
    assertNear(await settled(), moved, scale - 1);
  });

  test('화면 맨 위에 두어도 누르고 끌 수 있다', { skip }, async () => {
    const before = await settled();
    const from = await cheek();
    // 머리끝이 화면 위쪽 끝에 닿는 자리. 말풍선이 놓일 곳은 화면 밖이다.
    const up = before.y + 302 * scale;
    await desktop.drag(from, { x: from.x, y: from.y - up });
    assertNear(await settled(), { x: before.x, y: before.y - up });

    await desktop.click(await cheek());
    await app.session.waitForElement('.input-bar');
    await desktop.press('Escape');
    await app.session.waitFor('입력칸 닫기', isInputClosed);
    await desktop.drag(await cheek(), from);
    assertNear(await settled(), before);
  });

  test('끌고 난 다음에 바로 눌러도 입력칸이 열린다', { skip }, async () => {
    const from = await cheek();
    await desktop.drag(from, { x: from.x + 40, y: from.y });
    await settled();
    await desktop.click(await cheek());
    await app.session.waitForElement('.input-bar');
    await desktop.press('Escape');
    await app.session.waitFor('입력칸 닫기', isInputClosed);
  });

  test('캐릭터만 보이고 옆으로는 뒤에 있는 창이 그대로 비친다', { skip: skip || !WINDOWS }, async () => {
    const window = await settled();
    // 화면 밖으로 나간 부분은 찍히지 않는다.
    const [x, y] = [Math.max(window.x, 0), Math.max(window.y, 0)];
    const width = Math.min(window.x + window.width, desktop.size.width) - x;
    const height = Math.min(window.y + window.height, desktop.size.height) - y;
    const area = { x, y, width, height };
    const behind = await desktop.openWindow(area);
    await sleep(500);
    const color = await desktop.screenshot(area);
    // 창의 둘레에 테두리, 그림자, 둥근 모서리도 없어야 한다.
    const edge = [];
    for (let x = 0; x < width; x += 1) edge.push({ x, y: 0 }, { x, y: height - 1 });
    for (let y = 0; y < height; y += 1) edge.push({ x: 0, y }, { x: width - 1, y });
    const covered = edge.filter((point) => String(color(point)) !== String(behind.color));
    assert.deepEqual(
      covered.slice(0, 5).map((point) => [point, color(point)]),
      [],
    );
    // 두 눈 사이. 숨을 쉬느라 조금씩 움직여서 색이 아주 똑같지는 않다.
    const face = color({
      x: window.x + window.width / 2 - x,
      y: window.y + window.height * 0.7 - y,
    });
    const off = face.map((value, index) => Math.abs(value - [255, 244, 234][index]));
    assert.ok(Math.max(...off) < 16, `얼굴 색이 아니다: ${face}`);
  });

  test('투명한 곳을 누르면 뒤에 있는 창이 눌리고, 끄면 막는다', { skip }, async () => {
    const character = await settled();
    const behind = await desktop.openWindow(character);
    const clear = { x: character.x + 15 * scale, y: character.y + 200 * scale };

    assert.equal(await desktop.clickedWindow(clear), behind.id);
    assert.equal(await desktop.clickedWindow(await cheek()), character.id);

    await app.configure({ window: { clickThrough: false } });
    await app.character();
    assert.equal(await desktop.clickedWindow(clear), character.id);
    await app.configure({ window: { clickThrough: true } });
    await app.character();
    assert.notEqual(await desktop.clickedWindow(clear), character.id);
  });

  test('Ctrl을 누르고 휠을 굴리면 발밑은 그대로 두고 커진다', { skip }, async () => {
    const before = await settled();
    await desktop.zoomIn(await cheek(), 2);
    await app.session.waitFor('커지기', async () => (await characterWindow()).height > before.height);
    const after = await settled();
    assert.ok(after.width > before.width);
    assertNear(feet(after), feet(before), 1);
  });

  test('화면 끝에 두어도 말풍선과 입력칸은 화면 안에 보인다', { skip }, async () => {
    const { width, height } = desktop.size;
    await desktop.drag(await cheek(), { x: width - 1, y: height - 1 });
    const window = await settled();
    assert.ok(window.x + window.width > width && window.y + window.height > height, JSON.stringify(window));

    await app.say('안녕하세요');
    await app.session.waitFor('답변', app.bubble);
    for (const selector of ['.bubble', '.input-bar']) {
      const inside = await app.session.waitFor(selector, async () => {
        const rect = await app.session.run(
          (query) => document.querySelector(query).getBoundingClientRect().toJSON(),
          selector,
        );
        const [left, top] = [window.x + rect.left * scale, window.y + rect.top * scale];
        const [right, bottom] = [window.x + rect.right * scale, window.y + rect.bottom * scale];
        return left >= 0 && top >= 0 && right <= width && bottom <= height && rect;
      });
      assert.ok(inside.width > 90 && inside.height > 30, JSON.stringify(inside));
    }
    // 입력칸이 얼굴까지 덮지 않아서 캐릭터를 다시 눌러 닫을 수 있다.
    await desktop.click(await cheek());
    await app.session.waitFor('입력칸 닫기', isInputClosed);
  });

  // 화면 설정을 바꾸기 때문에 시켰을 때만 돌린다.
  const keepScale = !(WINDOWS && process.env.E2E_CHANGE_SCALE) && '화면 배율을 바꾸지 않는다';
  test('켜 둔 채 배율을 150%로 바꿔도 크기와 누르는 자리가 맞는다', { skip: skip || keepScale }, async () => {
    const before = await settled();
    const useScale = async (steps) => {
      await desktop.rescale(steps);
      scale = desktop.scale;
    };
    await useScale(2);
    try {
      assert.equal(scale, 1.5);
      await app.session.waitFor('선명하게 다시 그리기', () =>
        app.session.run((wanted) => window.devicePixelRatio === wanted, scale),
      );
      const grown = await settled();
      assert.equal(grown.width, Math.round(before.width * scale));
      assert.equal(grown.height, Math.round(before.height * scale));
      assertNear(feet(grown), feet(before));

      await desktop.click(await cheek());
      await app.session.waitForElement('.input-bar');
      await desktop.press('Escape');
      await app.session.waitFor('입력칸 닫기', isInputClosed);
      const from = await cheek();
      await desktop.drag(from, { x: from.x - 100, y: from.y - 50 });
      assertNear(await settled(), { x: grown.x - 100, y: grown.y - 50 });
      await desktop.drag(await cheek(), from);
      // 배율을 바꾸면 Windows가 포인터를 화면 가운데로 옮긴다. 그 전에 놓은 것으로 끝나 있어야 한다.
      await settled();
    } finally {
      await useScale(0);
    }
    await app.session.waitFor('원래 크기로', async () => (await characterWindow()).width === before.width);
    assertNear(await settled(), before);
  });

  test('모니터를 빼면 남은 화면으로 옮겨 오고, 다시 꽂으면 돌아간다', { skip: skip || WINDOWS }, async () => {
    await desktop.plugMonitor('left');
    await desktop.plugMonitor('right');
    const half = desktop.size.width / 2;
    const right = await settled();
    assert.ok(right.x > half);

    await desktop.unplugMonitor('right');
    await app.session.waitFor('왼쪽 화면으로', async () => feet(await characterWindow()).x <= half);
    await settled();
    await desktop.plugMonitor('right');
    await app.session.waitFor('제자리로', async () => feet(await characterWindow()).x > half);
    assertNear(await settled(), right, 1);
  });

  /** 캐릭터의 메뉴에서 위에서 몇 번째 항목을 키보드로 고른다. */
  async function pick(order) {
    await desktop.click(await cheek(), 'right');
    await sleep(400);
    // GTK는 포인터 아래의 항목을 미리 고를 때가 있어서 맨 위로 보낸다. Windows 메뉴에는 Home이 없다.
    const down = Array(order).fill('Down');
    await desktop.press(...(WINDOWS ? down : ['Home', ...down.slice(1)]), 'Return');
  }

  test('숨긴 캐릭터를 트레이 아이콘으로 다시 부른다', { skip: skip || !WINDOWS }, async (context) => {
    if (!(await desktop.hasTray())) return context.skip('이 Windows의 작업 표시줄에는 알림 영역이 없다');
    const before = await settled();
    await pick(5);
    await app.session.waitFor('숨기기', async () => (await characterWindow()) === null);
    await desktop.clickTray();
    await app.session.waitFor('다시 나오기', async () => (await characterWindow()) !== null);
    assertNear(await settled(), before);
    await app.session.waitForElement('.input-bar');
    await desktop.press('Escape');
    await app.session.waitFor('입력칸 닫기', isInputClosed);
  });

  test('오른쪽 클릭 메뉴로 항상 위를 끄고 끝낸다', { skip }, async () => {
    assert.ok((await characterWindow()).onTop);
    await pick(3);
    await app.session.waitFor('항상 위 끄기', async () => !(await characterWindow()).onTop);

    await pick(6);
    await app.session.waitFor('창 닫기', async () => (await characterWindow()) === null);
    // 숨기기만 한 것이 아니라면 앱과 이어진 연결도 끊어진다.
    await app.session.waitFor('종료', () =>
      app.session.url().then(
        () => false,
        () => true,
      ),
    );
  });
}
