#!/usr/bin/env bash
# 사용자 설정과 마운트 권한 없이 실제 AppImage의 진입점과 등록/해제를 검사한다.
set -euo pipefail
root=$(realpath "${1:-dist}")
version=$(python3 tools/release_version.py check)
work=$(mktemp -d "${TMPDIR:-${RUNNER_TEMP:-$PWD/build}}/amigo-integration-XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
export HOME="$work" XDG_DATA_HOME="$work/share" XDG_CONFIG_HOME="$work/config" APPIMAGE_EXTRACT_AND_RUN=1
mkdir -p "$XDG_CONFIG_HOME"
echo '[Default Applications]' > "$XDG_CONFIG_HOME/mimeapps.list"
declare -A files
for app in Musician Player Instrument; do
    file="$work/Amigo 한글 100% $app.AppImage"
    install -m755 "$root/Amigo-$app-$version-x86_64.AppImage" "$file"
    files[$app]=$file
    [[ $("$file" --version) == "$version" ]]
    "$file" --integrate
    "$file" --integrate
    launcher="$XDG_DATA_HOME/applications/amigo-${app,,}-appimage.desktop"
    desktop-file-validate "$launcher"
    grep -Fq '100%%' "$launcher"
    # desktop-file-validate만으로는 GIO가 실행 파일을 찾지 못하는 문제를 감지하지 못한다.
    if command -v gio >/dev/null; then
        sed 's/ %F$/ --version/' "$launcher" > "$work/test.desktop"
        actual=$(timeout 15s gio launch "$work/test.desktop")
        [[ "$actual" == "$version" ]]
    fi
    grep -Fq 'Name[ko]=데스크톱 통합' "$launcher"
done
"${files[Musician]}" --mcp --version
cd "$XDG_DATA_HOME"
grep -q ' --enqueue %F' kio/servicemenus/amigo-player-appimage.desktop
grep -q 'AmigoEdit' kio/servicemenus/amigo-musician-appimage.desktop
grep -q 'audio/x-amigo-musician-module' applications/mimeinfo.cache
grep -q 'application/x-amigo-musician-playlist' applications/mimeinfo.cache
grep -q 'audio/x-amigo-musician-instruments' applications/mimeinfo.cache
test "$(cat "$XDG_CONFIG_HOME/mimeapps.list")" = '[Default Applications]'
"${files[Player]}" --unintegrate
test ! -f kio/servicemenus/amigo-player-appimage.desktop
grep -q 'audio/x-amigo-musician-module' applications/mimeinfo.cache
"${files[Instrument]}" --unintegrate
"${files[Musician]}" --unintegrate
test -z "$(find . -name '*-appimage.*' -print -quit)"
echo "Desktop integration OK"
