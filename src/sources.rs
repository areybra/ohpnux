//! Pembaca data openhop lokal dan implementasi `Backend` nyata.

use crate::commands::{self, CommandContext, CommandResult};
use crate::config::{LaunchPlan, TerminalKind};
use crate::egress::{PROXY_PORT, TOR_HOST, TOR_PORT};
use crate::model::{
    CheckLevel, CommandKind, ConnectionInfo, ConnectionMode, DoctorCheck, DoctorError,
    DoctorReport, EgressMode, EgressStatus, GuardState, LogTail, ServiceState, Services, Settings,
    Snapshot, TokenStats, TorStatus, WarpStatus,
};
use crate::proxy::{self, EgressRuntime};
use crate::report::ReportData;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const LOG_TAIL_LINES: usize = 500;
pub const TOKEN_STATS_CACHE_SECONDS: u64 = 60;

/// Lokasi file dan folder data openhop.
#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct Paths {
    pub home: PathBuf,
    pub xdg_data_home: PathBuf,
    pub opencode_data_dir: PathBuf,
    pub openhop_home: PathBuf,
    pub guard_dir: PathBuf,
    pub state_file: PathBuf,
    pub guard_log: PathBuf,
    pub opencode_log: PathBuf,
    pub scripts_dir: PathBuf,
    pub doctor_script: PathBuf,
    pub hop_script: PathBuf,
}

impl Paths {
    pub fn from_env() -> Self {
        let home = PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into()));
        let data_home = std::env::var("XDG_DATA_HOME")
            .ok()
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".local/share"));
        let openhop_home = std::env::var("OPENHOP_HOME")
            .ok()
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| data_home.join("opencode-unlimited"));
        let scripts_dir = resolve_scripts_dir(&openhop_home);
        Self::with_scripts_dir(home, data_home, openhop_home, scripts_dir)
    }

    pub fn new(home: PathBuf, xdg_data_home: PathBuf, openhop_home: PathBuf) -> Self {
        let scripts_dir = openhop_home.join("scripts");
        Self::with_scripts_dir(home, xdg_data_home, openhop_home, scripts_dir)
    }

    fn with_scripts_dir(
        home: PathBuf,
        xdg_data_home: PathBuf,
        openhop_home: PathBuf,
        scripts_dir: PathBuf,
    ) -> Self {
        let guard_dir = openhop_home.join("guard");
        Self {
            state_file: guard_dir.join("state.json"),
            guard_log: guard_dir.join("guard.log"),
            opencode_data_dir: xdg_data_home.join("opencode"),
            opencode_log: xdg_data_home.join("opencode/log/opencode.log"),
            doctor_script: scripts_dir.join("doctor.sh"),
            hop_script: scripts_dir.join("zen-hop.sh"),
            guard_dir,
            scripts_dir,
            openhop_home,
            xdg_data_home,
            home,
        }
    }
}

/// Cari folder skrip backend: pakai folder data pengguna, lalu folder sistem
/// yang dipasang paket .deb.
fn resolve_scripts_dir(openhop_home: &Path) -> PathBuf {
    let user_scripts = openhop_home.join("scripts");
    if user_scripts.join("doctor.sh").exists() || user_scripts.join("zen-hop.sh").exists() {
        return user_scripts;
    }
    for candidate in [
        "/usr/lib/opencode-unlimited/scripts",
        "/usr/local/lib/opencode-unlimited/scripts",
    ] {
        let dir = PathBuf::from(candidate);
        if dir.join("doctor.sh").exists() || dir.join("zen-hop.sh").exists() {
            return dir;
        }
    }
    user_scripts
}

/// Hapus kode escape ANSI (warna) dari keluaran perintah.
pub fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if matches!(chars.peek(), Some('[')) {
                chars.next();
                for ch in chars.by_ref() {
                    if ch.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Ambil sejumlah baris terakhir dari teks.
pub fn tail_text(text: &str, max_lines: usize) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(max_lines);
    lines[start..].iter().map(|s| s.to_string()).collect()
}

/// Baca bagian akhir file tanpa memuat seluruh file raksasa.
pub fn tail_file(path: &Path, max_lines: usize) -> Result<Vec<String>, String> {
    const MAX_READ: u64 = 8 * 1024 * 1024;
    let mut file = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let len = file.metadata().map(|m| m.len()).unwrap_or(0);
    let from = len.saturating_sub(MAX_READ);
    if from > 0 {
        file.seek(SeekFrom::Start(from))
            .map_err(|e| format!("{}: {e}", path.display()))?;
    }
    let mut buf = Vec::new();
    file.read_to_end(&mut buf)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let text = String::from_utf8_lossy(&buf);
    let text = if from > 0 {
        // Baris pertama pada potongan bisa terputus di tengah; buang.
        match text.split_once('\n') {
            Some((_, rest)) => rest,
            None => "",
        }
    } else {
        text.as_ref()
    };
    Ok(tail_text(text, max_lines))
}

/// Uraikan keluaran `opencode-unlimited-doctor`.
pub fn parse_doctor(raw: &str, checked_at: i64) -> DoctorReport {
    let clean = strip_ansi(raw);
    let mut checks = Vec::new();
    let mut rotations = None;
    let mut used_up = None;
    for line in clean.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix('✓') {
            checks.push(DoctorCheck {
                level: CheckLevel::Pass,
                text: rest.trim().to_string(),
            });
        } else if let Some(rest) = t.strip_prefix('✗') {
            checks.push(DoctorCheck {
                level: CheckLevel::Fail,
                text: rest.trim().to_string(),
            });
        } else if let Some(rest) = t.strip_prefix('!') {
            checks.push(DoctorCheck {
                level: CheckLevel::Warn,
                text: rest.trim().to_string(),
            });
        } else if let Some(rest) = t.strip_prefix("rotations so far:") {
            let body = rest.trim();
            if let Some((first, _)) = body.split_once('·') {
                rotations = first.trim().parse::<u64>().ok();
            } else {
                rotations = body.trim().parse::<u64>().ok();
            }
            if let Some((_, last)) = body.rsplit_once(':') {
                used_up = last.trim().parse::<usize>().ok();
            }
        } else if t.starts_with("guard state unreadable") {
            checks.push(DoctorCheck {
                level: CheckLevel::Info,
                text: t.to_string(),
            });
        }
    }
    DoctorReport {
        raw: clean,
        checks,
        rotations,
        used_up,
        checked_at,
    }
}

pub fn parse_warp_status(output: &str) -> WarpStatus {
    WarpStatus::parse_status(output)
}

/// Uraikan `warp-cli settings` menjadi mode dan protokol.
pub fn parse_warp_settings(output: &str) -> (ConnectionMode, String) {
    ConnectionMode::parse_settings(output)
}

pub fn read_guard_state(paths: &Paths) -> Result<GuardState, String> {
    match std::fs::read_to_string(&paths.state_file) {
        Ok(text) => GuardState::parse(&text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(format!(
            "state.json tidak ditemukan ({})",
            paths.state_file.display()
        )),
        Err(e) => Err(format!("state.json tidak dapat dibaca: {e}")),
    }
}

pub fn read_log_tail(path: &Path, max_lines: usize) -> LogTail {
    match tail_file(path, max_lines) {
        Ok(lines) => LogTail { lines, error: None },
        Err(e) => LogTail {
            lines: Vec::new(),
            error: Some(e),
        },
    }
}

pub fn command_output_or(result: &CommandResult) -> Option<String> {
    let mut text = String::new();
    if !result.stdout.trim().is_empty() {
        text.push_str(result.stdout.trim());
    }
    if !result.stderr.trim().is_empty() {
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(result.stderr.trim());
    }
    if text.is_empty() { None } else { Some(text) }
}

/// Pilih basis data OpenCode yang terakhir dipakai (`opencode*.db`).
pub fn opencode_db_path(dir: &Path) -> PathBuf {
    let default = dir.join("opencode.db");
    let mut best = default.clone();
    let mut best_t = std::time::SystemTime::UNIX_EPOCH;
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if !(name.starts_with("opencode") && name.ends_with(".db")) {
                continue;
            }
            if !path.is_file() {
                continue;
            }
            let mut mtime = entry
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
            let wal = path.with_file_name(format!("{name}-wal"));
            if let Ok(meta) = std::fs::metadata(&wal)
                && let Ok(modified) = meta.modified()
            {
                mtime = mtime.max(modified);
            }
            if mtime >= best_t {
                best = path;
                best_t = mtime;
            }
        }
    }
    best
}

/// Baca total pemakaian token dari basis data sesi OpenCode. Tidak pernah panik.
pub fn token_stats_from_db(path: &Path) -> TokenStats {
    if !path.is_file() {
        return TokenStats::default();
    }
    let flags =
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let Ok(conn) = rusqlite::Connection::open_with_flags(path, flags) else {
        return TokenStats::default();
    };
    let _ = conn.busy_timeout(Duration::from_millis(1000));
    let query = "SELECT COUNT(*), COUNT(DISTINCT project_id), \
        COALESCE(SUM(tokens_input), 0), COALESCE(SUM(tokens_output), 0), \
        COALESCE(SUM(tokens_cache_read), 0), COALESCE(SUM(tokens_cache_write), 0), \
        COALESCE(SUM(tokens_reasoning), 0), COALESCE(SUM(cost), 0), MAX(time_updated) \
        FROM session_v2";
    let row: Result<(i64, i64, i64, i64, i64, i64, i64, f64, Option<i64>), _> =
        conn.query_row(query, [], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
                r.get(8)?,
            ))
        });
    let Ok((sessions, projects, input, output, cache_read, cache_write, reasoning, cost, updated)) =
        row
    else {
        return TokenStats::default();
    };
    if sessions <= 0 {
        return TokenStats::default();
    }
    let mut updated_s = updated.unwrap_or(0);
    if updated_s > 10_000_000_000 {
        updated_s /= 1000;
    }
    let round4 = |v: f64| (v * 10_000.0).round() / 10_000.0;
    TokenStats {
        available: true,
        sessions: sessions.max(0) as u64,
        projects: projects.max(0) as u64,
        input: input.max(0) as u64,
        output: output.max(0) as u64,
        cache_read: cache_read.max(0) as u64,
        cache_write: cache_write.max(0) as u64,
        reasoning: reasoning.max(0) as u64,
        cost: round4(cost),
        updated_at: updated_s.max(0),
    }
}

/// Implementasi backend yang membaca mesin ini.
pub struct RealBackend {
    pub ctx: CommandContext,
    pub paths: Paths,
    pub runtime: Option<Arc<EgressRuntime>>,
    last_probe: Mutex<Option<Instant>>,
    token_cache: Mutex<Option<(Instant, TokenStats)>>,
}

impl RealBackend {
    pub fn from_env(runtime: Arc<EgressRuntime>) -> Self {
        let paths = Paths::from_env();
        let mut ctx = CommandContext::from_env();
        ctx.home = paths.home.clone();
        ctx.hop_script = paths.hop_script.clone();
        let public_doctor = paths.home.join(".local/bin/opencode-unlimited-doctor");
        ctx.doctor_bin = if public_doctor.exists() {
            public_doctor
        } else {
            paths.doctor_script.clone()
        };
        Self {
            ctx,
            paths,
            runtime: Some(runtime),
            last_probe: Mutex::new(None),
            token_cache: Mutex::new(None),
        }
    }

    /// Baca token dengan cache 60 detik.
    pub fn cached_token_stats(&self) -> TokenStats {
        let mut cache = self.token_cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((at, stats)) = cache.as_ref()
            && at.elapsed() < Duration::from_secs(TOKEN_STATS_CACHE_SECONDS)
        {
            return stats.clone();
        }
        let path = opencode_db_path(&self.paths.opencode_data_dir);
        let stats = token_stats_from_db(&path);
        *cache = Some((Instant::now(), stats.clone()));
        stats
    }

    /// Susun status egress dari runtime bersama, status Tor nyata, dan probe IP
    /// (maksimal sekali per 15 detik di mode Tor/kustom).
    fn compute_egress(&self) -> EgressStatus {
        let Some(rt) = &self.runtime else {
            return EgressStatus::default();
        };
        let tor = proxy::check_tor_status(TOR_HOST, TOR_PORT);
        rt.set_tor_status(tor);
        let mode = rt.mode();
        if mode == EgressMode::Warp {
            rt.set_probe_ip(None);
            *self.last_probe.lock().unwrap_or_else(|e| e.into_inner()) = None;
        } else if rt.snapshot().proxy_listening {
            let due = {
                let last = *self.last_probe.lock().unwrap_or_else(|e| e.into_inner());
                proxy::probe_due(last)
            };
            if due {
                let ip = proxy::probe_egress_ip(PROXY_PORT);
                rt.set_probe_ip(ip);
                *self.last_probe.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
            }
        } else {
            rt.set_probe_ip(None);
        }
        rt.snapshot()
    }

    pub fn quick_snapshot(&self, include_logs: bool) -> Snapshot {
        let now = crate::util::now_ts();
        if !self.installed() {
            return Snapshot {
                fetched_at: now,
                installed: false,
                guard_state: Err("openhop belum terpasang".into()),
                ..Snapshot::default()
            };
        }

        let guard_state = read_guard_state(&self.paths);

        // Perintah status dijalankan paralel agar snapshot cepat tetap singkat.
        let (keeper, guard, warp_status, warp_settings) = std::thread::scope(|scope| {
            let keeper =
                scope.spawn(|| commands::run_status(&commands::is_active_spec(&self.ctx, false)));
            let guard =
                scope.spawn(|| commands::run_status(&commands::is_active_spec(&self.ctx, true)));
            let warp_status =
                scope.spawn(|| commands::run_status(&commands::warp_status_spec(&self.ctx)));
            let warp_settings =
                scope.spawn(|| commands::run_status(&commands::warp_settings_spec(&self.ctx)));
            (
                keeper.join().unwrap_or_default(),
                guard.join().unwrap_or_default(),
                warp_status.join().unwrap_or_default(),
                warp_settings.join().unwrap_or_default(),
            )
        });

        let services = Services {
            keeper: ServiceState::parse(&keeper.stdout),
            guard: ServiceState::parse(&guard.stdout),
        };
        let warp_text = command_output_or(&warp_status).unwrap_or_default();
        let warp = parse_warp_status(&warp_text);
        let settings_text = command_output_or(&warp_settings).unwrap_or_default();
        let (mode, protocol) = parse_warp_settings(&settings_text);

        let egress_ip = guard_state
            .as_ref()
            .ok()
            .map(|s| s.current.trim().to_string())
            .filter(|s| !s.is_empty());

        let (guard_log, opencode_log) = if include_logs {
            (
                read_log_tail(&self.paths.guard_log, LOG_TAIL_LINES),
                read_log_tail(&self.paths.opencode_log, LOG_TAIL_LINES),
            )
        } else {
            (LogTail::default(), LogTail::default())
        };

        let egress = self.compute_egress();
        let tokens = self.cached_token_stats();

        Snapshot {
            fetched_at: now,
            installed: true,
            guard_state,
            services,
            connection: ConnectionInfo {
                mode,
                warp_status: warp,
                protocol,
                egress_ip,
                warp_verified: false,
            },
            guard_log,
            opencode_log,
            doctor: None,
            doctor_running: false,
            doctor_error: None,
            egress,
            tokens,
        }
    }

    fn system_info(&self, snapshot: &Snapshot) -> String {
        use std::fmt::Write as _;
        let mut out = String::new();
        let now = chrono::Local::now();
        let _ = writeln!(out, "generated_at: {}", now.format("%Y-%m-%dT%H:%M:%S%:z"));
        let os_name = std::fs::read_to_string("/etc/os-release")
            .ok()
            .and_then(|text| {
                text.lines().find_map(|line| {
                    line.strip_prefix("PRETTY_NAME=")
                        .map(|v| v.trim().trim_matches('"').to_string())
                })
            })
            .unwrap_or_else(|| "tidak diketahui".into());
        let _ = writeln!(out, "os: {os_name}");
        let kernel = std::fs::read_to_string("/proc/sys/kernel/osrelease")
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|_| "tidak diketahui".into());
        let _ = writeln!(out, "kernel: {kernel} ({})", std::env::consts::ARCH);
        let _ = writeln!(out);
        let _ = writeln!(out, "[snapshot]");
        let _ = writeln!(out, "openhop_home: {}", self.paths.openhop_home.display());
        let _ = writeln!(out, "keeper: {:?}", snapshot.services.keeper);
        let _ = writeln!(out, "guard: {:?}", snapshot.services.guard);
        let _ = writeln!(out, "warp_status: {:?}", snapshot.connection.warp_status);
        let _ = writeln!(out, "connection_mode: {:?}", snapshot.connection.mode);
        let _ = writeln!(out, "tunnel_protocol: {}", snapshot.connection.protocol);
        let _ = writeln!(
            out,
            "egress_ip: {}",
            snapshot.connection.egress_ip.as_deref().unwrap_or("-")
        );
        let _ = writeln!(out, "egress_mode: {:?}", snapshot.egress.mode);
        let _ = writeln!(out, "proxy_listening: {}", snapshot.egress.proxy_listening);
        let _ = writeln!(out, "tor_status: {:?}", snapshot.egress.tor);
        let _ = writeln!(out, "custom_proxy_count: {}", snapshot.egress.custom.count);
        let _ = writeln!(
            out,
            "custom_proxy_active: {}",
            snapshot.egress.custom.label.as_deref().unwrap_or("-")
        );
        match &snapshot.guard_state {
            Ok(state) => {
                let _ = writeln!(out, "guard_state: ok");
                let _ = writeln!(out, "hops: {}", state.hops);
                let _ = writeln!(out, "failed_hops: {}", state.failed_hops);
                let _ = writeln!(out, "used_up: {}", state.used_up_count());
                let _ = writeln!(out, "backoff_until: {}", state.backoff_until);
                let _ = writeln!(out, "current: {}", state.current);
            }
            Err(e) => {
                let _ = writeln!(out, "guard_state: error ({e})");
            }
        }
        let _ = writeln!(out);
        let _ = writeln!(out, "[files]");
        let _ = writeln!(out, "state_file: {}", self.paths.state_file.display());
        let _ = writeln!(out, "guard_log: {}", self.paths.guard_log.display());
        let _ = writeln!(out, "opencode_log: {}", self.paths.opencode_log.display());
        out
    }
}

impl crate::sources::Backend for RealBackend {
    fn installed(&self) -> bool {
        self.paths.doctor_script.exists()
            || self.paths.hop_script.exists()
            || self.paths.state_file.exists()
            || self
                .paths
                .home
                .join(".local/bin/opencode-unlimited-doctor")
                .exists()
    }

    fn snapshot(&self, include_logs: bool) -> Snapshot {
        self.quick_snapshot(include_logs)
    }

    fn run_doctor(&self, cancel: &AtomicBool) -> Result<DoctorReport, DoctorError> {
        let spec = commands::spec_for(CommandKind::Doctor, &self.ctx);
        let result = commands::run_spec(&spec, Some(cancel));
        if result.canceled {
            return Err(DoctorError::Canceled);
        }
        if result.timed_out {
            return Err(DoctorError::TimedOut);
        }
        if let Some(err) = result.spawn_error {
            return Err(DoctorError::Spawn(err));
        }
        if result.exit_code != Some(0) {
            let detail = result.output();
            let detail = if detail.trim().is_empty() {
                format!("kode keluar {:?}", result.exit_code)
            } else {
                detail
            };
            return Err(DoctorError::Failed(detail));
        }
        Ok(parse_doctor(&result.stdout, crate::util::now_ts()))
    }

    fn run_command(&self, kind: CommandKind, cancel: &AtomicBool) -> CommandResult {
        let spec = commands::spec_for(kind, &self.ctx);
        commands::run_spec(&spec, Some(cancel))
    }

    fn report_data(&self, doctor: Option<&DoctorReport>) -> ReportData {
        let snapshot = self.quick_snapshot(false);
        let doctor_txt = match doctor {
            Some(report) => {
                let when = crate::util::format_epoch(report.checked_at, "%Y-%m-%d %H:%M:%S");
                format!(
                    "# checked_at: {when}\n# passed: {}, warn: {}, fail: {}\n\n{}",
                    report.count(CheckLevel::Pass),
                    report.count(CheckLevel::Warn),
                    report.count(CheckLevel::Fail),
                    report.raw
                )
            }
            None => format!(
                "{}\n",
                crate::i18n::t(crate::model::Language::Id, "report.doctor_missing")
            ),
        };
        let state_json = match std::fs::read_to_string(&self.paths.state_file) {
            Ok(text) => text,
            Err(e) => format!(
                "# state.json tidak dapat dibaca: {e} ({})\n",
                self.paths.state_file.display()
            ),
        };
        let guard_log = match tail_file(&self.paths.guard_log, LOG_TAIL_LINES) {
            Ok(lines) => {
                let mut text = lines.join("\n");
                text.push('\n');
                text
            }
            Err(e) => format!("# guard.log tidak dapat dibaca: {e}\n"),
        };
        let system_txt = self.system_info(&snapshot);
        let app_txt = format!(
            "app: {}\nversion: {}\napp_id: {}\ngenerated_at: {}\n",
            crate::model::APP_NAME,
            crate::model::APP_VERSION,
            crate::model::APP_ID,
            chrono::Local::now().format("%Y-%m-%dT%H:%M:%S%:z"),
        );
        let egress_txt = format!(
            "egress_mode: {:?}\nproxy_listening: {}\nproxy_error: {}\ntor_status: {:?}\ncustom_proxy_count: {}\ncustom_proxy_active: {}\negress_ip: {}\n",
            snapshot.egress.mode,
            snapshot.egress.proxy_listening,
            snapshot.egress.proxy_error.as_deref().unwrap_or("-"),
            snapshot.egress.tor,
            snapshot.egress.custom.count,
            snapshot.egress.custom.label.as_deref().unwrap_or("-"),
            snapshot.egress.egress_ip.as_deref().unwrap_or("-"),
        );
        ReportData {
            doctor_txt,
            state_json,
            guard_log,
            system_txt,
            app_txt,
            egress_txt,
        }
    }

    fn launch_opencode(&self, settings: &Settings) -> Result<(), String> {
        let plan = crate::config::launch_plan(settings, &self.ctx.home, &self.ctx.path_env)?;
        spawn_terminal(&plan)
    }

    fn manual_command(&self, kind: CommandKind) -> String {
        commands::manual_command(kind, &self.ctx)
    }

    fn token_stats(&self) -> TokenStats {
        self.cached_token_stats()
    }

    fn wait_socks_ready(&self) -> bool {
        matches!(
            proxy::check_tor_status(TOR_HOST, TOR_PORT),
            TorStatus::Running { .. }
        )
    }
}

/// Susun argumen terminal untuk rencana peluncuran.
pub fn terminal_args(plan: &LaunchPlan) -> Vec<String> {
    let wrapper = plan.wrapper.display().to_string();
    let workdir = plan.workdir.display().to_string();
    match plan.terminal_kind {
        TerminalKind::Xdg => vec![
            format!("--app-id={}", crate::model::APP_ID),
            "--title=OpenCode".to_string(),
            format!("--dir={workdir}"),
            "--".to_string(),
            wrapper,
        ],
        TerminalKind::Ptyxis => vec!["--new-window".into(), "--".into(), wrapper],
        TerminalKind::Kgx => vec!["--".into(), wrapper],
        TerminalKind::Gnome => vec!["--".into(), wrapper],
        TerminalKind::Konsole => vec!["-e".into(), wrapper],
        TerminalKind::Xfce => vec!["-x".into(), wrapper],
        TerminalKind::Kitty => vec![wrapper],
        TerminalKind::Alacritty => vec!["-e".into(), wrapper],
        TerminalKind::Wezterm => vec!["start".into(), "--".into(), wrapper],
        TerminalKind::Foot => vec![wrapper],
        TerminalKind::Xterm => vec!["-e".into(), wrapper],
    }
}

/// Jalankan terminal di latar. Proses di-`wait` oleh thread terpisah agar tidak jadi zombie.
pub fn spawn_terminal(plan: &LaunchPlan) -> Result<(), String> {
    let mut cmd = Command::new(&plan.terminal);
    cmd.args(terminal_args(plan))
        .current_dir(&plan.workdir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Gagal menjalankan {}: {e}", plan.terminal.display()))?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// Trait yang memisahkan data nyata dari data palsu untuk test.
pub trait Backend: Send + Sync {
    fn installed(&self) -> bool;
    fn snapshot(&self, include_logs: bool) -> Snapshot;
    fn run_doctor(&self, cancel: &AtomicBool) -> Result<DoctorReport, DoctorError>;
    fn run_command(&self, kind: CommandKind, cancel: &AtomicBool) -> CommandResult;
    fn report_data(&self, doctor: Option<&DoctorReport>) -> ReportData;
    fn launch_opencode(&self, settings: &Settings) -> Result<(), String>;
    fn manual_command(&self, kind: CommandKind) -> String;
    fn token_stats(&self) -> TokenStats;
    fn wait_socks_ready(&self) -> bool;
}

/// Apakah laporan doctor memuat kegagalan tunnel atau egress?
pub fn has_tunnel_or_egress_failure(report: &DoctorReport) -> bool {
    report.checks.iter().any(|check| {
        if check.level != CheckLevel::Fail {
            return false;
        }
        let text = check.text.to_ascii_lowercase();
        text.contains("warp")
            || text.contains("tunnel")
            || text.contains("egress")
            || text.contains("kill-switch")
            || text.contains("proxy")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIVE_DOCTOR: &str = "\n  =============================\n  openhop — doctor\n  =============================\n\n  \x1b[32m✓\x1b[0m keeper service (root)\n  \x1b[32m✓\x1b[0m warp tunnel: connected\n  \x1b[32m✓\x1b[0m isolated proxy mode active (port 40000 / SSH safe)\n  \x1b[32m✓\x1b[0m kill-switch disabled in proxy mode (protects SSH connection)\n  \x1b[32m✓\x1b[0m egress is cloudflare (warp verified): 2a09:bac5:3a1b:37f5::593:80\n  \x1b[32m✓\x1b[0m zen-guard service (user)\n    rotations so far: 204 · used-up /64s (until the daily reset): 48\n  \x1b[32m✓\x1b[0m opencode entry → lane\n\n  all good = work. something red = run the command next to it.\n\n";

    #[test]
    fn parses_live_doctor_output() {
        let report = parse_doctor(LIVE_DOCTOR, 100);
        assert_eq!(report.count(CheckLevel::Pass), 7);
        assert_eq!(report.count(CheckLevel::Warn), 0);
        assert_eq!(report.count(CheckLevel::Fail), 0);
        assert!(!report.has_fail());
        assert!(!report.has_warn());
        assert_eq!(report.rotations, Some(204));
        assert_eq!(report.used_up, Some(48));
        assert_eq!(
            report.egress_ip().as_deref(),
            Some("2a09:bac5:3a1b:37f5::593:80")
        );
        assert!(report.warp_verified());
        assert!(!report.raw.contains('\x1b'));
        assert_eq!(report.checked_at, 100);
        assert!(!has_tunnel_or_egress_failure(&report));
    }

    #[test]
    fn parses_warnings_failures_and_info() {
        let raw = "  ! opencode entry doesn't point at the lane\n  ✗ warp not connected — sudo systemctl restart opencode-unlimited-keeper\n  ✗ egress is NOT warp (1.2.3.4) — tunnel is lying, restart keeper\n    guard state unreadable: Expecting value\n";
        let report = parse_doctor(raw, 5);
        assert_eq!(report.count(CheckLevel::Warn), 1);
        assert_eq!(report.count(CheckLevel::Fail), 2);
        assert_eq!(report.count(CheckLevel::Info), 1);
        assert_eq!(report.total_checks(), 3);
        assert!(report.has_fail());
        assert!(report.has_warn());
        assert!(has_tunnel_or_egress_failure(&report));
        assert_eq!(
            report.first_problem().map(|c| c.text.as_str()),
            Some("warp not connected — sudo systemctl restart opencode-unlimited-keeper")
        );
        assert!(!report.warp_verified());
    }

    #[test]
    fn parses_warp_status_and_settings() {
        assert_eq!(
            parse_warp_status("Status update: Connected\nNetwork: healthy"),
            WarpStatus::Connected
        );
        assert_eq!(
            parse_warp_status("Status update: Disconnected"),
            WarpStatus::Disconnected
        );
        assert_eq!(
            parse_warp_status("Unable to connect to CloudflareWARP daemon"),
            WarpStatus::Unknown
        );

        let settings = "(consumer overrides)\tMode: WarpProxy on port 40000\n(consumer overrides)\tWARP tunnel protocol: MASQUE\n(not set)\tMASQUE Protocol Settings: \n";
        let (mode, protocol) = parse_warp_settings(settings);
        assert_eq!(mode, ConnectionMode::Proxy { port: 40000 });
        assert_eq!(protocol, "MASQUE");

        let (mode, protocol) = parse_warp_settings("Mode: Warp\nWARP tunnel protocol: WireGuard\n");
        assert_eq!(mode, ConnectionMode::Tunnel);
        assert_eq!(protocol, "WIREGUARD");

        let (mode, protocol) = parse_warp_settings("sembarang");
        assert_eq!(mode, ConnectionMode::Unknown);
        assert!(protocol.is_empty());
    }

    #[test]
    fn tails_text_and_files() {
        let text = "a\nb\nc\nd\n";
        assert_eq!(tail_text(text, 2), vec!["c", "d"]);
        assert_eq!(tail_text("a\nb", 10), vec!["a", "b"]);
        assert!(tail_text("", 5).is_empty());

        let dir = std::env::temp_dir().join(format!(
            "openhop-tail-{}-{}",
            std::process::id(),
            crate::util::now_ts_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.log");
        std::fs::write(&path, "satu\ndua\ntiga\n").unwrap();
        assert_eq!(tail_file(&path, 2).unwrap(), vec!["dua", "tiga"]);
        assert!(tail_file(&dir.join("hilang.log"), 2).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reads_guard_state_and_reports_errors() {
        let dir = std::env::temp_dir().join(format!(
            "openhop-state-{}-{}",
            std::process::id(),
            crate::util::now_ts_nanos()
        ));
        let paths = Paths::new(
            dir.clone(),
            dir.join(".local/share"),
            dir.join(".local/share/opencode-unlimited"),
        );
        assert!(read_guard_state(&paths).is_err());

        std::fs::create_dir_all(&paths.guard_dir).unwrap();
        let json = r#"{"blacklist":["a","b",""],"hops":5,"failed_hops":1,"backoff_until":0,"current":"2a09::1"}"#;
        std::fs::write(&paths.state_file, json).unwrap();
        let state = read_guard_state(&paths).unwrap();
        assert_eq!(state.hops, 5);
        assert_eq!(state.failed_hops, 1);
        assert_eq!(state.used_up_count(), 2);
        assert_eq!(state.current, "2a09::1");

        std::fs::write(&paths.state_file, "{rusak").unwrap();
        assert!(read_guard_state(&paths).unwrap_err().contains("state.json"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn terminal_arguments_for_each_kind() {
        let plan = LaunchPlan {
            terminal: PathBuf::from("/usr/bin/xdg-terminal-exec"),
            terminal_kind: TerminalKind::Xdg,
            wrapper: PathBuf::from("/home/u/.local/bin/opencode"),
            workdir: PathBuf::from("/home/u"),
        };
        let args = terminal_args(&plan);
        assert!(args.contains(&"--title=OpenCode".to_string()));
        assert!(args.contains(&"--dir=/home/u".to_string()));
        assert_eq!(args.last().unwrap(), "/home/u/.local/bin/opencode");
        assert!(args.contains(&"--".to_string()));
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "openhop-src-{tag}-{}-{}",
            std::process::id(),
            crate::util::now_ts_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn create_session_table(path: &Path) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        let conn = rusqlite::Connection::open(path).unwrap();
        conn.execute_batch(
            "CREATE TABLE session_v2 (
                project_id TEXT,
                tokens_input INTEGER,
                tokens_output INTEGER,
                tokens_cache_read INTEGER,
                tokens_cache_write INTEGER,
                tokens_reasoning INTEGER,
                cost REAL,
                time_updated INTEGER
            );",
        )
        .unwrap();
    }

    fn insert_session(
        path: &Path,
        project: &str,
        input: i64,
        output: i64,
        cache_read: i64,
        cache_write: i64,
        reasoning: i64,
        cost: f64,
        updated: i64,
    ) {
        let conn = rusqlite::Connection::open(path).unwrap();
        conn.execute(
            "INSERT INTO session_v2 (project_id, tokens_input, tokens_output, \
             tokens_cache_read, tokens_cache_write, tokens_reasoning, cost, time_updated) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            rusqlite::params![
                project,
                input,
                output,
                cache_read,
                cache_write,
                reasoning,
                cost,
                updated
            ],
        )
        .unwrap();
    }

    #[test]
    fn token_stats_from_db_sums_sessions_and_normalizes_time() {
        let dir = temp_dir("tokens");
        let db = dir.join("opencode.db");
        create_session_table(&db);
        insert_session(&db, "p1", 100, 40, 10, 5, 7, 0.123456, 1_700_000_000_000);
        insert_session(&db, "p2", 20, 10, 2, 1, 3, 0.0, 1_700_000_005_000);

        let stats = token_stats_from_db(&db);
        assert!(stats.available);
        assert_eq!(stats.sessions, 2);
        assert_eq!(stats.projects, 2);
        assert_eq!(stats.input, 120);
        assert_eq!(stats.output, 50);
        assert_eq!(stats.cache_read, 12);
        assert_eq!(stats.cache_write, 6);
        assert_eq!(stats.reasoning, 10);
        assert!((stats.cost - 0.1235).abs() < 1e-9, "{}", stats.cost);
        assert_eq!(stats.updated_at, 1_700_000_005);
        assert_eq!(stats.total(), 188);

        // Skala detik tidak dibagi lagi.
        let conn = rusqlite::Connection::open(&db).unwrap();
        conn.execute("UPDATE session_v2 SET time_updated = 1700000005", [])
            .unwrap();
        drop(conn);
        assert_eq!(token_stats_from_db(&db).updated_at, 1_700_000_005);

        // Tabel kosong, file rusak, tabel salah, dan file hilang → default.
        let conn = rusqlite::Connection::open(&db).unwrap();
        conn.execute("DELETE FROM session_v2", []).unwrap();
        drop(conn);
        assert_eq!(token_stats_from_db(&db), TokenStats::default());

        let corrupt = dir.join("corrupt.db");
        std::fs::write(&corrupt, "bukan sqlite").unwrap();
        assert_eq!(token_stats_from_db(&corrupt), TokenStats::default());

        let no_table = dir.join("notable.db");
        let conn = rusqlite::Connection::open(&no_table).unwrap();
        conn.execute("CREATE TABLE lain (x INTEGER)", []).unwrap();
        drop(conn);
        assert_eq!(token_stats_from_db(&no_table), TokenStats::default());
        assert_eq!(
            token_stats_from_db(&dir.join("missing.db")),
            TokenStats::default()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn opencode_db_path_prefers_newest_db_and_wal() {
        let dir = temp_dir("dbpath");
        assert_eq!(opencode_db_path(&dir), dir.join("opencode.db"));

        let write_with_time = |name: &str, secs: u64| -> PathBuf {
            let path = dir.join(name);
            std::fs::write(&path, b"x").unwrap();
            let file = std::fs::File::options().write(true).open(&path).unwrap();
            file.set_modified(std::time::UNIX_EPOCH + Duration::from_secs(secs))
                .unwrap();
            path
        };
        let default = write_with_time("opencode.db", 100);
        let newer = write_with_time("opencode-2.db", 200);
        write_with_time("other.db", 400);
        assert_eq!(opencode_db_path(&dir), newer);

        let wal = write_with_time("opencode.db-wal", 300);
        assert_eq!(opencode_db_path(&dir), default);
        assert!(wal.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cached_token_stats_reads_once_and_refreshes_after_expiry() {
        let dir = temp_dir("cache");
        let paths = Paths::new(dir.clone(), dir.join("data"), dir.join("openhop"));
        let db = paths.opencode_data_dir.join("opencode.db");
        create_session_table(&db);
        insert_session(&db, "p1", 10, 5, 1, 1, 0, 0.0, 1_700_000_000_000);
        let ctx = CommandContext {
            home: dir.clone(),
            xdg_config_home: dir.join("config"),
            xdg_data_home: dir.join("data"),
            xdg_state_home: dir.join("state"),
            xdg_cache_home: dir.join("cache"),
            xdg_runtime_dir: dir.join("run"),
            path_env: "/usr/bin:/bin".into(),
            doctor_bin: dir.join("doctor"),
            hop_script: dir.join("hop"),
            extra_ouc: Vec::new(),
            display: None,
            wayland_display: None,
            dbus_session_bus_address: None,
        };
        let backend = RealBackend {
            ctx,
            paths,
            runtime: None,
            last_probe: Mutex::new(None),
            token_cache: Mutex::new(None),
        };
        let first = backend.cached_token_stats();
        assert!(first.available);
        assert_eq!(first.sessions, 1);

        insert_session(&db, "p2", 20, 5, 0, 0, 0, 0.0, 1_700_000_001_000);
        assert_eq!(backend.token_stats(), first, "cache 60 dtk masih berlaku");

        {
            let mut cache = backend.token_cache.lock().unwrap();
            *cache = Some((
                Instant::now() - Duration::from_secs(TOKEN_STATS_CACHE_SECONDS + 1),
                first,
            ));
        }
        let refreshed = backend.token_stats();
        assert_eq!(refreshed.sessions, 2);
        assert_eq!(refreshed.input, 30);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn strip_ansi_removes_color_sequences() {
        assert_eq!(
            strip_ansi("\x1b[32m✓\x1b[0m ok \x1b[1;31m!\x1b[0m"),
            "✓ ok !"
        );
        assert_eq!(strip_ansi("polos"), "polos");
    }
}
