#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
root=$PWD
team=${BEDIZ_STORE_TEAM:?Set BEDIZ_STORE_TEAM to the Apple developer team ID}
base=packaging/macos/Info.plist
version=$(plutil -extract CFBundleShortVersionString raw "$base")
build=$(plutil -extract CFBundleVersion raw "$base")
work="$root/dist/mac-app-store/store-$build"
mkdir -p "$work"
case "${1:-archive}" in
 archive)
    MACOSX_DEPLOYMENT_TARGET=14.0 python3 scripts/cargo-macos-store.py build --locked --offline --release --features mac-app-store --target-dir target/mac-app-store --bin myimage
    exe=target/mac-app-store/release/myimage
    scripts/check-macos-store-imports.sh "$exe"
    if nm -u "$exe" | grep -Eq '_(AXUIElement|AXIsProcessTrusted|CGEventPost)' || strings "$exe" | grep -q 'api.github.com/repos/gokcol/Bediz/releases/latest'; then
        echo 'Unexpected desktop automation or update code in Store binary.' >&2
        exit 1
    fi
    cp "$base" "$work/Info.plist"
    cp packaging/macos/store/Bediz.entitlements packaging/macos/store/project.yml "$work/"
    cd "$work"
    plutil -replace CFBundleIdentifier -string '$(PRODUCT_BUNDLE_IDENTIFIER)' Info.plist
    plutil -replace CFBundleExecutable -string '$(EXECUTABLE_NAME)' Info.plist
    plutil -insert CFBundleDevelopmentRegion -string en Info.plist
    plutil -insert LSApplicationCategoryType -string public.app-category.productivity Info.plist
    plutil -insert NSHumanReadableCopyright -string '© 2026 Orhan Gökçöl' Info.plist
    plutil -insert ITSAppUsesNonExemptEncryption -bool NO Info.plist
    xcodegen generate --spec project.yml
    xcodebuild archive -project Bediz.xcodeproj -scheme Bediz -configuration Release -destination 'generic/platform=macOS' -archivePath "$work/Bediz.xcarchive" -derivedDataPath "$root/target/mac-app-store/DerivedData" DEVELOPMENT_TEAM="$team" MARKETING_VERSION="$version" CURRENT_PROJECT_VERSION="$build" -allowProvisioningUpdates -quiet
    app="$work/Bediz.xcarchive/Products/Applications/Bediz.app"
    "$root/scripts/check-macos-store-imports.sh" "$app/Contents/MacOS/Bediz"
    codesign --verify --strict --deep "$app"
    codesign -d --entitlements - --xml "$app" > signed-entitlements.plist
    /usr/libexec/PlistBuddy -c "Print :com.apple.security.app-sandbox" signed-entitlements.plist | grep -qx true
    ;;
 export|upload)
    cd "$work"
    "$root/scripts/check-macos-store-imports.sh" "$work/Bediz.xcarchive/Products/Applications/Bediz.app/Contents/MacOS/Bediz"
    mode=$1
    python3 - "$mode" "$team" <<'PY'
import sys,plistlib
mode,team=sys.argv[1:]
with open(mode+'.plist','wb') as f:
    plistlib.dump(dict(destination=mode,method='app-store-connect',teamID=team,signingStyle='automatic',manageAppVersionAndBuildNumber=False,uploadSymbols=False,testFlightInternalTestingOnly=False),f)
PY
    xcodebuild -exportArchive -archivePath "$work/Bediz.xcarchive" -exportOptionsPlist "$work/$mode.plist" -exportPath "$work/$mode" -allowProvisioningUpdates
    ;;
 *) echo "Choose archive, export or upload." >&2; exit 2 ;;
esac
