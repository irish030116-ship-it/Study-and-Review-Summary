import { expect, it } from 'vitest';
import { withJosa } from './korean';

it('받침에 맞는 조사를 고른다', () => {
  expect(withJosa('모락', '이/가')).toBe('모락이');
  expect(withJosa('목소리', '은/는')).toBe('목소리는');
  expect(withJosa('사과', '와/과')).toBe('사과와');
  expect(withJosa('Ollama', '을/를')).toBe('Ollama을(를)');
});
