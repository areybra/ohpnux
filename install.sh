#!/usr/bin/env bash
# Installer tunggal openhop Linux: backend openhop + openhop Control Center.
#
# Mode bawaan memasang backend openhop lalu paket .deb Control Center untuk
# semua pengguna sistem (amd64/arm64/armhf). Mode --user memasang Control Center
# ke ~/.local/bin. Backend selalu dipasang untuk pengguna saat ini.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ORIG_PWD="$PWD"
export PATH="$HOME/.cargo/bin:$HOME/.local/bin:$PATH"

MODE="system"
DEB_PATH=""
SHOW_HELP=0

usage() {
  cat <<'EOF'
Pemakaian: ./install.sh [OPSI]

Installer tunggal ini memasang backend openhop dan openhop Control Center.

OPSI:
  --user          Pasang Control Center ke ~/.local/bin tanpa paket sistem.
  --deb PATH      Pasang file .deb Control Center yang sudah disiapkan.
  --help          Tampilkan bantuan ini.

Arsitektur yang didukung: amd64, arm64 (aarch64), dan armhf (armv7l/armv8l).
Jika paket .deb untuk arsitektur ini belum ada, installer membangunnya secara
native. Backend dipasang dari folder backend/ di repo ini.
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --user)
      MODE="user"
      shift
      ;;
    --deb)
      if [[ $# -lt 2 ]]; then
        echo "Opsi --deb membutuhkan path file." >&2
        exit 2
      fi
      DEB_PATH="$2"
      shift 2
      ;;
    --help|-h)
      SHOW_HELP=1
      shift
      ;;
    *)
      echo "Opsi tidak dikenal: $1" >&2
      usage >&2
      exit 2
      ;;
  esac
done

if [[ "$SHOW_HELP" == "1" ]]; then
  usage
  exit 0
fi

if [[ "$MODE" == "user" && -n "$DEB_PATH" ]]; then
  echo "Opsi --user dan --deb tidak dapat dipakai bersamaan." >&2
  exit 2
fi

if [[ -n "$DEB_PATH" && "$DEB_PATH" != /* ]]; then
  DEB_PATH="$ORIG_PWD/$DEB_PATH"
fi

if [[ "$(id -u)" == "0" ]]; then
  echo "Jalankan installer sebagai pengguna biasa, bukan root." >&2
  echo "Installer akan meminta akses sudo bila diperlukan." >&2
  exit 1
fi

cd "$ROOT"

if command -v sudo >/dev/null 2>&1; then
  SUDO="sudo"
elif [[ "$(id -u)" == "0" ]]; then
  SUDO=""
else
  echo "Perintah sudo tidak ditemukan. Pasang sudo lalu jalankan ulang installer." >&2
  exit 1
fi

detect_arch() {
  local arch=""
  if command -v dpkg >/dev/null 2>&1; then
    arch="$(dpkg --print-architecture 2>/dev/null || true)"
  fi
  case "$arch" in
    amd64|arm64|armhf)
      printf '%s\n' "$arch"
      return 0
      ;;
  esac
  case "$(uname -m)" in
    x86_64|amd64)
      printf 'amd64\n'
      ;;
    aarch64|arm64)
      printf 'arm64\n'
      ;;
    armv7l|armv8l|armhf)
      printf 'armhf\n'
      ;;
    *)
      return 1
      ;;
  esac
}

if ! ARCH="$(detect_arch)"; then
  echo "Arsitektur tidak didukung: $(uname -m)." >&2
  echo "Installer ini mendukung amd64, arm64, dan armhf." >&2
  exit 1
fi

VERSION="$(python3 -c 'import json; print(json.load(open("src-tauri/tauri.conf.json"))["version"])' 2>/dev/null || true)"
if [[ -z "$VERSION" ]]; then
  VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
fi

build_deps_ready() {
  local cmd
  for cmd in gcc pkg-config curl patchelf; do
    if ! command -v "$cmd" >/dev/null 2>&1; then
      return 1
    fi
  done
  if [[ ! -f /usr/include/webkitgtk-4.1/webkit/WebKitWebView.h ]] \
    && ! pkg-config --exists webkit2gtk-4.1 2>/dev/null; then
    return 1
  fi
  if ! command -v node >/dev/null 2>&1; then
    return 1
  fi
  local major
  major="$(node -p 'process.versions.node.split(".")[0]' 2>/dev/null || echo 0)"
  if [[ "$major" -lt 18 ]]; then
    return 1
  fi
  if ! command -v npm >/dev/null 2>&1; then
    return 1
  fi
  if ! command -v cargo >/dev/null 2>&1; then
    return 1
  fi
  return 0
}

install_apt_packages() {
  if ! command -v apt-get >/dev/null 2>&1; then
    echo "Dependensi build belum lengkap dan apt-get tidak ditemukan." >&2
    echo "Pasang dependensi build Tauri untuk distribusi Anda, lalu jalankan ulang installer." >&2
    exit 1
  fi
  echo "Memasang dependensi build Tauri..."
  $SUDO apt-get update
  $SUDO env DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    build-essential curl wget file pkg-config \
    libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev patchelf \
    nodejs npm
}

install_node_if_old() {
  if command -v node >/dev/null 2>&1; then
    local major
    major="$(node -p 'process.versions.node.split(".")[0]' 2>/dev/null || echo 0)"
    if [[ "$major" -ge 18 ]] && command -v npm >/dev/null 2>&1; then
      return 0
    fi
  fi
  echo "Memasang Node.js 22 dari NodeSource..."
  curl -fsSL https://deb.nodesource.com/setup_22.x | $SUDO -E bash -
  $SUDO env DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends nodejs
}

install_rust_if_missing() {
  if command -v cargo >/dev/null 2>&1; then
    return 0
  fi
  echo "Memasang Rust lewat rustup..."
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
    | sh -s -- -y --profile minimal --default-toolchain stable
  export PATH="$HOME/.cargo/bin:$PATH"
}

install_frontend_deps() {
  echo "Memasang dependensi frontend..."
  (cd "$ROOT/frontend" && npm ci --no-audit --no-fund)
}

build_binary() {
  if ! build_deps_ready; then
    install_apt_packages
  fi
  install_node_if_old
  install_rust_if_missing
  install_frontend_deps
  echo "Membangun backend dan frontend Tauri untuk $ARCH..."
  (cd "$ROOT/src-tauri" && "$ROOT/frontend/node_modules/.bin/tauri" build --no-bundle)
}

build_deb() {
  if ! build_deps_ready; then
    install_apt_packages
  fi
  install_node_if_old
  install_rust_if_missing
  install_frontend_deps
  echo "Membangun paket .deb openhop Linux untuk $ARCH..."
  "$ROOT/build-deb.sh"
}

install_user_control_center() {
  build_binary
  install -Dm755 "$ROOT/src-tauri/target/release/openhop-control-center" \
    "$HOME/.local/bin/openhop-control-center"
  install -Dm644 "$ROOT/assets/openhop-control-center.png" \
    "$HOME/.local/share/icons/hicolor/256x256/apps/openhop-control-center.png"
  install -Dm644 "$ROOT/assets/openhop-control-center.desktop" \
    "$HOME/.local/share/applications/openhop-control-center.desktop"
  if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$HOME/.local/share/applications" >/dev/null 2>&1 || true
  fi
  if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q -t "$HOME/.local/share/icons/hicolor" >/dev/null 2>&1 || true
  fi
  echo "Control Center terpasang di $HOME/.local/bin/openhop-control-center"
}

install_system_control_center() {
  if [[ -z "$DEB_PATH" ]]; then
    DEB_PATH="$ROOT/release/openhop-control-center_${VERSION}_${ARCH}.deb"
  fi
  if [[ ! -f "$DEB_PATH" ]]; then
    echo "Paket .deb belum ada: $DEB_PATH"
    echo "Membangun paket dari sumber..."
    build_deb
    if [[ ! -f "$DEB_PATH" ]]; then
      DEB_PATH="$ROOT/release/openhop-control-center_${VERSION}_${ARCH}.deb"
    fi
  fi
  if [[ ! -f "$DEB_PATH" ]]; then
    echo "Paket tidak ditemukan setelah build: $DEB_PATH" >&2
    exit 1
  fi
  echo "Memasang $DEB_PATH..."
  if command -v apt-get >/dev/null 2>&1; then
    $SUDO env DEBIAN_FRONTEND=noninteractive apt-get install -y "$DEB_PATH"
  elif command -v dpkg >/dev/null 2>&1; then
    $SUDO dpkg -i "$DEB_PATH"
  else
    echo "Butuh apt-get atau dpkg untuk memasang paket .deb." >&2
    exit 1
  fi
  echo "Control Center terpasang di /usr/bin/openhop-control-center"
}

echo ""
echo "== 1/2 Memasang backend openhop =="
bash "$ROOT/backend/install.sh"

echo ""
echo "== 2/2 Memasang openhop Control Center ($ARCH) =="
if [[ "$MODE" == "user" ]]; then
  install_user_control_center
else
  install_system_control_center
fi

echo ""
echo "openhop Linux siap dipakai."
echo "  Jalankan Control Center:  openhop-control-center"
echo "  Kesehatan backend:        opencode-unlimited-doctor"
echo "  Ganti IP:                 opencode-unlimited-hop"
echo ""
