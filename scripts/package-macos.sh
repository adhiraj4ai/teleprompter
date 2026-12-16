#!/usr/bin/env bash
# Builds Teleprompter.app and a DMG for macOS, ad-hoc signed, without extra tools.
#
#   scripts/package-macos.sh            build target/macos/Teleprompter.app and the DMG
#   scripts/package-macos.sh --icon     also re-render assets/icon/Teleprompter.icns
#                                       from assets/icon/teleprompter.svg first
#
# The release workflow uses cargo-packager with the same icon and settings (Cargo.toml).
set -euo pipefail

cd "$(dirname "$0")/.."
ROOT=$(pwd)
NAME=Teleprompter
BUNDLE_ID=app.teleprompter.desktop
MIN_MACOS=12.3
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
OUT="$ROOT/target/macos"
APP="$OUT/$NAME.app"
ICNS="$ROOT/assets/icon/$NAME.icns"

render_icon() {
  local work
  work=$(mktemp -d)
  # QuickLook renders the SVG with WebKit; sips makes every size iconutil wants.
  qlmanage -t -s 1024 -o "$work" "$ROOT/assets/icon/teleprompter.svg" >/dev/null 2>&1
  local master="$work/teleprompter.svg.png"
  [[ -f "$master" ]] || { echo "Could not render the icon SVG" >&2; exit 1; }
  local set="$work/$NAME.iconset"
  mkdir -p "$set"
  for size in 16 32 128 256 512; do
    sips -z "$size" "$size" "$master" --out "$set/icon_${size}x${size}.png" >/dev/null
    local double=$((size * 2))
    sips -z "$double" "$double" "$master" --out "$set/icon_${size}x${size}@2x.png" >/dev/null
  done
  iconutil -c icns "$set" -o "$ICNS"
  rm -rf "$work"
  echo "Icon: $ICNS"
}

if [[ "${1:-}" == "--icon" || ! -f "$ICNS" ]]; then
  render_icon
fi

cargo build --release

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp target/release/teleprompter "$APP/Contents/MacOS/teleprompter"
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
  <key>CFBundleExecutable</key><string>teleprompter</string>
  <key>CFBundleIconFile</key><string>$NAME</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>LSMinimumSystemVersion</key><string>$MIN_MACOS</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.productivity</string>
  <key>NSHighResolutionCapable</key><true/>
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
