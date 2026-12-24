#!/usr/bin/env bash
# 한 러너는 한 플랫폼만 담당한다. 키와 릴리스 쓰기 권한은 이 단계에 전달하지 않는다.
set -euo pipefail
target=$1
work=${RUNNER_TEMP:?}
make version-check
mkdir -p build dist
apt_install() {
    sudo apt-get update -qq
    sudo apt-get install -y --no-install-recommends "$@"
}
android_tools() {
    local ndk_version=29.0.14206865
    export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/$ndk_version"
    export ANDROID_NDK_ROOT="$ANDROID_NDK_HOME"
    "$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager" "ndk;$ndk_version" 'build-tools;36.0.0' 'platforms;android-36'
}
if [[ $target != handbook ]]; then
    rustup toolchain install "$RUSTUP_TOOLCHAIN" --profile minimal
fi
case "$target" in
    deb|tests)
        apt_install libasound2-dev libudev-dev libopenmpt0t64 dpkg-dev desktop-file-utils libwayland-dev
        if [[ $target == deb ]]; then
            make deb
        else
            python3 tools/public_source.py "$work/source.zip"
            python3 -m pip install numpy
            python3 -m unittest discover -s tools/tests
            python3 -m unittest discover -s engines/tests -p test_plugin_packages.py
            # 물리 출력 장치가 없는 러너에서만 ALSA 기본 PCM을 가상 장치에 연결한다.
            printf '%s\n' 'pcm.!default { type null }' > "$work/asound.conf"
            ALSA_CONFIG_PATH="$work/asound.conf" cargo test --workspace --locked
        fi
        exit ;;
    appimage)
        apt_install squashfs-tools desktop-file-utils shared-mime-info libglib2.0-bin
        make appimage
        bash tools/test-appimages.sh dist
        exit ;;
    flatpak)
        # build-export는 SDK 밖에서 GdkPixbuf로 아이콘을 다시 읽는다.
        apt_install flatpak desktop-file-utils librsvg2-common python3-gi gir1.2-gdkpixbuf-2.0
        /usr/bin/python3 - packaging/linux/amigo-{instrument,musician,player}.svg <<'PY'
import sys
import gi
gi.require_version("GdkPixbuf", "2.0")
from gi.repository import GdkPixbuf
for path in sys.argv[1:]:
    GdkPixbuf.Pixbuf.new_from_file_at_scale(path, 64, 64, True)
    print("SVG OK:", path)
PY
        flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
        flatpak install --user -y --noninteractive flathub org.freedesktop.{Platform,Sdk,Sdk.Extension.rust-stable}//25.08
        make flatpak
        exit ;;
    msi)
        apt_install g++-mingw-w64-x86-64-posix gcc-mingw-w64-x86-64-posix wixl msitools
        rustup target add x86_64-pc-windows-gnu
        make msi
        exit ;;
    apk-unsigned)
        android_tools
        rustup target add armv7-linux-androideabi aarch64-linux-android i686-linux-android x86_64-linux-android
        make apk-unsigned
        exit ;;
    handbook)
        python3 tools/build-guide.py --publish
        npm install --ignore-scripts --prefix "$work/test" playwright@1.63.0
        NODE_PATH="$work/test/node_modules" node tools/test-guide.cjs build/musician-guide "" "$(command -v google-chrome)"
        (cd build && python3 -m zipfile -c ../dist/amigo-handbook.zip musician-guide)
        exit ;;
esac

# 일반 설치판의 엔진 패키지는 에디터와 상용 SDK 없이 빌드한다.
git clone --depth 1 --branch godot-4.5-stable https://github.com/godotengine/godot-cpp.git build/amm-godot-cpp
test "$(git -C build/amm-godot-cpp rev-parse HEAD)" = e83fd0904c13356ed1d4c3d09f8bb9132bdc6b77
trip=$(PYTHONPATH=tools python3 -c 'import sys, amm_engine_targets as a
t = a.TARGETS[sys.argv[1]]
print(a.triples_for(t, t.os=="windows")[0])' "$target")
rustup target add "$trip"
cargo fetch --locked
extra=()
case "$target" in
    linux-*)
        # 대상 glibc를 명시해 러너 OS 업데이트로 최소 요구 버전이 올라가지 않게 한다.
        echo 'ziglang==0.14.1 --hash=sha256:6eb9d4d759b292c83810dbee2e9e8e3fbfbf01d864e6e9811bae711fd74e1c2f' > "$work/zig.txt"
        python3 -m pip install --target "$work/zig" --require-hashes -r "$work/zig.txt"
        case "$target" in
            linux-x86_64) zig=x86_64-linux-gnu.2.28 ;;
            linux-arm64) zig=aarch64-linux-gnu.2.28 ;;
            linux-x86_32) zig=x86-linux-gnu.2.31 ;;
            linux-rv64) zig=riscv64-linux-gnu.2.31 ;;
            linux-arm32) zig=arm-linux-gnueabihf.2.31 ;;
        esac
        key=${trip//-/_}
        for tool in cc c++; do
            # cc-rs가 추가하는 Rust 트리플은 Zig의 대상 표기와 다르다.
            cat > "$work/$tool" <<WRAPPER
#!/usr/bin/env bash
args=()
for a in "\$@"; do
    # Zig가 지원하지 않는 GNU ld 전용 옵션만 제외한다. 컴파일 최적화는 유지한다.
    [[ \$a == --target=* || \$a == -Wl,--fix-cortex-a53-843419 || \$a == -Wl,-O1 ]] || args+=("\$a")
done
exec "$work/zig/ziglang/zig" "$tool" -target "$zig" -fno-sanitize=all "\${args[@]}"
WRAPPER
            chmod +x "$work/$tool"
        done
        export "CC_$key=$work/cc" "CXX_$key=$work/c++" "AR_$key=$(command -v llvm-ar || command -v llvm-ar-18)"
        ;;
    windows-*)
        archive=llvm-mingw-20261215-ucrt-ubuntu-22.04-x86_64
        curl -fsSL --retry 3 "https://github.com/mstorsjo/llvm-mingw/releases/download/20261215/$archive.tar.xz" -o "$work/sdk.tar.xz"
        echo "7f4e94c4c3a22644d55d161c15c3c0cb4aae2373a83af87e460bb8c0af7058be  $work/sdk.tar.xz" | sha256sum -c -
        tar -C "$work" -xf "$work/sdk.tar.xz"
        extra=(--llvm-mingw "$work/$archive")
        ;;
    android-*) android_tools ;;
    web)
        git clone --depth 1 --branch 4.0.20 https://github.com/emscripten-core/emsdk.git "$work/emsdk"
        test "$(git -C "$work/emsdk" rev-parse HEAD)" = e4fe26ef59168ff44f4c23c466e497bf60b3411e
        "$work/emsdk/emsdk" install 4.0.20
        "$work/emsdk/emsdk" activate 4.0.20
        source "$work/emsdk/emsdk_env.sh"
        ;;
    *) exit 2 ;;
esac
python3 tools/prepare-amm-engines.py --target "$target" "${extra[@]}" --jobs "$JOBS" --bundle "build/native-$target.zip"
if [[ $target == linux-x86_64 ]]; then
    lib=engines/unity/Assets/Plugins/x86_64
    cc engines/tests/pcm_smoke.c -Iruntime/include -L"$lib" -lamm_runtime -o build/pcm-smoke
    LD_LIBRARY_PATH="$lib" build/pcm-smoke examples/first-light.amm
fi
