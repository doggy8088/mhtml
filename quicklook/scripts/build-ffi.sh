#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd -P)"
ARCH="${1:-$(uname -m)}"

case "$ARCH" in
  arm64|aarch64)
    RUST_TARGET="aarch64-apple-darwin"
    ;;
  x64|x86_64)
    RUST_TARGET="x86_64-apple-darwin"
    ;;
  *)
    echo "Unsupported architecture: $ARCH (expected arm64 or x64)" >&2
    exit 1
    ;;
esac

# Prefer rustup toolchain so cross-compilation works even when Homebrew rustc
# precedes ~/.cargo/bin on PATH.
if command -v rustup >/dev/null 2>&1; then
  CARGO_BIN="$(rustup which cargo)"
  RUSTC_BIN="$(rustup which rustc)"
else
  CARGO_BIN="cargo"
  RUSTC_BIN="rustc"
fi

echo "Building mhtml-quicklook-ffi for $RUST_TARGET..." >&2
RUSTC="$RUSTC_BIN" "$CARGO_BIN" build \
  --manifest-path "$ROOT/quicklook/ffi/Cargo.toml" \
  --release \
  --locked \
  --target "$RUST_TARGET" \
  --config "target.$RUST_TARGET.rustflags=['--remap-path-prefix=$ROOT=/mhtml', '--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo']"

LIB_PATH="$ROOT/quicklook/ffi/target/$RUST_TARGET/release/libmhtml_quicklook_ffi.a"
if [ ! -f "$LIB_PATH" ]; then
  echo "Expected static library not found: $LIB_PATH" >&2
  exit 1
fi

echo "$LIB_PATH"
