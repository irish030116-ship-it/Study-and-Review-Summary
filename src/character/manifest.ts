import type { Expression } from '../shared/generated/Expression';

/** 캐릭터 팩 안의 `manifest.json`. 그림만 바꿔 끼울 수 있도록 렌더러 코드와 분리한다. */
export interface CharacterManifest {
  schemaVersion: 1;
  id: string;
  name: string;
  description?: string;
  /** 이 팩을 그릴 렌더러 이름. 나중에 'live2d'나 'vrm' 팩이 추가될 수 있다. */
  renderer: string;
  sprite?: SpriteSection;
}

export interface SpriteSection {
  canvas: { width: number; height: number };
  /** 이미지에서 실제로 눌리는 영역(0~1 비율). */
  hitArea: HitArea;
  /** 표정별 프레임. `neutral`은 반드시 있어야 하고 나머지는 없으면 `neutral`로 대신한다. */
  frames: Partial<Record<Expression, SpriteFrames>>;
}

export interface SpriteFrames {
  /** 다문 입에서 크게 벌린 입 순서. 한 장만 있어도 된다. */
  mouth: string[];
  blink?: string;
}

export interface HitArea {
  x: number;
  y: number;
  width: number;
  height: number;
}

export class CharacterPackError extends Error {}

const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value);

/** 사람이 직접 고치는 파일이므로 형식을 확인하고, 틀리면 어디가 틀렸는지 알려 준다. */
export function parseManifest(value: unknown): CharacterManifest {
  if (!isRecord(value)) throw new CharacterPackError('manifest.json 형식이 올바르지 않습니다.');
  if (value.schemaVersion !== 1) {
    throw new CharacterPackError('지원하지 않는 캐릭터 팩 버전입니다. schemaVersion은 1이어야 합니다.');
  }
  for (const key of ['id', 'name', 'renderer'] as const) {
    if (typeof value[key] !== 'string' || value[key] === '') {
      throw new CharacterPackError(`manifest.json에 ${key} 값이 없습니다.`);
    }
  }
  if (value.renderer === 'sprite') checkSprite(value.sprite);
  return value as unknown as CharacterManifest;
}

function checkSprite(sprite: unknown): void {
  if (!isRecord(sprite) || !isRecord(sprite.frames)) {
    throw new CharacterPackError('sprite 렌더러에는 sprite.frames가 필요합니다.');
  }
  if (!isRecord(sprite.hitArea) || !isRecord(sprite.canvas)) {
    throw new CharacterPackError('sprite 렌더러에는 canvas와 hitArea가 필요합니다.');
  }
  if (!sprite.frames.neutral) {
    throw new CharacterPackError('기본 표정(neutral) 프레임이 없습니다.');
  }
  for (const [expression, frames] of Object.entries(sprite.frames)) {
    const mouth = isRecord(frames) ? frames.mouth : undefined;
    if (!Array.isArray(mouth) || mouth.length === 0 || mouth.some((file) => typeof file !== 'string')) {
      throw new CharacterPackError(`${expression} 표정의 mouth 프레임 목록이 비어 있습니다.`);
    }
  }
}
