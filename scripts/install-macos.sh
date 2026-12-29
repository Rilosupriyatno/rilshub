#!/bin/sh
# Install the ghm CLI and RilsHub.app in /Applications (rerun to update).
# Needs: Rust (rustup), git, gh (GitHub CLI).
set -e
cd "$(dirname "$0")/.."
cargo install --path . --quiet --force
pkill -f "/Applications/RilsHub.app/Contents/MacOS/RilsHub" || true
sh scripts/make-macos-app.sh "$HOME/.cargo/bin/ghm" /Applications/RilsHub.app
open -a RilsHub
echo "RilsHub terpasang di /Applications. Jalankan sekali: ghm setup"
