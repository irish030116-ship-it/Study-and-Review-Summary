/** 가상 화면. 함께 도는 다른 테스트의 창과 겹치지 않게 화면을 따로 띄운다. */
import { execFile, spawn, spawnSync } from 'node:child_process';
import { once } from 'node:events';
import { promisify } from 'node:util';
import { Desktop, sleep } from './common.mjs';

const run = promisify(execFile);

export function cannotUse() {
  const tools = ['Xvfb', 'openbox', 'xdotool', 'xmessage', 'xprop', 'xrandr'];
  const missing = tools.filter((tool) => spawnSync('which', [tool]).status !== 0);
  return missing.length > 0 && `설치되어 있지 않다: ${missing.join(', ')}`;
}

export class LinuxDesktop extends Desktop {
  #processes = [];

  constructor(scale) {
    super();
    this.scale = scale;
    this.size = { width: 1440 * scale, height: 900 * scale };
  }

  static async start({ scale = 1 } = {}) {
    const desktop = new LinuxDesktop(scale);
    const screen = `${desktop.size.width}x${desktop.size.height}x24`;
    // 비어 있는 화면 번호는 Xvfb가 고르고, 준비되면 3번 파일로 알려 준다.
    const server = spawn('Xvfb', ['-displayfd', '3', '-screen', '0', screen], {
      stdio: ['ignore', 'ignore', 'ignore', 'pipe'],
    });
    desktop.#processes.push(server);
    const [number] = await once(server.stdio[3], 'data');
    desktop.env = { DISPLAY: `:${String(number).trim()}`, GDK_SCALE: String(scale) };
    desktop.#open('openbox', []);
    // 창 관리자가 준비되어야 작업 공간 번호를 알려 준다.
    while (!(await desktop.#xdotool('get_desktop').catch(() => ''))) await sleep(50);
    return desktop;
  }

  close() {
    for (const process of this.#processes.reverse()) process.kill();
  }

  #open(command, args) {
    const child = spawn(command, args, { env: { ...process.env, ...this.env }, stdio: 'ignore' });
    this.#processes.push(child);
  }

  async #run(command, ...args) {
    const env = { ...process.env, ...this.env };
    const { stdout } = await run(command, args.map(String), { env, timeout: 5_000 });
    return stdout.trim();
  }

  #xdotool = (...args) => this.#run('xdotool', ...args);

  point = (x, y) => this.#xdotool('mousemove', x, y);
  button = (name, action) => this.#xdotool(`mouse${action}`, name === 'left' ? 1 : 3);
  wheel = (clicks) => this.#xdotool('click', '--repeat', Math.abs(clicks), clicks > 0 ? 4 : 5);
  key = (name, action) => this.#xdotool(`key${action}`, name === 'Control' ? 'ctrl' : name);
  frontWindow = () => this.#xdotool('getactivewindow');

  async window(title) {
    const found = await this.#xdotool('search', '--onlyvisible', '--name', `^${title}$`).catch(() => '');
    const id = found.split('\n').at(-1);
    if (!id) return null;
    const shape = await this.#xdotool('getwindowgeometry', '--shell', id);
    const read = (key) => Number(shape.match(new RegExp(`^${key}=(-?\\d+)$`, 'm'))[1]);
    const state = await this.#run('xprop', '-id', id, '_NET_WM_STATE');
    return {
      id,
      x: read('X'),
      y: read('Y'),
      width: read('WIDTH'),
      height: read('HEIGHT'),
      onTop: state.includes('_NET_WM_STATE_ABOVE'),
    };
  }

  async openWindow({ x, y, width, height }) {
    this.#open('xmessage', ['-geometry', `${width}x${height}+${x}+${y}`, 'behind']);
    await this.#xdotool('search', '--sync', '--onlyvisible', '--name', '^xmessage$');
    return this.window('xmessage');
  }

  async openApp() {
    const { id } = await this.openWindow({ x: 0, y: 0, width: 200, height: 100 });
    return {
      name: /xmessage/i,
      use: async () => {
        await this.#xdotool('windowactivate', '--sync', id);
        await this.#xdotool('mousemove_relative', 1, 0);
      },
    };
  }

  /** 화면의 절반을 모니터 한 대로 만든다. 왼쪽(`left`)이 주 모니터다. */
  async plugMonitor(side) {
    const width = this.size.width / 2;
    const shape = `${width}/300x${this.size.height}/200+${side === 'left' ? 0 : width}+0`;
    await this.#run('xrandr', '--setmonitor', side, shape, side === 'left' ? 'screen' : 'none');
  }

  unplugMonitor = (side) => this.#run('xrandr', '--delmonitor', side);
}
