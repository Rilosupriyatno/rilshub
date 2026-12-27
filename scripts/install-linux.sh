#!/bin/sh
# Install the ghm CLI and a RilsHub launcher in the application menu (no root needed).
# Needs: Rust (rustup), git, gh (GitHub CLI).
set -e
cd "$(dirname "$0")/.."
cargo install --path . --quiet --force
ICON_DIR="$HOME/.local/share/icons/hicolor/512x512/apps"
APP_DIR="$HOME/.local/share/applications"
mkdir -p "$ICON_DIR" "$APP_DIR"
cp assets/icon.png "$ICON_DIR/rilshub.png"
cat > "$APP_DIR/rilshub.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=RilsHub
Comment=GitHub ringan dengan banyak akun
Exec=$HOME/.cargo/bin/ghm gui
Icon=rilshub
Terminal=false
Categories=Development;RevisionControl;
StartupWMClass=RilsHub
DESKTOP
update-desktop-database "$APP_DIR" 2>/dev/null || true
echo "RilsHub terpasang. Buka dari menu aplikasi, lalu jalankan sekali: ghm setup"
