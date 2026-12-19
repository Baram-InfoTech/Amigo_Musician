#!/usr/bin/env bash
# Steam Linux Runtime 4 SDK 안에서 실행한다. 호스트의 glibc와 빌드 캐시가 섞이지 않게 한다.
set -euo pipefail
cd "$(dirname "$0")/.."
if ! (source /etc/os-release && [[ ${ID:-} == steamrt && ${VERSION_CODENAME:-} == steamrt4 && ${VARIANT:-} != Platform ]]) ||
   [[ $(uname -m) != x86_64 ]]; then
    echo "Steam Runtime 4 SDK (x86_64) 안에서 make steam-linux를 실행하세요." >&2
    exit 1
fi

version=$(python3 tools/release_version.py check)
work="$PWD/build/steamrt4"
target=x86_64-unknown-linux-gnu
export CARGO_TARGET_DIR="$work/target"
# libopenmpt는 플레이어가 실행 중에 여는 라이브러리다. 전역 검색 경로는 바꾸지 않는다.
export RUSTFLAGS='-C link-arg=-Wl,-rpath,$ORIGIN/lib'
archive="$PWD/build/openmpt-0.8.10.tar.gz"
bash tools/build-openmpt.sh fetch "$archive"
source tools/release-paths.sh
source tools/desktop-features.sh
cargo build --release --locked --bins "${amigo_features[@]}" --target "$target"

# 매번 빈 디렉터리에서 시작해 이전 빌드의 샘플이나 사용자 파일이 섞이지 않게 한다.
mkdir -p "$dist"
depot=$(mktemp -d "$dist/amigo-suite-$version-steamrt4-XXXXXXXX")
notices="$depot/licenses"
bash tools/build-openmpt.sh linux "$archive" "$work/openmpt" "$depot/lib" "$notices"
strip --strip-unneeded "$depot/lib/libopenmpt.so.0"
for name in amigo-musician amigo-player amigo-instrument amigo-mcp; do
    install -m755 "$CARGO_TARGET_DIR/$target/release/$name" "$depot/$name"
    strip --strip-unneeded "$depot/$name"
done
check_musician_build "$depot/amigo-musician"
readelf -d "$depot/amigo-player" | grep -F '[$ORIGIN/lib]' >/dev/null
for file in "$depot"/amigo-* "$depot/lib/libopenmpt.so.0"; do
    deps=$(LC_ALL=C ldd "$file")
    if [[ $deps == *"not found"* ]]; then
        printf '%s\n%s\n' "$file" "$deps" >&2
        exit 1
    fi
done
install -m644 LICENSE assets/licenses/*.txt assets/*LICENSE.txt assets/fonts/*.txt \
    android/assets/vendor/{zip,fzstd}-LICENSE.txt "$notices/"
bash tools/stage-ai.sh "$depot/share/amigo-suite"
python3 tools/public_source.py --check-payload "$depot"
python3 tools/release_version.py check --expect "$version" >/dev/null
echo "Steam Linux depot: $depot"
