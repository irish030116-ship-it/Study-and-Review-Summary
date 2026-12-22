// 이 PC에서 앱을 빌드할 준비가 되었는지 확인한다. 아무것도 설치하거나 바꾸지 않는다.
// 실행: npm run doctor
import { execFileSync } from 'node:child_process';
import { existsSync, globSync, readFileSync } from 'node:fs';
import path from 'node:path';

const ROOT = path.resolve(import.meta.dirname, '..');
const WINDOWS = process.platform === 'win32';

/** 명령의 출력. 프로그램이 없거나 실패하면 빈 글이다. */
function output(command, ...args) {
  try {
    return execFileSync(command, args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim();
  } catch {
    return '';
  }
}

const readRoot = (file) => readFileSync(path.join(ROOT, file), 'utf8');

function atLeast(version, minimum) {
  const [have, need] = [version, minimum].map((text) => text.split('.').map(Number));
  const index = need.findIndex((part, i) => part !== (have[i] ?? 0));
  return index === -1 || (have[index] ?? 0) > need[index];
}

/** C++ 도구가 들어 있는 Visual Studio나 Build Tools. */
function visualStudio() {
  const installer = path.join(process.env['ProgramFiles(x86)'] ?? '', 'Microsoft Visual Studio', 'Installer');
  const found = output(
    path.join(installer, 'vswhere.exe'),
    ...['-latest', '-products', '*', '-format', 'json', '-utf8'],
    ...['-requires', 'Microsoft.VisualStudio.Component.VC.Tools.x86.x64'],
  );
  const [latest] = JSON.parse(found || '[]');
  return (
    latest && { name: latest.displayName, version: latest.installationVersion, path: latest.installationPath }
  );
}

function checkNode() {
  const minimum = JSON.parse(readRoot('package.json')).engines.node.replace('>=', '');
  const { node } = process.versions;
  return {
    name: 'Node.js',
    found: node,
    problem: !atLeast(node, minimum) && `${minimum} 이상이 필요해요.`,
    why: '화면을 빌드하고 개발 도구를 실행해요.',
    install: 'https://nodejs.org 에서 LTS 버전을 설치해 주세요.',
  };
}

function checkRust() {
  const about = output('rustc', '-vV');
  const found = /release: (\S+)/.exec(about)?.[1];
  const host = /host: (\S+)/.exec(about)?.[1];
  const minimum = /rust-version = "(.+)"/.exec(readRoot('Cargo.toml'))[1];
  let problem = false;
  let install = 'winget install --id Rustlang.Rustup';
  if (found && !atLeast(found, minimum)) {
    problem = `${minimum} 이상이 필요해요.`;
    install = 'rustup update stable';
  } else if (WINDOWS && host && !host.endsWith('-msvc')) {
    problem = `Tauri는 Windows에서 MSVC용 도구를 써요. 지금은 ${host}예요.`;
    install = 'rustup default stable-msvc';
  }
  return { name: 'Rust', found, problem, why: '앱의 백엔드를 빌드해요.', install };
}

function checkBuildTools(studio) {
  const kits = path.join(process.env['ProgramFiles(x86)'] ?? '', 'Windows Kits/10/Lib/*/um/x64/kernel32.lib');
  const sdk = globSync(kits.replaceAll('\\', '/')).length > 0;
  return {
    name: 'C++ 빌드 도구',
    found: studio?.name,
    problem: !sdk && 'Windows SDK가 없어요.',
    why: 'Rust가 Windows 프로그램을 만들 때 링커와 Windows SDK를 써요.',
    install:
      'https://visualstudio.microsoft.com/visual-cpp-build-tools/ 에서 받아 "C++를 사용한 데스크톱 개발"을 선택해 주세요.',
  };
}

function checkCMake(studio) {
  // Visual Studio에 함께 들어 있는 CMake는 PATH에 없어도 빌드 도구가 찾는다. Build Tools의 것은 찾지 못한다.
  const ide = studio && path.join(studio.path, 'Common7/IDE');
  const bundled = ide && path.join(ide, 'CommonExtensions/Microsoft/CMake/CMake/bin/cmake.exe');
  const about =
    output('cmake', '--version') ||
    (ide && existsSync(path.join(ide, 'devenv.exe')) ? output(bundled, '--version') : '');
  const found = /version (\d+\.\d+)/.exec(about)?.[1];
  const tooOld = found && atLeast(studio?.version ?? '0', '18') && !atLeast(found, '4.2');
  return {
    name: 'CMake',
    found,
    problem: tooOld && 'Visual Studio 2026에서는 4.2 이상이 필요해요.',
    why: '이 PC에서 말을 알아듣는 whisper.cpp를 빌드해요.',
    install: 'winget install -e --id Kitware.CMake',
    voiceOnly: true,
  };
}

function checkLibclang() {
  const drive = 'C:/Program Files*';
  const [found] = [
    ...(process.env.LIBCLANG_PATH ? [`${process.env.LIBCLANG_PATH.replaceAll('\\', '/')}/libclang.dll`] : []),
    `${drive}/LLVM/bin/libclang.dll`,
    `${drive}/Microsoft Visual Studio/*/*/VC/Tools/Llvm/{bin,x64/bin}/libclang.dll`,
  ].flatMap((pattern) => globSync(pattern));
  return {
    name: 'LLVM(libclang)',
    found,
    why: 'whisper.cpp의 C 헤더를 읽어서 Rust와 연결해요.',
    install: 'winget install -e --id LLVM.LLVM',
    voiceOnly: true,
  };
}

const studio = WINDOWS ? visualStudio() : null;
const checks = [
  checkNode(),
  checkRust(),
  ...(WINDOWS ? [checkBuildTools(studio), checkCMake(studio), checkLibclang()] : []),
];
const missing = checks.filter(({ found, problem }) => !found || problem);

for (const { name, found, problem, why, install } of checks) {
  if (found && !problem) {
    console.log(`[준비됨] ${name}: ${found}`);
  } else {
    console.log(`[필요함] ${name}: ${found ? `${found}. ${problem}` : '찾지 못했어요.'}`);
    console.log(`         쓰는 곳: ${why}`);
    console.log(`         설치:    ${install}`);
  }
}

if (!WINDOWS) {
  console.log('\nWindows가 아니어서 Node.js와 Rust만 확인했어요. 나머지는 docs/TESTING.md를 참고해 주세요.');
} else if (missing.length === 0) {
  console.log('\n모두 준비됐어요. npm run tauri dev 로 실행할 수 있어요.');
} else {
  console.log('\n설치한 뒤에는 터미널을 새로 열고 다시 확인해 주세요.');
  if (missing.every(({ voiceOnly }) => voiceOnly)) {
    console.log(
      '음성 인식을 빼고 먼저 실행할 수도 있어요. 나머지 기능은 그대로예요.\n  npm run tauri dev -- -- --no-default-features',
    );
  }
}
process.exitCode = missing.length === 0 ? 0 : 1;
