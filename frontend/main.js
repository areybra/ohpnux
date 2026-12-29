// Frontend openhop Control Center (Tauri v2).

import { invoke } from '@tauri-apps/api/core';

const $ = (id) => document.getElementById(id);

// ---------------------------------------------------------------------------
// Terjemahan
// ---------------------------------------------------------------------------

const I18N = {
  id: {
    'nav.aria': 'Navigasi utama',
    'nav.overview': 'Ringkasan',
    'nav.connection': 'Koneksi',
    'nav.protection': 'Perlindungan',
    'nav.tools': 'Alat & diagnostik',
    'nav.settings': 'Pengaturan',
    'sidebar.hint': 'Menutup jendela hanya menyembunyikan aplikasi. Proxy dan worker tetap berjalan.',
    'sidebar.status_aria': 'Status saat ini',
    'action.quit_full': 'Keluar sepenuhnya',
    'status.loading': 'Memuat…',
    'label.mode': 'Mode',
    'label.egress_ip': 'IP keluar',
    'page.overview.title': 'Ringkasan',
    'page.overview.sub': 'Pantau kesehatan koneksi, layanan, dan pemakaian token.',
    'page.connection.title': 'Koneksi',
    'page.connection.sub': 'Pilih sumber koneksi keluar untuk OpenCode.',
    'page.protection.title': 'Perlindungan',
    'page.protection.sub': 'Kelola Keeper dan Guard yang menjaga koneksi tetap stabil.',
    'page.tools.title': 'Alat & diagnostik',
    'page.tools.sub': 'Jalankan perbaikan, mulai ulang layanan, dan buat laporan.',
    'page.settings.title': 'Pengaturan',
    'page.settings.sub': 'Atur antarmuka, OpenCode, dan perilaku aplikasi.',
    'search.placeholder': 'Cari fitur atau pengaturan…',
    'search.aria': 'Cari fitur atau pengaturan',
    'search.suggest': 'Coba kata kunci: koneksi, keeper, tema, laporan.',
    'search.no_results': 'Tidak ada hasil untuk "{q}".',
    'search.type.page': 'Halaman',
    'search.type.action': 'Aksi',
    'search.type.field': 'Pengaturan',
    'refresh.title': 'Muat ulang status',
    'updated.never': 'Belum diperbarui',
    'updated.value': 'Diperbarui {time}',
    'activity.prefix': 'Operasi berjalan:',
    'health.healthy': 'Sehat',
    'health.warning': 'Perlu perhatian',
    'health.critical': 'Kritis',
    'health.unknown': 'Tidak diketahui',
    'hero.healthy.title': 'Koneksi terlindungi dan siap dipakai',
    'hero.healthy.desc': 'Proxy lokal aktif. OpenCode dapat dijalankan dengan jalur keluar yang dipilih.',
    'hero.warning.title': 'Ada yang perlu diperiksa',
    'hero.warning.desc':
      'Sebagian layanan belum aktif atau status koneksi belum lengkap. Buka Alat & diagnostik untuk detail.',
    'hero.critical.title': 'Koneksi sedang terganggu',
    'hero.critical.desc':
      'Proxy lokal atau jalur keluar tidak berjalan. Coba Perbaiki semua atau periksa hasil Doctor.',
    'overview.eyebrow': 'Status sistem',
    'fact.egress_ip': 'IP keluar',
    'fact.local_proxy': 'Proxy lokal',
    'fact.warp': 'Cloudflare WARP',
    'fact.tor': 'Tor',
    'proxy.active': 'Aktif',
    'proxy.inactive': 'Tidak aktif',
    'warp.connected': 'Terhubung',
    'warp.disconnected': 'Tidak terhubung',
    'tor.running': 'Berjalan',
    'tor.stopped': 'Berhenti',
    'state.active': 'Aktif',
    'state.inactive': 'Nonaktif',
    'state.unknown': '—',
    'mode.name.warp': 'Cloudflare WARP',
    'mode.name.tor': 'Tor',
    'mode.name.custom': 'Proxy kustom',
    'card.services': 'Layanan',
    'card.services.hint': 'Kontrol cepat',
    'service.keeper': 'Keeper',
    'service.keeper.desc': 'Menjaga koneksi keluar tetap hidup.',
    'service.guard': 'Guard',
    'service.guard.desc': 'Memulihkan layanan saat terjadi gangguan.',
    'service.proxy': 'Proxy lokal',
    'service.proxy.desc': 'Pintu keluar OpenCode di 127.0.0.1:41987.',
    'aria.keeper': 'Aktifkan Keeper',
    'aria.guard': 'Aktifkan Guard',
    'card.tokens': 'Penggunaan token',
    'card.tokens.hint': 'Dari sesi OpenCode lokal',
    'token.cost': 'Total biaya',
    'token.sessions': 'Sesi / proyek',
    'token.input': 'Input',
    'token.output': 'Output',
    'token.cache_read': 'Cache baca',
    'token.cache_write': 'Cache tulis',
    'action.open_opencode': 'Buka OpenCode',
    'action.get_new_ip': 'Ambil IP baru',
    'action.repair_all': 'Perbaiki semua',
    'connection.title': 'Mode koneksi',
    'connection.hint': 'Satu mode aktif untuk semua lalu lintas OpenCode.',
    'connection.mode_aria': 'Mode koneksi',
    'mode.warp': 'Cloudflare WARP',
    'mode.warp.desc': 'Terowongan WARP lokal dengan endpoint proxy 127.0.0.1:40000.',
    'mode.tor': 'Tor',
    'mode.tor.desc': 'Layanan Tor sistem dengan endpoint SOCKS 127.0.0.1:9050.',
    'mode.custom': 'Proxy kustom',
    'mode.custom.desc': 'Daftar proxy SOCKS5 atau HTTP milik Anda.',
    'mode.current': 'Sedang dipakai',
    'panel.warp.title': 'Cloudflare WARP',
    'panel.warp.desc': 'WARP menyediakan terowongan lokal yang ringan dan cepat untuk lalu lintas OpenCode.',
    'panel.warp.endpoint': 'Endpoint',
    'panel.warp.status': 'Status WARP',
    'action.reconnect_warp': 'Sambung ulang WARP',
    'panel.tor.title': 'Tor',
    'panel.tor.desc': 'Tor berjalan sebagai layanan sistem. Menghentikan Tor memutus koneksi mode Tor.',
    'panel.tor.endpoint': 'Endpoint',
    'panel.tor.status': 'Status Tor',
    'action.start_tor': 'Mulai Tor',
    'action.stop_tor': 'Hentikan Tor',
    'action.tor_new_ip': 'Minta IP Tor baru',
    'panel.custom.title': 'Proxy kustom',
    'panel.custom.desc': 'Tempel satu proxy per baris dengan format host:port atau user:pass@host:port.',
    'panel.custom.summary': 'Daftar proxy',
    'panel.custom.validity': 'Validitas',
    'custom.empty': 'Belum ada proxy',
    'custom.count_active': '{count} proxy · aktif #{index}',
    'custom.valid': 'Valid',
    'custom.invalid': 'Tidak valid',
    'label.proxy_kind': 'Jenis proxy',
    'label.proxy_list': 'Daftar proxy',
    'option.socks5': 'SOCKS5',
    'option.http': 'HTTP',
    'custom.placeholder': 'host:port per baris',
    'action.save_custom': 'Simpan & pakai daftar',
    'action.next_custom': 'Proxy berikutnya',
    'import.title': 'Impor dari file',
    'import.desc': 'Ambil proxy valid dari file teks.',
    'import.label': 'Path file proxy',
    'import.placeholder': '~/Downloads/proxies.txt',
    'action.import_custom': 'Impor file',
    'protection.keeper.desc': 'Menjaga koneksi keluar tetap hidup di latar belakang.',
    'protection.guard.desc': 'Memulihkan layanan dan koneksi saat terjadi gangguan.',
    'action.restart_keeper': 'Mulai ulang Keeper',
    'action.restart_guard': 'Mulai ulang Guard',
    'action.restart_keeper_short': 'Mulai ulang',
    'action.restart_guard_short': 'Mulai ulang',
    'protection.note.title': 'Perilaku jendela',
    'protection.note.body':
      'Menutup jendela (X) hanya menyembunyikan aplikasi. Proxy lokal, Tor, dan worker tetap berjalan. Gunakan Keluar sepenuhnya untuk menghentikan semua proses.',
    'tools.actions.title': 'Tindakan perbaikan',
    'tools.actions.hint': 'Operasi berjalan di worker latar. Status diperbarui otomatis.',
    'tools.run': 'Jalankan',
    'tools.repair_all.desc': 'Jalankan pemulihan menyeluruh untuk layanan dan koneksi.',
    'tools.get_new_ip.desc': 'Minta alamat keluar baru sesuai mode aktif.',
    'tools.restart_keeper.desc': 'Hentikan lalu jalankan ulang layanan Keeper.',
    'tools.restart_guard.desc': 'Hentikan lalu jalankan ulang layanan Guard.',
    'tools.reconnect_warp.desc': 'Putuskan lalu sambungkan ulang koneksi WARP.',
    'tools.run_doctor.desc': 'Periksa kesehatan sistem dan kumpulkan temuan.',
    'action.run_doctor': 'Jalankan Doctor',
    'tools.report.title': 'Laporan diagnostik',
    'tools.report.desc': 'Buat arsip zip lokal berisi log dan status untuk dianalisis.',
    'tools.report.path_label': 'Path laporan',
    'tools.report.placeholder': '~/openhop-report.zip',
    'action.create_report': 'Buat laporan',
    'doctor.title': 'Hasil Doctor',
    'doctor.hint': 'Pemeriksaan terakhir dari backend',
    'doctor.empty': 'Belum ada hasil. Jalankan Doctor untuk memeriksa sistem.',
    'doctor.running_hint': 'Doctor sedang berjalan…',
    'doctor.checked_at': 'Diperiksa {time}',
    'doctor.running': 'Berjalan…',
    'doctor.idle': 'Siap',
    'doctor.badge_fail': '{n} gagal',
    'doctor.badge_warn': '{n} peringatan',
    'doctor.badge_pass': '{n} lolos',
    'settings.interface': 'Antarmuka',
    'settings.interface.desc': 'Bahasa, tema, dan gerakan visual.',
    'settings.language': 'Bahasa',
    'settings.language.desc': 'Bahasa tampilan aplikasi.',
    'option.auto': 'Otomatis',
    'option.id': 'Indonesia',
    'option.en': 'English',
    'settings.theme': 'Tema',
    'settings.theme.desc': 'Pilih tampilan gelap, terang, atau ikuti sistem.',
    'option.system': 'Ikuti sistem',
    'option.dark': 'Gelap',
    'option.light': 'Terang',
    'settings.animations': 'Animasi',
    'settings.animations.desc': 'Tampilkan transisi halus saat berpindah tampilan.',
    'settings.updates': 'Pembaruan & peringatan',
    'settings.updates.desc': 'Interval data dan penanda kondisi kritis.',
    'settings.refresh': 'Pembaruan status',
    'settings.refresh.desc': 'Interval pembaruan data di latar belakang (5–60 detik).',
    'settings.notify_critical': 'Peringatan kritis',
    'settings.notify_critical.desc': 'Tandai kondisi kritis di antarmuka dan notifikasi sistem.',
    'settings.opencode': 'OpenCode',
    'settings.opencode.desc': 'Perintah, direktori kerja, dan terminal untuk membuka OpenCode.',
    'settings.wrapper': 'Wrapper OpenCode',
    'settings.wrapper.desc': 'Path executable pembungkus OpenCode.',
    'settings.workdir': 'Direktori kerja',
    'settings.workdir.desc': 'Folder awal saat OpenCode dibuka.',
    'settings.terminal': 'Terminal',
    'settings.terminal.desc': 'Kosongkan untuk deteksi otomatis.',
    'settings.startup': 'Startup',
    'settings.startup.desc': 'Perilaku saat login dan saat aplikasi dimulai.',
    'settings.autostart': 'Jalankan saat login',
    'settings.autostart.desc': 'Pasang entri autostart untuk pengguna ini.',
    'settings.start_hidden': 'Mulai tersembunyi',
    'settings.start_hidden.desc': 'Jalankan di latar belakang tanpa menampilkan jendela.',
    'settings.reset': 'Batalkan perubahan',
    'settings.save': 'Simpan perubahan',
    'settings.saved': 'Semua perubahan tersimpan.',
    'settings.dirty': 'Ada perubahan belum disimpan.',
    'settings.saving': 'Menyimpan…',
    'quit.title': 'Keluar sepenuhnya?',
    'quit.body':
      'Proxy lokal, worker, dan layanan latar akan berhenti. Jendela tidak bisa dibuka lagi tanpa menjalankan ulang aplikasi.',
    'quit.cancel': 'Batal',
    'quit.confirm': 'Ya, keluar sepenuhnya',
    'quit.working': 'Keluar…',
    'op.repair_all': 'Perbaikan semua',
    'op.run_doctor': 'Doctor',
    'op.hop': 'Ambil IP baru',
    'op.restart_keeper': 'Restart Keeper',
    'op.restart_guard': 'Restart Guard',
    'op.reconnect_warp': 'Sambung ulang WARP',
    'op.build_report': 'Laporan diagnostik',
    'op.start_keeper': 'Mulai Keeper',
    'op.stop_keeper': 'Hentikan Keeper',
    'op.start_guard': 'Mulai Guard',
    'op.stop_guard': 'Hentikan Guard',
    'op.start_tor': 'Mulai Tor',
    'op.stop_tor': 'Hentikan Tor',
    'toast.path_required': 'Isi path file proxy terlebih dahulu.',
    'error.status_unavailable': 'Status belum tersedia. Coba lagi sebentar.',
    'done.launch_opencode': 'OpenCode dibuka.',
    'done.get_new_ip': 'Permintaan IP baru dikirim.',
    'done.tor_new_ip': 'IP Tor baru diminta.',
    'done.repair_all': 'Perbaikan semua dimulai.',
    'done.restart_keeper': 'Keeper direstart.',
    'done.restart_guard': 'Guard direstart.',
    'done.reconnect_warp': 'WARP disambungkan ulang.',
    'done.run_doctor': 'Doctor dijalankan.',
    'done.start_keeper': 'Keeper dimulai.',
    'done.stop_keeper': 'Keeper dihentikan.',
    'done.start_guard': 'Guard dimulai.',
    'done.stop_guard': 'Guard dihentikan.',
    'done.start_tor': 'Tor dimulai.',
    'done.stop_tor': 'Tor dihentikan.',
    'done.save_custom_proxy': 'Daftar proxy disimpan dan diaktifkan.',
    'done.next_custom_proxy': 'Beralih ke proxy berikutnya.',
    'done.import_custom_proxy': 'Daftar proxy diimpor.',
    'done.create_report': 'Laporan diagnostik sedang dibuat.',
    'done.switch_mode': 'Mode diubah ke {mode}.',
    'done.save_settings': 'Pengaturan disimpan.',
  },
  en: {
    'nav.aria': 'Main navigation',
    'nav.overview': 'Overview',
    'nav.connection': 'Connection',
    'nav.protection': 'Protection',
    'nav.tools': 'Tools & diagnostics',
    'nav.settings': 'Settings',
    'sidebar.hint': 'Closing the window only hides the app. Proxy and workers keep running.',
    'sidebar.status_aria': 'Current status',
    'action.quit_full': 'Quit completely',
    'status.loading': 'Loading…',
    'label.mode': 'Mode',
    'label.egress_ip': 'Egress IP',
    'page.overview.title': 'Overview',
    'page.overview.sub': 'Monitor connection health, services, and token usage.',
    'page.connection.title': 'Connection',
    'page.connection.sub': 'Choose the egress route for OpenCode.',
    'page.protection.title': 'Protection',
    'page.protection.sub': 'Manage Keeper and Guard to keep the connection stable.',
    'page.tools.title': 'Tools & diagnostics',
    'page.tools.sub': 'Run repairs, restart services, and create reports.',
    'page.settings.title': 'Settings',
    'page.settings.sub': 'Configure the interface, OpenCode, and app behavior.',
    'search.placeholder': 'Search features or settings…',
    'search.aria': 'Search features or settings',
    'search.suggest': 'Try keywords: connection, keeper, theme, report.',
    'search.no_results': 'No results for "{q}".',
    'search.type.page': 'Page',
    'search.type.action': 'Action',
    'search.type.field': 'Setting',
    'refresh.title': 'Reload status',
    'updated.never': 'Not updated yet',
    'updated.value': 'Updated {time}',
    'activity.prefix': 'Running:',
    'health.healthy': 'Healthy',
    'health.warning': 'Needs attention',
    'health.critical': 'Critical',
    'health.unknown': 'Unknown',
    'hero.healthy.title': 'Connection is protected and ready',
    'hero.healthy.desc': 'Local proxy is running. OpenCode can use the selected egress route.',
    'hero.warning.title': 'Something needs attention',
    'hero.warning.desc':
      'Some services are inactive or the connection status is incomplete. Open Tools & diagnostics for details.',
    'hero.critical.title': 'Connection is disrupted',
    'hero.critical.desc':
      'The local proxy or egress route is down. Try Repair all or check the Doctor results.',
    'overview.eyebrow': 'System status',
    'fact.egress_ip': 'Egress IP',
    'fact.local_proxy': 'Local proxy',
    'fact.warp': 'Cloudflare WARP',
    'fact.tor': 'Tor',
    'proxy.active': 'Active',
    'proxy.inactive': 'Inactive',
    'warp.connected': 'Connected',
    'warp.disconnected': 'Disconnected',
    'tor.running': 'Running',
    'tor.stopped': 'Stopped',
    'state.active': 'Active',
    'state.inactive': 'Inactive',
    'state.unknown': '—',
    'mode.name.warp': 'Cloudflare WARP',
    'mode.name.tor': 'Tor',
    'mode.name.custom': 'Custom proxy',
    'card.services': 'Services',
    'card.services.hint': 'Quick controls',
    'service.keeper': 'Keeper',
    'service.keeper.desc': 'Keeps the egress connection alive.',
    'service.guard': 'Guard',
    'service.guard.desc': 'Restores services when disruptions occur.',
    'service.proxy': 'Local proxy',
    'service.proxy.desc': 'OpenCode egress gateway at 127.0.0.1:41987.',
    'aria.keeper': 'Enable Keeper',
    'aria.guard': 'Enable Guard',
    'card.tokens': 'Token usage',
    'card.tokens.hint': 'From local OpenCode sessions',
    'token.cost': 'Total cost',
    'token.sessions': 'Sessions / projects',
    'token.input': 'Input',
    'token.output': 'Output',
    'token.cache_read': 'Cache read',
    'token.cache_write': 'Cache write',
    'action.open_opencode': 'Open OpenCode',
    'action.get_new_ip': 'Get new IP',
    'action.repair_all': 'Repair all',
    'connection.title': 'Connection mode',
    'connection.hint': 'One active mode for all OpenCode traffic.',
    'connection.mode_aria': 'Connection mode',
    'mode.warp': 'Cloudflare WARP',
    'mode.warp.desc': 'Local WARP tunnel with proxy endpoint 127.0.0.1:40000.',
    'mode.tor': 'Tor',
    'mode.tor.desc': 'System Tor service with SOCKS endpoint 127.0.0.1:9050.',
    'mode.custom': 'Custom proxy',
    'mode.custom.desc': 'Your own list of SOCKS5 or HTTP proxies.',
    'mode.current': 'Currently active',
    'panel.warp.title': 'Cloudflare WARP',
    'panel.warp.desc': 'WARP provides a lightweight local tunnel for OpenCode traffic.',
    'panel.warp.endpoint': 'Endpoint',
    'panel.warp.status': 'WARP status',
    'action.reconnect_warp': 'Reconnect WARP',
    'panel.tor.title': 'Tor',
    'panel.tor.desc': 'Tor runs as a system service. Stopping Tor cuts the Tor mode connection.',
    'panel.tor.endpoint': 'Endpoint',
    'panel.tor.status': 'Tor status',
    'action.start_tor': 'Start Tor',
    'action.stop_tor': 'Stop Tor',
    'action.tor_new_ip': 'Request new Tor IP',
    'panel.custom.title': 'Custom proxy',
    'panel.custom.desc': 'Paste one proxy per line as host:port or user:pass@host:port.',
    'panel.custom.summary': 'Proxy list',
    'panel.custom.validity': 'Validity',
    'custom.empty': 'No proxy yet',
    'custom.count_active': '{count} proxies · active #{index}',
    'custom.valid': 'Valid',
    'custom.invalid': 'Invalid',
    'label.proxy_kind': 'Proxy type',
    'label.proxy_list': 'Proxy list',
    'option.socks5': 'SOCKS5',
    'option.http': 'HTTP',
    'custom.placeholder': 'host:port per line',
    'action.save_custom': 'Save & use list',
    'action.next_custom': 'Next proxy',
    'import.title': 'Import from file',
    'import.desc': 'Read valid proxies from a text file.',
    'import.label': 'Proxy file path',
    'import.placeholder': '~/Downloads/proxies.txt',
    'action.import_custom': 'Import file',
    'protection.keeper.desc': 'Keeps the egress connection alive in the background.',
    'protection.guard.desc': 'Restores services and connectivity when disruptions occur.',
    'action.restart_keeper': 'Restart Keeper',
    'action.restart_guard': 'Restart Guard',
    'action.restart_keeper_short': 'Restart',
    'action.restart_guard_short': 'Restart',
    'protection.note.title': 'Window behavior',
    'protection.note.body':
      'Closing the window (X) only hides the app. Local proxy, Tor, and workers keep running. Use Quit completely to stop all processes.',
    'tools.actions.title': 'Repair actions',
    'tools.actions.hint': 'Operations run in the background worker. Status refreshes automatically.',
    'tools.run': 'Run',
    'tools.repair_all.desc': 'Run a full recovery for services and connectivity.',
    'tools.get_new_ip.desc': 'Request a new egress address for the active mode.',
    'tools.restart_keeper.desc': 'Stop and restart the Keeper service.',
    'tools.restart_guard.desc': 'Stop and restart the Guard service.',
    'tools.reconnect_warp.desc': 'Disconnect and reconnect the WARP tunnel.',
    'tools.run_doctor.desc': 'Check system health and collect findings.',
    'action.run_doctor': 'Run Doctor',
    'tools.report.title': 'Diagnostic report',
    'tools.report.desc': 'Create a local zip archive with logs and status for analysis.',
    'tools.report.path_label': 'Report path',
    'tools.report.placeholder': '~/openhop-report.zip',
    'action.create_report': 'Create report',
    'doctor.title': 'Doctor results',
    'doctor.hint': 'Latest check from the backend',
    'doctor.empty': 'No results yet. Run Doctor to check the system.',
    'doctor.running_hint': 'Doctor is running…',
    'doctor.checked_at': 'Checked {time}',
    'doctor.running': 'Running…',
    'doctor.idle': 'Ready',
    'doctor.badge_fail': '{n} failed',
    'doctor.badge_warn': '{n} warnings',
    'doctor.badge_pass': '{n} passed',
    'settings.interface': 'Interface',
    'settings.interface.desc': 'Language, theme, and visual motion.',
    'settings.language': 'Language',
    'settings.language.desc': 'Display language for the app.',
    'option.auto': 'Automatic',
    'option.id': 'Indonesian',
    'option.en': 'English',
    'settings.theme': 'Theme',
    'settings.theme.desc': 'Choose dark, light, or follow the system.',
    'option.system': 'Follow system',
    'option.dark': 'Dark',
    'option.light': 'Light',
    'settings.animations': 'Animations',
    'settings.animations.desc': 'Show smooth transitions when switching views.',
    'settings.updates': 'Updates & alerts',
    'settings.updates.desc': 'Data interval and critical condition markers.',
    'settings.refresh': 'Status refresh',
    'settings.refresh.desc': 'Background data refresh interval (5–60 seconds).',
    'settings.notify_critical': 'Critical alerts',
    'settings.notify_critical.desc': 'Mark critical conditions in the UI and system notifications.',
    'settings.opencode': 'OpenCode',
    'settings.opencode.desc': 'Command, working directory, and terminal for launching OpenCode.',
    'settings.wrapper': 'OpenCode wrapper',
    'settings.wrapper.desc': 'Executable path for the OpenCode wrapper.',
    'settings.workdir': 'Working directory',
    'settings.workdir.desc': 'Starting folder when OpenCode opens.',
    'settings.terminal': 'Terminal',
    'settings.terminal.desc': 'Leave empty for auto-detection.',
    'settings.startup': 'Startup',
    'settings.startup.desc': 'Behavior at login and when the app starts.',
    'settings.autostart': 'Start at login',
    'settings.autostart.desc': 'Install an autostart entry for this user.',
    'settings.start_hidden': 'Start hidden',
    'settings.start_hidden.desc': 'Run in the background without showing the window.',
    'settings.reset': 'Discard changes',
    'settings.save': 'Save changes',
    'settings.saved': 'All changes saved.',
    'settings.dirty': 'You have unsaved changes.',
    'settings.saving': 'Saving…',
    'quit.title': 'Quit completely?',
    'quit.body':
      'Local proxy, workers, and background services will stop. The window cannot be reopened without starting the app again.',
    'quit.cancel': 'Cancel',
    'quit.confirm': 'Yes, quit completely',
    'quit.working': 'Quitting…',
    'op.repair_all': 'Repair all',
    'op.run_doctor': 'Doctor',
    'op.hop': 'Get new IP',
    'op.restart_keeper': 'Restart Keeper',
    'op.restart_guard': 'Restart Guard',
    'op.reconnect_warp': 'Reconnect WARP',
    'op.build_report': 'Diagnostic report',
    'op.start_keeper': 'Start Keeper',
    'op.stop_keeper': 'Stop Keeper',
    'op.start_guard': 'Start Guard',
    'op.stop_guard': 'Stop Guard',
    'op.start_tor': 'Start Tor',
    'op.stop_tor': 'Stop Tor',
    'toast.path_required': 'Enter the proxy file path first.',
    'error.status_unavailable': 'Status is not available yet. Try again shortly.',
    'done.launch_opencode': 'OpenCode launched.',
    'done.get_new_ip': 'New IP request sent.',
    'done.tor_new_ip': 'New Tor IP requested.',
    'done.repair_all': 'Repair all started.',
    'done.restart_keeper': 'Keeper restarted.',
    'done.restart_guard': 'Guard restarted.',
    'done.reconnect_warp': 'WARP reconnected.',
    'done.run_doctor': 'Doctor started.',
    'done.start_keeper': 'Keeper started.',
    'done.stop_keeper': 'Keeper stopped.',
    'done.start_guard': 'Guard started.',
    'done.stop_guard': 'Guard stopped.',
    'done.start_tor': 'Tor started.',
    'done.stop_tor': 'Tor stopped.',
    'done.save_custom_proxy': 'Proxy list saved and activated.',
    'done.next_custom_proxy': 'Switched to the next proxy.',
    'done.import_custom_proxy': 'Proxy list imported.',
    'done.create_report': 'Diagnostic report is being created.',
    'done.switch_mode': 'Mode switched to {mode}.',
    'done.save_settings': 'Settings saved.',
  },
};

// ---------------------------------------------------------------------------
// State
// ---------------------------------------------------------------------------

let lang = 'id';
let baseSettings = null;
let status = null;
let currentView = 'overview';
let selectedMode = 'warp';
let lastUpdated = null;
let polling = false;
let pollTimer = null;

const inFlightOps = new Set();
const inFlightCommands = new Set();

const VIEWS = ['overview', 'connection', 'protection', 'tools', 'settings'];

const OP_COMMANDS = {
  hop: 'get_new_ip',
  repair_all: 'repair_all',
  restart_keeper: 'restart_keeper',
  restart_guard: 'restart_guard',
  reconnect_warp: 'reconnect_warp',
  run_doctor: 'run_doctor',
  start_tor: 'start_tor',
  stop_tor: 'stop_tor',
};

// ---------------------------------------------------------------------------
// Util
// ---------------------------------------------------------------------------

function t(key, vars = {}) {
  const table = I18N[lang] || I18N.id;
  let text = table[key] ?? I18N.id[key] ?? key;
  for (const [name, value] of Object.entries(vars)) {
    text = text.replaceAll(`{${name}}`, String(value));
  }
  return text;
}

function num(value) {
  return Number(value || 0).toLocaleString(lang === 'en' ? 'en-US' : 'id-ID');
}

function formatTime(seconds, withSeconds = false) {
  const date = new Date(seconds * 1000);
  const opts = withSeconds
    ? { hour: '2-digit', minute: '2-digit', second: '2-digit' }
    : { hour: '2-digit', minute: '2-digit' };
  return date.toLocaleTimeString(lang === 'en' ? 'en-US' : 'id-ID', opts);
}

function icon(name) {
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  svg.setAttribute('class', 'icon');
  svg.setAttribute('aria-hidden', 'true');
  const use = document.createElementNS('http://www.w3.org/2000/svg', 'use');
  use.setAttribute('href', `#i-${name}`);
  svg.appendChild(use);
  return svg;
}

function showToast(message, isError = false) {
  if (!message) return;
  const region = $('toast-region');
  if (!region) return;
  while (region.children.length >= 3) region.firstElementChild.remove();
  const item = document.createElement('div');
  item.className = `toast-item${isError ? ' is-error' : ''}`;
  item.appendChild(icon(isError ? 'alert' : 'check'));
  const text = document.createElement('span');
  text.textContent = message;
  item.appendChild(text);
  region.appendChild(item);
  setTimeout(() => item.remove(), 3800);
}

function reportResult(res, command) {
  if (res == null) return false;
  if (typeof res === 'string') {
    showToast(res, true);
    return false;
  }
  if (res.ok) {
    showToast(t(`done.${command}`) !== `done.${command}` ? t(`done.${command}`) : res.message || '');
    return true;
  }
  showToast(res.message || t('error.status_unavailable'), true);
  return false;
}

async function invokeRaw(command, args = {}) {
  try {
    return await invoke(command, args);
  } catch (err) {
    showToast(String(err?.message || err), true);
    return null;
  }
}

// ---------------------------------------------------------------------------
// Bahasa, tema, animasi
// ---------------------------------------------------------------------------

function resolveLanguage(setting) {
  if (setting === 'id' || setting === 'en') return setting;
  const nav = (navigator.language || 'id').toLowerCase();
  return nav.startsWith('en') ? 'en' : 'id';
}

function applyStaticTranslations() {
  document.querySelectorAll('[data-i18n]').forEach((el) => {
    el.textContent = t(el.dataset.i18n);
  });
  document.querySelectorAll('[data-i18n-placeholder]').forEach((el) => {
    el.setAttribute('placeholder', t(el.dataset.i18nPlaceholder));
  });
  document.querySelectorAll('[data-i18n-aria]').forEach((el) => {
    el.setAttribute('aria-label', t(el.dataset.i18nAria));
  });
  document.querySelectorAll('[data-i18n-title]').forEach((el) => {
    el.setAttribute('title', t(el.dataset.i18nTitle));
  });
}

function applyLanguage(setting) {
  lang = resolveLanguage(setting);
  document.documentElement.lang = lang;
  applyStaticTranslations();
  updateHeading();
  if (status) updateStatus(status);
  if (baseSettings) updateDirty();
  $('btn-quit-full')?.setAttribute('aria-label', t('action.quit_full'));
}

const prefersLight = window.matchMedia('(prefers-color-scheme: light)');

function applyTheme(setting) {
  let resolved = setting;
  if (setting !== 'dark' && setting !== 'light') {
    resolved = prefersLight.matches ? 'light' : 'dark';
  }
  document.documentElement.dataset.theme = resolved;
}

function applyAnimations(enabled) {
  document.documentElement.dataset.motion = enabled ? 'on' : 'off';
}

// ---------------------------------------------------------------------------
// Navigasi dan judul halaman
// ---------------------------------------------------------------------------

function updateHeading() {
  const title = t(`page.${currentView}.title`);
  const sub = t(`page.${currentView}.sub`);
  $('page-title').textContent = title;
  $('page-subtitle').textContent = sub;
  document.title = `${title} — openhop Control Center`;
}

function showView(view) {
  if (!VIEWS.includes(view)) view = 'overview';
  currentView = view;
  VIEWS.forEach((name) => {
    const el = $(`view-${name}`);
    if (el) el.hidden = name !== view;
  });
  document.querySelectorAll('.nav-item').forEach((btn) => {
    const active = btn.dataset.view === view;
    btn.classList.toggle('is-active', active);
    if (active) btn.setAttribute('aria-current', 'page');
    else btn.removeAttribute('aria-current');
  });
  updateHeading();
  $('content').scrollTop = 0;
}

// ---------------------------------------------------------------------------
// Pencarian global
// ---------------------------------------------------------------------------

function searchEntries() {
  return [
    { titleKey: 'nav.overview', subKey: 'page.overview.sub', view: 'overview', type: 'page' },
    { titleKey: 'nav.connection', subKey: 'page.connection.sub', view: 'connection', type: 'page' },
    { titleKey: 'nav.protection', subKey: 'page.protection.sub', view: 'protection', type: 'page' },
    { titleKey: 'nav.tools', subKey: 'page.tools.sub', view: 'tools', type: 'page' },
    { titleKey: 'nav.settings', subKey: 'page.settings.sub', view: 'settings', type: 'page' },

    { titleKey: 'action.open_opencode', view: 'overview', target: 'btn-open-opencode', type: 'action' },
    { titleKey: 'action.get_new_ip', view: 'tools', target: 'btn-get-new-ip-tools', type: 'action' },
    { titleKey: 'action.repair_all', view: 'tools', target: 'btn-repair-all-tools', type: 'action' },
    { titleKey: 'action.restart_keeper', view: 'tools', target: 'btn-restart-keeper-tool', type: 'action' },
    { titleKey: 'action.restart_guard', view: 'tools', target: 'btn-restart-guard-tool', type: 'action' },
    { titleKey: 'action.reconnect_warp', view: 'tools', target: 'btn-reconnect-warp-tool', type: 'action' },
    { titleKey: 'action.run_doctor', view: 'tools', target: 'btn-run-doctor', type: 'action' },
    { titleKey: 'action.create_report', view: 'tools', target: 'btn-create-report', type: 'action' },
    { titleKey: 'action.tor_new_ip', view: 'connection', target: 'btn-tor-new-ip', type: 'action' },
    { titleKey: 'action.start_tor', view: 'connection', target: 'btn-start-tor', type: 'action' },
    { titleKey: 'action.stop_tor', view: 'connection', target: 'btn-stop-tor', type: 'action' },
    { titleKey: 'action.save_custom', view: 'connection', target: 'btn-save-custom', type: 'action' },
    { titleKey: 'action.next_custom', view: 'connection', target: 'btn-next-custom', type: 'action' },
    { titleKey: 'action.import_custom', view: 'connection', target: 'btn-import-custom', type: 'action' },
    { titleKey: 'action.quit_full', view: currentView, target: 'btn-quit-full', type: 'action' },

    { titleKey: 'mode.warp', view: 'connection', target: 'mode-warp', type: 'action' },
    { titleKey: 'mode.tor', view: 'connection', target: 'mode-tor', type: 'action' },
    { titleKey: 'mode.custom', view: 'connection', target: 'mode-custom', type: 'action' },
    { titleKey: 'label.proxy_kind', view: 'connection', target: 'select-custom-type', type: 'field' },
    { titleKey: 'label.proxy_list', view: 'connection', target: 'custom-proxies', type: 'field' },
    { titleKey: 'import.label', view: 'connection', target: 'input-import-path', type: 'field' },

    { titleKey: 'service.keeper', subKey: 'protection.keeper.desc', view: 'protection', target: 'toggle-keeper-page', type: 'action' },
    { titleKey: 'service.guard', subKey: 'protection.guard.desc', view: 'protection', target: 'toggle-guard-page', type: 'action' },

    { titleKey: 'settings.language', view: 'settings', target: 'select-language', type: 'field' },
    { titleKey: 'settings.theme', view: 'settings', target: 'select-theme', type: 'field' },
    { titleKey: 'settings.animations', view: 'settings', target: 'toggle-animations', type: 'field' },
    { titleKey: 'settings.refresh', view: 'settings', target: 'input-interval', type: 'field' },
    { titleKey: 'settings.notify_critical', view: 'settings', target: 'toggle-notify-critical', type: 'field' },
    { titleKey: 'settings.wrapper', view: 'settings', target: 'input-wrapper', type: 'field' },
    { titleKey: 'settings.workdir', view: 'settings', target: 'input-workdir', type: 'field' },
    { titleKey: 'settings.terminal', view: 'settings', target: 'input-terminal', type: 'field' },
    { titleKey: 'settings.autostart', view: 'settings', target: 'toggle-autostart', type: 'field' },
    { titleKey: 'settings.start_hidden', view: 'settings', target: 'toggle-start-hidden', type: 'field' },
    { titleKey: 'tools.report.path_label', view: 'tools', target: 'input-report-path', type: 'field' },
  ];
}

function searchText(entry) {
  const parts = [t(entry.titleKey)];
  if (entry.subKey) parts.push(t(entry.subKey));
  const other = lang === 'id' ? I18N.en : I18N.id;
  for (const table of [other]) {
    if (table[entry.titleKey]) parts.push(table[entry.titleKey]);
    if (entry.subKey && table[entry.subKey]) parts.push(table[entry.subKey]);
  }
  return parts.join(' ').toLowerCase();
}

let searchResults = [];
let searchActive = -1;

function runSearch() {
  const input = $('global-search');
  const box = $('search-results');
  const query = input.value.trim().toLowerCase();
  if (!query) {
    closeSearch();
    return;
  }
  const scored = [];
  for (const entry of searchEntries()) {
    const title = t(entry.titleKey).toLowerCase();
    const hay = searchText(entry);
    let score = 0;
    if (title === query) score = 4;
    else if (title.startsWith(query)) score = 3;
    else if (title.includes(query)) score = 2;
    else if (hay.includes(query)) score = 1;
    if (score > 0) scored.push({ entry, score });
  }
  scored.sort((a, b) => b.score - a.score || t(a.entry.titleKey).localeCompare(t(b.entry.titleKey)));
  searchResults = scored.slice(0, 8).map((s) => s.entry);
  searchActive = searchResults.length ? 0 : -1;

  box.replaceChildren();
  if (!searchResults.length) {
    const empty = document.createElement('div');
    empty.className = 'search-empty';
    const strong = document.createElement('strong');
    strong.textContent = t('search.no_results', { q: input.value.trim() });
    const span = document.createElement('span');
    span.textContent = t('search.suggest');
    empty.append(strong, span);
    box.appendChild(empty);
  } else {
    searchResults.forEach((entry, index) => {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'search-result';
      btn.id = `search-result-${index}`;
      btn.setAttribute('role', 'option');
      btn.setAttribute('aria-selected', index === searchActive ? 'true' : 'false');
      const title = document.createElement('span');
      title.className = 'search-result-title';
      title.textContent = t(entry.titleKey);
      const meta = document.createElement('span');
      meta.className = 'search-result-meta';
      meta.textContent = `${t(`search.type.${entry.type}`)} · ${t(`nav.${entry.view}`)}`;
      btn.append(title, meta);
      btn.addEventListener('mousedown', (event) => event.preventDefault());
      btn.addEventListener('click', () => activateSearch(index));
      btn.addEventListener('mousemove', () => highlightSearch(index));
      box.appendChild(btn);
    });
  }
  box.hidden = false;
  input.setAttribute('aria-expanded', 'true');
  highlightSearch(searchActive);
}

function highlightSearch(index) {
  searchActive = index;
  const input = $('global-search');
  document.querySelectorAll('.search-result').forEach((el, i) => {
    const active = i === index;
    el.classList.toggle('is-active', active);
    el.setAttribute('aria-selected', active ? 'true' : 'false');
  });
  if (index >= 0) input.setAttribute('aria-activedescendant', `search-result-${index}`);
  else input.removeAttribute('aria-activedescendant');
}

function closeSearch() {
  const box = $('search-results');
  box.hidden = true;
  box.replaceChildren();
  searchResults = [];
  searchActive = -1;
  $('global-search').setAttribute('aria-expanded', 'false');
  $('global-search').removeAttribute('aria-activedescendant');
}

function activateSearch(index) {
  const entry = searchResults[index];
  if (!entry) return;
  closeSearch();
  $('global-search').value = '';
  navigateToTarget(entry.view, entry.target);
}

function navigateToTarget(view, targetId) {
  showView(view);
  const target = targetId ? $(targetId) : null;
  if (!target) return;
  const panel = target.closest('.mode-panel');
  if (panel && panel.id.startsWith('panel-')) {
    selectedMode = panel.id.slice('panel-'.length);
    updateModePanels(selectedMode);
  }
  target.scrollIntoView({ block: 'center', behavior: 'auto' });
  target.classList.remove('search-flash');
  void target.offsetWidth;
  target.classList.add('search-flash');
  setTimeout(() => target.classList.remove('search-flash'), 1700);
  if (typeof target.focus === 'function') {
    const tag = target.tagName.toLowerCase();
    if (tag === 'input' || tag === 'select' || tag === 'textarea' || tag === 'button') {
      target.focus({ preventScroll: true });
    }
  }
}

// ---------------------------------------------------------------------------
// Status
// ---------------------------------------------------------------------------

let updatedAt = 0;
let modeInitialized = false;
let lastPollErrorToast = 0;

function healthClass(health) {
  if (health === 'Healthy') return 'ok';
  if (health === 'Critical') return 'bad';
  return 'warn';
}

function healthKey(health) {
  if (health === 'Healthy') return 'health.healthy';
  if (health === 'Critical') return 'health.critical';
  if (health === 'Warning') return 'health.warning';
  return 'health.unknown';
}

function modeName(mode) {
  const key = `mode.name.${String(mode || '').toLowerCase()}`;
  const text = t(key);
  return text === key ? String(mode || '—') : text;
}

function setBadge(el, text, variant) {
  if (!el) return;
  el.textContent = text;
  el.className = `state-badge${variant ? ` is-${variant}` : ''}`;
}

function updateModePanels(mode) {
  ['warp', 'tor', 'custom'].forEach((name) => {
    const panel = $(`panel-${name}`);
    if (panel) panel.hidden = name !== mode;
  });
}

function updateModeCards(activeMode) {
  ['warp', 'tor', 'custom'].forEach((name) => {
    const card = $(`mode-${name}`);
    if (!card) return;
    const active = name === activeMode;
    card.classList.toggle('is-active', active);
    card.setAttribute('aria-checked', active ? 'true' : 'false');
  });
}

function renderTokens(tokens) {
  const ok = !!(tokens && tokens.available);
  const set = (id, value) => {
    const el = $(id);
    if (el) el.textContent = ok ? value : '—';
  };
  set('token-cost', `$${Number(tokens?.cost || 0).toFixed(4)}`);
  set('token-sessions', `${num(tokens?.sessions)} / ${num(tokens?.projects)}`);
  set('token-input', num(tokens?.input));
  set('token-output', num(tokens?.output));
  set('token-cache-read', num(tokens?.cache_read));
  set('token-cache-write', num(tokens?.cache_write));
}

function renderDoctor(res) {
  const checks = res.doctor_checks || [];
  const list = $('doctor-checks');
  const empty = $('doctor-empty');
  const errEl = $('doctor-error');
  const badge = $('doctor-badge');
  const meta = $('doctor-meta');

  meta.textContent = res.doctor_checked_at
    ? t('doctor.checked_at', { time: formatTime(res.doctor_checked_at) })
    : t('doctor.hint');
  errEl.hidden = !res.doctor_error;
  errEl.textContent = res.doctor_error || '';

  let badgeText = t('doctor.idle');
  let badgeVariant = '';
  if (res.doctor_running) {
    badgeText = t('doctor.running');
    badgeVariant = 'warn';
  } else if (checks.length) {
    const fails = checks.filter((c) => c.level === 'fail').length;
    const warns = checks.filter((c) => c.level === 'warn').length;
    const passes = checks.filter((c) => c.level === 'pass').length;
    if (fails) {
      badgeText = t('doctor.badge_fail', { n: fails });
      badgeVariant = 'bad';
    } else if (warns) {
      badgeText = t('doctor.badge_warn', { n: warns });
      badgeVariant = 'warn';
    } else {
      badgeText = t('doctor.badge_pass', { n: passes });
      badgeVariant = 'ok';
    }
  }
  setBadge(badge, badgeText, badgeVariant);

  list.replaceChildren();
  if (checks.length) {
    checks.forEach((check) => {
      const level = ['pass', 'warn', 'fail', 'info'].includes(check.level) ? check.level : 'info';
      const li = document.createElement('li');
      li.className = `check-item is-${level}`;
      li.appendChild(icon(level === 'pass' ? 'check' : level === 'info' ? 'info' : 'alert'));
      const span = document.createElement('span');
      span.className = 'check-text';
      span.textContent = check.text;
      li.appendChild(span);
      list.appendChild(li);
    });
    list.hidden = false;
    empty.hidden = true;
  } else {
    list.hidden = true;
    empty.hidden = false;
    empty.textContent = res.doctor_running ? t('doctor.running_hint') : t('doctor.empty');
  }
}

function applyActionStates(pending = status?.pending || []) {
  const pendingSet = new Set(pending);
  document.querySelectorAll('[data-op]').forEach((btn) => {
    const op = btn.dataset.op;
    const busy = inFlightOps.has(op) || pendingSet.has(op);
    btn.disabled = busy;
    btn.classList.toggle('is-busy', busy);
  });
  const keeperBusy =
    inFlightOps.has('start_keeper') ||
    inFlightOps.has('stop_keeper') ||
    pendingSet.has('start_keeper') ||
    pendingSet.has('stop_keeper');
  const guardBusy =
    inFlightOps.has('start_guard') ||
    inFlightOps.has('stop_guard') ||
    pendingSet.has('start_guard') ||
    pendingSet.has('stop_guard');
  ['toggle-keeper', 'toggle-keeper-page'].forEach((id) => {
    const el = $(id);
    if (el) el.disabled = keeperBusy;
  });
  ['toggle-guard', 'toggle-guard-page'].forEach((id) => {
    const el = $(id);
    if (el) el.disabled = guardBusy;
  });
}

function opLabel(key) {
  const text = t(`op.${key}`);
  return text === `op.${key}` ? key : text;
}

function updateStatus(res) {
  status = res;
  const health = res.health;
  const hc = healthClass(health);
  const activeMode = String(res.mode || '').toLowerCase();
  if (!modeInitialized) {
    selectedMode = activeMode;
    modeInitialized = true;
  }

  // Sidebar
  const dot = $('side-dot');
  if (dot) dot.className = `status-dot is-${hc}`;
  $('side-health').textContent = t(healthKey(health));
  $('side-mode').textContent = modeName(res.mode);
  $('side-ip').textContent = res.egress_ip || '—';

  // Hero
  const chip = $('health-chip');
  if (chip) chip.className = `health-chip is-${hc}`;
  $('health-label').textContent = t(healthKey(health));
  $('hero-mode').textContent = modeName(res.mode);
  const heroKey = hc === 'ok' ? 'healthy' : hc === 'warn' ? 'warning' : 'critical';
  $('hero-title').textContent = t(`hero.${heroKey}.title`);
  $('hero-desc').textContent =
    t(`hero.${heroKey}.desc`) + (res.proxy_error ? ` ${res.proxy_error}` : '');
  $('ip-text').textContent = res.egress_ip || '—';
  $('proxy-text').textContent = res.proxy_listening ? t('proxy.active') : t('proxy.inactive');
  const proxyDetail = $('proxy-detail');
  proxyDetail.textContent = res.proxy_error || '127.0.0.1:41987';
  proxyDetail.classList.toggle('is-error', !!res.proxy_error);
  $('warp-text').textContent = res.warp_connected ? t('warp.connected') : t('warp.disconnected');
  $('tor-text').textContent = res.tor_running ? t('tor.running') : t('tor.stopped');

  // Services
  setBadge($('keeper-state'), t(res.keeper_active ? 'state.active' : 'state.inactive'), res.keeper_active ? 'ok' : 'warn');
  setBadge($('keeper-state-page'), t(res.keeper_active ? 'state.active' : 'state.inactive'), res.keeper_active ? 'ok' : 'warn');
  setBadge($('guard-state'), t(res.guard_active ? 'state.active' : 'state.inactive'), res.guard_active ? 'ok' : 'warn');
  setBadge($('guard-state-page'), t(res.guard_active ? 'state.active' : 'state.inactive'), res.guard_active ? 'ok' : 'warn');
  setBadge(
    $('proxy-state'),
    t(res.proxy_listening ? 'proxy.active' : 'proxy.inactive'),
    res.proxy_listening ? 'ok' : res.proxy_error ? 'bad' : 'warn',
  );

  // Tokens
  renderTokens(res.tokens);

  // Connection
  updateModeCards(activeMode);
  updateModePanels(selectedMode);
  $('warp-panel-status').textContent = res.warp_connected ? t('warp.connected') : t('warp.disconnected');
  $('tor-panel-status').textContent = res.tor_running ? t('tor.running') : t('tor.stopped');
  $('custom-summary').textContent =
    res.custom_count > 0
      ? t('custom.count_active', { count: res.custom_count, index: Number(res.custom_index || 0) + 1 })
      : t('custom.empty');
  $('custom-validity').textContent =
    res.custom_count > 0 ? t(res.custom_valid ? 'custom.valid' : 'custom.invalid') : '—';

  // Pending operations
  const pending = res.pending || [];
  const shown = Array.from(new Set([...pending, ...inFlightOps]));
  const pill = $('activity-pill');
  if (shown.length) {
    pill.hidden = false;
    $('activity-text').textContent = `${t('activity.prefix')} ${shown.map(opLabel).join(', ')}`;
  } else {
    pill.hidden = true;
  }
  applyActionStates(pending);

  // Sync service switches when no transition is running.
  const pendingSet = new Set([...pending, ...inFlightOps]);
  const keeperBusy = pendingSet.has('start_keeper') || pendingSet.has('stop_keeper');
  const guardBusy = pendingSet.has('start_guard') || pendingSet.has('stop_guard');
  if (!keeperBusy) {
    ['toggle-keeper', 'toggle-keeper-page'].forEach((id) => {
      const el = $(id);
      if (el) el.checked = !!res.keeper_active;
    });
  }
  if (!guardBusy) {
    ['toggle-guard', 'toggle-guard-page'].forEach((id) => {
      const el = $(id);
      if (el) el.checked = !!res.guard_active;
    });
  }

  // Doctor
  renderDoctor(res);

  // Updated time
  $('updated-text').textContent = updatedAt
    ? t('updated.value', { time: formatTime(updatedAt / 1000, true) })
    : t('updated.never');

  updateDirty();
}

async function loadStatus(manual = false) {
  if (polling) return false;
  polling = true;
  try {
    const res = await invoke('get_status');
    if (!res) return false;
    updatedAt = Date.now();
    updateStatus(res);
    return true;
  } catch (err) {
    const now = Date.now();
    if (manual || now - lastPollErrorToast > 15000) {
      lastPollErrorToast = now;
      showToast(String(err?.message || err), true);
    }
    return false;
  } finally {
    polling = false;
  }
}

// ---------------------------------------------------------------------------
// Pengaturan
// ---------------------------------------------------------------------------

const FORM_KEYS = [
  'refresh_interval_secs',
  'opencode_wrapper',
  'working_dir',
  'terminal',
  'theme',
  'animations',
  'notify_critical',
  'start_hidden',
  'autostart',
  'language',
];

let savingSettings = false;

function normalizeSettings(raw) {
  const s = raw || {};
  const interval = Number(s.refresh_interval_secs);
  const theme = ['system', 'dark', 'light'].includes(s.theme) ? s.theme : 'system';
  const language = ['auto', 'id', 'en'].includes(s.language) ? s.language : 'auto';
  return {
    refresh_interval_secs: Number.isFinite(interval) ? interval : 10,
    opencode_wrapper: s.opencode_wrapper || '',
    working_dir: s.working_dir || '',
    terminal: s.terminal || '',
    theme,
    animations: s.animations !== false,
    notify_critical: s.notify_critical !== false,
    start_hidden: !!s.start_hidden,
    autostart: !!s.autostart,
    language,
    connection_mode: String(s.connection_mode || 'warp').toLowerCase(),
    custom_proxy_type: String(s.custom_proxy_type || 'socks5').toLowerCase() === 'http' ? 'http' : 'socks5',
    custom_proxies: s.custom_proxies || '',
    custom_proxy_index: Number(s.custom_proxy_index) || 0,
  };
}

function pickForm(s) {
  const out = {};
  for (const key of FORM_KEYS) out[key] = s[key];
  return out;
}

function formSignature(values) {
  return JSON.stringify(FORM_KEYS.map((key) => [key, values[key]]));
}

function populateForm(s) {
  $('select-language').value = s.language;
  $('select-theme').value = s.theme;
  $('toggle-animations').checked = !!s.animations;
  $('input-interval').value = String(s.refresh_interval_secs);
  $('toggle-notify-critical').checked = !!s.notify_critical;
  $('input-wrapper').value = s.opencode_wrapper;
  $('input-workdir').value = s.working_dir;
  $('input-terminal').value = s.terminal;
  $('toggle-autostart').checked = !!s.autostart;
  $('toggle-start-hidden').checked = !!s.start_hidden;
}

function readFormValues() {
  const intervalRaw = parseInt($('input-interval').value, 10);
  return {
    refresh_interval_secs: Number.isFinite(intervalRaw)
      ? intervalRaw
      : (baseSettings?.refresh_interval_secs ?? 10),
    opencode_wrapper: $('input-wrapper').value,
    working_dir: $('input-workdir').value,
    terminal: $('input-terminal').value,
    theme: $('select-theme').value,
    animations: $('toggle-animations').checked,
    notify_critical: $('toggle-notify-critical').checked,
    start_hidden: $('toggle-start-hidden').checked,
    autostart: $('toggle-autostart').checked,
    language: $('select-language').value,
  };
}

function updateDirty() {
  if (!baseSettings) return;
  const dirty = formSignature(readFormValues()) !== formSignature(pickForm(baseSettings));
  const stateEl = $('save-state-text').closest('.save-state');
  stateEl.classList.toggle('is-dirty', dirty);
  $('save-state-text').textContent = savingSettings
    ? t('settings.saving')
    : dirty
      ? t('settings.dirty')
      : t('settings.saved');
  $('btn-reset-settings').disabled = !dirty || savingSettings;
  $('btn-save-settings').disabled = !dirty || savingSettings;
  $('btn-save-settings').classList.toggle('is-busy', savingSettings);
}

function syncCustomFields(s) {
  $('select-custom-type').value = s.custom_proxy_type;
  $('custom-proxies').value = s.custom_proxies;
}

function applySavedInterface(s) {
  populateForm(s);
  applyTheme(s.theme);
  applyAnimations(s.animations);
  applyLanguage(s.language);
}

async function loadSettings() {
  const raw = await invokeRaw('get_settings');
  if (!raw) return;
  baseSettings = normalizeSettings(raw);
  syncCustomFields(baseSettings);
  selectedMode = baseSettings.connection_mode;
  updateModePanels(selectedMode);
  applySavedInterface(baseSettings);
  updateDirty();
}

async function refreshCustomFromSettings() {
  const raw = await invokeRaw('get_settings');
  if (!raw) return;
  baseSettings = normalizeSettings(raw);
  syncCustomFields(baseSettings);
}

async function saveSettings(event) {
  event?.preventDefault();
  if (!baseSettings || savingSettings) return;
  const values = readFormValues();
  const before = formSignature(values);
  if (before === formSignature(pickForm(baseSettings))) return;

  const interval = Math.min(60, Math.max(5, values.refresh_interval_secs || 10));
  $('input-interval').value = String(interval);
  values.refresh_interval_secs = interval;

  savingSettings = true;
  updateDirty();
  const res = await invokeRaw('save_settings', { settings: { ...baseSettings, ...values } });
  savingSettings = false;
  if (!res) {
    updateDirty();
    return;
  }
  if (!res.ok) {
    showToast(res.message || t('error.status_unavailable'), true);
    updateDirty();
    return;
  }
  showToast(t('done.save_settings'));
  const raw = await invokeRaw('get_settings');
  if (raw) {
    baseSettings = normalizeSettings(raw);
    syncCustomFields(baseSettings);
    applySavedInterface(baseSettings);
  }
  updateDirty();
  await loadStatus();
}

function resetSettings() {
  if (!baseSettings) return;
  applySavedInterface(baseSettings);
  updateDirty();
}

function onFormChange(event) {
  const target = event.target;
  if (!target) return;
  if (target.id === 'select-theme') applyTheme($('select-theme').value);
  if (target.id === 'select-language') applyLanguage($('select-language').value);
  if (target.id === 'toggle-animations') applyAnimations($('toggle-animations').checked);
  updateDirty();
}

// ---------------------------------------------------------------------------
// Aksi backend
// ---------------------------------------------------------------------------

function setButtonBusy(btn, busy) {
  if (!btn) return;
  btn.disabled = busy;
  btn.classList.toggle('is-busy', busy);
}

async function runSimple(command, btn) {
  if (inFlightCommands.has(command)) return;
  inFlightCommands.add(command);
  setButtonBusy(btn, true);
  const res = await invokeRaw(command);
  inFlightCommands.delete(command);
  setButtonBusy(btn, false);
  if (res) reportResult(res, command);
  await loadStatus();
}

async function runOpButton(btn) {
  const op = btn.dataset.op;
  const command = OP_COMMANDS[op];
  if (!command || inFlightOps.has(op)) return;
  inFlightOps.add(op);
  applyActionStates();
  const res = await invokeRaw(command);
  inFlightOps.delete(op);
  if (res) reportResult(res, command);
  applyActionStates();
  await loadStatus();
}

let switchingMode = false;

async function switchMode(mode) {
  if (!['warp', 'tor', 'custom'].includes(mode)) return;
  const active = status ? String(status.mode).toLowerCase() : null;
  if (mode === active) {
    selectedMode = mode;
    updateModePanels(mode);
    return;
  }
  if (switchingMode) return;
  switchingMode = true;
  document.querySelectorAll('.mode-card').forEach((card) => {
    card.disabled = true;
  });
  const res = await invokeRaw('switch_mode', { mode });
  switchingMode = false;
  document.querySelectorAll('.mode-card').forEach((card) => {
    card.disabled = false;
  });
  if (res) {
    if (res.ok) {
      showToast(t('done.switch_mode', { mode: modeName(mode) }));
      selectedMode = mode;
      if (baseSettings) baseSettings.connection_mode = mode;
      updateModePanels(mode);
    } else {
      showToast(res.message || t('error.status_unavailable'), true);
    }
  }
  await loadStatus();
  if (!res || !res.ok) {
    selectedMode = status ? String(status.mode).toLowerCase() : 'warp';
    updateModePanels(selectedMode);
  }
}

async function toggleService(kind, desired) {
  const activeKey = kind === 'keeper' ? 'keeper_active' : 'guard_active';
  if (!status) {
    showToast(t('error.status_unavailable'), true);
    syncServiceToggles();
    return;
  }
  const current = !!status[activeKey];
  if (desired === current) return;
  const command = `${desired ? 'start' : 'stop'}_${kind}`;
  if (inFlightOps.has(command)) return;
  inFlightOps.add(command);
  applyActionStates();
  const res = await invokeRaw(command);
  inFlightOps.delete(command);
  if (res) reportResult(res, command);
  applyActionStates();
  await loadStatus();
}

function syncServiceToggles() {
  if (!status) return;
  ['toggle-keeper', 'toggle-keeper-page'].forEach((id) => {
    const el = $(id);
    if (el) el.checked = !!status.keeper_active;
  });
  ['toggle-guard', 'toggle-guard-page'].forEach((id) => {
    const el = $(id);
    if (el) el.checked = !!status.guard_active;
  });
}

async function saveCustomProxy() {
  if (inFlightCommands.has('save_custom_proxy')) return;
  inFlightCommands.add('save_custom_proxy');
  const btn = $('btn-save-custom');
  setButtonBusy(btn, true);
  const res = await invokeRaw('save_custom_proxy', {
    kind: $('select-custom-type').value,
    proxies: $('custom-proxies').value,
  });
  inFlightCommands.delete('save_custom_proxy');
  setButtonBusy(btn, false);
  if (res && reportResult(res, 'save_custom_proxy')) {
    await refreshCustomFromSettings();
    selectedMode = 'custom';
    updateModePanels(selectedMode);
  }
  await loadStatus();
}

async function importCustomProxy() {
  if (inFlightCommands.has('import_custom_proxy')) return;
  const path = $('input-import-path').value.trim();
  if (!path) {
    showToast(t('toast.path_required'), true);
    $('input-import-path').focus();
    return;
  }
  inFlightCommands.add('import_custom_proxy');
  const btn = $('btn-import-custom');
  setButtonBusy(btn, true);
  const res = await invokeRaw('import_custom_proxy', { path });
  inFlightCommands.delete('import_custom_proxy');
  setButtonBusy(btn, false);
  if (res && reportResult(res, 'import_custom_proxy')) {
    await refreshCustomFromSettings();
    selectedMode = 'custom';
    updateModePanels(selectedMode);
  }
  await loadStatus();
}

async function createReport() {
  if (inFlightOps.has('build_report')) return;
  inFlightOps.add('build_report');
  applyActionStates();
  const path = $('input-report-path').value.trim();
  const res = await invokeRaw('create_report', { path: path || null });
  inFlightOps.delete('build_report');
  if (res) reportResult(res, 'create_report');
  applyActionStates();
  await loadStatus();
}

// ---------------------------------------------------------------------------
// Modal keluar sepenuhnya
// ---------------------------------------------------------------------------

let lastFocusBeforeModal = null;

function openQuitModal() {
  const modal = $('quit-modal');
  lastFocusBeforeModal = document.activeElement;
  modal.hidden = false;
  $('btn-quit-full').setAttribute('aria-expanded', 'true');
  $('quit-cancel').focus();
}

function closeQuitModal() {
  const modal = $('quit-modal');
  if (modal.hidden) return;
  modal.hidden = true;
  $('btn-quit-full').setAttribute('aria-expanded', 'false');
  const target =
    lastFocusBeforeModal && lastFocusBeforeModal !== document.body && lastFocusBeforeModal.isConnected
      ? lastFocusBeforeModal
      : $('btn-quit-full');
  if (typeof target.focus === 'function') target.focus();
  lastFocusBeforeModal = null;
}

function trapModalFocus(event) {
  const modal = $('quit-modal');
  const dialog = modal.querySelector('.modal');
  const focusables = Array.from(dialog.querySelectorAll('button:not([disabled])'));
  if (!focusables.length) return;
  const first = focusables[0];
  const last = focusables[focusables.length - 1];
  const active = document.activeElement;
  if (event.shiftKey) {
    if (active === first || !dialog.contains(active)) {
      event.preventDefault();
      last.focus();
    }
  } else if (active === last || !dialog.contains(active)) {
    event.preventDefault();
    first.focus();
  }
}

async function confirmQuit() {
  const btn = $('quit-confirm');
  if (btn.disabled) return;
  btn.disabled = true;
  btn.classList.add('is-busy');
  btn.textContent = t('quit.working');
  try {
    await invoke('quit_application');
  } catch (err) {
    btn.disabled = false;
    btn.classList.remove('is-busy');
    applyStaticTranslations();
    showToast(String(err?.message || err), true);
  }
}

// ---------------------------------------------------------------------------
// Pencarian: event
// ---------------------------------------------------------------------------

function onSearchKeydown(event) {
  const input = $('global-search');
  if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
    if (!searchResults.length) return;
    event.preventDefault();
    const delta = event.key === 'ArrowDown' ? 1 : -1;
    const next = (searchActive + delta + searchResults.length) % searchResults.length;
    highlightSearch(next);
    $(`search-result-${next}`)?.scrollIntoView({ block: 'nearest' });
  } else if (event.key === 'Enter') {
    if (searchResults.length) {
      event.preventDefault();
      activateSearch(searchActive >= 0 ? searchActive : 0);
    }
  } else if (event.key === 'Escape') {
    event.preventDefault();
    event.stopPropagation();
    closeSearch();
    input.blur();
  } else if (event.key === 'Tab') {
    closeSearch();
  }
}

// ---------------------------------------------------------------------------
// Binding dan inisialisasi
// ---------------------------------------------------------------------------

function bindEvents() {
  document.querySelectorAll('.nav-item').forEach((btn) => {
    btn.addEventListener('click', () => showView(btn.dataset.view));
  });

  $('btn-refresh').addEventListener('click', async () => {
    const btn = $('btn-refresh');
    if (btn.classList.contains('is-busy')) return;
    btn.classList.add('is-busy');
    await loadStatus(true);
    btn.classList.remove('is-busy');
  });

  const searchInput = $('global-search');
  searchInput.addEventListener('input', runSearch);
  searchInput.addEventListener('focus', () => {
    if (searchInput.value.trim()) runSearch();
  });
  searchInput.addEventListener('keydown', onSearchKeydown);
  document.addEventListener('click', (event) => {
    if (!$('search-wrap').contains(event.target)) closeSearch();
  });

  // Mode koneksi
  document.querySelectorAll('.mode-card').forEach((card) => {
    card.addEventListener('click', () => switchMode(card.dataset.mode));
  });
  $('mode-grid').addEventListener('keydown', (event) => {
    const keys = ['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown'];
    if (!keys.includes(event.key)) return;
    const order = ['warp', 'tor', 'custom'];
    const current = order.indexOf(event.target?.dataset?.mode);
    if (current < 0) return;
    event.preventDefault();
    const delta = event.key === 'ArrowRight' || event.key === 'ArrowDown' ? 1 : -1;
    const nextMode = order[(current + delta + order.length) % order.length];
    const nextCard = $(`mode-${nextMode}`);
    nextCard?.focus();
    switchMode(nextMode);
  });

  // Layanan
  ['toggle-keeper', 'toggle-keeper-page'].forEach((id) => {
    $(id)?.addEventListener('change', (event) => toggleService('keeper', event.target.checked));
  });
  ['toggle-guard', 'toggle-guard-page'].forEach((id) => {
    $(id)?.addEventListener('change', (event) => toggleService('guard', event.target.checked));
  });

  // Aksi data-op
  document.querySelectorAll('[data-op]').forEach((btn) => {
    if (btn.id === 'btn-create-report') return;
    btn.addEventListener('click', () => runOpButton(btn));
  });

  // Tombol khusus
  $('btn-open-opencode').addEventListener('click', (event) => {
    runSimple('launch_opencode', event.currentTarget);
  });
  $('btn-tor-new-ip').addEventListener('click', (event) => {
    runSimple('tor_new_ip', event.currentTarget);
  });
  $('btn-next-custom').addEventListener('click', (event) => {
    runSimple('next_custom_proxy', event.currentTarget);
  });
  $('btn-save-custom').addEventListener('click', saveCustomProxy);
  $('btn-import-custom').addEventListener('click', importCustomProxy);
  $('btn-create-report').addEventListener('click', createReport);

  // Pengaturan
  $('settings-form').addEventListener('submit', saveSettings);
  $('settings-form').addEventListener('input', onFormChange);
  $('settings-form').addEventListener('change', onFormChange);
  $('btn-reset-settings').addEventListener('click', resetSettings);

  // Modal keluar
  $('btn-quit-full').addEventListener('click', openQuitModal);
  $('quit-cancel').addEventListener('click', closeQuitModal);
  $('quit-confirm').addEventListener('click', confirmQuit);
  $('quit-modal').addEventListener('click', (event) => {
    if (event.target === $('quit-modal')) closeQuitModal();
  });
  $('btn-quit-full').setAttribute('aria-haspopup', 'dialog');
  $('btn-quit-full').setAttribute('aria-controls', 'quit-modal');
  $('btn-quit-full').setAttribute('aria-expanded', 'false');

  // Keyboard global
  document.addEventListener('keydown', (event) => {
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'k') {
      event.preventDefault();
      if (!$('quit-modal').hidden) closeQuitModal();
      searchInput.focus();
      searchInput.select();
      return;
    }
    if (!$('quit-modal').hidden) {
      if (event.key === 'Escape') {
        event.preventDefault();
        closeQuitModal();
      } else if (event.key === 'Tab') {
        trapModalFocus(event);
      }
    }
  });

  // Tema sistem berubah
  const onSchemeChange = () => {
    if ($('select-theme').value === 'system') applyTheme('system');
    else if (baseSettings) applyTheme($('select-theme').value);
  };
  if (typeof prefersLight.addEventListener === 'function') {
    prefersLight.addEventListener('change', onSchemeChange);
  } else if (typeof prefersLight.addListener === 'function') {
    prefersLight.addListener(onSchemeChange);
  }

  document.addEventListener('visibilitychange', () => {
    if (!document.hidden) loadStatus();
  });
}

async function init() {
  applyLanguage('auto');
  showView('overview');
  bindEvents();
  await loadSettings();
  await loadStatus(true);
  setInterval(() => loadStatus(), 2000);
}

init();
