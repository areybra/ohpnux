# openhop Control Center (Rust) — Design

Tanggal: 2026-12-28
Status: Disetujui pengguna (2026-12-28); selesai diimplementasi dan diverifikasi (2026-12-29)
Lokasi proyek: `/home/areybra/AREYBRA/project/openhop-control-center`

## 1. Tujuan dan alasan

Pengguna ingin mengontrol openhop di Linux lewat UI grafis seperti control center
openhop di Windows. Di Linux, openhop hanya menyediakan skrip, dua service
systemd, dan perintah terminal. Pengguna meminta cakupan fitur penuh dengan UI
yang ditulis dalam Rust.

UI ini adalah aplikasi desktop baru. Aplikasi tidak menggantikan skrip openhop.
Aplikasi membaca data openhop dan memanggil perintah yang sudah ada.

## 2. Goals

- Menampilkan status kesehatan openhop dengan jelas: sehat, perlu perhatian,
  atau gagal.
- Menampilkan IP aktif, jumlah rotasi, rotasi gagal, alamat terpakai, dan waktu
  rotasi terakhir.
- Menyediakan tombol untuk membuka OpenCode, mengambil IP baru, menjalankan
  doctor, memperbaiki service, dan me-refresh data.
- Menyediakan tab setara Windows: Dashboard, Connection, Logs, Repair, Report,
  Settings, dan Ranking.
- Berjalan sebagai aplikasi tray: klik kiri membuka jendela, klik kanan membuka
  menu cepat, dan menutup jendela menyembunyikan aplikasi ke tray.
- Menggunakan satu binary Rust native dengan egui/eframe. Tanpa WebView dan
  tanpa Node.js.
- Tampilan modern dan profesional dengan tema gelap/terang yang konsisten.
  Setiap layar punya tujuan dan aksi utama yang jelas.
- Tetap aman: tidak mengubah database chat, tidak mengirim data ke internet,
  dan tidak menyimpan kata sandi root.

## 3. Non-goals

- Tidak membuat ulang installer openhop dan tidak mengubah skrip openhop.
- Tidak mendukung Tor, proxy kustom, clean endpoint, atau ranking online jika
  skrip Linux tidak menyediakan dukungannya.
- Tidak menyediakan fitur khusus Windows seperti patching `app.asar`, voice
  typing, atau branding OpenCode Desktop.
- Tidak membuat UI web atau aplikasi mobile.

## 4. Anti-goals

- UI tidak boleh membeku saat perintah lambat berjalan.
- UI tidak boleh menampilkan status palsu. Jika data tidak tersedia, tampilkan
  "tidak tersedia" beserta alasannya.
- UI tidak boleh menjalankan perintah berbahaya tanpa konfirmasi pengguna.
- UI tidak boleh meminta kata sandi root di dalam jendela aplikasi.

## 5. Fakta mesin dan batasan

Mesin target adalah Linux dengan Wayland dan systemd. Fakta yang sudah diperiksa:

- openhop terpasang di `~/.local/share/opencode-unlimited`.
- Data state ada di `~/.local/share/opencode-unlimited/guard/state.json` dengan
  field: `blacklist`, `burnt_until`, `offset`, `last_hop`, `last_ok_hop`,
  `hops`, `failed_hops`, `backoff_until`, `hop_counted`, `current`.
- Log guard ada di `~/.local/share/opencode-unlimited/guard/guard.log`.
- Log OpenCode ada di `~/.local/share/opencode/log/opencode.log`.
- Service: `opencode-unlimited-keeper.service` (root) dan
  `opencode-unlimited-guard.service` (user).
- Perintah yang ada: `opencode-unlimited-doctor`,
  `opencode-unlimited-hop`, dan `opencode` (shim ke `zen-lane.sh`).
- `warp-cli` ada di `/usr/bin/warp-cli` dan boleh dipanggil tanpa password
  lewat sudoers, terbatas pada perintah tertentu.
- Skrip Linux memakai mode proxy WARP di port 40000 secara default. Mode tunnel
  penuh diatur lewat variabel `OUC_WARP_MODE=warp` pada unit systemd.
- Skrip Linux belum mendukung Tor, proxy kustom, clean endpoint, atau ranking.
- Rust belum terpasang. Perlu pemasangan `rustup` sebelum implementasi.

## 6. Pendekatan yang dipertimbangkan

### A. egui/eframe + tray-icon (dipilih)

Satu binary Rust native. egui 0.38 dengan eframe menyediakan renderer native,
dukungan Wayland dan X11, serta API `App::ui`. Tray memakai `tray-icon` dengan
fitur `ksni` agar tidak membutuhkan GTK/libappindicator.

Kelebihan: satu bahasa, dependency sistem sedikit, cepat dikembangkan, tampilan
gelap kustom mudah dibuat, binary ringan.

Kekurangan: aksesibilitas terbatas, tampilan tidak mengikuti tema GTK secara
otomatis, dan tray bergantung pada host StatusNotifier (GNOME butuh ekstensi
AppIndicator).

### B. GTK4 + libadwaita

Tampilan native GNOME. Ditolak karena dependency sistem lebih banyak, tray tetap
perlu komponen terpisah, dan meniru tampilan Windows lebih banyak kerja.

### C. Tauri v2

Tampilan HTML/CSS paling mirip aplikasi Windows. Ditolak karena membutuhkan
WebKitGTK dan toolchain frontend, binary lebih berat, serta menambah bahasa
kedua.

Pengguna memilih A.

## 7. Arsitektur

### 7.1 Crate utama

- `eframe` 0.38 (fitur Wayland dan X11 aktif bawaan) untuk jendela dan render.
- `egui` 0.38 untuk widget.
- `tray-icon` 0.29 dengan `default-features = false, features = ["ksni"]`.
- `serde`, `serde_json`, `toml` untuk state dan konfigurasi.
- `chrono` untuk format waktu lokal.
- `image` untuk ikon aplikasi dan tray.
- `notify-rust` opsional untuk notifikasi desktop.
- `thiserror` untuk error yang dapat ditampilkan.

Tidak memakai runtime async. Pekerjaan lambat berjalan di thread latar dengan
channel `std::sync::mpsc`.

### 7.2 Modul

- `main.rs`: entry point, `eframe::run_native`, pemuatan konfigurasi.
- `app.rs`: state UI, loop `App::ui`, pemilihan tab, penanganan event.
- `model.rs`: tipe data `Snapshot`, `Health`, `ServiceState`, `ConnectionInfo`,
  `LogLine`, `DoctorCheck`, `Settings`.
- `sources.rs`: pembaca file dan pemanggil perintah nyata (trait `Backend`).
- `fake_backend.rs`: implementasi palsu untuk test.
- `worker.rs`: thread latar, antrean perintah, refresh berkala, event channel.
- `commands.rs`: daftar perintah yang diizinkan beserta timeout dan konfirmasi.
- `tray.rs`: ikon status, menu tray, event klik.
- `config.rs`: baca/tulis konfigurasi TOML.
- `i18n.rs`: teks Indonesia dan Inggris, pilih dari `LANG`.
- `report.rs`: pembuatan bundle laporan zip lokal.
- `ui/`: `dashboard.rs`, `connection.rs`, `logs.rs`, `repair.rs`, `report.rs`,
  `settings.rs`, `ranking.rs`, `widgets.rs`.

### 7.3 Alur data

1. Worker mengambil snapshot cepat saat start, setiap interval refresh, dan
   setelah perintah selesai. Snapshot cepat hanya membaca data lokal: file
   state, status service, `warp-cli status`, dan ekor log.
2. `opencode-unlimited-doctor` tidak dijalankan otomatis setiap interval.
   Doctor hanya berjalan saat aplikasi start, saat pengguna menekan Refresh,
   dan setelah aksi Repair. Hasil terakhir di-cache di memori dan ditampilkan
   dengan waktu pemeriksaan.
3. Worker mengirim snapshot lewat channel dan memanggil
   `egui::Context::request_repaint`.
4. UI hanya menggambar snapshot terakhir. UI tidak membaca file atau menjalankan
   perintah di thread UI.
5. Perintah pengguna masuk antrean. Worker menjalankannya satu per satu,
   mengirim status "sedang berjalan", lalu mengirim hasil dan snapshot baru.
6. Refresh cepat tidak pernah tumpang tindih. Jika satu siklus masih berjalan,
   siklus berikutnya dilewati.

### 7.4 Sumber data

| Data | Sumber | Catatan |
| --- | --- | --- |
| IP aktif, hop, gagal, blacklist | `guard/state.json` | Baca saja |
| Kesehatan lengkap | stdout `opencode-unlimited-doctor` | Timeout 120 detik |
| Status service | `systemctl is-active` | root dan `--user` |
| Status WARP | `sudo -n warp-cli --accept-tos status` | Tanpa password |
| Log guard | `guard/guard.log` | Tail 500 baris |
| Log OpenCode | `~/.local/share/opencode/log/opencode.log` | Tail 500 baris |
| Mode koneksi | `sudo -n warp-cli settings`, unit systemd | Hanya baca |
| IP baru | `pkexec env HOME=... opencode-unlimited-hop` | Butuh konfirmasi |
| Buka OpenCode | terminal default + wrapper `~/.local/bin/opencode` | Direktori kerja dari Settings |

Aturan peluncuran OpenCode: aplikasi selalu menjalankan wrapper publik
`opencode` (`~/.local/bin/opencode`), bukan binary asli
`~/.opencode/bin/opencode`. Wrapper inilah yang menjalankan `zen-lane.sh` dan
memberi kuota baru. Jika path di Settings menunjuk binary asli, aplikasi
menampilkan peringatan dan tetap memakai wrapper publik.

## 8. Layar dan perilaku

### 8.1 Jendela utama

Jendela 1120x740 dengan ukuran minimum 900x620. Tema mengikuti sistem dan
dapat diubah di Settings. Sidebar kiri selebar 224 px berisi grup navigasi dan
indikator status. Header setinggi 56 px menampilkan judul layar, status pill,
dan tombol Refresh. Spesifikasi visual ada di bagian 9.

### 8.2 Dashboard

- Kartu status besar: "Semua berjalan" (hijau), "Perlu perhatian" (kuning),
  atau "Bermasalah" (merah), beserta ringkasan satu kalimat.
- Kartu IP aktif dengan tombol salin.
- Statistik: total hop, hop gagal, alamat terpakai hari ini, waktu hop terakhir.
- Tombol utama: "Buka OpenCode", "Ambil IP baru", "Perbaiki semua",
  "Refresh".
- Daftar cek doctor ringkas (hijau/merah).

### 8.3 Connection

- Menampilkan mode saat ini: WARP proxy (port 40000) atau WARP tunnel.
- Menampilkan status tunnel, protokol (MASQUE/WireGuard), dan IP egress.
- Tombol "Ambil IP baru".
- Pilihan mode hanya tampil jika dapat diubah dengan aman. Jika perubahan
  membutuhkan root, tampilkan perintah yang bisa disalin, bukan eksekusi
  langsung.
- Tor, proxy kustom, dan clean endpoint ditandai "Tidak tersedia di Linux"
  dengan penjelasan singkat.

### 8.4 Logs

- Dua sumber: log guard dan log OpenCode.
- Tail 500 baris, auto-scroll, filter teks, tombol salin, dan tombol refresh.
- Riwayat error diambil dari baris log yang mengandung kegagalan rotasi atau
  service mati.

### 8.5 Repair

- Tombol "Perbaiki semua": jalankan doctor, restart service yang mati, lalu
  jalankan doctor lagi.
- Aksi individual: restart keeper, restart guard, reconnect WARP, jalankan
  doctor.
- Aksi root (restart keeper, hop) memakai `pkexec` dengan environment pengguna
  yang dipertahankan (`HOME`, `XDG_*`, `PATH`, `OUC_*`). Polkit menampilkan
  dialog autentikasi sistem. Installer tidak menambah aturan sudoers baru.
- Jika `pkexec` tidak ada, dibatalkan, atau gagal, tampilkan pesan dan perintah
  manual yang bisa disalin.
- Setiap aksi yang mengubah keadaan meminta konfirmasi.

### 8.6 Report

- Membuat zip lokal berisi `doctor.txt`, `state.json`, potongan log guard,
  info sistem, dan versi aplikasi.
- Pengguna memilih lokasi simpan. Tidak ada upload otomatis.
- Sebelum membuat zip, tampilkan daftar file. IP di state tidak dihapus karena
  diperlukan untuk diagnosis, tetapi UI memperingatkan bahwa zip berisi IP.

### 8.7 Settings

- Interval refresh (5–60 detik, default 10).
- Path wrapper OpenCode (default `~/.local/bin/opencode`, fallback `opencode`
  di `PATH`).
- Direktori kerja OpenCode (default `$HOME`), dipakai saat membuka terminal.
- Terminal untuk membuka OpenCode, dengan deteksi otomatis lewat
  `xdg-terminal-exec`, lalu daftar terminal yang dikenal.
- Tema: Ikuti sistem, Gelap, atau Terang.
- Animasi antarmuka: aktif atau nonaktif.
- Notifikasi desktop saat status berubah menjadi merah.
- Mulai tersembunyi di tray dan autostart saat login (XDG autostart
  `~/.config/autostart/openhop-control-center.desktop`, dikelola dari
  Settings).
- Bahasa: otomatis, Indonesia, atau Inggris.
- Direktori data openhop tidak dibuat sebagai setting. Aplikasi memakai
  `~/.local/share/opencode-unlimited` dan menghormati `XDG_DATA_HOME`.
  Override `OPENHOP_HOME` hanya untuk test.

### 8.8 Ranking

- Tidak tersedia karena tidak ada endpoint resmi di Linux. Tab menampilkan
  penjelasan, tanpa permintaan jaringan.

### 8.9 Tray

- Ikon lingkaran berwarna sesuai status.
- Klik kiri membuka atau menaikkan jendela.
- Menu kanan: Buka, Ambil IP baru, Perbaiki semua, Keluar.
- Menutup jendela menyembunyikan ke tray. Keluar benar-benar menghentikan
  aplikasi.
- Jika host tray tidak tersedia, aplikasi tetap berjalan sebagai jendela biasa.

### 8.10 Aturan status kesehatan

Status dihitung dari snapshot cepat dan hasil doctor terakhir:

- **Merah**: service keeper atau guard tidak aktif, WARP tidak terhubung,
  atau doctor melaporkan baris gagal (`✗`) untuk service, tunnel, atau egress.
- **Kuning**: doctor melaporkan peringatan (`!`), doctor belum dijalankan atau
  timeout, `state.json` hilang atau rusak, `failed_hops > 0`, atau
  `backoff_until` masih di masa depan.
- **Hijau**: kedua service aktif, WARP terhubung, doctor terakhir semua lulus,
  dan `state.json` terbaca.

Jika data saling bertentangan, status yang lebih buruk menang. Notifikasi
desktop hanya dikirim saat status berubah menjadi Merah.

### 8.11 Single instance dan autostart

- Aplikasi memakai satu instance. Instance kedua mengirim pesan ke instance
  pertama lewat socket Unix di `$XDG_RUNTIME_DIR/openhop-control-center.sock`
  dan langsung keluar. Instance pertama membuka jendelanya.
- Saat login, autostart menjalankan aplikasi dengan flag `--hidden` jika opsi
  itu aktif. Jika host tray tidak tersedia, flag `--hidden` diabaikan dan
  jendela tetap muncul.

## 9. Desain visual dan UX

### 9.1 Prinsip

- Tampilan modern, profesional, tenang, dan padat. Gaya mengikuti Swiss/utility:
  grid rapi, permukaan solid, border 1 px, tanpa efek kaca, neon, atau gradien
  dekoratif.
- Setiap layar punya satu tujuan dan satu aksi utama. Pengguna tidak perlu
  menebak langkah berikutnya.
- Status memakai ikon, label, dan warna. Warna bukan satu-satunya penanda.
- UI tidak menampilkan data palsu. Loading, kosong, error, dan tidak tersedia
  punya tampilan dan pesan sendiri.
- Semua kontrol dapat dipakai dengan keyboard dan punya fokus yang terlihat.

### 9.2 Tema dan token warna

Aplikasi mendukung tema gelap dan terang. Bawaan adalah "Ikuti sistem". Widget
memakai token semantik, bukan nilai hex langsung.

| Token | Gelap | Terang |
| --- | --- | --- |
| `bg` | `#0B1220` | `#F5F7FB` |
| `surface` | `#111B2E` | `#FFFFFF` |
| `surface-raised` | `#18253B` | `#EEF2F8` |
| `border` | `#2A3B56` | `#D8E0EC` |
| `text` | `#F1F5F9` | `#0F172A` |
| `text-secondary` | `#C3D0E3` | `#334155` |
| `text-muted` | `#93A4BE` | `#55657C` |
| `accent` | `#2563EB` | `#1D4ED8` |
| `accent-hover` | `#1D4ED8` | `#1E40AF` |
| `on-accent` | `#FFFFFF` | `#FFFFFF` |
| `accent-text` | `#93C5FD` | `#1D4ED8` |
| `accent-soft` | `#1B2A4A` | `#DBEAFE` |
| `focus` | `#93C5FD` | `#1D4ED8` |
| `success` | `#22C55E` | `#16A34A` |
| `warning` | `#F59E0B` | `#D97706` |
| `danger` | `#EF4444` | `#DC2626` |
| `success-text` / `success-soft` | `#86EFAC` / `#123326` | `#166534` / `#DCFCE7` |
| `warning-text` / `warning-soft` | `#FCD34D` / `#3A2A0A` | `#92400E` / `#FEF3C7` |
| `danger-text` / `danger-soft` | `#FCA5A5` / `#3A1218` | `#991B1B` / `#FEE2E2` |

Rasio kontras terendah pada pasangan teks adalah 5.17:1 (`on-accent` di atas
`accent` gelap). Kontras semua teks utama, sekunder, muted, dan status adalah
minimal 4.5:1. Kontras ikon dan batas kontrol adalah minimal 3:1.

### 9.3 Tipografi

- Font antarmuka: Inter (lisensi OFL). Font data teknis: JetBrains Mono
  (lisensi OFL). Kedua font dibundel di binary agar tampilan sama di semua
  mesin.
- Skala: 12 px meta, 13 px log, 14 px body/kontrol, 16 px judul bagian, 22 px
  judul layar, 28 px status utama. Tinggi baris 1.4 untuk teks dan 1.5 untuk
  log.
- Bobot 400, 500, dan 600. Label memakai sentence case. Huruf kapital hanya
  untuk singkatan seperti IP, WARP, dan DNS.
- Angka statistik dan nilai teknis memakai lebar angka tetap.

### 9.4 Tata letak, jarak, dan bentuk

- Skala jarak: 4, 8, 12, 16, 20, 24, dan 32 px.
- Sidebar 224 px; header 56 px; padding konten 24 px; celah kartu 16 px.
- Tinggi kontrol 36 px. Tombol ikon 32x32 px dengan area klik minimal 36x36 px.
- Radius: 6 px untuk tombol/input, 10 px untuk kartu, 12 px untuk modal.
  Shadow hanya untuk modal dan toast.
- Grid kartu memakai 2 kolom pada lebar minimal 1040 px dan 1 kolom di bawahnya.
- Jendela minimum 900x620 px. Konten yang panjang dapat di-scroll tanpa
  memotong tombol aksi.

### 9.5 Kerangka aplikasi

Simbol pada sketsa hanya ilustrasi. Aplikasi memakai ikon garis vektor, bukan
emoji.

```text
┌──────────────────┬──────────────────────────────────────────────────┐
│ openhop          │ Dashboard                    ● Sehat   [↻]       │
│ Control Center   │                                                  │
│ ──────────────── │ ┌──────────────────────────────────────────────┐ │
│ PANTAU           │ │ Semua berjalan                  IP aktif      │ │
│ ● Dashboard      │ │ 7 dari 7 pemeriksaan lulus     2a09:... [⧉]  │ │
│   Connection     │ │                    [Buka OpenCode] [IP baru] │ │
│   Logs           │ └──────────────────────────────────────────────┘ │
│                  │ ┌────────┐ ┌────────┐ ┌────────┐ ┌────────┐    │
│ RAWAT            │ │ Hop    │ │ Gagal  │ │ Alamat │ │ Terakhir│   │
│   Repair         │ │ 194    │ │ 3      │ │ 39     │ │ 12:40  │    │
│   Report         │ └────────┘ └────────┘ └────────┘ └────────┘    │
│                  │                                                  │
│ APLIKASI         │ Pemeriksaan terakhir · 12:41                     │
│   Settings       │ ✓ Keeper   ✓ Guard   ✓ WARP   ✓ Egress           │
│   Ranking        │                                                  │
└──────────────────┴──────────────────────────────────────────────────┘
```

- Sidebar memakai tiga grup: **PANTAU** (Dashboard, Connection, Logs),
  **RAWAT** (Repair, Report), dan **APLIKASI** (Settings, Ranking).
- Item aktif memakai garis aksen 2 px di kiri, latar `accent-soft`, dan teks
  lebih tebal. Hover memakai `surface-raised`.
- Bagian bawah sidebar menampilkan versi aplikasi dan dot status.
- Header menampilkan judul layar, status pill, dan tombol Refresh. Status pill
  berisi ikon, label, dan warna.

### 9.6 Tujuan setiap layar

| Layar | Pertanyaan yang dijawab | Aksi utama |
| --- | --- | --- |
| Dashboard | Apakah openhop sehat dan apa yang dapat saya lakukan sekarang? | Buka OpenCode |
| Connection | Jalur apa yang dipakai dan bagaimana mengganti IP? | Ambil IP baru |
| Logs | Apa yang terjadi dan di mana kegagalannya? | Filter log |
| Repair | Apa yang rusak dan bagaimana memperbaikinya? | Perbaiki semua |
| Report | Data apa yang akan ada di dalam laporan? | Buat laporan |
| Settings | Bagaimana aplikasi berperilaku? | Simpan |
| Ranking | Mengapa ranking tidak tersedia? | Tidak ada |

### 9.7 Hirarki aksi dan konfirmasi

- Satu tombol primer per layar. Tombol primer memakai `accent`; tombol sekunder
  memakai `surface` dan border; aksi berisiko memakai `danger`.
- Tombol yang mengubah koneksi atau service membuka modal konfirmasi. Judul
  menyebut aksi. Isi menyebut akibat. Tombol setuju memakai kata kerja, misalnya
  "Ambil IP baru" atau "Restart keeper". Tombol batal berlabel "Batalkan".
  Fokus awal ada di tombol Batalkan. Esc menutup modal.
- Aksi root menjelaskan bahwa dialog Polkit akan muncul. Jika pengguna
  membatalkan dialog, tampilkan banner kuning dengan perintah manual yang dapat
  disalin.
- Saat perintah berjalan, tombol terkait nonaktif dan menampilkan spinner.
  Aksi lain tetap dapat dipakai jika aman.
- Setelah sukses, tampilkan toast di kanan bawah selama 4 detik. Error tidak
  hilang sendiri; tampilkan banner dengan tombol Tutup dan Salin detail.

### 9.8 State loading, kosong, dan error

- Muat pertama: skeleton kartu dan baris. Sidebar dan header tetap tampil.
- Refresh: data lama tetap tampil. Header menampilkan spinner kecil dan teks
  "Memperbarui…".
- Data tidak ada: ikon garis, judul singkat, alasan, dan satu aksi yang relevan.
- openhop tidak terpasang: tampilkan perintah instalasi dan tombol Periksa lagi.
  Jangan tampilkan tombol aksi yang tidak berfungsi.
- Error perintah: banner di layar terkait berisi ringkasan bahasa manusia,
  detail teknis yang dapat dibuka, dan tombol Salin detail.
- Tombol nonaktif menampilkan alasan lewat tooltip, bukan hanya berwarna abu-abu.

### 9.9 Navigasi, keyboard, dan fokus

- Ctrl+1 sampai Ctrl+7 berpindah tab. Ctrl+R atau F5 menjalankan refresh.
  Ctrl+, membuka Settings. Ctrl+F memfokuskan filter log saat berada di Logs.
  Esc menutup modal. Enter mengaktifkan kontrol yang sedang fokus.
- Urutan fokus mengikuti urutan visual. Fokus terlihat sebagai ring 2 px
  berwarna `focus` di luar kontrol.
- Tidak ada aksi berisiko yang terpicu oleh Enter global.
- Tooltip tombol ikon muncul setelah 400 ms. Setiap tombol ikon punya nama
  aksesibel.

### 9.10 Aksesibilitas dan gerak

- Semua aksi tersedia lewat keyboard.
- Animasi hover 120 ms, modal 180 ms, dan toast 200 ms. Tidak ada animasi yang
  mengubah tata letak.
- Pengaturan "Animasi antarmuka" mematikan transisi non-esensial. Bawaannya
  aktif.
- Teks tidak terpotong pada ukuran jendela minimum. Log dan judul panjang dapat
  dibungkus atau di-scroll horizontal.

### 9.11 Komponen bersama

- Button: primary, secondary, ghost, dan danger; state default, hover, active,
  focus, disabled, dan loading.
- Field: label di atas, teks bantuan, dan error inline di bawah. Error dihapus
  saat input menjadi valid.
- Card: judul, nilai, dan aksi. Tanpa border ganda.
- Status badge: ikon atau dot dan label; state success, warning, danger, dan
  neutral.
- Toast, modal, banner, tooltip, navigasi sidebar, log viewer, dan empty state.
- Semua komponen memakai token. Tidak ada nilai hex langsung di widget.

## 10. Konkurensi, timeout, dan error

- Timeout: doctor 120 detik, hop 240 detik, perintah lain 20 detik. Timeout
  membunuh seluruh process group, bukan hanya proses induk.
- Hop tidak dibatalkan otomatis saat melewati 90 detik. UI menampilkan
  "masih berjalan" dan tombol Batalkan dengan peringatan bahwa keeper bisa
  tertinggal mati. Setelah hop selesai atau dibatalkan, aplikasi menjalankan
  pemulihan: memastikan keeper aktif lewat `pkexec`, lalu refresh snapshot.
- Output dipotong maksimum 100 KB per perintah.
- `sudo -n` hanya dipakai untuk perintah yang sudah diizinkan (`warp-cli`,
  `iptables` baca). Aksi root lain memakai `pkexec`. UI tidak pernah meminta
  password root di jendelanya.
- File yang hilang atau JSON rusak tidak membuat aplikasi crash. UI menampilkan
  status "data tidak tersedia" dan pesan error.
- Perintah yang sedang berjalan ditampilkan dengan spinner dan tombol disabled.

## 11. Keamanan dan privasi

- Tidak ada koneksi jaringan dari aplikasi. Semua data berasal dari file lokal
  dan perintah lokal.
- Tidak ada penulisan ke database OpenCode atau file state openhop.
- Aplikasi tidak menyimpan kredensial.
- Aksi yang mengubah service, mode, atau mengambil IP baru meminta konfirmasi.
- Bundle laporan dibuat lokal dan pengguna melihat isinya sebelum disimpan.

## 12. Pengujian dan verifikasi

- Unit test parser `state.json`, log guard, output doctor, dan format waktu.
- Unit test pemilihan status sehat/kuning/merah dari snapshot.
- Test komponen UI dengan backend palsu, tanpa menyentuh service nyata.
- Test perintah: pastikan hanya perintah yang ada di allowlist yang dijalankan.
- Test state UI: loading, kosong, error, disabled, dan konfirmasi.
- Test aksesibilitas: urutan fokus, navigasi keyboard, dan kontras token.
- Verifikasi manual di mesin ini:
  1. `cargo test` lulus.
  2. `cargo clippy -- -D warnings` lulus.
  3. Aplikasi menampilkan status sehat sesuai `opencode-unlimited-doctor`.
  4. Tombol hop meminta konfirmasi dan menjalankan hop.
  5. Tray muncul dan menu bekerja di Wayland.
  6. Menutup jendela menyembunyikan ke tray.
  7. Tema gelap dan terang tampil benar pada ukuran jendela minimum.
  8. Semua tab dapat dicapai dengan keyboard dan fokus terlihat.

## 13. Pemasangan dan distribusi

- Proyek Cargo di `/home/areybra/AREYBRA/project/openhop-control-center`.
- Binary rilis: `target/release/openhop-control-center`.
- Skrip `install.sh` menyalin binary ke `~/.local/bin`, ikon ke
  `~/.local/share/icons`, dan desktop entry ke
  `~/.local/share/applications`.
- Skrip `uninstall.sh` menghapus file yang dipasang tanpa menghapus openhop.
- Rust dipasang lewat `rustup`. Dependensi build Linux: `build-essential`,
  `pkg-config`, dan library Wayland/X11 yang dibutuhkan winit.

## 14. Yang diserahkan ke builder

- Versi persis crate dan penyesuaian API egui 0.38.
- Struktur file detail dan nama fungsi.
- Detail animasi dan komponen kecil selama tidak mengubah token, tata letak,
  atau aturan UX di bagian 9.
- Format persis zip laporan.
- Strategi caching detail dan debounce.

Keputusan yang sudah diambil di dokumen ini: wrapper OpenCode yang
diluncurkan, `pkexec` untuk aksi root, timeout dan pemulihan hop, doctor tidak
per interval, aturan status kesehatan, direktori kerja, autostart, single
instance, dan direktori data tetap.

## 15. Definisi selesai

- Aplikasi ter-build dan berjalan di Linux mesin ini.
- Semua tab pada bagian 8 berfungsi atau menampilkan alasan yang jelas jika
  tidak tersedia.
- Tampilan memakai token, tipografi, tata letak, dan komponen pada bagian 9.
- Tema gelap dan terang lulus pemeriksaan kontras dan keyboard.
- Perintah eksternal hanya dari allowlist.
- Test dan clippy lulus.
- Installer dan uninstaller tersedia dan sudah diuji.
- Pengguna bisa membuka UI dari menu aplikasi atau perintah
  `openhop-control-center`.
