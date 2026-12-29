#!/usr/bin/env bash
# Pasang openhop Control Center (Tauri) untuk pengguna saat ini.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN_SRC="${1:-$ROOT/src-tauri/target/release/openhop-control-center}"
ICON_SRC="$ROOT/assets/openhop-control-center.png"
DESKTOP_SRC="$ROOT/assets/openhop-control-center.desktop"

if [[ ! -x "$BIN_SRC" ]]; then
  echo "Binary rilis tidak ditemukan: $BIN_SRC" >&2
  echo "Jalankan: (cd src-tauri && cargo tauri build)" >&2
  exit 1
fi

BIN_DIR="$HOME/.local/bin"
ICON_DIR="$HOME/.local/share/icons/hicolor/256x256/apps"
APP_DIR="$HOME/.local/share/applications"

install -Dm755 "$BIN_SRC" "$BIN_DIR/openhop-control-center"
install -Dm644 "$ICON_SRC" "$ICON_DIR/openhop-control-center.png"
install -Dm644 "$DESKTOP_SRC" "$APP_DIR/openhop-control-center.desktop"

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t "$HOME/.local/share/icons/hicolor" >/dev/null 2>&1 || true
fi

echo "Terpasang:"
echo "  $BIN_DIR/openhop-control-center"
echo "  $ICON_DIR/openhop-control-center.png"
echo "  $APP_DIR/openhop-control-center.desktop"
case ":$PATH:" in
  *":$BIN_DIR:"*) ;;
  *) echo "Catatan: tambahkan $BIN_DIR ke PATH untuk memanggil openhop-control-center." ;;
esac
