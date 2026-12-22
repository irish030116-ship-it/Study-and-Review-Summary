// 기본 캐릭터 "모락"의 원본 아트.
//
// 따뜻한 찻잔에서 피어오른 김이 목도리를 두른 모습이라는 설정의 오리지널 캐릭터다.
// 외부 이미지나 기존 캐릭터를 참고하지 않고 도형 좌표만으로 그린다.
// 표정(눈·눈썹·입·손·효과)을 조합해서 프레임 하나를 512x512 SVG 문자열로 돌려준다.

export const CANVAS = 512;

const INK = '#5a4150';
const INK_SOFT = '#8a6a78';
const BLUSH = '#ff8f94';

const defs = `
  <defs>
    <linearGradient id="skin" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#fffefb"/>
      <stop offset="0.55" stop-color="#fff3e8"/>
      <stop offset="1" stop-color="#ffdcc8"/>
    </linearGradient>
    <linearGradient id="bodySkin" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#ffeadb"/>
      <stop offset="1" stop-color="#ffd3bd"/>
    </linearGradient>
    <linearGradient id="wisp" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#ffffff"/>
      <stop offset="1" stop-color="#ffeede"/>
    </linearGradient>
    <linearGradient id="scarf" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#5fc4b4"/>
      <stop offset="1" stop-color="#3b9c91"/>
    </linearGradient>
    <linearGradient id="iris" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#352230"/>
      <stop offset="0.5" stop-color="#5b3540"/>
      <stop offset="1" stop-color="#c9774f"/>
    </linearGradient>
    <linearGradient id="mouth" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#7c3040"/>
      <stop offset="1" stop-color="#a94854"/>
    </linearGradient>
    <radialGradient id="cheek">
      <stop offset="0" stop-color="${BLUSH}" stop-opacity="0.75"/>
      <stop offset="1" stop-color="${BLUSH}" stop-opacity="0"/>
    </radialGradient>
    <radialGradient id="shine">
      <stop offset="0" stop-color="#ffffff" stop-opacity="0.95"/>
      <stop offset="1" stop-color="#ffffff" stop-opacity="0"/>
    </radialGradient>
    <linearGradient id="drop" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#d8f2ff"/>
      <stop offset="1" stop-color="#7cc4ee"/>
    </linearGradient>
  </defs>`;

const stroke = (width = 7, color = INK) =>
  `stroke="${color}" stroke-width="${width}" stroke-linecap="round" stroke-linejoin="round"`;

// ---------------------------------------------------------------- 몸통

const HEAD_PATH =
  'M256 128 C348 126 414 176 414 258 C414 338 346 380 256 380 C166 380 98 338 98 258 C98 176 164 126 256 128 Z';

const puff = `
  <path d="M132 214 C104 220 78 204 76 180 C54 172 50 142 70 130 C76 108 106 104 118 122 C138 120 150 136 148 154 Z"
        fill="url(#wisp)" ${stroke()}/>
  <path d="M88 178 C98 178 106 172 108 164" fill="none" ${stroke(5, '#e9b9a4')}/>`;

const backWisps = `${puff}<g transform="translate(${CANVAS} 0) scale(-1 1)">${puff}</g>`;

const topSwirl = `
  <path d="M206 146 C190 112 206 84 240 76 C262 70 270 54 258 38 C252 28 262 20 274 26
           C304 42 306 82 282 100 C300 104 314 122 308 146 Z"
        fill="url(#wisp)" ${stroke()}/>
  <path d="M236 122 C232 104 246 94 262 94" fill="none" ${stroke(5, '#e9b9a4')}/>`;

const feet = `
  <ellipse cx="216" cy="474" rx="30" ry="17" fill="url(#bodySkin)" ${stroke()}/>
  <ellipse cx="296" cy="474" rx="30" ry="17" fill="url(#bodySkin)" ${stroke()}/>`;

const body = `
  <path d="M182 372 C168 412 170 454 194 472 C224 486 288 486 318 472 C342 454 344 412 330 372 Z"
        fill="url(#bodySkin)" ${stroke()}/>
  <ellipse cx="256" cy="446" rx="42" ry="24" fill="#fff7f0" opacity="0.75"/>`;

const head = `
  <path d="${HEAD_PATH}" fill="url(#skin)" ${stroke()}/>
  <ellipse cx="190" cy="184" rx="62" ry="34" fill="url(#shine)" transform="rotate(-18 190 184)"/>`;

const scarf = `
  <path d="M306 388 C336 398 352 424 344 456 C342 464 332 466 326 460 C318 466 306 464 304 454
           C308 430 302 410 288 400 Z" fill="#3b9c91" ${stroke()}/>
  <path d="M309 438 C320 443 333 443 344 438" fill="none" ${stroke(5, '#2f8078')}/>
  <path d="M170 366 C194 384 318 384 342 366 C354 372 356 390 344 398 C312 416 200 416 168 398
           C156 390 158 372 170 366 Z" fill="url(#scarf)" ${stroke()}/>
  <path d="M206 382 C204 390 204 398 207 406 M256 388 C255 396 255 404 256 411 M306 382 C308 390 308 398 305 406"
        fill="none" ${stroke(5, '#2f8078')}/>
  <circle cx="318" cy="394" r="11" fill="#f6c25b" ${stroke(5)}/>`;

// ---------------------------------------------------------------- 손

const paw = (cx, cy, rotation) =>
  `<ellipse cx="${cx}" cy="${cy}" rx="23" ry="30" fill="url(#skin)" ${stroke()}
            transform="rotate(${rotation} ${cx} ${cy})"/>`;

// 목도리 밑에서 뻗어 나오는 팔. 두꺼운 외곽선 위에 살색 선을 덧그려 이어진 모양을 만든다.
const arm = (d) =>
  `<path d="${d}" fill="none" ${stroke(42)}/><path d="${d}" fill="none" ${stroke(28, '#ffe6d6')}/>`;

const hands = {
  down: { back: '', front: paw(168, 428, 24) + paw(344, 432, -24) },
  up: {
    back: arm('M194 414 Q150 420 122 392') + arm('M318 414 Q362 420 390 392'),
    front: paw(112, 372, -30) + paw(400, 372, 30),
  },
  cheeks: {
    back: arm('M196 420 Q160 414 152 376') + arm('M316 420 Q352 414 360 376'),
    front: paw(150, 346, 32) + paw(362, 346, -32),
  },
  clasp: { back: '', front: paw(232, 428, 58) + paw(280, 428, -58) },
};

// ---------------------------------------------------------------- 눈

function openEye(cx, cy, { rx = 25, ry = 33, dx = 0, dy = 0, shine = 1 } = {}) {
  const px = cx + dx;
  const py = cy + dy;
  return `
    <ellipse cx="${px}" cy="${py}" rx="${rx}" ry="${ry}" fill="url(#iris)"/>
    <ellipse cx="${px}" cy="${py - ry * 0.12}" rx="${rx * 0.5}" ry="${ry * 0.52}" fill="#241722" opacity="0.65"/>
    <ellipse cx="${px - rx * 0.32}" cy="${py - ry * 0.4}" rx="${9 * shine}" ry="${11 * shine}" fill="#ffffff"/>
    <circle cx="${px + rx * 0.36}" cy="${py + ry * 0.4}" r="${5 * shine}" fill="#ffffff" opacity="0.9"/>`;
}

function roundEye(cx, cy) {
  return `
    <ellipse cx="${cx}" cy="${cy}" rx="33" ry="39" fill="#ffffff" ${stroke(6)}/>
    <ellipse cx="${cx}" cy="${cy + 2}" rx="18" ry="23" fill="url(#iris)"/>
    <circle cx="${cx - 7}" cy="${cy - 9}" r="7" fill="#ffffff"/>
    <circle cx="${cx + 7}" cy="${cy + 11}" r="4" fill="#ffffff" opacity="0.9"/>`;
}

const arcUp = (cx, cy, w = 27, h = 26) =>
  `<path d="M${cx - w} ${cy + 9} Q${cx} ${cy - h} ${cx + w} ${cy + 9}" fill="none" ${stroke(9)}/>`;
const arcDown = (cx, cy, w = 27, h = 20) =>
  `<path d="M${cx - w} ${cy} Q${cx} ${cy + h} ${cx + w} ${cy}" fill="none" ${stroke(9)}/>`;

function sleepyEye(cx, cy) {
  const side = cx < CANVAS / 2 ? 1 : -1; // 바깥쪽 눈꼬리가 처지도록 좌우를 뒤집는다
  const outer = { x: cx - 32 * side, y: cy + 17 };
  const inner = { x: cx + 28 * side, y: cy + 5 };
  const lid = `Q${cx - 4 * side} ${cy - 5} ${inner.x} ${inner.y}`;
  const id = `lid${cx}`;
  return `
    <clipPath id="${id}"><path d="M${outer.x} ${outer.y} ${lid} L${inner.x} ${cy + 50} L${outer.x} ${cy + 50} Z"/></clipPath>
    <g clip-path="url(#${id})">${openEye(cx, cy + 3, { ry: 26, shine: 0.75 })}</g>
    <path d="M${outer.x} ${outer.y} ${lid}" fill="none" ${stroke(9)}/>`;
}

const EYE = { lx: 192, rx: 320, y: 258 };
const both = (draw, y = EYE.y) => draw(EYE.lx, y) + draw(EYE.rx, y);

// ---------------------------------------------------------------- 눈썹

const brow = (x1, y1, x2, y2, lift = 5) =>
  `<path d="M${x1} ${y1} Q${(x1 + x2) / 2} ${Math.min(y1, y2) - lift} ${x2} ${y2}" fill="none" ${stroke(7, INK_SOFT)}/>`;

const brows = {
  calm: brow(168, 208, 208, 202) + brow(304, 202, 344, 208),
  raised: brow(164, 184, 210, 176, 9) + brow(302, 176, 348, 184, 9),
  droop: brow(158, 212, 204, 200, 7) + brow(308, 200, 354, 212, 7),
  worried: brow(162, 216, 208, 194, 0) + brow(304, 194, 350, 216, 0),
  shy: brow(166, 212, 208, 200, 3) + brow(304, 200, 346, 212, 3),
};

// ---------------------------------------------------------------- 볼

const cheeks = (scale = 1) => `
  <ellipse cx="146" cy="306" rx="${38 * scale}" ry="${23 * scale}" fill="url(#cheek)"/>
  <ellipse cx="366" cy="306" rx="${38 * scale}" ry="${23 * scale}" fill="url(#cheek)"/>`;

const blushLines = `
  <g ${stroke(5, '#f2747d')} fill="none" opacity="0.85">
    <path d="M128 314 L138 296 M146 316 L156 298 M164 316 L174 298"/>
    <path d="M338 316 L348 298 M356 316 L366 298 M374 314 L384 296"/>
  </g>`;

// ---------------------------------------------------------------- 입
// 각 입 모양은 [다문 입, 반쯤 벌린 입, 크게 벌린 입] 세 프레임이다.

function openMouth(cy, w, h, { flatTop = false } = {}) {
  const top = flatTop ? cy - h * 0.35 : cy - h;
  const shape = flatTop
    ? `M${256 - w} ${top} Q256 ${top + 6} ${256 + w} ${top} C${256 + w} ${cy + h * 0.95} ${256 - w} ${cy + h * 0.95} ${256 - w} ${top} Z`
    : `M256 ${top} C${256 + w * 1.25} ${top} ${256 + w * 1.25} ${cy + h} 256 ${cy + h} C${256 - w * 1.25} ${cy + h} ${256 - w * 1.25} ${top} 256 ${top} Z`;
  const id = `m${Math.round(cy)}_${Math.round(w)}_${Math.round(h)}`;
  return `
    <clipPath id="${id}"><path d="${shape}"/></clipPath>
    <path d="${shape}" fill="url(#mouth)"/>
    <g clip-path="url(#${id})"><ellipse cx="256" cy="${cy + h * 0.85}" rx="${w * 0.72}" ry="${h * 0.5}" fill="#ff9a9a"/></g>
    <path d="${shape}" fill="none" ${stroke(6)}/>`;
}

const line = (d) => `<path d="${d}" fill="none" ${stroke(7)}/>`;

const mouths = {
  smile: [
    line('M236 308 Q256 326 276 308'),
    openMouth(316, 16, 14, { flatTop: true }),
    openMouth(320, 22, 25, { flatTop: true }),
  ],
  grin: [
    line('M222 302 Q256 340 290 302'),
    openMouth(318, 28, 20, { flatTop: true }),
    openMouth(322, 36, 36, { flatTop: true }),
  ],
  gasp: [openMouth(320, 9, 9), openMouth(321, 13, 15), openMouth(322, 18, 23)],
  drowsy: [line('M240 314 Q248 308 256 314 Q264 320 272 314'), openMouth(318, 11, 9), openMouth(320, 17, 17)],
  frown: [line('M236 322 Q246 310 256 318 Q266 326 276 314'), openMouth(320, 13, 10), openMouth(322, 18, 18)],
  pursed: [line('M244 312 Q250 320 256 312 Q262 320 268 312'), openMouth(316, 10, 9), openMouth(318, 15, 16)],
};

// ---------------------------------------------------------------- 효과

const sparkle = (cx, cy, r) =>
  `<path d="M${cx} ${cy - r} Q${cx + r * 0.18} ${cy - r * 0.18} ${cx + r} ${cy} Q${cx + r * 0.18} ${cy + r * 0.18} ${cx} ${cy + r}
            Q${cx - r * 0.18} ${cy + r * 0.18} ${cx - r} ${cy} Q${cx - r * 0.18} ${cy - r * 0.18} ${cx} ${cy - r} Z"
         fill="#ffd86b" ${stroke(4, '#d79a3a')}/>`;

const zed = (x, y, s) =>
  `<path d="M${x} ${y} h${s} l-${s} ${s * 1.05} h${s}" fill="none" ${stroke(s * 0.42, '#ffffff')}/>
   <path d="M${x} ${y} h${s} l-${s} ${s * 1.05} h${s}" fill="none" ${stroke(s * 0.24, '#7f8fc9')}/>`;

const effects = {
  none: '',
  sparkles: sparkle(74, 252, 20) + sparkle(446, 226, 24) + sparkle(420, 300, 13),
  bang: `
    <g ${stroke(17, '#ffffff')}><path d="M398 74 L390 112"/><path d="M430 92 L412 126"/></g>
    <g ${stroke(9, '#f2994a')}><path d="M398 74 L390 112"/><path d="M430 92 L412 126"/></g>`,
  zzz: zed(388, 92, 26) + zed(426, 54, 34),
  sweat: `<path d="M392 176 C392 176 414 204 414 220 C414 234 404 242 392 242 C380 242 370 234 370 220 C370 204 392 176 392 176 Z"
                fill="url(#drop)" ${stroke(5, '#4d8fb8')}/>
          <ellipse cx="385" cy="220" rx="5" ry="9" fill="#ffffff" opacity="0.8"/>`,
};

// ---------------------------------------------------------------- 표정 조합

export const EXPRESSIONS = {
  neutral: {
    eyes: both((x, y) => openEye(x, y)),
    brows: 'calm',
    mouth: 'smile',
    hands: 'down',
    cheek: 1,
    effect: 'none',
  },
  joy: {
    eyes: both((x, y) => arcUp(x, y)),
    brows: 'raised',
    mouth: 'grin',
    hands: 'up',
    cheek: 1.25,
    effect: 'sparkles',
    noBlink: true,
  },
  surprise: {
    eyes: both((x, y) => roundEye(x, y)),
    brows: 'raised',
    mouth: 'gasp',
    hands: 'up',
    cheek: 0.9,
    effect: 'bang',
  },
  sleepy: {
    eyes: both((x, y) => sleepyEye(x, y)),
    brows: 'droop',
    mouth: 'drowsy',
    hands: 'down',
    cheek: 1,
    effect: 'zzz',
  },
  worry: {
    eyes: both((x, y) => openEye(x, y, { rx: 23, ry: 29, dy: 4 })),
    brows: 'worried',
    mouth: 'frown',
    hands: 'clasp',
    cheek: 0.8,
    effect: 'sweat',
  },
  shy: {
    eyes: both((x, y) => openEye(x, y, { rx: 23, ry: 28, dx: 9, dy: 6 })),
    brows: 'shy',
    mouth: 'pursed',
    hands: 'cheeks',
    cheek: 1.6,
    effect: 'none',
    lines: true,
  },
};

const closedEyes = both((x, y) => arcDown(x, y + 4));

/**
 * @param {keyof typeof EXPRESSIONS} name 표정
 * @param {{ mouth?: 0 | 1 | 2, blink?: boolean }} frame 입 벌림 단계와 눈 감음 여부
 */
export function renderFrame(name, { mouth = 0, blink = false } = {}) {
  const e = EXPRESSIONS[name];
  const hand = hands[e.hands];
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${CANVAS} ${CANVAS}" width="${CANVAS}" height="${CANVAS}">
  ${defs}
  ${backWisps}${topSwirl}${feet}${body}${head}
  ${cheeks(e.cheek)}${e.lines ? blushLines : ''}
  ${blink ? closedEyes : e.eyes}${brows[e.brows]}
  ${mouths[e.mouth][mouth]}
  ${hand.back}${scarf}${hand.front}${effects[e.effect]}
</svg>`;
}
