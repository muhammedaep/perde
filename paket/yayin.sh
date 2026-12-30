#!/bin/bash
# Yayın paketi (yalnız bakımcı, Mac'te):
#   paket/yayin.sh 0.1.0        derle → imzala → DMG → Apple onayı → doğrula → GitHub'da TASLAK sürüm
# Yayına almaz: taslağı açmak ayrı ve elle yapılan bir adımdır. Gizli bilgi yazdırmaz.
set -euo pipefail
cd "$(dirname "$0")/.."
IDENTITY="Developer ID Application: MUHAMMED CELEBI (9M92QSDC7M)"
TEAM="9M92QSDC7M"
PROFILE="kepenk-notary"   # anahtar zincirindeki Apple onay profili; Kepenk ile ortak
REPO="muhammedaep/perde"
die() { echo "✗ $*" >&2; exit 1; }
step() { echo; echo "▸ $*"; }

VERSION="${1:-}"
step "Ön kontroller"
[[ "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || die "Sürüm X.Y.Z biçiminde olmalı"
[[ -z "$(git status --porcelain)" ]] || die "Çalışma ağacı temiz değil"
[[ "$(git branch --show-current)" == "main" ]] || die "Yayın yalnızca main dalından yapılır"
git fetch -q origin main
[[ "$(git rev-parse HEAD)" == "$(git rev-parse origin/main)" ]] || die "main, GitHub'daki ile aynı değil"
[[ "$(plutil -extract CFBundleShortVersionString raw -o - paket/Info.plist)" == "$VERSION" ]] || die "Info.plist sürümü $VERSION değil"
grep -qxF "## $VERSION" CHANGELOG.md || die "CHANGELOG.md içinde '## $VERSION' yok"
xcrun notarytool history --keychain-profile "$PROFILE" >/dev/null 2>&1 || die "Apple onay profili kullanılamıyor: $PROFILE"

step "Derleme"
paket/kur.sh
APP="dist/Perde.app"; DMG="dist/Perde-$VERSION.dmg"

step "İmza"
codesign --force --options runtime --timestamp --sign "$IDENTITY" "$APP"
codesign --verify --deep --strict "$APP"
INFO="$(codesign -dv "$APP" 2>&1)"
[[ "$INFO" == *"TeamIdentifier=$TEAM"* ]] || die "Ekip kimliği $TEAM değil"
FOUND="$(strings "$APP/Contents/MacOS/perde" | grep -c "$HOME" || true)"
[[ "$FOUND" == 0 ]] || die "Uygulamanın içinde bu Mac'in klasör adları var"

step "DMG"
STAGE="$(mktemp -d)"; trap 'rm -rf "$STAGE"' EXIT
ditto "$APP" "$STAGE/Perde.app"
ln -s /Applications "$STAGE/Applications"
hdiutil create -volname Perde -srcfolder "$STAGE" -fs HFS+ -format UDZO -ov "$DMG" >/dev/null
codesign --force --timestamp --sign "$IDENTITY" "$DMG"

step "Apple onayı (birkaç dakika sürebilir)"
RESULT="$(xcrun notarytool submit "$DMG" --keychain-profile "$PROFILE" --wait --output-format json || true)"
STATUS="$(echo "$RESULT" | plutil -extract status raw -o - - 2>/dev/null || echo bilinmiyor)"
if [[ "$STATUS" != "Accepted" ]]; then
  ID="$(echo "$RESULT" | plutil -extract id raw -o - - 2>/dev/null || true)"
  [[ -z "$ID" ]] || xcrun notarytool log "$ID" --keychain-profile "$PROFILE" || true
  die "Apple onayı alınamadı: $STATUS"
fi
xcrun stapler staple "$DMG"
xcrun stapler validate "$DMG"
spctl -a -t open --context context:primary-signature -v "$DMG"

step "Taslak sürüm"
NOTES="$STAGE/notlar.md"
awk -v v="## $VERSION" '/^## / { on = ($0 == v); next } on' CHANGELOG.md > "$NOTES"
gh release create "v$VERSION" "$DMG" --repo "$REPO" --draft --target "$(git rev-parse HEAD)" --title "Perde $VERSION" --notes-file "$NOTES"
shasum -a 256 "$DMG"
echo "✓ Taslak hazır. Yayına almak için: gh release edit v$VERSION --repo $REPO --draft=false"
