//! Thread latar: snapshot cepat berkala, doctor terjadwal, antrean operasi.

use crate::commands::CommandResult;
use crate::model::{
    CommandKind, DoctorCache, DoctorError, DoctorReport, Operation, OperationOutcome, ServiceState,
    Snapshot,
};
use crate::report::{ReportData, write_report_zip};
use crate::sources::{Backend, has_tunnel_or_egress_failure};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub type Wake = Arc<dyn Fn() + Send + Sync>;

#[derive(Debug)]
pub enum WorkerCommand {
    #[allow(dead_code)]
    Refresh,
    Submit {
        op: Operation,
        report_path: Option<PathBuf>,
        cancel: Arc<AtomicBool>,
    },
    SetInterval(u64),
    Shutdown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Doctor,
    #[allow(dead_code)]
    Snapshot,
    RestartKeeper,
    RestartGuard,
    ReconnectWarp,
    Hop,
    RecoverKeeper,
    Report,
    Logs,
    StartKeeper,
    StopKeeper,
    StartGuard,
    StopGuard,
    StartTor,
    StopTor,
}

impl Step {
    pub fn key(self) -> &'static str {
        match self {
            Step::Doctor => "step.doctor",
            Step::Snapshot => "step.snapshot",
            Step::RestartKeeper => "step.restart_keeper",
            Step::RestartGuard => "step.restart_guard",
            Step::ReconnectWarp => "step.reconnect_warp",
            Step::Hop => "step.hop",
            Step::RecoverKeeper => "step.recover_keeper",
            Step::Report => "step.report",
            Step::Logs => "step.logs",
            Step::StartKeeper => "step.start_keeper",
            Step::StopKeeper => "step.stop_keeper",
            Step::StartGuard => "step.start_guard",
            Step::StopGuard => "step.stop_guard",
            Step::StartTor => "step.start_tor",
            Step::StopTor => "step.stop_tor",
        }
    }
}

#[derive(Clone, Debug)]
#[allow(clippy::large_enum_variant)]
pub enum WorkerEvent {
    Snapshot(Snapshot),
    DoctorStarted,
    DoctorFinished(Result<DoctorReport, DoctorError>),
    OperationStarted {
        op: Operation,
    },
    OperationStep {
        op: Operation,
        step: Step,
    },
    OperationSlow {
        op: Operation,
    },
    OperationFinished {
        op: Operation,
        outcome: OperationOutcome,
    },
}

#[derive(Clone, Debug)]
pub struct WorkerConfig {
    pub interval_secs: u64,
    pub slow_after: Duration,
    pub initial_refresh: bool,
    pub tor_start_timeout: Duration,
    pub socks_poll: Duration,
}

impl Default for WorkerConfig {
    fn default() -> Self {
        Self {
            interval_secs: 10,
            slow_after: Duration::from_secs(90),
            initial_refresh: true,
            tor_start_timeout: Duration::from_secs(60),
            socks_poll: Duration::from_millis(500),
        }
    }
}

pub struct WorkerHandle {
    cmd_tx: Sender<WorkerCommand>,
    join: Option<JoinHandle<()>>,
}

impl WorkerHandle {
    pub fn spawn(
        backend: Arc<dyn Backend>,
        config: WorkerConfig,
        wake: Wake,
    ) -> (Self, Receiver<WorkerEvent>) {
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let (ev_tx, ev_rx) = mpsc::channel();
        let worker = Worker {
            backend,
            events: ev_tx,
            wake,
            interval: Duration::from_secs(config.interval_secs.clamp(5, 3600)),
            slow_after: config.slow_after,
            tor_start_timeout: config.tor_start_timeout,
            socks_poll: config.socks_poll,
            cache: DoctorCache::default(),
        };
        let join = std::thread::Builder::new()
            .name("openhop-worker".into())
            .spawn(move || worker.run(cmd_rx, config))
            .expect("gagal membuat thread worker");
        (
            Self {
                cmd_tx,
                join: Some(join),
            },
            ev_rx,
        )
    }

    #[allow(dead_code)]
    pub fn refresh(&self) {
        let _ = self.cmd_tx.send(WorkerCommand::Refresh);
    }

    pub fn submit(&self, op: Operation, report_path: Option<PathBuf>, cancel: Arc<AtomicBool>) {
        let _ = self.cmd_tx.send(WorkerCommand::Submit {
            op,
            report_path,
            cancel,
        });
    }

    pub fn set_interval(&self, secs: u64) {
        let _ = self.cmd_tx.send(WorkerCommand::SetInterval(secs));
    }

    pub fn shutdown(&self) {
        let _ = self.cmd_tx.send(WorkerCommand::Shutdown);
    }

    /// Kirim berhenti lalu tunggu thread selesai (untuk test).
    pub fn shutdown_and_join(mut self) {
        let _ = self.cmd_tx.send(WorkerCommand::Shutdown);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

impl Drop for WorkerHandle {
    fn drop(&mut self) {
        let _ = self.cmd_tx.send(WorkerCommand::Shutdown);
        // Thread tidak di-join di sini: keluar aplikasi tidak boleh tertahan
        // oleh perintah yang masih berjalan.
    }
}

struct Worker {
    backend: Arc<dyn Backend>,
    events: Sender<WorkerEvent>,
    wake: Wake,
    interval: Duration,
    slow_after: Duration,
    tor_start_timeout: Duration,
    socks_poll: Duration,
    cache: DoctorCache,
}

impl Worker {
    fn emit(&self, event: WorkerEvent) {
        let _ = self.events.send(event);
        (self.wake)();
    }

    fn merged_snapshot(&self, include_logs: bool) -> Snapshot {
        let mut snap = self.backend.snapshot(include_logs);
        snap.doctor = self.cache.report.clone();
        snap.doctor_running = self.cache.running;
        snap.doctor_error = self.cache.error.clone();
        let fresh_ip = snap.connection.egress_ip.clone();
        if let Some(doc) = &self.cache.report {
            let doc_ip = doc.egress_ip();
            if fresh_ip.is_none() {
                snap.connection.egress_ip = doc_ip.clone();
            }
            snap.connection.warp_verified =
                doc.warp_verified() && (doc_ip.is_some() && snap.connection.egress_ip == doc_ip);
        }
        snap
    }

    fn emit_snapshot(&self, include_logs: bool) -> Snapshot {
        let snap = self.merged_snapshot(include_logs);
        self.emit(WorkerEvent::Snapshot(snap.clone()));
        snap
    }

    fn run(mut self, cmd_rx: Receiver<WorkerCommand>, config: WorkerConfig) {
        self.emit_snapshot(true);
        if config.initial_refresh {
            self.op_refresh();
        }
        let mut last_periodic = Instant::now();

        loop {
            let deadline = last_periodic + self.interval;
            let timeout = deadline.saturating_duration_since(Instant::now());
            match cmd_rx.recv_timeout(timeout) {
                Ok(WorkerCommand::Shutdown) => break,
                Ok(WorkerCommand::SetInterval(secs)) => {
                    self.interval = Duration::from_secs(secs.clamp(5, 3600));
                    last_periodic = Instant::now();
                }
                Ok(WorkerCommand::Refresh) => {
                    self.op_refresh();
                    last_periodic = Instant::now();
                }
                Ok(WorkerCommand::Submit {
                    op,
                    report_path,
                    cancel,
                }) => {
                    self.execute(op, report_path, cancel);
                    last_periodic = Instant::now();
                }
                Err(RecvTimeoutError::Timeout) => {
                    self.emit_snapshot(true);
                    last_periodic = Instant::now();
                }
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
    }

    /// Jalankan doctor dan perbarui cache. Hasil lama dipertahankan saat error.
    fn do_doctor(&mut self) -> Result<DoctorReport, DoctorError> {
        self.cache.running = true;
        self.emit(WorkerEvent::DoctorStarted);
        let cancel = AtomicBool::new(false);
        let result = self.backend.run_doctor(&cancel);
        self.cache.running = false;
        match &result {
            Ok(report) => {
                self.cache.report = Some(report.clone());
                self.cache.error = None;
            }
            Err(err) => {
                self.cache.error = Some(err.clone());
            }
        }
        self.emit(WorkerEvent::DoctorFinished(result.clone()));
        result
    }

    fn op_refresh(&mut self) {
        self.emit(WorkerEvent::OperationStarted {
            op: Operation::Refresh,
        });
        self.emit(WorkerEvent::OperationStep {
            op: Operation::Refresh,
            step: Step::Doctor,
        });
        let result = self.do_doctor();
        self.emit_snapshot(true);
        let outcome = match result {
            Ok(_) => OperationOutcome::ok(""),
            Err(err) => doctor_failure_outcome(&err),
        };
        self.emit(WorkerEvent::OperationFinished {
            op: Operation::Refresh,
            outcome,
        });
    }

    fn execute(&mut self, op: Operation, report_path: Option<PathBuf>, cancel: Arc<AtomicBool>) {
        self.emit(WorkerEvent::OperationStarted { op });
        match op {
            Operation::Refresh => {
                self.emit(WorkerEvent::OperationStep {
                    op,
                    step: Step::Doctor,
                });
                let result = self.do_doctor();
                self.emit_snapshot(true);
                let outcome = match result {
                    Ok(_) => OperationOutcome::ok(""),
                    Err(err) => doctor_failure_outcome(&err),
                };
                self.emit(WorkerEvent::OperationFinished { op, outcome });
            }
            Operation::RunDoctor => {
                self.emit(WorkerEvent::OperationStep {
                    op,
                    step: Step::Doctor,
                });
                let result = self.do_doctor();
                self.emit_snapshot(true);
                let outcome = match result {
                    Ok(_) => OperationOutcome::ok(""),
                    Err(err) => doctor_failure_outcome(&err),
                };
                self.emit(WorkerEvent::OperationFinished { op, outcome });
            }
            Operation::RestartKeeper
            | Operation::RestartGuard
            | Operation::ReconnectWarp
            | Operation::StartKeeper
            | Operation::StopKeeper
            | Operation::StartGuard
            | Operation::StopGuard
            | Operation::StopTor => {
                let kind = op.command_kind().expect("operasi perintah tunggal");
                self.emit(WorkerEvent::OperationStep {
                    op,
                    step: step_for_command(kind),
                });
                let result = self.run_command_watch(kind, &cancel, None);
                self.emit_snapshot(true);
                let outcome = OperationOutcome::from_result(&result, Some(kind));
                self.emit(WorkerEvent::OperationFinished { op, outcome });
            }
            Operation::StartTor => self.op_start_tor(cancel),
            Operation::Hop => self.op_hop(cancel),
            Operation::RepairAll => self.op_repair_all(cancel),
            Operation::RefreshLogs => {
                self.emit(WorkerEvent::OperationStep {
                    op,
                    step: Step::Logs,
                });
                self.emit_snapshot(true);
                self.emit(WorkerEvent::OperationFinished {
                    op,
                    outcome: OperationOutcome::ok(""),
                });
            }
            Operation::BuildReport => self.op_build_report(op, report_path),
        }
    }

    fn op_start_tor(&mut self, cancel: Arc<AtomicBool>) {
        let op = Operation::StartTor;
        let kind = CommandKind::StartTor;
        self.emit(WorkerEvent::OperationStep {
            op,
            step: Step::StartTor,
        });
        let result = self.run_command_watch(kind, &cancel, None);
        let mut outcome = OperationOutcome::from_result(&result, Some(kind));
        if outcome.ok {
            let start = Instant::now();
            loop {
                if cancel.load(std::sync::atomic::Ordering::SeqCst) {
                    outcome = OperationOutcome::failed("StartTor dibatalkan.");
                    outcome.canceled = true;
                    outcome.failed_step = Some(kind);
                    break;
                }
                if self.backend.wait_socks_ready() {
                    break;
                }
                if start.elapsed() >= self.tor_start_timeout {
                    outcome = OperationOutcome::failed(
                        "Tor tidak menjawab di SOCKS 127.0.0.1:9050 sampai batas waktu.",
                    );
                    outcome.timed_out = true;
                    outcome.failed_step = Some(kind);
                    break;
                }
                std::thread::sleep(self.socks_poll);
            }
        }
        self.emit_snapshot(true);
        self.emit(WorkerEvent::OperationFinished { op, outcome });
    }

    fn op_hop(&mut self, cancel: Arc<AtomicBool>) {
        let op = Operation::Hop;
        self.emit(WorkerEvent::OperationStep {
            op,
            step: Step::Hop,
        });
        let result = self.run_command_watch(CommandKind::Hop, &cancel, Some(self.slow_after));

        // Pemulihan: pastikan keeper aktif kembali, termasuk setelah hop gagal/dibatalkan.
        let pre = self.backend.snapshot(false);
        let mut recovery_failure: Option<CommandResult> = None;
        if pre.services.keeper != ServiceState::Active {
            self.emit(WorkerEvent::OperationStep {
                op,
                step: Step::RecoverKeeper,
            });
            let recovery_cancel = Arc::new(AtomicBool::new(false));
            let rec = self.run_command_watch(CommandKind::RestartKeeper, &recovery_cancel, None);
            if !rec.ok() {
                recovery_failure = Some(rec);
            }
        }
        let final_snapshot = self.emit_snapshot(true);

        let mut outcome = OperationOutcome::from_result(&result, Some(CommandKind::Hop));
        if let Some(rec) = recovery_failure {
            outcome.ok = false;
            outcome.failed_step = Some(CommandKind::RestartKeeper);
            let extra = rec.output();
            if !extra.is_empty() {
                if !outcome.output.is_empty() {
                    outcome.output.push('\n');
                }
                outcome.output.push_str(&extra);
            }
        }
        outcome.still_unhealthy =
            !outcome.ok && final_snapshot.health() != crate::model::Health::Healthy;
        self.emit(WorkerEvent::OperationFinished { op, outcome });
    }

    fn op_repair_all(&mut self, cancel: Arc<AtomicBool>) {
        let op = Operation::RepairAll;
        self.emit(WorkerEvent::OperationStep {
            op,
            step: Step::Doctor,
        });
        let first = self.do_doctor();
        let snapshot1 = self.emit_snapshot(true);
        if let Err(err) = first {
            self.emit(WorkerEvent::OperationFinished {
                op,
                outcome: doctor_failure_outcome(&err),
            });
            return;
        }

        let mut failure: Option<(CommandKind, CommandResult)> = None;

        if snapshot1.services.keeper != ServiceState::Active {
            self.emit(WorkerEvent::OperationStep {
                op,
                step: Step::RestartKeeper,
            });
            let res = self.run_command_watch(CommandKind::RestartKeeper, &cancel, None);
            if !res.ok() {
                failure = Some((CommandKind::RestartKeeper, res));
            }
        }
        if failure.is_none() && snapshot1.services.guard != ServiceState::Active {
            self.emit(WorkerEvent::OperationStep {
                op,
                step: Step::RestartGuard,
            });
            let res = self.run_command_watch(CommandKind::RestartGuard, &cancel, None);
            if !res.ok() {
                failure = Some((CommandKind::RestartGuard, res));
            }
        }
        if failure.is_none() {
            let tunnel_bad = snapshot1.connection.warp_status
                != crate::model::WarpStatus::Connected
                || self
                    .cache
                    .report
                    .as_ref()
                    .is_some_and(has_tunnel_or_egress_failure);
            if tunnel_bad {
                self.emit(WorkerEvent::OperationStep {
                    op,
                    step: Step::ReconnectWarp,
                });
                let res = self.run_command_watch(CommandKind::ReconnectWarp, &cancel, None);
                if !res.ok() {
                    failure = Some((CommandKind::ReconnectWarp, res));
                }
            }
        }

        if let Some((kind, res)) = failure {
            self.emit_snapshot(true);
            let mut outcome = OperationOutcome::from_result(&res, Some(kind));
            outcome.ok = false;
            self.emit(WorkerEvent::OperationFinished { op, outcome });
            return;
        }

        // Doctor kedua untuk memastikan hasil perbaikan.
        self.emit(WorkerEvent::OperationStep {
            op,
            step: Step::Doctor,
        });
        let second = self.do_doctor();
        let final_snapshot = self.emit_snapshot(true);
        let outcome = match second {
            Ok(_) => {
                let mut o = OperationOutcome::ok("");
                o.still_unhealthy = final_snapshot.health() != crate::model::Health::Healthy;
                o
            }
            Err(err) => doctor_failure_outcome(&err),
        };
        self.emit(WorkerEvent::OperationFinished { op, outcome });
    }

    fn op_build_report(&mut self, op: Operation, report_path: Option<PathBuf>) {
        self.emit(WorkerEvent::OperationStep {
            op,
            step: Step::Report,
        });
        let outcome = self.build_report(report_path);
        self.emit(WorkerEvent::OperationFinished { op, outcome });
    }

    fn build_report(&self, report_path: Option<PathBuf>) -> OperationOutcome {
        let Some(path) = report_path else {
            return OperationOutcome::failed("Lokasi simpan laporan tidak diberikan.");
        };
        let data: ReportData = self.backend.report_data(self.cache.report.as_ref());
        match write_report_zip(&path, &data, &chrono::Local::now()) {
            Ok(size) => {
                let mut o = OperationOutcome::ok(path.display().to_string());
                o.artifact_path = Some(path);
                o.artifact_size = Some(size);
                o
            }
            Err(err) => OperationOutcome::failed(err),
        }
    }

    fn run_command_watch(
        &self,
        kind: CommandKind,
        cancel: &Arc<AtomicBool>,
        slow_after: Option<Duration>,
    ) -> CommandResult {
        let backend = self.backend.clone();
        let cancel_flag = cancel.clone();
        let (tx, rx) = mpsc::channel();
        let _ = std::thread::Builder::new()
            .name(format!("openhop-cmd-{kind:?}"))
            .spawn(move || {
                let result = backend.run_command(kind, &cancel_flag);
                let _ = tx.send(result);
            });
        let start = Instant::now();
        let mut slow_sent = false;
        loop {
            match rx.recv_timeout(Duration::from_millis(20)) {
                Ok(result) => return result,
                Err(RecvTimeoutError::Timeout) => {
                    if let Some(limit) = slow_after
                        && !slow_sent
                        && start.elapsed() >= limit
                    {
                        slow_sent = true;
                        self.emit(WorkerEvent::OperationSlow { op: Operation::Hop });
                    }
                }
                Err(RecvTimeoutError::Disconnected) => {
                    return CommandResult {
                        spawn_error: Some("Thread perintah berhenti tak terduga.".into()),
                        ..Default::default()
                    };
                }
            }
        }
    }
}

fn step_for_command(kind: CommandKind) -> Step {
    match kind {
        CommandKind::Doctor => Step::Doctor,
        CommandKind::Hop => Step::Hop,
        CommandKind::RestartKeeper => Step::RestartKeeper,
        CommandKind::RestartGuard => Step::RestartGuard,
        CommandKind::ReconnectWarp => Step::ReconnectWarp,
        CommandKind::StartKeeper => Step::StartKeeper,
        CommandKind::StopKeeper => Step::StopKeeper,
        CommandKind::StartGuard => Step::StartGuard,
        CommandKind::StopGuard => Step::StopGuard,
        CommandKind::StartTor => Step::StartTor,
        CommandKind::StopTor => Step::StopTor,
    }
}

pub fn doctor_detail(err: &DoctorError) -> String {
    match err {
        DoctorError::TimedOut => "doctor: batas waktu 120 detik terlampaui".into(),
        DoctorError::Canceled => "doctor: dibatalkan".into(),
        DoctorError::Spawn(detail) => detail.clone(),
        DoctorError::Failed(detail) => detail.clone(),
    }
}

fn doctor_failure_outcome(err: &DoctorError) -> OperationOutcome {
    let mut outcome = OperationOutcome::failed(doctor_detail(err));
    outcome.timed_out = matches!(err, DoctorError::TimedOut);
    outcome.canceled = matches!(err, DoctorError::Canceled);
    outcome.failed_step = Some(CommandKind::Doctor);
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake_backend::{Call, FakeBackend, FakeState, ok_doctor};
    use crate::model::{
        CheckLevel, ConnectionMode, DoctorCheck, EgressMode, GuardState, Health, TokenStats,
        TorStatus, WarpStatus,
    };
    use std::sync::Mutex;

    fn wait_events<F>(
        rx: &Receiver<WorkerEvent>,
        mut collected: Vec<WorkerEvent>,
        timeout: Duration,
        mut done: F,
    ) -> (Vec<WorkerEvent>, bool)
    where
        F: FnMut(&WorkerEvent) -> bool,
    {
        let start = Instant::now();
        loop {
            let remaining = timeout.saturating_sub(start.elapsed());
            if remaining.is_zero() {
                return (collected, false);
            }
            match rx.recv_timeout(remaining) {
                Ok(ev) => {
                    let finished = done(&ev);
                    collected.push(ev);
                    if finished {
                        return (collected, true);
                    }
                }
                Err(_) => return (collected, false),
            }
        }
    }

    fn is_finished(op: Operation) -> impl FnMut(&WorkerEvent) -> bool {
        move |ev| matches!(ev, WorkerEvent::OperationFinished { op: o, .. } if *o == op)
    }

    fn noop_wake() -> Wake {
        Arc::new(|| {})
    }

    fn test_config() -> WorkerConfig {
        WorkerConfig {
            interval_secs: 3600,
            slow_after: Duration::from_millis(40),
            initial_refresh: false,
            tor_start_timeout: Duration::from_millis(200),
            socks_poll: Duration::from_millis(10),
        }
    }

    fn last_snapshot(events: &[WorkerEvent]) -> Option<Snapshot> {
        events.iter().rev().find_map(|ev| match ev {
            WorkerEvent::Snapshot(s) => Some(s.clone()),
            _ => None,
        })
    }

    fn finish_outcome(events: &[WorkerEvent], op: Operation) -> Option<OperationOutcome> {
        events.iter().rev().find_map(|ev| match ev {
            WorkerEvent::OperationFinished { op: o, outcome } if *o == op => Some(outcome.clone()),
            _ => None,
        })
    }

    fn healthy_state() -> FakeState {
        FakeState::healthy()
    }

    #[test]
    fn start_runs_snapshot_then_doctor() {
        let backend = Arc::new(FakeBackend::with_state(healthy_state()));
        let config = WorkerConfig {
            initial_refresh: true,
            ..test_config()
        };
        let (handle, rx) = WorkerHandle::spawn(backend.clone(), config, noop_wake());
        let mut events = Vec::new();
        let start = Instant::now();
        let ok = loop {
            match rx.recv_timeout(Duration::from_secs(2)) {
                Ok(ev) => {
                    let last = matches!(
                        ev,
                        WorkerEvent::OperationFinished {
                            op: Operation::Refresh,
                            ..
                        }
                    );
                    events.push(ev);
                    if last {
                        break true;
                    }
                }
                Err(_) => break false,
            }
        };
        assert!(ok, "event awal tidak lengkap dalam 2 dtk: {events:?}");
        let _ = start;
        // Snapshot awal dikirim sebelum doctor.
        assert!(matches!(events[0], WorkerEvent::Snapshot(_)));
        assert!(
            events
                .iter()
                .any(|e| matches!(e, WorkerEvent::DoctorStarted))
        );
        assert!(
            events
                .iter()
                .any(|e| matches!(e, WorkerEvent::DoctorFinished(Ok(_))))
        );
        assert!(events.iter().any(|e| matches!(
            e,
            WorkerEvent::OperationStarted {
                op: Operation::Refresh
            }
        )));
        // Urutan panggilan backend: snapshot dulu, baru doctor.
        let calls = backend.calls();
        let first_snapshot = calls.iter().position(|c| *c == Call::Snapshot).unwrap();
        let first_doctor = calls.iter().position(|c| *c == Call::Doctor).unwrap();
        assert!(
            first_snapshot < first_doctor,
            "snapshot awal harus sebelum doctor: {calls:?}"
        );
        let snap = last_snapshot(&events).unwrap();
        assert!(snap.doctor.is_some());
        assert_eq!(snap.health(), Health::Healthy);
        let outcome = finish_outcome(&events, Operation::Refresh).unwrap();
        assert!(outcome.ok);
        handle.shutdown_and_join();
    }

    #[test]
    fn periodic_interval_does_not_run_doctor() {
        let backend = Arc::new(FakeBackend::with_state(healthy_state()));
        let (handle, rx) = WorkerHandle::spawn(backend.clone(), test_config(), noop_wake());
        let (events, _) = wait_events(&rx, Vec::new(), Duration::from_millis(150), |_| false);
        handle.refresh();
        let (events2, ok) = wait_events(
            &rx,
            events,
            Duration::from_secs(2),
            is_finished(Operation::Refresh),
        );
        assert!(ok, "refresh manual tidak selesai");
        assert_eq!(backend.count(&Call::Doctor), 1);
        // Doctor tidak berjalan sebelum Refresh manual: tidak ada DoctorStarted
        // sebelum OperationStarted(Refresh) yang dikirim oleh handle.refresh().
        let refresh_start = events2
            .iter()
            .position(|e| {
                matches!(
                    e,
                    WorkerEvent::OperationStarted {
                        op: Operation::Refresh
                    }
                )
            })
            .unwrap();
        assert!(events2[..refresh_start].iter().all(|e| !matches!(
            e,
            WorkerEvent::DoctorStarted | WorkerEvent::DoctorFinished(_)
        )));
        handle.shutdown_and_join();
    }

    #[test]
    fn periodic_snapshots_skip_doctor() {
        let backend = Arc::new(FakeBackend::with_state(healthy_state()));
        let config = WorkerConfig {
            interval_secs: 5,
            slow_after: Duration::from_millis(40),
            initial_refresh: false,
            ..test_config()
        };
        let (handle, rx) = WorkerHandle::spawn(backend.clone(), config, noop_wake());
        // Tunggu snapshot awal.
        let (events, ok) = wait_events(&rx, Vec::new(), Duration::from_millis(300), |ev| {
            matches!(ev, WorkerEvent::Snapshot(_))
        });
        assert!(ok);
        handle.shutdown_and_join();
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, WorkerEvent::DoctorStarted))
        );
        assert_eq!(backend.count(&Call::Doctor), 0);
        // SetInterval juga tidak memicu doctor.
        let backend2 = Arc::new(FakeBackend::with_state(healthy_state()));
        let (handle2, rx2) = WorkerHandle::spawn(backend2.clone(), test_config(), noop_wake());
        handle2.set_interval(12);
        let (events2, _) = wait_events(&rx2, Vec::new(), Duration::from_millis(150), |_| false);
        handle2.shutdown_and_join();
        assert!(
            !events2
                .iter()
                .any(|e| matches!(e, WorkerEvent::DoctorStarted))
        );
        assert_eq!(backend2.count(&Call::Doctor), 0);
    }

    #[test]
    fn refresh_keeps_stale_doctor_on_timeout() {
        let backend = Arc::new(FakeBackend::with_state(healthy_state()));
        let (handle, rx) = WorkerHandle::spawn(backend.clone(), test_config(), noop_wake());
        // Refresh pertama: sukses.
        handle.refresh();
        let (events, ok) = wait_events(
            &rx,
            Vec::new(),
            Duration::from_secs(2),
            is_finished(Operation::Refresh),
        );
        assert!(ok);
        let snap1 = last_snapshot(&events).unwrap();
        assert!(snap1.doctor.is_some());
        assert!(snap1.doctor_error.is_none());
        assert_eq!(snap1.health(), Health::Healthy);

        // Refresh kedua: timeout, hasil lama dipertahankan, status kuning.
        backend.queue_doctor(Err(DoctorError::TimedOut));
        handle.refresh();
        let (events2, ok) = wait_events(
            &rx,
            Vec::new(),
            Duration::from_secs(2),
            is_finished(Operation::Refresh),
        );
        assert!(ok);
        let outcome = finish_outcome(&events2, Operation::Refresh).unwrap();
        assert!(!outcome.ok);
        assert!(outcome.timed_out);
        assert_eq!(outcome.failed_step, Some(CommandKind::Doctor));
        let snap2 = last_snapshot(&events2).unwrap();
        assert!(snap2.doctor.is_some(), "doctor lama harus tetap ada");
        assert_eq!(snap2.doctor_error, Some(DoctorError::TimedOut));
        assert_eq!(snap2.health(), Health::Warning);
        assert!(
            events2
                .iter()
                .any(|e| matches!(e, WorkerEvent::DoctorFinished(Err(DoctorError::TimedOut))))
        );
        handle.shutdown_and_join();
    }

    #[test]
    fn refresh_uses_new_doctor_result_and_health() {
        let backend = Arc::new(FakeBackend::with_state(healthy_state()));
        let (handle, rx) = WorkerHandle::spawn(backend.clone(), test_config(), noop_wake());
        let mut warn = ok_doctor("2a09:bac5:3a1b:37f5::593:80");
        warn.checks.push(DoctorCheck {
            level: CheckLevel::Warn,
            text: "opencode entry doesn't point at the lane — reinstall".into(),
        });
        backend.queue_doctor(Ok(warn));
        handle.refresh();
        let (events, ok) = wait_events(
            &rx,
            Vec::new(),
            Duration::from_secs(2),
            is_finished(Operation::Refresh),
        );
        assert!(ok);
        let snap = last_snapshot(&events).unwrap();
        assert_eq!(snap.health(), Health::Warning);
        assert!(finish_outcome(&events, Operation::Refresh).unwrap().ok);
        handle.shutdown_and_join();
    }

    #[test]
    fn repair_all_restarts_down_services_and_reconnects_warp_then_doctor_again() {
        let mut state = healthy_state();
        state.keeper = ServiceState::Inactive;
        state.warp = WarpStatus::Disconnected;
        let backend = Arc::new(FakeBackend::with_state(state));
        let mut bad = ok_doctor("2a09:bac5:3a1b:37f5::593:80");
        bad.checks.retain(|c| c.level != CheckLevel::Fail);
        bad.checks.push(DoctorCheck {
            level: CheckLevel::Fail,
            text: "warp not connected — sudo systemctl restart opencode-unlimited-keeper".into(),
        });
        backend.queue_doctor(Ok(bad));
        backend.queue_doctor(Ok(ok_doctor("2a09:bac5:3a1b:37f5::593:80")));
        let (handle, rx) = WorkerHandle::spawn(backend.clone(), test_config(), noop_wake());
        handle.submit(Operation::RepairAll, None, Arc::new(AtomicBool::new(false)));
        let (events, ok) = wait_events(
            &rx,
            Vec::new(),
            Duration::from_secs(3),
            is_finished(Operation::RepairAll),
        );
        assert!(ok, "repair tidak selesai");

        assert_eq!(backend.count(&Call::Doctor), 2);
        assert_eq!(backend.count(&Call::Command(CommandKind::RestartKeeper)), 1);
        assert_eq!(backend.count(&Call::Command(CommandKind::RestartGuard)), 0);
        assert_eq!(backend.count(&Call::Command(CommandKind::ReconnectWarp)), 1);
        let outcome = finish_outcome(&events, Operation::RepairAll).unwrap();
        assert!(outcome.ok, "{outcome:?}");
        assert!(!outcome.still_unhealthy);
        let snap = last_snapshot(&events).unwrap();
        assert_eq!(snap.services.keeper, ServiceState::Active);
        assert_eq!(snap.connection.warp_status, WarpStatus::Connected);
        assert_eq!(snap.health(), Health::Healthy);
        // Langkah yang dilaporkan berurutan.
        let steps: Vec<Step> = events
            .iter()
            .filter_map(|e| match e {
                WorkerEvent::OperationStep { step, .. } => Some(*step),
                _ => None,
            })
            .collect();
        assert_eq!(
            steps,
            vec![
                Step::Doctor,
                Step::RestartKeeper,
                Step::ReconnectWarp,
                Step::Doctor
            ]
        );
        handle.shutdown_and_join();
    }

    #[test]
    fn repair_all_with_guard_only_down_and_tunnel_failure_in_doctor() {
        let mut state = healthy_state();
        state.guard = ServiceState::Inactive;
        let backend = Arc::new(FakeBackend::with_state(state));
        let mut bad = ok_doctor("2a09:bac5:3a1b:37f5::593:80");
        bad.checks.push(DoctorCheck {
            level: CheckLevel::Fail,
            text: "egress is NOT warp (1.2.3.4) — tunnel is lying, restart keeper".into(),
        });
        // Restart guard berhasil, reconnect warp dipanggil karena doctor gagal egress.
        backend.queue_doctor(Ok(bad));
        backend.queue_doctor(Ok(ok_doctor("2a09:bac5:3a1b:37f5::593:80")));
        let (handle, rx) = WorkerHandle::spawn(backend.clone(), test_config(), noop_wake());
        handle.submit(Operation::RepairAll, None, Arc::new(AtomicBool::new(false)));
        let (events, ok) = wait_events(
            &rx,
            Vec::new(),
            Duration::from_secs(3),
            is_finished(Operation::RepairAll),
        );
        assert!(ok);
        assert_eq!(backend.count(&Call::Command(CommandKind::RestartKeeper)), 0);
        assert_eq!(backend.count(&Call::Command(CommandKind::RestartGuard)), 1);
        assert_eq!(backend.count(&Call::Command(CommandKind::ReconnectWarp)), 1);
        assert_eq!(backend.count(&Call::Doctor), 2);
        assert!(finish_outcome(&events, Operation::RepairAll).unwrap().ok);
        handle.shutdown_and_join();
    }

    #[test]
    fn repair_all_stops_when_restart_fails() {
        let mut state = healthy_state();
        state.keeper = ServiceState::Inactive;
        let backend = Arc::new(FakeBackend::with_state(state));
        backend.queue_doctor(Ok(ok_doctor("2a09:bac5:3a1b:37f5::593:80")));
        backend.queue_command(
            CommandKind::RestartKeeper,
            CommandResult {
                exit_code: Some(126),
                stderr: "Error executing command as another user: Request dismissed".into(),
                ..Default::default()
            },
        );
        let (handle, rx) = WorkerHandle::spawn(backend.clone(), test_config(), noop_wake());
        handle.submit(Operation::RepairAll, None, Arc::new(AtomicBool::new(false)));
        let (events, ok) = wait_events(
            &rx,
            Vec::new(),
            Duration::from_secs(3),
            is_finished(Operation::RepairAll),
        );
        assert!(ok);
        let outcome = finish_outcome(&events, Operation::RepairAll).unwrap();
        assert!(!outcome.ok);
        assert_eq!(outcome.failed_step, Some(CommandKind::RestartKeeper));
        assert_eq!(outcome.exit_code, Some(126));
        assert_eq!(backend.count(&Call::Doctor), 1);
        assert_eq!(backend.count(&Call::Command(CommandKind::RestartGuard)), 0);
        assert!(last_snapshot(&events).is_some());
        handle.shutdown_and_join();
    }

    #[test]
    fn hop_emits_slow_event_then_recovers_keeper_without_doctor() {
        let mut state = healthy_state();
        state.keeper = ServiceState::Active;
        let backend = Arc::new(FakeBackend::with_state(state));
        backend.set_command_delay(CommandKind::Hop, Duration::from_millis(160));
        let config = WorkerConfig {
            interval_secs: 3600,
            slow_after: Duration::from_millis(30),
            initial_refresh: false,
            ..test_config()
        };
        let (handle, rx) = WorkerHandle::spawn(backend.clone(), config, noop_wake());
        handle.submit(Operation::Hop, None, Arc::new(AtomicBool::new(false)));
        let (events, ok) = wait_events(
            &rx,
            Vec::new(),
            Duration::from_secs(3),
            is_finished(Operation::Hop),
        );
        assert!(ok, "hop tidak selesai");
        let slow_count = events
            .iter()
            .filter(|e| matches!(e, WorkerEvent::OperationSlow { op: Operation::Hop }))
            .count();
        assert_eq!(
            slow_count, 1,
            "event lambat harus dikirim sekali: {events:?}"
        );
        let outcome = finish_outcome(&events, Operation::Hop).unwrap();
        assert!(outcome.ok, "{outcome:?}");
        assert_eq!(backend.count(&Call::Command(CommandKind::Hop)), 1);
        assert_eq!(backend.count(&Call::Command(CommandKind::RestartKeeper)), 1);
        assert_eq!(
            backend.count(&Call::Doctor),
            0,
            "hop tidak menjalankan doctor otomatis"
        );
        let snap = last_snapshot(&events).unwrap();
        assert_eq!(snap.services.keeper, ServiceState::Active);
        assert!(snap.connection.egress_ip.is_some());
        assert!(snap.connection.egress_ip.as_deref() != Some("2a09:bac5:3a1b:37f5::593:80"));
        let steps: Vec<Step> = events
            .iter()
            .filter_map(|e| match e {
                WorkerEvent::OperationStep { step, .. } => Some(*step),
                _ => None,
            })
            .collect();
        assert_eq!(steps, vec![Step::Hop, Step::RecoverKeeper]);
        handle.shutdown_and_join();
    }

    #[test]
    fn hop_cancel_outcome_and_keeper_recovery() {
        let backend = Arc::new(FakeBackend::with_state(healthy_state()));
        backend.set_command_delay(CommandKind::Hop, Duration::from_secs(5));
        let config = WorkerConfig {
            interval_secs: 3600,
            slow_after: Duration::from_secs(30),
            initial_refresh: false,
            ..test_config()
        };
        let (handle, rx) = WorkerHandle::spawn(backend.clone(), config, noop_wake());
        let cancel = Arc::new(AtomicBool::new(false));
        handle.submit(Operation::Hop, None, cancel.clone());
        // Tunggu hop mulai, lalu batalkan.
        let (mut events, ok) = wait_events(&rx, Vec::new(), Duration::from_secs(2), |ev| {
            matches!(
                ev,
                WorkerEvent::OperationStep {
                    step: Step::Hop,
                    ..
                }
            )
        });
        assert!(ok, "hop tidak mulai");
        std::thread::sleep(Duration::from_millis(30));
        cancel.store(true, std::sync::atomic::Ordering::SeqCst);
        let (events2, ok) = wait_events(
            &rx,
            events,
            Duration::from_secs(2),
            is_finished(Operation::Hop),
        );
        events = events2;
        assert!(ok, "hop tidak selesai setelah batal");
        let outcome = finish_outcome(&events, Operation::Hop).unwrap();
        assert!(!outcome.ok);
        assert!(outcome.canceled);
        assert_eq!(outcome.failed_step, Some(CommandKind::Hop));
        assert_eq!(backend.count(&Call::Command(CommandKind::RestartKeeper)), 1);
        assert_eq!(backend.count(&Call::Doctor), 0);
        let snap = last_snapshot(&events).unwrap();
        assert_eq!(snap.services.keeper, ServiceState::Active);
        handle.shutdown_and_join();
    }

    #[test]
    fn hop_without_keeper_recovery_needed_and_recovery_failure() {
        // Keeper tetap aktif setelah hop (fake effect dimatikan): tidak ada RestartKeeper.
        let backend = Arc::new(FakeBackend::with_state(healthy_state()));
        backend.set_simulate_effect(false);
        let (handle, rx) = WorkerHandle::spawn(backend.clone(), test_config(), noop_wake());
        handle.submit(Operation::Hop, None, Arc::new(AtomicBool::new(false)));
        let (events, ok) = wait_events(
            &rx,
            Vec::new(),
            Duration::from_secs(2),
            is_finished(Operation::Hop),
        );
        assert!(ok);
        assert!(finish_outcome(&events, Operation::Hop).unwrap().ok);
        assert_eq!(backend.count(&Call::Command(CommandKind::RestartKeeper)), 0);
        handle.shutdown_and_join();

        // Pemulihan keeper gagal → outcome gagal pada langkah RestartKeeper.
        let backend2 = Arc::new(FakeBackend::with_state(healthy_state()));
        backend2.queue_command(
            CommandKind::RestartKeeper,
            CommandResult {
                exit_code: Some(126),
                stderr: "dismissed".into(),
                ..Default::default()
            },
        );
        let (handle2, rx2) = WorkerHandle::spawn(backend2.clone(), test_config(), noop_wake());
        handle2.submit(Operation::Hop, None, Arc::new(AtomicBool::new(false)));
        let (events2, ok) = wait_events(
            &rx2,
            Vec::new(),
            Duration::from_secs(2),
            is_finished(Operation::Hop),
        );
        assert!(ok);
        let outcome = finish_outcome(&events2, Operation::Hop).unwrap();
        assert!(!outcome.ok);
        assert_eq!(outcome.failed_step, Some(CommandKind::RestartKeeper));
        handle2.shutdown_and_join();
    }

    #[test]
    fn refresh_logs_and_build_report() {
        let mut state = healthy_state();
        state.guard_log = vec!["baris satu".into(), "baris dua".into()];
        state.opencode_log = vec!["opencode aktif".into()];
        let backend = Arc::new(FakeBackend::with_state(state));
        let (handle, rx) = WorkerHandle::spawn(backend.clone(), test_config(), noop_wake());

        handle.submit(
            Operation::RefreshLogs,
            None,
            Arc::new(AtomicBool::new(false)),
        );
        let (events, ok) = wait_events(
            &rx,
            Vec::new(),
            Duration::from_secs(2),
            is_finished(Operation::RefreshLogs),
        );
        assert!(ok);
        assert!(finish_outcome(&events, Operation::RefreshLogs).unwrap().ok);
        let snap = last_snapshot(&events).unwrap();
        assert_eq!(snap.guard_log.lines, vec!["baris satu", "baris dua"]);
        assert_eq!(snap.opencode_log.lines, vec!["opencode aktif"]);

        let dir = std::env::temp_dir().join(format!(
            "openhop-worker-report-{}-{}",
            std::process::id(),
            crate::util::now_ts_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("laporan.zip");
        handle.submit(
            Operation::BuildReport,
            Some(path.clone()),
            Arc::new(AtomicBool::new(false)),
        );
        let (events, ok) = wait_events(
            &rx,
            Vec::new(),
            Duration::from_secs(2),
            is_finished(Operation::BuildReport),
        );
        assert!(ok);
        let outcome = finish_outcome(&events, Operation::BuildReport).unwrap();
        assert!(outcome.ok, "{outcome:?}");
        assert_eq!(outcome.artifact_path, Some(path.clone()));
        let size = outcome.artifact_size.unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(bytes.len() as u64, size);
        let entries = crate::report::read_zip_for_test(&bytes).unwrap();
        let names: Vec<&str> = entries.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "doctor.txt",
                "state.json",
                "guard.log",
                "system.txt",
                "app.txt",
                "egress.txt"
            ]
        );
        assert!(String::from_utf8_lossy(&entries[2].1).contains("baris dua"));
        assert_eq!(backend.count(&Call::ReportData), 1);
        assert_eq!(backend.doctor_calls(), 0);

        // Menulis ke path yang sudah ada harus gagal tanpa menimpa.
        handle.submit(
            Operation::BuildReport,
            Some(path.clone()),
            Arc::new(AtomicBool::new(false)),
        );
        let (events, ok) = wait_events(
            &rx,
            Vec::new(),
            Duration::from_secs(2),
            is_finished(Operation::BuildReport),
        );
        assert!(ok);
        let outcome = finish_outcome(&events, Operation::BuildReport).unwrap();
        assert!(!outcome.ok);
        assert!(outcome.artifact_path.is_none());
        assert!(outcome.output.contains("sudah ada"), "{}", outcome.output);
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        handle.shutdown_and_join();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn single_commands_report_outcome_and_snapshot() {
        let mut state = healthy_state();
        state.guard = ServiceState::Inactive;
        let backend = Arc::new(FakeBackend::with_state(state));
        let (handle, rx) = WorkerHandle::spawn(backend.clone(), test_config(), noop_wake());
        handle.submit(
            Operation::RestartGuard,
            None,
            Arc::new(AtomicBool::new(false)),
        );
        let (events, ok) = wait_events(
            &rx,
            Vec::new(),
            Duration::from_secs(2),
            is_finished(Operation::RestartGuard),
        );
        assert!(ok);
        let outcome = finish_outcome(&events, Operation::RestartGuard).unwrap();
        assert!(outcome.ok);
        assert_eq!(outcome.failed_step, None);
        let snap = last_snapshot(&events).unwrap();
        assert_eq!(snap.services.guard, ServiceState::Active);
        assert_eq!(backend.count(&Call::Command(CommandKind::RestartGuard)), 1);

        // Dokter manual.
        handle.submit(Operation::RunDoctor, None, Arc::new(AtomicBool::new(false)));
        let (events, ok) = wait_events(
            &rx,
            Vec::new(),
            Duration::from_secs(2),
            is_finished(Operation::RunDoctor),
        );
        assert!(ok);
        assert!(finish_outcome(&events, Operation::RunDoctor).unwrap().ok);
        assert_eq!(backend.doctor_calls(), 1);
        handle.shutdown_and_join();
    }

    #[test]
    fn guard_state_backoff_and_failed_hops_give_warning() {
        let mut state = healthy_state();
        state.guard_state = Ok(GuardState {
            hops: 3,
            failed_hops: 2,
            backoff_until: crate::util::now_ts() + 600,
            current: "2a09:bac5:3a1b:37f5::593:80".into(),
            ..Default::default()
        });
        let backend = Arc::new(FakeBackend::with_state(state));
        let (handle, rx) = WorkerHandle::spawn(backend.clone(), test_config(), noop_wake());
        handle.refresh();
        let (events, ok) = wait_events(
            &rx,
            Vec::new(),
            Duration::from_secs(2),
            is_finished(Operation::Refresh),
        );
        assert!(ok);
        let snap = last_snapshot(&events).unwrap();
        assert_eq!(snap.health(), Health::Warning);
        assert_eq!(snap.connection.mode, ConnectionMode::Proxy { port: 40000 });
        assert!(snap.connection.egress_ip.is_some());
        handle.shutdown_and_join();
    }

    #[test]
    fn report_without_path_fails_cleanly() {
        let backend = Arc::new(FakeBackend::with_state(healthy_state()));
        let (handle, rx) = WorkerHandle::spawn(backend.clone(), test_config(), noop_wake());
        handle.submit(
            Operation::BuildReport,
            None,
            Arc::new(AtomicBool::new(false)),
        );
        let (events, ok) = wait_events(
            &rx,
            Vec::new(),
            Duration::from_secs(2),
            is_finished(Operation::BuildReport),
        );
        assert!(ok);
        let outcome = finish_outcome(&events, Operation::BuildReport).unwrap();
        assert!(!outcome.ok);
        assert_eq!(backend.count(&Call::ReportData), 0);
        handle.shutdown_and_join();
    }

    #[test]
    fn queue_serializes_operations_in_order() {
        let backend = Arc::new(FakeBackend::with_state(healthy_state()));
        backend.set_command_delay(CommandKind::Hop, Duration::from_millis(80));
        let (handle, rx) = WorkerHandle::spawn(backend.clone(), test_config(), noop_wake());
        handle.submit(Operation::Hop, None, Arc::new(AtomicBool::new(false)));
        handle.submit(
            Operation::RestartGuard,
            None,
            Arc::new(AtomicBool::new(false)),
        );
        let (mut events, ok) = wait_events(
            &rx,
            Vec::new(),
            Duration::from_secs(3),
            is_finished(Operation::RestartGuard),
        );
        assert!(ok, "antrean tidak selesai");
        let finished: Vec<Operation> = events
            .iter()
            .filter_map(|e| match e {
                WorkerEvent::OperationFinished { op, .. } => Some(*op),
                _ => None,
            })
            .collect();
        assert_eq!(finished, vec![Operation::Hop, Operation::RestartGuard]);
        // Tidak ada dua OperationStarted bersarang: setiap Started diikuti Finished sebelum Started berikutnya.
        let starts: Vec<Operation> = events
            .iter()
            .filter_map(|e| match e {
                WorkerEvent::OperationStarted { op } => Some(*op),
                _ => None,
            })
            .collect();
        assert_eq!(starts, vec![Operation::Hop, Operation::RestartGuard]);
        events.clear();
        handle.shutdown_and_join();
    }

    #[test]
    fn disconnected_channel_stops_worker() {
        let backend = Arc::new(FakeBackend::with_state(healthy_state()));
        let (handle, rx) = WorkerHandle::spawn(backend.clone(), test_config(), noop_wake());
        drop(rx); // penerima event hilang
        handle.submit(Operation::Refresh, None, Arc::new(AtomicBool::new(false)));
        drop(handle);
        // Tidak ada panic; thread berhenti sendiri saat channel perintah ditutup.
        let _ = backend.calls();
    }

    #[test]
    fn keeper_and_guard_start_stop_commands_emit_outcome_and_snapshot() {
        let mut state = healthy_state();
        state.keeper = ServiceState::Inactive;
        state.guard = ServiceState::Inactive;
        let backend = Arc::new(FakeBackend::with_state(state));
        let (handle, rx) = WorkerHandle::spawn(backend.clone(), test_config(), noop_wake());
        for (op, kind) in [
            (Operation::StartKeeper, CommandKind::StartKeeper),
            (Operation::StopKeeper, CommandKind::StopKeeper),
            (Operation::StartGuard, CommandKind::StartGuard),
            (Operation::StopGuard, CommandKind::StopGuard),
        ] {
            handle.submit(op, None, Arc::new(AtomicBool::new(false)));
            let (events, ok) =
                wait_events(&rx, Vec::new(), Duration::from_secs(2), is_finished(op));
            assert!(ok, "{op:?} tidak selesai");
            let outcome = finish_outcome(&events, op).unwrap();
            assert!(outcome.ok, "{outcome:?}");
            assert_eq!(backend.count(&Call::Command(kind)), 1, "{kind:?}");
            let snap = last_snapshot(&events).expect("snapshot setelah perintah");
            match op {
                Operation::StartKeeper => assert_eq!(snap.services.keeper, ServiceState::Active),
                Operation::StopKeeper => assert_eq!(snap.services.keeper, ServiceState::Inactive),
                Operation::StartGuard => assert_eq!(snap.services.guard, ServiceState::Active),
                Operation::StopGuard => assert_eq!(snap.services.guard, ServiceState::Inactive),
                _ => unreachable!(),
            }
        }
        handle.shutdown_and_join();
    }

    #[test]
    fn start_tor_polls_until_socks_ready_then_snapshots() {
        let mut state = healthy_state();
        state.egress.tor = TorStatus::NotRunning;
        let backend = Arc::new(FakeBackend::with_state(state));
        backend.queue_socks_ready(false);
        backend.queue_socks_ready(false);
        backend.queue_socks_ready(true);
        let (handle, rx) = WorkerHandle::spawn(backend.clone(), test_config(), noop_wake());
        handle.submit(Operation::StartTor, None, Arc::new(AtomicBool::new(false)));
        let (events, ok) = wait_events(
            &rx,
            Vec::new(),
            Duration::from_secs(2),
            is_finished(Operation::StartTor),
        );
        assert!(ok, "StartTor tidak selesai");
        let outcome = finish_outcome(&events, Operation::StartTor).unwrap();
        assert!(outcome.ok, "{outcome:?}");
        assert!(!outcome.timed_out);
        assert_eq!(backend.count(&Call::Command(CommandKind::StartTor)), 1);
        assert_eq!(backend.count(&Call::WaitSocks), 3);
        let snap = last_snapshot(&events).expect("snapshot setelah Tor siap");
        assert!(matches!(
            snap.egress.tor,
            TorStatus::Running { port: 9050, .. }
        ));
        handle.shutdown_and_join();
    }

    #[test]
    fn start_tor_timeout_marks_timed_out_and_failed_step() {
        let mut state = healthy_state();
        state.egress.tor = TorStatus::NotRunning;
        let backend = Arc::new(FakeBackend::with_state(state));
        let (handle, rx) = WorkerHandle::spawn(backend.clone(), test_config(), noop_wake());
        handle.submit(Operation::StartTor, None, Arc::new(AtomicBool::new(false)));
        let (events, ok) = wait_events(
            &rx,
            Vec::new(),
            Duration::from_secs(3),
            is_finished(Operation::StartTor),
        );
        assert!(ok, "StartTor timeout tidak selesai");
        let outcome = finish_outcome(&events, Operation::StartTor).unwrap();
        assert!(!outcome.ok);
        assert!(outcome.timed_out);
        assert_eq!(outcome.failed_step, Some(CommandKind::StartTor));
        assert!(backend.count(&Call::WaitSocks) >= 1);
        let snap = last_snapshot(&events).expect("snapshot setelah timeout");
        assert_eq!(snap.egress.tor, TorStatus::NotRunning);
        handle.shutdown_and_join();
    }

    #[test]
    fn stop_tor_runs_single_command_and_snapshot() {
        let backend = Arc::new(FakeBackend::with_state(healthy_state()));
        let (handle, rx) = WorkerHandle::spawn(backend.clone(), test_config(), noop_wake());
        handle.submit(Operation::StopTor, None, Arc::new(AtomicBool::new(false)));
        let (events, ok) = wait_events(
            &rx,
            Vec::new(),
            Duration::from_secs(2),
            is_finished(Operation::StopTor),
        );
        assert!(ok);
        assert!(finish_outcome(&events, Operation::StopTor).unwrap().ok);
        assert_eq!(backend.count(&Call::Command(CommandKind::StopTor)), 1);
        assert_eq!(backend.count(&Call::WaitSocks), 0);
        let snap = last_snapshot(&events).unwrap();
        assert_eq!(snap.egress.tor, TorStatus::NotRunning);
        handle.shutdown_and_join();
    }

    #[test]
    fn snapshot_preserves_egress_and_token_stats() {
        let mut state = healthy_state();
        state.egress.mode = EgressMode::Custom;
        state.egress.custom = crate::model::CustomStatus {
            count: 2,
            index: 1,
            label: Some("10.0.0.2:1080".into()),
            valid: true,
        };
        state.tokens = TokenStats {
            available: true,
            sessions: 3,
            projects: 1,
            input: 100,
            output: 50,
            cache_read: 10,
            cache_write: 5,
            reasoning: 7,
            cost: 0.1234,
            updated_at: 1_798_472_247,
        };
        let backend = Arc::new(FakeBackend::with_state(state));
        let (handle, rx) = WorkerHandle::spawn(backend.clone(), test_config(), noop_wake());
        handle.refresh();
        let (events, ok) = wait_events(
            &rx,
            Vec::new(),
            Duration::from_secs(2),
            is_finished(Operation::Refresh),
        );
        assert!(ok);
        let snap = last_snapshot(&events).unwrap();
        assert_eq!(snap.egress.mode, EgressMode::Custom);
        assert_eq!(snap.egress.custom.label.as_deref(), Some("10.0.0.2:1080"));
        assert_eq!(snap.tokens, backend.token_stats());
        assert_eq!(snap.tokens.total(), 165);
        handle.shutdown_and_join();
    }

    #[test]
    fn doctor_error_outcome_fields() {
        let o = doctor_failure_outcome(&DoctorError::TimedOut);
        assert!(o.timed_out);
        assert!(!o.ok);
        assert_eq!(o.failed_step, Some(CommandKind::Doctor));
        let o = doctor_failure_outcome(&DoctorError::Spawn("tidak ada".into()));
        assert!(!o.timed_out);
        assert_eq!(o.output, "tidak ada");
        assert!(doctor_detail(&DoctorError::Failed("x".into())).contains('x'));
        let _ = Mutex::new(());
    }
}
