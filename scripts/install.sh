#!/bin/sh
# Build, install the `ghm` CLI, and refresh the binary inside RilsHub.app
# (macOS shows the menu-bar name from the bundle's own executable).
set -e
cd "$(dirname "$0")/.."
cargo install --path . --quiet --force
APP=/Applications/RilsHub.app/Contents/MacOS/RilsHub
pkill -f "$APP" || true
cp "$HOME/.cargo/bin/ghm" "$APP"
open -a RilsHub
