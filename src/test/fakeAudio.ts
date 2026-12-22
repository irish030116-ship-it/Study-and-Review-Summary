import { vi } from 'vitest';

/** jsdom에는 Web Audio가 없어서 재생이 시작되고 끝나는 것만 흉내 낸다. */
export function installFakeAudio() {
  const playing = new Set<FakeSource>();

  class FakeNode {
    connect<T>(next: T): T {
      return next;
    }
    disconnect() {}
  }
  class FakeSource extends FakeNode {
    onended: (() => void) | null = null;
    start() {
      playing.add(this);
    }
    override disconnect() {
      playing.delete(this);
    }
  }
  class FakeAnalyser extends FakeNode {
    fftSize = 1024;
    getFloatTimeDomainData(samples: Float32Array) {
      samples.fill(0.3);
    }
  }
  const context = {
    state: 'running',
    decodeAudioData: vi.fn(() => Promise.resolve({ duration: 30 })),
    close: () => Promise.resolve(),
  };
  vi.stubGlobal(
    'AudioContext',
    // `new`로 부르기 때문에 화살표 함수를 쓸 수 없다.
    vi.fn(function () {
      return context;
    }),
  );
  vi.stubGlobal('AudioBufferSourceNode', FakeSource);
  vi.stubGlobal('AnalyserNode', FakeAnalyser);
  vi.stubGlobal('GainNode', FakeNode);

  return {
    context,
    isPlaying: () => playing.size > 0,
    /** 끝까지 다 읽은 것으로 한다. */
    finish: () => {
      for (const source of [...playing]) source.onended?.();
    },
  };
}
