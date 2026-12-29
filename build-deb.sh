#!/usr/bin/env bash
# Bangun satu paket .deb openhop Linux: Control Center + backend openhop.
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

WORK="$(mktemp -d "${TMPDIR:-/tmp}/openhop-deb.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT
PKG="$WORK/pkg"
dpkg-deb -R "$SRC" "$PKG"

# Backend openhop: skrip, helper setup, symlink CLI, dan unit systemd.
install -d "$PKG/usr/lib/opencode-unlimited/scripts" \
  "$PKG/usr/lib/systemd/system" "$PKG/usr/lib/systemd/user"
install -m755 "$ROOT/backend/scripts/"*.sh "$PKG/usr/lib/opencode-unlimited/scripts/"
install -m755 "$ROOT/backend/install.sh" "$PKG/usr/lib/opencode-unlimited/install-backend.sh"
ln -sf ../lib/opencode-unlimited/scripts/doctor.sh "$PKG/usr/bin/opencode-unlimited-doctor"
ln -sf ../lib/opencode-unlimited/scripts/zen-hop.sh "$PKG/usr/bin/opencode-unlimited-hop"
ln -sf ../lib/opencode-unlimited/install-backend.sh "$PKG/usr/bin/openhop-backend-setup"
install -m644 "$ROOT/assets/systemd/opencode-unlimited-keeper.service" \
  "$PKG/usr/lib/systemd/system/opencode-unlimited-keeper.service"
install -m644 "$ROOT/assets/systemd/opencode-unlimited-guard.service" \
  "$PKG/usr/lib/systemd/user/opencode-unlimited-guard.service"

chmod 755 "$PKG/DEBIAN/postinst" "$PKG/DEBIAN/postrm"

# Perbarui md5sums dan Installed-Size setelah file backend ditambahkan.
(
  cd "$PKG"
  find . -path ./DEBIAN -prune -o -type f -print \
    | sed 's|^\./||' \
    | LC_ALL=C sort \
    | xargs md5sum > DEBIAN/md5sums
)
SIZE_KB="$(du -sk --exclude=DEBIAN "$PKG" | cut -f1)"
sed -i "s/^Installed-Size: .*/Installed-Size: $SIZE_KB/" "$PKG/DEBIAN/control"

install -d "$OUT_DIR"
dpkg-deb --root-owner-group --build "$PKG" "$OUT"
echo "Paket siap: $OUT"
