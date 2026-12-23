#!/bin/bash
# 배포용 빌드에서 음성 인식기(whisper.cpp)가 최적화되었는지 확인한다.
# 최적화 옵션이 빠져도 빌드와 인식은 되고 아주 느려지기만 해서, 이렇게 보지 않으면 알아채기 어렵다.
set -euo pipefail
project=$(find target/release/build -name ggml-cpu.vcxproj -print -quit)
options=$(tr -d '\r' < "$project" | sed -n "/ItemDefinitionGroup.*'Release|x64'/,/<\/ItemDefinitionGroup>/p")
grep -oE '<(Optimization|EnableEnhancedInstructionSet|RuntimeLibrary)>[^<]+' <<< "$options"
grep -q '<Optimization>MaxSpeed<' <<< "$options"
