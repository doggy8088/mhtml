#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd -P)"
ARCH="$(uname -m)"
OUT_DIR="$ROOT/quicklook/dist"
KEYCHAIN_PROFILE="${APPLE_NOTARY_KEYCHAIN_PROFILE:-apple-notary}"
IDENTITY="${APPLE_DEVELOPER_ID_IDENTITY:-Developer ID Application: Duotify Inc. (XKF69LC6US)}"
NOTARY_TIMEOUT="${NOTARY_TIMEOUT:-1h}"

while [ $# -gt 0 ]; do
  case "$1" in
    --arch)
      ARCH="$2"
      shift 2
      ;;
    --out-dir)
      OUT_DIR="$2"
      shift 2
      ;;
    --keychain-profile)
      KEYCHAIN_PROFILE="$2"
      shift 2
      ;;
    --identity)
      IDENTITY="$2"
      shift 2
      ;;
    *)
      echo "Unknown option: $1" >&2
      exit 1
      ;;
  esac
done

case "$ARCH" in
  arm64|aarch64) ARCH="arm64" ;;
  x64|x86_64) ARCH="x64" ;;
  *)
    echo "Unsupported architecture: $ARCH (expected arm64 or x64)" >&2
    exit 1
    ;;
esac

mkdir -p "$OUT_DIR"
TMPDIR_PKG="$(mktemp -d -t mhtml-ql-pkg)"
trap 'rm -rf "$TMPDIR_PKG"' EXIT

APP_PATH="$("$ROOT/quicklook/scripts/build.sh" --arch "$ARCH" --signing developer-id --identity "$IDENTITY" --out-dir "$TMPDIR_PKG/out")"
SUBMIT_ZIP="$TMPDIR_PKG/submit.zip"

echo "Creating submission archive for Apple notarization..." >&2
ditto -c -k --keepParent "$APP_PATH" "$SUBMIT_ZIP"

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

echo "Submitting mhtml-quicklook-darwin-$ARCH to Apple notary service..." >&2
RESULT_JSON="$(xcrun notarytool submit "$SUBMIT_ZIP" "${NOTARY_ARGS[@]}" --wait --timeout "$NOTARY_TIMEOUT" --output-format json)"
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
xcrun stapler staple "$APP_PATH"
xcrun stapler validate "$APP_PATH"

echo "Verifying signed and stapled app..." >&2
codesign --verify --deep --strict --verbose=4 "$APP_PATH"
spctl -a -vvv -t exec "$APP_PATH"

ASSET_NAME="mhtml-quicklook-darwin-$ARCH.zip"
FINAL_ZIP="$OUT_DIR/$ASSET_NAME"
rm -f "$FINAL_ZIP" "$FINAL_ZIP.sha256"
ditto -c -k --keepParent "$APP_PATH" "$FINAL_ZIP"
(cd "$OUT_DIR" && shasum -a 256 "$ASSET_NAME" > "$ASSET_NAME.sha256")
(cd "$OUT_DIR" && shasum -a 256 -c "$ASSET_NAME.sha256")

echo "Packaged: $FINAL_ZIP" >&2
echo "$FINAL_ZIP"
