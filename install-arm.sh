#!/usr/bin/env bash
# Pasang openhop Control Center di perangkat ARM (arm64 atau armhf).
#
# Mode bawaan memasang paket .deb untuk semua pengguna sistem.
# Mode --user memasang binary ke ~/.local/bin untuk pengguna saat ini.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ORIG_PWD="$PWD"
export PATH="$HOME/.cargo/bin:$HOME/.local/bin:$PATH"

MODE="system"
DEB_PATH=""
SHOW_HELP=0

usage() {
  cat <<'EOF'
Pemakaian: ./install-arm.sh [OPSI]

OPSI:
  --user          Pasang untuk pengguna saat ini (~/.local/bin), tanpa root.
  --deb PATH      Pasang file .deb ARM yang sudah disiapkan.
  --help          Tampilkan bantuan ini.

Skrip ini hanya berjalan di Linux ARM (arm64/aarch64 atau armhf/armv7l).
Jika paket .deb untuk arsitektur ini belum ada, skrip membangunnya dari sumber.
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

if [[ -n "$DEB_PATH" && "$DEB_PATH" != /* ]]; then
  DEB_PATH="$ORIG_PWD/$DEB_PATH"
fi
cd "$ROOT"

detect_arch() {
  local arch=""
  if command -v dpkg >/dev/null 2>&1; then
    arch="$(dpkg --print-architecture 2>/dev/null || true)"
  fi
  case "$arch" in
    arm64|armhf)
      printf '%s\n' "$arch"
      return 0
      ;;
  esac
  case "$(uname -m)" in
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
  echo "Installer ini hanya untuk ARM (arm64/aarch64 atau armhf/armv7l)." >&2
  exit 1
fi

if [[ "$(id -u)" == "0" ]]; then
  SUDO=""
elif command -v sudo >/dev/null 2>&1; then
  SUDO="sudo"
else
  echo "Butuh akses root atau perintah sudo untuk mode sistem." >&2
  echo "Jalankan ulang dengan --user untuk pemasangan pengguna." >&2
  exit 1
fi

VERSION="$(python3 -c 'import json; print(json.load(open("src-tauri/tauri.conf.json"))["version"])' 2>/dev/null || true)"
if [[ -z "$VERSION" ]]; then
  VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
fi

if [[ -z "$DEB_PATH" ]]; then
  DEB_PATH="$ROOT/release/openhop-control-center_${VERSION}_${ARCH}.deb"
elif [[ ! -f "$DEB_PATH" ]]; then
  echo "File .deb tidak ditemukan: $DEB_PATH" >&2
  exit 1
fi

build_deps_ready() {
  local missing=0
  local cmd
  for cmd in gcc pkg-config curl; do
    if ! command -v "$cmd" >/dev/null 2>&1; then
      missing=1
    fi
  done
  if [[ ! -f /usr/include/webkitgtk-4.1/webkit/WebKitWebView.h ]] \
    && ! pkg-config --exists webkit2gtk-4.1 2>/dev/null; then
    missing=1
  fi
  if ! command -v node >/dev/null 2>&1; then
    missing=1
  else
    local major
    major="$(node -p 'process.versions.node.split(".")[0]' 2>/dev/null || echo 0)"
    if [[ "$major" -lt 18 ]]; then
      missing=1
    fi
  fi
  if ! command -v npm >/dev/null 2>&1; then
    missing=1
  fi
  if ! command -v cargo >/dev/null 2>&1; then
    missing=1
  fi
  return "$missing"
}

install_apt_packages() {
  if ! command -v apt-get >/dev/null 2>&1; then
    echo "Paket sistem belum lengkap dan apt-get tidak ditemukan." >&2
    echo "Pasang dependensi build Tauri untuk distribusi Anda, lalu jalankan ulang skrip." >&2
    exit 1
  fi
  echo "Memasang dependensi build Tauri..."
  $SUDO apt-get update
  $SUDO DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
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
  if [[ -n "$SUDO" ]]; then
    curl -fsSL https://deb.nodesource.com/setup_22.x | $SUDO -E bash -
  else
    curl -fsSL https://deb.nodesource.com/setup_22.x | bash -
  fi
  $SUDO DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends nodejs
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

build_binary() {
  if ! build_deps_ready; then
    install_apt_packages
  fi
  install_node_if_old
  install_rust_if_missing

  echo "Memasang dependensi frontend..."
  (cd "$ROOT/frontend" && npm ci --no-audit --no-fund)

  echo "Membangun backend dan frontend Tauri untuk $ARCH..."
  (cd "$ROOT/src-tauri" && "$ROOT/frontend/node_modules/.bin/tauri" build --no-bundle)
}

install_user() {
  build_binary
  "$ROOT/install.sh" "$ROOT/src-tauri/target/release/openhop-control-center"
}

install_system() {
  if [[ ! -f "$DEB_PATH" ]]; then
    echo "Paket ARM belum ada: $DEB_PATH"
    echo "Membangun paket .deb dari sumber..."
    if ! build_deps_ready; then
      install_apt_packages
    fi
    install_node_if_old
    install_rust_if_missing
    (cd "$ROOT/frontend" && npm ci --no-audit --no-fund)
    "$ROOT/build-deb.sh"
  fi
  if [[ ! -f "$DEB_PATH" ]]; then
    echo "Paket tidak ditemukan setelah build: $DEB_PATH" >&2
    exit 1
  fi
  echo "Memasang $DEB_PATH..."
  if command -v apt-get >/dev/null 2>&1; then
    $SUDO apt-get install -y "$DEB_PATH"
  elif command -v dpkg >/dev/null 2>&1; then
    $SUDO dpkg -i "$DEB_PATH"
  else
    echo "Butuh apt-get atau dpkg untuk memasang paket .deb." >&2
    exit 1
  fi
  echo "openhop Control Center terpasang. Jalankan: openhop-control-center"
}

if [[ "$MODE" == "user" ]]; then
  install_user
else
  install_system
fi
