#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd -P)"
OUT_DIR="$ROOT/quicklook/dist"
UNSIGNED=0
NO_NOTARIZE=0
KEYCHAIN_PROFILE="${APPLE_NOTARY_KEYCHAIN_PROFILE:-apple-notary}"
APP_IDENTITY="${APPLE_DEVELOPER_ID_IDENTITY:-Developer ID Application: Duotify Inc. (XKF69LC6US)}"
INSTALLER_IDENTITY="${APPLE_DEVELOPER_ID_INSTALLER_IDENTITY:-Developer ID Installer: Duotify Inc. (XKF69LC6US)}"
NOTARY_TIMEOUT="${NOTARY_TIMEOUT:-1h}"

while [ $# -gt 0 ]; do
  case "$1" in
    --out-dir)
      OUT_DIR="$2"
      shift 2
      ;;
    --unsigned)
      UNSIGNED=1
      shift
      ;;
    --no-notarize)
      NO_NOTARIZE=1
      shift
      ;;
    --keychain-profile)
      KEYCHAIN_PROFILE="$2"
      shift 2
      ;;
    --app-identity)
      APP_IDENTITY="$2"
      shift 2
      ;;
    --installer-identity)
      INSTALLER_IDENTITY="$2"
      shift 2
      ;;
    *)
      echo "Unknown option: $1" >&2
      exit 1
      ;;
  esac
done

VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -n1)"
if [ -z "$VERSION" ]; then
  echo "Could not read version from Cargo.toml" >&2
  exit 1
fi

# Prefer rustup toolchain so cross-compilation works even when Homebrew rustc
# precedes ~/.cargo/bin on PATH.
if command -v rustup >/dev/null 2>&1; then
  CARGO_BIN="$(rustup which cargo)"
  RUSTC_BIN="$(rustup which rustc)"
else
  CARGO_BIN="cargo"
  RUSTC_BIN="rustc"
fi

mkdir -p "$OUT_DIR"
TMPDIR_PKG="$(mktemp -d -t mhtml-macos-pkg)"
trap 'rm -rf "$TMPDIR_PKG"' EXIT

build_cli_target() {
  local rust_target="$1"
  echo "Building mhtml CLI for $rust_target..." >&2
  RUSTC="$RUSTC_BIN" "$CARGO_BIN" build \
    --manifest-path "$ROOT/Cargo.toml" \
    --release \
    --locked \
    --target "$rust_target" \
    --config "target.$rust_target.rustflags=['--remap-path-prefix=$ROOT=/mhtml', '--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo']"
}

build_cli_target "aarch64-apple-darwin"
build_cli_target "x86_64-apple-darwin"

CLI_ROOT="$TMPDIR_PKG/cli-root"
mkdir -p "$CLI_ROOT"
CLI_BIN="$CLI_ROOT/mhtml"
lipo -create \
  "$ROOT/target/aarch64-apple-darwin/release/mhtml" \
  "$ROOT/target/x86_64-apple-darwin/release/mhtml" \
  -output "$CLI_BIN"
chmod 755 "$CLI_BIN"

CLI_LIPO="$(lipo -info "$CLI_BIN")"
echo "$CLI_LIPO" >&2
echo "$CLI_LIPO" | grep -q "arm64" || { echo "Missing arm64 slice in $CLI_BIN" >&2; exit 1; }
echo "$CLI_LIPO" | grep -q "x86_64" || { echo "Missing x86_64 slice in $CLI_BIN" >&2; exit 1; }

if [ "$UNSIGNED" -eq 0 ]; then
  echo "Signing mhtml CLI with identity: $APP_IDENTITY" >&2
  codesign --force --options runtime --timestamp --sign "$APP_IDENTITY" "$CLI_BIN"
  codesign --verify --strict --verbose=2 "$CLI_BIN" >&2
  SIGNING_MODE="developer-id"
else
  SIGNING_MODE="adhoc"
fi

QL_ROOT="$TMPDIR_PKG/ql-root"
mkdir -p "$QL_ROOT"
"$ROOT/quicklook/scripts/build.sh" \
  --arch universal \
  --signing "$SIGNING_MODE" \
  --identity "$APP_IDENTITY" \
  --out-dir "$QL_ROOT" >/dev/null

PKGS_DIR="$TMPDIR_PKG/pkgs"
mkdir -p "$PKGS_DIR"

echo "Building component package: mhtml-cli.pkg..." >&2
pkgbuild \
  --root "$CLI_ROOT" \
  --identifier "com.doggy8088.mhtml.pkg.cli" \
  --version "$VERSION" \
  --install-location ".local/bin" \
  --scripts "$ROOT/quicklook/pkg/scripts/cli" \
  "$PKGS_DIR/mhtml-cli.pkg" >&2

QL_PLIST="$TMPDIR_PKG/ql-components.plist"
pkgbuild --analyze --root "$QL_ROOT" "$QL_PLIST" >&2
plutil -replace 0.BundleIsRelocatable -bool false "$QL_PLIST"

echo "Building component package: mhtml-quicklook.pkg..." >&2
pkgbuild \
  --root "$QL_ROOT" \
  --component-plist "$QL_PLIST" \
  --identifier "com.doggy8088.mhtml.pkg.quicklook" \
  --version "$VERSION" \
  --install-location "Applications" \
  --scripts "$ROOT/quicklook/pkg/scripts/quicklook" \
  "$PKGS_DIR/mhtml-quicklook.pkg" >&2

DIST_XML="$TMPDIR_PKG/distribution.xml"
sed "s/{{VERSION}}/$VERSION/g" "$ROOT/quicklook/pkg/distribution.xml.in" > "$DIST_XML"

PKG_NAME="mhtml-macos-universal.pkg"
FINAL_PKG="$OUT_DIR/$PKG_NAME"
rm -f "$FINAL_PKG" "$FINAL_PKG.sha256"

PRODUCTBUILD_ARGS=(
  --distribution "$DIST_XML"
  --resources "$ROOT/quicklook/pkg/resources"
  --package-path "$PKGS_DIR"
)

if [ "$UNSIGNED" -eq 0 ]; then
  echo "Building and signing product archive: $PKG_NAME..." >&2
  PRODUCTBUILD_ARGS+=(--sign "$INSTALLER_IDENTITY" --timestamp)
else
  echo "Building unsigned product archive: $PKG_NAME..." >&2
fi

productbuild "${PRODUCTBUILD_ARGS[@]}" "$FINAL_PKG" >&2

if [ "$UNSIGNED" -eq 0 ]; then
  echo "Verifying installer signature..." >&2
  pkgutil --check-signature "$FINAL_PKG" >&2

  if [ "$NO_NOTARIZE" -eq 0 ]; then
    NOTARY_ARGS=()
    if [ -n "${APPLE_NOTARY_KEY_PATH:-}" ]; then
      if [ -z "${APPLE_NOTARY_KEY_ID:-}" ] || [ -z "${APPLE_NOTARY_ISSUER_ID:-}" ]; then
        echo "APPLE_NOTARY_KEY_ID and APPLE_NOTARY_ISSUER_ID are required with APPLE_NOTARY_KEY_PATH." >&2
        exit 1
      fi
      NOTARY_ARGS=(--key "$APPLE_NOTARY_KEY_PATH" --key-id "$APPLE_NOTARY_KEY_ID" --issuer "$APPLE_NOTARY_ISSUER_ID")
    else
      NOTARY_ARGS=(--keychain-profile "$KEYCHAIN_PROFILE")
    fi

    echo "Submitting $PKG_NAME to Apple notary service..." >&2
    RESULT_JSON="$(xcrun notarytool submit "$FINAL_PKG" "${NOTARY_ARGS[@]}" --wait --timeout "$NOTARY_TIMEOUT" --output-format json)"
    echo "$RESULT_JSON" >&2

    SUBMISSION_ID="$(python3 -c 'import json, sys; print(json.load(sys.stdin).get("id", ""))' <<< "$RESULT_JSON")"
    STATUS="$(python3 -c 'import json, sys; print(json.load(sys.stdin).get("status", ""))' <<< "$RESULT_JSON")"

    if [ "$STATUS" != "Accepted" ]; then
      echo "Notarization failed with status: $STATUS" >&2
      if [ -n "$SUBMISSION_ID" ]; then
        xcrun notarytool log "$SUBMISSION_ID" "${NOTARY_ARGS[@]}" >&2 || true
      fi
      exit 1
    fi

    echo "Stapling notarization ticket..." >&2
    xcrun stapler staple "$FINAL_PKG" >&2
    xcrun stapler validate "$FINAL_PKG" >&2
    echo "Verifying Gatekeeper assessment..." >&2
    spctl -a -vvv -t install "$FINAL_PKG" >&2
  fi
fi

(cd "$OUT_DIR" && shasum -a 256 "$PKG_NAME" > "$PKG_NAME.sha256")
(cd "$OUT_DIR" && shasum -a 256 -c "$PKG_NAME.sha256" >&2)

echo "Packaged: $FINAL_PKG" >&2
echo "$FINAL_PKG"
