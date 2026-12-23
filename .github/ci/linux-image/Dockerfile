# The image ci.yml's Linux jobs run in on xeon (the xeon-linux runners):
# what they found on the hosted ubuntu-26.04 runner and installed each run,
# installed once. Built from main alone by linux-image.yml, tagged by
# linux_image.py's hash of the files it reads; a pull request changing them
# runs its Linux jobs hosted until main has built it. Nothing secret goes in:
# linux-image.yml fails the build if a secret's value is anywhere in it.

# ubuntu:26.04, pinned.
FROM ubuntu@sha256:a8417def3fc37c2d8cf513fe69ef871d415a45a27847779fae461c5047710edd

ENV DEBIAN_FRONTEND=noninteractive LANG=C.UTF-8

# The hosted image's tools the jobs use, its fonts (text tests draw with
# them, in their fallback order), its compilers (Odin links through clang),
# and ci.yml's own packages (.github/linux-packages.txt).
COPY .github/linux-packages.txt /tmp/linux-packages.txt
RUN apt-get update -qq \
 && apt-get install -y -qq --no-install-recommends \
      sudo git curl wget ca-certificates build-essential python3 python3-venv xz-utils zstd unzip jq file \
      lsb-release gnupg less vim locales tzdata nodejs libglib2.0-bin gh dbus psmisc procps iproute2 xdg-utils \
      fontconfig fonts-dejavu-core fonts-dejavu-extra fonts-dejavu-mono fonts-lato fonts-liberation \
      fonts-noto-color-emoji clang lld \
      libgtk-3-0t64 libnss3 libatk-bridge2.0-0t64 libgbm1 libasound2t64 libxkbcommon0 libxcomposite1 \
      libxdamage1 libxrandr2 libpango-1.0-0 libcairo2 libcups2t64 libxss1 libxtst6 libvulkan1 \
      $(grep -v '^#' /tmp/linux-packages.txt) \
 && rm -rf /var/lib/apt/lists/* /tmp/linux-packages.txt

# Chrome for Testing and its chromedriver (linux-wasm's browser tests), pinned.
RUN v=158.0.8127.107 \
 && for c in chrome chromedriver; do \
      curl -fsSLo /tmp/$c.zip "https://storage.googleapis.com/chrome-for-testing-public/$v/linux64/$c-linux64.zip" \
      && unzip -q /tmp/$c.zip -d /opt && rm /tmp/$c.zip; \
    done \
 && ln -s /opt/chrome-linux64/chrome /usr/local/bin/google-chrome \
 && ln -s /opt/chromedriver-linux64/chromedriver /usr/local/bin/chromedriver \
 && google-chrome --version && chromedriver --version

# The private patched Vulkan loader (scripts/build_vulkan_loader.sh), where
# .github/actions/linux-setup finds it.
COPY scripts/build_vulkan_loader.sh /tmp/build_vulkan_loader.sh
RUN bash /tmp/build_vulkan_loader.sh /tmp/vulkan-loader \
 && mkdir -p /opt/zgx-vulkan-loader \
 && cp -a /tmp/vulkan-loader/build/loader/libvulkan.so* /opt/zgx-vulkan-loader/ \
 && rm -rf /tmp/vulkan-loader /tmp/build_vulkan_loader.sh
ENV ZGX_CI_IMAGE=1 ZGX_VULKAN_LOADER=/opt/zgx-vulkan-loader

# rustup, pinned, with no toolchain (each job's dtolnay/rust-toolchain
# installs it). Here, the job's own install never runs: as root with the
# runner's HOME (/github/home, not root's /root) it printed "$HOME differs
# from euid-obtained home directory" in every job. RUSTUP_HOME alone would
# not have quieted it: the installer checks HOME, not where it installs.
ENV RUSTUP_HOME=/opt/rustup PATH=/opt/cargo/bin:$PATH
RUN curl -fsSLo /tmp/rustup-init https://static.rust-lang.org/rustup/archive/1.29.3/x86_64-unknown-linux-gnu/rustup-init \
 && echo "b1c8cb14e30889e7e2999e6b69e62d9e9b9ffc0f4df8180564d306d9680e6c55  /tmp/rustup-init" | sha256sum -c - \
 && chmod +x /tmp/rustup-init \
 && CARGO_HOME=/opt/cargo /tmp/rustup-init -y -q --no-modify-path --default-toolchain none --profile minimal \
 && rm /tmp/rustup-init \
 && test -x /opt/cargo/bin/rustup && rustup --help > /dev/null

LABEL org.opencontainers.image.source=https://github.com/zeronsh/zgx \
      org.opencontainers.image.description="zgx CI: the Linux jobs' tools on xeon"
