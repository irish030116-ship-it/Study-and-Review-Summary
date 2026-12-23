#!/usr/bin/env bash
# 명령을 실행하고 결과를 GitHub 주석으로 남긴다.
#
#   run.sh [--show] "이름" 명령...
#
# 전체 로그를 열지 않아도 무엇이 통과했고 무엇이 왜 실패했는지 볼 수 있게 한다.
# `--show`를 주면 통과했을 때도 출력을 모두 남긴다.
set -uo pipefail

show=
if [ "$1" = --show ]; then
  show=1
  shift
fi
title=$1
shift
log=$(mktemp)

"$@" 2>&1 | tee "$log"
status=${PIPESTATUS[0]}

# 주석 문법에 맞게 특수 문자를 바꾼다. 색 코드는 지운다.
escape() {
  sed -e 's/\x1b\[[0-9;]*[A-Za-z]//g' -e 's/%/%25/g' -e 's/\r//g' | awk '{ printf "%s%%0A", $0 }'
}

if [ "$status" -eq 0 ]; then
  if [ -n "$show" ]; then
    summary=$(tail -n 200 "$log" | escape)
  else
    # 주석은 길면 뒤가 잘리므로 합계를 먼저 적는다.
    summary=$({
      grep -E '^ *# (pass|fail|skipped|참고)' "$log"
      grep -E '^test result|^ *(Tests|Test Files) |^ok |Finished|finished' "$log"
    } | head -n 100 | escape)
  fi
  echo "::notice title=통과: $title::${summary:-성공}"
else
  details=$({
    {
      # 실패한 실제 앱 테스트와 그 까닭. 까닭은 여러 줄일 수 있다.
      awk '/^  [A-Za-z_]+:/ { why = /^  error:/ } /^  \.\.\./ { why = 0 } /^not ok|^ *# 참고/ || why' "$log"
      # 컴파일러와 Rust 테스트의 오류
      grep -nE '^(error|warning)(\[|:)|^Error:|panicked|FAILED' "$log"
    } | head -n 150
    echo '--- 마지막 출력 ---'
    tail -n 60 "$log"
  } | cut -c 1-400 | escape)
  echo "::error title=실패: $title::$details"
fi
exit "$status"
