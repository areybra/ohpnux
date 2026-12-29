#!/usr/bin/env bash
# Hapus file yang dipasang install.sh. Data dan konfigurasi pengguna tidak dihapus.
set -euo pipefail

BIN_DIR="$HOME/.local/bin"
ICON_DIR="$HOME/.local/share/icons/hicolor/256x256/apps"
APP_DIR="$HOME/.local/share/applications"

rm -f "$BIN_DIR/openhop-control-center"
rm -f "$ICON_DIR/openhop-control-center.png"
rm -f "$APP_DIR/openhop-control-center.desktop"

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
fi

echo "openhop Control Center dihapus. Konfigurasi dan data openhop tetap ada."
