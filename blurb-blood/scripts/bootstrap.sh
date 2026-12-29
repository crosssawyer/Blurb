#!/usr/bin/env bash
# Bootstrap Blurb Blood (Blood 0.0.25):
#   1. Links pinned Blood 0.0.25 compiler into .toolchain/blood-0.0.25
#   2. Syncs upstream pkg/{abi,objc,ui,bsqlite,verify,color,gpu,motion,image} into ./pkg/
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
source "$ROOT/scripts/lib.sh"

REV="427981f4d"
LIVE_TC_DIR="$ROOT/.toolchain/live-${REV}"
BLOOD_LINK="$ROOT/.toolchain/blood-${BLOOD_VER}"

mkdir -p "$ROOT/.toolchain"

if [ -x "$LIVE_TC_DIR/bin/blood.exe" ]; then
  BLOOD="$LIVE_TC_DIR/bin/blood.exe"
  ln -sfn "$LIVE_TC_DIR/bin/blood.exe" "${BLOOD_LINK}.exe" 2>/dev/null || cp "$LIVE_TC_DIR/bin/blood.exe" "${BLOOD_LINK}.exe"
elif [ -x "$LIVE_TC_DIR/bin/blood" ]; then
  ln -sfn "$LIVE_TC_DIR/bin/blood" "$BLOOD_LINK"
  BLOOD="$BLOOD_LINK"
else
  echo "bootstrap.sh: missing Blood ${BLOOD_VER}; run bash scripts/install-toolchain.sh first" >&2
  exit 1
fi

# Drop stale .blood/store if compiler vintage changed
CUR_VINTAGE="$("$BLOOD" --version 2>/dev/null | head -n 1 | tr -d '\r' || true)"
if [ -n "$CUR_VINTAGE" ] && [ -d "$ROOT/.blood/store" ] && [ "$(cat "$ROOT/.blood/.store-version" 2>/dev/null || true)" != "$CUR_VINTAGE" ]; then
  echo "bootstrap.sh: compiler vintage changed; clearing stale .blood/store..."
  rm -rf "$ROOT/.blood/store"
fi
mkdir -p "$ROOT/.blood"
if [ -n "$CUR_VINTAGE" ]; then
  printf '%s\n' "$CUR_VINTAGE" > "$ROOT/.blood/.store-version"
fi

# Sync upstream pkg/* (gitignored, never forked)
mkdir -p "$ROOT/pkg"
for p in abi objc ui bsqlite verify color gpu motion image; do
  if [ ! -d "$LIVE_TC_DIR/pkg/$p" ]; then
    echo "bootstrap.sh: missing $LIVE_TC_DIR/pkg/$p; run bash scripts/install-toolchain.sh" >&2
    exit 1
  fi
  rm -rf "$ROOT/pkg/$p"
  cp -R "$LIVE_TC_DIR/pkg/$p" "$ROOT/pkg/$p"
done
# Upstream guide_tests.blood documents that it only checks when no downstream package depends on ui.app
rm -f "$ROOT/pkg/ui/app/guide_tests.blood"

echo "bootstrap.sh: ready (Blood $CUR_VINTAGE)"
