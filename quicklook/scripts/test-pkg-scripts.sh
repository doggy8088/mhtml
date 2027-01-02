#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd -P)"
CLI_POSTINSTALL="$ROOT/quicklook/pkg/scripts/cli/postinstall"
QL_POSTINSTALL="$ROOT/quicklook/pkg/scripts/quicklook/postinstall"

echo "Checking shell script syntax..."
for script in \
  "$ROOT/quicklook/scripts/build-ffi.sh" \
  "$ROOT/quicklook/scripts/build.sh" \
  "$ROOT/quicklook/scripts/package.sh" \
  "$ROOT/quicklook/scripts/package-pkg.sh" \
  "$ROOT/quicklook/scripts/test-pkg-scripts.sh" \
  "$CLI_POSTINSTALL" \
  "$QL_POSTINSTALL"; do
  bash -n "$script"
done

TMP="$(mktemp -d -t mhtml-pkg-test)"
trap 'rm -rf "$TMP"' EXIT

# Test 1: fresh HOME creates ~/.zprofile with ~/.local/bin
HOME1="$TMP/home1"
mkdir -p "$HOME1/.local/bin"
touch "$HOME1/.local/bin/mhtml"
chmod 644 "$HOME1/.local/bin/mhtml"
"$CLI_POSTINSTALL" "dummy.pkg" "$HOME1/.local/bin" "/" "System"
[ -x "$HOME1/.local/bin/mhtml" ]
grep -Fq '.local/bin' "$HOME1/.zprofile"
LINE_COUNT_1="$(grep -Fc '.local/bin' "$HOME1/.zprofile")"
[ "$LINE_COUNT_1" -eq 1 ]

# Test 2: re-run on same HOME is idempotent
"$CLI_POSTINSTALL" "dummy.pkg" "$HOME1/.local/bin" "/" "System"
LINE_COUNT_2="$(grep -Fc '.local/bin' "$HOME1/.zprofile")"
[ "$LINE_COUNT_2" -eq 1 ]

# Test 3: existing ~/.zshrc with .local/bin leaves ~/.zprofile untouched
HOME2="$TMP/home2"
mkdir -p "$HOME2/.local/bin"
printf 'export PATH="$HOME/.local/bin:$PATH"\n' > "$HOME2/.zshrc"
"$CLI_POSTINSTALL" "dummy.pkg" "$HOME2/.local/bin" "/" "System"
[ ! -e "$HOME2/.zprofile" ]

# Test 4: Quick Look postinstall syncs valid built-in theme (airmail)
HOME3="$TMP/home3"
mkdir -p "$HOME3/Library/Application Support/mhtml"
printf 'theme = "airmail"\n' > "$HOME3/Library/Application Support/mhtml/config.toml"
MHTML_PKG_SKIP_REGISTER=1 "$QL_POSTINSTALL" "dummy.pkg" "$HOME3/Applications" "/" "System"
SETTINGS3="$HOME3/Library/Containers/com.doggy8088.mhtml.quicklook.preview/Data/Library/Application Support/mhtml-quicklook/settings.json"
[ -f "$SETTINGS3" ]
python3 -c 'import json, sys; d=json.load(open(sys.argv[1])); assert d["theme"] == "airmail", d' "$SETTINGS3"

# Test 5: Quick Look postinstall falls back to auto for custom theme
HOME4="$TMP/home4"
mkdir -p "$HOME4/Library/Application Support/mhtml"
printf 'theme = "corp"\n' > "$HOME4/Library/Application Support/mhtml/config.toml"
MHTML_PKG_SKIP_REGISTER=1 "$QL_POSTINSTALL" "dummy.pkg" "$HOME4/Applications" "/" "System"
SETTINGS4="$HOME4/Library/Containers/com.doggy8088.mhtml.quicklook.preview/Data/Library/Application Support/mhtml-quicklook/settings.json"
[ -f "$SETTINGS4" ]
python3 -c 'import json, sys; d=json.load(open(sys.argv[1])); assert d["theme"] == "auto", d' "$SETTINGS4"

echo "All pkg script tests passed."
