import { describe, expect, it } from 'vitest';
import type { ErrorPayload } from '../shared/generated/ErrorPayload';
import type { TurnEvent } from '../shared/generated/TurnEvent';
import { bubbleLifetimeMs, companionReducer, initialState, type CompanionState } from './state';

const joy = { expression: 'joy', intensity: 0.7 } as const;
const failure: ErrorPayload = {
  code: 'llm_unreachable',
  message: '대화 서버에 연결하지 못했어요.',
  hint: null,
  settingsTab: 'llm',
};

function play(events: TurnEvent[], from: CompanionState = initialState): CompanionState {
  return events.reduce((state, event) => companionReducer(state, { type: 'turn', event }), from);
}

const said = (text: string) => companionReducer(initialState, { type: 'send', text });
const started = (turnId: number): TurnEvent => ({ type: 'started', turnId, origin: 'chat' });

describe('대화 상태', () => {
  it('보내자마자 생각하는 모습을 보여 준다', () => {
    const state = said('안녕');
    expect(state).toMatchObject({ phase: 'thinking', bubbleOpen: true, said: '안녕', reply: '' });
  });

  it('표정과 글자가 오는 대로 말풍선에 쌓인다', () => {
    const state = play(
      [
        started(1),
        { type: 'emotion', turnId: 1, emotion: joy },
        { type: 'text', turnId: 1, delta: '반가' },
        { type: 'text', turnId: 1, delta: '워요!' },
      ],
      said('안녕'),
    );
    expect(state).toMatchObject({ phase: 'replying', reply: '반가워요!', emotion: joy, said: '안녕' });
  });

  it('늦게 도착한 이전 대화의 이벤트는 무시한다', () => {
    const current = play([started(1), started(2), { type: 'text', turnId: 2, delta: '새 답' }]);
    const after = play(
      [
        { type: 'text', turnId: 1, delta: '옛날 답' },
        { type: 'cancelled', turnId: 1 },
      ],
      current,
    );
    expect(after).toBe(current);
  });

  it('실패하면 이유를 보여 주고 다시 보낼 수 있게 한다', () => {
    const state = play([started(1), { type: 'failed', turnId: 1, error: failure }], said('안녕'));
    expect(state).toMatchObject({ phase: 'idle', notice: failure, retryText: '안녕' });
    expect(state.emotion.expression).toBe('worry');
  });

  it('답변이 끊기면 받은 글과 이유를 함께 보여 준다', () => {
    const state = play([
      started(1),
      { type: 'completed', turnId: 1, text: '그러니까', emotion: joy, speak: true, interrupted: failure },
    ]);
    expect(state).toMatchObject({ reply: '그러니까', notice: failure, phase: 'idle' });
  });

  it('아무 말도 하기 전에 멈추면 말풍선을 닫는다', () => {
    const silent = play([started(1), { type: 'cancelled', turnId: 1 }]);
    expect(silent.bubbleOpen).toBe(false);
    const partial = play([
      started(1),
      { type: 'text', turnId: 1, delta: '음' },
      { type: 'cancelled', turnId: 1 },
    ]);
    expect(partial.bubbleOpen).toBe(true);
  });

  it('먼저 거는 말에는 사용자의 이전 말을 붙이지 않는다', () => {
    const state = play([{ type: 'started', turnId: 1, origin: 'proactive' }], said('안녕'));
    expect(state.said).toBe('');
  });

  it('말풍선을 닫으면 표정도 차분해지고 이전 대화 번호는 기억한다', () => {
    const state = play([started(3), { type: 'emotion', turnId: 3, emotion: joy }]);
    const closed = companionReducer(state, { type: 'dismiss' });
    expect(closed).toMatchObject({ bubbleOpen: false, turnId: 3 });
    expect(closed.emotion.expression).toBe('neutral');
  });
});

describe('말풍선을 띄워 두는 시간', () => {
  it('글이 길거나 안내가 있으면 더 오래 보여 준다', () => {
    const short = bubbleLifetimeMs({ reply: '네!', notice: null });
    expect(bubbleLifetimeMs({ reply: '가'.repeat(100), notice: null })).toBeGreaterThan(short);
    expect(bubbleLifetimeMs({ reply: '네!', notice: failure })).toBeGreaterThan(short);
    expect(bubbleLifetimeMs({ reply: '가'.repeat(5000), notice: failure })).toBe(40_000);
  });
});
