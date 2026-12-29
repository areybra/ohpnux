//! Tauri commands — jembatan antara frontend web dan backend Rust.

use openhop_control_center::Health;
use openhop_control_center::egress::ProxyKind;
use openhop_control_center::model::{
    CheckLevel, DoctorCheck, DoctorError, EgressMode, Operation, Settings, TorStatus,
};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use tauri::State;

use crate::app_state::AppState;

type SharedState<'a> = State<'a, Arc<Mutex<AppState>>>;

// ---------------------------------------------------------------------------
// Respons
// ---------------------------------------------------------------------------

#[derive(Clone, Serialize, Deserialize)]
pub struct CommandResponse {
    pub ok: bool,
    pub message: String,
}

impl CommandResponse {
    fn ok(message: impl Into<String>) -> Self {
        Self {
            ok: true,
            message: message.into(),
        }
    }

    fn fail(message: impl Into<String>) -> Self {
        Self {
            ok: false,
            message: message.into(),
        }
    }
}

fn from_result(result: Result<String, String>) -> CommandResponse {
    match result {
        Ok(msg) => CommandResponse::ok(msg),
        Err(err) => CommandResponse::fail(err),
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct TokenInfo {
    pub available: bool,
    pub sessions: u64,
    pub projects: u64,
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    pub cost: f64,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct DoctorCheckInfo {
    pub level: String,
    pub text: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct StatusResponse {
    pub health: String,
    pub mode: String,
    pub installed: bool,
    pub proxy_listening: bool,
    pub proxy_error: Option<String>,
    pub tor_running: bool,
    pub warp_connected: bool,
    pub keeper_active: bool,
    pub guard_active: bool,
    pub egress_ip: Option<String>,
    pub custom_count: usize,
    pub custom_index: usize,
    pub custom_valid: bool,
    pub tokens: TokenInfo,
    pub pending: Vec<String>,
    pub doctor_running: bool,
    pub doctor_checked_at: Option<i64>,
    pub doctor_error: Option<String>,
    pub doctor_checks: Vec<DoctorCheckInfo>,
}

fn op_key(op: Operation) -> &'static str {
    match op {
        Operation::Refresh => "refresh",
        Operation::RunDoctor => "run_doctor",
        Operation::Hop => "hop",
        Operation::RepairAll => "repair_all",
        Operation::RestartKeeper => "restart_keeper",
        Operation::RestartGuard => "restart_guard",
        Operation::ReconnectWarp => "reconnect_warp",
        Operation::RefreshLogs => "refresh_logs",
        Operation::BuildReport => "build_report",
        Operation::StartKeeper => "start_keeper",
        Operation::StopKeeper => "stop_keeper",
        Operation::StartGuard => "start_guard",
        Operation::StopGuard => "stop_guard",
        Operation::StartTor => "start_tor",
        Operation::StopTor => "stop_tor",
    }
}

fn check_level(level: CheckLevel) -> &'static str {
    match level {
        CheckLevel::Pass => "pass",
        CheckLevel::Warn => "warn",
        CheckLevel::Fail => "fail",
        CheckLevel::Info => "info",
    }
}

fn doctor_error_text(err: &DoctorError) -> String {
    match err {
        DoctorError::TimedOut => "Doctor melewati batas waktu.".into(),
        DoctorError::Canceled => "Doctor dibatalkan.".into(),
        DoctorError::Spawn(msg) => format!("Gagal menjalankan Doctor: {msg}"),
        DoctorError::Failed(msg) => format!("Doctor gagal: {msg}"),
    }
}

fn doctor_checks(snapshot: Option<&openhop_control_center::Snapshot>) -> Vec<DoctorCheckInfo> {
    snapshot
        .and_then(|s| s.doctor.as_ref())
        .map(|report| {
            report
                .checks
                .iter()
                .map(|check: &DoctorCheck| DoctorCheckInfo {
                    level: check_level(check.level).into(),
                    text: check.text.clone(),
                })
                .collect()
        })
        .unwrap_or_default()
}

fn health_label(health: Health) -> &'static str {
    match health {
        Health::Healthy => "Healthy",
        Health::Warning => "Warning",
        Health::Critical => "Critical",
    }
}

fn mode_label(mode: EgressMode) -> &'static str {
    match mode {
        EgressMode::Warp => "Warp",
        EgressMode::Tor => "Tor",
        EgressMode::Custom => "Custom",
    }
}

// ---------------------------------------------------------------------------
// Status & pengaturan
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn get_status(state: SharedState<'_>) -> Result<StatusResponse, String> {
    let mut guard = state.lock().map_err(|e| e.to_string())?;
    guard.poll();

    let egress = guard.runtime.snapshot();
    let snapshot = guard.snapshot.as_ref();
    let health = snapshot.map(|s| s.health()).unwrap_or(Health::Warning);
    let tokens = snapshot.map(|s| s.tokens.clone()).unwrap_or_default();

    let tor_running = matches!(egress.tor, TorStatus::Running { .. }) || guard.tor_running();
    let pending: Vec<String> = guard
        .pending
        .iter()
        .copied()
        .filter(|op| *op != Operation::Refresh)
        .map(|op| op_key(op).to_string())
        .collect();
    let doctor_running = snapshot.map(|s| s.doctor_running).unwrap_or(false);
    let doctor_checked_at = snapshot
        .and_then(|s| s.doctor.as_ref())
        .map(|d| d.checked_at);
    let doctor_error = snapshot
        .and_then(|s| s.doctor_error.as_ref())
        .map(doctor_error_text);
    let checks = doctor_checks(snapshot);

    Ok(StatusResponse {
        health: health_label(health).into(),
        mode: mode_label(egress.mode).into(),
        installed: snapshot.map(|s| s.installed).unwrap_or(false),
        proxy_listening: egress.proxy_listening,
        proxy_error: egress.proxy_error.clone(),
        tor_running,
        warp_connected: snapshot
            .map(|s| s.connection.warp_status.is_connected())
            .unwrap_or(false),
        keeper_active: snapshot
            .map(|s| s.services.keeper.is_active())
            .unwrap_or(false),
        guard_active: snapshot
            .map(|s| s.services.guard.is_active())
            .unwrap_or(false),
        egress_ip: egress.egress_ip.filter(|ip| !ip.is_empty()),
        custom_count: egress.custom.count,
        custom_index: egress.custom.index,
        custom_valid: egress.custom.valid,
        tokens: TokenInfo {
            available: tokens.available,
            sessions: tokens.sessions,
            projects: tokens.projects,
            input: tokens.input,
            output: tokens.output,
            cache_read: tokens.cache_read,
            cache_write: tokens.cache_write,
            cost: tokens.cost,
        },
        pending,
        doctor_running,
        doctor_checked_at,
        doctor_error,
        doctor_checks: checks,
    })
}

#[tauri::command]
pub fn get_settings(state: SharedState<'_>) -> Result<Settings, String> {
    let guard = state.lock().map_err(|e| e.to_string())?;
    Ok(guard.settings.clone())
}

#[tauri::command]
pub fn save_settings(
    state: SharedState<'_>,
    settings: Settings,
) -> Result<CommandResponse, String> {
    let mut guard = state.lock().map_err(|e| e.to_string())?;
    let result = guard.save_settings(settings);
    Ok(from_result(result))
}

// ---------------------------------------------------------------------------
// Mode koneksi & egress
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn switch_mode(state: SharedState<'_>, mode: String) -> Result<CommandResponse, String> {
    let egress_mode = match mode.trim().to_ascii_lowercase().as_str() {
        "warp" => EgressMode::Warp,
        "tor" => EgressMode::Tor,
        "custom" => EgressMode::Custom,
        other => {
            return Ok(CommandResponse::fail(format!(
                "Mode tidak dikenal: {other}"
            )));
        }
    };
    let mut guard = state.lock().map_err(|e| e.to_string())?;
    match guard.set_egress_mode(egress_mode) {
        Ok(()) => Ok(CommandResponse::ok(format!(
            "Mode diubah ke {}.",
            mode_label(egress_mode)
        ))),
        Err(err) => Ok(CommandResponse::fail(err)),
    }
}

#[tauri::command]
pub fn get_new_ip(state: SharedState<'_>) -> Result<CommandResponse, String> {
    let mut guard = state.lock().map_err(|e| e.to_string())?;
    match guard.request_hop() {
        Ok(()) => Ok(CommandResponse::ok("Permintaan IP baru dikirim.")),
        Err(err) => Ok(CommandResponse::fail(err)),
    }
}

#[tauri::command]
pub fn tor_new_ip(state: SharedState<'_>) -> Result<CommandResponse, String> {
    let mut guard = state.lock().map_err(|e| e.to_string())?;
    match guard.tor_new_ip() {
        Ok(()) => Ok(CommandResponse::ok("IP Tor baru diminta.")),
        Err(err) => Ok(CommandResponse::fail(err)),
    }
}

#[tauri::command]
pub fn save_custom_proxy(
    state: SharedState<'_>,
    kind: String,
    proxies: String,
) -> Result<CommandResponse, String> {
    let mut guard = state.lock().map_err(|e| e.to_string())?;
    let proxy_kind = ProxyKind::normalize(&kind);
    match guard.save_custom_proxy(proxy_kind, &proxies) {
        Ok(()) => Ok(CommandResponse::ok(
            "Daftar proxy kustom disimpan dan diaktifkan.",
        )),
        Err(err) => Ok(CommandResponse::fail(err)),
    }
}

#[tauri::command]
pub fn next_custom_proxy(state: SharedState<'_>) -> Result<CommandResponse, String> {
    let mut guard = state.lock().map_err(|e| e.to_string())?;
    match guard.next_custom_proxy() {
        Ok(()) => Ok(CommandResponse::ok("Beralih ke proxy kustom berikutnya.")),
        Err(err) => Ok(CommandResponse::fail(err)),
    }
}

#[tauri::command]
pub fn import_custom_proxy(
    state: SharedState<'_>,
    path: String,
) -> Result<CommandResponse, String> {
    let mut guard = state.lock().map_err(|e| e.to_string())?;
    match guard.import_custom_proxy(&path) {
        Ok(()) => Ok(CommandResponse::ok("Daftar proxy diimpor.")),
        Err(err) => Ok(CommandResponse::fail(err)),
    }
}

// ---------------------------------------------------------------------------
// Operasi worker
// ---------------------------------------------------------------------------

fn submit(state: SharedState<'_>, op: Operation, message: &str) -> Result<CommandResponse, String> {
    let mut guard = state.lock().map_err(|e| e.to_string())?;
    guard.poll();
    guard.submit(op);
    Ok(CommandResponse::ok(message))
}

#[tauri::command]
pub fn repair_all(state: SharedState<'_>) -> Result<CommandResponse, String> {
    submit(state, Operation::RepairAll, "Perbaikan semua dimulai.")
}

#[tauri::command]
pub fn restart_keeper(state: SharedState<'_>) -> Result<CommandResponse, String> {
    submit(state, Operation::RestartKeeper, "Keeper direstart.")
}

#[tauri::command]
pub fn restart_guard(state: SharedState<'_>) -> Result<CommandResponse, String> {
    submit(state, Operation::RestartGuard, "Guard direstart.")
}

#[tauri::command]
pub fn reconnect_warp(state: SharedState<'_>) -> Result<CommandResponse, String> {
    submit(state, Operation::ReconnectWarp, "WARP disambungkan ulang.")
}

#[tauri::command]
pub fn run_doctor(state: SharedState<'_>) -> Result<CommandResponse, String> {
    submit(state, Operation::RunDoctor, "Doctor dijalankan.")
}

#[tauri::command]
pub fn start_keeper(state: SharedState<'_>) -> Result<CommandResponse, String> {
    submit(state, Operation::StartKeeper, "Keeper dimulai.")
}

#[tauri::command]
pub fn stop_keeper(state: SharedState<'_>) -> Result<CommandResponse, String> {
    submit(state, Operation::StopKeeper, "Keeper dihentikan.")
}

#[tauri::command]
pub fn start_guard(state: SharedState<'_>) -> Result<CommandResponse, String> {
    submit(state, Operation::StartGuard, "Guard dimulai.")
}

#[tauri::command]
pub fn stop_guard(state: SharedState<'_>) -> Result<CommandResponse, String> {
    submit(state, Operation::StopGuard, "Guard dihentikan.")
}

#[tauri::command]
pub fn start_tor(state: SharedState<'_>) -> Result<CommandResponse, String> {
    submit(state, Operation::StartTor, "Tor dimulai.")
}

#[tauri::command]
pub fn stop_tor(state: SharedState<'_>) -> Result<CommandResponse, String> {
    submit(state, Operation::StopTor, "Tor dihentikan.")
}

#[tauri::command]
pub fn create_report(
    state: SharedState<'_>,
    path: Option<String>,
) -> Result<CommandResponse, String> {
    let mut guard = state.lock().map_err(|e| e.to_string())?;
    match guard.submit_report(path) {
        Ok(()) => Ok(CommandResponse::ok("Laporan diagnostik sedang dibuat.")),
        Err(err) => Ok(CommandResponse::fail(err)),
    }
}

// ---------------------------------------------------------------------------
// OpenCode & keluar
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn launch_opencode(state: SharedState<'_>) -> Result<CommandResponse, String> {
    let guard = state.lock().map_err(|e| e.to_string())?;
    match guard.launch_opencode() {
        Ok(()) => Ok(CommandResponse::ok("OpenCode dibuka.")),
        Err(err) => Ok(CommandResponse::fail(format!(
            "Gagal membuka OpenCode: {err}"
        ))),
    }
}

#[tauri::command]
pub fn quit_application(
    state: SharedState<'_>,
    app_handle: tauri::AppHandle,
) -> Result<CommandResponse, String> {
    if let Ok(mut guard) = state.lock() {
        guard.shutdown();
    }
    app_handle.exit(0);
    Ok(CommandResponse::ok("Keluar."))
}
