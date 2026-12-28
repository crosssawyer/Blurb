#!/usr/bin/env bash
# Download, SHA-256-verify, and unpack the Blood 0.0.25 toolchain and pinned pkg/*
# from public anomalyco/blood (no GitHub token required):
#   - Blood 0.0.25 compiler + bundled std-store (v0.0.25)
#   - Pinned upstream pkg/{abi,objc,ui,bsqlite,verify,color,gpu,motion,image}
#     (commit 427981f4d5a53da52eaa1f70b75170bd23c2de46)
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BLOOD_VER="0.0.25"
REV="427981f4d"
BLOOD_REPO="anomalyco/blood"
BLOOD_GIT_URL="${BLOOD_GIT_URL:-https://github.com/${BLOOD_REPO}.git}"
BLOOD_TAG="v${BLOOD_VER}"

BLOOD_PKG_COMMIT="427981f4d5a53da52eaa1f70b75170bd23c2de46"
PKG_TREE_SHA256="516c06b1cfc0a5f11f258635ce57ca7149e19fb54e765d656862b1b0674edd42"
IMAGE_TREE_SHA256="f5ef9da59a269d359372a3abb02f248a8407bb8b24c973d566622fd36af3b20d"

DEST="$ROOT/.toolchain/live-${REV}"
STAMP="$DEST/.sha256"
FORCE=0

while [[ $# -gt 0 ]]; do
  case "$1" in
    --force) FORCE=1; shift ;;
    *) printf 'usage: scripts/install-toolchain.sh [--force]\n' >&2; exit 2 ;;
  esac
done

HOST_OS="$(uname -s)"
HOST_ARCH="$(uname -m)"
case "${HOST_OS}/${HOST_ARCH}" in
  Darwin/arm64)
    PLATFORM="macos-arm64"
    EXPECTED_SHA256="d480f13c805a11a829297fd5dcc9cb0cef71fbcbbacae87725dd3edaabdbe566"
    ;;
  Linux/x86_64)
    PLATFORM="linux-x86_64"
    EXPECTED_SHA256="0c5e90877eda2a174500dbe02f37b35b0c5e771a7e60919b3eb42cb517fd7e84"
    ;;
  Linux/aarch64|Linux/arm64)
    PLATFORM="linux-arm64"
    ARCHIVE_EXT="tar.gz"
    EXPECTED_SHA256="68a0dd09f4386ee8a39c4120857e015fc94afa1830ca98341bb7a0fb294b2249"
    ;;
  MINGW*/x86_64|MSYS*/x86_64|CYGWIN*/x86_64)
    PLATFORM="windows-x86_64"
    ARCHIVE_EXT="zip"
    EXPECTED_SHA256="5a1b0c39c73243f5371d05e60f9f9880255f1d8e3b5069a86c4c77f4bf81b914"
    ;;
  *)
    printf 'install-toolchain.sh: unsupported platform %s/%s\n' "$HOST_OS" "$HOST_ARCH" >&2
    exit 1
    ;;
esac

ARCHIVE_EXT="${ARCHIVE_EXT:-tar.gz}"
TAR_NAME="blood-${BLOOD_VER}-${PLATFORM}.${ARCHIVE_EXT}"
BLOOD_URL="https://github.com/${BLOOD_REPO}/releases/download/${BLOOD_TAG}/${TAR_NAME}"

verify_sha256() {
  local expected="$1"
  local file="$2"
  if [[ "$HOST_OS" == "Darwin" ]] && command -v shasum >/dev/null 2>&1; then
    printf '%s  %s\n' "$expected" "$file" | shasum -a 256 -c - >/dev/null
  else
    printf '%s  %s\n' "$expected" "$file" | sha256sum -c - >/dev/null
  fi
}

compute_tree_sha256() {
  local base="$1"
  shift
  (
    cd "$base"
    local hasher=()
    if [[ "$HOST_OS" == "Darwin" ]] && command -v shasum >/dev/null 2>&1; then
      hasher=(shasum -a 256)
    else
      hasher=(sha256sum -b)
    fi
    LC_ALL=C find "$@" -type f | LC_ALL=C sort | tr '\n' '\0' \
      | xargs -0 "${hasher[@]}" \
      | tr -d '\r' \
      | sed 's/^\([0-9a-f]\{64\}\) [ *]/\1  /' \
      | "${hasher[@]}" \
      | awk '{print $1}'
  )
}

mkdir -p "$DEST"

# 1. Blood 0.0.25 compiler + bundled std-store
BLOOD_EXE="blood"
[[ "$PLATFORM" == "windows-x86_64" ]] && BLOOD_EXE="blood.exe"
if [[ "$FORCE" -eq 1 || ! -x "$DEST/bin/$BLOOD_EXE" || ! -f "$STAMP" || "$(tr -d '\r' < "$STAMP")" != "$EXPECTED_SHA256" ]]; then
  TMP_DL="$(mktemp -d "${TMPDIR:-/tmp}/blood-tc.XXXXXX")"
  trap 'rm -rf "$TMP_DL"' EXIT
  printf 'Downloading Blood %s (%s)...\n' "$BLOOD_VER" "$PLATFORM" >&2
  curl -fsSL --retry 3 --retry-delay 2 "$BLOOD_URL" -o "$TMP_DL/$TAR_NAME"
  verify_sha256 "$EXPECTED_SHA256" "$TMP_DL/$TAR_NAME"
  mkdir -p "$TMP_DL/unpack"
  if [[ "$ARCHIVE_EXT" == "zip" ]]; then
    if [[ -x "/c/Windows/System32/tar.exe" ]]; then
      "/c/Windows/System32/tar.exe" -xf "$(cygpath -w "$TMP_DL/$TAR_NAME")" -C "$(cygpath -w "$TMP_DL/unpack")"
    else
      unzip -q "$TMP_DL/$TAR_NAME" -d "$TMP_DL/unpack"
    fi
  else
    tar -xzf "$TMP_DL/$TAR_NAME" -C "$TMP_DL/unpack"
  fi
  rm -rf "$DEST/bin" "$DEST/share"
  mkdir -p "$DEST/bin"
  if [[ -x "$TMP_DL/unpack/$BLOOD_EXE" ]]; then
    cp -R "$TMP_DL/unpack/"* "$DEST/bin/"
  elif [[ -x "$TMP_DL/unpack/bin/$BLOOD_EXE" ]]; then
    cp -R "$TMP_DL/unpack/bin/"* "$DEST/bin/"
    if [[ -d "$TMP_DL/unpack/share" ]]; then
      cp -R "$TMP_DL/unpack/share" "$DEST/share"
    fi
  else
    FOUND_BIN="$(find "$TMP_DL/unpack" -name "$BLOOD_EXE" -type f | head -n 1)"
    if [[ -z "$FOUND_BIN" ]]; then
      printf 'install-toolchain.sh: could not locate %s in archive\n' "$BLOOD_EXE" >&2
      exit 1
    fi
    FOUND_DIR="$(dirname "$FOUND_BIN")"
    cp -R "$FOUND_DIR/"* "$DEST/bin/"
  fi
  chmod +x "$DEST/bin/$BLOOD_EXE"
  printf '%s\n' "$EXPECTED_SHA256" > "$STAMP.tmp"
  mv -f "$STAMP.tmp" "$STAMP"
  rm -rf "$TMP_DL"
  trap - EXIT
  printf 'Installed Blood %s into %s/bin/%s\n' "$BLOOD_VER" "$DEST" "$BLOOD_EXE" >&2
fi

# 2. Pinned upstream pkg/*
PKG_DEST="$DEST/pkg"
PKG_STAMP="$PKG_DEST/.sha256"
IMG_DEST="$PKG_DEST/image"
IMG_STAMP="$IMG_DEST/.sha256"
NEED_PKG=1
NEED_IMG=1
if [[ "$FORCE" -eq 0 && -f "$PKG_DEST/abi/package.blood" && -f "$PKG_DEST/objc/package.blood" \
      && -d "$PKG_DEST/ui/tokens" && -f "$PKG_STAMP" && "$(tr -d '\r' < "$PKG_STAMP")" == "$PKG_TREE_SHA256" ]]; then
  NEED_PKG=0
fi
if [[ "$FORCE" -eq 0 && -f "$IMG_DEST/package.blood" && -f "$IMG_STAMP" && "$(tr -d '\r' < "$IMG_STAMP")" == "$IMAGE_TREE_SHA256" ]]; then
  NEED_IMG=0
fi

if [[ "$NEED_PKG" -eq 1 || "$NEED_IMG" -eq 1 ]]; then
  TMP_PKG="$(mktemp -d "${TMPDIR:-/tmp}/blood-pkg.XXXXXX")"
  trap 'rm -rf "$TMP_PKG"' EXIT
  REPO_DIR="$TMP_PKG/blood.git"
  UNPACK="$TMP_PKG/unpack"
  mkdir -p "$REPO_DIR" "$UNPACK" "$PKG_DEST"

  printf 'Fetching pinned pkg/* from %s (%s)...\n' "$BLOOD_GIT_URL" "${BLOOD_PKG_COMMIT:0:10}" >&2
  git -C "$REPO_DIR" init -q --bare
  git -C "$REPO_DIR" config core.autocrlf false
  git -C "$REPO_DIR" remote add origin "$BLOOD_GIT_URL"
  GIT_TERMINAL_PROMPT=0 git -C "$REPO_DIR" -c credential.helper= \
    fetch -q --depth 1 --filter=blob:none --no-tags origin "$BLOOD_PKG_COMMIT"

  if [[ "$NEED_PKG" -eq 1 ]]; then
    GIT_TERMINAL_PROMPT=0 git -C "$REPO_DIR" -c credential.helper= \
      archive "$BLOOD_PKG_COMMIT" pkg/abi pkg/objc pkg/ui pkg/bsqlite pkg/verify pkg/color pkg/gpu pkg/motion \
      | tar -x -C "$UNPACK"
    ACTUAL_PKG_SHA="$(compute_tree_sha256 "$UNPACK/pkg" abi objc ui bsqlite verify color gpu motion)"
    if [[ "$ACTUAL_PKG_SHA" != "$PKG_TREE_SHA256" ]]; then
      printf 'install-toolchain.sh: pkg/* SHA-256 mismatch (expected %s, got %s)\n' "$PKG_TREE_SHA256" "$ACTUAL_PKG_SHA" >&2
      exit 1
    fi
    for p in abi objc ui bsqlite verify color gpu motion; do
      rm -rf "$PKG_DEST/$p"
      mv "$UNPACK/pkg/$p" "$PKG_DEST/$p"
    done
    printf '%s\n' "$PKG_TREE_SHA256" > "$PKG_STAMP.tmp"
    mv -f "$PKG_STAMP.tmp" "$PKG_STAMP"
  fi

  if [[ "$NEED_IMG" -eq 1 ]]; then
    GIT_TERMINAL_PROMPT=0 git -C "$REPO_DIR" -c credential.helper= \
      archive "$BLOOD_PKG_COMMIT" pkg/image \
      | tar -x -C "$UNPACK"
    ACTUAL_IMG_SHA="$(compute_tree_sha256 "$UNPACK/pkg" image)"
    if [[ "$ACTUAL_IMG_SHA" != "$IMAGE_TREE_SHA256" ]]; then
      printf 'install-toolchain.sh: pkg/image SHA-256 mismatch (expected %s, got %s)\n' "$IMAGE_TREE_SHA256" "$ACTUAL_IMG_SHA" >&2
      exit 1
    fi
    rm -rf "$IMG_DEST"
    mv "$UNPACK/pkg/image" "$IMG_DEST"
    printf '%s\n' "$IMAGE_TREE_SHA256" > "$IMG_STAMP.tmp"
    mv -f "$IMG_STAMP.tmp" "$IMG_STAMP"
  fi

  rm -rf "$TMP_PKG"
  trap - EXIT
  printf 'Installed Blood pkg snapshot (%s) into %s\n' "$REV" "$PKG_DEST" >&2
fi
