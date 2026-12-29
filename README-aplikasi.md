# openhop Control Center

Aplikasi desktop Linux berbasis Tauri v2 untuk mengontrol openhop. Backend ditulis dengan Rust. Frontend ditulis dengan HTML, CSS, dan JavaScript. Frontend tertanam di binary dan juga dipasang di `/usr/lib/openhop-control-center/frontend`.

Panduan pemasangan openhop lengkap untuk Linux tersedia di [README.md](README.md).

## Fitur

- Lima tampilan: Ringkasan, Koneksi, Perlindungan, Alat & diagnostik, dan Pengaturan.
- Status kesehatan, IP keluar, status WARP, status Tor, status Keeper, status Guard, dan status proxy lokal.
- Mode koneksi Cloudflare WARP, Tor sistem (`tor.service`), dan proxy kustom SOCKS5/HTTP.
- Satu proxy lokal fail-closed di `127.0.0.1:41987` selama aplikasi berjalan.
- Aksi cepat: buka OpenCode, ambil IP baru, perbaiki semua, doctor, dan kendali service.
- Log guard, log OpenCode, laporan diagnostik lokal, serta pemakaian token dari database OpenCode.
- Pencarian fitur dengan `Ctrl+K`.
- Tema gelap, terang, atau ikut sistem. Bahasa Indonesia atau Inggris.
- Tombol Close (X) hanya menyembunyikan jendela. Proxy, worker, Keeper, dan Guard tetap berjalan.
- Tombol "Keluar sepenuhnya" membuka modal konfirmasi. Setelah dikonfirmasi, aplikasi menghentikan proxy lokal lalu keluar.
- Peluncuran ulang saat jendela tersembunyi memunculkan jendela instance utama.
- Tanpa fitur Ranking dan tanpa ikon tray.

## Prasyarat

- Linux dengan Wayland atau X11 dan systemd.
- openhop backend sudah terpasang untuk data dan perintah nyata. Lihat [README.md](README.md).
- `libwebkit2gtk-4.1-0` dan `libgtk-3-0` untuk menjalankan paket `.deb`.
- `pkexec` dan agen Polkit untuk aksi root.
- Terminal yang didukung, misalnya `xdg-terminal-exec` atau terminal yang dikenal aplikasi.
- Paket `tor` bila memakai mode Tor.
- Rust 1.95 atau lebih baru, Node.js 18 atau lebih baru, dan dependensi build Tauri untuk membangun dari sumber.

Pasang dependensi build di Ubuntu atau Debian:

```bash
sudo apt-get update
sudo apt-get install -y build-essential curl wget file pkg-config \
  libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev patchelf nodejs npm
```

## Paket .deb (amd64)

Paket `.deb` memasang backend dan frontend secara penuh. Isi paket:

| Path | Isi |
|---|---|
| `/usr/bin/openhop-control-center` | Binary backend Rust dengan frontend tertanam. |
| `/usr/lib/openhop-control-center/frontend/` | Aset frontend hasil build Vite. |
| `/usr/lib/openhop-control-center/gstreamer-1.0/` | Plugin aset Tauri. |
| `/usr/share/applications/openhop-control-center.desktop` | Entri menu aplikasi. |
| `/usr/share/icons/hicolor/256x256/apps/openhop-control-center.png` | Ikon aplikasi. |
| `/usr/share/doc/openhop-control-center/changelog.gz` | Changelog paket. |

Langkah build dan pasang:

1. Jalankan `./build-deb.sh`.
2. Periksa paket dengan `dpkg-deb -I release/openhop-control-center_0.1.0_amd64.deb`.
3. Pasang paket dengan `sudo apt install ./release/openhop-control-center_0.1.0_amd64.deb`.
4. Jalankan aplikasi dengan `openhop-control-center`.

Skrip `build-deb.sh` menjalankan `npm run build`, membangun binary Tauri rilis, lalu menyalin `.deb` ke `release/`. Skrip ini memakai `frontend/node_modules/.bin/tauri` bila tersedia. Jika tidak tersedia, skrip memakai `cargo tauri`.

## Installer ARM (arm64 dan armhf)

Skrip `install-arm.sh` mendukung dua arsitektur ARM:

| Arsitektur | Nilai `uname -m` | Nama arsitektur Debian |
|---|---|---|
| ARM 64-bit | `aarch64`, `arm64` | `arm64` |
| ARM 32-bit hard float | `armv7l`, `armv8l` | `armhf` |

Skrip ini memakai paket `.deb` di `release/` bila paket untuk arsitektur tersebut sudah ada. Jika belum ada, skrip membangun aplikasi secara native di perangkat ARM, lalu memasang paket `.deb`.

Langkah pemasangan sistem:

1. Jalankan `./install-arm.sh`.
2. Ikuti permintaan kata sandi `sudo` bila dependensi build perlu dipasang.
3. Jalankan aplikasi dengan `openhop-control-center`.

Pilihan lain:

| Perintah | Kegunaan |
|---|---|
| `./install-arm.sh --user` | Bangun binary lalu pasang ke `~/.local/bin` tanpa root. |
| `./install-arm.sh --deb /path/paket.deb` | Pasang file `.deb` ARM yang sudah tersedia. |
| `./install-arm.sh --help` | Tampilkan bantuan. |

Peringatan: skrip ARM memasang dependensi build dengan `apt-get` dan Node.js 22 dari NodeSource bila Node.js versi lama. Periksa kebijakan jaringan dan paket sebelum menjalankannya di perangkat produksi.

## Pemasangan lokal untuk pengguna

Langkah pemasangan tanpa root:

1. Bangun binary rilis dengan `(cd src-tauri && ../frontend/node_modules/.bin/tauri build --no-bundle)`.
2. Jalankan `./install.sh`.
3. Jalankan `~/.local/bin/openhop-control-center`.

Skrip `install.sh` menyalin binary ke `~/.local/bin`, ikon ke `~/.local/share/icons/hicolor/256x256/apps`, dan entri desktop ke `~/.local/share/applications`. Skrip `uninstall.sh` menghapus file tersebut tanpa menghapus konfigurasi pengguna.

## Verifikasi

1. Periksa versi dengan `openhop-control-center --version`.
2. Periksa paket terpasang dengan `dpkg -s openhop-control-center`.
3. Periksa daftar file paket dengan `dpkg -L openhop-control-center`.
4. Periksa aset frontend dengan `ls /usr/lib/openhop-control-center/frontend`.
5. Buka aplikasi lalu periksa pil status di bilah atas.
6. Uji proxy lokal aktif dengan `curl -x http://127.0.0.1:41987 http://api.ipify.org`.
7. Periksa status Tor dengan `systemctl status tor.service`.
8. Periksa file autostart dengan `cat ~/.config/autostart/openhop-control-center.desktop`.
9. Tutup jendela dengan tombol X. Pastikan proses masih berjalan dan port 41987 masih mendengarkan.
10. Jalankan `openhop-control-center` lagi. Pastikan jendela instance utama muncul.
11. Tekan "Keluar sepenuhnya" lalu konfirmasi. Pastikan proses berhenti dan port 41987 tertutup.

Untuk memeriksa simulasi pemasangan paket:

```bash
apt-get -s install ./release/openhop-control-center_0.1.0_amd64.deb
```

## Perilaku jendela dan proses

- Jendela utama memakai `StartupWMClass=openhop-control-center` pada entri desktop.
- Aplikasi memakai single instance berbasis socket di direktori runtime pengguna.
- Close (X) memanggil `prevent_close()` lalu `hide()`.
- Jendela tetap tersembunyi sampai pengguna menjalankan peluncur aplikasi lagi.
- Tidak ada ikon tray. Jendela yang tersembunyi tidak memiliki menu tray.
- "Keluar sepenuhnya" memakai modal konfirmasi di dalam halaman.
- Setelah konfirmasi, backend menjalankan guard shutdown lalu `app.exit(0)`.
- Saat aplikasi keluar, proxy lokal 41987 ditutup. `tor.service` tidak dihentikan.

## Konfigurasi

File konfigurasi berada di `${XDG_CONFIG_HOME:-$HOME/.config}/openhop-control-center/config.toml`. File ditulis dengan izin `0600` karena dapat memuat kredensial proxy. State rotasi disimpan di `state.toml` pada direktori yang sama.

| Kunci | Nilai | Kegunaan |
|---|---|---|
| `connection_mode` | `warp`, `tor`, `custom` | Mode koneksi aktif. |
| `custom_proxy_type` | `socks5`, `http` | Jenis proxy kustom. |
| `custom_proxies` | teks | Daftar proxy, satu entri per baris atau dipisah koma/titik koma. |
| `custom_proxy_index` | angka | Indeks proxy kustom aktif. |
| `refresh_interval_secs` | 5–60 | Interval refresh snapshot dalam detik. Nilai di luar rentang di-clamp. |
| `opencode_wrapper` | path | Path wrapper `opencode` untuk tombol "Buka OpenCode". |
| `working_dir` | path | Direktori kerja saat membuka OpenCode. |
| `terminal` | teks | Terminal pilihan. Kosongkan untuk deteksi otomatis. |
| `theme` | `system`, `dark`, `light` | Tema tampilan. |
| `animations` | boolean | Sakelar animasi. |
| `notify_critical` | boolean | Sakelar penanda kondisi kritis. |
| `start_hidden` | boolean | Mulai tanpa menampilkan jendela. |
| `autostart` | boolean | Pasang entri autostart pengguna. |
| `language` | `auto`, `id`, `en` | Bahasa tampilan. |

Mode WARP memakai proxy `127.0.0.1:40000`. Mode Tor memakai SOCKS5 `127.0.0.1:9050` lewat `tor.service`. Mode kustom memakai proxy pengguna. Semua mode melewati proxy lokal `127.0.0.1:41987`.

Peringatan keamanan:

- Mode Tor dan proxy kustom bersifat fail-closed. Jika upstream mati, koneksi OpenCode gagal.
- Jangan hapus atau ubah `tor.service` saat mode Tor aktif.
- Password proxy tidak ditulis ke log, laporan, atau label status. Lindungi file `config.toml`.
- Menghentikan Keeper dapat memutus lalu lintas WARP. Aplikasi meminta konfirmasi sebelum menghentikan Keeper atau Guard.
- Aplikasi tidak memakai Tor Browser dan tidak menyentuh port 9150, 9151, atau 9152.

## Troubleshooting

- **Gejala:** aplikasi menampilkan "openhop belum terpasang". **Penyebab:** data openhop tidak ada di `~/.local/share/opencode-unlimited`. **Perbaikan:** pasang openhop backend sesuai [README.md](README.md).
- **Gejala:** tombol "Mulai Tor" atau "Hentikan Tor" nonaktif. **Penyebab:** unit `tor.service` atau binary `tor` tidak ditemukan. **Perbaikan:** jalankan `sudo apt install tor`.
- **Gejala:** proxy lokal membalas `502 Bad Gateway`. **Penyebab:** upstream mode aktif gagal. **Perbaikan:** periksa status upstream di tampilan Koneksi.
- **Gejala:** port 41987 tidak mendengarkan. **Penyebab:** port dipakai proses lain atau aplikasi tidak berjalan. **Perbaikan:** hentikan proses pemakai port lalu jalankan ulang aplikasi.
- **Gejala:** jendela tidak muncul setelah peluncuran ulang. **Penyebab:** instance utama tidak merespons socket. **Perbaikan:** periksa proses dengan `pgrep -a openhop-control-center`, lalu hentikan proses lama.
- **Gejala:** tombol "Buka OpenCode" gagal. **Penyebab:** wrapper, direktori kerja, atau terminal tidak ditemukan. **Perbaikan:** perbaiki nilai terkait di tampilan Pengaturan.
- **Gejala:** dialog Polkit tidak muncul. **Penyebab:** `pkexec` atau agen Polkit tidak tersedia di sesi. **Perbaikan:** periksa sesi desktop lalu jalankan perintah manual pada banner kegagalan.
- **Gejala:** `./install-arm.sh` menolak arsitektur. **Penyebab:** mesin bukan ARM. **Perbaikan:** gunakan paket `.deb` amd64 di mesin amd64.
- **Gejala:** build ARM gagal karena dependensi. **Penyebab:** paket build Tauri atau Node.js belum tersedia. **Perbaikan:** jalankan ulang skrip dan periksa keluaran `apt-get`.

## Batasan

- Tidak ada fitur Ranking dan tidak ada permintaan jaringan untuk ranking.
- Tidak ada ikon tray dan tidak ada menu tray.
- Aplikasi tidak memasang ulang openhop backend dan tidak mengubah skrip openhop.
- Aplikasi tidak mengunduh Tor dan tidak menyalakan `tor.service` otomatis.
- Mode Tor dan proxy kustom aktif selama aplikasi berjalan.
- Rotasi otomatis Guard hanya untuk WARP. Di mode Tor atau kustom, gunakan tombol "Ambil IP baru".
- Fitur khusus Windows tidak tersedia: clean endpoint, mode VPN, openhop Turbo, patching OpenCode Desktop, voice typing, dan auto-update.
- Paket `.deb` arm64 dan armhf belum disediakan di `release/`. Skrip ARM membangun paket secara native di perangkat.

## Referensi

- Spesifikasi desain awal: [docs/superpowers/specs/2026-12-28-openhop-control-center-rs-design.md](docs/superpowers/specs/2026-12-28-openhop-control-center-rs-design.md)
- Spesifikasi UI Windows, Tor, dan proxy kustom: [docs/superpowers/specs/2026-12-29-openhop-control-center-windows-ui-design.md](docs/superpowers/specs/2026-12-29-openhop-control-center-windows-ui-design.md)
- Rencana implementasi UI: [docs/superpowers/plans/2026-12-29-openhop-control-center-windows-ui.md](docs/superpowers/plans/2026-12-29-openhop-control-center-windows-ui.md)
- Panduan openhop Linux: [README.md](README.md)
