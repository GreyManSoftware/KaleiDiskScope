#!/bin/bash
set -euo pipefail
export PATH="$HOME/.cargo/bin:/opt/homebrew/opt/rustup/bin:/usr/local/opt/rustup/bin:$PATH"
cd "$(dirname "$0")/.."
export SDKROOT="$(xcrun --sdk macosx --show-sdk-path)"
export CFLAGS="-isysroot $SDKROOT"
export MACOSX_DEPLOYMENT_TARGET=13.0
export CARGO_TARGET_DIR="$PWD/target"
mode=${1:-local}
flags=()
case "$mode" in
  store) app="$TARGET_BUILD_DIR/$WRAPPER_NAME"; flags=(--features mac-app-store) ;;
  direct) app="${2:?provide a fresh output bundle path}" ;;
  local) app=dist/KaleiDiskScope.app ;;
  *) exit 2 ;;
esac
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
bin="$app/Contents/MacOS/KaleiDiskScope"
cargo build --release --locked ${flags[@]+"${flags[@]}"}
if [[ $mode == local ]]; then
  cp target/release/kaleidiskscope "$bin"
else
  other=x86_64-apple-darwin
  if [[ $(uname -m) == x86_64 ]]; then other=aarch64-apple-darwin; fi
  cargo build --release --target "$other" --locked ${flags[@]+"${flags[@]}"}
  lipo -create target/{release,"$other"/release}/kaleidiskscope -output "$bin"
  archs=$(lipo -archs "$bin")
  [[ $archs == *arm64* && $archs == *x86_64* ]]
fi
if [[ $mode != store ]]; then
  cp packaging/Info.plist "$app/Contents/Info.plist"
  version=$(awk -F'"' '/^version = /{print $2; exit}' Cargo.toml)
  build=$(awk '/^CURRENT_PROJECT_VERSION = /{print $3}' ios/Configuration.xcconfig)
  plutil -replace CFBundleShortVersionString -string "$version" "$app/Contents/Info.plist"
  plutil -replace CFBundleVersion -string "$build" "$app/Contents/Info.plist"
fi
icons=$(mktemp -d)
trap 'rm -r "$icons"' EXIT
mkdir "$icons/KaleiDiskScope.iconset"
target/release/kaleidiskscope --icon "$icons/logo.png"
for size in 16 32 128 256 512; do
  for scale in 1 2; do
    suffix=""; if [[ $scale == 2 ]]; then suffix=@2x; fi
    sips -z "$((size*scale))" "$((size*scale))" "$icons/logo.png" \
      --out "$icons/KaleiDiskScope.iconset/icon_${size}x${size}$suffix.png" >/dev/null
  done
done
iconutil -c icns "$icons/KaleiDiskScope.iconset" -o "$app/Contents/Resources/KaleiDiskScope.icns"
if [[ $mode == local ]]; then
  codesign --force --sign - "$app"
  codesign --verify --strict "$app"
  ditto -c -k --keepParent "$app" "dist/KaleiDiskScope-macOS-$(uname -m).zip"
fi
