const JOSA = {
  '은/는': ['은', '는'],
  '이/가': ['이', '가'],
  '을/를': ['을', '를'],
  '와/과': ['과', '와'],
  '이에요/예요': ['이에요', '예요'],
} as const;

/** 받침에 맞는 조사를 붙인다. 한글로 끝나지 않으면 "은(는)"처럼 둘 다 적는다. */
export function withJosa(word: string, josa: keyof typeof JOSA): string {
  const [closed, open] = JOSA[josa];
  const code = (word.at(-1) ?? '').charCodeAt(0) - 0xac00;
  if (!(code >= 0 && code <= 11171)) return `${word}${closed}(${open})`;
  return word + (code % 28 === 0 ? open : closed);
}
