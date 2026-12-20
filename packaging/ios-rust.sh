#!/bin/bash
set -euo pipefail
export PATH="$HOME/.cargo/bin:/opt/homebrew/opt/rustup/bin:/usr/local/opt/rustup/bin:$PATH"
cd "$SRCROOT/.."
triple=aarch64-apple-ios
if [[ "$PLATFORM_NAME" == iphonesimulator ]]; then triple+=-sim; fi
profile=debug
if [[ "$CONFIGURATION" == Release ]]; then profile=release; fi
unset SDKROOT
export CARGO_TARGET_DIR="$SRCROOT/../target"
cargo build --locked -p kalei-core --target "$triple" --profile "${profile/debug/dev}"
cp "$CARGO_TARGET_DIR/$triple/$profile/libkalei_core.a" "$BUILT_PRODUCTS_DIR/"
