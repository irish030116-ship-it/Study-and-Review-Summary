import type { Emotion } from '../shared/generated/Emotion';
import type { ErrorPayload } from '../shared/generated/ErrorPayload';
import type { TurnEvent } from '../shared/generated/TurnEvent';

/** 캐릭터가 지금 무엇을 하고 있는지. */
export type Phase = 'idle' | 'thinking' | 'replying';

export interface CompanionState {
  phase: Phase;
  /** 지금 보여 주는 대화 번호. 늦게 도착한 이전 대화의 이벤트를 거르는 데 쓴다. */
  turnId: number;
  bubbleOpen: boolean;
  /** 사용자가 방금 한 말 */
  said: string;
  reply: string;
  notice: ErrorPayload | null;
  /** 답을 받지 못해서 다시 보낼 수 있는 말 */
  retryText: string | null;
  emotion: Emotion;
}

export type CompanionAction =
  | { type: 'send'; text: string }
  | { type: 'turn'; event: TurnEvent }
  | { type: 'notice'; error: ErrorPayload }
  /** 묻지 않아도 앱이 건네는 말. 대화로 치지 않아서 기록에 남기지 않는다. */
  | { type: 'greet'; text: string }
  /** 답변은 했지만 소리로 들려주지 못했다. */
  | { type: 'voice_failed'; error: ErrorPayload }
  | { type: 'dismiss' };

const CALM: Emotion = { expression: 'neutral', intensity: 0.3 };
const CHEERFUL: Emotion = { expression: 'joy', intensity: 0.7 };
const TROUBLED: Emotion = { expression: 'worry', intensity: 0.5 };

export const initialState: CompanionState = {
  phase: 'idle',
  turnId: 0,
  bubbleOpen: false,
  said: '',
  reply: '',
  notice: null,
  retryText: null,
  emotion: CALM,
};

export function companionReducer(state: CompanionState, action: CompanionAction): CompanionState {
  switch (action.type) {
    case 'send':
      return {
        ...state,
        phase: 'thinking',
        bubbleOpen: true,
        said: action.text,
        reply: '',
        notice: null,
        retryText: null,
      };
    case 'turn':
      return onTurn(state, action.event);
    case 'notice':
      return { ...state, phase: 'idle', bubbleOpen: true, notice: action.error, emotion: TROUBLED };
    case 'greet':
      return { ...state, bubbleOpen: true, reply: action.text, emotion: CHEERFUL };
    case 'voice_failed':
      // 답변을 읽는 데 방해가 되지 않게 덧붙이기만 한다. 말풍선을 닫았으면 다시 열지 않는다.
      return state.bubbleOpen ? { ...state, notice: state.notice ?? action.error } : state;
    case 'dismiss':
      return { ...initialState, turnId: state.turnId };
  }
}

function onTurn(state: CompanionState, event: TurnEvent): CompanionState {
  if (event.turnId < state.turnId) return state;
  switch (event.type) {
    case 'started':
      return {
        ...state,
        turnId: event.turnId,
        phase: 'thinking',
        bubbleOpen: true,
        said: event.origin === 'proactive' ? '' : state.said,
        reply: '',
        notice: null,
        retryText: null,
      };
    case 'emotion':
      return { ...state, emotion: event.emotion };
    case 'text':
      return { ...state, phase: 'replying', reply: state.reply + event.delta };
    case 'completed':
      return {
        ...state,
        phase: 'idle',
        reply: event.text,
        emotion: event.emotion,
        notice: event.interrupted,
      };
    case 'failed':
      return {
        ...state,
        phase: 'idle',
        notice: event.error,
        retryText: state.said || null,
        emotion: TROUBLED,
      };
    case 'cancelled':
      return { ...state, phase: 'idle', bubbleOpen: state.bubbleOpen && state.reply !== '' };
  }
}

const READ_BASE_MS = 6_000;
const READ_PER_CHAR_MS = 110;
const READ_MAX_MS = 40_000;
const NOTICE_EXTRA_MS = 12_000;

/** 말을 끝낸 뒤 말풍선을 띄워 두는 시간. 글이 길수록 오래 보여 준다. */
export function bubbleLifetimeMs({ reply, notice }: Pick<CompanionState, 'reply' | 'notice'>): number {
  const reading = READ_BASE_MS + reply.length * READ_PER_CHAR_MS + (notice ? NOTICE_EXTRA_MS : 0);
  return Math.min(reading, READ_MAX_MS);
}
