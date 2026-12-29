# openhop-linux

Panduan ini menjelaskan pemasangan openhop lengkap di Linux. Isi repo ini adalah frontend dan control center openhop: aplikasi desktop Tauri v2 dengan backend Rust dan frontend web. Backend layanan openhop berasal dari repositori [areybra/ohp](https://github.com/areybra/ohp).

## Komponen

| Komponen | Sumber | Fungsi |
|---|---|---|
| Backend openhop | [areybra/ohp](https://github.com/areybra/ohp) | Skrip doctor, hop, guard, keeper, lane, unit systemd, sudoers, dan wrapper `opencode`. |
| Control Center | Repo ini | UI desktop Tauri v2, backend Rust, proxy lokal `127.0.0.1:41987`, mode WARP/Tor/kustom, diagnostik, dan pengaturan. |
| Paket amd64 | `release/openhop-control-center_0.1.0_amd64.deb` | Pemasangan backend dan frontend Control Center untuk amd64. |
| Installer ARM | `install-arm.sh` | Build dan pemasangan Control Center untuk arm64 dan armhf. |

Control Center tidak membuat ulang backend openhop. Aplikasi membaca data di `~/.local/share/opencode-unlimited` dan memanggil perintah openhop yang sudah ada.

## Prasyarat

- Linux dengan systemd dan Wayland atau X11.
- Akun pengguna biasa dengan akses `sudo`.
- `python3`, `curl`, dan `/dev/net/tun` untuk pemasangan backend openhop.
- `cloudflare-warp` atau akses apt untuk memasangnya.
- `opencode` atau akses internet untuk memasangnya.
- Paket `tor` bila memakai mode Tor.
- `pkexec` dan agen Polkit untuk aksi root dari Control Center.

Peringatan: installer backend openhop mengubah pengaturan WARP, menambah aturan sudoers, memasang dua service systemd, dan mengganti wrapper `opencode`. Jalankan installer sebagai pengguna biasa, bukan root. Periksa isi [install.sh](https://github.com/areybra/ohp/blob/main/install.sh) sebelum menjalankannya.

## Langkah pemasangan

### 1. Pasang backend openhop

1. Jalankan `git clone https://github.com/areybra/ohp`.
2. Masuk ke folder dengan `cd ohp`.
3. Jalankan `bash install.sh`.
4. Ikuti proses verifikasi sampai installer menampilkan `DONE`.
5. Tutup lalu buka ulang terminal agar `opencode` memakai wrapper baru.

### 2. Pasang Control Center di amd64

1. Unduh atau bangun `release/openhop-control-center_0.1.0_amd64.deb`.
2. Pasang dengan `sudo apt install ./release/openhop-control-center_0.1.0_amd64.deb`.
3. Jalankan `openhop-control-center`.

Untuk membangun paket dari sumber, jalankan `./build-deb.sh` di repo ini. Skrip membutuhkan Rust 1.95 atau lebih baru, Node.js 18 atau lebih baru, dan dependensi build Tauri.

### 3. Pasang Control Center di ARM

Installer ARM mendukung dua arsitektur:

- `arm64` untuk `aarch64` atau `arm64`.
- `armhf` untuk `armv7l` atau `armv8l`.

Jalankan `./install-arm.sh` di perangkat ARM. Jika paket `.deb` untuk arsitektur tersebut belum ada di `release/`, skrip memasang dependensi build, membangun aplikasi secara native, lalu memasang paket `.deb`.

Untuk pemasangan pengguna, jalankan `./install-arm.sh --user`. Skrip memasang binary ke `~/.local/bin`. Jika dependensi build belum lengkap, skrip meminta akses `sudo` untuk memasang paket apt.

### 4. Pasang Control Center untuk pengguna tanpa root

1. Bangun binary rilis dengan `(cd src-tauri && ../frontend/node_modules/.bin/tauri build --no-bundle)`.
2. Jalankan `./install.sh`.
3. Jalankan `~/.local/bin/openhop-control-center`.

## Verifikasi

1. Periksa service backend dengan `systemctl status opencode-unlimited-keeper`.
2. Periksa service pengguna dengan `systemctl --user status opencode-unlimited-guard`.
3. Jalankan `opencode-unlimited-doctor`. Pastikan semua baris penting berstatus lulus.
4. Periksa versi aplikasi dengan `openhop-control-center --version`.
5. Buka Control Center lalu periksa status di tampilan Ringkasan.
6. Pastikan proxy lokal mendengarkan dengan `ss -ltnp | grep 41987`.
7. Uji proxy dengan `curl -x http://127.0.0.1:41987 http://api.ipify.org`.
8. Periksa isi paket dengan `dpkg -L openhop-control-center`.
9. Periksa aset frontend dengan `ls /usr/lib/openhop-control-center/frontend`.

## Perilaku penting

- Close (X) hanya menyembunyikan jendela. Proxy, worker, Keeper, dan Guard tetap berjalan.
- Tidak ada ikon tray. Aplikasi membuka jendela instance utama saat peluncur dijalankan ulang.
- Tombol "Keluar sepenuhnya" menghentikan proxy lokal lalu menutup aplikasi.
- Semua mode koneksi melewati proxy lokal `127.0.0.1:41987`.
- Mode WARP memakai `127.0.0.1:40000`. Mode Tor memakai `127.0.0.1:9050`. Mode kustom memakai proxy pengguna.
- Aplikasi tidak menyalakan `tor.service` saat mulai. Pengguna menekan "Mulai Tor" secara eksplisit.
- Aplikasi tidak memakai Tor Browser dan tidak menyentuh port 9150, 9151, atau 9152.

## Troubleshooting

- **Gejala:** `apt install` gagal karena dependensi. **Penyebab:** paket `libwebkit2gtk-4.1-0` atau `libgtk-3-0` belum tersedia. **Perbaikan:** jalankan `sudo apt-get update` lalu ulangi pemasangan.
- **Gejala:** Control Center menampilkan "openhop belum terpasang". **Penyebab:** backend openhop belum terpasang atau `HOME` berbeda. **Perbaikan:** jalankan `bash install.sh` dari repo `ohp` dengan pengguna yang sama.
- **Gejala:** `opencode-unlimited-doctor` melaporkan WARP tidak terhubung. **Penyebab:** mode WARP atau protokol bukan MASQUE. **Perbaikan:** jalankan `sudo systemctl restart opencode-unlimited-keeper` lalu periksa ulang.
- **Gejala:** tombol "Mulai Tor" nonaktif. **Penyebab:** paket `tor` belum terpasang. **Perbaikan:** jalankan `sudo apt install tor`.
- **Gejala:** `./install-arm.sh` menolak mesin. **Penyebab:** arsitektur bukan ARM. **Perbaikan:** gunakan paket `.deb` amd64 atau jalankan di perangkat ARM.
- **Gejala:** build ARM kehabisan memori. **Penyebab:** kompilasi Tauri membutuhkan memori dan swap cukup. **Perbaikan:** aktifkan swap atau jalankan build di perangkat dengan RAM lebih besar.
- **Gejala:** `git push` atau `apt` membutuhkan koneksi. **Penyebab:** jaringan tidak tersedia. **Perbaikan:** siapkan akses jaringan lalu ulangi perintah.

## Batasan

- Fitur Ranking tidak tersedia.
- Tidak ada ikon tray dan menu tray.
- Paket `.deb` ARM belum disertakan di `release/`. Installer ARM membangun paket secara native.
- Backend openhop tetap dikelola oleh repo `areybra/ohp`.
- Panduan ini tidak mencakup Windows, macOS, atau Tor Browser.

## Referensi

- Dokumentasi teknis aplikasi: [README-aplikasi.md](README-aplikasi.md)
- Repositori backend Linux: [areybra/ohp](https://github.com/areybra/ohp)
- Situs openhop: [openhop.cfd](https://openhop.cfd)
