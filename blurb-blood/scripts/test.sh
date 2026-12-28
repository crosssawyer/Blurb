#!/usr/bin/env bash
# Line-budget check (<= 800 lines per .blood/.m/.h file) and warm Blood 0.0.25 workspace tests.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

source "$ROOT/scripts/lib.sh"
DB="${BLOOD_DB:-$ROOT/.blood/store}"
[ -x "$BLOOD" ] || { echo "test.sh: run ./scripts/bootstrap.sh first" >&2; exit 1; }

# 1. File line-budget invariant (<= 800 lines per source file)
OVER=0
while IFS= read -r f; do
  n="$(wc -l < "$f" | tr -d ' ')"
  if [ "$n" -gt 800 ]; then
    echo "test.sh: LINE BUDGET EXCEEDED: $f has $n lines (max 800)" >&2
    OVER=1
  fi
done < <(find cmd src libs -type f \( -name '*.blood' -o -name '*.m' -o -name '*.h' \) 2>/dev/null | sort)
[ "$OVER" -eq 0 ] || exit 1

# 2. Warm Blood store + unit tests
if [ ! -d "$DB" ]; then
  "$BLOOD" --db "$DB" load "$ROOT"
fi

TEST_FILES=()
while IFS= read -r f; do
  [ -n "$f" ] && TEST_FILES+=("$f")
done < <(find cmd src libs -type f -name '*_tests.blood' 2>/dev/null | sort)

"$BLOOD" --db "$DB" check cmd/blurb
if [ "${#TEST_FILES[@]}" -gt 0 ]; then
  "$BLOOD" --db "$DB" test "${TEST_FILES[@]}"
fi
echo "test.sh: all checks & tests passed"
