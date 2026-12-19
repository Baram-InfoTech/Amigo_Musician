#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(python3 tools/release_version.py sync)
python3 tools/file_associations.py --check
root=$PWD
metainfo=packaging/linux/studio.amigo.Musician.metainfo.xml
id=$(python3 -c 'from xml.etree import ElementTree; import sys; print(ElementTree.parse(sys.argv[1]).findtext("id"))' "$metainfo")
branch=25.08
arch=$(flatpak --default-arch)
target="$arch-unknown-linux-gnu"
source tools/desktop-features.sh
mkdir -p "$dist" "build/flatpak-$branch/target"
stage=$(mktemp -d "$root/build/flatpak-$branch/package-XXXXXXXX")
trap 'rm -rf -- "$stage"' EXIT

# Resolve the locked native dependencies first. The actual compilation runs offline in the SDK.
cargo fetch --locked --offline --target "$target" || cargo fetch --locked --target "$target"
registry="${CARGO_HOME:-$HOME/.cargo}/registry"
mkdir -p "$stage/cargo/registry"
cp -a --reflink=auto "$registry/cache" "$registry/index" "$stage/cargo/registry/"
app="$stage/app"
flatpak build-init "$app" "$id" org.freedesktop.Sdk org.freedesktop.Platform "$branch"
sdk=$(flatpak info --show-location "org.freedesktop.Sdk.Extension.rust-stable//$branch")
decoder="$root/build/openmpt-0.8.10.tar.gz"
bash tools/build-openmpt.sh fetch "$decoder"
flatpak build --bind-mount="/run/rust=$sdk/files" --bind-mount="/run/cargo=$stage/cargo" \
  --filesystem="$root:ro" --bind-mount="/run/target=$root/build/flatpak-$branch/target" \
  --build-dir="$root" --env=CARGO_HOME=/run/cargo --env=CARGO_TARGET_DIR=/run/target \
  --env=AMIGO_ACE_LEGO="${AMIGO_ACE_LEGO:-0}" --env=AMIGO_ACE_FLASH="${AMIGO_ACE_FLASH:-1}" --env=AMIGO_SUPPORT_EMAIL="${AMIGO_SUPPORT_EMAIL:-}" --env=PATH=/run/rust/bin:/app/bin:/usr/bin "$app" \
  bash -ec 'source tools/release-paths.sh
          source tools/desktop-features.sh
          bash tools/build-openmpt.sh linux build/openmpt-0.8.10.tar.gz /run/target/openmpt /app/lib "/app/share/licenses/$1"
          strip /app/lib/libopenmpt.so.0
          cargo build --offline --release --locked --bins "${amigo_features[@]}"
          install -Dm755 /run/target/release/amigo-musician /app/bin/amigo-musician
          install -Dm755 /run/target/release/amigo-player /app/bin/amigo-player
          install -Dm755 /run/target/release/amigo-instrument /app/bin/amigo-instrument
          install -Dm755 /run/target/release/amigo-mcp /app/bin/amigo-mcp
          strip /app/bin/amigo-musician /app/bin/amigo-player /app/bin/amigo-instrument /app/bin/amigo-mcp' sh "$id"
check_musician_build "$app/files/bin/amigo-musician"
share="$app/files/share"
bash tools/stage-ai.sh "$share/amigo-suite"
install -Dm644 "$metainfo" "$share/metainfo/$id.metainfo.xml"
python3 tools/release_contacts.py appstream "$share/metainfo/$id.metainfo.xml"
install -Dm644 packaging/linux/amigo-instrument.svg "$share/icons/hicolor/scalable/apps/$id.Instrument.svg"
install -Dm644 packaging/linux/amigo-player.svg "$share/icons/hicolor/scalable/apps/$id.Player.svg"
install -Dm644 packaging/linux/amigo-musician.svg "$share/icons/hicolor/scalable/apps/$id.svg"
install -Dm644 assets/amigo-musician.png "$share/icons/hicolor/256x256/apps/$id.png"
mkdir -p "$share/mime/packages"
python3 tools/file_associations.py --flatpak-mime "$share/mime/packages/$id.xml"
# Dolphin 최상위 메뉴는 선택 사항이다. 기본 설치에서는 아래의 파일 연결을 쓴다.
install -Dm644 packaging/linux/amigo-amm-flatpak.desktop "$share/kio/servicemenus/amigo-amm.desktop"
mkdir -p "$share/applications" "$share/licenses/$id"
sed "s/^Icon=.*/Icon=$id/" packaging/linux/amigo-musician.desktop > "$share/applications/$id.desktop"
sed "s/^Icon=.*/Icon=$id.Player/" packaging/linux/amigo-player.desktop > "$share/applications/$id.Player.desktop"
sed "s/^Icon=.*/Icon=$id.Instrument/" packaging/linux/amigo-instrument.desktop > "$share/applications/$id.Instrument.desktop"
# Flatpak이 자동으로 내보내는 ‘다른 앱으로 열기’ 전용 항목. 앱 시작 메뉴에는 숨긴다.
sed "s/^Icon=.*/Icon=$id.Player/" packaging/linux/amigo-enqueue.desktop > "$share/applications/$id.Queue.desktop"
desktop-file-validate "$share/applications/"*.desktop
install -m644 assets/libFLAC-LICENSE.txt assets/FluidR3-LICENSE.txt assets/Korean-font-LICENSE.txt assets/fonts/Unifont-OFL.txt assets/fonts/Bravura-LICENSE.txt "$share/licenses/$id/"
# build-bundle은 MetaInfo 원본과 별도로 이 경로의 카탈로그와 아이콘을 번들에 넣는다.
# 호스트의 AppStream 버전과 이미지 로더에 의존하지 않고 빌드에 사용한 SDK에서 아이콘을 처리한다.
flatpak build "$app" appstreamcli compose --no-net --components="$id" --origin="$id" --prefix=/ \
  --print-report=full --result-root=/app --data-dir=/app/share/app-info/xmls \
  --icons-dir=/app/share/app-info/icons/flatpak /app
test -s "$share/app-info/xmls/$id.xml.gz"
test -s "$share/app-info/icons/flatpak/64x64/$id.png"
# AML 옆의 곡과 연결된 AMI를 읽는다. 홈 밖으로 옮긴 XDG 폴더도 읽기 전용으로 연다.
# 로컬 번들은 기존의 홈 읽기 동작을 유지한다. 스토어 검토용은 지정한 미디어 경로만 연다.
permissions=(--filesystem=xdg-download:ro --filesystem=xdg-music:ro --filesystem=xdg-documents:ro)
if [[ "${AMIGO_FLATPAK_PROFILE:-local}" == store ]]; then
    permissions+=(--device=dri --device=input)
else
    permissions+=(--filesystem=home:ro --device=all)
fi
flatpak build-finish --metadata="X-Amigo=version=$version" --command=amigo-musician --share=ipc --share=network --socket=wayland \
  "${permissions[@]}" \
  --socket=fallback-x11 --socket=pulseaudio "$app"
python3 tools/public_source.py --check-payload "$app/files"
flatpak build-export "$stage/repo" "$app" stable
file="amigo-suite-$version-$arch.flatpak"
flatpak build-bundle --runtime-repo=https://flathub.org/repo/flathub.flatpakrepo "$stage/repo" "$stage/$file" "$id" stable
python3 tools/release_version.py check --expect "$version" > /dev/null
mv -f "$stage/$file" "$dist/$file"
echo "$dist/$file"
