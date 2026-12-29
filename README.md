# openhop-linux

Repo tunggal openhop untuk Linux. Isinya backend openhop dan openhop Control Center: aplikasi desktop Tauri v2 dengan backend Rust dan frontend web. Satu installer `./install.sh` memasang backend dan Control Center sekaligus. Satu paket `.deb` juga memuat backend dan Control Center.

## Komponen

| Komponen | Lokasi | Fungsi |
|---|---|---|
| Backend openhop | `backend/scripts/` | Skrip doctor, hop, guard, keeper, dan lane. |
| Setup backend | `backend/install.sh` | Pemasang skrip, sudoers, WARP, service systemd, dan wrapper `opencode`. |
| Control Center | `src-tauri/`, `frontend/` | UI desktop Tauri v2, proxy lokal `127.0.0.1:41987`, mode WARP/Tor/kustom, diagnostik, dan pengaturan. |
| Installer tunggal | `install.sh` | Memasang backend openhop lalu Control Center untuk amd64, arm64, dan armhf. |
| Paket `.deb` | `release/openhop-control-center_0.1.0_amd64.deb` | Satu paket berisi backend openhop, unit systemd, dan Control Center. |
| Lisensi | `LICENSE` | MIT. |

Backend Linux di folder `backend/` berasal dari fork openhop [areybra/ohp](https://github.com/areybra/ohp). Repo ini tidak membutuhkan repo lain saat pemasangan.

## Prasyarat

- Linux dengan systemd dan Wayland atau X11.
- Akun pengguna biasa dengan akses `sudo`.
- `python3`, `curl`, dan `/dev/net/tun`.
- `pkexec` dan agen Polkit untuk aksi root dari Control Center.
- Paket `tor` bila memakai mode Tor.
- Jaringan untuk mengunduh `opencode`, `cloudflare-warp`, dan paket build bila belum tersedia.

Peringatan: installer mengubah pengaturan WARP, menambah aturan sudoers, memasang dua service systemd, dan mengganti wrapper `opencode`. Jalankan installer sebagai pengguna biasa, bukan root. Periksa `backend/install.sh` sebelum menjalankannya.

## Pemasangan dengan installer tunggal

1. Jalankan `git clone https://github.com/areybra/ohpnux` bila repo belum ada.
2. Masuk ke folder repo dengan `cd ohpnux`.
3. Jalankan `./install.sh`.
4. Ikuti permintaan kata sandi `sudo` bila muncul.
5. Tunggu sampai installer menampilkan `openhop Linux siap dipakai`.
6. Jalankan `openhop-control-center`.

Installer menjalankan dua tahap:

1. Memasang backend openhop dari `backend/install.sh`.
2. Memasang paket `.deb` Control Center. Jika paket untuk arsitektur ini belum ada, installer membangunnya secara native.

Pilihan installer:

| Perintah | Kegunaan |
|---|---|
| `./install.sh` | Pasang backend dan Control Center sebagai paket sistem. |
| `./install.sh --user` | Pasang Control Center ke `~/.local/bin` tanpa paket sistem. Backend tetap dipasang. |
| `./install.sh --deb /path/paket.deb` | Pasang file `.deb` yang sudah disiapkan. Backend tetap dipasang dari repo. |
| `./install.sh --help` | Tampilkan bantuan. |

Installer mendukung tiga arsitektur:

| Arsitektur | Nilai `uname -m` | Nama arsitektur Debian |
|---|---|---|
| x86 64-bit | `x86_64` | `amd64` |
| ARM 64-bit | `aarch64`, `arm64` | `arm64` |
| ARM 32-bit hard float | `armv7l`, `armv8l` | `armhf` |

Pada `arm64` dan `armhf`, installer memasang dependensi build Tauri lalu menjalankan `./build-deb.sh` bila paket `.deb` di `release/` belum tersedia.

## Paket .deb berisi backend dan Control Center

Paket `release/openhop-control-center_0.1.0_amd64.deb` memuat:

| Path | Isi |
|---|---|
| `/usr/bin/openhop-control-center` | Binary Control Center dengan frontend tertanam. |
| `/usr/lib/openhop-control-center/frontend/` | Aset frontend hasil build Vite. |
| `/usr/lib/opencode-unlimited/scripts/` | Skrip backend: `doctor.sh`, `warp-keeper.sh`, `zen-guard.sh`, `zen-hop.sh`, `zen-lane.sh`. |
| `/usr/lib/opencode-unlimited/install-backend.sh` | Helper setup backend. |
| `/usr/bin/opencode-unlimited-doctor` | Symlink ke skrip doctor. |
| `/usr/bin/opencode-unlimited-hop` | Symlink ke skrip hop. |
| `/usr/bin/openhop-backend-setup` | Symlink ke helper setup backend. |
| `/usr/lib/systemd/system/opencode-unlimited-keeper.service` | Unit systemd keeper. |
| `/usr/lib/systemd/user/opencode-unlimited-guard.service` | Unit systemd pengguna guard. |
| `/usr/share/applications/openhop-control-center.desktop` | Entri menu aplikasi. |
| `/usr/share/icons/hicolor/256x256/apps/openhop-control-center.png` | Ikon aplikasi. |
| `/usr/share/doc/openhop-control-center/changelog.gz` | Changelog paket. |

Langkah pemasangan langsung:

1. Jalankan `sudo apt install ./release/openhop-control-center_0.1.0_amd64.deb`.
2. Jalankan `openhop-backend-setup` sebagai pengguna biasa untuk melengkapi sudoers, wrapper `opencode`, salinan skrip pengguna, konfigurasi WARP, dan service pengguna.
3. Jalankan `openhop-control-center`.

`postinst` paket hanya memuat ulang daemon systemd. Service keeper dan guard tidak diaktifkan otomatis agar pemasangan paket tidak mengubah WARP atau firewall sebelum setup. Jika Anda memakai `./install.sh`, langkah `openhop-backend-setup` sudah dijalankan otomatis.

Untuk membangun ulang paket dari sumber, jalankan `./build-deb.sh`. Skrip ini membutuhkan Rust 1.95 atau lebih baru, Node.js 18 atau lebih baru, dan dependensi build Tauri.

## Verifikasi

1. Periksa versi aplikasi dengan `openhop-control-center --version`.
2. Periksa service backend dengan `systemctl status opencode-unlimited-keeper`.
3. Periksa service pengguna dengan `systemctl --user status opencode-unlimited-guard`.
4. Jalankan `opencode-unlimited-doctor`. Pastikan semua baris penting berstatus lulus.
5. Buka Control Center lalu periksa status di tampilan Ringkasan.
6. Pastikan proxy lokal mendengarkan dengan `ss -ltnp | grep 41987`.
7. Uji proxy dengan `curl -x http://127.0.0.1:41987 http://api.ipify.org`.
8. Periksa isi paket dengan `dpkg -L openhop-control-center`.
9. Periksa skrip backend dengan `ls /usr/lib/opencode-unlimited/scripts`.
10. Periksa aset frontend dengan `ls /usr/lib/openhop-control-center/frontend`.

## Perilaku penting

- Close (X) hanya menyembunyikan jendela. Proxy, worker, keeper, dan guard tetap berjalan.
- Tidak ada ikon tray. Aplikasi membuka jendela instance utama saat peluncur dijalankan ulang.
- Tombol "Keluar sepenuhnya" menghentikan proxy lokal lalu menutup aplikasi.
- Semua mode koneksi melewati proxy lokal `127.0.0.1:41987`.
- Mode WARP memakai `127.0.0.1:40000`. Mode Tor memakai `127.0.0.1:9050`. Mode kustom memakai proxy pengguna.
- Aplikasi tidak menyalakan `tor.service` saat mulai. Pengguna menekan "Mulai Tor" secara eksplisit.
- Aplikasi tidak memakai Tor Browser dan tidak menyentuh port 9150, 9151, atau 9152.
- Backend openhop memakai nama internal `opencode-unlimited` agar kompatibel dengan pemasangan lama.

## Uninstall

1. Jalankan `./uninstall.sh` untuk menghapus Control Center pengguna dan backend openhop.
2. Jalankan `sudo apt remove openhop-control-center` bila paket sistem terpasang.

Data dan sesi OpenCode tidak dihapus.

## Troubleshooting

- **Gejala:** `apt install` gagal karena dependensi. **Penyebab:** paket `libwebkit2gtk-4.1-0` atau `libgtk-3-0` belum tersedia. **Perbaikan:** jalankan `sudo apt-get update` lalu ulangi pemasangan.
- **Gejala:** Control Center menampilkan "openhop belum terpasang". **Penyebab:** backend belum dipasang untuk pengguna ini. **Perbaikan:** jalankan `./install.sh` atau `openhop-backend-setup`.
- **Gejala:** `opencode-unlimited-doctor` melaporkan WARP tidak terhubung. **Penyebab:** mode WARP atau protokol bukan MASQUE. **Perbaikan:** jalankan `sudo systemctl restart opencode-unlimited-keeper` lalu periksa ulang.
- **Gejala:** tombol "Mulai Tor" nonaktif. **Penyebab:** paket `tor` belum terpasang. **Perbaikan:** jalankan `sudo apt install tor`.
- **Gejala:** installer menolak dijalankan sebagai root. **Penyebab:** installer harus berjalan sebagai pengguna biasa. **Perbaikan:** jalankan `./install.sh` tanpa `sudo`.
- **Gejala:** build ARM kehabisan memori. **Penyebab:** kompilasi Tauri membutuhkan memori dan swap cukup. **Perbaikan:** aktifkan swap atau jalankan build di perangkat dengan RAM lebih besar.
- **Gejala:** `openhop-backend-setup` tidak ditemukan. **Penyebab:** paket `.deb` belum terpasang. **Perbaikan:** pasang paket `.deb` atau jalankan `./install.sh`.
- **Gejala:** `git push` atau `apt` membutuhkan koneksi. **Penyebab:** jaringan tidak tersedia. **Perbaikan:** siapkan akses jaringan lalu ulangi perintah.

## Batasan

- Fitur Ranking tidak tersedia.
- Tidak ada ikon tray dan menu tray.
- Paket `.deb` ARM belum disertakan di `release/`. Installer membangunnya secara native di perangkat ARM.
- Aplikasi Windows di repo `areybra/ohp` tidak termasuk repo ini.
- Panduan ini tidak mencakup Windows, macOS, atau Tor Browser.

## Referensi

- Dokumentasi teknis aplikasi: [README-aplikasi.md](README-aplikasi.md)
- Sumber awal backend Linux: [areybra/ohp](https://github.com/areybra/ohp)
- Situs openhop: [openhop.cfd](https://openhop.cfd)
