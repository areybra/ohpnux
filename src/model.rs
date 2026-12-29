//! Tipe data inti aplikasi dan aturan kesehatan.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const APP_NAME: &str = "openhop Control Center";
pub const APP_ID: &str = "openhop-control-center";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Health {
    Healthy,
    Warning,
    Critical,
}

impl Health {
    pub fn rank(self) -> u8 {
        match self {
            Health::Healthy => 0,
            Health::Warning => 1,
            Health::Critical => 2,
        }
    }

    pub fn worse(self, other: Health) -> Health {
        if other.rank() > self.rank() {
            other
        } else {
            self
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ServiceState {
    Active,
    Inactive,
    Failed,
    #[default]
    Unknown,
}

impl ServiceState {
    pub fn parse(text: &str) -> Self {
        match text.trim() {
            "active" => ServiceState::Active,
            "failed" => ServiceState::Failed,
            "inactive" | "activating" | "deactivating" => ServiceState::Inactive,
            _ => ServiceState::Unknown,
        }
    }

    pub fn is_active(self) -> bool {
        self == ServiceState::Active
    }

    #[allow(dead_code)]
    pub fn label_key(self) -> &'static str {
        match self {
            ServiceState::Active => "Aktif",
            ServiceState::Inactive => "Tidak aktif",
            ServiceState::Failed => "Gagal",
            ServiceState::Unknown => "Tidak diketahui",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Services {
    pub keeper: ServiceState,
    pub guard: ServiceState,
}

impl Default for Services {
    fn default() -> Self {
        Self {
            keeper: ServiceState::Unknown,
            guard: ServiceState::Unknown,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum WarpStatus {
    Connected,
    Disconnected,
    #[default]
    Unknown,
}

impl WarpStatus {
    pub fn parse_status(text: &str) -> Self {
        for line in text.lines() {
            let lower = line.to_ascii_lowercase();
            if lower.contains("status") || lower.contains("connected") {
                if lower.contains("disconnected") || lower.contains("not connected") {
                    return WarpStatus::Disconnected;
                }
                if lower.contains("connected") {
                    return WarpStatus::Connected;
                }
            }
        }
        WarpStatus::Unknown
    }

    pub fn is_connected(self) -> bool {
        self == WarpStatus::Connected
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ConnectionMode {
    Proxy {
        port: u16,
    },
    Tunnel,
    #[default]
    Unknown,
}

impl ConnectionMode {
    pub fn parse_settings(text: &str) -> (ConnectionMode, String) {
        let mut mode = ConnectionMode::Unknown;
        let mut protocol = String::new();
        for line in text.lines() {
            let lower = line.to_ascii_lowercase();
            if lower.contains("mode:") && !lower.contains("protocol") {
                let value = line.split_once("Mode:").map(|(_, v)| v).unwrap_or(line);
                let v = value.trim().to_ascii_lowercase();
                if v.contains("proxy") {
                    let port = value
                        .split_once("port")
                        .and_then(|(_, rest)| rest.split_whitespace().next())
                        .and_then(|p| p.parse::<u16>().ok())
                        .unwrap_or(40000);
                    mode = ConnectionMode::Proxy { port };
                } else if v.contains("warp") || v.contains("tunnel") {
                    mode = ConnectionMode::Tunnel;
                }
            }
            if lower.contains("tunnel protocol")
                && let Some((_, value)) = line.split_once(':')
            {
                let value = value.trim();
                if !value.is_empty() {
                    protocol = value.to_ascii_uppercase();
                }
            }
        }
        (mode, protocol)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ConnectionInfo {
    pub mode: ConnectionMode,
    pub warp_status: WarpStatus,
    pub protocol: String,
    pub egress_ip: Option<String>,
    pub warp_verified: bool,
}

impl Default for ConnectionInfo {
    fn default() -> Self {
        Self {
            mode: ConnectionMode::Unknown,
            warp_status: WarpStatus::Unknown,
            protocol: String::new(),
            egress_ip: None,
            warp_verified: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EgressMode {
    #[default]
    Warp,
    Tor,
    Custom,
}

impl EgressMode {
    pub fn as_str(self) -> &'static str {
        match self {
            EgressMode::Warp => "warp",
            EgressMode::Tor => "tor",
            EgressMode::Custom => "custom",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum TorStatus {
    Running {
        host: String,
        port: u16,
    },
    #[default]
    NotRunning,
    NotInstalled,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CustomStatus {
    pub count: usize,
    pub index: usize,
    pub label: Option<String>,
    pub valid: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EgressStatus {
    pub mode: EgressMode,
    pub proxy_listening: bool,
    pub proxy_error: Option<String>,
    pub tor: TorStatus,
    pub custom: CustomStatus,
    pub egress_ip: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TokenStats {
    pub available: bool,
    pub sessions: u64,
    pub projects: u64,
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    pub reasoning: u64,
    pub cost: f64,
    pub updated_at: i64,
}

impl TokenStats {
    pub fn total(&self) -> u64 {
        self.input
            .saturating_add(self.output)
            .saturating_add(self.cache_read)
            .saturating_add(self.cache_write)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IssueSeverity {
    Warn,
    Fail,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HealthIssue {
    pub severity: IssueSeverity,
    pub title: String,
    pub detail: String,
}

fn service_state_label(lang: Language, state: ServiceState) -> String {
    let key = match state {
        ServiceState::Active => "service.active",
        ServiceState::Inactive => "service.inactive",
        ServiceState::Failed => "service.failed",
        ServiceState::Unknown => "service.unknown",
    };
    crate::i18n::t(lang, key).to_string()
}

/// Daftar masalah aktif sesuai mode koneksi dan data yang tersedia.
pub fn health_issues(snap: &Snapshot, lang: Language) -> Vec<HealthIssue> {
    use crate::i18n::{t, tr};

    let mut out = Vec::new();
    match snap.egress.mode {
        EgressMode::Warp => {
            if let Some(doctor) = &snap.doctor {
                for check in &doctor.checks {
                    let severity = match check.level {
                        CheckLevel::Warn => IssueSeverity::Warn,
                        CheckLevel::Fail => IssueSeverity::Fail,
                        CheckLevel::Pass | CheckLevel::Info => continue,
                    };
                    let text = check.text.trim();
                    let (title, detail) = match text.split_once(" — ") {
                        Some((title, detail)) => (title.trim(), detail.trim()),
                        None => (text, ""),
                    };
                    out.push(HealthIssue {
                        severity,
                        title: title.to_string(),
                        detail: detail.to_string(),
                    });
                }
                return out;
            }

            if let Err(err) = &snap.guard_state {
                out.push(HealthIssue {
                    severity: IssueSeverity::Warn,
                    title: t(lang, "health.issue_guard_state").to_string(),
                    detail: err.clone(),
                });
            }
            if !snap.services.keeper.is_active() {
                out.push(HealthIssue {
                    severity: IssueSeverity::Fail,
                    title: tr(
                        lang,
                        "health.issue_service_inactive",
                        &[("service", "keeper")],
                    ),
                    detail: service_state_label(lang, snap.services.keeper),
                });
            }
            if !snap.services.guard.is_active() {
                out.push(HealthIssue {
                    severity: IssueSeverity::Fail,
                    title: tr(
                        lang,
                        "health.issue_service_inactive",
                        &[("service", "guard")],
                    ),
                    detail: service_state_label(lang, snap.services.guard),
                });
            }
            if !snap.connection.warp_status.is_connected() {
                out.push(HealthIssue {
                    severity: IssueSeverity::Fail,
                    title: t(lang, "health.issue_warp_down").to_string(),
                    detail: match snap.connection.warp_status {
                        WarpStatus::Disconnected => t(lang, "conn.warp_disconnected").to_string(),
                        WarpStatus::Unknown => t(lang, "conn.warp_unknown").to_string(),
                        WarpStatus::Connected => String::new(),
                    },
                });
            }
            if snap.connection.egress_ip.is_none() {
                out.push(HealthIssue {
                    severity: IssueSeverity::Fail,
                    title: t(lang, "health.issue_no_egress").to_string(),
                    detail: String::new(),
                });
            }
            if let Ok(state) = &snap.guard_state
                && (state.failed_hops > 0 || state.backoff_active(snap.fetched_at))
            {
                let mut parts = Vec::new();
                if state.failed_hops > 0 {
                    parts.push(tr(
                        lang,
                        "health.issue_hops_failed",
                        &[("count", &state.failed_hops.to_string())],
                    ));
                }
                if state.backoff_active(snap.fetched_at) {
                    parts.push(tr(
                        lang,
                        "health.issue_backoff",
                        &[("until", &state.backoff_until.to_string())],
                    ));
                }
                out.push(HealthIssue {
                    severity: IssueSeverity::Warn,
                    title: t(lang, "health.issue_hop_failed").to_string(),
                    detail: parts.join(" · "),
                });
            }
        }
        EgressMode::Tor | EgressMode::Custom => {
            if !snap.egress.proxy_listening {
                out.push(HealthIssue {
                    severity: IssueSeverity::Fail,
                    title: t(lang, "health.issue_proxy_down").to_string(),
                    detail: snap.egress.proxy_error.clone().unwrap_or_default(),
                });
            }
            match snap.egress.mode {
                EgressMode::Tor => match &snap.egress.tor {
                    TorStatus::Running { .. } => {}
                    TorStatus::NotInstalled => out.push(HealthIssue {
                        severity: IssueSeverity::Fail,
                        title: t(lang, "health.issue_tor_not_installed").to_string(),
                        detail: t(lang, "health.issue_tor_install_detail").to_string(),
                    }),
                    TorStatus::NotRunning => out.push(HealthIssue {
                        severity: IssueSeverity::Fail,
                        title: t(lang, "health.issue_tor_down").to_string(),
                        detail: t(lang, "health.issue_tor_down_detail").to_string(),
                    }),
                },
                EgressMode::Custom => {
                    if snap.egress.custom.count == 0 || !snap.egress.custom.valid {
                        out.push(HealthIssue {
                            severity: IssueSeverity::Fail,
                            title: t(lang, "health.issue_custom_invalid").to_string(),
                            detail: t(lang, "health.issue_custom_detail").to_string(),
                        });
                    }
                }
                EgressMode::Warp => {}
            }
        }
    }
    out
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GuardState {
    pub blacklist: Vec<String>,
    pub burnt_until: BTreeMap<String, i64>,
    pub offset: i64,
    pub last_hop: i64,
    pub last_ok_hop: i64,
    pub hops: u64,
    pub failed_hops: u64,
    pub backoff_until: i64,
    pub hop_counted: i64,
    pub current: String,
}

impl GuardState {
    pub fn parse(json: &str) -> Result<Self, String> {
        serde_json::from_str::<GuardState>(json).map_err(|e| format!("state.json: {e}"))
    }

    pub fn used_up_count(&self) -> usize {
        self.blacklist
            .iter()
            .filter(|x| !x.trim().is_empty())
            .count()
    }

    pub fn backoff_active(&self, now_ts: i64) -> bool {
        self.backoff_until > now_ts
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckLevel {
    Pass,
    Warn,
    Fail,
    Info,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DoctorCheck {
    pub level: CheckLevel,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct DoctorReport {
    pub raw: String,
    pub checks: Vec<DoctorCheck>,
    pub rotations: Option<u64>,
    pub used_up: Option<usize>,
    pub checked_at: i64,
}

impl DoctorReport {
    pub fn count(&self, level: CheckLevel) -> usize {
        self.checks.iter().filter(|c| c.level == level).count()
    }

    pub fn total_checks(&self) -> usize {
        self.checks
            .iter()
            .filter(|c| {
                matches!(
                    c.level,
                    CheckLevel::Pass | CheckLevel::Warn | CheckLevel::Fail
                )
            })
            .count()
    }

    pub fn passed_checks(&self) -> usize {
        self.count(CheckLevel::Pass)
    }

    pub fn has_fail(&self) -> bool {
        self.count(CheckLevel::Fail) > 0
    }

    pub fn has_warn(&self) -> bool {
        self.count(CheckLevel::Warn) > 0
    }

    pub fn egress_ip(&self) -> Option<String> {
        for check in &self.checks {
            let lower = check.text.to_ascii_lowercase();
            if lower.contains("egress")
                && let Some(ip) = extract_ip(&check.text)
            {
                return Some(ip);
            }
        }
        None
    }

    pub fn warp_verified(&self) -> bool {
        self.checks.iter().any(|c| {
            c.level == CheckLevel::Pass
                && c.text.to_ascii_lowercase().contains("egress is cloudflare")
        })
    }

    /// Ringkasan masalah pertama untuk pesan singkat di UI.
    pub fn first_problem(&self) -> Option<&DoctorCheck> {
        self.checks
            .iter()
            .find(|c| c.level == CheckLevel::Fail)
            .or_else(|| self.checks.iter().find(|c| c.level == CheckLevel::Warn))
    }
}

pub fn extract_ip(text: &str) -> Option<String> {
    for raw in text.split_whitespace() {
        let token = raw.trim_matches(|c: char| {
            matches!(c, '(' | ')' | '[' | ']' | ',' | ';' | '.' | ':' | '—' | '–')
        });
        let candidate = token.strip_suffix(':').unwrap_or(token);
        if candidate.parse::<std::net::IpAddr>().is_ok() {
            return Some(candidate.to_string());
        }
    }
    None
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct LogTail {
    pub lines: Vec<String>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct DoctorCache {
    pub report: Option<DoctorReport>,
    pub running: bool,
    pub error: Option<DoctorError>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DoctorError {
    TimedOut,
    Canceled,
    Spawn(String),
    Failed(String),
}

#[derive(Clone, Debug)]
pub struct Snapshot {
    pub fetched_at: i64,
    pub installed: bool,
    pub guard_state: Result<GuardState, String>,
    pub services: Services,
    pub connection: ConnectionInfo,
    pub guard_log: LogTail,
    pub opencode_log: LogTail,
    pub doctor: Option<DoctorReport>,
    pub doctor_running: bool,
    pub doctor_error: Option<DoctorError>,
    pub tokens: TokenStats,
    pub egress: EgressStatus,
}

impl Default for Snapshot {
    fn default() -> Self {
        Self {
            fetched_at: 0,
            installed: false,
            guard_state: Err("Belum ada data.".into()),
            services: Services::default(),
            connection: ConnectionInfo::default(),
            guard_log: LogTail::default(),
            opencode_log: LogTail::default(),
            doctor: None,
            doctor_running: false,
            doctor_error: None,
            tokens: TokenStats::default(),
            egress: EgressStatus::default(),
        }
    }
}

impl Snapshot {
    pub fn health(&self) -> Health {
        match self.egress.mode {
            EgressMode::Tor | EgressMode::Custom => {
                if health_issues(self, Language::Id)
                    .iter()
                    .any(|issue| issue.severity == IssueSeverity::Fail)
                {
                    Health::Critical
                } else {
                    Health::Healthy
                }
            }
            EgressMode::Warp => self.warp_health(),
        }
    }

    pub fn warp_health(&self) -> Health {
        let mut health = Health::Healthy;

        // Merah: service mati, WARP putus, atau doctor menemukan kegagalan.
        if !self.services.keeper.is_active()
            || !self.services.guard.is_active()
            || !self.connection.warp_status.is_connected()
        {
            health = health.worse(Health::Critical);
        }
        if let Some(doctor) = &self.doctor {
            if doctor.has_fail() {
                health = health.worse(Health::Critical);
            }
            if doctor.has_warn() {
                health = health.worse(Health::Warning);
            }
        }

        // Kuning: doctor error, state rusak, hop gagal, backoff.
        // Hasil doctor yang belum tersedia sendiri tidak memaksa peringatan —
        // kesehatan sebenarnya ditentukan layanan, WARP, dan pemeriksaan doctor.
        if self.doctor_error.is_some() {
            health = health.worse(Health::Warning);
        }
        if self.guard_state.is_err() {
            health = health.worse(Health::Warning);
        }
        if let Ok(state) = &self.guard_state
            && (state.failed_hops > 0 || state.backoff_active(self.fetched_at))
        {
            health = health.worse(Health::Warning);
        }
        health
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeSetting {
    #[default]
    System,
    Dark,
    Light,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LanguageSetting {
    #[default]
    Auto,
    Id,
    En,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Id,
    En,
}

fn default_refresh_interval() -> u64 {
    10
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub refresh_interval_secs: u64,
    pub opencode_wrapper: String,
    pub working_dir: String,
    pub terminal: String,
    pub theme: ThemeSetting,
    pub animations: bool,
    pub notify_critical: bool,
    pub start_hidden: bool,
    pub autostart: bool,
    pub language: LanguageSetting,
    pub connection_mode: EgressMode,
    pub custom_proxy_type: crate::egress::ProxyKind,
    pub custom_proxies: String,
    pub custom_proxy_index: usize,
}

impl Default for Settings {
    fn default() -> Self {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
        Self {
            refresh_interval_secs: default_refresh_interval(),
            opencode_wrapper: format!("{home}/.local/bin/opencode"),
            working_dir: home,
            terminal: String::new(),
            theme: ThemeSetting::System,
            animations: default_true(),
            notify_critical: default_true(),
            start_hidden: false,
            autostart: false,
            language: LanguageSetting::Auto,
            connection_mode: EgressMode::Warp,
            custom_proxy_type: crate::egress::ProxyKind::Socks5,
            custom_proxies: String::new(),
            custom_proxy_index: 0,
        }
    }
}

impl Settings {
    #[allow(dead_code)]
    pub fn for_home(home: &std::path::Path) -> Self {
        let home_s = home.display().to_string();
        Self {
            opencode_wrapper: format!("{home_s}/.local/bin/opencode"),
            working_dir: home_s,
            ..Self::default()
        }
    }

    pub fn interval_clamped(&self) -> u64 {
        self.refresh_interval_secs.clamp(5, 60)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Operation {
    Refresh,
    RunDoctor,
    Hop,
    RepairAll,
    RestartKeeper,
    RestartGuard,
    ReconnectWarp,
    RefreshLogs,
    BuildReport,
    StartKeeper,
    StopKeeper,
    StartGuard,
    StopGuard,
    StartTor,
    StopTor,
}

impl Operation {
    pub fn command_kind(self) -> Option<CommandKind> {
        match self {
            Operation::Refresh | Operation::RunDoctor => Some(CommandKind::Doctor),
            Operation::Hop => Some(CommandKind::Hop),
            Operation::RestartKeeper => Some(CommandKind::RestartKeeper),
            Operation::RestartGuard => Some(CommandKind::RestartGuard),
            Operation::ReconnectWarp => Some(CommandKind::ReconnectWarp),
            Operation::StartKeeper => Some(CommandKind::StartKeeper),
            Operation::StopKeeper => Some(CommandKind::StopKeeper),
            Operation::StartGuard => Some(CommandKind::StartGuard),
            Operation::StopGuard => Some(CommandKind::StopGuard),
            Operation::StartTor => Some(CommandKind::StartTor),
            Operation::StopTor => Some(CommandKind::StopTor),
            Operation::RepairAll | Operation::RefreshLogs | Operation::BuildReport => None,
        }
    }

    pub fn changes_state(self) -> bool {
        matches!(
            self,
            Operation::Hop
                | Operation::RepairAll
                | Operation::RestartKeeper
                | Operation::RestartGuard
                | Operation::ReconnectWarp
                | Operation::StartKeeper
                | Operation::StopKeeper
                | Operation::StartGuard
                | Operation::StopGuard
                | Operation::StartTor
                | Operation::StopTor
        )
    }

    /// Operasi yang memakai perintah dokter.
    #[allow(dead_code)]
    pub fn refreshes_doctor(self) -> bool {
        matches!(
            self,
            Operation::Refresh | Operation::RunDoctor | Operation::RepairAll
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CommandKind {
    Doctor,
    Hop,
    RestartKeeper,
    RestartGuard,
    ReconnectWarp,
    StartKeeper,
    StopKeeper,
    StartGuard,
    StopGuard,
    StartTor,
    StopTor,
}

impl CommandKind {
    pub const ALL: [CommandKind; 11] = [
        CommandKind::Doctor,
        CommandKind::Hop,
        CommandKind::RestartKeeper,
        CommandKind::RestartGuard,
        CommandKind::ReconnectWarp,
        CommandKind::StartKeeper,
        CommandKind::StopKeeper,
        CommandKind::StartGuard,
        CommandKind::StopGuard,
        CommandKind::StartTor,
        CommandKind::StopTor,
    ];

    pub fn timeout_secs(self) -> u64 {
        match self {
            CommandKind::Doctor => 120,
            CommandKind::Hop => 240,
            CommandKind::StartTor => 60,
            CommandKind::RestartKeeper
            | CommandKind::RestartGuard
            | CommandKind::ReconnectWarp
            | CommandKind::StartKeeper
            | CommandKind::StopKeeper
            | CommandKind::StartGuard
            | CommandKind::StopGuard
            | CommandKind::StopTor => 20,
        }
    }

    pub fn needs_root(self) -> bool {
        matches!(
            self,
            CommandKind::Hop
                | CommandKind::RestartKeeper
                | CommandKind::StartKeeper
                | CommandKind::StopKeeper
                | CommandKind::StartTor
                | CommandKind::StopTor
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct OperationOutcome {
    pub ok: bool,
    pub canceled: bool,
    pub timed_out: bool,
    pub exit_code: Option<i32>,
    pub failed_step: Option<CommandKind>,
    pub output: String,
    pub still_unhealthy: bool,
    /// Path laporan yang dibuat untuk `Operation::BuildReport`.
    pub artifact_path: Option<std::path::PathBuf>,
    /// Ukuran file laporan dalam byte.
    pub artifact_size: Option<u64>,
}

impl OperationOutcome {
    pub fn ok(output: impl Into<String>) -> Self {
        Self {
            ok: true,
            canceled: false,
            timed_out: false,
            exit_code: Some(0),
            failed_step: None,
            output: output.into(),
            still_unhealthy: false,
            artifact_path: None,
            artifact_size: None,
        }
    }

    pub fn failed(output: impl Into<String>) -> Self {
        Self {
            ok: false,
            canceled: false,
            timed_out: false,
            exit_code: None,
            failed_step: None,
            output: output.into(),
            still_unhealthy: false,
            artifact_path: None,
            artifact_size: None,
        }
    }

    pub fn from_result(
        result: &crate::commands::CommandResult,
        failed_step: Option<CommandKind>,
    ) -> Self {
        Self {
            ok: result.ok(),
            canceled: result.canceled,
            timed_out: result.timed_out,
            exit_code: result.exit_code,
            failed_step: if result.ok() { None } else { failed_step },
            output: result.output(),
            still_unhealthy: false,
            artifact_path: None,
            artifact_size: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn warp_snapshot(doctor: Option<DoctorReport>) -> Snapshot {
        let mut snap = Snapshot::default();
        snap.installed = true;
        snap.fetched_at = 1_000;
        snap.services = Services {
            keeper: ServiceState::Active,
            guard: ServiceState::Active,
        };
        snap.guard_state = Ok(GuardState::default());
        snap.connection = ConnectionInfo {
            mode: ConnectionMode::Proxy { port: 40000 },
            warp_status: WarpStatus::Connected,
            protocol: "MASQUE".into(),
            egress_ip: Some("1.2.3.4".into()),
            warp_verified: true,
        };
        snap.doctor = doctor;
        snap
    }

    fn check(level: CheckLevel, text: &str) -> DoctorCheck {
        DoctorCheck {
            level,
            text: text.into(),
        }
    }

    #[test]
    fn health_issues_from_doctor_split_title_and_detail() {
        let report = DoctorReport {
            checks: vec![
                check(CheckLevel::Pass, "warp connected — all good"),
                check(CheckLevel::Warn, "DNS lambat — 2 detik"),
                check(CheckLevel::Fail, "Tunnel putus"),
                check(CheckLevel::Info, "info — diabaikan"),
            ],
            ..DoctorReport::default()
        };
        let snap = warp_snapshot(Some(report));
        let issues = health_issues(&snap, Language::Id);
        assert_eq!(issues.len(), 2);
        assert_eq!(issues[0].severity, IssueSeverity::Warn);
        assert_eq!(issues[0].title, "DNS lambat");
        assert_eq!(issues[0].detail, "2 detik");
        assert_eq!(issues[1].severity, IssueSeverity::Fail);
        assert_eq!(issues[1].title, "Tunnel putus");
        assert_eq!(issues[1].detail, "");
    }

    #[test]
    fn health_issues_fallback_orders_local_problems() {
        let mut snap = warp_snapshot(None);
        snap.guard_state = Err("rusak".into());
        snap.services = Services {
            keeper: ServiceState::Inactive,
            guard: ServiceState::Failed,
        };
        snap.connection.warp_status = WarpStatus::Disconnected;
        snap.connection.egress_ip = None;
        snap.guard_state = Err("rusak".into());
        let issues = health_issues(&snap, Language::Id);
        let titles: Vec<&str> = issues.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(
            titles,
            vec![
                "Data guard tidak terbaca",
                "Layanan keeper tidak aktif",
                "Layanan guard tidak aktif",
                "WARP tidak tersambung",
                "IP egress belum terbaca",
            ]
        );
        assert_eq!(issues[0].severity, IssueSeverity::Warn);
        assert_eq!(issues[0].detail, "rusak");
        assert_eq!(issues[1].detail, "Tidak aktif");
        assert_eq!(issues[2].severity, IssueSeverity::Fail);

        let mut ok_state = GuardState::default();
        ok_state.failed_hops = 2;
        ok_state.backoff_until = 2_000;
        snap.guard_state = Ok(ok_state);
        let issues = health_issues(&snap, Language::Id);
        let last = issues.last().unwrap();
        assert_eq!(last.severity, IssueSeverity::Warn);
        assert_eq!(last.title, "Hop terakhir bermasalah");
        assert!(last.detail.contains("2 hop gagal"));
        assert!(last.detail.contains("Backoff sampai 2000"));
    }

    #[test]
    fn tor_and_custom_health_ignore_warp_and_doctor_rules() {
        let failing_doctor = DoctorReport {
            checks: vec![check(CheckLevel::Fail, "warp fail")],
            ..DoctorReport::default()
        };
        let mut snap = warp_snapshot(Some(failing_doctor));
        snap.services.keeper = ServiceState::Inactive;
        snap.egress = EgressStatus {
            mode: EgressMode::Tor,
            proxy_listening: true,
            tor: TorStatus::Running {
                host: "127.0.0.1".into(),
                port: 9050,
            },
            ..EgressStatus::default()
        };
        assert!(health_issues(&snap, Language::Id).is_empty());
        assert_eq!(snap.health(), Health::Healthy);

        snap.egress.tor = TorStatus::NotRunning;
        let issues = health_issues(&snap, Language::Id);
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].title, "Tor belum berjalan");
        assert_eq!(issues[0].detail, "Port 9050 (tor.service) tidak menjawab.");
        assert_eq!(snap.health(), Health::Critical);

        snap.egress.tor = TorStatus::NotInstalled;
        let issues = health_issues(&snap, Language::Id);
        assert_eq!(issues[0].detail, "Pasang paket tor (sudo apt install tor).");

        snap.egress = EgressStatus {
            mode: EgressMode::Custom,
            proxy_listening: false,
            proxy_error: Some("port terpakai".into()),
            custom: CustomStatus {
                count: 0,
                index: 0,
                label: None,
                valid: false,
            },
            ..EgressStatus::default()
        };
        let issues = health_issues(&snap, Language::Id);
        assert_eq!(issues.len(), 2);
        assert_eq!(issues[0].severity, IssueSeverity::Fail);
        assert_eq!(issues[0].detail, "port terpakai");
        assert_eq!(
            issues[1].detail,
            "Buka Advanced → Jenis koneksi → Proxy kustom."
        );
        assert_eq!(snap.health(), Health::Critical);
    }

    #[test]
    fn token_stats_default_and_command_list() {
        let tokens = TokenStats::default();
        assert!(!tokens.available);
        assert_eq!(tokens.total(), 0);
        assert_eq!(CommandKind::ALL.len(), 11);
        assert!(CommandKind::StartKeeper.needs_root());
        assert!(CommandKind::StopTor.needs_root());
        assert!(!CommandKind::StartGuard.needs_root());
        assert_eq!(CommandKind::StartTor.timeout_secs(), 60);
        assert_eq!(CommandKind::StopTor.timeout_secs(), 20);
        assert_eq!(
            Operation::StartTor.command_kind(),
            Some(CommandKind::StartTor)
        );
        assert!(Operation::StopGuard.changes_state());
        assert_eq!(EgressMode::default(), EgressMode::Warp);
    }
}
