#!/bin/sh
# Exercise the actual entitlements in an isolated test application, with
# disposable pixels only. Never open the user's library or capture a screen.
set -eu
cd "$(dirname "$0")/.."
mkdir -p dist/mac-app-store
work=$(mktemp -d "$PWD/dist/mac-app-store/tests.XXXXXX")
export BEDIZ_STORE_CANARY="$work/outside"
printf '%s\n' 'outside the application' > "$BEDIZ_STORE_CANARY"
python3 scripts/cargo-macos-store.py test --locked --offline --features mac-app-store --bin myimage --no-run --message-format=json > "$work/build.json"
binary=$(python3 -c 'import json,sys
for line in sys.stdin:
    msg=json.loads(line)
    if msg.get("executable") and msg["target"]["name"]=="myimage": print(msg["executable"])' < "$work/build.json")
app="$work/Bediz Store Tests.app"
exe="$app/Contents/MacOS/Bediz"
mkdir -p "$app/Contents/MacOS"
scripts/check-macos-store-imports.sh "$binary"
install -m 755 "$binary" "$exe"
plist="$app/Contents/Info.plist"
cp packaging/macos/Info.plist "$plist"
plutil -remove CFBundleDocumentTypes "$plist"
plutil -remove UTExportedTypeDeclarations "$plist"
# A new signature must not request access to a previous test container.
export BEDIZ_STORE_TEST_ID="io.github.gokcol.bediz.store.tests.$(uuidgen)"
plutil -replace CFBundleIdentifier -string "$BEDIZ_STORE_TEST_ID" "$plist"
plutil -replace CFBundleName -string "Bediz Store Tests" "$plist"
codesign --force --options runtime --timestamp=none --entitlements packaging/macos/store/Bediz.entitlements --sign "${BEDIZ_TEST_SIGN_IDENTITY:--}" "$app"
codesign --verify --strict "$app"
for phase in save reopen; do
    BEDIZ_STORE_PHASE="$phase" "$exe" --ignored --exact mac_store::tests::signed_library_round_trip --nocapture
    grep -qx 'outside the application' "$BEDIZ_STORE_CANARY"
done
"$exe" --quiet
