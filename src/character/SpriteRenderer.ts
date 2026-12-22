import type { Emotion } from '../shared/generated/Emotion';
import type { Expression } from '../shared/generated/Expression';
import type { HitArea, SpriteFrames, SpriteSection } from './manifest';
import { CharacterPackError } from './manifest';
import type { CharacterRenderer, RendererContext } from './renderer';

const BLINK_MS = 130;
const BLINK_MIN_WAIT_MS = 2400;
const BLINK_MAX_WAIT_MS = 6400;

/** 입 벌림(0~1)을 프레임 번호로 바꾼다. 프레임 수가 몇 장이든 고르게 나눈다. */
export function mouthFrameIndex(openness: number, frameCount: number): number {
  if (!Number.isFinite(openness) || frameCount <= 1) return 0;
  const clamped = Math.min(1, Math.max(0, openness));
  return Math.min(frameCount - 1, Math.floor(clamped * frameCount));
}

/**
 * 표정별 PNG를 겹쳐 두고 필요한 한 장만 보여 주는 렌더러.
 *
 * 이미지 주소를 바꿔 끼우면 디코딩되는 동안 깜빡일 수 있어서, 모든 프레임을 미리 올려 두고
 * 보이는 프레임만 바꾼다.
 */
export class SpriteRenderer implements CharacterRenderer {
  readonly element: HTMLElement;
  readonly hitArea: HitArea;

  private readonly sprite: SpriteSection;
  private readonly resolveAsset: (fileName: string) => string;
  private readonly images = new Map<string, HTMLImageElement>();
  private expression: Expression = 'neutral';
  private openness = 0;
  private blinking = false;
  private visibleFile: string | null = null;
  private blinkTimer: ReturnType<typeof setTimeout> | undefined;

  constructor({ manifest, resolveAsset }: RendererContext) {
    if (!manifest.sprite) throw new CharacterPackError('sprite 정보가 없는 캐릭터 팩입니다.');
    this.sprite = manifest.sprite;
    this.resolveAsset = resolveAsset;
    this.hitArea = manifest.sprite.hitArea;
    this.element = document.createElement('div');
    this.element.className = 'sprite';
    this.element.setAttribute('role', 'img');
    this.element.setAttribute('aria-label', manifest.name);
  }

  async load(): Promise<void> {
    const files = new Set(
      Object.values(this.sprite.frames).flatMap((frames) => [
        ...frames.mouth,
        ...(frames.blink ? [frames.blink] : []),
      ]),
    );
    await Promise.all([...files].map((file) => this.loadImage(file)));
    this.render();
    this.scheduleBlink();
  }

  setEmotion({ expression, intensity }: Emotion): void {
    const changed = expression !== this.expression;
    this.expression = expression;
    this.element.style.setProperty('--intensity', String(Math.min(1, Math.max(0, intensity))));
    this.element.dataset.expression = expression;
    if (changed) this.playReaction();
    this.render();
  }

  setMouthOpenness(openness: number): void {
    this.openness = openness;
    this.render();
  }

  dispose(): void {
    clearTimeout(this.blinkTimer);
    this.images.clear();
    this.element.remove();
  }

  private get frames(): SpriteFrames {
    const frames = this.sprite.frames[this.expression] ?? this.sprite.frames.neutral;
    if (!frames) throw new CharacterPackError('기본 표정(neutral) 프레임이 없습니다.');
    return frames;
  }

  private async loadImage(file: string): Promise<void> {
    const image = new Image();
    image.alt = '';
    image.draggable = false;
    image.src = this.resolveAsset(file);
    this.images.set(file, image);
    this.element.append(image);
    try {
      await image.decode();
    } catch {
      throw new CharacterPackError(`캐릭터 이미지를 읽지 못했습니다: ${file}`);
    }
  }

  private render(): void {
    const { mouth, blink } = this.frames;
    // 말하는 중에는 입 모양이 더 중요하므로 깜빡임보다 우선한다.
    const useBlink = this.blinking && blink !== undefined && this.openness <= 0;
    const file = useBlink ? blink : mouth[mouthFrameIndex(this.openness, mouth.length)];
    if (file === undefined || file === this.visibleFile) return;
    if (this.visibleFile !== null) delete this.images.get(this.visibleFile)?.dataset.visible;
    const next = this.images.get(file);
    if (next) next.dataset.visible = 'true';
    this.visibleFile = file;
  }

  /** 표정이 바뀌는 순간의 짧은 몸짓. 크기는 CSS에서 `--intensity`로 조절한다. */
  private playReaction(): void {
    delete this.element.dataset.reacting;
    void this.element.offsetWidth; // 같은 애니메이션을 처음부터 다시 재생하게 한다.
    this.element.dataset.reacting = 'true';
  }

  private scheduleBlink(): void {
    const wait = BLINK_MIN_WAIT_MS + Math.random() * (BLINK_MAX_WAIT_MS - BLINK_MIN_WAIT_MS);
    this.blinkTimer = setTimeout(() => {
      this.setBlinking(true);
      this.blinkTimer = setTimeout(() => {
        this.setBlinking(false);
        this.scheduleBlink();
      }, BLINK_MS);
    }, wait);
  }

  private setBlinking(blinking: boolean): void {
    this.blinking = blinking;
    this.render();
  }
}
