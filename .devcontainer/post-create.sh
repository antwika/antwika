#!/usr/bin/env bash
# Runs once when the dev container is created: the pinned toolchain from
# rust-toolchain.toml, and the cargo tools the checks and the web build
# use, at the versions the repository asks for.
set -euo pipefail
cd "$(dirname "$0")/.."

# The cache volumes are created as root; hand them to the user.
sudo chown -R "$(id -u):$(id -g)" target "${CARGO_HOME:-/usr/local/cargo}/registry" 2>/dev/null || true

# The pinned Rust, with clippy, rustfmt, llvm-tools and the wasm and
# Windows targets.
rustup show active-toolchain || rustup toolchain install
rustup show

# cargo-binstall fetches prebuilt tools; cargo install builds them if it
# cannot.
if ! command -v cargo-binstall >/dev/null; then
  curl -L --proto '=https' --tlsv1.2 -sSf \
    https://raw.githubusercontent.com/cargo-bins/cargo-binstall/main/install-from-binstall-release.sh | bash
fi
tool() {
  local crate=$1 version=${2:-}
  local spec=$crate
  [ -n "$version" ] && spec="$crate@$version"
  cargo binstall --no-confirm --locked "$spec" || cargo install --locked "$crate" ${version:+--version "$version"}
}

# Coverage, for `cargo xtask coverage` and `check`.
command -v cargo-llvm-cov >/dev/null || tool cargo-llvm-cov

# wasm-bindgen-cli at the version of the wasm-bindgen crate in Cargo.lock,
# for `cargo xtask web`.
wanted=$(awk '/^name = "wasm-bindgen"$/ { getline; gsub(/[^0-9.]/, ""); print; exit }' Cargo.lock)
have=$(wasm-bindgen --version 2>/dev/null | awk '{ print $2 }' || true)
if [ -n "$wanted" ] && [ "$have" != "$wanted" ]; then
  tool wasm-bindgen-cli "$wanted"
fi

echo "Ready. Try the 'check: everything CI checks' task, or: cargo xtask check"
