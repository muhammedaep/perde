#!/bin/bash
# Yayın paketi (yalnız bakımcı, Mac'te):
#   paket/yayin.sh 0.1.0 --yerel   derle → imzala → imzalı DMG; internete hiçbir şey gitmez
#   paket/yayin.sh 0.1.0           üstüne: Apple onayı → doğrula → güncelleme listesi → GitHub'da TASLAK sürüm
# Yayına almaz: taslağı açmak ayrı ve elle yapılan bir adımdır. Gizli bilgi yazdırmaz.
set -euo pipefail
cd "$(dirname "$0")/.."
IDENTITY="Developer ID Application: MUHAMMED CELEBI (9M92QSDC7M)"
TEAM="9M92QSDC7M"
PROFILE="kepenk-notary"   # anahtar zincirindeki Apple onay profili; Kepenk ile ortak
REPO="muhammedaep/perde"
SPARKLE="vendor/Sparkle/bin"   # güncelleme imza anahtarı da anahtar zincirinde, Kepenk ile ortak
die() { echo "✗ $*" >&2; exit 1; }
step() { echo; echo "▸ $*"; }

VERSION="${1:-}"; YEREL=0
[[ "${2:-}" == "--yerel" ]] && YEREL=1
plist() { plutil -extract "$1" raw -o - paket/Info.plist; }
step "Ön kontroller"
[[ "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || die "Sürüm X.Y.Z biçiminde olmalı"
[[ -z "$(git status --porcelain)" ]] || die "Çalışma ağacı temiz değil"
[[ "$(plist CFBundleShortVersionString)" == "$VERSION" ]] || die "Info.plist sürümü $VERSION değil"
grep -qxF "## $VERSION" CHANGELOG.md || die "CHANGELOG.md içinde '## $VERSION' yok"
if [[ $YEREL == 0 ]]; then
  [[ "$(git branch --show-current)" == "main" ]] || die "Yayın yalnızca main dalından yapılır"
  git fetch -q --tags origin main
  [[ "$(git rev-parse HEAD)" == "$(git rev-parse origin/main)" ]] || die "main, GitHub'daki ile aynı değil"
  # Sparkle sürümleri CFBundleVersion ile karşılaştırır; artmazsa kimse güncelleme almaz.
  LAST="$(git tag --list 'v*' --sort=-v:refname | awk 'NR==1')"
  if [[ -n "$LAST" ]]; then
    OLD="$(git show "$LAST:paket/Info.plist" | plutil -extract CFBundleVersion raw -o - -)"
    [[ "$(plist CFBundleVersion)" -gt "$OLD" ]] || die "CFBundleVersion, $LAST sürümündekinden ($OLD) büyük olmalı"
  fi
  xcrun notarytool history --keychain-profile "$PROFILE" >/dev/null 2>&1 || die "Apple onay profili kullanılamıyor: $PROFILE"
fi

step "Derleme"
paket/kur.sh
APP="dist/Perde.app"; DMG="dist/Perde-$VERSION.dmg"
if [[ $YEREL == 0 ]]; then
  [[ "$("$SPARKLE/generate_keys" -p 2>/dev/null)" == "$(plist SUPublicEDKey)" ]] || die "Anahtar zincirindeki güncelleme anahtarı Info.plist'teki ile aynı değil"
fi

step "İmza"
sign() { codesign --force --options runtime --timestamp --sign "$IDENTITY" "$@"; }
SP="$APP/Contents/Frameworks/Sparkle.framework"   # içten dışa
sign "$SP/Versions/B/XPCServices/Installer.xpc"
sign --preserve-metadata=entitlements "$SP/Versions/B/XPCServices/Downloader.xpc"
sign "$SP/Versions/B/Autoupdate"
sign "$SP/Versions/B/Updater.app"
sign "$SP"
sign "$APP"
codesign --verify --deep --strict "$APP"
INFO="$(codesign -dv "$APP" 2>&1)"
[[ "$INFO" == *"TeamIdentifier=$TEAM"* ]] || die "Ekip kimliği $TEAM değil"
"$APP/Contents/MacOS/perde" --kendini-sina || die "İmzalı uygulamada güncelleyici yüklenmiyor"
FOUND="$(strings "$APP/Contents/MacOS/perde" | grep -c "$HOME" || true)"
[[ "$FOUND" == 0 ]] || die "Uygulamanın içinde bu Mac'in klasör adları var"

step "DMG"
STAGE="$(mktemp -d)"; trap 'rm -rf "$STAGE"' EXIT
ditto "$APP" "$STAGE/Perde.app"
ln -s /Applications "$STAGE/Applications"
hdiutil create -volname Perde -srcfolder "$STAGE" -fs HFS+ -format UDZO -ov "$DMG" >/dev/null
codesign --force --timestamp --sign "$IDENTITY" "$DMG"
codesign --verify --strict "$DMG"
if [[ $YEREL == 1 ]]; then
  du -sh "$APP" "$DMG"; shasum -a 256 "$DMG"
  echo "✓ İmzalı DMG hazır: $DMG (Apple onayı yok, yayınlanmadı)"
  exit 0
fi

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

step "Güncelleme listesi"
FEED="$STAGE/feed"; mkdir "$FEED"; cp "$DMG" "$FEED/"
NOTES="$FEED/Perde-$VERSION.md"
awk -v v="## $VERSION" '/^## / { on = ($0 == v); next } on' CHANGELOG.md > "$NOTES"
"$SPARKLE/generate_appcast" --embed-release-notes --download-url-prefix "https://github.com/$REPO/releases/download/v$VERSION/" -o "$FEED/appcast.xml" "$FEED"
grep -q "sparkle:edSignature" "$FEED/appcast.xml" || die "Güncelleme listesi imzasız"

step "Taslak sürüm"
gh release create "v$VERSION" "$DMG" "$FEED/appcast.xml" --repo "$REPO" --draft --target "$(git rev-parse HEAD)" --title "Perde $VERSION" --notes-file "$NOTES"
shasum -a 256 "$DMG"
echo "✓ Taslak hazır. Yayına almak için: gh release edit v$VERSION --repo $REPO --draft=false"
