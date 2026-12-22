// 캐릭터 원본(SVG)을 앱에서 쓰는 PNG 스프라이트와 아이콘 원본으로 내보낸다.
// 실행: npm run art:build
import { mkdir, readdir, rm, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import sharp from 'sharp';
import { CANVAS, EXPRESSIONS, renderFrame } from './morak.mjs';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const packDir = path.join(root, 'public/characters/morak');
const iconSource = path.join(root, 'src-tauri/icons/source.png');

async function writeSprite(fileName, svg) {
  await sharp(Buffer.from(svg))
    .resize(CANVAS, CANVAS)
    .png({ palette: true, quality: 92, effort: 10 })
    .toFile(path.join(packDir, fileName));
}

async function buildPack() {
  await mkdir(packDir, { recursive: true });
  for (const file of await readdir(packDir)) {
    if (file.endsWith('.png')) await rm(path.join(packDir, file));
  }

  const frames = {};
  for (const [name, spec] of Object.entries(EXPRESSIONS)) {
    const mouth = [];
    for (const level of [0, 1, 2]) {
      const file = `${name}-mouth${level}.png`;
      await writeSprite(file, renderFrame(name, { mouth: level }));
      mouth.push(file);
    }
    frames[name] = { mouth };
    if (!spec.noBlink) {
      frames[name].blink = `${name}-blink.png`;
      await writeSprite(frames[name].blink, renderFrame(name, { blink: true }));
    }
  }

  const manifest = {
    schemaVersion: 1,
    id: 'morak',
    name: '모락',
    description: '따뜻한 찻잔에서 피어오른 김이 목도리를 두른 오리지널 캐릭터',
    renderer: 'sprite',
    sprite: {
      canvas: { width: CANVAS, height: CANVAS },
      // 이미지에서 실제로 눌리는 영역(0~1 비율). 투명한 여백은 뒤 창으로 클릭이 통과한다.
      hitArea: { x: 0.12, y: 0.04, width: 0.76, height: 0.94 },
      frames,
    },
  };
  await writeFile(path.join(packDir, 'manifest.json'), `${JSON.stringify(manifest, null, 2)}\n`);
  return Object.keys(frames).length;
}

async function buildIconSource() {
  const size = 1024;
  const plate = (fill) =>
    Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}">
      <defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1">
        <stop offset="0" stop-color="#7fd3c5"/><stop offset="1" stop-color="#348f86"/>
      </linearGradient></defs>
      <rect x="32" y="32" width="960" height="960" rx="224" fill="${fill}"/>
    </svg>`);
  const face = await sharp(Buffer.from(renderFrame('joy')), { density: 160 })
    .extract({ left: 90, top: 10, width: 960, height: 960 })
    .resize(872, 872)
    .toBuffer();
  const layered = await sharp(plate('url(#g)'))
    .composite([{ input: face, left: 76, top: 122 }])
    .png()
    .toBuffer();
  await mkdir(path.dirname(iconSource), { recursive: true });
  // 둥근 사각형 밖으로 나간 부분을 잘라낸다.
  await sharp(layered)
    .composite([{ input: plate('#fff'), blend: 'dest-in' }])
    .png()
    .toFile(iconSource);
}

const count = await buildPack();
await buildIconSource();
console.log(`표정 ${count}종 스프라이트를 ${path.relative(root, packDir)}에 만들었습니다.`);
