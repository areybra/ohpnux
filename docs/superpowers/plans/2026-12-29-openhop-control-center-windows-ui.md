# openhop Control Center — UI gaya Windows, Tor, dan proxy kustom

Tanggal: 2026-12-29
Spesifikasi: `docs/superpowers/specs/2026-12-29-openhop-control-center-windows-ui-design.md`
Rencana dasar: `docs/superpowers/plans/2026-12-28-openhop-control-center-rs.md`

## Tujuan

Mengganti UI sidebar tujuh tab dengan tata letak Windows (SIMPLE, ADVANCED,
RANKING), menambah token usage, Tor (`tor.service`), proxy kustom, dan satu
proxy lokal `127.0.0.1:41987` yang aktif juga saat aplikasi mulai tersembunyi
ke tray. Semua aturan aman lama tetap berlaku.

## Prinsip kerja

- Tulis test yang gagal lebih dulu untuk tiap modul logika, lalu implementasi.
- `cargo test` dijalankan per tugas; `cargo fmt --check` dan
  `cargo clippy --all-targets -- -D warnings` sebelum verifikasi akhir.
- Tidak ada password proxy di log, laporan, atau label status.
- Fail-closed: mode Tor/kustom yang upstream-nya mati tidak pernah jatuh ke
  WARP atau koneksi langsung.
- Setiap perilaku yang terlihat pengguna memakai kunci i18n `id` dan `en`.

## Tugas

### 1. Model inti dan aturan kesehatan

File: `src/model.rs`

- [ ] Tambah `EgressMode { Warp, Tor, Custom }` (`#[serde(rename_all = "lowercase")]`,
  `Default = Warp`, `as_str()`), `TorStatus { Running { host, port }, NotRunning, NotInstalled }`,
  `CustomStatus { count, index, label: Option<String>, valid }`,
  `EgressStatus { mode, proxy_listening, proxy_error: Option<String>, tor, custom, egress_ip }`,
  semuanya `Default` aman dan `Clone, Debug, PartialEq`.
- [ ] Tambah `TokenStats { available, sessions, projects, input, output, cache_read, cache_write, reasoning, cost, updated_at }`
  dengan `Default` (`available = false`). Tambah `Snapshot.tokens: TokenStats`,
  `Snapshot.egress: EgressStatus`.
- [ ] Tambah `IssueSeverity { Warn, Fail }`, `HealthIssue { severity, title, detail }`,
  dan `pub fn health_issues(snap: &Snapshot, lang: Language) -> Vec<HealthIssue>`:
  - Mode WARP + `snap.doctor` ada: hanya `Warn`/`Fail`, urut doctor, teks dipecah
    pada `" — "` pertama menjadi `title` / `detail` (tanpa pemisah → detail kosong).
  - Mode WARP tanpa doctor: fallback lokal berurutan (state guard rusak → Warn,
    keeper/guard tidak aktif → Fail, WARP tidak tersambung → Fail, tanpa egress →
    Fail, hop gagal/backoff → Warn) dengan `t(lang, ...)`.
  - Mode Tor/kustom: dari `snap.egress` (proxy lokal tidak mendengarkan → Fail
    detail `proxy_error`; Tor mode + tidak berjalan → Fail; kustom tidak valid →
    Fail). Doctor diabaikan.
- [ ] `Snapshot::health`: mode WARP memakai aturan lama; Tor/kustom → `Critical`
  bila `health_issues` berisi `Fail`, selain itu `Healthy`.
- [ ] Tambah `Operation::{StartKeeper, StopKeeper, StartGuard, StopGuard, StartTor, StopTor}`;
  `CommandKind::{StartKeeper, StopKeeper, StartGuard, StopGuard, StartTor, StopTor}`;
  `ALL` jadi 11; timeout (StartTor 60 dtk, lainnya 20 dtk); `needs_root` untuk
  keeper dan Tor; `command_kind`, `changes_state`, `op_label_key` diperbarui.
- [ ] Test: `health_issues` (WARP dengan/tanpa doctor, pemisahan `" — "`, tanpa
  pemisah, fallback), health Tor/kustom, `TokenStats::default`, `CommandKind::ALL.len() == 11`.

### 2. Parser proxy kustom

File: `src/egress.rs` (baru)

- [ ] Konstanta `MAX_PROXIES = 5000`, `PROXY_PORT = 41987`, `WARP_PORT = 40000`, `TOR_PORT = 9050`,
  `TOR_HOST = "127.0.0.1"`, `EGRESS_IP_URL = "http://api.ipify.org"`.
- [ ] `ProxyKind { Socks5, Http }` (serde lowercase, `Default = Socks5`), `ProxyEntry { host, port, user, password, scheme }`
  dengan `label()` → `host:port` (IPv6 dalam kurung siku), tanpa kredensial.
- [ ] `parse_proxy_item(item) -> Option<ProxyEntry>` mengikuti aturan Windows:
  komentar `#` dan kosong ditolak; `socks5://`/`socks5h://`/`socks://`/`http://`/`https://`;
  `user:pass@host:port`; `[ipv6]:port`; IPv6 polos dengan port di akhir; `host:port`;
  `user:password:host:port`; `host:port:user:password`; port saja → `127.0.0.1:port`; port 1–65535.
- [ ] `parse_proxy_entries(raw) -> Vec<ProxyEntry>` (pemisah koma/titik koma/spasi/baris, batas 5000),
  `has_valid_proxy(raw) -> bool`, `parse_proxy_list(raw) -> Vec<String>`,
  `normalize_type(raw: &str) -> ProxyKind`.
- [ ] Test: semua format, IPv6, komentar, pemisah, batas 5000, label tanpa kredensial.

### 3. Konfigurasi dan state rotasi

File: `src/config.rs`

- [ ] Tambah field `Settings`: `connection_mode: EgressMode` (default `Warp`),
  `custom_proxy_type: ProxyKind` (default `Socks5`), `custom_proxies: String` (default kosong),
  `custom_proxy_index: usize` (default 0).
- [ ] `normalize_on_load(&mut Settings) -> Option<&'static str>`: tipe proxy dipaksa valid
  (serde sudah menolak nilai asing → default), indeks dijepit; `connection_mode = Custom`
  tanpa proxy valid → `Warp` dan kembalikan `Some("banner.custom_reset")`; `load_from_validated`
  mengembalikan `(Settings, Option<&'static str>)`; `load()` tetap kompatibel.
- [ ] `save_config_to(path, settings)` menulis dengan izin `0600` (buat file lalu
  `set_permissions(0o600)`) dan dipakai `save_to`.
- [ ] `StateFile { egress_hops: u64 }` di `$XDG_CONFIG_HOME/openhop-control-center/state.toml`:
  `state_file_path()`, `load_state_from(path)`, `save_state_to(path, &StateFile)` (0600).
- [ ] Test: roundtrip field baru, izin config 0600, state roundtrip 0600, normalisasi
  mode custom kosong → warp + banner.

### 4. Server proxy lokal dan runtime egress

File: `src/proxy.rs` (baru)

- [ ] `EgressRuntime` (dibungkus `Arc`): `mode`, `proxy_listening`, `proxy_error`,
  `custom_entries`, `custom_index`, `tor_user`, `tor_password`, `active_tunnels`,
  `last_upstream_error`, `hops`. Konstruktor `in_memory()`, `from_settings(&Settings, hops)`,
  `apply_mode(mode)`, `set_custom(kind, entries, index)`, `rotate_tor_credentials()`,
  `next_custom_index()`, `close_all_tunnels()`, `snapshot(...) -> EgressStatus` (dengan status
  Tor dari backend), `set_tor_status`, `set_listening`, `set_probe_ip`, `hop_count`.
- [ ] `ProxyServer::start(runtime, port) -> Result<ProxyServer, String>`; `bind` ke
  `127.0.0.1:41987` (port uji/0 diizinkan); `local_addr()`; thread accept; `Drop`
  menutup listener dan semua tunnel. Bind gagal → `Err`, pemanggil menandai
  `proxy_listening = false` dan `proxy_error`.
- [ ] `handle_client(stream, runtime)`: baca request line + header (batas 64 KB, timeout 10 dtk).
  - `CONNECT host:port` → upstream mode aktif; sukses → `HTTP/1.1 200 Connection established\r\n\r\n`;
  - HTTP biasa bentuk absolut `GET http://host/path HTTP/1.1` → upstream HTTP (header absolut);
  - metode/format lain → `405`/`400`; mode tidak siap → `502 Bad Gateway` (fail-closed).
- [ ] Upstream:
  - WARP: HTTP `CONNECT` ke `127.0.0.1:40000`, salin header (termasuk Proxy-Authorization bila ada).
  - Kustom HTTP: HTTP `CONNECT` ke entri aktif dengan `Proxy-Authorization: Basic` bila kredensial ada.
  - SOCKS5 (Tor/kustom): sapaan `05 01 02` bila kredensial (Tor selalu), `05 01 00` tanpa;
    RFC 1929 username/password; `CONNECT` dengan domain (ATYP 3) untuk Tor dan hostname kustom,
    IP literal bila target berupa IP; balas sesuai kode; gagal → `502`.
  - Tor: selalu SOCKS5 `127.0.0.1:9050` dengan kredensial runtime; Tor mati → 502.
- [ ] Registry tunnel: `TunnelGuard` menambah/mengurangi `active_tunnels` dan menyimpan
  `TcpStream` clone (via `try_clone`) agar `close_all_tunnels` memanggil `shutdown(Both)`;
  penyalinan dua arah dengan dua thread + `join`, EOF menutup sisi lain.
- [ ] `probe_egress_ip(port) -> Option<String>`: HTTP GET absolut ke `http://api.ipify.org/`
  lewat proxy lokal, timeout 5 dtk, parse body sebagai IP; dipakai worker.
- [ ] `check_tor_status(host, port) -> TorStatus`: cek unit/biner → `NotInstalled`; TCP 300 ms +
  SOCKS5 `05 01 00` → `05 00` = `Running`, lainnya `NotRunning`.
- [ ] Test (server palsu lokal): CONNECT + HTTP biasa via WARP palsu; SOCKS5 kustom
  (domain + user/password); HTTP kustom + Basic auth; Tor dengan kredensial berganti
  setelah rotasi; tunnel ditutup saat rotasi; port terpakai; permintaan tidak valid;
  fail-closed tanpa koneksi ke WARP langsung; handle drop menutup listener; probe IP;
  deteksi Tor palsu.

### 5. Perintah service dan Tor

File: `src/commands.rs`

- [ ] `spec_for`: `StartKeeper`/`StopKeeper` → pkexec env `/usr/bin/systemctl start|stop opencode-unlimited-keeper.service`;
  `StartGuard`/`StopGuard` → `/usr/bin/systemctl --user start|stop opencode-unlimited-guard.service`
  dengan env pengguna; `StartTor`/`StopTor` → pkexec env `/usr/bin/systemctl start|stop tor`.
- [ ] `manual_command` untuk keenam jenis baru.
- [ ] `tor_unit_exists(unit, path)` helper untuk test (cek `systemctl cat` atau biner tor di
  `/usr/bin/tor`, `/usr/sbin/tor`, `/usr/local/bin/tor`).
- [ ] Test allowlist: perintah, env, timeout, root flag, `ALL.len() == 11`, manual command.

### 6. Backend nyata, sumber data, worker

File: `src/sources.rs`, `src/worker.rs`, `src/fake_backend.rs`

- [ ] `Backend` trait: tambah `egress_status(&self, runtime: &EgressRuntime) -> EgressStatus`
  (atau `snapshot` menerima runtime lewat `RealBackend::with_runtime`), `token_stats(&self) -> TokenStats`,
  `wait_socks_ready(&self) -> bool` untuk StartTor.
- [ ] `RealBackend::quick_snapshot`: isi `egress` (mode/entri dari runtime, status Tor via
  `check_tor_status`, `proxy_listening`, `proxy_error`, `egress_ip` probe Tor/kustom maks 1×/15 dtk),
  `tokens` via `token_stats` (cache 60 dtk).
- [ ] `token_stats`: SQLite read-only `session_v2` di
  `$XDG_DATA_HOME/opencode/opencode.db` (fallback `~/.local/share/opencode/opencode.db`)
  memakai `rusqlite`; query jumlah sesi, proyek, input, output, cache read/write, reasoning,
  biaya, waktu update; file tidak ada/error → `available = false`.
- [ ] `system_info`/laporan: `egress_mode`, `proxy_listening`, `tor_status`,
  `custom_proxy_count`, `custom_proxy_active` (label saja, tanpa password).
- [ ] Worker: operasi baru `StartKeeper`/`StopKeeper`/`StartGuard`/`StopGuard` di jalur
  perintah tunggal + snapshot; `StartTor` jalankan perintah lalu polling SOCKS 500 ms
  sampai 60 dtk (berhasil → snapshot; habis → gagal); `StopTor` jalankan perintah 20 dtk;
  langkah `Step::{StartKeeper, StopKeeper, StartGuard, StopGuard, StartTor, StopTor}`.
  `merged_snapshot` mempertahankan aturan WARP dan membiarkan egress dari backend.
- [ ] `FakeBackend`: field `egress`, `tokens`, `lines`/status Tor, efek `StartTor`/`StopTor`,
  dukungan antrean hasil `wait_socks_ready`.
- [ ] Test worker: Start/Stop keeper/guard memanggil perintah & snapshot; StartTor berhasil
  dan timeout; StopTor; egress di snapshot.

### 7. State aplikasi, aksi, modal, pintasan

File: `src/app.rs`

- [ ] Ganti `Tab` → `View { Simple, Advanced, Ranking }`, `ALL_VIEWS`, `active_tab` → `view`;
  `views_for_op(op)` sesuai bagian 11 spec (Simple+Advanced untuk operasi umum, Advanced
  saja untuk `RefreshLogs`/`BuildReport`, Ranking kosong).
- [ ] Field baru: `report_open`, `egress: Arc<EgressRuntime>`, `state: config::StateFile`,
  `activity_tab: ActivityTab { Errors, Guard, Opencode, UsedIps }`, `custom_input: String`,
  `custom_type: ProxyKind`, `custom_error: Option<String>`, `custom_import_open: bool`,
  `custom_import_path: String`, `config_notice: Option<&'static str>`, `focus_settings: bool`.
- [ ] `ModalKind` tambah `StopKeeper`, `StopGuard`, `StopTor` (judul/isi/konfirmasi/catatan,
  operasi), dan `new` menerima runtime + state + peringatan normalisasi config; bila
  config dinormalkan, tampilkan banner peringatan.
- [ ] Aksi egress langsung:
  - `set_egress_mode(mode, ctx)`: validasi kustom, simpan config, reset indeks saat masuk
    kustom, perbarui runtime, tutup tunnel, simpan state, toast; gagal simpan → banner.
  - `save_custom_proxy(kind, input, ctx)`: parse; kosong → `custom_error`; valid → simpan,
    mode kustom, indeks 0, tutup tunnel, toast.
  - `import_custom_proxy(path, ctx)`: baca file maks 2 MB (UTF-8 lossy), ganti `,`/`;` jadi
    baris, ambil valid maks 5000; kosong → `custom_error`; selain itu isi input, simpan,
    aktifkan mode kustom, toast.
  - `request_hop(ctx)`: WARP → `submit(Hop)`; Tor → cek status, putar kredensial, tutup
    tunnel, tambah hops + simpan state, toast; kustom → kosong → banner, satu entri → toast,
    >1 → indeks berikutnya, simpan config, perbarui runtime, tutup tunnel, tambah hops, toast.
  - `next_custom_proxy(ctx)` untuk tombol "Proxy berikutnya".
  - `start_service(op)`/`request_stop_service(kind)`: start langsung `submit`, stop buka modal.
- [ ] Sakelar keeper/guard: aktif → `submit(StartKeeper/StartGuard)`; nonaktif → modal
  `StopKeeper/StopGuard`; Tor: `StartTor` langsung, `StopTor` lewat modal.
- [ ] `submit`/`handle_outcome`: toast untuk operasi baru; kegagalan manual command untuk
  root; `BuildReport` sukses menutup modal laporan + toast; gagal menyimpan banner dengan
  rute Advanced; modal laporan tetap terbuka saat gagal; `report_open` tidak menutup saat
  operasi berjalan; Esc/backdrop menutup modal tanpa membatalkan operasi.
- [ ] `BuildReport` validasi di modal: `submit_report(ctx)` memeriksa path dan mengisi
  `report.error` atau submit.
- [ ] Pintasan: Ctrl+1/2/3 → Simple/Advanced/Ranking; Ctrl+R/F5; Ctrl+, → Advanced +
  `focus_settings`; Ctrl+F hanya saat Advanced + tab log.
- [ ] `poll`: tray `Hop` memanggil `request_hop`; tray `RepairAll` buka modal RepairAll
  hanya di mode WARP atau tetap route ke Simple; notifikasi hanya transisi merah;
  `sync_tray` tetap.
- [ ] Test unit app: helper `views_for_op`, `request_hop` per mode, `set_egress_mode`,
  `save_custom_proxy`, `import_custom_proxy`, `start/stop` service, `HealthIssue` UI.

### 8. Tema, ikon, komponen, dan i18n

File: `src/ui/theme.rs`, `src/ui/icons.rs` (baru), `src/ui/widgets.rs`, `src/i18n.rs`

- [ ] Token baru persis bagian 5 spec (`bg_deep`, `surface_2`, `surface_3`, `border`,
  `border_strong`, `border_hard`, `amber`, `amber_hi`, `amber_text`, `ink`, `paper`, `ok`,
  `ok_text`, `warn`, `warn_text`, `bad`, `bad_text`, `info`, `info_text`), tema terang adaptasi;
  radius 4/3; test kontras ≥ 4.5:1 untuk semua pasangan teks gelap dan terang.
- [ ] `icons.rs`: ikon garis 24-grid dengan painter egui: monitor, terminal, rotate, hop,
  power, wrench, flag, trophy, check, alert, stop, x, info, arrow, copy, trash, shield,
  zap, plug, lock, layers, globe, folder, shuffle, plus, spinner.
- [ ] `widgets.rs`: `chamfer_card`, `action_card`, `status_pill`, `stamp`, `switch`, `fact`,
  `section_label`, `segmented_tabs`, `icon_button`, `spinner`; pertahankan `Button`, banner,
  toast, field, modal, code block, skeleton, empty state.
- [ ] `i18n.rs`: tambah semua kunci baru `id` dan `en` untuk bilah atas, pil status, kartu
  status, token, aksi, perlindungan, aktivitas, jenis koneksi (WARP/Tor/kustom), alat
  perbaikan, pengaturan, laporan, ranking, modal, toast, banner; test kesetaraan kunci dan
  placeholder tetap lulus.

### 9. Layar baru

File: `src/ui/mod.rs`, `simple.rs`, `advanced.rs`, `activity.rs`, `connection.rs`,
`repair.rs`, `settings_card.rs`, `report_dialog.rs`, `ranking.rs` (ganti modul lama:
`dashboard.rs`, `logs.rs`, `settings.rs`, `report.rs`, `connection.rs`, `repair.rs`).

- [ ] `mod.rs`: bilah atas 64 px (logo, wordmark, chip versi, pil status, tombol laporan,
  pemilih SIMPLE|ADVANCED|RANKING, refresh), area konten maks 1040 px di tengah, footer 30 px,
  banner (sesuai view), strip operasi berjalan, toast, modal konfirmasi, modal laporan.
- [ ] `simple.rs`: panel belum terpasang; kartu status (pita 6 px, stempel 64 px, kicker,
  judul/subjudul per mode, "Perbaiki semua" hanya WARP tidak sehat, daftar `HealthIssue`,
  "Detail teknis", 4 fakta); kartu token (sembunyi bila `!available`); 3 kartu aksi
  (Buka OpenCode, Ambil IP baru, Perbaiki semua); kartu Perlindungan (keeper, guard, catatan
  non-WARP); tautan ke Advanced; footer.
- [ ] `advanced.rs`: urutan Perlindungan, Aktivitas, Jenis koneksi, Alat perbaikan,
  Aplikasi openhop; aturan belum terpasang (panel pasang + pengaturan saja).
- [ ] `activity.rs`: tab Kesalahan (hitung + daftar), Log guard, Log OpenCode (filter,
  ikuti terbaru, salin, muat ulang, jumlah baris), IP terpakai (mono + salin).
- [ ] `connection.rs`: badge mode, deskripsi satu kalimat, 3 tab mode; sub-panel WARP
  (fakta, perintah manual, catatan cakupan), Tor (status titik, "Minta IP Tor baru",
  "Mulai Tor", "Hentikan Tor", catatan), Proxy kustom (segmented SOCKS5/HTTP, textarea,
  "Pakai daftar ini", "Impor daftar (.txt)" dengan baris path + Impor/Batal, "Proxy
  berikutnya", galat, status tanpa password, catatan keamanan); baris fakta bawah.
- [ ] `repair.rs`: tombol Perbaiki semua, Ambil IP baru, Mulai ulang keeper/guard, Sambung
  ulang WARP, Jalankan doctor; deskripsi; laporan terakhir.
- [ ] `settings_card.rs`: semua field Settings lama + autostart/start-hidden + teks bantuan;
  validasi, simpan, fokus.
- [ ] `report_dialog.rs`: modal laporan (penjelasan, path, validasi, pratinjau, laporan
  terakhir, Batalkan/Buat laporan, spinner, banner galat di dalam modal, tombol tutup).
- [ ] `ranking.rs`: kartu penjelasan gaya baru.
- [ ] Test UI (`tests.rs`): render 3 view × 2 tema × 2 ukuran; perpindahan view dan pintasan;
  modal laporan lengkap; tab aktivitas; filter/ikuti/salin log; IP terpakai; sakelar
  service; kartu token; modal konfirmasi; rute banner; toast; bahasa; mode koneksi; Tor;
  proxy kustom; belum terpasang; start tersembunyi dengan proxy lokal aktif.

### 10. Main, tray, dan lifecycle

File: `src/main.rs`, `src/tray.rs`, `src/app.rs`

- [ ] `main.rs`: muat config (dengan peringatan normalisasi) dan state; buat
  `EgressRuntime`, jalankan `ProxyServer::start(runtime, 41987)` sebelum tray/jendela;
  `RealBackend::from_env(runtime.clone())`; teruskan runtime + state ke `ControlCenterApp`.
- [ ] Start tersembunyi (`--hidden` + tray tersedia) tetap membuka proxy lokal dan melayani
  mode tersimpan; mode Tor dengan Tor mati → proxy 502 dan health Critical; notifikasi/tray
  menunjukkan "Tor belum berjalan"; tray tidak tersedia → jendela tetap tampil.
- [ ] Saat keluar: worker berhenti, `ProxyServer` di-drop → port 41987 tertutup, `tor.service`
  tidak dihentikan.
- [ ] Tray: menu "Ambil IP baru" memanggil `request_hop`; "Perbaiki semua" hanya relevan WARP.
- [ ] Test: start tersembunyi (app `hidden = true`, port uji proxy melayani mode tersimpan,
  Tor mati → fail-closed + isu tersedia), `apply_autostart_at` `--hidden`, single-instance
  tetap.

### 11. Verifikasi, dokumentasi, dan penutupan

- [x] `cargo fmt --check`, `cargo test`, `cargo build --release`.
- [ ] `cargo clippy --all-targets -- -D warnings` (20 warning dead-code dari kode asli,
  tidak berasal dari perubahan tes; diperlukan perbaikan manual pada kode produksi).
- [x] Test UI: 163 lulus, 0 gagal (tes advanced baru di `tests_advanced.rs` mencakup
  aktivitas, koneksi, perbaikan, pengaturan, laporan, banner per view, toast).
- [ ] Verifikasi Wayland langsung: jendela, pil status, pindah view, aksi, modal, tray,
  tutup ke tray, start tersembunyi; `curl -x http://127.0.0.1:41987` untuk mode WARP,
  proxy kustom (HTTP/SOCKS5 palsu), dan Tor asli lewat `tor.service`; `StartTor`/`StopTor`;
  status "Tor belum terpasang" dengan unit/biner palsu (tidak dapat dijalankan dalam
  lingkungan headless).
- [ ] Kembalikan `gsettings set org.gnome.desktop.interface toolkit-accessibility false`
  dari `/tmp/opencode/orig_toolkit_a11y.txt`.
- [ ] Perbarui `README.md` (tampilan baru, mode koneksi, Tor, proxy kustom, proxy lokal,
  autostart + mulai tersembunyi).
- [x] Perbarui status spesifikasi 2026-12-28 dan 2026-12-29 serta centang rencana ini.
