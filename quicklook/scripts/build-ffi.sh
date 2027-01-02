#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd -P)"
ARCH="${1:-$(uname -m)}"

# Prefer rustup toolchain so cross-compilation works even when Homebrew rustc
# precedes ~/.cargo/bin on PATH.
if command -v rustup >/dev/null 2>&1; then
  CARGO_BIN="$(rustup which cargo)"
  RUSTC_BIN="$(rustup which rustc)"
else
  CARGO_BIN="cargo"
  RUSTC_BIN="rustc"
fi

build_target() {
  local rust_target="$1"
  echo "Building mhtml-quicklook-ffi for $rust_target..." >&2
  RUSTC="$RUSTC_BIN" "$CARGO_BIN" build \
    --manifest-path "$ROOT/quicklook/ffi/Cargo.toml" \
    --release \
    --locked \
    --target "$rust_target" \
    --config "target.$rust_target.rustflags=['--remap-path-prefix=$ROOT=/mhtml', '--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo']"

  local lib_path="$ROOT/quicklook/ffi/target/$rust_target/release/libmhtml_quicklook_ffi.a"
  if [ ! -f "$lib_path" ]; then
    echo "Expected static library not found: $lib_path" >&2
    exit 1
  fi
  echo "$lib_path"
}

case "$ARCH" in
  arm64|aarch64)
    build_target "aarch64-apple-darwin"
    ;;
  x64|x86_64)
    build_target "x86_64-apple-darwin"
    ;;
  universal)
    ARM64_LIB="$(build_target "aarch64-apple-darwin")"
    X64_LIB="$(build_target "x86_64-apple-darwin")"
    UNIVERSAL_DIR="$ROOT/quicklook/ffi/target/universal-apple-darwin/release"
    UNIVERSAL_LIB="$UNIVERSAL_DIR/libmhtml_quicklook_ffi.a"
    mkdir -p "$UNIVERSAL_DIR"
    lipo -create "$ARM64_LIB" "$X64_LIB" -output "$UNIVERSAL_LIB"
    LIPO_INFO="$(lipo -info "$UNIVERSAL_LIB")"
    echo "$LIPO_INFO" >&2
    echo "$LIPO_INFO" | grep -q "arm64" || { echo "Missing arm64 slice in $UNIVERSAL_LIB" >&2; exit 1; }
    echo "$LIPO_INFO" | grep -q "x86_64" || { echo "Missing x86_64 slice in $UNIVERSAL_LIB" >&2; exit 1; }
    echo "$UNIVERSAL_LIB"
    ;;
  *)
    echo "Unsupported architecture: $ARCH (expected arm64, x64, or universal)" >&2
    exit 1
    ;;
esac
