#!/bin/bash
# Sparkle 2.11.2'i vendor/Sparkle altına indirir. Arşivin SHA-256 değeri sabittir; uyuşmazsa durur.
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION="2.11.2"
SHA256="5bf1bedbee125ed4de7fa2499969976ba5bd8e2a5bd0c2e3a6ad8757178ac528"   # GitHub'ın yayımladığı özet
URL="https://github.com/sparkle-project/Sparkle/releases/download/$VERSION/Sparkle-$VERSION.tar.xz"
DEST="vendor/Sparkle"

if [[ -d "$DEST/Sparkle.framework" && -f "$DEST/.version" && "$(cat "$DEST/.version")" == "$VERSION" ]]; then
  echo "✓ Sparkle $VERSION zaten var"; exit 0
fi

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
curl -fsSL "$URL" -o "$TMP/sparkle.tar.xz"
ACTUAL="$(shasum -a 256 "$TMP/sparkle.tar.xz" | awk '{print $1}')"
if [[ "$ACTUAL" != "$SHA256" ]]; then
  echo "✗ SHA-256 uyuşmuyor: beklenen $SHA256, gelen $ACTUAL" >&2
  exit 1
fi

rm -rf "$DEST"
mkdir -p "$DEST"
tar -xJf "$TMP/sparkle.tar.xz" -C "$DEST"
echo "$VERSION" > "$DEST/.version"
echo "✓ Sparkle $VERSION → $DEST"
