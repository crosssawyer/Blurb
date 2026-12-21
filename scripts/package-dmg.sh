#!/usr/bin/env bash
set -euo pipefail

# Packages Blurb.app and a drag-to-Applications macOS .dmg installer.
# Optional env vars:
#   SIGN_IDENTITY="Developer ID Application: Your Name (TEAMID)"  (defaults to "-" ad-hoc)

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
VERSION="$(grep '^version = ' "$ROOT/Cargo.toml" | head -n1 | cut -d'"' -f2)"
ARCH="$(uname -m)"
DIST="$ROOT/dist"
APP="$DIST/Blurb.app"
DMG="$DIST/Blurb-v${VERSION}-macos-${ARCH}.dmg"
if [[ -n "${SIGN_IDENTITY:-}" ]]; then
    SIGN_ID="$SIGN_IDENTITY"
elif security find-identity -v -p codesigning 2>/dev/null | grep -q '"Blurb Dev"'; then
    SIGN_ID="Blurb Dev"
else
    SIGN_ID="-"
fi

if [[ "${1:-}" != "--skip-build" ]]; then
    echo "Building release binary (blurb v${VERSION})..."
    (cd "$ROOT" && cargo build --release --offline)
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

# 3. Code-sign bundle (ad-hoc by default, or Apple Developer ID via SIGN_IDENTITY)
codesign --force --deep --sign "$SIGN_ID" "$APP"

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

echo "Packaged: $APP"
echo "DMG ready: $DMG"
shasum -a 256 "$DMG"
