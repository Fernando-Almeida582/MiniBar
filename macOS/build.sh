#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
NAME='MiniBar'
EXE='MiniBar'
OUT="${OUTPUT_DIR:-$PWD/dist}"
mkdir -p "$OUT" build/module-cache
SDK="$(xcrun --sdk macosx --show-sdk-path)"
for ARCH in arm64 x86_64; do
  xcrun swiftc -swift-version 5 -parse-as-library -O -sdk "$SDK" \
    -target "$ARCH-apple-macos14.0" -module-cache-path "$PWD/build/module-cache" \
    Sources/*.swift -o "build/$EXE-$ARCH" -lsqlite3
 done
STAGE="$(mktemp -d "${TMPDIR:-/tmp}/macos-build.XXXXXX")"
trap 'rm -rf "$STAGE"' EXIT
APP="$STAGE/$NAME.app"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp Info.plist "$APP/Contents/Info.plist"
xcrun lipo -create "build/$EXE-arm64" "build/$EXE-x86_64" -output "$APP/Contents/MacOS/$EXE"
chmod +x "$APP/Contents/MacOS/$EXE"
if [[ -d BrowserExtension ]]; then
  ditto -c -k --keepParent BrowserExtension "$OUT/MiniBar-BrowserExtension.zip"
fi
xcrun swift -module-cache-path "$PWD/build/module-cache" Tools/MakeIcon.swift "../App/Resources/MiniBar.ico" "$APP/Contents/Resources/AppIcon.icns"
xattr -cr "$APP"
codesign --force --sign "${SIGN_IDENTITY:--}" --options runtime --entitlements entitlements.plist "$APP"
codesign --verify --strict "$APP"
xcrun lipo "$APP/Contents/MacOS/$EXE" -verify_arch arm64
xcrun lipo "$APP/Contents/MacOS/$EXE" -verify_arch x86_64
"$APP/Contents/MacOS/$EXE" --self-test
ditto -c -k --norsrc --keepParent "$APP" "$OUT/$EXE-macOS-universal.zip"
ditto --norsrc "$APP" "$OUT/$NAME.app"
echo "$OUT/$EXE-macOS-universal.zip"
