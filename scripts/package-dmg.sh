#!/usr/bin/env bash
set -euo pipefail

# Packages Blurb.app and a drag-to-Applications macOS .dmg installer.
# Use --check to test credentials or --release to create a public DMG.
# Optional env vars:
#   SIGN_IDENTITY="Developer ID Application: Your Team (TEAMID)"
#     (auto-detects Developer ID Application, then "Blurb Dev", then "-" ad-hoc)
#   NOTARY_PROFILE="blurb-notary"
#     (keychain profile created via `xcrun notarytool store-credentials`;
#      when set with a Developer ID cert, notarizes & staples the DMG)

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
VERSION="$(grep '^version = ' "$ROOT/Cargo.toml" | head -n1 | cut -d'"' -f2)"
ARCH="$(uname -m)"
DIST="$ROOT/dist"
MODE="${1:-}"
if [[ $# -gt 1 ]]; then
    echo "Pass only one packaging mode." >&2
    exit 2
fi
case "$MODE" in
    --check|--release) NOTARY_PROFILE="${NOTARY_PROFILE:-blurb-notary}" ;;
    ""|--skip-build) ;;
    *) echo "Usage: $0 [--check|--release|--skip-build]" >&2; exit 2 ;;
esac

KEYCHAIN_IDS="$(security find-identity -v -p codesigning)"
IDENTITIES="$(sed -n 's/.*"\(Developer ID Application:[^"]*\)".*/\1/p' <<< "$KEYCHAIN_IDS")"
if [[ -n "${NOTARY_PROFILE:-}" ]]; then
    # Refuse to guess between teams or fall back to a development signature.
    if [[ -z "$IDENTITIES" ]]; then
        echo "No valid Developer ID Application certificate with a private key in Keychain." >&2
        echo "Ask the Apple Developer Account Holder about signing Blurb." >&2
        exit 1
    fi
    SIGN_IDENTITY="${SIGN_IDENTITY:-$IDENTITIES}"
    if [[ "$SIGN_IDENTITY" == *$'\n'* ]] || ! grep -Fxq -- "$SIGN_IDENTITY" <<< "$IDENTITIES"; then
        echo "Set SIGN_IDENTITY to one exact certificate name from this list:" >&2
        echo "$IDENTITIES" >&2
        exit 1
    fi
    echo "Signing identity: $SIGN_IDENTITY"
    if ! xcrun notarytool history --keychain-profile "$NOTARY_PROFILE" >/dev/null; then
        echo "Check your network and Keychain profile '$NOTARY_PROFILE' before building." >&2
        exit 1
    fi
    if [[ "$MODE" == --check ]]; then
        echo "Found a signing identity and verified notarization access. No build submitted."
        exit 0
    fi
fi

# Keep public builds separate. Only move the DMG into release/ after verification.
if [[ "$MODE" == --release ]]; then
    mkdir -p "$DIST"
    DIST="$(mktemp -d "$DIST/.notarizing.XXXXXXXX")"
fi
APP="$DIST/Blurb.app"
DMG="$DIST/Blurb-v${VERSION}-macos-${ARCH}.dmg"
if [[ -n "${SIGN_IDENTITY:-}" ]]; then
    SIGN_ID="$SIGN_IDENTITY"
elif [[ -n "$IDENTITIES" ]]; then
    SIGN_ID="${IDENTITIES%%$'\n'*}"
elif grep -q '"Blurb Dev"' <<< "$KEYCHAIN_IDS"; then
    SIGN_ID="Blurb Dev"
else
    SIGN_ID="-"
fi
IS_DEV_ID=0
if [[ "$SIGN_ID" == Developer\ ID\ Application:* ]]; then
    IS_DEV_ID=1
fi

if [[ "$MODE" != "--skip-build" ]]; then
    echo "Building release binary (blurb v${VERSION})..."
    (cd "$ROOT" && cargo build --release --locked --offline)
fi

BIN="$ROOT/target/release/blurb"
if [[ ! -f "$BIN" ]]; then
    echo "Release binary not found at $BIN" >&2
    exit 1
fi

rm -rf "$APP" "$DMG" "$DIST/dmg-stage" "$DIST/AppIcon.iconset"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources" "$DIST/AppIcon.iconset"

# 1. Generate 1024x1024 PNG icon via native CoreGraphics and compile .icns
ICON_PNG="$DIST/AppIcon-1024.png"
swift "$ROOT/scripts/generate_icon.swift" "$ICON_PNG"

for px in 16 32 128 256 512; do
    px2=$((px * 2))
    sips -z "$px" "$px" "$ICON_PNG" --out "$DIST/AppIcon.iconset/icon_${px}x${px}.png" >/dev/null
    sips -z "$px2" "$px2" "$ICON_PNG" --out "$DIST/AppIcon.iconset/icon_${px}x${px}@2x.png" >/dev/null
done
iconutil -c icns "$DIST/AppIcon.iconset" -o "$APP/Contents/Resources/AppIcon.icns"
rm -rf "$DIST/AppIcon.iconset"

# 2. Copy binary & write Info.plist
cp "$BIN" "$APP/Contents/MacOS/blurb"
chmod +x "$APP/Contents/MacOS/blurb"

cat > "$APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key>
    <string>Blurb</string>
    <key>CFBundleDisplayName</key>
    <string>Blurb</string>
    <key>CFBundleIdentifier</key>
    <string>dev.blurb.app</string>
    <key>CFBundleVersion</key>
    <string>${VERSION}</string>
    <key>CFBundleShortVersionString</key>
    <string>${VERSION}</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleExecutable</key>
    <string>blurb</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>LSMinimumSystemVersion</key>
    <string>13.0</string>
    <key>LSUIElement</key>
    <true/>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSScreenCaptureUsageDescription</key>
    <string>Blurb captures screen regions you select and copies them to your clipboard.</string>
</dict>
</plist>
EOF

# 3. Code-sign bundle (Hardened Runtime + timestamp for Developer ID)
echo "Signing Blurb.app with: $SIGN_ID"
if [[ "$IS_DEV_ID" -eq 1 ]]; then
    codesign --force --options runtime --timestamp --sign "$SIGN_ID" "$APP"
    codesign --verify --strict --verbose=2 "$APP"
else
    codesign --force --sign "$SIGN_ID" "$APP"
fi

# 4. Build drag-to-Applications compressed DMG
mkdir -p "$DIST/dmg-stage"
cp -R "$APP" "$DIST/dmg-stage/Blurb.app"
ln -s /Applications "$DIST/dmg-stage/Applications"

hdiutil create \
    -volname "Blurb" \
    -srcfolder "$DIST/dmg-stage" \
    -ov \
    -format UDZO \
    "$DMG" >/dev/null

rm -rf "$DIST/dmg-stage"

if [[ "$IS_DEV_ID" -eq 1 ]]; then
    codesign --force --timestamp --sign "$SIGN_ID" "$DMG"
fi

# 5. Optional Apple Notarization + Stapling
if [[ -n "${NOTARY_PROFILE:-}" ]]; then
    codesign --verify --strict --verbose=2 "$DMG"
    echo "Submitting DMG for Apple notarization (profile: $NOTARY_PROFILE)..."
    echo "Working directory: $DIST"
    xcrun notarytool submit "$DMG" --keychain-profile "$NOTARY_PROFILE" --wait \
        --output-format json | tee "$DIST/notarization.json"
    if [[ "$(plutil -extract status raw "$DIST/notarization.json")" != "Accepted" ]]; then
        echo "Apple did not accept this submission. Check the submission ID with notarytool log." >&2
        exit 1
    fi
    echo "Stapling notarization ticket..."
    xcrun stapler staple "$DMG"
    xcrun stapler validate "$DMG"
    codesign --verify --strict --verbose=2 "$DMG"
    spctl --assess --type open --context context:primary-signature -vv "$DMG"
    spctl --assess --type execute -vv "$APP"
    if [[ "$MODE" == --release ]]; then
        mkdir -p "$ROOT/dist/release"
        mv "$DMG" "$ROOT/dist/release/"
        DMG="$ROOT/dist/release/${DMG##*/}"
        rm -rf "$DIST"
    fi
    echo "Verified for GitHub Releases: $DMG"
else
    echo "Local build only: $DMG"
    echo "For a notarized GitHub download, run $0 --release."
fi

shasum -a 256 "$DMG"
