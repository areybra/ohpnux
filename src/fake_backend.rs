#![allow(dead_code)]
//! Backend palsu untuk test komponen dan worker.

use crate::commands::CommandResult;
use crate::model::{
    CheckLevel, CommandKind, ConnectionInfo, ConnectionMode, DoctorCheck, DoctorError,
    DoctorReport, EgressMode, EgressStatus, GuardState, LogTail, ServiceState, Services, Settings,
    Snapshot, TokenStats, TorStatus, WarpStatus,
};
use crate::report::ReportData;
use crate::sources::Backend;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub const DEFAULT_IP: &str = "2a09:bac5:3a1b:37f5::593:80";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Call {
    Snapshot,
    Doctor,
    Command(CommandKind),
    ReportData,
    Launch,
    WaitSocks,
}

#[derive(Clone, Debug)]
pub struct FakeState {
    pub installed: bool,
    pub guard_state: Result<GuardState, String>,
    pub keeper: ServiceState,
    pub guard: ServiceState,
    pub warp: WarpStatus,
    pub mode: ConnectionMode,
    pub protocol: String,
    pub egress_ip: Option<String>,
    pub guard_log: Vec<String>,
    pub opencode_log: Vec<String>,
    pub egress: EgressStatus,
    pub tokens: TokenStats,
}

impl FakeState {
    pub fn healthy() -> Self {
        Self {
            installed: true,
            guard_state: Ok(GuardState {
                blacklist: vec!["2a09:bac5:3a19:15f".into()],
                last_hop: 1_798_472_247,
                last_ok_hop: 1_798_472_247,
                hops: 204,
                failed_hops: 0,
                backoff_until: 0,
                current: DEFAULT_IP.into(),
                ..Default::default()
            }),
            keeper: ServiceState::Active,
            guard: ServiceState::Active,
            warp: WarpStatus::Connected,
            mode: ConnectionMode::Proxy { port: 40000 },
            protocol: "MASQUE".into(),
            egress_ip: Some(DEFAULT_IP.into()),
            guard_log: vec![
                "12-28 22:37:19 wall detected — rotating WARP /64".into(),
                "12-28 22:37:27 rotated #204: old -> 2a09:...::593:80 ✓".into(),
            ],
            opencode_log: vec![
                "timestamp=2026-12-28T15:44:55.460Z level=INFO message=event".into(),
            ],
            egress: EgressStatus {
                mode: EgressMode::Warp,
                proxy_listening: true,
                proxy_error: None,
                tor: TorStatus::Running {
                    host: "127.0.0.1".into(),
                    port: 9050,
                },
                custom: Default::default(),
                egress_ip: None,
            },
            tokens: TokenStats::default(),
        }
    }
}

/// Laporan doctor sehat dengan IP egress tertentu.
pub fn ok_doctor(ip: &str) -> DoctorReport {
    let checks = vec![
        DoctorCheck {
            level: CheckLevel::Pass,
            text: "keeper service (root)".into(),
        },
        DoctorCheck {
            level: CheckLevel::Pass,
            text: "warp tunnel: connected".into(),
        },
        DoctorCheck {
            level: CheckLevel::Pass,
            text: "isolated proxy mode active (port 40000 / SSH safe)".into(),
        },
        DoctorCheck {
            level: CheckLevel::Pass,
            text: format!("egress is cloudflare (warp verified): {ip}"),
        },
        DoctorCheck {
            level: CheckLevel::Pass,
            text: "zen-guard service (user)".into(),
        },
        DoctorCheck {
            level: CheckLevel::Pass,
            text: "opencode entry → lane".into(),
        },
    ];
    let raw = format!(
        "  ✓ keeper service (root)\n  ✓ warp tunnel: connected\n  ✓ isolated proxy mode active (port 40000 / SSH safe)\n  ✓ egress is cloudflare (warp verified): {ip}\n  ✓ zen-guard service (user)\n    rotations so far: 204 · used-up /64s (until the daily reset): 48\n  ✓ opencode entry → lane\n"
    );
    DoctorReport {
        raw,
        checks,
        rotations: Some(204),
        used_up: Some(48),
        checked_at: crate::util::now_ts(),
    }
}

pub struct FakeBackend {
    state: Mutex<FakeState>,
    calls: Mutex<Vec<Call>>,
    doctor_queue: Mutex<VecDeque<Result<DoctorReport, DoctorError>>>,
    doctor_delay: Mutex<Duration>,
    command_results: Mutex<HashMap<CommandKind, VecDeque<CommandResult>>>,
    command_delays: Mutex<HashMap<CommandKind, Duration>>,
    launch_result: Mutex<Result<(), String>>,
    simulate_effect: AtomicBool,
    socks_queue: Mutex<VecDeque<bool>>,
}

impl FakeBackend {
    pub fn new() -> Self {
        Self::with_state(FakeState::healthy())
    }

    pub fn with_state(state: FakeState) -> Self {
        Self {
            state: Mutex::new(state),
            calls: Mutex::new(Vec::new()),
            doctor_queue: Mutex::new(VecDeque::new()),
            doctor_delay: Mutex::new(Duration::ZERO),
            command_results: Mutex::new(HashMap::new()),
            command_delays: Mutex::new(HashMap::new()),
            launch_result: Mutex::new(Ok(())),
            simulate_effect: AtomicBool::new(true),
            socks_queue: Mutex::new(VecDeque::new()),
        }
    }

    fn st(&self) -> MutexGuard<'_, FakeState> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn record(&self, call: Call) {
        self.calls
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(call);
    }

    pub fn calls(&self) -> Vec<Call> {
        self.calls.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn count(&self, call: &Call) -> usize {
        self.calls().iter().filter(|c| *c == call).count()
    }

    pub fn doctor_calls(&self) -> usize {
        self.count(&Call::Doctor)
    }

    pub fn command_calls(&self, kind: CommandKind) -> usize {
        self.count(&Call::Command(kind))
    }

    pub fn queue_doctor(&self, result: Result<DoctorReport, DoctorError>) {
        self.doctor_queue
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push_back(result);
    }

    pub fn set_doctor_delay(&self, delay: Duration) {
        *self.doctor_delay.lock().unwrap_or_else(|e| e.into_inner()) = delay;
    }

    pub fn queue_command(&self, kind: CommandKind, result: CommandResult) {
        self.command_results
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entry(kind)
            .or_default()
            .push_back(result);
    }

    pub fn set_command_delay(&self, kind: CommandKind, delay: Duration) {
        self.command_delays
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(kind, delay);
    }

    pub fn set_launch_result(&self, result: Result<(), String>) {
        *self.launch_result.lock().unwrap_or_else(|e| e.into_inner()) = result;
    }

    pub fn set_simulate_effect(&self, enabled: bool) {
        self.simulate_effect.store(enabled, Ordering::SeqCst);
    }

    pub fn set_keeper(&self, state: ServiceState) {
        self.st().keeper = state;
    }

    pub fn set_guard(&self, state: ServiceState) {
        self.st().guard = state;
    }

    pub fn set_warp(&self, status: WarpStatus) {
        self.st().warp = status;
    }

    pub fn set_installed(&self, installed: bool) {
        self.st().installed = installed;
    }

    pub fn set_guard_state(&self, state: Result<GuardState, String>) {
        self.st().guard_state = state;
    }

    pub fn set_logs(&self, guard: Vec<String>, opencode: Vec<String>) {
        let mut st = self.st();
        st.guard_log = guard;
        st.opencode_log = opencode;
    }

    pub fn set_egress(&self, ip: Option<String>) {
        self.st().egress_ip = ip;
    }

    pub fn set_egress_status(&self, egress: EgressStatus) {
        self.st().egress = egress;
    }

    pub fn set_tokens(&self, tokens: TokenStats) {
        self.st().tokens = tokens;
    }

    pub fn set_tor(&self, tor: TorStatus) {
        self.st().egress.tor = tor;
    }

    pub fn queue_socks_ready(&self, ready: bool) {
        self.socks_queue
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push_back(ready);
    }

    fn default_doctor(&self) -> DoctorReport {
        let st = self.st();
        let ip = st
            .egress_ip
            .clone()
            .or_else(|| match &st.guard_state {
                Ok(gs) if !gs.current.is_empty() => Some(gs.current.clone()),
                _ => None,
            })
            .unwrap_or_else(|| DEFAULT_IP.into());
        ok_doctor(&ip)
    }

    fn apply_effect(&self, kind: CommandKind) {
        if !self.simulate_effect.load(Ordering::SeqCst) {
            return;
        }
        let mut st = self.st();
        match kind {
            CommandKind::RestartKeeper => st.keeper = ServiceState::Active,
            CommandKind::RestartGuard => st.guard = ServiceState::Active,
            CommandKind::ReconnectWarp => st.warp = WarpStatus::Connected,
            CommandKind::Hop => {
                let next = format!(
                    "2a09:bac5:3a1b:37f5::594:{}",
                    81 + (crate::util::now_ts_nanos() % 20)
                );
                st.egress_ip = Some(next.clone());
                if let Ok(gs) = &mut st.guard_state {
                    gs.hops += 1;
                    gs.last_hop = crate::util::now_ts();
                    gs.last_ok_hop = gs.last_hop;
                    gs.current = next;
                }
                // Skrip hop menghentikan keeper sementara; worker harus memulihkannya.
                st.keeper = ServiceState::Inactive;
            }
            CommandKind::StartKeeper => st.keeper = ServiceState::Active,
            CommandKind::StopKeeper => st.keeper = ServiceState::Inactive,
            CommandKind::StartGuard => st.guard = ServiceState::Active,
            CommandKind::StopGuard => st.guard = ServiceState::Inactive,
            CommandKind::StopTor => st.egress.tor = TorStatus::NotRunning,
            CommandKind::StartTor => {}
            CommandKind::Doctor => {}
        }
    }
}

impl Default for FakeBackend {
    fn default() -> Self {
        Self::new()
    }
}

fn sleep_cancelable(delay: Duration, cancel: &AtomicBool) -> bool {
    let start = Instant::now();
    while start.elapsed() < delay {
        if cancel.load(Ordering::SeqCst) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(5).min(delay.saturating_sub(start.elapsed())));
    }
    cancel.load(Ordering::SeqCst)
}

impl Backend for FakeBackend {
    fn installed(&self) -> bool {
        self.st().installed
    }

    fn snapshot(&self, include_logs: bool) -> Snapshot {
        self.record(Call::Snapshot);
        let st = self.st();
        let egress_ip = st.egress_ip.clone().or_else(|| match &st.guard_state {
            Ok(gs) if !gs.current.is_empty() => Some(gs.current.clone()),
            _ => None,
        });
        let (guard_log, opencode_log) = if include_logs {
            (
                LogTail {
                    lines: st.guard_log.clone(),
                    error: None,
                },
                LogTail {
                    lines: st.opencode_log.clone(),
                    error: None,
                },
            )
        } else {
            (LogTail::default(), LogTail::default())
        };
        Snapshot {
            fetched_at: crate::util::now_ts(),
            installed: st.installed,
            guard_state: st.guard_state.clone(),
            services: Services {
                keeper: st.keeper,
                guard: st.guard,
            },
            connection: ConnectionInfo {
                mode: st.mode.clone(),
                warp_status: st.warp,
                protocol: st.protocol.clone(),
                egress_ip,
                warp_verified: false,
            },
            guard_log,
            opencode_log,
            doctor: None,
            doctor_running: false,
            doctor_error: None,
            egress: st.egress.clone(),
            tokens: st.tokens.clone(),
        }
    }

    fn run_doctor(&self, cancel: &AtomicBool) -> Result<DoctorReport, DoctorError> {
        self.record(Call::Doctor);
        let delay = *self.doctor_delay.lock().unwrap_or_else(|e| e.into_inner());
        if !delay.is_zero() && sleep_cancelable(delay, cancel) {
            return Err(DoctorError::Canceled);
        }
        let queued = self
            .doctor_queue
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .pop_front();
        match queued {
            Some(result) => result,
            None => Ok(self.default_doctor()),
        }
    }

    fn run_command(&self, kind: CommandKind, cancel: &AtomicBool) -> CommandResult {
        self.record(Call::Command(kind));
        // Skrip hop menghentikan keeper lebih dulu; keeper harus dipulihkan
        // walaupun hop gagal atau dibatalkan.
        if kind == CommandKind::Hop && self.simulate_effect.load(Ordering::SeqCst) {
            self.st().keeper = ServiceState::Inactive;
        }
        let delay = self
            .command_delays
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&kind)
            .copied()
            .unwrap_or(Duration::ZERO);
        if !delay.is_zero() && sleep_cancelable(delay, cancel) {
            return CommandResult {
                canceled: true,
                ..Default::default()
            };
        }
        let queued = self
            .command_results
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entry(kind)
            .or_default()
            .pop_front();
        let result = queued.unwrap_or(CommandResult {
            exit_code: Some(0),
            stdout: format!("ok {kind:?}"),
            ..Default::default()
        });
        if result.ok() {
            self.apply_effect(kind);
        }
        result
    }

    fn report_data(&self, doctor: Option<&DoctorReport>) -> ReportData {
        self.record(Call::ReportData);
        let st = self.st();
        let doctor_txt = match doctor {
            Some(report) => report.raw.clone(),
            None => "(Doctor belum dijalankan saat laporan dibuat.)\n".into(),
        };
        let state_json = match &st.guard_state {
            Ok(state) => serde_json::to_string_pretty(state).unwrap_or_else(|_| "{}".into()),
            Err(e) => format!("# state.json tidak dapat dibaca: {e}\n"),
        };
        ReportData {
            doctor_txt,
            state_json,
            guard_log: format!("{}\n", st.guard_log.join("\n")),
            system_txt: format!(
                "os: FakeOS\nguard: {:?}\nkeeper: {:?}\nwarp: {:?}\n",
                st.guard, st.keeper, st.warp
            ),
            app_txt: format!(
                "app: {}\nversion: {}\n",
                crate::model::APP_NAME,
                crate::model::APP_VERSION
            ),
            egress_txt: "egress_mode: Warp\nproxy_listening: false\n".into(),
        }
    }

    fn launch_opencode(&self, _settings: &Settings) -> Result<(), String> {
        self.record(Call::Launch);
        self.launch_result
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    fn manual_command(&self, kind: CommandKind) -> String {
        format!("MANUAL {kind:?}")
    }

    fn token_stats(&self) -> TokenStats {
        self.st().tokens.clone()
    }

    fn wait_socks_ready(&self) -> bool {
        self.record(Call::WaitSocks);
        let ready = self
            .socks_queue
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .pop_front()
            .unwrap_or_else(|| {
                self.st().egress.tor
                    == TorStatus::Running {
                        host: "127.0.0.1".into(),
                        port: 9050,
                    }
            });
        if ready {
            self.set_tor(TorStatus::Running {
                host: "127.0.0.1".into(),
                port: 9050,
            });
        }
        ready
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_stats_roundtrip_through_fake_backend() {
        let backend = FakeBackend::new();
        assert!(!backend.token_stats().available);
        let tokens = TokenStats {
            available: true,
            sessions: 4,
            projects: 2,
            input: 1000,
            output: 500,
            cache_read: 250,
            cache_write: 125,
            reasoning: 80,
            cost: 1.2345,
            updated_at: 1_798_472_247,
        };
        backend.set_tokens(tokens.clone());
        assert_eq!(backend.token_stats(), tokens);
        let snapshot = backend.snapshot(false);
        assert_eq!(snapshot.tokens, tokens);
        assert_eq!(snapshot.tokens.total(), 1875);

        let empty = TokenStats {
            available: true,
            sessions: 1,
            input: 3,
            output: 4,
            cache_read: 5,
            cache_write: 6,
            ..TokenStats::default()
        };
        assert_eq!(empty.total(), 18);
    }
}
