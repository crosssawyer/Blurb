#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP_DIR="$ROOT/dist/Blurb Dev.app"
if [ ! -d "$APP_DIR" ]; then
  "$ROOT/scripts/build.sh" --dev --fast
fi
open "$APP_DIR"
