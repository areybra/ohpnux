//! Daftar perintah eksternal yang diizinkan, timeout, dan runner process group.

use crate::model::CommandKind;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub const MAX_OUTPUT_BYTES: usize = 100 * 1024;
pub const KEEPER_UNIT: &str = "opencode-unlimited-keeper";
pub const GUARD_UNIT: &str = "opencode-unlimited-guard";
pub const TOR_UNIT: &str = "tor.service";

#[derive(Clone, Debug)]
pub struct CommandContext {
    pub home: PathBuf,
    pub xdg_config_home: PathBuf,
    pub xdg_data_home: PathBuf,
    pub xdg_state_home: PathBuf,
    pub xdg_cache_home: PathBuf,
    pub xdg_runtime_dir: PathBuf,
    pub path_env: String,
    pub doctor_bin: PathBuf,
    pub hop_script: PathBuf,
    pub extra_ouc: Vec<(String, String)>,
    pub display: Option<String>,
    pub wayland_display: Option<String>,
    pub dbus_session_bus_address: Option<String>,
}

impl CommandContext {
    pub fn from_env() -> Self {
        let home = PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into()));
        let uid = unsafe { libc::getuid() };
        let xdg_runtime_dir = std::env::var("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from(format!("/run/user/{uid}")));
        let data_home = std::env::var("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|_| home.join(".local/share"));
        let openhop_data = data_home.join("opencode-unlimited");
        let public_doctor = home.join(".local/bin/opencode-unlimited-doctor");
        let script_doctor = openhop_data.join("scripts/doctor.sh");
        let doctor_bin = if public_doctor.exists() {
            public_doctor
        } else {
            script_doctor
        };
        let hop_script = openhop_data.join("scripts/zen-hop.sh");
        let mut extra_ouc = Vec::new();
        for (key, value) in std::env::vars() {
            if key.starts_with("OUC_") {
                extra_ouc.push((key, value));
            }
        }
        extra_ouc.sort();
        let path_env = std::env::var("PATH").unwrap_or_else(|_| {
            "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin".into()
        });
        Self {
            xdg_config_home: std::env::var("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|_| home.join(".config")),
            xdg_data_home: data_home,
            xdg_state_home: std::env::var("XDG_STATE_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|_| home.join(".local/state")),
            xdg_cache_home: std::env::var("XDG_CACHE_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|_| home.join(".cache")),
            xdg_runtime_dir,
            path_env,
            doctor_bin,
            hop_script,
            extra_ouc,
            display: std::env::var("DISPLAY").ok(),
            wayland_display: std::env::var("WAYLAND_DISPLAY").ok(),
            dbus_session_bus_address: std::env::var("DBUS_SESSION_BUS_ADDRESS").ok(),
            home,
        }
    }

    pub fn env_pairs(&self) -> Vec<(String, String)> {
        let mut pairs = vec![
            ("HOME".to_string(), self.home.display().to_string()),
            (
                "XDG_CONFIG_HOME".to_string(),
                self.xdg_config_home.display().to_string(),
            ),
            (
                "XDG_DATA_HOME".to_string(),
                self.xdg_data_home.display().to_string(),
            ),
            (
                "XDG_STATE_HOME".to_string(),
                self.xdg_state_home.display().to_string(),
            ),
            (
                "XDG_CACHE_HOME".to_string(),
                self.xdg_cache_home.display().to_string(),
            ),
            (
                "XDG_RUNTIME_DIR".to_string(),
                self.xdg_runtime_dir.display().to_string(),
            ),
            ("PATH".to_string(), self.path_env.clone()),
        ];
        if let Some(v) = &self.display {
            pairs.push(("DISPLAY".into(), v.clone()));
        }
        if let Some(v) = &self.wayland_display {
            pairs.push(("WAYLAND_DISPLAY".into(), v.clone()));
        }
        if let Some(v) = &self.dbus_session_bus_address {
            pairs.push(("DBUS_SESSION_BUS_ADDRESS".into(), v.clone()));
        }
        for (k, v) in &self.extra_ouc {
            pairs.push((k.clone(), v.clone()));
        }
        pairs
    }
}

#[derive(Clone, Debug)]
pub struct CommandSpec {
    pub program: String,
    pub args: Vec<String>,
    pub timeout: Duration,
    pub env: Vec<(String, String)>,
}

impl CommandSpec {
    #[allow(dead_code)]
    pub fn display_command(&self) -> String {
        let mut out = shell_quote(&self.program);
        for arg in &self.args {
            out.push(' ');
            out.push_str(&shell_quote(arg));
        }
        out
    }
}

#[allow(dead_code)]
pub fn shell_quote(text: &str) -> String {
    if !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-+:=@%".contains(c))
    {
        return text.to_string();
    }
    format!("'{}'", text.replace('\'', "'\\''"))
}

fn pkexec_env_spec(ctx: &CommandContext, timeout_secs: u64, command: &[&str]) -> CommandSpec {
    let mut args = vec!["/usr/bin/env".to_string()];
    for (key, value) in ctx.env_pairs() {
        args.push(format!("{key}={value}"));
    }
    args.extend(command.iter().map(|s| s.to_string()));
    CommandSpec {
        program: "/usr/bin/pkexec".into(),
        args,
        timeout: Duration::from_secs(timeout_secs),
        env: Vec::new(),
    }
}

/// Satu-satunya pemetaan `CommandKind` ke program yang boleh dijalankan.
pub fn spec_for(kind: CommandKind, ctx: &CommandContext) -> CommandSpec {
    match kind {
        CommandKind::Doctor => CommandSpec {
            program: ctx.doctor_bin.display().to_string(),
            args: Vec::new(),
            timeout: Duration::from_secs(kind.timeout_secs()),
            env: ctx.env_pairs(),
        },
        CommandKind::Hop => pkexec_env_spec(
            ctx,
            kind.timeout_secs(),
            &[ctx.hop_script.display().to_string().as_str()],
        ),
        CommandKind::RestartKeeper => pkexec_env_spec(
            ctx,
            kind.timeout_secs(),
            &["/usr/bin/systemctl", "restart", KEEPER_UNIT],
        ),
        CommandKind::RestartGuard => CommandSpec {
            program: "/usr/bin/systemctl".into(),
            args: vec!["--user".into(), "restart".into(), GUARD_UNIT.to_string()],
            timeout: Duration::from_secs(kind.timeout_secs()),
            env: ctx.env_pairs(),
        },
        CommandKind::ReconnectWarp => CommandSpec {
            program: "/usr/bin/sudo".into(),
            args: vec![
                "-n".into(),
                "/usr/bin/warp-cli".into(),
                "--accept-tos".into(),
                "connect".into(),
            ],
            timeout: Duration::from_secs(kind.timeout_secs()),
            env: ctx.env_pairs(),
        },
        CommandKind::StartKeeper | CommandKind::StopKeeper => {
            let verb = if kind == CommandKind::StartKeeper {
                "start"
            } else {
                "stop"
            };
            pkexec_env_spec(
                ctx,
                kind.timeout_secs(),
                &["/usr/bin/systemctl", verb, KEEPER_UNIT],
            )
        }
        CommandKind::StartGuard | CommandKind::StopGuard => {
            let verb = if kind == CommandKind::StartGuard {
                "start"
            } else {
                "stop"
            };
            CommandSpec {
                program: "/usr/bin/systemctl".into(),
                args: vec!["--user".into(), verb.into(), GUARD_UNIT.to_string()],
                timeout: Duration::from_secs(kind.timeout_secs()),
                env: ctx.env_pairs(),
            }
        }
        CommandKind::StartTor | CommandKind::StopTor => {
            let verb = if kind == CommandKind::StartTor {
                "start"
            } else {
                "stop"
            };
            pkexec_env_spec(
                ctx,
                kind.timeout_secs(),
                &["/usr/bin/systemctl", verb, TOR_UNIT],
            )
        }
    }
}

pub fn manual_command(kind: CommandKind, ctx: &CommandContext) -> String {
    match kind {
        CommandKind::Doctor => ctx.doctor_bin.display().to_string().replacen(
            &ctx.home.display().to_string(),
            "$HOME",
            1,
        ),
        CommandKind::Hop => format!(
            "pkexec env HOME=\"$HOME\" PATH=\"$PATH\" {}",
            ctx.hop_script.display().to_string().replacen(
                &ctx.home.display().to_string(),
                "$HOME",
                1
            )
        ),
        CommandKind::RestartKeeper => format!("sudo systemctl restart {KEEPER_UNIT}"),
        CommandKind::RestartGuard => format!("systemctl --user restart {GUARD_UNIT}"),
        CommandKind::ReconnectWarp => "sudo -n /usr/bin/warp-cli --accept-tos connect".into(),
        CommandKind::StartKeeper => format!("sudo systemctl start {KEEPER_UNIT}"),
        CommandKind::StopKeeper => format!("sudo systemctl stop {KEEPER_UNIT}"),
        CommandKind::StartGuard => format!("systemctl --user start {GUARD_UNIT}"),
        CommandKind::StopGuard => format!("systemctl --user stop {GUARD_UNIT}"),
        CommandKind::StartTor => "sudo systemctl start tor".into(),
        CommandKind::StopTor => "sudo systemctl stop tor".into(),
    }
}

/// Deteksi keberadaan unit `tor.service` atau biner tor resmi.
pub fn tor_unit_exists(unit: &str, systemctl: &Path) -> bool {
    if systemctl.exists()
        && let Ok(output) = Command::new(systemctl)
            .args(["cat", unit])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
        && output.status.success()
    {
        return true;
    }
    ["/usr/bin/tor", "/usr/sbin/tor", "/usr/local/bin/tor"]
        .iter()
        .any(|p| Path::new(p).exists())
}

/// Perintah baca status (hanya untuk snapshot cepat, tidak dapat dipicu pengguna).
pub fn is_active_spec(ctx: &CommandContext, user: bool) -> CommandSpec {
    let (program, mut args) = if user {
        (
            "/usr/bin/systemctl".to_string(),
            vec!["--user".to_string(), "is-active".to_string()],
        )
    } else {
        (
            "/usr/bin/systemctl".to_string(),
            vec!["is-active".to_string()],
        )
    };
    args.push(if user { GUARD_UNIT } else { KEEPER_UNIT }.to_string());
    CommandSpec {
        program,
        args,
        timeout: Duration::from_secs(5),
        env: ctx.env_pairs(),
    }
}

pub fn warp_status_spec(ctx: &CommandContext) -> CommandSpec {
    CommandSpec {
        program: "/usr/bin/sudo".into(),
        args: vec![
            "-n".into(),
            "/usr/bin/warp-cli".into(),
            "--accept-tos".into(),
            "status".into(),
        ],
        timeout: Duration::from_secs(6),
        env: ctx.env_pairs(),
    }
}

pub fn warp_settings_spec(ctx: &CommandContext) -> CommandSpec {
    CommandSpec {
        program: "/usr/bin/sudo".into(),
        args: vec![
            "-n".into(),
            "/usr/bin/warp-cli".into(),
            "--accept-tos".into(),
            "settings".into(),
        ],
        timeout: Duration::from_secs(6),
        env: ctx.env_pairs(),
    }
}

#[derive(Clone, Debug, Default)]
pub struct CommandResult {
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
    pub canceled: bool,
    pub spawn_error: Option<String>,
}

impl CommandResult {
    pub fn ok(&self) -> bool {
        self.spawn_error.is_none() && !self.timed_out && !self.canceled && self.exit_code == Some(0)
    }

    #[allow(dead_code)]
    pub fn failure(&self) -> bool {
        !self.ok()
    }

    pub fn output(&self) -> String {
        let mut text = String::new();
        if !self.stdout.trim().is_empty() {
            text.push_str(self.stdout.trim_end());
        }
        if !self.stderr.trim().is_empty() {
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(self.stderr.trim_end());
        }
        if text.is_empty() {
            if let Some(err) = &self.spawn_error {
                return err.clone();
            }
            if self.timed_out {
                return "Waktu perintah habis.".into();
            }
            if self.canceled {
                return "Perintah dibatalkan.".into();
            }
            if let Some(code) = self.exit_code {
                return format!("Perintah selesai dengan kode keluar {code}.");
            }
        }
        cap_output(&text)
    }
}

fn cap_output(text: &str) -> String {
    if text.len() <= MAX_OUTPUT_BYTES {
        return text.to_string();
    }
    let mut end = MAX_OUTPUT_BYTES;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}\n… output dipotong (batas 100 KB)", &text[..end])
}

fn spawn_reader<R: Read + Send + 'static>(mut reader: R) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut collected = Vec::new();
        let mut buf = [0u8; 8192];
        loop {
            match reader.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if collected.len() < MAX_OUTPUT_BYTES {
                        let room = MAX_OUTPUT_BYTES - collected.len();
                        collected.extend_from_slice(&buf[..room.min(n)]);
                    }
                }
            }
        }
        collected
    })
}

fn kill_process_group(child: &mut Child) {
    let pid = child.id() as i32;
    if pid > 0 {
        // Proses anak dibuat sebagai pemimpin process group sendiri lewat setpgid.
        unsafe {
            libc::kill(-pid, libc::SIGKILL);
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// Jalankan perintah dari allowlist dengan timeout dan sinyal batal opsional.
pub fn run_spec(spec: &CommandSpec, cancel: Option<&AtomicBool>) -> CommandResult {
    let timeout = spec.timeout;
    run_spec_with_timeout(spec, timeout, cancel)
}

pub fn run_spec_with_timeout(
    spec: &CommandSpec,
    timeout: Duration,
    cancel: Option<&AtomicBool>,
) -> CommandResult {
    if cancel.is_some_and(|c| c.load(Ordering::SeqCst)) {
        return CommandResult {
            canceled: true,
            ..Default::default()
        };
    }

    let mut cmd = Command::new(&spec.program);
    cmd.args(&spec.args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (key, value) in &spec.env {
        cmd.env(key, value);
    }
    // Setiap perintah menjadi pemimpin process group agar timeout/batal dapat
    // membunuh seluruh pohon proses (termasuk child seperti sleep/curl/warp-cli).
    unsafe {
        use std::os::unix::process::CommandExt;
        cmd.pre_exec(|| {
            if libc::setpgid(0, 0) == -1 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }

    let mut child = match cmd.spawn() {
        Ok(child) => child,
        Err(err) => {
            return CommandResult {
                spawn_error: Some(format!("Gagal menjalankan {}: {err}", spec.program)),
                ..Default::default()
            };
        }
    };
    let stdout = child.stdout.take().map(spawn_reader);
    let stderr = child.stderr.take().map(spawn_reader);

    let deadline = Instant::now() + timeout;
    let mut exit_code = None;
    let mut timed_out = false;
    let mut canceled = false;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                exit_code = status.code();
                break;
            }
            Ok(None) => {}
            Err(err) => {
                kill_process_group(&mut child);
                let _ = err;
                break;
            }
        }
        if cancel.is_some_and(|c| c.load(Ordering::SeqCst)) {
            canceled = true;
            kill_process_group(&mut child);
            break;
        }
        if Instant::now() >= deadline {
            timed_out = true;
            kill_process_group(&mut child);
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }

    let stdout = stdout
        .and_then(|h| h.join().ok())
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default();
    let stderr = stderr
        .and_then(|h| h.join().ok())
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default();

    CommandResult {
        exit_code,
        stdout,
        stderr,
        timed_out,
        canceled,
        spawn_error: None,
    }
}

/// Jalankan perintah status baca-saja; hasilnya tidak pernah dipicu langsung pengguna.
pub fn run_status(spec: &CommandSpec) -> CommandResult {
    run_spec(spec, None)
}

#[allow(dead_code)]
pub fn path_is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    match std::fs::metadata(path) {
        Ok(meta) => meta.is_file() && (meta.permissions().mode() & 0o111 != 0),
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn test_ctx(home: &str) -> CommandContext {
        let home = PathBuf::from(home);
        CommandContext {
            home: home.clone(),
            xdg_config_home: home.join(".config"),
            xdg_data_home: home.join(".local/share"),
            xdg_state_home: home.join(".local/state"),
            xdg_cache_home: home.join(".cache"),
            xdg_runtime_dir: PathBuf::from("/run/user/1000"),
            path_env: "/home/test/.local/bin:/usr/bin:/bin".into(),
            doctor_bin: home.join(".local/bin/opencode-unlimited-doctor"),
            hop_script: home.join(".local/share/opencode-unlimited/scripts/zen-hop.sh"),
            extra_ouc: vec![("OUC_WARP_MODE".into(), "warp".into())],
            display: Some(":0".into()),
            wayland_display: Some("wayland-0".into()),
            dbus_session_bus_address: None,
        }
    }

    #[test]
    fn allowlist_uses_only_expected_programs_and_timeouts() {
        let ctx = test_ctx("/home/test");
        let doctor = spec_for(CommandKind::Doctor, &ctx);
        assert_eq!(
            doctor.program,
            "/home/test/.local/bin/opencode-unlimited-doctor"
        );
        assert_eq!(doctor.timeout, Duration::from_secs(120));

        let hop = spec_for(CommandKind::Hop, &ctx);
        assert_eq!(hop.program, "/usr/bin/pkexec");
        assert_eq!(hop.timeout, Duration::from_secs(240));
        assert_eq!(hop.args[0], "/usr/bin/env");
        assert!(hop.args.contains(&"HOME=/home/test".into()));
        assert!(
            hop.args
                .contains(&"PATH=/home/test/.local/bin:/usr/bin:/bin".into())
        );
        assert!(hop.args.contains(&"XDG_RUNTIME_DIR=/run/user/1000".into()));
        assert!(hop.args.contains(&"OUC_WARP_MODE=warp".into()));
        assert_eq!(
            hop.args.last().unwrap(),
            "/home/test/.local/share/opencode-unlimited/scripts/zen-hop.sh"
        );

        let keeper = spec_for(CommandKind::RestartKeeper, &ctx);
        assert_eq!(keeper.program, "/usr/bin/pkexec");
        assert_eq!(keeper.timeout, Duration::from_secs(20));
        assert!(keeper.args.ends_with(&[
            "/usr/bin/systemctl".into(),
            "restart".into(),
            "opencode-unlimited-keeper".into()
        ]));

        let guard = spec_for(CommandKind::RestartGuard, &ctx);
        assert_eq!(guard.program, "/usr/bin/systemctl");
        assert_eq!(
            guard.args,
            vec!["--user", "restart", "opencode-unlimited-guard"]
        );

        let warp = spec_for(CommandKind::ReconnectWarp, &ctx);
        assert_eq!(warp.program, "/usr/bin/sudo");
        assert_eq!(
            warp.args,
            vec!["-n", "/usr/bin/warp-cli", "--accept-tos", "connect"]
        );

        let start_keeper = spec_for(CommandKind::StartKeeper, &ctx);
        assert_eq!(start_keeper.program, "/usr/bin/pkexec");
        assert!(start_keeper.args.ends_with(&[
            "/usr/bin/systemctl".into(),
            "start".into(),
            "opencode-unlimited-keeper".into()
        ]));
        let stop_keeper = spec_for(CommandKind::StopKeeper, &ctx);
        assert!(stop_keeper.args.ends_with(&[
            "/usr/bin/systemctl".into(),
            "stop".into(),
            "opencode-unlimited-keeper".into()
        ]));
        let start_guard = spec_for(CommandKind::StartGuard, &ctx);
        assert_eq!(start_guard.program, "/usr/bin/systemctl");
        assert_eq!(
            start_guard.args,
            vec!["--user", "start", "opencode-unlimited-guard"]
        );
        assert_eq!(start_guard.timeout, Duration::from_secs(20));
        let stop_guard = spec_for(CommandKind::StopGuard, &ctx);
        assert_eq!(
            stop_guard.args,
            vec!["--user", "stop", "opencode-unlimited-guard"]
        );
        let start_tor = spec_for(CommandKind::StartTor, &ctx);
        assert_eq!(start_tor.program, "/usr/bin/pkexec");
        assert_eq!(start_tor.timeout, Duration::from_secs(60));
        assert!(start_tor.args.ends_with(&[
            "/usr/bin/systemctl".into(),
            "start".into(),
            "tor.service".into()
        ]));
        let stop_tor = spec_for(CommandKind::StopTor, &ctx);
        assert_eq!(stop_tor.timeout, Duration::from_secs(20));
        assert!(stop_tor.args.ends_with(&[
            "/usr/bin/systemctl".into(),
            "stop".into(),
            "tor.service".into()
        ]));

        assert_eq!(
            manual_command(CommandKind::StartTor, &ctx),
            "sudo systemctl start tor"
        );
        assert_eq!(
            manual_command(CommandKind::StopKeeper, &ctx),
            "sudo systemctl stop opencode-unlimited-keeper"
        );
        assert_eq!(
            manual_command(CommandKind::StartGuard, &ctx),
            "systemctl --user start opencode-unlimited-guard"
        );
        assert_eq!(
            manual_command(CommandKind::StopGuard, &ctx),
            "systemctl --user stop opencode-unlimited-guard"
        );
        assert_eq!(CommandKind::ALL.len(), 11);
    }

    #[test]
    fn tor_unit_detection_uses_systemctl_or_binaries() {
        let dir = std::env::temp_dir().join(format!(
            "openhop-tor-unit-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let fake = dir.join("systemctl");
        std::fs::write(&fake, "#!/bin/sh\nexit 1\n").unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        // systemctl palsu gagal; hasil bergantung pada biner tor nyata di mesin.
        let expected = ["/usr/bin/tor", "/usr/sbin/tor", "/usr/local/bin/tor"]
            .iter()
            .any(|p| Path::new(p).exists());
        assert_eq!(tor_unit_exists("tor.service", &fake), expected);
        std::fs::write(&fake, "#!/bin/sh\nexit 0\n").unwrap();
        assert!(tor_unit_exists("tor.service", &fake));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn timeout_kills_entire_process_group() {
        let script = r#"sleep 30 & echo $! > "$PIDFILE"; wait"#;
        let pidfile = std::env::temp_dir().join(format!(
            "openhop-pid-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let spec = CommandSpec {
            program: "/bin/sh".into(),
            args: vec!["-c".into(), script.into()],
            timeout: Duration::from_millis(250),
            env: vec![("PIDFILE".into(), pidfile.display().to_string())],
        };
        let result = run_spec_with_timeout(&spec, Duration::from_millis(250), None);
        assert!(result.timed_out, "harus timeout");
        assert!(!result.ok());
        let child_pid: i32 = std::fs::read_to_string(&pidfile)
            .expect("pidfile ada")
            .trim()
            .parse()
            .unwrap();
        let mut alive = true;
        for _ in 0..20 {
            let rc = unsafe { libc::kill(child_pid, 0) };
            if rc == -1 {
                alive = false;
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        assert!(!alive, "child dalam process group harus ikut mati");
        let _ = std::fs::remove_file(&pidfile);
    }

    #[test]
    fn cancellation_flag_kills_process_group() {
        let spec = CommandSpec {
            program: "/bin/sh".into(),
            args: vec!["-c".into(), "sleep 30".into()],
            timeout: Duration::from_secs(10),
            env: Vec::new(),
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let c2 = cancel.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(120));
            c2.store(true, Ordering::SeqCst);
        });
        let start = Instant::now();
        let result = run_spec(&spec, Some(cancel.as_ref()));
        assert!(result.canceled);
        assert!(!result.ok());
        assert!(start.elapsed() < Duration::from_secs(3));
    }

    #[test]
    fn captures_output_and_exit_code() {
        let spec = CommandSpec {
            program: "/bin/sh".into(),
            args: vec!["-c".into(), "printf halo; printf galat >&2; exit 3".into()],
            timeout: Duration::from_secs(3),
            env: Vec::new(),
        };
        let result = run_spec(&spec, None);
        assert_eq!(result.exit_code, Some(3));
        assert_eq!(result.stdout, "halo");
        assert_eq!(result.stderr, "galat");
        assert_eq!(result.output(), "halo\ngalat");
        assert!(!result.ok());
    }

    #[test]
    fn missing_program_is_reported_without_panic() {
        let spec = CommandSpec {
            program: "/tidak/ada/program".into(),
            args: Vec::new(),
            timeout: Duration::from_secs(1),
            env: Vec::new(),
        };
        let result = run_spec(&spec, None);
        assert!(result.spawn_error.is_some());
        assert!(!result.ok());
    }
}
