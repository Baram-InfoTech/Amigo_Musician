# 호스트의 최신 glibc가 실행 파일에 섞이지 않도록 빌드 기준을 고정한다.
FROM debian:bullseye-slim@sha256:e5b6442dd2e9684cf5e87d8338b5968f3b348636fc0be6d7850a381e3731a2bd
# slim에서 제외되는 xz-utils 매뉴얼도 설치해 lzma 대체 링크의 대상이 존재하게 한다.
RUN sed -i "s@deb.debian.org/debian-security@archive.debian.org/debian-security@" /etc/apt/sources.list && apt-get update && apt-get install -y --no-install-recommends \
    -o 'Dpkg::Options::=--path-include=/usr/share/man/man1/*' \
    build-essential cmake pkg-config libasound2-dev libudev-dev libwayland-dev python3 \
    && rm -rf /var/lib/apt/lists/*
RUN mkdir -p /tmp/cargo/registry && chmod 1777 /tmp/cargo /tmp/cargo/registry
ENV PATH=/rust/bin:/usr/bin:/bin HOME=/tmp CARGO_HOME=/tmp/cargo CARGO_NET_OFFLINE=true
WORKDIR /src
