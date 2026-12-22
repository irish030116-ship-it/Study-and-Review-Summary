/** 테스트에 필요한 만큼만 구현한 WebDriver 클라이언트(W3C 규격). */

const BACKSPACE = '\uE003';
const ELEMENT = 'element-6066-11e4-a52e-4f735466cecf';
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

export class WebDriverError extends Error {
  constructor(kind, message) {
    super(`${kind}: ${message}`);
    this.kind = kind;
  }
}

export class Session {
  #base;

  constructor(base) {
    this.#base = base;
  }

  static async create(serverUrl, capabilities) {
    const { sessionId } = await call(`${serverUrl}/session`, 'POST', {
      capabilities: { alwaysMatch: capabilities, firstMatch: [{}] },
    });
    return new Session(`${serverUrl}/session/${sessionId}`);
  }

  #call(method, path, body) {
    return call(this.#base + path, method, body);
  }

  close = () => this.#call('DELETE', '');
  windows = () => this.#call('GET', '/window/handles');
  switchTo = (handle) => this.#call('POST', '/window', { handle });
  title = () => this.#call('GET', '/title');
  url = () => this.#call('GET', '/url');

  /** 페이지 안에서 함수를 실행한다. 함수는 바깥 변수를 쓸 수 없고 인자만 받는다. */
  run(fn, ...args) {
    const script = `const done = arguments[arguments.length - 1];
      Promise.resolve((${fn}).apply(null, [...arguments].slice(0, -1))).then((value) => done({ value }), (error) => done({ error: String(error) }));`;
    return this.#call('POST', '/execute/async', { script, args }).then(({ value, error }) => {
      if (error) throw new WebDriverError('script', error);
      return value;
    });
  }

  /** CSS 선택자로 찾는다. `//`로 시작하면 XPath로 본다. */
  async find(selector) {
    const using = selector.startsWith('//') ? 'xpath' : 'css selector';
    const element = await this.#call('POST', '/element', { using, value: selector });
    return new Element(this, (method, path, body) => this.#call(method, path, body), element[ELEMENT]);
  }

  /** 조건을 만족하는 값이 나올 때까지 기다린다. */
  async waitFor(what, check, { timeoutMs = 8_000 } = {}) {
    const deadline = Date.now() + timeoutMs;
    let last;
    while (Date.now() < deadline) {
      try {
        last = await check();
        if (last) return last;
      } catch (error) {
        last = error;
      }
      await sleep(80);
    }
    throw new Error(`기다렸지만 되지 않았습니다: ${what} (마지막 값: ${last})`);
  }

  waitForElement = (selector, options) => this.waitFor(selector, () => this.find(selector), options);
  /** 라벨에 적힌 이름으로 입력칸을 찾는다. */
  field = (label) => this.waitForElement(`//*[@id=//label[normalize-space()='${label}']/@for]`);
  /** 누를 수 있을 때까지 기다린다. */
  button = (name) =>
    this.waitForElement(
      `//button[not(@disabled) and (normalize-space()='${name}' or @aria-label='${name}')]`,
    );

  /** 제목이나 주소로 창을 찾아 옮겨 간다. */
  async switchToWindow(urlPart, options) {
    return this.waitFor(
      `창 ${urlPart}`,
      async () => {
        for (const handle of await this.windows()) {
          await this.switchTo(handle);
          if ((await this.url()).includes(urlPart)) return handle;
        }
        return null;
      },
      options,
    );
  }
}

class Element {
  constructor(session, callSession, id) {
    this.session = session;
    this.reference = { [ELEMENT]: id };
    this.call = (method, path, body) => callSession(method, `/element/${id}${path}`, body);
  }

  click = () => this.call('POST', '/click', {});
  type = (text) => this.call('POST', '/value', { text });
  /** 적혀 있던 내용을 모두 고르고 새로 적는다. */
  async fill(text) {
    await this.session.run((element) => {
      element.focus();
      element.select();
    }, this.reference);
    await this.type(text || BACKSPACE);
  }
  text = () => this.call('GET', '/text');
}

async function call(url, method, body) {
  const response = await fetch(url, {
    method,
    headers: { 'content-type': 'application/json' },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const { value } = await response.json();
  if (value?.error) throw new WebDriverError(value.error, value.message);
  return value;
}
