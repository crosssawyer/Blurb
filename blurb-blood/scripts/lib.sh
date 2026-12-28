# Shared shell helpers for Blurb Blood scripts (sourced; expects ROOT to be set).
BLOOD_VER="${BLOOD_VER:-0.0.25}"
if [ -n "${BLURB_BLOOD:-}" ]; then
  BLOOD="$BLURB_BLOOD"
else
  BLOOD="$ROOT/.toolchain/blood-$BLOOD_VER"
fi

blurb_now_ms() {
  local ms
  ms="$(date +%s%3N 2>/dev/null || true)"
  case "$ms" in
    ''|*[!0-9]*)
      perl -MTime::HiRes=time -e 'printf "%d\n", int(time() * 1000)' 2>/dev/null \
        || printf '%s000\n' "$(date +%s)"
      ;;
    *) printf '%s\n' "$ms" ;;
  esac
}
