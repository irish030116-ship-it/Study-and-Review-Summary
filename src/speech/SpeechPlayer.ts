import { MouthTracker, loudness } from './MouthTracker';

/** 재생이 끝났다는 신호가 오지 않을 때(스피커가 뽑힌 경우 등) 기다려 주는 시간. */
const END_GRACE_MS = 1500;
/** 소리 장치를 여는 데 허용하는 시간 */
const RESUME_LIMIT_MS = 3000;

/**
 * 목소리를 재생하면서 입을 얼마나 벌릴지 알려 준다.
 *
 * 끝나거나 멈추거나 실패하면 마지막에 반드시 0을 알려서 입이 벌어진 채 남지 않게 한다.
 */
export class SpeechPlayer {
  readonly #onMouth: (openness: number) => void;
  #context: AudioContext | null = null;
  #finish: (() => void) | null = null;
  /** 마지막 요청의 번호. 준비하는 동안 멈추거나 새 소리를 요청하면 달라진다. */
  #turn = 0;

  constructor(onMouth: (openness: number) => void) {
    this.#onMouth = onMouth;
  }

  /** 다 읽거나 `stop`을 부를 때까지 기다린다. 새로 재생하면 앞의 소리는 멈춘다. */
  async play(audio: ArrayBuffer, volume: number): Promise<void> {
    this.stop();
    const turn = this.#turn;
    const context = (this.#context ??= new AudioContext());
    if (context.state === 'suspended') await withLimit(context.resume(), RESUME_LIMIT_MS);
    const buffer = await context.decodeAudioData(audio);
    if (turn !== this.#turn) return;

    const source = new AudioBufferSourceNode(context, { buffer });
    // 입 모양은 음량 설정과 관계없이 원래 소리로 정한다.
    const analyser = new AnalyserNode(context, { fftSize: 1024 });
    const gain = new GainNode(context, { gain: volume });
    source.connect(analyser).connect(gain).connect(context.destination);

    const samples = new Float32Array(analyser.fftSize);
    const mouth = new MouthTracker();
    let frame = 0;
    const follow = () => {
      analyser.getFloatTimeDomainData(samples);
      this.#onMouth(mouth.next(loudness(samples)));
      frame = requestAnimationFrame(follow);
    };

    await new Promise<void>((resolve) => {
      const finish = () => {
        if (this.#finish !== finish) return;
        this.#finish = null;
        clearTimeout(timer);
        cancelAnimationFrame(frame);
        source.disconnect();
        gain.disconnect();
        this.#onMouth(0);
        resolve();
      };
      this.#finish = finish;
      source.onended = finish;
      const timer = setTimeout(finish, buffer.duration * 1000 + END_GRACE_MS);
      source.start();
      follow();
    });
  }

  stop(): void {
    this.#turn += 1;
    this.#finish?.();
  }

  dispose(): void {
    this.stop();
    void this.#context?.close();
    this.#context = null;
  }
}

function withLimit<T>(work: Promise<T>, limitMs: number): Promise<T> {
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error('audio output did not start')), limitMs);
    void work.then(resolve, reject).finally(() => clearTimeout(timer));
  });
}
