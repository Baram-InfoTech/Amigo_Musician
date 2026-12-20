#!/usr/bin/env bash
# 직접 만드는 DEB와 Launchpad 빌드의 설치 파일·실행 옵션을 동일하게 유지한다.
set -euo pipefail
tree=${1:?package root}
bin=${2:?binary directory}
pkg=amigo-suite
source tools/desktop-features.sh
musician=amigo-musician
doc="$tree/usr/share/doc/$pkg"
for program in "$musician" amigo-player amigo-instrument amigo-mcp; do
    file="$tree/usr/bin/$program"
    install -Dm755 "$bin/$program" "$file"
    if [[ ${3:-} == --from-steamrt4 ]]; then
        # DEB는 시스템의 libopenmpt를 사용한다. Steam 전용 $ORIGIN/lib 검색 경로를 남기지 않는다.
        patchelf --remove-rpath "$file"
    fi
done
check_musician_build "$tree/usr/bin/$musician"
bash tools/stage-ai.sh "$tree/usr/share/$pkg"
install -Dm644 packaging/linux/amigo-instrument.desktop "$tree/usr/share/applications/amigo-instrument.desktop"
desktop-file-validate "$tree/usr/share/applications/amigo-instrument.desktop"
install -Dm644 packaging/linux/amigo-player.desktop "$tree/usr/share/applications/amigo-player.desktop"
desktop-file-validate "$tree/usr/share/applications/amigo-player.desktop"
install -Dm644 "packaging/linux/$musician.desktop" "$tree/usr/share/applications/$musician.desktop"
desktop-file-validate "$tree/usr/share/applications/$musician.desktop"
install -Dm644 packaging/linux/amigo-instrument.svg "$tree/usr/share/icons/hicolor/scalable/apps/amigo-instrument.svg"
install -Dm644 packaging/linux/amigo-player.svg "$tree/usr/share/icons/hicolor/scalable/apps/amigo-player.svg"
install -Dm644 "packaging/linux/$musician.svg" "$tree/usr/share/icons/hicolor/scalable/apps/$musician.svg"
install -Dm644 "packaging/linux/$musician.xml" "$tree/usr/share/mime/packages/$musician.xml"
install -Dm644 packaging/linux/amigo-amm.desktop "$tree/usr/share/kio/servicemenus/amigo-amm.desktop"
install -Dm644 assets/libFLAC-LICENSE.txt "$doc/FLAC-LICENSE.txt"
install -Dm644 assets/FluidR3-LICENSE.txt "$doc/FluidR3-LICENSE.txt"
install -Dm644 assets/fonts/Unifont-OFL.txt "$doc/Unifont-OFL.txt"
install -Dm644 assets/fonts/Bravura-LICENSE.txt "$doc/Bravura-LICENSE.txt"
install -Dm644 assets/Korean-font-LICENSE.txt "$doc/Korean-font-LICENSE.txt"
install -Dm644 LICENSE "$doc/copyright"
install -m644 README.md MUSIC.md assets/licenses/*.txt android/assets/vendor/{zip,fzstd}-LICENSE.txt "$doc/"
