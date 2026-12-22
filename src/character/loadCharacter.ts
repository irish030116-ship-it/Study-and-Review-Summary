import { CharacterPackError, parseManifest } from './manifest';
import { createRenderer, type CharacterRenderer } from './renderer';

/** 앱에 들어 있는 캐릭터 팩을 읽어 바로 쓸 수 있는 렌더러로 만든다. */
export async function loadCharacter(packId: string): Promise<CharacterRenderer> {
  const baseUrl = `/characters/${encodeURIComponent(packId)}`;
  let manifestJson: unknown;
  try {
    const response = await fetch(`${baseUrl}/manifest.json`);
    if (!response.ok) throw new Error(String(response.status));
    manifestJson = await response.json();
  } catch {
    throw new CharacterPackError(`캐릭터 팩 '${packId}'을(를) 찾지 못했습니다.`);
  }
  const renderer = createRenderer({
    manifest: parseManifest(manifestJson),
    resolveAsset: (file) => `${baseUrl}/${file}`,
  });
  await renderer.load();
  return renderer;
}
