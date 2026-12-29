//! State aplikasi Tauri tanpa UI egui.
//!
//! Menjalankan backend nyata, worker latar, runtime egress, dan server proxy.
//! Semua logika yang dipakai frontend ada di sini agar tidak bergantung pada
//! `ControlCenterApp` (yang memuat tray non-Send dan context egui).

use openhop_control_center::config::{self, StateFile, Validation};
use openhop_control_center::egress::{self, MAX_IMPORT_BYTES, MAX_PROXIES, ProxyKind};
use openhop_control_center::model::{
    CommandKind, EgressMode, Operation, Settings, Snapshot, TorStatus,
};
use openhop_control_center::report;
use openhop_control_center::sources::{Backend, RealBackend};
use openhop_control_center::worker::{WorkerConfig, WorkerEvent, WorkerHandle};
use openhop_control_center::{AppEnv, EgressRuntime, ProxyServer};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Receiver;

pub struct AppState {
    pub env: AppEnv,
    pub settings: Settings,
    pub state: StateFile,
    pub runtime: Arc<EgressRuntime>,
    pub backend: Arc<RealBackend>,
    pub worker: WorkerHandle,
    pub events: Receiver<WorkerEvent>,
    /// Server proxy harus tetap hidup selama aplikasi berjalan.
    pub _proxy: Option<ProxyServer>,
    pub snapshot: Option<Snapshot>,
    pub pending: Vec<Operation>,
    pub last_error: Option<String>,
}

impl AppState {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        env: AppEnv,
        settings: Settings,
        state: StateFile,
        runtime: Arc<EgressRuntime>,
        backend: Arc<RealBackend>,
        worker_config: WorkerConfig,
        proxy: Option<ProxyServer>,
    ) -> Self {
        let backend_dyn: Arc<dyn Backend> = backend.clone();
        let (worker, events) = WorkerHandle::spawn(backend_dyn, worker_config, Arc::new(|| {}));
        Self {
            env,
            settings,
            state,
            runtime,
            backend,
            worker,
            events,
            _proxy: proxy,
            snapshot: None,
            pending: Vec::new(),
            last_error: None,
        }
    }

    fn state_path(&self) -> PathBuf {
        self.env
            .config_path
            .parent()
            .map(|p| p.join(config::STATE_FILE_NAME))
            .unwrap_or_else(config::state_file_path)
    }

    fn save_state_file(&self) {
        let _ = config::save_state_to(&self.state_path(), &self.state);
    }

    fn bump_hops(&mut self) {
        self.state.egress_hops = self.state.egress_hops.saturating_add(1);
        self.runtime.increment_hops();
        self.save_state_file();
    }

    /// Tarik semua event worker yang tertunda.
    pub fn poll(&mut self) {
        while let Ok(event) = self.events.try_recv() {
            match event {
                WorkerEvent::Snapshot(snapshot) => {
                    self.snapshot = Some(snapshot);
                }
                WorkerEvent::DoctorStarted => {
                    if let Some(snapshot) = &mut self.snapshot {
                        snapshot.doctor_running = true;
                    }
                }
                WorkerEvent::DoctorFinished(result) => {
                    if let Some(snapshot) = &mut self.snapshot {
                        snapshot.doctor_running = false;
                        match result {
                            Ok(report) => {
                                snapshot.doctor = Some(report);
                                snapshot.doctor_error = None;
                            }
                            Err(err) => snapshot.doctor_error = Some(err),
                        }
                    }
                }
                WorkerEvent::OperationStarted { op } => {
                    if !self.pending.contains(&op) {
                        self.pending.push(op);
                    }
                }
                WorkerEvent::OperationStep { .. } => {}
                WorkerEvent::OperationSlow { .. } => {}
                WorkerEvent::OperationFinished { op, outcome } => {
                    self.pending.retain(|p| *p != op);
                    if !outcome.ok {
                        self.last_error = Some(outcome.output.clone());
                    }
                }
            }
        }
    }

    pub fn submit(&mut self, op: Operation) {
        if self.pending.contains(&op) {
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.pending.push(op);
        self.worker.submit(op, None, cancel);
    }

    pub fn submit_report(&mut self, path: Option<String>) -> Result<(), String> {
        if self.pending.contains(&Operation::BuildReport) {
            return Err("Laporan sedang dibuat.".into());
        }
        let input = match path.filter(|p| !p.trim().is_empty()) {
            Some(p) => p,
            None => self
                .env
                .home
                .join("openhop-report.zip")
                .display()
                .to_string(),
        };
        let full = report::validate_report_path(&input, &self.env.home).map_err(|err| {
            openhop_control_center::app::report_error_text(
                openhop_control_center::i18n::resolve_from_env(),
                &err,
            )
        })?;
        let cancel = Arc::new(AtomicBool::new(false));
        self.pending.push(Operation::BuildReport);
        self.worker
            .submit(Operation::BuildReport, Some(full), cancel);
        Ok(())
    }

    fn persist_egress_config(&mut self, mutate: impl FnOnce(&mut Settings)) -> Result<(), String> {
        let mut next = self.settings.clone();
        mutate(&mut next);
        config::save_to(&self.env.config_path, &next)
            .map_err(|err| format!("Gagal menyimpan konfigurasi: {err}"))?;
        self.settings = next;
        Ok(())
    }

    pub fn set_egress_mode(&mut self, mode: EgressMode) -> Result<(), String> {
        let entries = egress::parse_proxy_entries(&self.settings.custom_proxies);
        if mode == EgressMode::Custom && entries.is_empty() {
            return Err("Daftar proxy kustom masih kosong.".into());
        }
        let kind = self.settings.custom_proxy_type;
        self.persist_egress_config(|s| {
            s.connection_mode = mode;
            if mode == EgressMode::Custom {
                s.custom_proxy_index = 0;
            }
        })?;
        if mode == EgressMode::Custom {
            self.runtime.set_custom(kind, entries, 0);
        }
        self.runtime.apply_mode(mode);
        self.runtime.clear_upstream_error();
        if let Some(snapshot) = self.snapshot.as_mut() {
            snapshot.egress.mode = mode;
        }
        Ok(())
    }

    pub fn save_custom_proxy(&mut self, kind: ProxyKind, input: &str) -> Result<(), String> {
        let entries = egress::parse_proxy_entries(input);
        if entries.is_empty() {
            return Err("Tidak ada proxy yang valid.".into());
        }
        self.persist_egress_config(|s| {
            s.connection_mode = EgressMode::Custom;
            s.custom_proxy_type = kind;
            s.custom_proxies = input.to_string();
            s.custom_proxy_index = 0;
        })?;
        self.runtime.set_custom(kind, entries, 0);
        self.runtime.apply_mode(EgressMode::Custom);
        self.runtime.clear_upstream_error();
        if let Some(snapshot) = self.snapshot.as_mut() {
            snapshot.egress.mode = EgressMode::Custom;
        }
        Ok(())
    }

    pub fn import_custom_proxy(&mut self, path: &str) -> Result<(), String> {
        let full = config::expand_path(path, &self.env.home);
        let meta = std::fs::metadata(&full).map_err(|e| format!("File tidak dapat dibaca: {e}"))?;
        if meta.len() > MAX_IMPORT_BYTES {
            return Err(format!(
                "Ukuran file {} byte melebihi batas {} byte.",
                meta.len(),
                MAX_IMPORT_BYTES
            ));
        }
        let bytes = std::fs::read(&full).map_err(|e| format!("File tidak dapat dibaca: {e}"))?;
        let text = String::from_utf8_lossy(&bytes);
        let normalized = egress::normalize_import_text(&text);
        let mut items: Vec<&str> = Vec::new();
        for tok in normalized.split_whitespace() {
            if egress::parse_proxy_item(tok).is_some() {
                items.push(tok);
                if items.len() >= MAX_PROXIES {
                    break;
                }
            }
        }
        if items.is_empty() {
            return Err("Tidak ada proxy yang valid di file.".into());
        }
        let joined = items.join("\n");
        let kind = self.settings.custom_proxy_type;
        self.persist_egress_config(|s| {
            s.connection_mode = EgressMode::Custom;
            s.custom_proxy_type = kind;
            s.custom_proxies = joined.clone();
            s.custom_proxy_index = 0;
        })?;
        let entries = egress::parse_proxy_entries(&joined);
        self.runtime.set_custom(kind, entries, 0);
        self.runtime.apply_mode(EgressMode::Custom);
        self.runtime.clear_upstream_error();
        if let Some(snapshot) = self.snapshot.as_mut() {
            snapshot.egress.mode = EgressMode::Custom;
        }
        Ok(())
    }

    pub fn tor_running(&self) -> bool {
        matches!(self.runtime.tor_status(), TorStatus::Running { .. })
            || matches!(
                self.snapshot.as_ref().map(|s| &s.egress.tor),
                Some(TorStatus::Running { .. })
            )
    }

    pub fn tor_new_ip(&mut self) -> Result<(), String> {
        if !self.tor_running() {
            return Err("Tor belum berjalan.".into());
        }
        self.runtime.rotate_tor_credentials();
        self.runtime.clear_upstream_error();
        self.bump_hops();
        Ok(())
    }

    pub fn next_custom_proxy(&mut self) -> Result<(), String> {
        let entries = self.runtime.custom_entries();
        if entries.is_empty() {
            return Err("Daftar proxy kustom masih kosong.".into());
        }
        if entries.len() == 1 {
            return Ok(());
        }
        let idx = self.runtime.next_custom_index();
        self.runtime.clear_upstream_error();
        self.persist_egress_config(|s| s.custom_proxy_index = idx)?;
        self.bump_hops();
        Ok(())
    }

    pub fn request_hop(&mut self) -> Result<(), String> {
        match self.runtime.mode() {
            EgressMode::Warp => {
                self.submit(Operation::Hop);
                Ok(())
            }
            EgressMode::Tor => self.tor_new_ip(),
            EgressMode::Custom => self.next_custom_proxy(),
        }
    }

    fn validate(&self, settings: &Settings) -> Validation {
        config::validate_settings(settings, &self.env.home, &self.env.path_env)
    }

    pub fn save_settings(&mut self, draft: Settings) -> Result<String, String> {
        let validation = self.validate(&draft);
        if validation.has_errors() {
            let fields: Vec<&str> = validation.errors.iter().map(|i| i.field).collect();
            return Err(format!("Pengaturan tidak valid: {}", fields.join(", ")));
        }
        let normalized = validation.normalized;
        if normalized == self.settings {
            return Ok("Tidak ada perubahan pengaturan.".into());
        }
        config::save_to(&self.env.config_path, &normalized)
            .map_err(|err| format!("Gagal menyimpan pengaturan: {err}"))?;
        let prev = self.settings.clone();
        let mut autostart_err: Option<String> = None;
        if normalized.autostart || prev.autostart {
            if let Err(err) = config::apply_autostart_at(
                &self.env.autostart_path,
                normalized.autostart,
                &self.env.exe,
                normalized.start_hidden,
            ) {
                autostart_err = Some(err);
            }
        }
        self.worker.set_interval(normalized.interval_clamped());
        self.settings = normalized;
        match autostart_err {
            Some(err) => Ok(format!(
                "Pengaturan disimpan, tetapi autostart gagal: {err}"
            )),
            None => Ok("Pengaturan disimpan.".into()),
        }
    }

    pub fn launch_opencode(&self) -> Result<(), String> {
        self.backend.launch_opencode(&self.settings)
    }

    pub fn shutdown(&mut self) {
        self.worker.shutdown();
    }

    #[allow(dead_code)]
    pub fn backend_for_manual(&self, kind: CommandKind) -> String {
        self.backend.manual_command(kind)
    }
}
