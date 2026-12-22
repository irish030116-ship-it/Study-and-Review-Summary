/** 이보다 작은 소리는 침묵으로 본다. */
const SILENCE = 0.008;
/** 입은 빨리 벌리고 천천히 다물어야 자연스럽다. */
const OPENING = 0.65;
const CLOSING = 0.35;
/** 가장 컸던 소리를 조금씩 잊어서, 작은 목소리로 바뀌어도 입이 움직이게 한다. */
const PEAK_DECAY = 0.996;

/** 소리 크기를 입 벌림(0~1)으로 바꾼다. 목소리마다 크기가 달라서 가장 큰 소리에 맞춰 비율을 정한다. */
export class MouthTracker {
  #peak = 0.05;
  #openness = 0;

  /** 화면을 한 번 그릴 때마다 부른다. */
  next(level: number): number {
    this.#peak = Math.max(level, this.#peak * PEAK_DECAY, SILENCE);
    const target = level < SILENCE ? 0 : Math.min(1, (level / this.#peak) ** 0.8);
    this.#openness += (target - this.#openness) * (target > this.#openness ? OPENING : CLOSING);
    if (this.#openness < 0.04) this.#openness = 0;
    return this.#openness;
  }
}

/** 소리의 크기(제곱평균제곱근). */
export function loudness(samples: Float32Array): number {
  let sum = 0;
  for (const sample of samples) sum += sample * sample;
  return samples.length === 0 ? 0 : Math.sqrt(sum / samples.length);
}
