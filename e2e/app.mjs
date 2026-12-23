/** 실제 앱을 띄우고 조작하는 도구. 준비물은 docs/TESTING.md에 있다. */
import { spawn, spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, openSync, readdirSync, readFileSync, rmSync } from 'node:fs';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { Session } from './webdriver.mjs';

const ROOT = path.resolve(import.meta.dirname, '..');
const WINDOWS = process.platform === 'win32';
const APP =
  process.env.E2E_APP ?? path.join(ROOT, 'target', 'debug', `desk-companion${WINDOWS ? '.exe' : ''}`);
const TAURI_DRIVER = process.env.TAURI_DRIVER ?? 'tauri-driver';
/** 이 PC에 있는 진짜 키를 쓰지 않게 비운다. 비어 있어도 값이 있으면 앱이 `.env`에서 읽지 않는다. */
const NO_KEYS = {
  COMPANION_LLM_API_KEY: '',
  COMPANION_STT_API_KEY: '',
  COMPANION_TTS_API_KEY: '',
  OPENAI_API_KEY: '',
};

async function freePort() {
  const server = createServer();
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  const { port } = server.address();
  await new Promise((resolve) => server.close(resolve));
  return port;
}

function killTree(child) {
  if (child.exitCode !== null) return;
  if (WINDOWS) spawnSync('taskkill', ['/pid', String(child.pid), '/t', '/f']);
  else process.kill(-child.pid, 'SIGKILL');
}

/** 테스트마다 따로 쓰는 앱. 같은 데이터 폴더로 껐다 켤 수 있다. */
export class TestApp {
  #driver;
  #env;
  dataDir = mkdtempSync(path.join(tmpdir(), 'desk-companion-e2e-'));
  session;
  /** 처음 켰을 때 한 인사 */
  greeting;

  /** 처음 켰을 때 하는 인사는 닫는다. */
  static async launch(env = {}) {
    if (!existsSync(APP)) throw new Error(`앱을 먼저 빌드하세요: ${APP}`);
    const app = new TestApp();
    app.#env = env;
    await app.start();
    app.greeting = await app.reply('안녕하세요');
    await (await app.session.button('말풍선 닫기')).click();
    return app;
  }

  async start() {
    const [port, nativePort] = [await freePort(), await freePort()];
    const args = ['--port', String(port), '--native-port', String(nativePort)];
    if (process.env.NATIVE_DRIVER) args.push('--native-driver', process.env.NATIVE_DRIVER);
    const log = path.join(this.dataDir, 'driver.log');
    const output = openSync(log, 'a');
    this.#driver = spawn(TAURI_DRIVER, args, {
      env: { ...process.env, ...NO_KEYS, COMPANION_DATA_DIR: this.dataDir, ...this.#env },
      stdio: ['ignore', output, output],
      detached: !WINDOWS,
    });
    const url = `http://127.0.0.1:${port}`;
    for (let attempt = 0; ; attempt += 1) {
      try {
        await fetch(`${url}/status`);
        break;
      } catch (error) {
        const { exitCode } = this.#driver;
        if (exitCode !== null || attempt > 200) {
          const said = readFileSync(log, 'utf8')
            .trim()
            .replaceAll(/\s*\n\s*/g, ' / ');
          throw new Error(`${TAURI_DRIVER}가 응답하지 않는다(종료 코드 ${exitCode}): ${said}`, {
            cause: error,
          });
        }
        await new Promise((resolve) => setTimeout(resolve, 50));
      }
    }
    this.session = await Session.create(url, {
      browserName: 'wry',
      'tauri:options': { application: APP },
    });
    await this.character();
    await this.session.waitForElement('.stage-hit');
  }

  /** 앱을 끈다. 데이터 폴더는 남긴다. */
  async stop() {
    await this.session?.close().catch(() => {});
    killTree(this.#driver);
  }

  async restart() {
    await this.stop();
    await this.start();
  }

  async close() {
    await this.stop();
    rmSync(this.dataDir, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  }

  character = async () => {
    await this.session.waitFor('캐릭터 창', async () => {
      for (const handle of await this.session.windows()) {
        await this.session.switchTo(handle);
        if (!(await this.session.url()).includes('settings.html')) return true;
      }
      return false;
    });
  };

  /** 설정 창을 열고 원하는 탭으로 옮겨 간다. */
  settings = async (tab) => {
    await this.character();
    await this.session.run((name) => window.__TAURI_INTERNALS__.invoke('open_settings', { tab: name }), tab);
    await this.session.switchToWindow('settings.html');
  };

  /** 설정을 바꾼다. 화면을 하나씩 누르는 대신 설정 창에 허용된 명령을 바로 부른다. */
  async configure(patch) {
    await this.settings('character');
    await this.session.run(
      (value) => window.__TAURI_INTERNALS__.invoke('update_settings', { patch: value }),
      patch,
    );
  }

  connect = (server) =>
    this.configure({
      llm: { provider: 'openai_compatible', baseUrl: server.url, model: 'mock-chat' },
      tts: { provider: 'openai_compatible', baseUrl: server.url },
      stt: { provider: 'openai_compatible', baseUrl: server.url },
    });

  /** 캐릭터를 눌러 입력칸을 연다. */
  async openInput() {
    await this.character();
    const open = await this.session.run(() => document.querySelector('.input-bar') !== null);
    if (!open) await (await this.session.find('.stage-hit')).click();
    return this.session.waitForElement('.input-bar textarea');
  }

  async say(text) {
    const field = await this.openInput();
    await field.type(text);
    await (await this.session.button('보내기')).click();
  }

  /** 마이크 버튼을 누른다. */
  async talk() {
    await this.openInput();
    await (await this.session.button('말로 하기')).click();
  }

  /** 말풍선의 글. 스크롤에 가려진 부분까지 읽는다. 말풍선이 없으면 빈 글이다. */
  bubble = () => this.session.run(() => document.querySelector('.bubble-scroll')?.innerText ?? '');

  reply = (expected) =>
    this.session.waitFor(`답변 "${expected}"`, async () => {
      const text = await this.bubble();
      return text.includes(expected) && text;
    });

  expression = () => this.session.run(() => document.querySelector('.sprite').dataset.expression);

  /** 입이 움직였다가 다시 다물 때까지 지켜보고, 그동안 보인 입 모양 번호를 돌려준다. */
  watchMouth = ({ timeoutMs = 6_000 } = {}) =>
    this.session.run(async (limit) => {
      const frame = () =>
        Number(document.querySelector('.sprite img[data-visible]').src.match(/mouth(\d)/)?.[1] ?? 0);
      const seen = new Set();
      const deadline = performance.now() + limit;
      let closedSince = null;
      while (performance.now() < deadline) {
        const mouth = frame();
        seen.add(mouth);
        closedSince = mouth === 0 ? (closedSince ?? performance.now()) : null;
        const settled = closedSince !== null && performance.now() - closedSince > 600;
        if (seen.size > 1 && settled) return { frames: [...seen].sort(), closed: true };
        await new Promise((resolve) => setTimeout(resolve, 15));
      }
      return { frames: [...seen].sort(), closed: frame() === 0 };
    }, timeoutMs);

  logs() {
    const directory = path.join(this.dataDir, 'logs');
    return readdirSync(directory)
      .map((file) => readFileSync(path.join(directory, file), 'utf8'))
      .join('\n');
  }
}
