#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(python3 tools/release_version.py sync)
root=$PWD
source tools/release-paths.sh
target=x86_64-pc-windows-gnu
source tools/desktop-features.sh
mkdir -p "$dist"
stage=$(mktemp -d "$dist/.msi-XXXXXXXX")
trap 'rm -rf -- "$stage"' EXIT
metadata=$(cargo metadata --locked --no-deps --format-version=1)
target_dir=$(python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])' <<<"$metadata")
product_code=$(python3 -c 'import sys,uuid; print(uuid.uuid5(uuid.UUID("9d0d338b-8e76-4825-a559-5776d80a54c3"), "x64/"+sys.argv[1]))' "$version")

bash tools/stage-ai.sh "$stage"
cp packaging/windows/amigo-{musician,instrument,player}.ico "$stage/"
python3 tools/file_associations.py --wix "$stage/amigo-musician.wxs"
cargo build --locked --release --target "$target" --bins "${amigo_features[@]}"
install -m755 "$target_dir/$target/release/"{amigo-musician,amigo-player,amigo-instrument,amigo-mcp}.exe "$stage/"
x86_64-w64-mingw32-strip "$stage/"{amigo-musician,amigo-player,amigo-instrument,amigo-mcp}.exe
check_musician_build "$stage/amigo-musician.exe"
cp assets/libFLAC-LICENSE.txt "$stage/FLAC-LICENSE.txt"
cp assets/FluidR3-LICENSE.txt assets/Korean-font-LICENSE.txt assets/fonts/Unifont-OFL.txt assets/fonts/Bravura-LICENSE.txt "$stage/"
decoder="$root/build/openmpt-0.8.10.tar.gz"
bash tools/build-openmpt.sh fetch "$decoder"
bash tools/build-openmpt.sh windows "$decoder" "$root/build/openmpt-windows" "$stage"
x86_64-w64-mingw32-strip "$stage/libopenmpt.dll"
file="amigo-suite-$version-x64.msi"
python3 tools/public_source.py --check-payload "$stage"
(cd "$stage" && wixl -a x64 -D "Version=$version" -D "ProductCode=$product_code" -o "$file" amigo-musician.wxs)
python3 packaging/windows/installer-ui.py "$stage/$file"
# MSI에 들어간 실제 설치 트리로 포터블 ZIP을 만든다. 두 배포본의 구성은 항상 같다.
portable="amigo-suite-$version-windows-x64-portable.zip"
mkdir "$stage/extracted"
msiextract -C "$stage/extracted" "$stage/$file" > /dev/null
exe=$(find "$stage/extracted" -type f -name 'amigo-musician.exe' -print -quit)
test -n "$exe"
cp -a "$(dirname "$exe")" "$stage/Amigo Suite"
install -m644 LICENSE "$stage/Amigo Suite/LICENSE.txt"
python3 tools/public_source.py --check-payload "$stage/Amigo Suite"
(cd "$stage" && zip -qr "$portable" "Amigo Suite")
python3 tools/release_version.py check --expect "$version" > /dev/null
mv -f "$stage/$file" "$dist/$file"
mv -f "$stage/$portable" "$dist/$portable"
echo "$dist/$file"
echo "$dist/$portable"
