#!/bin/sh
# Install the ghm CLI and RilsHub.app in /Applications (rerun to update).
# Needs: Rust (rustup), git, gh (GitHub CLI).
set -e
cd "$(dirname "$0")/.."
cargo install --path . --quiet --force
APP=/Applications/RilsHub.app/Contents
mkdir -p "$APP/MacOS" "$APP/Resources"
if [ ! -f "$APP/Resources/RilsHub.icns" ]; then
  SET="$(mktemp -d)/RilsHub.iconset"
  mkdir -p "$SET"
  for s in 16 32 128 256 512; do
    sips -z $s $s assets/icon.png --out "$SET/icon_${s}x${s}.png" >/dev/null
    sips -z $((s*2)) $((s*2)) assets/icon.png --out "$SET/icon_${s}x${s}@2x.png" >/dev/null
  done
  iconutil -c icns "$SET" -o "$APP/Resources/RilsHub.icns"
fi
VER=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
cat > "$APP/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleDisplayName</key><string>RilsHub</string>
	<key>CFBundleExecutable</key><string>RilsHub</string>
	<key>CFBundleIconFile</key><string>RilsHub</string>
	<key>CFBundleIdentifier</key><string>local.rilshub</string>
	<key>CFBundleName</key><string>RilsHub</string>
	<key>CFBundlePackageType</key><string>APPL</string>
	<key>CFBundleShortVersionString</key><string>$VER</string>
	<key>CFBundleVersion</key><string>$VER</string>
	<key>LSMinimumSystemVersion</key><string>11.0</string>
	<key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST
# macOS shows the menu-bar name from the bundle's own executable, so copy (not link) it
pkill -f "$APP/MacOS/RilsHub" || true
cp "$HOME/.cargo/bin/ghm" "$APP/MacOS/RilsHub"
open -a RilsHub
echo "RilsHub terpasang di /Applications. Jalankan sekali: ghm setup"
