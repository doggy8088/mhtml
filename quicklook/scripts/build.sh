#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd -P)"
ARCH="$(uname -m)"
SIGNING="auto"
IDENTITY="${APPLE_DEVELOPER_ID_IDENTITY:-Developer ID Application: Duotify Inc. (XKF69LC6US)}"
OUT_DIR=""

while [ $# -gt 0 ]; do
  case "$1" in
    --arch)
      ARCH="$2"
      shift 2
      ;;
    --signing)
      SIGNING="$2"
      shift 2
      ;;
    --identity)
      IDENTITY="$2"
      shift 2
      ;;
    --out-dir)
      OUT_DIR="$2"
      shift 2
      ;;
    *)
      echo "Unknown option: $1" >&2
      exit 1
      ;;
  esac
done

case "$ARCH" in
  arm64|aarch64)
    ARCH="arm64"
    XCODE_ARCH="arm64"
    ;;
  x64|x86_64)
    ARCH="x64"
    XCODE_ARCH="x86_64"
    ;;
  universal)
    ARCH="universal"
    XCODE_ARCH="arm64 x86_64"
    ;;
  *)
    echo "Unsupported architecture: $ARCH (expected arm64, x64, or universal)" >&2
    exit 1
    ;;
esac

if [ -z "$OUT_DIR" ]; then
  OUT_DIR="$ROOT/quicklook/build/$ARCH"
fi
mkdir -p "$OUT_DIR"

VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -n1)"
if [ -z "$VERSION" ]; then
  echo "Could not read version from Cargo.toml" >&2
  exit 1
fi

FFI_LIB="$("$ROOT/quicklook/scripts/build-ffi.sh" "$ARCH")"
FFI_LIB_DIR="$(dirname "$FFI_LIB")"
DERIVED_DIR="$ROOT/quicklook/build/derived-$ARCH"

echo "Building MhtmlQuickLook ($VERSION, $XCODE_ARCH)..." >&2
xcodebuild \
  -project "$ROOT/quicklook/MhtmlQuickLook.xcodeproj" \
  -scheme MhtmlQuickLook \
  -configuration Release \
  -derivedDataPath "$DERIVED_DIR" \
  ARCHS="$XCODE_ARCH" \
  ONLY_ACTIVE_ARCH=NO \
  MARKETING_VERSION="$VERSION" \
  CURRENT_PROJECT_VERSION="$VERSION" \
  MHTML_FFI_LIB_DIR="$FFI_LIB_DIR" \
  CODE_SIGNING_ALLOWED=NO \
  build >&2

BUILT_APP="$DERIVED_DIR/Build/Products/Release/mhtml Quick Look.app"
if [ ! -d "$BUILT_APP" ]; then
  echo "Built app not found: $BUILT_APP" >&2
  exit 1
fi

APP_PATH="$OUT_DIR/mhtml Quick Look.app"
rm -rf "$APP_PATH"
ditto "$BUILT_APP" "$APP_PATH"
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -u "$BUILT_APP" >/dev/null 2>&1 || true

APPEX_PATH="$APP_PATH/Contents/PlugIns/mhtml Quick Look Preview.appex"
if [ ! -d "$APPEX_PATH" ]; then
  echo "Embedded preview extension not found: $APPEX_PATH" >&2
  exit 1
fi

# Sanity-check generated Info.plist metadata before signing
HOST_PLIST="$APP_PATH/Contents/Info.plist"
EXT_PLIST="$APPEX_PATH/Contents/Info.plist"
[ "$(plutil -extract CFBundleIdentifier raw -o - "$HOST_PLIST")" = "com.doggy8088.mhtml.quicklook" ]
[ "$(plutil -extract CFBundleShortVersionString raw -o - "$HOST_PLIST")" = "$VERSION" ]
[ "$(plutil -extract CFBundleIdentifier raw -o - "$EXT_PLIST")" = "com.doggy8088.mhtml.quicklook.preview" ]
[ "$(plutil -extract CFBundleShortVersionString raw -o - "$EXT_PLIST")" = "$VERSION" ]
[ "$(plutil -extract NSExtension.NSExtensionPointIdentifier raw -o - "$EXT_PLIST")" = "com.apple.quicklook.preview" ]
plutil -extract UTImportedTypeDeclarations raw -o - "$HOST_PLIST" >/dev/null

EXT_ENT="$ROOT/quicklook/PreviewExtension/PreviewExtension.entitlements"
HOST_ENT="$ROOT/quicklook/HostApp/HostApp.entitlements"

pick_dev_identity() {
  local identities
  identities="$(security find-identity -v -p codesigning 2>/dev/null || true)"
  local found
  found="$(echo "$identities" | sed -n 's/.*"\(Apple Development:[^"]*\)".*/\1/p' | head -n1)"
  if [ -n "$found" ]; then
    echo "$found"
    return 0
  fi
  found="$(echo "$identities" | sed -n 's/.*"\(Developer ID Application:[^"]*\)".*/\1/p' | head -n1)"
  if [ -n "$found" ]; then
    echo "$found"
    return 0
  fi
  return 1
}

sign_with_identity() {
  local id="$1"
  echo "Signing with identity: $id" >&2
  codesign --force --options runtime --timestamp --sign "$id" \
    --entitlements "$EXT_ENT" "$APPEX_PATH"
  codesign --force --options runtime --timestamp --sign "$id" \
    --entitlements "$HOST_ENT" "$APP_PATH"
}

case "$SIGNING" in
  adhoc)
    echo "Signing ad-hoc..." >&2
    codesign --force --sign - --entitlements "$EXT_ENT" "$APPEX_PATH"
    codesign --force --sign - --entitlements "$HOST_ENT" "$APP_PATH"
    ;;
  auto|dev)
    if DEV_ID="$(pick_dev_identity)"; then
      sign_with_identity "$DEV_ID"
    else
      echo "No Apple Development or Developer ID identity found in keychain." >&2
      echo "Run with --signing adhoc for unsigned compile checks, or install a signing certificate." >&2
      exit 1
    fi
    ;;
  developer-id)
    if [ -z "$IDENTITY" ]; then
      echo "Developer ID identity is empty." >&2
      exit 1
    fi
    sign_with_identity "$IDENTITY"
    # Verify neither binary requests com.apple.security.get-task-allow
    for target in "$APPEX_PATH" "$APP_PATH"; do
      if codesign -d --entitlements - "$target" 2>/dev/null | grep -q "get-task-allow"; then
        echo "Error: $target contains com.apple.security.get-task-allow" >&2
        exit 1
      fi
    done
    ;;
  *)
    echo "Unsupported --signing mode: $SIGNING (expected auto, dev, developer-id, adhoc)" >&2
    exit 1
    ;;
esac

# Verify the Quick Look extension has App Sandbox enabled (required by pkd).
if ! codesign -d --entitlements :- "$APPEX_PATH" 2>/dev/null | grep -q "com.apple.security.app-sandbox"; then
  echo "Error: $APPEX_PATH is missing com.apple.security.app-sandbox entitlement" >&2
  exit 1
fi

if [ "$ARCH" = "universal" ]; then
  for bin in "$APP_PATH/Contents/MacOS/mhtml Quick Look" "$APPEX_PATH/Contents/MacOS/mhtml Quick Look Preview"; do
    lipo_info="$(lipo -info "$bin")"
    echo "$lipo_info" >&2
    echo "$lipo_info" | grep -q "arm64" || { echo "Missing arm64 slice in $bin" >&2; exit 1; }
    echo "$lipo_info" | grep -q "x86_64" || { echo "Missing x86_64 slice in $bin" >&2; exit 1; }
  done
fi

codesign --verify --deep --strict --verbose=2 "$APP_PATH" >&2
echo "$APP_PATH"
