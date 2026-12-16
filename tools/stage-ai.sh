#!/usr/bin/env bash
# 사용자 설정은 건드리지 않고, 배포할 스킬과 연결 안내만 복사한다.
set -euo pipefail
dest=${1:?missing package data directory}
for path in SKILL.md agents/openai.yaml references/arranging.md; do
    asset="skills/amigo-musician/$path"
    install -Dm644 "$asset" "$dest/$asset"
done
for doc in ai-integration.md file-formats.md amm-ami-format.md aml-format.md amr-format.md module-conversion.md; do
    install -Dm644 "docs/$doc" "$dest/docs/$doc"
done
