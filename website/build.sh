#!/bin/sh
set -eu
cd "$(dirname "$0")"
export CARGO_TARGET_DIR="$PWD/engine/target"
target=wasm32-unknown-unknown
if [ -d "$(rustc --print target-libdir --target "$target")" ]; then
  cargo build --locked --manifest-path engine/Cargo.toml --release --target "$target"
else
  export PATH="$(rustup which rustc | xargs dirname)/../lib/rustlib/$(rustc -vV | awk '/host:/ {print $2}')/bin:$PATH"
  RUSTC_BOOTSTRAP=1 cargo build -Z build-std=std,panic_abort --locked --manifest-path engine/Cargo.toml --release --target "$target"
fi
cp "$CARGO_TARGET_DIR/$target/release/pakkekaos_web.wasm" public/game.wasm
