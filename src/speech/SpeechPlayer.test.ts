import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { installFakeAudio } from '../test/fakeAudio';
import { SpeechPlayer } from './SpeechPlayer';

const audio = () => new ArrayBuffer(8);
const onMouth = vi.fn<(openness: number) => void>();
let fake: ReturnType<typeof installFakeAudio>;
let player: SpeechPlayer;

beforeEach(() => {
  onMouth.mockClear();
  fake = installFakeAudio();
  player = new SpeechPlayer(onMouth);
});
afterEach(() => vi.unstubAllGlobals());

const lastMouth = () => onMouth.mock.lastCall?.[0];

it('재생하는 동안 입이 움직이고 끝나면 다문다', async () => {
  const done = player.play(audio(), 1);
  await vi.waitFor(() => expect(lastMouth()).toBeGreaterThan(0.5));
  fake.finish();
  await done;
  expect(lastMouth()).toBe(0);
  expect(fake.isPlaying()).toBe(false);
});

it('멈추면 바로 입을 다문다', async () => {
  const done = player.play(audio(), 1);
  await vi.waitFor(() => expect(lastMouth()).toBeGreaterThan(0));
  player.stop();
  await done;
  expect(lastMouth()).toBe(0);
});

it('준비하는 동안 멈추면 소리를 내지 않는다', async () => {
  const done = player.play(audio(), 1);
  player.stop();
  await done;
  expect(fake.isPlaying()).toBe(false);
  expect(onMouth).not.toHaveBeenCalled();
});

it('새로 재생하면 앞의 소리는 끝난다', async () => {
  const first = player.play(audio(), 1);
  await vi.waitFor(() => expect(fake.isPlaying()).toBe(true));
  const second = player.play(audio(), 1);
  await first;
  await vi.waitFor(() => expect(fake.isPlaying()).toBe(true));
  fake.finish();
  await second;
});

it('끝났다는 신호가 오지 않아도 입을 벌린 채 멈추지 않는다', async () => {
  vi.useFakeTimers();
  const done = player.play(audio(), 1);
  await vi.advanceTimersByTimeAsync(32_000);
  await done;
  expect(lastMouth()).toBe(0);
});

it('해석할 수 없는 소리면 오류를 알리고 입은 움직이지 않는다', async () => {
  fake.context.decodeAudioData.mockRejectedValueOnce(new Error('EncodingError'));
  await expect(player.play(audio(), 1)).rejects.toThrow('EncodingError');
  expect(onMouth).not.toHaveBeenCalled();
});
