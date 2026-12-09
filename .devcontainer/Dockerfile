# The development container: what `docs/build-and-launch.md` lists as the
# toolchain, on Debian. The pinned Rust itself comes from
# `rust-toolchain.toml`, installed by `post-create.sh` on first start.
# Trixie, for zlib 1.3: `tileset.py --check` compares the PNG bytes it
# compresses, and bookworm's zlib 1.2 writes other bytes than CI's.
FROM mcr.microsoft.com/devcontainers/rust:1-trixie

# Python for the art and world scripts (standard library only); Mesa's
# Vulkan drivers (lavapipe) and xvfb for the GPU and display tests, as CI
# runs them; MinGW-w64 for Windows builds; the libraries winit loads to
# open a window, for the desktop app under a forwarded display.
RUN apt-get update \
    && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
        python3 \
        mesa-vulkan-drivers libvulkan1 vulkan-tools \
        xvfb xauth \
        gcc-mingw-w64-x86-64 \
        libx11-xcb1 libxcursor1 libxrandr2 libxi6 libxkbcommon-x11-0 \
        libwayland-client0 libwayland-cursor0 libwayland-egl1 \
    && rm -rf /var/lib/apt/lists/*
