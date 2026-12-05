#!/opt/homebrew/bin/bash
set -euo pipefail

TARGET=${TARGET:-aarch64-unknown-linux-musl}
PROFILE=${PROFILE:-release}
BIN=${BIN:-live-example}
BASE_TARGET=${TARGET%%.[0-9]*}

case "$PROFILE" in
  release)
    PROFILE_FLAG=(--release)
    PROFILE_DIR=release
    ;;
  dev|debug)
    PROFILE_FLAG=()
    PROFILE_DIR=debug
    ;;
  *)
    echo "unsupported PROFILE=$PROFILE; use release or dev" >&2
    exit 2
    ;;
esac

if ! command -v cargo-zigbuild >/dev/null 2>&1; then
  echo "cargo-zigbuild is required: cargo install cargo-zigbuild" >&2
  exit 1
fi

if ! command -v zig >/dev/null 2>&1; then
  echo "zig is required: brew install zig" >&2
  exit 1
fi

rustup target add "$BASE_TARGET" >/dev/null

OUT="target/$BASE_TARGET/$PROFILE_DIR/$BIN"
TIME_LOG=$(mktemp -t cross-build-linux-aarch64-time.XXXXXX)
trap 'rm -f "$TIME_LOG"' EXIT

printf 'command=cargo zigbuild %s --target %s\n' "${PROFILE_FLAG[*]}" "$TARGET"
printf 'target=%s\n' "$TARGET"
printf 'profile=%s\n' "$PROFILE"

/usr/bin/time -p -o "$TIME_LOG" cargo zigbuild "${PROFILE_FLAG[@]}" --target "$TARGET"

cat "$TIME_LOG"
printf '\n--- toolchain ---\n'
rustc -vV | sed -n '1,6p'
cargo -vV | sed -n '1,6p'
zig version | sed 's/^/zig /'

printf '\n--- binary ---\n'
printf 'path=%s\n' "$OUT"
file "$OUT"
