# openhop Control Center — UI gaya Windows di egui

Tanggal: 2026-12-29
Status: Disetujui pengguna (2026-12-29); selesai diimplementasi dan diverifikasi (2026-12-29)
Mengubah: `docs/superpowers/specs/2026-12-28-openhop-control-center-rs-design.md` bagian 9 (tampilan), 10 (interaksi), dan sebagian backend (token, sakelar service, proxy lokal, Tor, proxy kustom) bila disetujui.

## 1. Latar belakang

Pengguna menilai UI sidebar 7 tab terlalu kaku dan sulit dipahami. Pengguna meminta UI yang persis seperti aplikasi openhop di Windows. Pengguna juga meminta fitur Tor dan proxy kustom dibuat. Sumber acuan:

- `/home/areybra/AREYBRA/ohp/src/ui/index.html` (HTML/CSS/JS Windows)
- `/home/areybra/AREYBRA/ohp/assets/ui-preview.png` (pratinjau)
- `/home/areybra/AREYBRA/ohp/src/proxy_chain.py` dan `src/tor_manager.py` (perilaku Tor dan proxy kustom)

Pengguna memilih pendekatan 1: tiru tampilan Windows di dalam egui. Backend, worker, perintah, tray, dan perilaku aman tetap dipakai.

## 2. Tujuan

- Tata letak mengikuti Windows: bilah atas, tiga tampilan (SIMPLE, ADVANCED, RANKING), kartu status besar, kartu pemakaian token, tombol aksi besar, baris sakelar, teks bantuan di hover, dan footer.
- Palet gelap mengikuti Windows: aksen amber, permukaan gelap, dan warna status hijau/oranye/merah/biru.
- Semua fitur Linux yang ada tetap tersedia: status, IP, hop, doctor, koneksi, log, perbaikan, laporan, pengaturan, ranking.
- Tiga jenis koneksi: Cloudflare WARP, Tor, dan proxy kustom (SOCKS5/HTTP, satu atau banyak proxy).
- Proxy lokal `127.0.0.1:41987` milik aplikasi menjadi jalur OpenCode untuk ketiga mode. Skrip Linux openhop (`zen-lane.sh`, `zen-guard.sh`) sudah mendeteksi port ini.
- Satu pintu untuk semua mode: wrapper `opencode` (`zen-lane.sh`) dan tombol "Buka OpenCode" selalu lewat proxy lokal `127.0.0.1:41987`; mode yang dipilih di UI menentukan upstream. Wrapper `opencode-tor` (`tor-lane.sh` → `127.0.0.1:9152`) tidak dipakai untuk berpindah mode.
- Mode terakhir (WARP, Tor, atau proxy kustom) langsung aktif saat login tanpa membuka jendela: autostart + mulai tersembunyi menjalankan aplikasi di tray, membuka proxy `127.0.0.1:41987`, lalu memakai mode tersimpan.
- Teks jelas dan konsisten dalam bahasa Indonesia dan Inggris.

## 3. Non-goals

- Tidak membuat clean endpoint (Unblock WARP), mode VPN, patching OpenCode Desktop, voice typing, auto-update, ranking online, unduh Tor otomatis, dan pindah otomatis WARP→Tor.
- Tidak mengubah skrip atau service openhop yang sudah terpasang (`zen-lane.sh`, `tor-lane.sh`, `zen-guard.sh`, wrapper `opencode`/`opencode-tor`) maupun konfigurasi `tor.service`. Aplikasi hanya memakai perintah publik yang ada (`warp-cli`, `systemctl`, doctor, hop) dan port yang sudah dideteksi skrip openhop (`41987`).
- Tidak menyalakan Tor otomatis saat aplikasi dibuka; Tor hanya menyala lewat tombol "Mulai Tor" atau karena `tor.service` sudah aktif (misalnya saat boot).
- Tidak mengganti egui dengan webview.
- Tidak mengubah aturan aman: aksi berisiko tetap memakai modal konfirmasi, akses root tetap lewat pkexec.

## 4. Bentuk jendela

- Dekorasi jendela tetap milik GNOME. Bilah atas di dalam aplikasi meniru Windows tanpa tombol min/maks/tutup. Alasan: geser dan ubah ukuran jendela di Wayland tetap andal.
- Ukuran jendela tetap 1120x740, minimum 900x620. Kolom konten maksimum 1040 px dan berada di tengah.
- Font tetap Inter (Regular, Medium, SemiBold) dan JetBrains Mono. Tidak ada font display Bahnschrift.
- Ikon digambar modul baru `src/ui/icons.rs` dengan painter egui (garis 24-grid). Set ikon: monitor, terminal, rotate, hop, power, wrench, flag, trophy, check, alert, stop, x, info, arrow, copy, trash, shield, zap, plug, lock, layers, globe, folder, shuffle. Tidak ada font ikon.

## 5. Palet dan token

Token gelap diambil dari CSS Windows:

| Token | Nilai |
|---|---|
| bg | `#151619` |
| bg_deep | `#101113` |
| surface | `#1d1f23` |
| surface_2 | `#24262b` |
| surface_3 | `#2c2f35` |
| border / border_strong / border_hard | `#2b2c2f` / `#36363a` / `#47474a` |
| text / muted / dim | `#ecebe4` / `#a8a59b` / `#7a776f` |
| amber / amber_hi / amber_text | `#f2b318` / `#ffc535` / `#f7cc5c` |
| ink / paper | `#1f2125` / `#efede6` |
| ok / ok_text | `#3fb97a` / `#8edcb1` |
| warn / warn_text | `#f07d3a` / `#ffb185` |
| bad / bad_text | `#e5534b` / `#ffa29b` |
| info / info_text | `#6fa8d6` / `#b4d4ef` |

Token terang adalah adaptasi dari palet yang sama: kertas `#f4f2ec`, permukaan `#ffffff`/`#efede6`, teks `#1f2125`, muted `#5c5a54`, aksen amber tetap `#f2b318` dengan teks `ink`, dan teks status versi gelap. Semua pasangan teks wajib lulus kontras minimal 4.5:1 di tes token, sama seperti sekarang.

Bentuk: radius 4 px untuk kartu dan 3 px untuk tombol. Kartu memakai garis 1 px, latar `surface` dengan gradien vertikal tipis. Tombol utama memakai gradien amber dengan teks `ink`. Tombol bahaya memakai `bad` dengan teks putih. Sakelar aktif berwarna hijau, nonaktif abu-abu.

## 6. Kerangka layar

- **Bilah atas** (tinggi 64 px, latar gradien gelap):
  - Kiri: logo openhop (kotak amber dengan sudut terpotong dan tanda tinta), wordmark "openhop", chip versi `v0.1.0`.
  - Kanan: pil status (titik + teks), tombol "Laporkan masalah" (ikon flag, gaya amber garis), sakelar tampilan `SIMPLE | ADVANCED | RANKING`, tombol ikon refresh.
  - Teks pil status mengikuti mode dan `Health`:
    - WARP sehat: "Terlindungi · WARP (hanya OpenCode)" atau "Terlindungi · WARP (seluruh PC)".
    - Tor sehat: "Terlindungi · Tor".
    - Proxy kustom sehat: "Terlindungi · Proxy kustom (host:port)".
    - Tidak sehat: "Perlu perhatian" atau "Bermasalah". Belum ada data: "Memeriksa…".
  - Warna pil mengikuti `Health`. Semua tombol punya tooltip jelas.
- **Footer** (tinggi 30 px): kiri ikon info + "Arahkan kursor ke elemen untuk melihat fungsinya."; kanan "openhop.cfd · berdasarkan karya asli Avatar (ShadowySphinx)".
- **Isi**: view aktif digulir di bawah bilah atas. Banner kuning (kegagalan/batal), strip operasi berjalan, toast, dan modal konfirmasi tetap seperti sekarang.
- `Tab` diganti `View { Simple, Advanced, Ranking }`. Pintasan: Ctrl+1 Simple, Ctrl+2 Advanced, Ctrl+3 Ranking, Ctrl+R/F5 refresh, Ctrl+, buka Advanced lalu fokus ke kolom pengaturan bila mungkin (atau cukup pindah ke Advanced). Ctrl+F fokus filter log saat tab log aktif.

## 7. Tampilan SIMPLE

1. **Kartu status** (`.health` Windows): pita warna 6 px di kiri; stempel 64 px berisi ikon centang/seru/stop/spinner; kicker "STATUS OPENCODE"; judul besar:
   - sehat: "Semua berjalan"
   - perhatian: "Perlu perhatian"
   - bermasalah: "Ada yang perlu diperbaiki"
   - memuat: "Memeriksa pengaturan…"

   Subjudul satu kalimat. Bila sehat di mode WARP: "Keeper, guard, WARP, dan egress lulus semua pemeriksaan." Bila sehat di mode Tor: "OpenCode memakai Tor lewat proxy lokal 127.0.0.1:41987." Bila sehat di mode proxy kustom: "OpenCode memakai {label} lewat proxy lokal 127.0.0.1:41987." Bila tidak sehat: alasan teratas. Tombol **"Perbaiki semua"** (amber solid) hanya tampil di mode WARP saat status bukan sehat dan openhop terpasang. Saat doctor berjalan: track progres.
   - Daftar masalah: tiap `HealthIssue` dari `model::health_issues(snap, lang)` menjadi baris dengan label "PERINGATAN"/"GAGAL", judul, dan detail (detail kosong tidak dirender). Lihat bagian 11 untuk aturan per mode.
   - "Detail teknis" (buka/tutup): daftar semua pemeriksaan doctor, waktu cek, error doctor. Tetap tersedia di semua mode.
   - Baris fakta 4 kolom: Connection (WARP / Tor / Proxy kustom), IP Anda (mono, tombol salin; di Tor/pose kustom dari probe egress lewat proxy lokal, "—" bila gagal), IP baru berhasil (`hops` guard di mode WARP; penghitung rotasi Tor/proxy kustom di mode lain), Karya Anda (`chat · proyek` dari token stats; "—" bila tidak tersedia).
2. **Kartu pemakaian token** (disembunyikan bila data tidak tersedia): pita amber 6 px; kicker "PEMAKAIAN TOKEN"; subjudul "Semua chat OpenCode di PC ini, termasuk chat bantuan yang dijalankan sendiri."; meta kanan "Reasoning X · Est. biaya $Y"; fakta: Total token (besar), Input / output, Cache baca / tulis, Chat / proyek.
3. **Aksi** (kartu besar, 3 kolom di layar lebar, 1 kolom di layar sempit < 960 px):
   - "Buka OpenCode" (utama, amber) — sub "Membuka terminal dengan openhop".
   - "Ambil IP baru" — perilaku mengikuti mode aktif:
     - WARP: perintah hop yang sekarang. Sub "Sekitar 12 dtk · chat tetap aman".
     - Tor: minta sirkuit Tor baru (kredensial SOCKS baru + tutup tunnel aktif). Sub "Sirkuit Tor baru · chat tetap aman".
     - Proxy kustom: pilih proxy berikutnya di daftar. Sub "Proxy berikutnya di daftar".
   - "Perbaiki semua" — hanya tampil di mode WARP saat status bukan sehat; sub "Memeriksa lalu memperbaiki yang gagal".
4. **Kartu Perlindungan**: judul "PERLINDUNGAN". Dua baris sakelar:
   - "Perlindungan latar" + tag status, sub "Menjaga OpenCode tetap tersambung walau jendela ini ditutup." Sakelar mengikuti service keeper.
   - "Rotasi otomatis saat limit" + tag status, sub "Mengambil IP baru sendiri saat batas gratis tercapai." Sakelar mengikuti service guard. Di mode Tor/proxy kustom, baris ini menampilkan catatan tambahan "Hanya untuk WARP. Di mode ini pakai Ambil IP baru."
   - Sakelar aktif → perintah `start`; sakelar nonaktif → modal konfirmasi lalu `stop`. Hanya start/stop, tidak enable/disable.
5. **Tautan bawah**: "Itu yang utama. Tampilkan jenis koneksi, log, dan alat perbaikan →" pindah ke Advanced.
6. **Bila openhop belum terpasang** (`snapshot.installed == false`): seluruh isi Simple diganti panel "openhop belum terpasang" yang sekarang (judul, penjelasan, blok perintah pasang dengan tombol salin, tombol "Periksa lagi"). Butir 1–5 tidak dirender. Pil status tetap tampil di bilah atas.

## 8. Tampilan ADVANCED

Satu kolom kartu berurutan:

0. **Bila openhop belum terpasang**: panel "openhop belum terpasang" tampil paling atas, lalu hanya kartu "Aplikasi openhop" (pengaturan) di bawahnya. Kartu Perlindungan, Aktivitas, Jenis koneksi, dan Alat perbaikan disembunyikan. Pengaturan tetap dapat diubah tanpa openhop.
1. **Perlindungan**: dua sakelar yang sama dengan Simple, termasuk catatan mode non-WARP.
2. **Aktivitas**: kartu dengan tab dalam: "Kesalahan" (jumlah), "Log guard", "Log OpenCode", "IP terpakai".
   - Kesalahan: daftar baris error dari kedua log.
   - Log guard / Log OpenCode: penampil log dengan filter, ikuti terbaru, salin, muat ulang, jumlah baris (fitur Logs sekarang).
   - IP terpakai: jumlah dan daftar alamat dari `blacklist` state guard, mono, dengan tombol salin.
3. **Jenis koneksi**: kartu dengan judul, badge mode aktif, dan deskripsi satu kalimat. Tiga tab mode: **Cloudflare WARP**, **Tor**, **Proxy kustom** (ikon zap, layers, globe). Tab aktif disimpan di config. Klik tab lain langsung mengganti mode tanpa konfirmasi; tunnel yang sedang terbuka ditutup.
   - **Satu pintu, mode di UI**: selama Control Center berjalan (termasuk saat jendela ditutup ke tray), server proxy lokal di `127.0.0.1:41987` aktif. Wrapper `opencode` (`zen-lane.sh`) sudah memeriksa port 41987 dan memakai proxy itu bila terbuka; tombol "Buka OpenCode" memakai wrapper yang sama. Pengguna cukup memilih tab mode: WARP meneruskan ke `127.0.0.1:40000`, Tor ke SOCKS5 `127.0.0.1:9050` (`tor.service`), proxy kustom ke proxy terpilih. `opencode-tor` tidak diperlukan lagi dan tidak ditawarkan UI. Bila aplikasi keluar (Keluar di tray), 41987 tertutup dan `opencode` kembali ke WARP `127.0.0.1:40000`. Sesi OpenCode yang dibuka saat aplikasi berjalan ikut pindah mode karena tunnel lama ditutup dan koneksi baru memakai upstream baru; sesi yang dibuka sebelum aplikasi berjalan perlu dibuka ulang.
   - **Sub-panel WARP**: fakta (mode WARP, status tunnel, protokol, egress IP + salin), blok perintah manual ubah mode WARP dengan tombol salin (fitur Connection sekarang), dan catatan cakupan "hanya OpenCode"/"seluruh PC".
   - **Sub-panel Tor**:
     - Baris status: titik status (hijau bila SOCKS Tor menjawab, abu-abu bila tidak, oranye bila `tor.service` belum terpasang) + teks "Tor berjalan di 127.0.0.1:9050 (tor.service)" atau "Tor tidak berjalan (port 9050 tertutup)" atau "Tor belum terpasang", plus status "Menyambung ke jaringan Tor…" saat `StartTor` sudah berhasil tetapi SOCKS 9050 belum menjawab.
     - Tombol **"Minta IP Tor baru"**: aktif bila Tor berjalan. Memutar kredensial SOCKS dan menutup tunnel aktif. Bila Tor tidak berjalan, tombol nonaktif dengan tooltip "Mulai Tor dulu".
     - Tombol **"Mulai Tor"** (nonaktif bila Tor sudah berjalan atau `tor.service` belum terpasang): `systemctl start tor` lewat pkexec. Tooltip saat tidak terpasang: "Tor belum terpasang. Pasang paket tor (sudo apt install tor).".
     - Tombol **"Hentikan Tor"**: `systemctl stop tor` lewat pkexec dengan modal konfirmasi. Nonaktif bila Tor tidak berjalan.
     - Catatan: "Tor hanya dipakai selama aplikasi ini berjalan. Jika aplikasi ditutup, OpenCode memakai WARP kembali. Layanan tor.service tetap berjalan di latar sampai Anda menekan Hentikan Tor."
   - **Sub-panel Proxy kustom**:
     - Pilihan tipe: `SOCKS5` atau `HTTP` (segmented kontrol).
     - Area teks multi-baris untuk daftar proxy, satu per baris. Format yang diterima: `host:port`, `host:port:user:password`, `user:password@host:port`, `user:password:host:port`, `socks5://...`, `http://...`, `[ipv6]:port`, atau port saja (`127.0.0.1:port`). Pemisah baris, koma, titik koma, atau spasi. Maksimum 5000 entri.
     - Baris tombol: **"Pakai daftar ini"** (utama; simpan, aktifkan mode kustom, mulai dari indeks 0), **"Impor daftar (.txt)"** (buka baris impor berisi kolom path, default `~/Downloads/proxies.txt`, tombol "Impor" dan "Batal"; file dibaca maksimum 2 MB), **"Proxy berikutnya"** (aktif bila mode kustom dan daftar > 1).
     - Galat validasi tampil di bawah area teks: "Tidak ada proxy yang valid…" atau "File tidak dapat dibaca…" atau "Tidak ada proxy yang valid di file itu…". Bila gagal, mode dan daftar lama tidak berubah.
     - Baris status: "N proxy dalam daftar · memakai host:port (#i/N)" atau "Daftar kosong". Password tidak pernah ditampilkan di baris status.
     - Tombol "Pakai daftar ini" memvalidasi, menyimpan config, lalu mengganti mode ke kustom dalam satu langkah (sama seperti Windows).
     - Daftar impor: baris yang tidak valid dibuang; bila ada minimal satu entri valid, daftar diisi, disimpan, dan mode kustom langsung aktif.
     - Catatan keamanan: "Daftar disimpan di config.toml dengan izin 0600. Password proxy tidak ditulis ke log atau laporan."
   - Baris fakta di bawah sub-panel: mode aktif, jalur OpenCode (`127.0.0.1:41987`), egress IP + salin, dan jumlah rotasi mode Tor/kustom. Di mode WARP, fakta lama tetap tampil (mode, tunnel, protokol, egress IP).
4. **Alat perbaikan**: tombol "Perbaiki semua", "Ambil IP baru", "Mulai ulang keeper", "Mulai ulang guard", "Sambung ulang WARP", "Jalankan doctor"; tiap tombol berdeskripsi singkat; aksi berisiko memakai modal konfirmasi. Tombol "Ambil IP baru" mengikuti mode aktif. Kartu juga menampilkan "Laporan terakhir" bila ada.
5. **Aplikasi openhop** (kartu pengaturan): semua field Settings sekarang (wrapper OpenCode, direktori kerja, terminal, interval, tema, bahasa, animasi, notifikasi, mulai tersembunyi, autostart) dengan validasi dan tombol "Simpan".
   - **Mulai otomatis saat login** (autostart) dan **Mulai tersembunyi ke tray**: bila keduanya aktif, saat login aplikasi dijalankan tanpa jendela (tray saja), proxy `127.0.0.1:41987` langsung dibuka, dan mode tersimpan (Tor/kustom/WARP) langsung berlaku. Jendela hanya muncul bila pengguna mengklik tray atau menjalankan aplikasi lagi (single-instance memunculkan jendela yang sama). Bila tray tidak tersedia, jendela tetap ditampilkan (aturan `--hidden` lama).
   - Teks bantuan di bawah sakelar: "Aktifkan keduanya agar mode terakhir langsung jalan setelah login tanpa membuka jendela."

## 9. Tampilan RANKING

Tetap seperti layar Ranking sekarang: kartu penjelasan bahwa openhop Linux tidak mendukung ranking online, dalam gaya kartu baru.

## 10. Modal laporan

Tombol "Laporkan masalah" di bilah atas membuka modal "Laporkan masalah". Tombol dinonaktifkan dengan tooltip "openhop belum terpasang" saat `snapshot.installed == false` (sama seperti aturan lama yang memblokir layar Report). Isinya sama dengan layar Report sekarang: penjelasan isi laporan, peringatan IP, kolom path (default `~/openhop-report-YYYYMMDD-HHMMSS.zip`), pratinjau, "Laporan terakhir", tombol "Batalkan" dan "Buat laporan". Validasi path tetap di modal (galat di bawah kolom). Laporan menambah info mode aktif, status proxy lokal, status Tor, dan jumlah proxy kustom dengan label `host:port` aktif; password proxy tidak pernah masuk laporan.

- **Saat "Buat laporan" ditekan**: path valid → `app.report_open` tetap `true`, `app.report.error = None`, `app.submit(Operation::BuildReport, Some(path))`. Selama `BuildReport` aktif: tombol "Buat laporan" nonaktif dan menampilkan spinner; kolom path dan tombol "Batalkan" nonaktif; tombol tutup (X) dan Esc tetap menutup modal.
- **Saat berhasil**: `app.report_open = false` (modal tertutup sendiri), `last_report` dan `input` diperbarui, toast `toast.report_success` muncul. Perilaku ini sama dengan handler `BuildReport` sekarang, ditambah penutupan modal.
- **Saat gagal/dibatalkan/timeout**: `report_open` tetap `true`; banner galat `banner.report_failed` dirender **di dalam modal**, di atas baris tombol. Banner yang sama tetap disimpan di `app.banners` dengan rute Advanced, sehingga tetap terlihat di kartu Aktivitas setelah modal ditutup. Detail output tetap dapat disalin dari banner.
- **Saat "Batalkan", Esc, atau klik backdrop**: modal tertutup. Bila `BuildReport` masih berjalan, operasi tidak dibatalkan; progres dan hasilnya terlihat lewat strip operasi dan banner di Advanced, dan toast saat berhasil. `report_open = false`; fokus keyboard kembali ke tombol "Laporkan masalah".

## 11. Perubahan state dan modul

- `Tab` → `View { Simple, Advanced, Ranking }`; field `ControlCenterApp.active_tab` → `view`.
- `Tab::for_op` → `pub fn views_for_op(op: Operation) -> &'static [View]`, dan `Banner.tabs: &'static [View]`, strip operasi memakai fungsi yang sama:
  - Simple + Advanced: `Refresh`, `RunDoctor`, `Hop`, `RepairAll`, `RestartKeeper`, `RestartGuard`, `ReconnectWarp`, `StartKeeper`, `StopKeeper`, `StartGuard`, `StopGuard`, `StartTor`, `StopTor`.
  - Hanya Advanced: `RefreshLogs`, `BuildReport`.
  - Ranking tidak pernah menampilkan banner atau strip operasi (halaman statis). Toast tetap global.
- State baru: `report_open: bool` (default `false`); state tab aktivitas (`ActivityTab { Errors, Guard, Opencode, UsedIps }`, filter, ikuti terbaru); state form proxy kustom (`custom_input: String`, `custom_type: ProxyKind`, `custom_error: Option<String>`, `custom_import_open: bool`, `custom_import_path: String`).
- Modul UI baru/dirombak: `src/ui/mod.rs` (kerangka, bilah atas, footer, modal), `simple.rs`, `advanced.rs`, `activity.rs`, `connection.rs`, `repair.rs`, `settings_card.rs`, `report_dialog.rs`, `ranking.rs`, `icons.rs`, `theme.rs`, `widgets.rs`.
- Komponen baru di `widgets.rs`: `chamfer_card`, `action_card`, `status_pill`, `stamp`, `switch`, `fact`, `section_label`, `segmented_tabs`, `icon_button`.
- Health issue: `DoctorCheck` tidak diubah. Fungsi `model::health_issues(snap: &Snapshot, lang: Language) -> Vec<HealthIssue>` dengan `HealthIssue { severity: IssueSeverity (Warn|Fail), title: String, detail: String }` dan tes:
  - Mode WARP, `snap.doctor` ada: hanya pemeriksaan doctor berlevel `Warn`/`Fail` yang masuk daftar, urut sesuai doctor. Tiap teks dipecah pada `" — "` (spasi, em dash, spasi) pertama menjadi `title` (sebelum) dan `detail` (sesudah). Tanpa pemisah: `title` = seluruh teks, `detail` = kosong. `Fail` → `Fail`, `Warn` → `Warn`.
  - Mode WARP, `snap.doctor` tidak ada: daftar dibangun dari aturan lokal berbahasa `lang`: galat state guard (Warn), service keeper/guard tidak aktif (Fail), WARP tidak tersambung (Fail), tanpa egress (Fail), hop gagal atau backoff (Warn). Urutan tetap. Detail berisi nilai pendukung.
  - Mode Tor/Proxy kustom: daftar dibangun dari status `snap.egress`, bukan dari doctor:
    - Server proxy lokal tidak mendengarkan di 127.0.0.1:41987 → Fail, detail pesan galat bind.
    - Mode Tor dan Tor tidak berjalan → Fail, detail "Port 9050 (tor.service) tidak menjawab." (bila belum terpasang, "Pasang paket tor (sudo apt install tor).")
    - Mode proxy kustom dan daftar kosong/tidak valid → Fail, detail "Buka Advanced → Jenis koneksi → Proxy kustom.".
  - `Snapshot::health` mode Tor/kustom: Critical bila ada isu Fail di atas; Healthy bila tidak ada. Pemeriksaan WARP/doctor tidak memengaruhi health di luar mode WARP. Mode WARP memakai aturan lama.

## 12. Perubahan backend

- **Doctor**: parser dan struct `DoctorCheck` tidak berubah; pemecahan judul/detail dilakukan `model::health_issues` (lihat bagian 11).
- **Token stats**: struct `TokenStats` di `model.rs`, field `tokens` di `Snapshot`. Sumber: SQLite read-only `session_v2` di `$XDG_DATA_HOME/opencode/opencode.db` atau `~/.local/share/opencode/opencode.db` (query sama dengan Windows: jumlah sesi, proyek, input, output, cache read/write, reasoning, biaya, waktu update). Cache 60 detik. Error atau file tidak ada → `available = false`, kartu disembunyikan. Dependency baru: `rusqlite` fitur `bundled`. `Backend` mendapat method `token_stats`; `FakeBackend` dapat nilai uji.
- **Sakelar service**: `Operation` dan `CommandKind` baru: `StartKeeper`, `StopKeeper`, `StartGuard`, `StopGuard`.
  - Keeper: `/usr/bin/systemctl start|stop opencode-unlimited-keeper.service` lewat pkexec (pola sama dengan RestartKeeper).
  - Guard: `/usr/bin/systemctl --user start|stop opencode-unlimited-guard.service` dengan env pengguna.
  - Timeout 20 dtk. Perintah manual tersedia untuk banner kegagalan. Setelah selesai, worker memuat ulang snapshot seperti operasi pengubah state lain.
  - `stop` wajib konfirmasi; `start` langsung jalan.
- **Mode koneksi dan config**:
  - Enum `EgressMode { Warp, Tor, Custom }` (serde lowercase) di `model.rs`; field `Snapshot.egress: EgressStatus`.
  - Config baru di `config.toml`: `connection_mode` (default `warp`), `custom_proxy_type` (`socks5`/`http`, default `socks5`), `custom_proxies: String` (default kosong), `custom_proxy_index: usize` (default 0). Validasi memaksa tipe ke `socks5`/`http`. Bila `connection_mode = custom` tetapi tidak ada entri valid, nilai dinormalkan ke `warp` saat muat dan UI menampilkan banner peringatan.
  - File config ditulis dengan izin `0600` karena dapat memuat password proxy.
  - State rotasi Tor/kustom disimpan di `$XDG_CONFIG_HOME/openhop-control-center/state.toml` (`egress_hops: u64`, izin `0600`).
  - Konstanta: port proxy lokal `41987`, port WARP `40000`, port Tor `9050`.
- **Parser proxy kustom** (`src/egress.rs`, tanpa dependency baru):
  - `ProxyEntry { host, port, user, password, scheme }`; `parse_proxy_entries(raw) -> Vec<ProxyEntry>` dan `has_valid_proxy(raw)`; aturan format dan batas 5000 entri mengikuti `_parse_proxy_item` Windows.
  - `ProxyEntry::label()` menghasilkan `host:port` (IPv6 dalam kurung siku) tanpa kredensial.
  - `parse_proxy_list(raw)` → daftar label. `normalize_type`.
- **Server proxy lokal** (`src/proxy.rs`, pustaka standar, thread):
  - Mendengarkan `127.0.0.1:41987` (port dapat diatur untuk tes; `0` = port acak). Bind dilakukan saat aplikasi mulai. Bila bind gagal, aplikasi tetap jalan dengan `proxy_listening = false` dan pesan galat; OpenCode lalu memakai WARP lewat `zen-lane.sh` (port 41987 tertutup → fallback ke 40000).
  - Mendukung `CONNECT host:port` dan permintaan HTTP biasa (`GET http://host/path`). Menolak metode/permintaan tidak valid dengan `400`/`405`.
  - Upstream per mode:
    - WARP: teruskan ke HTTP proxy `127.0.0.1:40000` (CONNECT diteruskan; HTTP biasa dalam bentuk absolut).
    - Tor: SOCKS5 ke `127.0.0.1:9050` (`tor@default` / `tor.service`) dengan username/password acak per epoch (RFC 1929). `tor.service` bawaan mengaktifkan `IsolateSOCKSAuth`, sehingga kredensial baru memaksa sirkuit baru (sudah diverifikasi: port 9050 menjawab metode auth `0x02`).
    - Proxy kustom SOCKS5: SOCKS5 ke entri aktif (user/password bila ada; target domain dikirim sebagai domain agar DNS di proxy).
    - Proxy kustom HTTP: `CONNECT` ke proxy aktif dengan `Proxy-Authorization: Basic` bila ada kredensial.
  - **Fail-closed**: bila upstream mode aktif gagal (Tor mati, proxy kustom tidak bisa dihubungi), proxy membalas `502 Bad Gateway` atau menutup koneksi; tidak pernah jatuh diam-diam ke WARP atau koneksi langsung. Mode Tor/kustom yang tidak siap menghasilkan OpenCode gagal tersambung, bukan bocor.
  - Setelah tunnel siap: balas `HTTP/1.1 200 Connection established`, lalu salin byte dua arah sampai salah satu sisi menutup.
  - Registry tunnel aktif: saat mode berganti atau "Ambil IP baru"/"Proxy berikutnya"/rotasi Tor, semua soket klien dan upstream di-shutdown lalu registry dibersihkan. Koneksi baru langsung memakai upstream baru.
  - Status yang dibagikan ke UI/worker (`Arc<EgressRuntime>` berisi `RwLock`): mode, entri/indeks kustom, kredensial Tor saat ini, jumlah koneksi aktif, galat upstream terakhir, status bind. Saat server di-drop (aplikasi keluar), listener dan semua tunnel ditutup.
- **Status egress di snapshot** (`EgressStatus`):
  - `mode: EgressMode`, `proxy_listening: bool`, `proxy_error: Option<String>`.
  - `tor: TorStatus { Running { host, port }, NotRunning, NotInstalled }`; deteksi dengan TCP connect + sapaan SOCKS5 (`05 01 00` → `05 00`) ke `127.0.0.1:9050` dengan timeout 300 ms. `NotInstalled` bila unit `tor.service` tidak ada (`systemctl cat tor.service` gagal) dan tidak ada `/usr/bin/tor`, `/usr/sbin/tor`, atau `/usr/local/bin/tor`. Layanan `tor.service` di Ubuntu/Debian adalah master multi-instance; `systemctl start|stop tor` sudah mencakup instance `tor@default`.
  - `custom: CustomStatus { count: usize, index: usize, label: Option<String>, valid: bool }`.
  - `egress_ip: Option<String>`: di mode Tor/kustom, worker melakukan probe `GET http://api.ipify.org` lewat proxy lokal maksimum sekali per 15 dtk (timeout 5 dtk) dan menyimpan hasil terakhir; gagal → `None`. Di mode WARP, egress IP tetap dari doctor.
- **Perintah dan aksi**:
  - `CommandKind::StartTor`, `CommandKind::StopTor`: `/usr/bin/systemctl start|stop tor` lewat pkexec, butuh root, perintah manual tersedia. `Operation::StartTor`, `Operation::StopTor`; Stop wajib konfirmasi. `StartTor` timeout 60 dtk dan menunggu SOCKS `127.0.0.1:9050` menjawab (polling 500 ms); bila tidak menjawab sampai batas waktu → gagal + banner. `StopTor` timeout 20 dtk. Setelah selesai worker memuat ulang snapshot. Hanya tersedia bila unit `tor.service` ada; bila tidak, tombol nonaktif.
  - Aksi dalam aplikasi (tanpa worker, langsung di `ControlCenterApp`):
    - `set_egress_mode(mode)`: validasi (kustom butuh minimal satu entri valid), simpan config, reset indeks ke 0 saat masuk mode kustom, perbarui `EgressRuntime`, tutup tunnel, kosongkan galat upstream, simpan state, toast. Gagal simpan config → banner galat. Tidak memulai Tor otomatis; mode Tor dengan Tor mati membuat health Critical dan isu "Tor belum berjalan".
    - `save_custom_proxy(type, input)`: parse entri; bila kosong → `custom_error`, tidak mengubah apa pun. Bila valid → simpan daftar dan tipe, mode = kustom, indeks = 0, tutup tunnel, toast "Proxy disimpan. Periksa chat OpenCode.".
    - `import_custom_proxy(path)`: baca file maksimum 2 MB (UTF-8 lossy), ganti koma/titik koma jadi baris, ambil entri valid maksimum 5000; kosong → `custom_error`; selain itu isi `custom_input`, simpan dan aktifkan mode kustom, toast "N proxy diimpor. OpenCode sekarang memakai daftar ini.".
    - `request_hop()`: mode WARP → `submit(Operation::Hop)` (perilaku sekarang). Mode Tor → bila Tor tidak berjalan, banner "Tor belum berjalan. Mulai Tor dulu."; bila berjalan, putar kredensial Tor (username acak 16 hex), tutup tunnel, tambah `egress_hops`, toast "Sirkuit Tor baru diminta. Kirim ulang pesan yang terhenti.". Mode kustom → bila daftar kosong, banner; bila hanya satu entri, toast "Hanya ada satu proxy (label). Tambahkan lebih banyak untuk berganti."; bila lebih dari satu, indeks = (indeks + 1) % jumlah, simpan config, perbarui runtime, tutup tunnel, tambah `egress_hops`, toast "Beralih ke proxy #i/N: label".
    - Tombol "Ambil IP baru" di Simple, Advanced, tray, dan `request_hop` memakai jalur yang sama. `Operation::Hop` hanya untuk WARP.
  - `Snapshot.doctor` dan pemeriksaan doctor tetap jalan di semua mode untuk tampilan "Detail teknis"; health di luar WARP tidak memakai hasil doctor.
  - `report_data`/`system_txt`: tambah `egress_mode`, `proxy_listening`, `tor_status`, `custom_proxy_count`, `custom_proxy_active` (label tanpa kredensial). Tidak ada password.
- **Main dan lifecycle**: `main.rs` memuat config, membuat `EgressRuntime` dan `ProxyServer::start`, lalu meneruskannya ke `ControlCenterApp` dan `Backend` (worker). Saat aplikasi keluar, `ProxyServer` di-drop, sehingga `opencode` kembali ke WARP; `tor.service` tidak ikut dihentikan. Mode yang tersimpan di config tetap ada dan dipakai lagi saat aplikasi dibuka. `ProxyServer` dibuka sebelum jendela/tray ditampilkan, sehingga start tersembunyi di tray langsung melayani mode tersimpan. Saat start tersembunyi di mode Tor: bila `tor.service` sedang aktif (normal karena enabled saat boot) mode langsung siap; bila tidak aktif, proxy fail-closed dan tray/notifikasi kesehatan menunjukkan "Tor belum berjalan" tanpa membuka jendela; aplikasi tidak menyalakan `tor.service` otomatis. Tes headless memakai `EgressRuntime::in_memory()` tanpa bind port atau port 0.

## 13. Tes dan verifikasi

- Tes token tema gelap/terang (kontras ≥ 4.5:1).
- Uji render tanpa layar untuk 3 view × tema gelap/terang × ukuran 900x620 dan 1120x740.
- Uji interaksi: pindah view (klik dan Ctrl+1/2/3), aksi Simple, modal laporan (buka, Esc, backdrop, validasi, sukses menutup modal + toast, gagal menampilkan banner di modal lalu di Advanced, tutup saat operasi berjalan), tab aktivitas, filter/ikuti/salin log, daftar IP terpakai, simpan pengaturan, sakelar service (stop minta konfirmasi, start langsung, kegagalan jadi banner), kartu token sembunyi saat data kosong, modal konfirmasi (fokus awal "Batalkan", Esc, backdrop), banner per view (aksi dari Advanced gagal tetap terlihat di Simple; `RefreshLogs`/`BuildReport` hanya Advanced), toast, ganti bahasa.
- Uji mode koneksi: tab WARP/Tor/Proxy kustom mengganti mode dan menyimpan config; pindah ke Tor saat Tor mati menampilkan isu dan health Critical; "Mulai Tor"/"Hentikan Tor" (stop minta konfirmasi, start langsung, tombol nonaktif bila tidak terpasang, kegagalan jadi banner); "Minta IP Tor baru" memutar kredensial dan menutup tunnel; "Ambil IP baru" di tiap mode; "Proxy berikutnya" berpindah indeks, satu entri menampilkan toast; simpan daftar valid/kosong; impor file valid/kosong/tidak terbaca; galat simpan config jadi banner; status kustom tidak menampilkan password.
- Uji parser proxy kustom: semua format Windows, IPv6, baris komentar/kosong, pemisah koma/titik koma/spasi, batas 5000, label tanpa kredensial.
- Uji server proxy lokal dengan server palsu di tes: HTTP CONNECT dan HTTP biasa via WARP (HTTP proxy palsu), SOCKS5 kustom (domain + user/password), HTTP kustom dengan Basic auth, Tor (kredensial berganti setelah rotasi), penutupan tunnel saat rotasi, port terpakai, permintaan tidak valid, koneksi ditutup saat handle di-drop.
- Uji deteksi Tor: port SOCKS5 palsu di 9050 menjawab, bukan SOCKS5, tidak ada; `NotInstalled` tanpa unit/biner.
- Uji alur satu pintu: klien HTTP CONNECT ke proxy lokal (mensimulasikan `opencode` lewat `zen-lane.sh`) mencapai upstream berbeda setelah mode diganti; pindah mode menutup tunnel lama; saat proxy dihentikan koneksi baru gagal (tidak bocor langsung).
- Uji `StartTor`/`StopTor` dengan `systemctl` palsu: perintah start/stop tercatat, `StartTor` menunggu SOCKS 9050 palsu menjawab (berhasil dan timeout → banner), `StopTor` wajib konfirmasi, tombol nonaktif tanpa unit `tor.service`, perintah manual tampil di banner kegagalan.
- Uji keadaan belum terpasang: Simple hanya panel pasang; Advanced menampilkan panel pasang + kartu pengaturan; tombol laporan nonaktif; Ranking tetap.
- Uji start tersembunyi: dengan mode Tor/kustom tersimpan, `app` yang dibuat dengan `hidden = true` tidak menampilkan jendela tetapi `ProxyServer` sudah melayani port uji dan mode tersimpan; `apply_autostart_at` menulis desktop entry dengan `--hidden` bila mulai tersembunyi aktif; mode Tor tanpa Tor → proxy fail-closed (bukan WARP/langsung) dan isu kesehatan tersedia di tray/notifikasi.
- Uji fail-closed: mode Tor/kustom dengan upstream mati → koneksi lewat proxy lokal gagal (502/tutup), tidak ada koneksi ke `127.0.0.1:40000` atau internet langsung.
- `model::health_issues` (mode WARP dengan/tanpa doctor, pemisahan `" — "`, tanpa pemisah, fallback lokal; mode Tor/kustom) dan `TokenStats` diuji dengan `FakeBackend`.
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `cargo build --release`.
- Uji langsung di Wayland: jendela, pil status, pindah view, aksi, modal, tray, tutup ke tray. Uji proxy lokal 41987 dengan `curl -x http://127.0.0.1:41987` ke server proxy palsu untuk mode WARP, SOCKS5, HTTP, dan Tor palsu. Tor asli diuji dengan `tor.service` yang terpasang (mode Tor + `curl` lewat 41987), termasuk tombol Hentikan/Mulai Tor; status "Tor belum terpasang" diuji dengan unit/biner palsu yang tidak ada.

## 14. Yang ditinggalkan (disadari)

- Tema terang adalah adaptasi, karena Windows hanya punya tema gelap.
- Font display memakai Inter, bukan Bahnschrift.
- Kontrol jendela memakai GNOME, bukan tombol buatan aplikasi.
- Fitur Windows yang tidak dibuat: clean endpoint (Unblock WARP), mode VPN, openhop Turbo, ranking online, patching OpenCode Desktop, voice typing, auto-update, unduh Tor otomatis, pindah otomatis WARP→Tor.
- Rotasi otomatis saat limit hanya untuk WARP. Di mode Tor/proxy kustom, rotasi dilakukan dengan tombol "Ambil IP baru"; service guard tetap hanya memahami WARP.
- Mode Tor/proxy kustom berlaku selama aplikasi berjalan (termasuk saat jendela ditutup ke tray). Agar langsung aktif saat login tanpa membuka jendela, pengguna mengaktifkan autostart dan mulai tersembunyi; aplikasi tetap berjalan di tray. Setelah aplikasi keluar (Keluar di tray), OpenCode kembali memakai WARP lewat `zen-lane.sh`.
- Wrapper `opencode-tor` tetap ada dan mengarah langsung ke `127.0.0.1:9152` di luar aplikasi; pengguna yang ingin mode diatur dari UI memakai `opencode` biasa atau tombol "Buka OpenCode".
- Tor memakai layanan sistem `tor.service` (paket `tor`, Ubuntu/Debian: master `tor.service` + instance `tor@default`) di port standar `127.0.0.1:9050`; aplikasi tidak memakai Tor Browser, tidak menjalankan proses tor sendiri, dan tidak mengunduh Tor. `tor.service` tetap berjalan di latar setelah aplikasi keluar sampai dihentikan lewat tombol Hentikan Tor atau `systemctl`.
- Pemilih file native untuk impor diganti kolom path di dalam kartu, agar tidak menambah dependency dialog.
- Tombol "Uji proxy" tidak dibuat; status memakai hasil koneksi terakhir dan probe IP egress.
- Token stats menambah dependency `rusqlite` (SQLite dibundel).
