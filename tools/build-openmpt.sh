#!/usr/bin/env bash
# Build the player decoder from the same release for Freedesktop and MinGW.
set -euo pipefail
release=libopenmpt-0.8.10+release
digest=95073a10d33d0ed4352f41b68edccb9636002d2626f9fd2e00b191fcaabdd876
mode=$1
archive=$2
if [[ $mode == fetch && ! -f $archive ]]; then
  mkdir -p "$(dirname "$archive")"
  tmp=$(mktemp "$archive.XXXXXXXX")
  trap 'rm -f -- "$tmp"' EXIT
  curl --fail --location --retry 2 "https://lib.openmpt.org/files/libopenmpt/src/$release.makefile.tar.gz" -o "$tmp"
  echo "$digest  $tmp" | sha256sum -c -
  mv "$tmp" "$archive"
fi
echo "$digest  $archive" | sha256sum -c -
[[ $mode != fetch ]] || exit 0
work=$3/$release
dest=$4
licenses=${5:-$dest}
mkdir -p "$work" "$dest" "$licenses"
tar -xzf "$archive" --strip-components=1 -C "$work"
case $mode in
  windows)
    flags=(CONFIG=mingw-w64 WINDOWS_ARCH=amd64 WINDOWS_VERSION=win10 MINGW_FLAVOUR=-posix)
    export LDFLAGS="-static -static-libgcc -static-libstdc++"
    library=libopenmpt.dll
    installed=$library ;;
  linux)
    flags=(CONFIG=gcc)
    library=libopenmpt.so
    installed=libopenmpt.so.0 ;;
  *) exit 2 ;;
esac
# openmpt123 전용 오디오 출력 및 파일 저장 모듈은 디코더 라이브러리에 필요 없다.
make -C "$work" -j"${JOBS:-4}" "${flags[@]}" OPTIMIZE=speed \
  NO_SDL2=1 NO_PORTAUDIO=1 NO_PORTAUDIOCPP=1 NO_PULSEAUDIO=1 NO_FLAC=1 NO_SNDFILE=1 \
  NO_ZLIB=1 NO_MPG123=1 NO_OGG=1 NO_VORBIS=1 NO_VORBISFILE=1 \
  "bin/$library"
install -m755 "$work/bin/$library" "$dest/$installed"
(
  cd "$work"
  cat LICENSE src/mpt/LICENSE.* include/minimp3/LICENSE include/miniz/LICENSE
  sed -n '/^This software is available under 2 licenses/,$p' include/stb_vorbis/stb_vorbis.c
) > "$licenses/OpenMPT-LICENSE.txt"
