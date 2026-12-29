#!/usr/bin/env bash
# Hapus openhop Linux: Control Center pengguna dan backend openhop.
# Data OpenCode tidak dihapus.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN_DIR="$HOME/.local/bin"
ICON_DIR="$HOME/.local/share/icons/hicolor/256x256/apps"
APP_DIR="$HOME/.local/share/applications"

rm -f "$BIN_DIR/openhop-control-center"
rm -f "$ICON_DIR/openhop-control-center.png"
rm -f "$APP_DIR/openhop-control-center.desktop"

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
fi

bash "$ROOT/backend/uninstall.sh"

if command -v dpkg >/dev/null 2>&1 && dpkg -s openhop-control-center >/dev/null 2>&1; then
  echo "Paket sistem openhop-control-center masih terpasang."
  echo "Hapus dengan: sudo apt remove openhop-control-center"
fi

echo "openhop Control Center pengguna dan backend openhop dihapus. Data OpenCode tetap ada."
