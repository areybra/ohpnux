//! State aplikasi, penghubung worker/tray/single-instance, dan handler aksi.

use crate::config::{self, Validation};
use crate::egress::{self, MAX_IMPORT_BYTES, MAX_PROXIES, ProxyKind};
use crate::i18n::{t, tr};
use crate::model::{
    APP_NAME, DoctorError, EgressMode, Health, Language, LanguageSetting, Operation,
    OperationOutcome, Settings, Snapshot, TorStatus,
};
use crate::proxy::EgressRuntime;
use crate::report::{self, ReportPathError};
use crate::single_instance::drain_events;
use crate::sources::Backend;
use crate::tray::{self, Tray, TrayEvent};
use crate::ui::theme::{self, Theme, Tokens};
use crate::ui::widgets::{BannerData, BannerKind};
use crate::util::now_ts;
use crate::worker::{Step, Wake, WorkerConfig, WorkerEvent, WorkerHandle};
use chrono::Local;
use eframe::egui;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::time::Duration;

pub const TOAST_SECS: f64 = 4.0;

/// Semua tampilan dalam urutan navigasi dan urutan Ctrl+1..3.
pub const ALL_VIEWS: [View; 3] = [View::Simple, View::Advanced, View::Ranking];

/// Banner/strip operasi yang tampil di Simple dan Advanced.
pub const VIEWS_BOTH: &[View] = &[View::Simple, View::Advanced];
/// Banner/strip operasi yang hanya tampil di Advanced.
pub const VIEWS_ADVANCED: &[View] = &[View::Advanced];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum View {
    Simple,
    Advanced,
    Ranking,
}

impl View {
    pub fn index(self) -> usize {
        ALL_VIEWS.iter().position(|v| *v == self).unwrap_or(0)
    }

    pub fn label_key(self) -> &'static str {
        match self {
            View::Simple => "view.simple",
            View::Advanced => "view.advanced",
            View::Ranking => "view.ranking",
        }
    }
}

/// View yang menampilkan banner/pending untuk operasi ini.
pub fn views_for_op(op: Operation) -> &'static [View] {
    match op {
        Operation::Refresh
        | Operation::RunDoctor
        | Operation::Hop
        | Operation::RepairAll
        | Operation::RestartKeeper
        | Operation::RestartGuard
        | Operation::ReconnectWarp
        | Operation::StartKeeper
        | Operation::StopKeeper
        | Operation::StartGuard
        | Operation::StopGuard
        | Operation::StartTor
        | Operation::StopTor => VIEWS_BOTH,
        Operation::RefreshLogs | Operation::BuildReport => VIEWS_ADVANCED,
    }
}

pub fn op_label_key(op: Operation) -> &'static str {
    match op {
        Operation::Refresh => "op.refresh",
        Operation::RunDoctor => "op.run_doctor",
        Operation::Hop => "op.hop",
        Operation::RepairAll => "op.repair_all",
        Operation::RestartKeeper => "op.restart_keeper",
        Operation::RestartGuard => "op.restart_guard",
        Operation::ReconnectWarp => "op.reconnect_warp",
        Operation::RefreshLogs => "op.refresh_logs",
        Operation::BuildReport => "op.build_report",
        Operation::StartKeeper => "op.start_keeper",
        Operation::StopKeeper => "op.stop_keeper",
        Operation::StartGuard => "op.start_guard",
        Operation::StopGuard => "op.stop_guard",
        Operation::StartTor => "op.start_tor",
        Operation::StopTor => "op.stop_tor",
    }
}

pub fn op_label(lang: Language, op: Operation) -> &'static str {
    t(lang, op_label_key(op))
}

/// Service yang dapat dihentikan lewat modal konfirmasi.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopKind {
    Keeper,
    Guard,
    Tor,
}

impl StopKind {
    pub fn modal(self) -> ModalKind {
        match self {
            StopKind::Keeper => ModalKind::StopKeeper,
            StopKind::Guard => ModalKind::StopGuard,
            StopKind::Tor => ModalKind::StopTor,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogSource {
    Guard,
    OpenCode,
}

#[derive(Clone, Debug)]
pub struct LogsState {
    pub source: LogSource,
    pub filter: String,
    pub autoscroll: bool,
    pub focus_filter: bool,
}

impl Default for LogsState {
    fn default() -> Self {
        Self {
            source: LogSource::Guard,
            filter: String::new(),
            autoscroll: true,
            focus_filter: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ActivityTab {
    #[default]
    Errors,
    Guard,
    Opencode,
    UsedIps,
}

pub const ALL_ACTIVITY_TABS: [ActivityTab; 4] = [
    ActivityTab::Errors,
    ActivityTab::Guard,
    ActivityTab::Opencode,
    ActivityTab::UsedIps,
];

impl ActivityTab {
    pub fn label_key(self) -> &'static str {
        match self {
            ActivityTab::Errors => "activity.tab_errors",
            ActivityTab::Guard => "activity.tab_guard",
            ActivityTab::Opencode => "activity.tab_opencode",
            ActivityTab::UsedIps => "activity.tab_used_ips",
        }
    }

    pub fn index(self) -> usize {
        ALL_ACTIVITY_TABS
            .iter()
            .position(|t| *t == self)
            .unwrap_or(0)
    }
}

#[derive(Clone, Debug, Default)]
pub struct ReportState {
    pub input: String,
    pub error: Option<ReportPathError>,
    pub last_report: Option<(PathBuf, u64)>,
}

#[derive(Clone, Debug)]
pub struct PendingOp {
    pub op: Operation,
    pub cancel: Arc<AtomicBool>,
    pub step: Option<Step>,
    pub slow: bool,
    pub canceling: bool,
}

#[derive(Clone, Debug)]
pub struct RequestedOp {
    pub op: Operation,
    pub cancel: Arc<AtomicBool>,
}

#[derive(Clone, Debug)]
pub struct Banner {
    pub id: u64,
    pub views: &'static [View],
    pub data: BannerData,
}

#[derive(Clone, Debug)]
pub struct Toast {
    #[allow(dead_code)]
    pub id: u64,
    pub text: String,
    pub born: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModalKind {
    Hop,
    RepairAll,
    RestartKeeper,
    RestartGuard,
    ReconnectWarp,
    StopKeeper,
    StopGuard,
    StopTor,
    Quit,
}

impl ModalKind {
    pub fn title_key(self) -> &'static str {
        match self {
            ModalKind::Hop => "modal.hop.title",
            ModalKind::RepairAll => "modal.repair.title",
            ModalKind::RestartKeeper => "modal.keeper.title",
            ModalKind::RestartGuard => "modal.guard.title",
            ModalKind::ReconnectWarp => "modal.warp.title",
            ModalKind::StopKeeper => "modal.stop_keeper.title",
            ModalKind::StopGuard => "modal.stop_guard.title",
            ModalKind::StopTor => "modal.stop_tor.title",
            ModalKind::Quit => "modal.quit.title",
        }
    }

    pub fn body_key(self) -> &'static str {
        match self {
            ModalKind::Hop => "modal.hop.body",
            ModalKind::RepairAll => "modal.repair.body",
            ModalKind::RestartKeeper => "modal.keeper.body",
            ModalKind::RestartGuard => "modal.guard.body",
            ModalKind::ReconnectWarp => "modal.warp.body",
            ModalKind::StopKeeper => "modal.stop_keeper.body",
            ModalKind::StopGuard => "modal.stop_guard.body",
            ModalKind::StopTor => "modal.stop_tor.body",
            ModalKind::Quit => "modal.quit.body",
        }
    }

    pub fn confirm_key(self) -> &'static str {
        match self {
            ModalKind::Hop => "modal.hop.confirm",
            ModalKind::RepairAll => "modal.repair.confirm",
            ModalKind::RestartKeeper => "modal.keeper.confirm",
            ModalKind::RestartGuard => "modal.guard.confirm",
            ModalKind::ReconnectWarp => "modal.warp.confirm",
            ModalKind::StopKeeper => "modal.stop_keeper.confirm",
            ModalKind::StopGuard => "modal.stop_guard.confirm",
            ModalKind::StopTor => "modal.stop_tor.confirm",
            ModalKind::Quit => "modal.quit.confirm",
        }
    }

    pub fn note_key(self) -> &'static str {
        match self {
            ModalKind::Hop => "modal.hop.note",
            ModalKind::RepairAll => "modal.repair.note",
            ModalKind::RestartKeeper => "modal.keeper.note",
            ModalKind::RestartGuard => "modal.guard.note",
            ModalKind::ReconnectWarp => "modal.warp.note",
            ModalKind::StopKeeper => "modal.stop_keeper.note",
            ModalKind::StopGuard => "modal.stop_guard.note",
            ModalKind::StopTor => "modal.stop_tor.note",
            ModalKind::Quit => "modal.quit.note",
        }
    }

    pub fn operation(self) -> Option<Operation> {
        match self {
            ModalKind::Hop => Some(Operation::Hop),
            ModalKind::RepairAll => Some(Operation::RepairAll),
            ModalKind::RestartKeeper => Some(Operation::RestartKeeper),
            ModalKind::RestartGuard => Some(Operation::RestartGuard),
            ModalKind::ReconnectWarp => Some(Operation::ReconnectWarp),
            ModalKind::StopKeeper => Some(Operation::StopKeeper),
            ModalKind::StopGuard => Some(Operation::StopGuard),
            ModalKind::StopTor => Some(Operation::StopTor),
            ModalKind::Quit => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ModalState {
    pub kind: ModalKind,
    pub focus_initialized: bool,
}

/// Lingkungan aplikasi (home, path konfigurasi, exe) yang dapat diganti di test.
#[derive(Clone, Debug)]
pub struct AppEnv {
    pub home: PathBuf,
    pub config_path: PathBuf,
    pub autostart_path: PathBuf,
    pub path_env: String,
    pub exe: PathBuf,
    pub auto_language: Language,
}

impl AppEnv {
    pub fn from_env() -> Self {
        let home = PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into()));
        let exe =
            std::env::current_exe().unwrap_or_else(|_| PathBuf::from("openhop-control-center"));
        Self {
            home,
            config_path: config::config_file_path(),
            autostart_path: config::autostart_file_path(),
            path_env: std::env::var("PATH").unwrap_or_default(),
            exe,
            auto_language: crate::i18n::resolve_from_env(),
        }
    }

    /// Lingkungan untuk test dengan folder HOME sementara (tanpa menyentuh HOME asli).
    #[allow(dead_code)]
    pub fn for_home(home: PathBuf) -> Self {
        let config_dir = home.join(".config/openhop-control-center");
        Self {
            config_path: config_dir.join("config.toml"),
            autostart_path: home.join(".config/autostart/openhop-control-center.desktop"),
            path_env: std::env::var("PATH").unwrap_or_default(),
            exe: home.join(".local/bin/openhop-control-center"),
            home,
            auto_language: Language::Id,
        }
    }
}

/// Judul jendela sesuai bahasa aktif.
pub fn window_title(lang: Language) -> &'static str {
    match lang {
        Language::Id => "openhop Control Center",
        Language::En => "openhop Control Center",
    }
}

pub fn resolve_lang(setting: LanguageSetting, auto: Language) -> Language {
    match setting {
        LanguageSetting::Id => Language::Id,
        LanguageSetting::En => Language::En,
        LanguageSetting::Auto => auto,
    }
}

/// Deskripsi kegagalan jalur laporan untuk pesan inline.
pub fn report_error_text(lang: Language, err: &ReportPathError) -> String {
    match err {
        ReportPathError::Empty => t(lang, "report.path_error_empty").to_string(),
        ReportPathError::NotZip => t(lang, "report.path_error_ext").to_string(),
        ReportPathError::ParentMissing(p) | ReportPathError::ParentNotDir(p) => {
            tr(lang, "report.path_error_parent", &[("path", p)])
        }
        ReportPathError::Exists(_) => t(lang, "report.path_error_exists").to_string(),
    }
}

pub fn mode_label(lang: Language, mode: EgressMode) -> String {
    match mode {
        EgressMode::Warp => t(lang, "conn.mode_warp").to_string(),
        EgressMode::Tor => t(lang, "conn.mode_tor").to_string(),
        EgressMode::Custom => t(lang, "conn.mode_custom").to_string(),
    }
}

/// Apakah Tor sedang berjalan menurut snapshot terakhir.
pub fn tor_is_running(snap: Option<&Snapshot>) -> bool {
    matches!(snap.map(|s| &s.egress.tor), Some(TorStatus::Running { .. }))
}

pub struct ControlCenterApp {
    pub(crate) backend: Arc<dyn Backend>,
    worker: Option<WorkerHandle>,
    events: Receiver<WorkerEvent>,
    tray: Option<Tray>,
    pub tray_available: bool,
    instance_events: Option<Receiver<()>>,
    pub env: AppEnv,
    pub settings: Settings,
    pub draft: Settings,
    pub validation: Validation,
    pub view: View,
    pub snapshot: Option<Snapshot>,
    pub pending: Vec<PendingOp>,
    pub requested: Vec<RequestedOp>,
    pub banners: Vec<Banner>,
    pub toasts: Vec<Toast>,
    pub modal: Option<ModalState>,
    pub logs: LogsState,
    pub report: ReportState,
    pub report_open: bool,
    pub egress: Arc<EgressRuntime>,
    pub state: config::StateFile,
    pub activity_tab: ActivityTab,
    pub custom_input: String,
    pub custom_type: ProxyKind,
    pub custom_error: Option<String>,
    pub custom_import_open: bool,
    pub custom_import_path: String,
    pub config_notice: Option<&'static str>,
    pub focus_settings: bool,
    pub show_doctor_detail: bool,
    pub lang: Language,
    pub tokens: Tokens,
    next_id: u64,
    last_health: Option<Health>,
    applied_theme: Option<(Theme, bool)>,
    last_tray_state: Option<(Option<Health>, Language, Option<String>)>,
    pub hidden: bool,
    pub quit: bool,
    pub quit_confirm: bool,
    pub now: f64,
    pub instance_guard: Option<crate::single_instance::InstanceGuard>,
}

impl ControlCenterApp {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        backend: Arc<dyn Backend>,
        ctx: &egui::Context,
        tray: Option<Tray>,
        tray_warning: Option<String>,
        instance_events: Option<Receiver<()>>,
        env: AppEnv,
        settings: Settings,
        worker_config: WorkerConfig,
        egress: Arc<EgressRuntime>,
        state: config::StateFile,
        config_notice: Option<&'static str>,
    ) -> Self {
        let auto = env.auto_language;
        let lang = resolve_lang(settings.language, auto);
        let validation = config::validate_settings(&settings, &env.home, &env.path_env);
        let wake_ctx = ctx.clone();
        let wake: Wake = Arc::new(move || wake_ctx.request_repaint());
        let (worker, events) = WorkerHandle::spawn(backend.clone(), worker_config, wake);
        let tray_available = tray.is_some();
        let report_input = report::default_report_path(&env.home, &Local::now())
            .display()
            .to_string();
        let custom_input = settings.custom_proxies.clone();
        let custom_type = settings.custom_proxy_type;
        let mut app = Self {
            backend,
            worker: Some(worker),
            events,
            tray,
            tray_available,
            instance_events,
            env,
            draft: settings.clone(),
            settings,
            validation,
            view: View::Simple,
            snapshot: None,
            pending: Vec::new(),
            requested: Vec::new(),
            banners: Vec::new(),
            toasts: Vec::new(),
            modal: None,
            logs: LogsState::default(),
            report: ReportState {
                input: report_input,
                error: None,
                last_report: None,
            },
            report_open: false,
            egress,
            state,
            activity_tab: ActivityTab::default(),
            custom_input,
            custom_type,
            custom_error: None,
            custom_import_open: false,
            custom_import_path: "~/Downloads/proxies.txt".into(),
            config_notice,
            focus_settings: false,
            show_doctor_detail: false,
            lang,
            tokens: Tokens::dark(),
            next_id: 1,
            last_health: None,
            applied_theme: None,
            last_tray_state: None,
            hidden: false,
            quit: false,
            quit_confirm: false,
            now: 0.0,
            instance_guard: None,
        };
        if !app.tray_available {
            let title = t(app.lang, "banner.tray_unavailable_title").to_string();
            let hint = t(app.lang, "banner.tray_unavailable_body").to_string();
            app.push_banner(
                BannerKind::Warning,
                title,
                Some(hint),
                tray_warning,
                None,
                VIEWS_BOTH,
            );
        }
        if let Some(key) = app.config_notice {
            let title = t(app.lang, key).to_string();
            let hint = t(app.lang, "banner.custom_reset_hint").to_string();
            app.push_banner(
                BannerKind::Warning,
                title,
                Some(hint),
                None,
                None,
                VIEWS_BOTH,
            );
        }
        app
    }

    fn next_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn health(&self) -> Option<Health> {
        self.snapshot.as_ref().map(Snapshot::health)
    }

    pub fn is_requested(&self, op: Operation) -> bool {
        self.requested.iter().any(|r| r.op == op)
    }

    pub fn is_pending(&self, op: Operation) -> bool {
        self.pending.iter().any(|p| p.op == op)
    }

    pub fn is_active(&self, op: Operation) -> bool {
        self.is_requested(op) || self.is_pending(op)
    }

    #[allow(dead_code)]
    pub fn pending_for(&self, op: Operation) -> Option<&PendingOp> {
        self.pending.iter().find(|p| p.op == op)
    }

    #[allow(dead_code)]
    pub fn step_key(&self, op: Operation) -> Option<&'static str> {
        self.pending_for(op).and_then(|p| p.step).map(Step::key)
    }

    /// Kirim operasi ke worker. Operasi yang sama tidak diantrekan dua kali.
    pub fn submit(&mut self, op: Operation, report_path: Option<PathBuf>) {
        if self.is_active(op) {
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.requested.push(RequestedOp {
            op,
            cancel: cancel.clone(),
        });
        if let Some(worker) = &self.worker {
            worker.submit(op, report_path, cancel);
        }
    }

    pub fn request_refresh(&mut self) {
        self.submit(Operation::Refresh, None);
    }

    pub fn start_service(&mut self, op: Operation) {
        if matches!(
            op,
            Operation::StartKeeper | Operation::StartGuard | Operation::StartTor
        ) {
            self.submit(op, None);
        }
    }

    pub fn request_stop_service(&mut self, kind: StopKind) {
        self.open_modal(kind.modal());
    }

    pub fn open_modal(&mut self, kind: ModalKind) {
        self.modal = Some(ModalState {
            kind,
            focus_initialized: false,
        });
    }

    /// Batalkan hop yang sedang berjalan (atau lambat).
    pub fn cancel_hop(&mut self) {
        for p in &mut self.pending {
            if p.op == Operation::Hop && !p.canceling {
                p.canceling = true;
                p.cancel.store(true, Ordering::SeqCst);
            }
        }
        for r in &self.requested {
            if r.op == Operation::Hop {
                r.cancel.store(true, Ordering::SeqCst);
            }
        }
    }

    pub fn copy_text(&mut self, ctx: &egui::Context, text: &str) {
        ctx.copy_text(text.to_string());
        let copied = t(self.lang, "common.copied").to_string();
        self.push_toast(copied);
    }

    pub fn push_toast(&mut self, text: String) {
        let id = self.next_id();
        let born = self.now;
        // Hindari toast kembar beruntun dengan teks sama.
        if let Some(last) = self.toasts.last_mut()
            && last.text == text
            && (born - last.born).abs() < 0.5
        {
            last.born = born;
            return;
        }
        self.toasts.push(Toast { id, text, born });
    }

    pub fn push_banner(
        &mut self,
        kind: BannerKind,
        title: String,
        hint: Option<String>,
        detail: Option<String>,
        manual: Option<String>,
        views: &'static [View],
    ) {
        let detail = detail.filter(|d| !d.trim().is_empty());
        let duplicate = self.banners.iter().any(|b| {
            b.data.title == title
                && b.data.detail == detail
                && b.data.manual == manual
                && b.views == views
        });
        if duplicate {
            return;
        }
        let id = self.next_id();
        self.banners.push(Banner {
            id,
            views,
            data: BannerData {
                kind,
                title,
                hint,
                detail,
                manual,
                detail_open: false,
            },
        });
    }

    fn push_launch_error(&mut self, error: String) {
        let lang = self.lang;
        self.push_banner(
            BannerKind::Error,
            t(lang, "banner.launch_failed").to_string(),
            None,
            Some(error),
            None,
            VIEWS_BOTH,
        );
    }

    pub fn launch_opencode(&mut self) {
        match self.backend.launch_opencode(&self.settings) {
            Ok(()) => {
                let lang = self.lang;
                self.push_toast(t(lang, "toast.opencode_opened").to_string());
            }
            Err(err) => self.push_launch_error(err),
        }
    }

    pub fn revalidate_settings(&mut self) {
        self.validation =
            config::validate_settings(&self.draft, &self.env.home, &self.env.path_env);
    }

    pub fn settings_dirty(&self) -> bool {
        self.draft != self.settings
    }

    fn state_path(&self) -> PathBuf {
        self.env
            .config_path
            .parent()
            .map(|p| p.join(config::STATE_FILE_NAME))
            .unwrap_or_else(config::state_file_path)
    }

    fn save_state_file(&mut self) {
        let path = self.state_path();
        let state = self.state.clone();
        if let Err(err) = config::save_state_to(&path, &state) {
            let lang = self.lang;
            self.push_banner(
                BannerKind::Error,
                t(lang, "banner.state_save_failed").to_string(),
                None,
                Some(err),
                None,
                VIEWS_BOTH,
            );
        }
    }

    /// Simpan perubahan field egress ke config.toml tanpa menyentuh nilai lain.
    fn persist_egress_config(&mut self, mutate: impl FnOnce(&mut Settings)) -> bool {
        let mut next = self.settings.clone();
        mutate(&mut next);
        match config::save_to(&self.env.config_path, &next) {
            Ok(()) => {
                self.settings = next.clone();
                self.draft.connection_mode = next.connection_mode;
                self.draft.custom_proxy_type = next.custom_proxy_type;
                self.draft.custom_proxies = next.custom_proxies;
                self.draft.custom_proxy_index = next.custom_proxy_index;
                self.revalidate_settings();
                true
            }
            Err(err) => {
                let lang = self.lang;
                self.push_banner(
                    BannerKind::Error,
                    t(lang, "banner.config_save_failed").to_string(),
                    None,
                    Some(err),
                    None,
                    VIEWS_BOTH,
                );
                false
            }
        }
    }

    fn bump_egress_hops(&mut self) {
        self.state.egress_hops = self.state.egress_hops.saturating_add(1);
        self.egress.increment_hops();
        self.save_state_file();
    }

    /// Ganti mode koneksi aktif: validasi, simpan config, perbarui runtime, tutup tunnel.
    pub fn set_egress_mode(&mut self, mode: EgressMode, ctx: &egui::Context) {
        let lang = self.lang;
        let entries = egress::parse_proxy_entries(&self.settings.custom_proxies);
        if mode == EgressMode::Custom && entries.is_empty() {
            let msg = t(lang, "conn.custom_error_empty").to_string();
            self.custom_error = Some(msg.clone());
            self.push_banner(BannerKind::Error, msg, None, None, None, VIEWS_ADVANCED);
            return;
        }
        let kind = self.settings.custom_proxy_type;
        let entering_custom = mode == EgressMode::Custom;
        if !self.persist_egress_config(|s| {
            s.connection_mode = mode;
            if entering_custom {
                s.custom_proxy_index = 0;
            }
        }) {
            return;
        }
        if entering_custom {
            self.egress.set_custom(kind, entries, 0);
        }
        self.egress.apply_mode(mode);
        self.egress.clear_upstream_error();
        // Perbarui snapshot segera agar UI merender panel mode baru tanpa
        // harus menunggu snapshot berikutnya dari worker.
        if let Some(snap) = self.snapshot.as_mut() {
            snap.egress.mode = mode;
        }
        let label = mode_label(lang, mode);
        let text = tr(lang, "toast.mode_switched", &[("mode", &label)]);
        self.push_toast(text);
        ctx.request_repaint();
    }

    /// Simpan daftar proxy kustom, lalu aktifkan mode kustom mulai indeks 0.
    pub fn save_custom_proxy(&mut self, kind: ProxyKind, input: &str, ctx: &egui::Context) {
        let lang = self.lang;
        let entries = egress::parse_proxy_entries(input);
        if entries.is_empty() {
            self.custom_error = Some(t(lang, "conn.custom_error_empty").to_string());
            return;
        }
        if !self.persist_egress_config(|s| {
            s.connection_mode = EgressMode::Custom;
            s.custom_proxy_type = kind;
            s.custom_proxies = input.to_string();
            s.custom_proxy_index = 0;
        }) {
            return;
        }
        self.custom_input = input.to_string();
        self.custom_type = kind;
        self.custom_error = None;
        self.egress.set_custom(kind, entries, 0);
        self.egress.apply_mode(EgressMode::Custom);
        self.egress.clear_upstream_error();
        self.push_toast(t(lang, "toast.custom_saved").to_string());
        ctx.request_repaint();
    }

    /// Impor daftar proxy dari file teks (maks 2 MB, 5000 entri valid).
    pub fn import_custom_proxy(&mut self, path: &str, ctx: &egui::Context) {
        let lang = self.lang;
        let full = config::expand_path(path, &self.env.home);
        let read_err = |err: String| tr(lang, "conn.custom_error_read", &[("error", &err)]);
        let meta = match std::fs::metadata(&full) {
            Ok(m) => m,
            Err(e) => {
                self.custom_error = Some(read_err(e.to_string()));
                return;
            }
        };
        if meta.len() > MAX_IMPORT_BYTES {
            self.custom_error = Some(read_err(format!(
                "ukuran {} byte melebihi batas {} byte",
                meta.len(),
                MAX_IMPORT_BYTES
            )));
            return;
        }
        let bytes = match std::fs::read(&full) {
            Ok(b) => b,
            Err(e) => {
                self.custom_error = Some(read_err(e.to_string()));
                return;
            }
        };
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
            self.custom_error = Some(t(lang, "conn.custom_error_empty_file").to_string());
            return;
        }
        let joined = items.join("\n");
        let custom_type = self.custom_type;
        if !self.persist_egress_config(|s| {
            s.connection_mode = EgressMode::Custom;
            s.custom_proxy_type = custom_type;
            s.custom_proxies = joined.clone();
            s.custom_proxy_index = 0;
        }) {
            return;
        }
        let entries = egress::parse_proxy_entries(&joined);
        self.custom_input = joined;
        self.custom_error = None;
        self.custom_import_open = false;
        self.egress.set_custom(self.custom_type, entries, 0);
        self.egress.apply_mode(EgressMode::Custom);
        self.egress.clear_upstream_error();
        let count = items.len().to_string();
        let text = tr(lang, "toast.custom_imported", &[("count", &count)]);
        self.push_toast(text);
        ctx.request_repaint();
    }

    /// Minta IP Tor baru: putar kredensial SOCKS dan tutup semua tunnel aktif.
    pub fn request_tor_new_ip(&mut self, ctx: &egui::Context) {
        let lang = self.lang;
        if !tor_is_running(self.snapshot.as_ref()) {
            self.push_banner(
                BannerKind::Error,
                t(lang, "banner.tor_not_running").to_string(),
                None,
                None,
                None,
                VIEWS_BOTH,
            );
            return;
        }
        self.egress.rotate_tor_credentials();
        self.egress.clear_upstream_error();
        self.bump_egress_hops();
        self.push_toast(t(lang, "toast.tor_rotated").to_string());
        ctx.request_repaint();
    }

    /// Pilih proxy kustom berikutnya dalam daftar.
    pub fn next_custom_proxy(&mut self, ctx: &egui::Context) {
        let lang = self.lang;
        let entries = self.egress.custom_entries();
        if entries.is_empty() {
            self.push_banner(
                BannerKind::Error,
                t(lang, "conn.custom_error_empty").to_string(),
                None,
                None,
                None,
                VIEWS_BOTH,
            );
            return;
        }
        if entries.len() == 1 {
            let label = entries[0].label();
            let text = tr(lang, "toast.custom_single", &[("proxy", &label)]);
            self.push_toast(text);
            return;
        }
        let idx = self.egress.next_custom_index();
        self.egress.clear_upstream_error();
        let label = entries[idx].label();
        let _ = self.persist_egress_config(|s| {
            s.custom_proxy_index = idx;
        });
        self.bump_egress_hops();
        let i = (idx + 1).to_string();
        let n = entries.len().to_string();
        let text = tr(
            lang,
            "toast.custom_next",
            &[("index", &i), ("count", &n), ("proxy", &label)],
        );
        self.push_toast(text);
        ctx.request_repaint();
    }

    /// Aksi "Ambil IP baru" yang mengikuti mode aktif.
    pub fn request_hop(&mut self, ctx: &egui::Context) {
        match self.egress.mode() {
            EgressMode::Warp => self.submit(Operation::Hop, None),
            EgressMode::Tor => self.request_tor_new_ip(ctx),
            EgressMode::Custom => self.next_custom_proxy(ctx),
        }
    }

    /// Validasi path laporan lalu kirim BuildReport; modal tetap terbuka sampai selesai.
    pub fn submit_report(&mut self, ctx: &egui::Context) {
        if self.is_active(Operation::BuildReport) {
            return;
        }
        match report::validate_report_path(&self.report.input, &self.env.home) {
            Ok(path) => {
                self.report.error = None;
                self.report_open = true;
                self.submit(Operation::BuildReport, Some(path));
                ctx.request_repaint();
            }
            Err(err) => {
                self.report.error = Some(err);
            }
        }
    }

    /// Simpan pengaturan (dinormalisasi) ke disk dan terapkan efek sampingnya.
    pub fn save_settings(&mut self, ctx: &egui::Context) {
        self.revalidate_settings();
        if self.validation.has_errors() || !self.settings_dirty() {
            return;
        }
        let normalized = self.validation.normalized.clone();
        match config::save_to(&self.env.config_path, &normalized) {
            Ok(()) => {
                let prev = self.settings.clone();
                let mut autostart_err: Option<String> = None;
                if (normalized.autostart || prev.autostart)
                    && let Err(e) = config::apply_autostart_at(
                        &self.env.autostart_path,
                        normalized.autostart,
                        &self.env.exe,
                        normalized.start_hidden,
                    )
                {
                    autostart_err = Some(e);
                }
                if let Some(worker) = &self.worker {
                    worker.set_interval(normalized.interval_clamped());
                }
                self.lang = resolve_lang(normalized.language, self.env.auto_language);
                self.settings = normalized.clone();
                self.draft = normalized;
                self.revalidate_settings();
                let lang = self.lang;
                match autostart_err {
                    Some(err) => {
                        let title = tr(lang, "settings.autostart_failed", &[("error", &err)]);
                        self.push_banner(
                            BannerKind::Warning,
                            title,
                            None,
                            None,
                            None,
                            VIEWS_ADVANCED,
                        );
                    }
                    None => {
                        let saved = t(lang, "settings.saved").to_string();
                        self.push_toast(saved);
                    }
                }
                ctx.request_repaint();
            }
            Err(err) => {
                let lang = self.lang;
                let title = t(lang, "settings.save_failed").to_string();
                self.push_banner(
                    BannerKind::Error,
                    title,
                    None,
                    Some(err),
                    None,
                    VIEWS_ADVANCED,
                );
            }
        }
    }

    pub fn shutdown(&mut self) {
        if let Some(worker) = self.worker.take() {
            worker.shutdown_and_join();
        }
    }

    fn quit_now(&mut self, ctx: &egui::Context) {
        self.quit = true;
        if let Some(worker) = self.worker.take() {
            worker.shutdown();
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    pub fn request_quit(&mut self, ctx: &egui::Context) {
        self.quit_now(ctx);
    }

    pub fn render(&mut self, ui: &mut egui::Ui) {
        crate::ui::render(self, ui);
    }

    pub fn show_window(&mut self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        self.hidden = false;
    }

    fn tray_note(&self) -> Option<String> {
        let snap = self.snapshot.as_ref()?;
        match snap.egress.mode {
            EgressMode::Tor if !tor_is_running(Some(snap)) => {
                Some(t(self.lang, "health.issue_tor_down").to_string())
            }
            EgressMode::Custom if !snap.egress.custom.valid => {
                Some(t(self.lang, "health.issue_custom_invalid").to_string())
            }
            _ => None,
        }
    }

    fn sync_tray(&mut self, health: Option<Health>) {
        let note = self.tray_note();
        let want = (health, self.lang, note.clone());
        if self.last_tray_state.as_ref() == Some(&want) {
            return;
        }
        if let Some(tray) = &mut self.tray {
            tray.update(health, self.lang, note.as_deref());
            self.last_tray_state = Some(want);
        }
    }

    fn note_health(&mut self, health: Health) {
        if should_notify(self.last_health, health, self.settings.notify_critical) {
            let lang = self.lang;
            let summary = format!("{} — {}", APP_NAME, t(lang, "health.critical"));
            let body = self
                .tray_note()
                .unwrap_or_else(|| t(lang, "dash.desc_critical").to_string());
            std::thread::spawn(move || {
                let _ = notify_rust::Notification::new()
                    .appname(APP_NAME)
                    .summary(&summary)
                    .body(&body)
                    .timeout(notify_rust::Timeout::Milliseconds(6000))
                    .show();
            });
        }
        self.last_health = Some(health);
        self.sync_tray(Some(health));
    }

    fn refresh_health(&mut self) {
        if let Some(health) = self.health() {
            self.note_health(health);
        }
    }

    /// Poll semua event (worker, tray, single instance), shortcut, toast, tema.
    /// Dipanggil setiap frame, termasuk saat jendela tersembunyi.
    pub fn poll(&mut self, ctx: &egui::Context) {
        self.now = ctx.input(|i| i.time);

        // Terapkan tema dan token bila pengaturan atau tema sistem berubah.
        let resolved = theme::resolve_theme(self.settings.theme, ctx.system_theme());
        let animations = self.settings.animations;
        if self.applied_theme != Some((resolved, animations)) {
            theme::apply(ctx, resolved, animations);
            self.tokens = resolved.tokens();
            self.applied_theme = Some((resolved, animations));
        }
        // Token harus mengikuti tema aktif (termasuk saat egui mengganti tema).
        let active_theme = match ctx.theme() {
            egui::Theme::Light => Theme::Light,
            egui::Theme::Dark => Theme::Dark,
        };
        self.tokens = active_theme.tokens();

        // Tutup jendela: sembunyikan tampilan tapi biarkan aplikasi tetap berjalan
        // di latar belakang (proxy, Tor, worker). Jendela hilang dari layar namun
        // aplikasi tetap ada di dock / taskbar. Backend tidak dimatikan.
        if !self.quit && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            self.hidden = true;
        }

        while let Ok(event) = self.events.try_recv() {
            self.handle_worker_event(event);
        }

        let tray_events = tray::poll_events();
        for event in tray_events {
            match event {
                TrayEvent::Open => self.show_window(ctx),
                TrayEvent::Hop => {
                    self.show_window(ctx);
                    self.request_hop(ctx);
                }
                TrayEvent::RepairAll => {
                    self.show_window(ctx);
                    if self.egress.mode() == EgressMode::Warp {
                        self.open_modal(ModalKind::RepairAll);
                    } else {
                        self.view = View::Simple;
                    }
                }
                TrayEvent::Quit => {
                    self.show_window(ctx);
                    self.open_modal(ModalKind::Quit);
                }
            }
        }

        if let Some(rx) = &self.instance_events
            && drain_events(rx) > 0
        {
            self.show_window(ctx);
        }

        if self.modal.is_none() && !self.quit {
            let mut switch: Option<View> = None;
            let mut refresh = false;
            let mut settings = false;
            let mut focus_filter = false;
            ctx.input_mut(|i| {
                for (idx, key) in [egui::Key::Num1, egui::Key::Num2, egui::Key::Num3]
                    .iter()
                    .enumerate()
                {
                    if i.consume_key(egui::Modifiers::COMMAND, *key) {
                        switch = Some(ALL_VIEWS[idx]);
                    }
                }
                if i.consume_key(egui::Modifiers::COMMAND, egui::Key::R)
                    || i.consume_key(egui::Modifiers::NONE, egui::Key::F5)
                {
                    refresh = true;
                }
                if i.consume_key(egui::Modifiers::COMMAND, egui::Key::Comma) {
                    settings = true;
                }
                if self.view == View::Advanced
                    && matches!(
                        self.activity_tab,
                        ActivityTab::Guard | ActivityTab::Opencode
                    )
                    && i.consume_key(egui::Modifiers::COMMAND, egui::Key::F)
                {
                    focus_filter = true;
                }
            });
            if let Some(view) = switch {
                self.view = view;
            }
            if settings {
                self.view = View::Advanced;
                self.focus_settings = true;
            }
            if refresh {
                self.request_refresh();
            }
            if focus_filter {
                self.logs.focus_filter = true;
            }
        }

        // Buang toast kedaluwarsa dan jadwalkan repaint untuk fade.
        let now = self.now;
        self.toasts.retain(|toast| now - toast.born < TOAST_SECS);
        if !self.toasts.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(50));
        }

        self.sync_tray(self.health());
    }

    fn handle_worker_event(&mut self, event: WorkerEvent) {
        match event {
            WorkerEvent::Snapshot(snapshot) => {
                self.snapshot = Some(snapshot);
                self.refresh_health();
            }
            WorkerEvent::DoctorStarted => {
                if let Some(snapshot) = &mut self.snapshot {
                    snapshot.doctor_running = true;
                }
            }
            WorkerEvent::DoctorFinished(result) => {
                match result {
                    Ok(report) => {
                        let ip = report.egress_ip();
                        let verified = report.warp_verified();
                        if let Some(snapshot) = &mut self.snapshot {
                            snapshot.doctor_running = false;
                            snapshot.doctor = Some(report);
                            snapshot.doctor_error = None;
                            if snapshot.connection.egress_ip.is_none() {
                                snapshot.connection.egress_ip = ip.clone();
                            }
                            snapshot.connection.warp_verified =
                                verified && ip.is_some() && snapshot.connection.egress_ip == ip;
                        }
                    }
                    Err(err) => {
                        if let Some(snapshot) = &mut self.snapshot {
                            snapshot.doctor_running = false;
                            snapshot.doctor_error = Some(err);
                        }
                    }
                }
                self.refresh_health();
            }
            WorkerEvent::OperationStarted { op } => {
                if !self.is_pending(op) {
                    let cancel = self
                        .requested
                        .iter()
                        .find(|r| r.op == op)
                        .map(|r| r.cancel.clone())
                        .unwrap_or_else(|| Arc::new(AtomicBool::new(false)));
                    self.pending.push(PendingOp {
                        op,
                        cancel,
                        step: None,
                        slow: false,
                        canceling: false,
                    });
                }
            }
            WorkerEvent::OperationStep { op, step } => {
                if let Some(p) = self.pending.iter_mut().find(|p| p.op == op) {
                    p.step = Some(step);
                }
            }
            WorkerEvent::OperationSlow { op } => {
                if let Some(p) = self.pending.iter_mut().find(|p| p.op == op) {
                    p.slow = true;
                }
            }
            WorkerEvent::OperationFinished { op, outcome } => {
                self.pending.retain(|p| p.op != op);
                self.requested.retain(|r| r.op != op);
                self.handle_outcome(op, outcome);
                self.refresh_health();
            }
        }
    }

    fn handle_outcome(&mut self, op: Operation, outcome: OperationOutcome) {
        let lang = self.lang;
        if outcome.ok {
            match op {
                Operation::Refresh => {}
                Operation::RunDoctor => {
                    self.push_toast(t(lang, "toast.doctor_success").to_string())
                }
                Operation::Hop => self.push_toast(t(lang, "toast.hop_success").to_string()),
                Operation::RepairAll => {
                    let key = if outcome.still_unhealthy {
                        "toast.repair_partial"
                    } else {
                        "toast.repair_success"
                    };
                    self.push_toast(t(lang, key).to_string());
                }
                Operation::RestartKeeper => {
                    self.push_toast(t(lang, "toast.keeper_success").to_string())
                }
                Operation::RestartGuard => {
                    self.push_toast(t(lang, "toast.guard_success").to_string())
                }
                Operation::ReconnectWarp => {
                    self.push_toast(t(lang, "toast.warp_success").to_string())
                }
                Operation::RefreshLogs => {
                    self.push_toast(t(lang, "toast.logs_success").to_string())
                }
                Operation::BuildReport => {
                    if let Some(path) = &outcome.artifact_path {
                        let size = outcome.artifact_size.unwrap_or(0);
                        self.report.last_report = Some((path.clone(), size));
                    }
                    self.report.input = report::default_report_path(&self.env.home, &Local::now())
                        .display()
                        .to_string();
                    self.report_open = false;
                    self.push_toast(t(lang, "toast.report_success").to_string());
                }
                Operation::StartKeeper => {
                    self.push_toast(t(lang, "toast.keeper_started").to_string())
                }
                Operation::StopKeeper => {
                    self.push_toast(t(lang, "toast.keeper_stopped").to_string())
                }
                Operation::StartGuard => {
                    self.push_toast(t(lang, "toast.guard_started").to_string())
                }
                Operation::StopGuard => self.push_toast(t(lang, "toast.guard_stopped").to_string()),
                Operation::StartTor => self.push_toast(t(lang, "toast.tor_started").to_string()),
                Operation::StopTor => self.push_toast(t(lang, "toast.tor_stopped").to_string()),
            }
            return;
        }

        // Gagal / dibatalkan / timeout.
        let output = {
            let trimmed = outcome.output.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        };
        if op == Operation::BuildReport {
            self.push_banner(
                BannerKind::Error,
                t(lang, "banner.report_failed").to_string(),
                None,
                output,
                None,
                VIEWS_ADVANCED,
            );
            return;
        }
        if op == Operation::Refresh {
            self.push_banner(
                BannerKind::Error,
                t(lang, "banner.doctor_failed").to_string(),
                None,
                output,
                None,
                VIEWS_BOTH,
            );
            return;
        }
        let label = op_label(lang, op);
        let title = if outcome.timed_out {
            tr(lang, "banner.op_timeout", &[("op", label)])
        } else if outcome.canceled {
            tr(lang, "banner.op_canceled", &[("op", label)])
        } else {
            tr(lang, "banner.op_failed", &[("op", label)])
        };
        let manual = match outcome.failed_step {
            Some(kind) if kind.needs_root() => Some(self.backend.manual_command(kind)),
            _ => None,
        };
        let hint = if manual.is_some() {
            Some(t(lang, "banner.root_hint").to_string())
        } else {
            None
        };
        let kind = if outcome.canceled || manual.is_some() {
            BannerKind::Warning
        } else {
            BannerKind::Error
        };
        let views = views_for_op(op);
        self.push_banner(kind, title, hint, output, manual, views);
    }

    /// Jumlah operasi yang menunggu di antrean (diminta tetapi belum mulai).
    #[allow(dead_code)]
    pub fn queued_count(&self) -> usize {
        self.requested
            .iter()
            .filter(|r| !self.pending.iter().any(|p| p.op == r.op))
            .count()
    }

    /// Petunjuk lokasi laporan untuk teks sukses (tidak dipakai di UI utama).
    #[allow(dead_code)]
    pub fn last_report_size_kb(&self) -> Option<(PathBuf, u64)> {
        self.report.last_report.clone()
    }
}

/// Judul bagian pengaturan; dipakai test untuk memastikan state awal.
#[allow(dead_code)]
pub fn validate_draft(app: &ControlCenterApp) -> Validation {
    config::validate_settings(&app.draft, &app.env.home, &app.env.path_env)
}

/// Kunci i18n untuk ringkasan status yang cocok dengan kesehatan saat ini.
pub fn summary_key(health: Health) -> (&'static str, &'static str) {
    match health {
        Health::Healthy => ("dash.summary_healthy", "dash.desc_healthy"),
        Health::Warning => ("dash.summary_warning", "dash.desc_warning"),
        Health::Critical => ("dash.summary_critical", "dash.desc_critical"),
    }
}

/// Ringkasan waktu pemeriksaan doctor.
pub fn doctor_error_message(lang: Language, err: &DoctorError) -> String {
    match err {
        DoctorError::TimedOut => t(lang, "doctor.error_timeout").to_string(),
        DoctorError::Canceled => t(lang, "doctor.error_canceled").to_string(),
        DoctorError::Spawn(detail) => tr(lang, "doctor.error_spawn", &[("detail", detail)]),
        DoctorError::Failed(detail) => tr(lang, "doctor.error_failed", &[("detail", detail)]),
    }
}

/// Stempel waktu untuk label "Diperbarui".
#[allow(dead_code)]
pub fn short_time(ts: i64) -> String {
    crate::util::format_short_time(ts)
}

#[allow(dead_code)]
pub fn fresh_ts() -> i64 {
    now_ts()
}

/// Notifikasi desktop hanya saat status berubah menjadi kritis (dan diaktifkan).
pub fn should_notify(prev: Option<Health>, next: Health, enabled: bool) -> bool {
    enabled && matches!(prev, Some(p) if p != Health::Critical) && next == Health::Critical
}

impl eframe::App for ControlCenterApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.render(ui);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notify_only_on_transition_to_critical() {
        assert!(!should_notify(None, Health::Critical, true));
        assert!(should_notify(Some(Health::Healthy), Health::Critical, true));
        assert!(should_notify(Some(Health::Warning), Health::Critical, true));
        assert!(!should_notify(
            Some(Health::Critical),
            Health::Critical,
            true
        ));
        assert!(!should_notify(
            Some(Health::Critical),
            Health::Warning,
            true
        ));
        assert!(!should_notify(
            Some(Health::Warning),
            Health::Critical,
            false
        ));
        assert!(!should_notify(Some(Health::Healthy), Health::Warning, true));
    }

    #[test]
    fn views_for_each_operation() {
        for op in [
            Operation::Refresh,
            Operation::RunDoctor,
            Operation::Hop,
            Operation::RepairAll,
            Operation::RestartKeeper,
            Operation::RestartGuard,
            Operation::ReconnectWarp,
            Operation::StartKeeper,
            Operation::StopKeeper,
            Operation::StartGuard,
            Operation::StopGuard,
            Operation::StartTor,
            Operation::StopTor,
        ] {
            assert_eq!(views_for_op(op), VIEWS_BOTH, "{op:?}");
        }
        for op in [Operation::RefreshLogs, Operation::BuildReport] {
            assert_eq!(views_for_op(op), VIEWS_ADVANCED, "{op:?}");
        }
        for op in [
            Operation::Refresh,
            Operation::RunDoctor,
            Operation::Hop,
            Operation::RepairAll,
            Operation::RestartKeeper,
            Operation::RestartGuard,
            Operation::ReconnectWarp,
            Operation::RefreshLogs,
            Operation::BuildReport,
            Operation::StartKeeper,
            Operation::StopKeeper,
            Operation::StartGuard,
            Operation::StopGuard,
            Operation::StartTor,
            Operation::StopTor,
        ] {
            assert!(!views_for_op(op).contains(&View::Ranking), "{op:?}");
        }
    }

    #[test]
    fn stop_kinds_map_to_confirmation_modal_and_operation() {
        assert_eq!(StopKind::Keeper.modal(), ModalKind::StopKeeper);
        assert_eq!(StopKind::Guard.modal(), ModalKind::StopGuard);
        assert_eq!(StopKind::Tor.modal(), ModalKind::StopTor);
        assert_eq!(
            ModalKind::StopKeeper.operation(),
            Some(Operation::StopKeeper)
        );
        assert_eq!(ModalKind::StopGuard.operation(), Some(Operation::StopGuard));
        assert_eq!(ModalKind::StopTor.operation(), Some(Operation::StopTor));
    }
}
