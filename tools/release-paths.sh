# Rust 패닉 위치와 C/C++ __FILE__에 빌드한 사람의 홈 경로가 남지 않게 한다.
# 프로젝트 루트에서 source로 읽으며 대상별 링커 옵션은 유지한다.
export RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }--remap-path-prefix=$PWD=/amigo --remap-path-prefix=$HOME=/builder"
for flag in CFLAGS CXXFLAGS; do
    export "$flag=${!flag:-} -ffile-prefix-map=$PWD=/amigo -ffile-prefix-map=$HOME=/builder"
done
