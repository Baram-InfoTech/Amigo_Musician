#!/usr/bin/env bash
# Build both native decoders and their JNI adapter for the unified APK.
set -euo pipefail
cd "$(dirname "$0")/.."
python3 tools/release_version.py sync > /dev/null
root=$PWD
source tools/release-paths.sh
sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Android/Sdk}}
ndk=${ANDROID_NDK_HOME:-$sdk/ndk/29.0.14206865}
toolchain="$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin"
work="$root/android/build/player"
archive="$root/build/openmpt-0.8.10.tar.gz"
out=$1
mkdir -p "$work/source" "$out/lib" "$out/licenses"
bash tools/build-openmpt.sh fetch "$archive"
tar -xzf "$archive" --strip-components=1 -C "$work/source"
# OpenMPT 0.8.10에 포함된 stb_vorbis의 크기 검사를 각각 독립된 컴파일 조건으로 둔다.
# 검증된 원본 압축 파일은 그대로 두고 빌드 복사본만 수정한다.
sed -i 's/typedef char stb_vorbis_float_size_test\[sizeof(float)==4 && sizeof(int) == 4\];/typedef char stb_vorbis_float_size_test[sizeof(float) == 4 ? 1 : -1];\n   typedef char stb_vorbis_int_size_test[sizeof(int) == 4 ? 1 : -1];/' \
  "$work/source/include/stb_vorbis/stb_vorbis.c"
cmp -s "$work/source/build/android_ndk/Android.mk" "$work/source/Android.mk" ||
  cp "$work/source/build/android_ndk/Android.mk" "$work/source/Android.mk"
"$ndk/ndk-build" -j"${JOBS:-6}" NDK_PROJECT_PATH="$work" APP_BUILD_SCRIPT="$work/source/Android.mk" \
  NDK_APPLICATION_MK="$work/source/build/android_ndk/Application.mk" \
  APP_ABI="armeabi-v7a arm64-v8a x86 x86_64" APP_PLATFORM=android-26 APP_STL=c++_static \
  "APP_CFLAGS=$CFLAGS" APP_SUPPORT_FLEXIBLE_PAGE_SIZES=true MPT_WITH_MINIMP3=1 MPT_WITH_STBVORBIS=1
target_dir=$(cargo metadata --locked --no-deps --format-version=1 | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')
for abi in armeabi-v7a arm64-v8a x86 x86_64; do
  case $abi in
    armeabi-v7a) target=armv7-linux-androideabi; clang_target=armv7a-linux-androideabi ;;
    arm64-v8a) target=aarch64-linux-android; clang_target=$target ;;
    x86) target=i686-linux-android; clang_target=$target ;;
    x86_64) target=x86_64-linux-android; clang_target=$target ;;
  esac
  cc="$toolchain/${clang_target}26-clang"
  env ANDROID_NDK_ROOT="$ndk" "CXX_${target//-/_}=${cc}++" "CC_${target//-/_}=$cc" "AR_${target//-/_}=$toolchain/llvm-ar" \
    "CARGO_TARGET_$(tr 'a-z-' 'A-Z_' <<<"$target")_LINKER=$cc" \
    cargo build -p amigo-mobile-player --release --locked --target "$target"
  dest="$out/lib/$abi"
  mkdir -p "$dest"
  cp "$work/libs/$abi/libopenmpt.so" "$dest/"
  "$cc" -std=c11 -O2 -fPIC -shared -Wl,-z,max-page-size=16384 \
    -I runtime/include -I "$work/source" android/native/player.c \
    "$target_dir/$target/release/libamigo_mobile_player.a" -L"$dest" -lopenmpt -llog -ldl -lm \
    -o "$dest/libamigo_player.so"
  "$toolchain/llvm-strip" "$dest/libamigo_player.so"
done
(cd "$work/source"; cat LICENSE src/mpt/LICENSE.* include/minimp3/LICENSE
 sed -n '/^This software is available under 2 licenses/,$p' include/stb_vorbis/stb_vorbis.c) > "$out/licenses/OpenMPT.txt"
cp assets/libFLAC-LICENSE.txt "$out/licenses/libFLAC.txt"
