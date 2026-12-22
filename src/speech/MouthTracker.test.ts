import { expect, it } from 'vitest';
import { MouthTracker, loudness } from './MouthTracker';

const run = (mouth: MouthTracker, level: number, frames: number) =>
  Array.from({ length: frames }, () => mouth.next(level)).at(-1)!;

it('소리가 나면 입을 벌리고 멈추면 다문다', () => {
  const mouth = new MouthTracker();
  expect(run(mouth, 0, 5)).toBe(0);
  expect(run(mouth, 0.2, 8)).toBeGreaterThan(0.8);
  expect(run(mouth, 0, 20)).toBe(0);
});

it('작은 목소리도 조금 지나면 입을 크게 벌린다', () => {
  const mouth = new MouthTracker();
  expect(run(mouth, 0.03, 400)).toBeGreaterThan(0.7);
});

it('소리의 크기에 따라 벌리는 정도가 달라진다', () => {
  const mouth = new MouthTracker();
  const loud = run(mouth, 0.3, 10);
  const quiet = run(mouth, 0.06, 10);
  expect(quiet).toBeGreaterThan(0);
  expect(quiet).toBeLessThan(loud / 2);
});

it('소리의 크기를 잰다', () => {
  expect(loudness(new Float32Array())).toBe(0);
  expect(loudness(Float32Array.of(0.5, -0.5, 0.5, -0.5))).toBeCloseTo(0.5);
});
