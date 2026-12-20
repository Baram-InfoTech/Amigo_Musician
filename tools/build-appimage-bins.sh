#!/usr/bin/env bash
# 컨테이너에는 소스와 공개 크레이트 캐시만 읽기 전용으로 연결한다.
set -euo pipefail
cd "$(dirname "$0")/.."
target=x86_64-unknown-linux-gnu
cargo fetch --locked --target "$target"
bash tools/build-openmpt.sh fetch "$PWD/build/openmpt-0.8.10.tar.gz"
docker build -t amigo-appimage:bullseye - < packaging/appimage/Dockerfile
mkdir -p build/appimage
args=()
for item in Cargo.toml Cargo.lock build.rs src runtime LICENSE docs skills android/native android/assets assets tools packaging build/openmpt-0.8.10.tar.gz; do
    args+=(-v "$PWD/$item:/src/$item:ro")
done
for item in cache index; do
    args+=(-v "${CARGO_HOME:-$HOME/.cargo}/registry/$item:/tmp/cargo/registry/$item:ro")
done
if ! docker info --format '{{json .SecurityOptions}}' | grep -q rootless; then
    args+=(--user "$(id -u):$(id -g)")
fi
docker run --rm --network none --cap-drop ALL --security-opt=no-new-privileges \
    "${args[@]}" -v "$(rustc --print sysroot):/rust:ro" -v "$PWD/build/appimage:/out" \
    -e AMIGO_SUPPORT_EMAIL -e JOBS="${JOBS:-6}" -e CARGO_TARGET_DIR=/out/target \
    amigo-appimage:bullseye bash -euc '
        source tools/release-paths.sh
        export RUSTFLAGS="$RUSTFLAGS -C link-arg=-Wl,-rpath,\$ORIGIN/../lib"
        cargo build --locked --offline --release --bins --features ace-flash -j "$JOBS"
        bash tools/build-openmpt.sh linux build/openmpt-0.8.10.tar.gz /out/decoder /out/lib /out/licenses
        for app in musician player instrument mcp; do
            install -D -s /out/target/release/amigo-$app /out/bin/amigo-$app
        done
        strip --strip-unneeded /out/lib/libopenmpt.so.0
    '
