#!/usr/bin/env bash
set -euo pipefail

# Fast local dev install for testing Blurb without rebuilding DMGs or resetting
# macOS Screen Recording permissions on every edit.
#
# One-time setup to keep Screen Recording permissions permanently across rebuilds:
#   1. Open Keychain Access -> Certificate Assistant -> Create a Certificate...
#   2. Name: "Blurb Dev" | Identity Type: Self Signed Root | Certificate Type: Code Signing
#   3. Double-click "Blurb Dev" in the login keychain -> Trust -> Code Signing -> Always Trust
#
# After that, running `./scripts/dev-install.sh` does an incremental release build,
# updates /Applications/Blurb.app in place, signs it with "Blurb Dev", and relaunches it.

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
VERSION="$(grep '^version = ' "$ROOT/Cargo.toml" | head -n1 | cut -d'"' -f2)"
APP="/Applications/Blurb.app"
BIN="$ROOT/target/release/blurb"

KEYCHAIN_IDS="$(security find-identity -v -p codesigning 2>/dev/null || true)"
DEV_ID="$(sed -n 's/.*"\(Developer ID Application:[^"]*\)".*/\1/p' <<< "$KEYCHAIN_IDS" | head -n1)"

if [[ -n "${SIGN_IDENTITY:-}" ]]; then
    SIGN_ID="$SIGN_IDENTITY"
elif [[ -n "$DEV_ID" ]]; then
    SIGN_ID="$DEV_ID"
elif grep -q '"Blurb Dev"' <<< "$KEYCHAIN_IDS"; then
    SIGN_ID="Blurb Dev"
else
    SIGN_ID="-"
fi

if [[ "${1:-}" != "--skip-build" ]]; then
    echo "Building release binary (blurb v${VERSION})..."
    (cd "$ROOT" && cargo build --release --locked --offline)
fi

if [[ ! -f "$BIN" ]]; then
    echo "Release binary not found at $BIN" >&2
    exit 1
fi

pkill -x blurb 2>/dev/null || true
sleep 0.2

mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

# Generate app icon only if missing (keeps incremental dev installs ~2s fast).
if [[ ! -f "$APP/Contents/Resources/AppIcon.icns" ]]; then
    STAGE="$(mktemp -d)"
    trap 'rm -rf "$STAGE"' EXIT
    ICON_PNG="$STAGE/AppIcon-1024.png"
    mkdir -p "$STAGE/AppIcon.iconset"
    swift "$ROOT/scripts/generate_icon.swift" "$ICON_PNG"
    for px in 16 32 128 256 512; do
        px2=$((px * 2))
        sips -z "$px" "$px" "$ICON_PNG" --out "$STAGE/AppIcon.iconset/icon_${px}x${px}.png" >/dev/null
        sips -z "$px2" "$px2" "$ICON_PNG" --out "$STAGE/AppIcon.iconset/icon_${px}x${px}@2x.png" >/dev/null
    done
    iconutil -c icns "$STAGE/AppIcon.iconset" -o "$APP/Contents/Resources/AppIcon.icns"
fi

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
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSScreenCaptureUsageDescription</key>
    <string>Blurb captures screen regions you select and copies them to your clipboard.</string>
</dict>
</plist>
EOF

echo "Signing $APP with: $SIGN_ID"
codesign --force --sign "$SIGN_ID" "$APP"

if [[ "$SIGN_ID" == "-" ]]; then
    echo ""
    echo "NOTE: Signed ad-hoc ('-'). macOS resets Screen Recording permission on every"
    echo "ad-hoc rebuild. Create a one-time 'Blurb Dev' Code Signing certificate in"
    echo "Keychain Access (see top of scripts/dev-install.sh) so perms stick forever."
    echo ""
fi

open -a "$APP"
echo "Launched $APP (v${VERSION})."
