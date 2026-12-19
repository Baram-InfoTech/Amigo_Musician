#!/usr/bin/env bash
# Valve의 SDK와 호스트의 Rust 툴체인을 조합한다. Steam 로그인 정보와 서명키는 공유하지 않는다.
set -euo pipefail
cd "$(dirname "$0")/.."
image=${AMIGO_STEAMRT_IMAGE:-amigo/steamrt4-sdk:4.0.20261110.268882}
mode=${1:-check}
case "$mode" in
    check|build) ;;
    *) echo "Usage: bash tools/steamrt4-docker.sh [check|build]" >&2; exit 2 ;;
esac
toolchain=$(rustc --print sysroot)
registry="${CARGO_HOME:-$HOME/.cargo}/registry"
mounts=()
for path in Cargo.toml Cargo.lock release.toml build.rs LICENSE src runtime assets packaging tools skills docs \
            android/assets android/AndroidManifest.xml android/native engines/packages/unity/package.json \
            engines/unreal/Plugins/AmigoAudio/AmigoAudio.uplugin; do
    mounts+=(--mount "type=bind,source=$PWD/$path,target=/work/$path,readonly")
done
# 캐시의 crates.io 인덱스와 배포 아카이브만 사용한다. Cargo의 인증 파일은 노출하지 않는다.
for part in index cache; do
    mounts+=(--mount "type=bind,source=$registry/$part,target=/tmp/cargo/registry/$part,readonly")
done
if [[ $mode == build ]]; then
    # 검증용 depot도 호스트에서 지정한 출력 폴더 안에만 만든다.
    source tools/desktop-features.sh
    mkdir -p build/steamrt4 "$dist"
    host_dist=$(realpath "$dist")
    container_dist=/work/dist
    if [[ $desktop_feature != ace-flash ]]; then
        container_dist="/work/build/local-packages/${desktop_feature:-minimal}"
    fi
    bash tools/build-openmpt.sh fetch "$PWD/build/openmpt-0.8.10.tar.gz"
    mounts+=(--mount "type=bind,source=$PWD/build/openmpt-0.8.10.tar.gz,target=/work/build/openmpt-0.8.10.tar.gz,readonly"
             --mount "type=bind,source=$PWD/build/steamrt4,target=/work/build/steamrt4"
             --mount "type=bind,source=$host_dist,target=$container_dist")
fi
# rootless Docker의 컨테이너 root는 호스트에서 현재 사용자로 대응된다.
identity=(--user "$(id -u):$(id -g)")
if docker info --format '{{json .SecurityOptions}}' | grep -q rootless; then identity=(); fi
docker run --rm --network=none --cap-drop=ALL --security-opt=no-new-privileges \
    "${identity[@]}" "${mounts[@]}" --mount "type=bind,source=$toolchain,target=/rust,readonly" \
    -w /work -e CARGO_HOME=/tmp/cargo -e CARGO_NET_OFFLINE=true -e HOME=/tmp -e AMIGO_ACE_LEGO -e AMIGO_ACE_FLASH -e AMIGO_SUPPORT_EMAIL \
    -e PYTHONDONTWRITEBYTECODE=1 -e CARGO_BUILD_JOBS="${JOBS:-6}" \
    "$image" /bin/bash -ec '
        source /etc/os-release
        [[ $ID == steamrt && $VERSION_CODENAME == steamrt4 && $VARIANT == SDK ]]
        export PATH="/rust/bin:$PATH"
        echo "$PRETTY_NAME / $BUILD_ID"
        cargo --version
        if [[ $1 == check ]]; then
            export CARGO_TARGET_DIR=/tmp/target
            source tools/release-paths.sh
            source tools/desktop-features.sh
            cargo check --locked --bins "${amigo_features[@]}" --target x86_64-unknown-linux-gnu
        else
            bash tools/package-steam-linux.sh
        fi
    ' bash "$mode"
