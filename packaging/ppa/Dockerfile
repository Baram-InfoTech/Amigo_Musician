ARG base=24.04
FROM ubuntu:${base}
# 호스트 Cargo 캐시와 무관한 Ubuntu 아카이브의 도구만 설치한다.
RUN apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    build-essential debhelper cargo-1.97 rustc-1.97 libasound2-dev libudev-dev libwayland-dev \
    pkg-config python3 cmake desktop-file-utils libopenmpt0t64 ca-certificates
