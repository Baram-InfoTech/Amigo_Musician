#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
maintainer_email=$(python3 tools/release_contacts.py deb-maintainer)
# 배포 주소는 Debian 메타데이터에만 필요하다.
unset AMIGO_PUBLISH_EMAIL
version=$(python3 tools/release_version.py sync)
python3 tools/file_associations.py --check
root="$PWD"
source tools/release-paths.sh
source tools/desktop-features.sh
mkdir -p "$dist"
stage=$(mktemp -d "$dist/.deb-XXXXXXXX")
trap 'rm -rf -- "$stage"' EXIT

# 같은 버전으로 만든 Steam Runtime 4 빌드를 재사용할 때도 패키지 의존성은 다시 계산한다.
if [[ $# == 2 && $1 == --from-steamrt4 ]]; then
    bin=$(realpath "$2")
    [[ $(basename "$bin") == "amigo-suite-$version-steamrt4-"* && $(dpkg --print-architecture) == amd64 ]]
    command -v patchelf >/dev/null
    grep -aFq -- "$AMIGO_SUPPORT_EMAIL" "$bin/amigo-musician" || { echo "Contact mismatch" >&2; exit 1; }
elif [[ $# == 0 ]]; then
    cargo build --release --locked --bins "${amigo_features[@]}"
    metadata=$(cargo metadata --format-version 1 --no-deps --locked)
    bin=$(python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])' <<< "$metadata")/release
else
    echo "Usage: $0 [--from-steamrt4 DEPOT]" >&2
    exit 2
fi
arch=$(dpkg-architecture -qDEB_HOST_ARCH)
pkg=amigo-suite
musician=amigo-musician
tree="$stage/$pkg"
bash tools/stage-deb.sh "$tree" "$bin" "${1:-}"
strip --strip-unneeded "$tree/usr/bin/"{amigo-musician,amigo-player,amigo-instrument,amigo-mcp}
mkdir -p "$tree/DEBIAN" "$stage/debian"
# dpkg-shlibdeps uses the host distribution's symbol/version tables.
cat > "$stage/debian/control" <<EOF
Source: $pkg
Maintainer: Baram InfoTech LLC. <$maintainer_email>

Package: $pkg
Architecture: any
Description: Sample instrument studio
EOF
deps=$(cd "$stage" && dpkg-shlibdeps -O -e"$tree/usr/bin/$musician" -e"$tree/usr/bin/amigo-player" -e"$tree/usr/bin/amigo-instrument" -e"$tree/usr/bin/amigo-mcp")
cat > "$tree/DEBIAN/control" <<EOF
Package: $pkg
Version: $version-1
Architecture: $arch
Section: sound
Priority: optional
Maintainer: Baram InfoTech LLC. <$maintainer_email>
Installed-Size: $(du -sk "$tree/usr" | cut -f1)
Depends: ${deps#shlibs:Depends=}, libopenmpt0t64 | libopenmpt0, libegl1, libgl1, libxkbcommon0, libxkbcommon-x11-0, libx11-6, libxcb1, libwayland-client0, xdg-desktop-portal
Recommends: pulseaudio-utils
Description: Amigo Suite - Musician, Instrument and Player
 Build sample instruments, record MIDI and phone controllers, and edit scores.
 Includes the optional Musician MCP server and companion skill.
 Optional local generation with ACE Music (https://acemusic.ai).
 Models are downloaded separately after consent.
EOF
filename="${pkg}_${version}-1_${arch}.deb"
python3 tools/public_source.py --check-payload "$tree"
dpkg-deb --root-owner-group --build "$tree" "$stage/$filename"
test "$(dpkg-deb -f "$stage/$filename" Maintainer)" = "Baram InfoTech LLC. <$maintainer_email>"
python3 tools/release_version.py check --expect "$version" > /dev/null
mv -f -- "$stage/$filename" "$dist/$filename"
echo "$dist/$filename"
