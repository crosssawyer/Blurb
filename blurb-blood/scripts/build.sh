#!/usr/bin/env bash
# Build isolated Blurb Dev.app (or Release Blurb.app) with persistent code signing.
# Stages the Mach-O binary OUTSIDE .app/Contents/MacOS/ so Blood's .publish.lock never breaks codesign.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

source "$ROOT/scripts/lib.sh"
DB="${BLOOD_DB:-$ROOT/.blood/store}"
[ -x "$BLOOD" ] || { echo "build.sh: run ./scripts/bootstrap.sh first" >&2; exit 1; }

RELEASE_MODE=0
FAST_MODE=0
UNSIGNED=0
while [ $# -gt 0 ]; do
  case "$1" in
    --release) RELEASE_MODE=1; shift ;;
    --dev) RELEASE_MODE=0; shift ;;
    --fast|--skip-tests) FAST_MODE=1; shift ;;
    --unsigned) UNSIGNED=1; shift ;;
    *) echo "usage: scripts/build.sh [--dev|--release] [--fast] [--unsigned]" >&2; exit 2 ;;
  esac
done

if [ "$FAST_MODE" -eq 0 ]; then
  "$ROOT/scripts/test.sh"
fi

if [ ! -d "$DB" ]; then
  "$BLOOD" --db "$DB" load "$ROOT"
fi

STAGE_DIR="$ROOT/dist/stage"
mkdir -p "$STAGE_DIR"
BIN_OUT="$STAGE_DIR/blurb"

echo "build.sh: compiling cmd/blurb..."
if [ "$RELEASE_MODE" -eq 1 ]; then
  "$BLOOD" --db "$DB" build --release cmd/blurb -o "$BIN_OUT"
else
  "$BLOOD" --db "$DB" build cmd/blurb -o "$BIN_OUT"
fi

APP_NAME="Blurb Dev"
BUNDLE_ID="dev.blurb.app"
if [ "$RELEASE_MODE" -eq 1 ]; then
  APP_NAME="Blurb"
  BUNDLE_ID="dev.blurb.app"
fi

APP_DIR="$ROOT/dist/${APP_NAME}.app"
rm -rf "$APP_DIR"
mkdir -p "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Resources"
cp "$BIN_OUT" "$APP_DIR/Contents/MacOS/blurb"
chmod +x "$APP_DIR/Contents/MacOS/blurb"
if [ -d "$ROOT/assets/fonts" ]; then
  mkdir -p "$APP_DIR/Contents/Resources/fonts"
  cp "$ROOT/assets/fonts/"*.ttf "$APP_DIR/Contents/Resources/fonts/"
fi

# Bundle AppIcon.icns directly from our programmatic v1.0.0 Thinking Blurb icon generator
ICON_PNG="$ROOT/../docs/screenshots/icon.png"
if [ -f "$ROOT/scripts/gen_icon.py" ] && command -v python3 >/dev/null 2>&1; then
  python3 "$ROOT/scripts/gen_icon.py" --png "$ICON_PNG" --icns "$APP_DIR/Contents/Resources/AppIcon.icns" >/dev/null 2>&1 || true
fi
if [ ! -f "$APP_DIR/Contents/Resources/AppIcon.icns" ] && [ -f "$ICON_PNG" ] && command -v sips >/dev/null 2>&1 && command -v iconutil >/dev/null 2>&1; then
  ICONSET="$STAGE_DIR/AppIcon.iconset"
  rm -rf "$ICONSET"
  mkdir -p "$ICONSET"
  for sz in 16 32 128 256 512; do
    sips -s format png -z "$sz" "$sz" "$ICON_PNG" --out "$ICONSET/icon_${sz}x${sz}.png" >/dev/null 2>&1 || true
    sz2=$((sz * 2))
    sips -s format png -z "$sz2" "$sz2" "$ICON_PNG" --out "$ICONSET/icon_${sz}x${sz}@2x.png" >/dev/null 2>&1 || true
  done
  iconutil -c icns "$ICONSET" -o "$APP_DIR/Contents/Resources/AppIcon.icns" 2>/dev/null || true
fi

cat > "$APP_DIR/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key><string>en</string>
  <key>CFBundleExecutable</key><string>blurb</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>CFBundleIdentifier</key><string>${BUNDLE_ID}</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleName</key><string>${APP_NAME}</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>1.1.3</string>
  <key>CFBundleVersion</key><string>113</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSScreenCaptureUsageDescription</key><string>Blurb captures selected screen regions to your clipboard and inbox.</string>
</dict>
</plist>
EOF

if [ "$UNSIGNED" -eq 0 ] && [ "$(uname -s)" = "Darwin" ]; then
  SIGN_ID="${BLURB_CODESIGN_ID:-}"
  if [ -z "$SIGN_ID" ]; then
    IDS="$(security find-identity -v -p codesigning 2>/dev/null || true)"
    DEV_ID="$(printf '%s\n' "$IDS" | awk -F'"' '/Developer ID Application:/ {print $2; exit}' || true)"
    if [ -n "$DEV_ID" ]; then
      SIGN_ID="$DEV_ID"
    elif printf '%s\n' "$IDS" | grep -q '"Blurb Dev"'; then
      SIGN_ID="Blurb Dev"
    elif printf '%s\n' "$IDS" | grep -q '"Blurb Local Dev"'; then
      SIGN_ID="Blurb Local Dev"
    fi
  fi
  if [ -n "$SIGN_ID" ]; then
    codesign --force --sign "$SIGN_ID" "$APP_DIR"
    echo "build.sh: signed $APP_DIR with '$SIGN_ID'"
  else
    codesign --force --sign - "$APP_DIR"
    echo "build.sh: ad-hoc signed $APP_DIR (create a 'Blurb Dev' certificate for persistent TCC permissions)"
  fi
fi

echo "build.sh: built $APP_DIR"
