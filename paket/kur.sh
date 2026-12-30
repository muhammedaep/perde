#!/bin/sh
# Mac'te derler ve dist/Perde.app üretir. İmza yalnız bu Mac içindir (ad-hoc); dağıtım imzası değildir.
set -eu
cd "$(dirname "$0")/.."
cargo test --quiet
# Derleyen kişinin klasör adları uygulamanın içine yazılmasın.
RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=~" cargo build --release --target aarch64-apple-darwin
app=dist/Perde.app
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "${CARGO_TARGET_DIR:-target}/aarch64-apple-darwin/release/perde" "$app/Contents/MacOS/perde"
cp paket/Info.plist "$app/Contents/Info.plist"
cp paket/Perde.icns "$app/Contents/Resources/Perde.icns"
codesign --force --sign - "$app"
du -sh "$app"
