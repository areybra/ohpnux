#!/usr/bin/env bash
# Bangun paket installer .deb dan salin hasilnya ke direktori release/.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
export PATH="$HOME/.cargo/bin:$HOME/.local/bin:$PATH"

cd "$ROOT"

TAURI_BIN="${TAURI_BIN:-$ROOT/frontend/node_modules/.bin/tauri}"
if [[ -x "$TAURI_BIN" ]]; then
  (cd src-tauri && "$TAURI_BIN" build --bundles deb)
else
  (cd src-tauri && cargo tauri build --bundles deb)
fi

VERSION="$(python3 -c 'import json; print(json.load(open("src-tauri/tauri.conf.json"))["version"])')"
ARCH="$(dpkg --print-architecture)"
SRC="$ROOT/src-tauri/target/release/bundle/deb/openhop-control-center_${VERSION}_${ARCH}.deb"
OUT_DIR="$ROOT/release"
OUT="$OUT_DIR/openhop-control-center_${VERSION}_${ARCH}.deb"

if [[ ! -f "$SRC" ]]; then
  echo "Paket tidak ditemukan: $SRC" >&2
  exit 1
fi

install -Dm644 "$SRC" "$OUT"
echo "Paket siap: $OUT"
