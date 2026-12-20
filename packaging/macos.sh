#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release --locked
app="dist/KaleiDiskScope.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" target/KaleiDiskScope.iconset
cp target/release/kaleidiskscope "$app/Contents/MacOS/KaleiDiskScope"
cp packaging/Info.plist "$app/Contents/Info.plist"
target/release/kaleidiskscope --icon target/logo.png
for size in 16 32 128 256 512; do
  sips -z "$size" "$size" target/logo.png --out "target/KaleiDiskScope.iconset/icon_${size}x${size}.png" >/dev/null
  sips -z "$((2*size))" "$((2*size))" target/logo.png --out "target/KaleiDiskScope.iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns target/KaleiDiskScope.iconset -o "$app/Contents/Resources/KaleiDiskScope.icns"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
ditto -c -k --keepParent "$app" "dist/KaleiDiskScope-macOS-$(uname -m).zip"
