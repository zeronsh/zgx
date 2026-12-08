# Prebuilt Ubuntu 24.04 image for ci.yml's perf-xeon job: pre-installs all
# apt packages, Rust stable at /home/runner/.rustup + /home/runner/.cargo
# (matching hosted ubuntu-24.04 paths so binaries remain byte-for-byte
# identical to perf-base.yml's), and sccache 0.19.0 so perf-xeon setup drops
# from ~100 s to ~5 s.
FROM ubuntu:24.04

ENV DEBIAN_FRONTEND=noninteractive \
    LANG=C.UTF-8 \
    HOME=/home/runner \
    CARGO_HOME=/home/runner/.cargo \
    RUSTUP_HOME=/home/runner/.rustup \
    PATH="/home/runner/.cargo/bin:${PATH}" \
    ZGX_PERF_IMAGE=1

RUN apt-get update -qq \
 && apt-get install -y -qq --no-install-recommends \
      sudo git curl ca-certificates python3 build-essential xz-utils zstd \
      valgrind cmake pkg-config fonts-dejavu-core \
      libdbus-1-dev libfontconfig1-dev libwayland-dev libxcb1-dev \
      libxkbcommon-dev libxrandr-dev mesa-vulkan-drivers libvulkan1 \
 && rm -rf /var/lib/apt/lists/* \
 && mkdir -p /home/runner/work/zgx /home/runner/work/_temp

RUN curl -fsSL --retry 3 https://sh.rustup.rs \
  | sh -s -- -y --profile minimal --default-toolchain stable --no-modify-path \
 && rustc -vV

RUN version=v0.19.0 \
 && asset="sccache-${version}-x86_64-unknown-linux-musl.tar.gz" \
 && sum=aa73c7270c997894038c0d8f0d297865f57569e1687883322bc431713d4bb9dd \
 && curl -fsSL --retry 3 --retry-all-errors -o "/tmp/${asset}" \
      "https://github.com/mozilla/sccache/releases/download/${version}/${asset}" \
 && echo "${sum}  /tmp/${asset}" | sha256sum --check --strict - \
 && tar xzf "/tmp/${asset}" -C /usr/local/bin --strip-components=1 "sccache-${version}-x86_64-unknown-linux-musl/sccache" \
 && rm -f "/tmp/${asset}" \
 && sccache --version

LABEL org.opencontainers.image.source=https://github.com/zeronsh/zgx \
      org.opencontainers.image.description="zgx CI: perf-xeon Ubuntu 24.04 toolchain and packages"
