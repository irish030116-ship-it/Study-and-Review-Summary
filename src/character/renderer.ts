import type { Emotion } from '../shared/generated/Emotion';
import type { CharacterManifest, HitArea } from './manifest';
import { CharacterPackError } from './manifest';
import { SpriteRenderer } from './SpriteRenderer';

/**
 * 캐릭터를 그리는 쪽이 지켜야 하는 계약.
 *
 * 화면(React)은 이 인터페이스만 알고, 스프라이트인지 Live2D인지 VRM인지는 모른다.
 * 새 렌더러를 추가하려면 이 인터페이스를 구현하고 {@link rendererFactories}에 등록하면 된다.
 */
export interface CharacterRenderer {
  /** 렌더러가 그림을 그리는 루트 요소. 화면에 붙이는 일은 호출한 쪽이 맡는다. */
  readonly element: HTMLElement;
  /** 클릭과 드래그를 받는 영역(0~1 비율). */
  readonly hitArea: HitArea;
  /** 필요한 이미지나 모델을 미리 읽는다. 실패하면 예외를 던진다. */
  load(): Promise<void>;
  setEmotion(emotion: Emotion): void;
  /** 입을 벌린 정도. 0은 다문 입, 1은 가장 크게 벌린 입. */
  setMouthOpenness(openness: number): void;
  dispose(): void;
}

export interface RendererContext {
  manifest: CharacterManifest;
  /** manifest에 적힌 파일 이름을 실제 주소로 바꾼다. */
  resolveAsset: (fileName: string) => string;
}

export type RendererFactory = (context: RendererContext) => CharacterRenderer;

const rendererFactories: Record<string, RendererFactory> = {
  sprite: (context) => new SpriteRenderer(context),
};

export function createRenderer(context: RendererContext): CharacterRenderer {
  const factory = rendererFactories[context.manifest.renderer];
  if (!factory) {
    throw new CharacterPackError(`'${context.manifest.renderer}' 렌더러는 아직 지원하지 않습니다.`);
  }
  return factory(context);
}
