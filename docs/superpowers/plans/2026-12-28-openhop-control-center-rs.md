# openhop Control Center (Rust) — Rencana Implementasi

Tanggal: 2026-12-28
Spesifikasi: `docs/superpowers/specs/2026-12-28-openhop-control-center-rs-design.md`

## Tujuan

Membangun aplikasi desktop native Rust (egui/eframe 0.38, tray-icon 0.29 + ksni)
di `/home/areybra/AREYBRA/project/openhop-control-center` yang membaca data
openhop lokal, menampilkan tujuh layar, menjalankan aksi yang diizinkan, dan
berjalan sebagai aplikasi tray di Wayland.

## Arsitektur ringkas

- UI murni menggambar `AppState`; tidak membaca file dan tidak menunggu perintah.
- `Backend` trait memisahkan data nyata (`sources.rs`) dari data palsu
  (`fake_backend.rs`).
- `Worker` berjalan di thread latar dengan channel `mpsc`: snapshot cepat,
  doctor terjadwal (start/Refresh/Repair), antrean operasi, timeout, dan
  pembatalan process group.
- `commands.rs` adalah satu-satunya tempat daftar perintah eksternal dan timeout.
- `tray.rs`, `single_instance.rs`, `config.rs`, `i18n.rs`, `report.rs` melayani
  kebutuhan desktop.
- Modul UI memakai token warna, font Inter/JetBrains Mono yang dibundel, ikon
  vektor, dan komponen bersama di `ui/widgets.rs`.

## Prasyarat (sudah dikerjakan)

- Rust 1.101.0 (`rustup`, profil minimal) terpasang di `~/.cargo/bin`.
- Font Inter (Regular/Medium/SemiBold) dan JetBrains Mono Regular beserta
  lisensi OFL ada di `assets/fonts/`.

## Tugas

### 1. Fondasi proyek
- [ ] `Cargo.toml` dengan eframe 0.38 (glow, wayland, x11), tray-icon 0.29
  (ksni), serde, serde_json, toml, chrono, libc, thiserror, notify-rust.
- [ ] `cargo fetch` dan `cargo check` kerangka kosong lulus.
- [ ] `.gitignore`, `install.sh`, `uninstall.sh`, deskripsi paket.

### 2. Model dan aturan status
- [ ] `model.rs`: `Health`, `ServiceState`, `ConnectionInfo`, `ConnectionMode`,
  `GuardState`, `DoctorReport`, `DoctorCheck`, `CheckLevel`, `Snapshot`,
  `Settings`, `ThemeSetting`, `LanguageSetting`, `Operation`, `OperationOutcome`.
- [ ] `health()` mengikuti aturan bagian 8.10 (merah > kuning > hijau).
- [ ] Test: prioritas status, data hilang, warning, timeout, backoff, failed_hops.

### 3. Parser dan backend nyata
- [ ] `sources.rs`: `Paths`, `parse_state`, `parse_doctor`, `parse_warp_status`,
  `parse_warp_settings`, `tail_lines`, `RealBackend` snapshot cepat.
- [ ] `commands.rs`: allowlist `Doctor` (120 dtk), `Hop` (240 dtk), lainnya 20
  dtk; `pkexec` + `env` mempertahankan `HOME`, `XDG_*`, `PATH`, `OUC_*`;
  timeout/pembatalan membunuh process group; output dibatasi 100 KB.
- [ ] `fake_backend.rs` untuk semua test komponen.
- [ ] Test: parser dengan sampel nyata, allowlist, env pkexec, timeout
  membunuh child (process group), pembatalan.

### 4. Konfigurasi, i18n, laporan
- [ ] `config.rs`: TOML di `$XDG_CONFIG_HOME/openhop-control-center/config.toml`,
  default, validasi interval 5–60, autostart `.desktop` XDG.
- [ ] `i18n.rs`: `Strings` Indonesia dan Inggris, pilihan otomatis dari `LANG`.
- [ ] `report.rs`: zip lokal (stored, CRC32) berisi `doctor.txt`, `state.json`,
  `guard.log`, `system.txt`, `app.txt`; tulis ke path pilihan pengguna.
- [ ] Test: roundtrip config, autostart, zip valid, i18n.

### 5. Worker
- [ ] `worker.rs`: thread latar, snapshot cepat berkala, doctor saat start /
  Refresh / setelah Repair, antrean operasi, event `Started/Step/Finished`,
  pembatalan hop, event hop lambat (>90 dtk, ambang dapat diatur untuk test),
  pemulihan keeper setelah hop.
- [ ] Test dengan `FakeBackend`: urutan start, interval tidak menjalankan doctor,
  Refresh menjalankan doctor, RepairAll (doctor → restart → doctor), hop lambat
  dan batal, RefreshLogs, BuildReport.

### 6. Tema, komponen, dan layar
- [ ] `ui/theme.rs`: token gelap/terang persis bagian 9.2, font bundel, gaya
  global, test kontras ≥ 4.5:1.
- [ ] `ui/widgets.rs`: ikon vektor, tombol (primary/secondary/danger/ghost,
  loading, disabled + tooltip alasan, focus ring), card, badge, banner, toast,
  modal konfirmasi, field, toggle, slider, empty/skeleton state.
- [ ] `app.rs`: state UI, navigasi 7 tab, shortcut Ctrl+1..7, Ctrl+R/F5, Ctrl+,
  Ctrl+F, Esc, modal, toast 4 dtk, notifikasi merah, tray, single instance,
  sembunyikan ke tray.
- [ ] Layar: `dashboard.rs`, `connection.rs`, `logs.rs`, `repair.rs`,
  `report.rs`, `settings.rs`, `ranking.rs`.
- [ ] Test: render headless tiap layar gelap/terang pada 900x620, state loading,
  kosong, error, terpasang/tidak terpasang, modal, helper validasi Settings.

### 7. Tray, single instance, main
- [ ] `tray.rs`: ikon status, menu Buka/Ambil IP baru/Perbaiki semua/Keluar,
  klik kiri membuka jendela, update status.
- [ ] `single_instance.rs`: socket `$XDG_RUNTIME_DIR/openhop-control-center.sock`.
- [ ] `main.rs`: argumen `--hidden`, `--version`, buat tray, jalankan eframe,
  `ViewportBuilder` 1120x740, minimum 900x620, ikon jendela.
- [ ] Test: single instance mengirim pesan; tray gagal tidak membuat crash.

### 8. Verifikasi dan pemasangan
- [ ] `cargo fmt`, `cargo clippy -- -D warnings`, `cargo test` lulus.
- [ ] `cargo build --release` lulus.
- [ ] Jalankan aplikasi di sesi Wayland mesin ini; verifikasi jendela, snapshot
  nyata, tray, dan penutupan ke tray.
- [ ] `install.sh` dan `uninstall.sh` diuji dengan `HOME` sementara.
- [ ] Perbarui dokumen status di spesifikasi menjadi selesai.
