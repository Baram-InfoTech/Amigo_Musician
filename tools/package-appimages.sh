#!/usr/bin/env bash
# Linux x86-64용 Type 2 AppImage. 세 앱은 같은 빌드에서 필요한 파일만 선택한다.
set -euo pipefail
cd "$(dirname "$0")/.."
[[ $(uname -sm) == "Linux x86_64" ]]
version=$(python3 tools/release_version.py check)
python3 tools/file_associations.py --check
source tools/desktop-features.sh
[[ $desktop_feature == ace-flash ]]
out="$PWD/build/appimage"
mkdir -p "$out" "$dist"
# continuous 주소는 같은 버전도 바뀔 수 있다. 고정 릴리스와 해시를 함께 사용한다.
fetch() {
    local file="$out/$1"
    if [[ ! -f $file ]]; then
        curl -fsSL --retry 3 "$2" -o "$file.part"
        echo "$3  $file.part" | sha256sum -c -
        mv "$file.part" "$file"
    fi
    echo "$3  $file" | sha256sum -c -
}
fetch runtime https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64 \
    2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
fetch runtime-LICENSE https://raw.githubusercontent.com/AppImage/type2-runtime/dd6cebedcbddde9c82f89b011e8e1d40b6e43868/LICENSE \
    aa154fc9070614bbe7921f89db11efd1dba7a1f3a41685958110e2230f9c0ca1
bash tools/build-appimage-bins.sh
check_musician_build "$out/bin/amigo-musician"
stage=$(mktemp -d "${TMPDIR:-$out}/amigo-appimage-XXXXXXXX")
trap 'rm -rf -- "$stage"' EXIT
for name in Musician Player Instrument; do
    app=amigo-${name,,}
    dir="$stage/$name.AppDir"
    licenses="$dir/usr/share/licenses/$app"
    image="$stage/Amigo-$name-$version-x86_64.AppImage"
    mkdir -p "$dir/usr/bin" "$licenses"
    install -m755 packaging/appimage/AppRun "$dir/"
    install -m644 packaging/appimage/desktop.py "packaging/linux/$app."{desktop,svg} "$dir/"
    install -m644 packaging/linux/amigo-musician.xml "$dir/mime.xml"
    # AppDir 루트에는 실행용 .desktop 파일 하나만 둔다.
    install -m644 packaging/linux/amigo-amm.desktop "$dir/usr/actions.desktop"
    printf '%s\n' "$app" > "$dir/app-name"
    printf '%s\n' "$version" > "$dir/version"
    ln -s "$app.svg" "$dir/.DirIcon"
    desktop-file-validate "$dir/$app.desktop"
    install -m755 "$out/bin/$app" "$dir/usr/bin/"
    install -m644 LICENSE MUSIC.md assets/licenses/*.txt assets/*LICENSE.txt assets/fonts/*.txt \
        android/assets/vendor/{zip,fzstd}-LICENSE.txt "$out/runtime-LICENSE" "$licenses/"
    case $name in
        Musician)
            install -m755 "$out/bin/amigo-mcp" "$dir/usr/bin/"
            bash tools/stage-ai.sh "$dir/usr/share/amigo-suite" ;;
        Player)
            install -Dm755 "$out/lib/libopenmpt.so.0" "$dir/usr/lib/libopenmpt.so.0"
            install -m644 "$out/licenses/OpenMPT-LICENSE.txt" "$licenses/"
            readelf -d "$dir/usr/bin/$app" | grep -F '[$ORIGIN/../lib]' >/dev/null ;;
    esac
    python3 tools/public_source.py --check-payload "$dir"
    mksquashfs "$dir" "$image.squashfs" -comp zstd -b 1M -all-root -noappend -no-xattrs -no-progress -quiet
    cat "$out/runtime" "$image.squashfs" > "$image"
    chmod 755 "$image"
    [[ $(APPIMAGE_EXTRACT_AND_RUN=1 "$image" --version) == "$version" ]]
done
python3 tools/release_version.py check --expect "$version"
install -m755 "$stage/"*.AppImage "$dist/"
