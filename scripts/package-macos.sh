#!/usr/bin/env bash
# Builds Lectern.app and a DMG for macOS, ad-hoc signed, without extra tools.
#
#   scripts/package-macos.sh            build target/macos/Lectern.app and the DMG
#   scripts/package-macos.sh --icon     also re-render assets/icon/Lectern.icns and
#                                       the app's PNGs from assets/icon/lectern.svg
#
# The release workflow uses cargo-packager with the same icon and settings (Cargo.toml).
set -euo pipefail

cd "$(dirname "$0")/.."
ROOT=$(pwd)
NAME=Lectern
BUNDLE_ID=app.lectern.desktop
MIN_MACOS=12.3
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
OUT="$ROOT/target/macos"
APP="$OUT/$NAME.app"
ICNS="$ROOT/assets/icon/$NAME.icns"

render_icon() {
  local work svg="$ROOT/assets/icon/lectern.svg"
  work=$(mktemp -d)
  # resvg keeps the transparency around the tile (QuickLook and sips paint it white).
  cargo build --quiet --example render_icon
  local render="$ROOT/target/debug/examples/render_icon"
  local set="$work/$NAME.iconset"
  mkdir -p "$set"
  for size in 16 32 128 256 512; do
    "$render" "$svg" "$set/icon_${size}x${size}.png" "$size"
    "$render" "$svg" "$set/icon_${size}x${size}@2x.png" $((size * 2))
  done
  iconutil -c icns "$set" -o "$ICNS"
  # The app's own copies: the Dock icon when run outside the bundle, and the corner
  # logo, which is cropped to the tile (no icon-grid margin or shadow).
  "$render" "$svg" "$ROOT/assets/icon/icon-512.png" 512
  sed -e 's/viewBox="0 0 1024 1024"/viewBox="100 100 824 824"/' -e 's/ filter="url(#shadow)"//' \
    "$svg" > "$work/logo.svg"
  "$render" "$work/logo.svg" "$ROOT/assets/icon/logo-128.png" 128
  rm -rf "$work"
  echo "Icon: $ICNS"
}

if [[ "${1:-}" == "--icon" || ! -f "$ICNS" ]]; then
  render_icon
fi

cargo build --release

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp target/release/lectern "$APP/Contents/MacOS/lectern"
cp "$ICNS" "$APP/Contents/Resources/$NAME.icns"
cp assets/fonts/OFL.txt "$APP/Contents/Resources/OFL.txt"

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>$NAME</string>
  <key>CFBundleDisplayName</key><string>$NAME</string>
  <key>CFBundleIdentifier</key><string>$BUNDLE_ID</string>
  <key>CFBundleExecutable</key><string>lectern</string>
  <key>CFBundleIconFile</key><string>$NAME</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>LSMinimumSystemVersion</key><string>$MIN_MACOS</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.productivity</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSMicrophoneUsageDescription</key><string>Voice follow listens to you read so the Script scrolls with your voice. Speech is recognised on this Mac and never leaves it.</string>
  <key>NSHumanReadableCopyright</key><string>A teleprompter that stays out of your screen share.</string>
</dict>
</plist>
PLIST
plutil -lint "$APP/Contents/Info.plist" >/dev/null

codesign --force --deep --sign - "$APP"
codesign --verify --deep --strict "$APP"

# A DMG with the app beside a shortcut to Applications, to drag it across.
DMG="$OUT/$NAME-$VERSION.dmg"
STAGE=$(mktemp -d)
cp -R "$APP" "$STAGE/"
ln -s /Applications "$STAGE/Applications"
rm -f "$DMG"
hdiutil create -volname "$NAME" -srcfolder "$STAGE" -ov -format UDZO "$DMG" >/dev/null
rm -rf "$STAGE"

echo "App: $APP"
echo "DMG: $DMG ($(du -h "$DMG" | cut -f1))"
