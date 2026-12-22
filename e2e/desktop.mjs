/**
 * 진짜 마우스와 키보드로 조작하는 가상 데스크톱(Linux 전용).
 *
 * 함께 도는 다른 테스트의 창과 겹치지 않게 화면을 따로 띄운다.
 */
import { execFile, spawn, spawnSync } from 'node:child_process';
import { once } from 'node:events';
import { promisify } from 'node:util';

const run = promisify(execFile);
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

/** 프로그램을 띄우고, 준비되면 3번 파일로 알려 주는 한 줄을 함께 돌려준다. */
async function serve(command, args, env = {}) {
  const child = spawn(command, args, {
    env: { ...process.env, ...env },
    stdio: ['ignore', 'ignore', 'ignore', 'pipe'],
  });
  const [line] = await once(child.stdio[3], 'data');
  return [child, String(line).trim()];
}

/** 테스트를 돌릴 수 없는 이유. 돌릴 수 있으면 `false`라서 `skip`에 바로 넣을 수 있다. */
export function cannotUseDesktop() {
  if (process.platform !== 'linux') return 'Linux에서만 돌린다';
  const tools = ['Xvfb', 'dbus-daemon', 'openbox', 'xdotool', 'xmessage', 'xprop', 'xrandr'];
  const missing = tools.filter((tool) => spawnSync('which', [tool]).status !== 0);
  return missing.length > 0 && `설치되어 있지 않다: ${missing.join(', ')}`;
}

export class Desktop {
  #processes = [];
  /** 앱과 도구가 이 화면을 쓰게 하는 환경 변수 */
  env;

  constructor(scale) {
    this.scale = scale;
    this.size = { width: 1440 * scale, height: 900 * scale };
  }

  /** `scale`은 화면 배율이다. 2면 모든 것이 두 배로 크게 그려진다. */
  static async start({ scale = 1 } = {}) {
    const desktop = new Desktop(scale);
    const screen = `${desktop.size.width}x${desktop.size.height}x24`;
    // 비어 있는 화면 번호는 Xvfb가 고른다.
    const [server, number] = await serve('Xvfb', ['-displayfd', '3', '-screen', '0', screen]);
    desktop.#processes.push(server);
    desktop.env = { DISPLAY: `:${number}`, GDK_SCALE: String(scale) };
    // 버스가 없으면 GTK가 하나씩 띄우고 끄지 않아서, 테스트할 때마다 프로세스가 쌓인다.
    const [bus, address] = await serve(
      'dbus-daemon',
      ['--session', '--nofork', '--print-address=3'],
      desktop.env,
    );
    desktop.#processes.push(bus);
    desktop.env.DBUS_SESSION_BUS_ADDRESS = address;
    desktop.#open('openbox', []);
    // 창 관리자가 준비되어야 작업 공간 번호를 알려 준다.
    while (!(await desktop.xdotool('get_desktop').catch(() => ''))) await sleep(50);
    return desktop;
  }

  close() {
    for (const process of this.#processes.reverse()) process.kill();
  }

  #open(command, args) {
    const child = spawn(command, args, { env: { ...process.env, ...this.env }, stdio: 'ignore' });
    this.#processes.push(child);
    return child;
  }

  async #run(command, ...args) {
    const env = { ...process.env, ...this.env };
    const { stdout } = await run(command, args.map(String), { env, timeout: 5_000 });
    return stdout.trim();
  }

  xdotool = (...args) => this.#run('xdotool', ...args);

  /** 화면에 보이는 창. 없으면 `null` */
  async window(name) {
    const found = await this.xdotool('search', '--onlyvisible', '--name', name).catch(() => '');
    const id = found.split('\n').at(-1);
    if (!id) return null;
    const shape = await this.xdotool('getwindowgeometry', '--shell', id);
    const read = (key) => Number(shape.match(new RegExp(`^${key}=(-?\\d+)$`, 'm'))[1]);
    return { id, x: read('X'), y: read('Y'), width: read('WIDTH'), height: read('HEIGHT') };
  }

  /** 다른 창보다 위에 머무르는 창인지 */
  isAlwaysOnTop = async ({ id }) =>
    (await this.#run('xprop', '-id', id, '_NET_WM_STATE')).includes('_NET_WM_STATE_ABOVE');

  /** 뒤에 놓아둘 다른 창 */
  async openWindow({ x, y, width, height }) {
    this.#open('xmessage', ['-geometry', `${width}x${height}+${x}+${y}`, 'behind']);
    await this.xdotool('search', '--sync', '--onlyvisible', '--name', '^xmessage$');
    return this.window('^xmessage$');
  }

  /** 사람처럼 조금 머물렀다가 누른다. */
  async move({ x, y }) {
    await this.xdotool('mousemove', Math.round(x), Math.round(y));
    await sleep(250);
  }

  async click(point, button = 1) {
    await this.move(point);
    await this.xdotool('click', button);
  }

  /** 누르고, 이 자리를 받은 창의 번호를 돌려준다. */
  async clickedWindow(point) {
    await this.click(point);
    await sleep(200);
    return this.xdotool('getactivewindow');
  }

  async drag(from, to) {
    await this.move(from);
    await this.xdotool('mousedown', 1);
    // 진짜 마우스는 조금씩 움직이기 시작한다. 처음부터 크게 움직이면 그만큼 덜 따라온다.
    await this.xdotool('mousemove_relative', '--', Math.sign(to.x - from.x) * 6 * this.scale, 0);
    const steps = 10;
    for (let step = 1; step <= steps; step += 1) {
      await sleep(20);
      const at = (start, end) => Math.round(start + ((end - start) * step) / steps);
      await this.xdotool('mousemove', at(from.x, to.x), at(from.y, to.y));
    }
    await this.xdotool('mouseup', 1);
  }

  /** 화면의 절반을 모니터 한 대로 만든다. 왼쪽(`left`)이 주 모니터다. */
  async plugMonitor(side) {
    const width = this.size.width / 2;
    const shape = `${width}/300x${this.size.height}/200+${side === 'left' ? 0 : width}+0`;
    await this.#run('xrandr', '--setmonitor', side, shape, side === 'left' ? 'screen' : 'none');
  }

  unplugMonitor = (side) => this.#run('xrandr', '--delmonitor', side);
}
