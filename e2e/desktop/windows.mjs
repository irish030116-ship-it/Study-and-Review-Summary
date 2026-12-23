/** 지금 로그인한 바탕 화면. 테스트가 끝날 때까지 마우스와 키보드를 건드리지 않아야 한다. */
import { spawn } from 'node:child_process';
import { existsSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { createInterface } from 'node:readline';
import { setTimeout as sleep } from 'node:timers/promises';
import { Desktop } from './common.mjs';

/** `crates/companion-platform/examples/desktop.rs`. `cargo test`를 돌리면 함께 만들어진다. */
const TOOL =
  process.env.E2E_DESKTOP_TOOL ??
  path.resolve(import.meta.dirname, '../../target/debug/examples/desktop.exe');

export function cannotUse({ scale }) {
  if (scale !== 1) return 'Windows에서는 지금 쓰는 배율로 한 번만 돌린다';
  return !existsSync(TOOL) && 'cargo build -p companion-platform --example desktop을 먼저 실행해야 한다';
}

export class WindowsDesktop extends Desktop {
  #tool;
  #answers;
  #apps = [];

  static async start() {
    const desktop = new WindowsDesktop();
    desktop.#tool = spawn(TOOL, { stdio: ['pipe', 'pipe', 'inherit'] });
    desktop.#answers = createInterface({ input: desktop.#tool.stdout })[Symbol.asyncIterator]();
    desktop.#measure(await desktop.#ask('screen'));
    return desktop;
  }

  #measure(screen) {
    const [width, height, scale] = screen.split(' ').map(Number);
    this.size = { width, height };
    this.scale = scale;
  }

  /** 화면 배율을 권장 배율보다 몇 단계 높인다(100%, 125%, 150%, 175%, …). 0이면 되돌린다. */
  async rescale(steps) {
    this.#measure(await this.#ask('rescale', steps));
  }

  close() {
    for (const process of [...this.#apps, this.#tool]) process.kill();
  }

  async #ask(...command) {
    this.#tool.stdin.write(`${command.join(' ')}\n`);
    const { value, done } = await this.#answers.next();
    if (done) throw new Error(`바탕 화면 도구가 멈췄다: ${command.join(' ')}`);
    return value;
  }

  point = (x, y) => this.#ask('point', x, y);
  button = (name, action) => this.#ask('button', name, action);
  wheel = (clicks) => this.#ask('wheel', clicks);
  key = (name, action) => this.#ask('key', name, action);
  frontWindow = () => this.#ask('front');
  describe = async () => JSON.parse(await this.#ask('describe'));

  /** 작업 표시줄에 트레이 아이콘이 나올 자리가 있는지. GitHub의 Windows 11에는 없다. */
  hasTray = async () => (await this.#ask('has-tray')) === 'true';

  /** 앱의 트레이 아이콘을 누른다. 숨은 아이콘이면 먼저 펼치는 단추를 누르고, 펼쳐진 자리를 다시 누른다. */
  async clickTray() {
    const icon = () => this.#spot('tray');
    const first = await icon();
    await this.click(first);
    await sleep(700);
    const then = await icon();
    if (then.x !== first.x || then.y !== first.y) await this.click(then);
  }

  async openApp() {
    const app = spawn('charmap.exe', { stdio: 'ignore' });
    this.#apps.push(app);
    return {
      // 실행 파일의 설명이라 언어마다 다르다.
      name: /character map|문자표/i,
      use: async () => this.click(await this.#spot('raise', app.pid)),
    };
  }

  /** 도구가 알려 주는 자리. 아직 없으면 나올 때까지 기다린다. */
  async #spot(...command) {
    for (let tries = 0; tries < 50; tries += 1) {
      const answer = await this.#ask(...command);
      const [x, y] = answer.split(' ').map(Number);
      if (answer) return { x, y };
      await sleep(200);
    }
    throw new Error(`화면에 없다: ${command.join(' ')}`);
  }

  async window(title) {
    const found = await this.#ask('window', title);
    if (!found) return null;
    const [id, x, y, width, height, onTop] = found.split(' ');
    return {
      id,
      x: Number(x),
      y: Number(y),
      width: Number(width),
      height: Number(height),
      onTop: onTop === 'true',
    };
  }

  async openWindow({ x, y, width, height }) {
    await this.#ask('open', x, y, width, height);
    return { ...(await this.window('behind')), color: [20, 160, 80] };
  }

  closeWindow = ({ id }) => this.#ask('close', id);

  /** 화면에 보이는 그대로 가져온다. 돌려주는 함수에 자리를 주면 그 점의 빨강, 초록, 파랑을 알려 준다. */
  async screenshot({ x, y, width, height }) {
    const file = path.join(tmpdir(), `desk-companion-${process.pid}.ppm`);
    await this.#ask('save', x, y, width, height, file);
    const pixels = readFileSync(file).subarray(-width * height * 3);
    rmSync(file);
    return (point) => {
      const start = (Math.round(point.y) * width + Math.round(point.x)) * 3;
      return [...pixels.subarray(start, start + 3)];
    };
  }
}
