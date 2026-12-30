#!/bin/sh
# Mac'te derler ve dist/Perde.app üretir. İmza yalnız bu Mac içindir (ad-hoc); dağıtım imzası değildir.
set -eu
cd "$(dirname "$0")/.."
cargo test --quiet
cargo build --release
app=dist/Perde.app
rm -rf "$app"
mkdir -p "$app/Contents/MacOS"
cp "${CARGO_TARGET_DIR:-target}/release/perde" "$app/Contents/MacOS/perde"
cp paket/Info.plist "$app/Contents/Info.plist"
codesign --force --sign - "$app"
du -sh "$app"
