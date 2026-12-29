//! Konfigurasi aplikasi, validasi Settings, dan XDG autostart.

use crate::egress::parse_proxy_entries;
use crate::model::{EgressMode, LanguageSetting, Settings, ThemeSetting};
use serde::{Deserialize, Serialize};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

pub const CONFIG_DIR_NAME: &str = "openhop-control-center";
pub const CONFIG_FILE_NAME: &str = "config.toml";
pub const STATE_FILE_NAME: &str = "state.toml";
pub const AUTOSTART_FILE_NAME: &str = "openhop-control-center.desktop";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StateFile {
    pub egress_hops: u64,
}

pub fn state_file_path() -> PathBuf {
    app_config_dir().join(STATE_FILE_NAME)
}

pub fn load_state_from(path: &Path) -> StateFile {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| toml::from_str::<StateFile>(&text).ok())
        .unwrap_or_default()
}

pub fn save_state_to(path: &Path, state: &StateFile) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("Gagal membuat folder state: {e}"))?;
    }
    let text = toml::to_string_pretty(state).map_err(|e| format!("Gagal menyusun state: {e}"))?;
    std::fs::write(path, text).map_err(|e| format!("Gagal menulis state: {e}"))?;
    let mut perms = std::fs::metadata(path)
        .map_err(|e| format!("Gagal membaca izin state: {e}"))?
        .permissions();
    perms.set_mode(0o600);
    std::fs::set_permissions(path, perms).map_err(|e| format!("Gagal mengatur izin state: {e}"))
}

pub fn config_home() -> PathBuf {
    std::env::var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into())).join(".config")
        })
}

pub fn app_config_dir() -> PathBuf {
    config_home().join(CONFIG_DIR_NAME)
}

pub fn config_file_path() -> PathBuf {
    app_config_dir().join(CONFIG_FILE_NAME)
}

pub fn autostart_file_path() -> PathBuf {
    config_home().join("autostart").join(AUTOSTART_FILE_NAME)
}

/// Normalisasi nilai yang tidak konsisten setelah config dimuat.
pub fn normalize_on_load(settings: &mut Settings) -> Option<&'static str> {
    settings.refresh_interval_secs = settings.refresh_interval_secs.clamp(5, 60);
    let count = parse_proxy_entries(&settings.custom_proxies).len();
    if count == 0 {
        settings.custom_proxy_index = 0;
    } else {
        settings.custom_proxy_index = settings.custom_proxy_index.min(count - 1);
    }
    if settings.connection_mode == EgressMode::Custom && count == 0 {
        settings.connection_mode = EgressMode::Warp;
        return Some("banner.custom_reset");
    }
    None
}

pub fn load_from_validated(path: &Path, _home: &str) -> (Settings, Option<&'static str>) {
    match std::fs::read_to_string(path) {
        Ok(text) => match toml::from_str::<Settings>(&text) {
            Ok(mut settings) => {
                let notice = normalize_on_load(&mut settings);
                (settings, notice)
            }
            Err(_) => (Settings::default(), None),
        },
        Err(_) => (Settings::default(), None),
    }
}

pub fn load_from(path: &Path, home: &str) -> Settings {
    load_from_validated(path, home).0
}

#[allow(dead_code)]
pub fn save(settings: &Settings) -> Result<(), String> {
    save_to(&config_file_path(), settings)
}

pub fn save_config_to(path: &Path, settings: &Settings) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Gagal membuat folder konfigurasi: {e}"))?;
    }
    let text =
        toml::to_string_pretty(settings).map_err(|e| format!("Gagal menyusun konfigurasi: {e}"))?;
    std::fs::write(path, text).map_err(|e| format!("Gagal menulis konfigurasi: {e}"))?;
    // Config dapat memuat password proxy; selalu 0600 setelah ditulis.
    let mut perms = std::fs::metadata(path)
        .map_err(|e| format!("Gagal membaca izin konfigurasi: {e}"))?
        .permissions();
    perms.set_mode(0o600);
    std::fs::set_permissions(path, perms)
        .map_err(|e| format!("Gagal mengatur izin konfigurasi: {e}"))
}

pub fn save_to(path: &Path, settings: &Settings) -> Result<(), String> {
    save_config_to(path, settings)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerminalKind {
    Xdg,
    Ptyxis,
    Kgx,
    Gnome,
    Konsole,
    Xfce,
    Kitty,
    Alacritty,
    Wezterm,
    Foot,
    Xterm,
}

const TERMINAL_CANDIDATES: &[(&str, TerminalKind)] = &[
    ("xdg-terminal-exec", TerminalKind::Xdg),
    ("ptyxis", TerminalKind::Ptyxis),
    ("kgx", TerminalKind::Kgx),
    ("gnome-terminal", TerminalKind::Gnome),
    ("konsole", TerminalKind::Konsole),
    ("xfce4-terminal", TerminalKind::Xfce),
    ("kitty", TerminalKind::Kitty),
    ("alacritty", TerminalKind::Alacritty),
    ("wezterm", TerminalKind::Wezterm),
    ("foot", TerminalKind::Foot),
    ("xterm", TerminalKind::Xterm),
];

pub fn terminal_kind(name: &str) -> Option<TerminalKind> {
    let base = Path::new(name)
        .file_name()?
        .to_string_lossy()
        .to_ascii_lowercase();
    TERMINAL_CANDIDATES
        .iter()
        .find(|(candidate, _)| *candidate == base)
        .map(|(_, kind)| *kind)
}

pub fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    match std::fs::metadata(path) {
        Ok(meta) => meta.is_file() && meta.permissions().mode() & 0o111 != 0,
        Err(_) => false,
    }
}

pub fn expand_tilde(input: &str, home: &Path) -> String {
    let trimmed = input.trim();
    if trimmed == "~" {
        return home.display().to_string();
    }
    if let Some(rest) = trimmed.strip_prefix("~/") {
        return home.join(rest).display().to_string();
    }
    trimmed.to_string()
}

pub fn expand_path(input: &str, home: &Path) -> PathBuf {
    PathBuf::from(expand_tilde(input, home))
}

/// Cari program di PATH bila input tidak memuat '/'.
pub fn resolve_program(input: &str, path_env: &str) -> Option<PathBuf> {
    let expanded = input.trim();
    if expanded.is_empty() {
        return None;
    }
    if expanded.contains('/') {
        let p = PathBuf::from(expanded);
        return if is_executable(&p) { Some(p) } else { None };
    }
    for dir in path_env.split(':') {
        if dir.is_empty() {
            continue;
        }
        let candidate = Path::new(dir).join(expanded);
        if is_executable(&candidate) {
            return Some(candidate);
        }
    }
    None
}

fn same_path(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(ca), Ok(cb)) => ca == cb,
        _ => a == b,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issue {
    pub field: &'static str,
    pub key: &'static str,
}

#[derive(Clone, Debug)]
pub struct Validation {
    pub errors: Vec<Issue>,
    pub warnings: Vec<Issue>,
    pub normalized: Settings,
    pub resolved_wrapper: Option<PathBuf>,
    pub resolved_workdir: Option<PathBuf>,
    pub resolved_terminal: Option<PathBuf>,
    pub terminal_kind: Option<TerminalKind>,
}

impl Validation {
    pub fn has_errors(&self) -> bool {
        !self.errors.is_empty()
    }

    pub fn error_for(&self, field: &str) -> Option<&'static str> {
        self.errors.iter().find(|i| i.field == field).map(|i| i.key)
    }

    pub fn warning_for(&self, field: &str) -> Option<&'static str> {
        self.warnings
            .iter()
            .find(|i| i.field == field)
            .map(|i| i.key)
    }
}

pub fn validate_settings(settings: &Settings, home: &Path, path_env: &str) -> Validation {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let mut normalized = settings.clone();

    // Interval 5–60 detik.
    if !(5..=60).contains(&settings.refresh_interval_secs) {
        errors.push(Issue {
            field: "interval",
            key: "settings.err_interval",
        });
        normalized.refresh_interval_secs = settings.refresh_interval_secs.clamp(5, 60);
    }

    // Wrapper OpenCode: selalu wrapper publik, bukan binary asli.
    let real_bin = home.join(".opencode/bin/opencode");
    let public_wrapper = home.join(".local/bin/opencode");
    let mut wrapper_candidate = expand_path(&settings.opencode_wrapper, home);
    let mut resolved_wrapper = None;
    if settings.opencode_wrapper.trim().is_empty() {
        errors.push(Issue {
            field: "wrapper",
            key: "settings.err_wrapper_empty",
        });
    } else {
        if same_path(&wrapper_candidate, &real_bin) {
            warnings.push(Issue {
                field: "wrapper",
                key: "settings.warn_wrapper_original",
            });
            wrapper_candidate = public_wrapper.clone();
        }
        if is_executable(&wrapper_candidate) {
            normalized.opencode_wrapper = wrapper_candidate.display().to_string();
            resolved_wrapper = Some(wrapper_candidate);
        } else if let Some(found) = resolve_program("opencode", path_env) {
            if same_path(&found, &real_bin) {
                errors.push(Issue {
                    field: "wrapper",
                    key: "settings.err_wrapper",
                });
            } else {
                warnings.push(Issue {
                    field: "wrapper",
                    key: "settings.warn_wrapper_fallback",
                });
                normalized.opencode_wrapper = found.display().to_string();
                resolved_wrapper = Some(found);
            }
        } else {
            errors.push(Issue {
                field: "wrapper",
                key: "settings.err_wrapper",
            });
        }
    }

    // Direktori kerja.
    let workdir = expand_path(&settings.working_dir, home);
    let resolved_workdir = if settings.working_dir.trim().is_empty() || !workdir.is_dir() {
        errors.push(Issue {
            field: "working_dir",
            key: "settings.err_workdir",
        });
        None
    } else {
        normalized.working_dir = workdir.display().to_string();
        Some(workdir)
    };

    // Terminal: kosong = deteksi otomatis lewat xdg-terminal-exec lalu daftar dikenal.
    let mut resolved_terminal = None;
    let mut kind = None;
    if settings.terminal.trim().is_empty() {
        for (name, candidate_kind) in TERMINAL_CANDIDATES {
            if let Some(found) = resolve_program(name, path_env) {
                resolved_terminal = Some(found);
                kind = Some(*candidate_kind);
                break;
            }
        }
        if resolved_terminal.is_none() {
            errors.push(Issue {
                field: "terminal",
                key: "settings.err_terminal_missing",
            });
        }
    } else {
        let expanded = expand_tilde(&settings.terminal, home);
        let candidate = PathBuf::from(&expanded);
        let base = candidate
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        if terminal_kind(&base).is_none() {
            errors.push(Issue {
                field: "terminal",
                key: "settings.err_terminal_unsupported",
            });
        } else if let Some(found) = resolve_program(&expanded, path_env) {
            normalized.terminal = expanded;
            resolved_terminal = Some(found);
            kind = terminal_kind(&base);
        } else {
            errors.push(Issue {
                field: "terminal",
                key: "settings.err_terminal_missing",
            });
        }
    }

    Validation {
        errors,
        warnings,
        normalized,
        resolved_wrapper,
        resolved_workdir,
        resolved_terminal,
        terminal_kind: kind,
    }
}

#[derive(Clone, Debug)]
pub struct LaunchPlan {
    pub terminal: PathBuf,
    pub terminal_kind: TerminalKind,
    pub wrapper: PathBuf,
    pub workdir: PathBuf,
}

pub fn launch_plan(settings: &Settings, home: &Path, path_env: &str) -> Result<LaunchPlan, String> {
    let validation = validate_settings(settings, home, path_env);
    let wrapper = validation.resolved_wrapper.ok_or_else(|| {
        "Wrapper OpenCode tidak ditemukan atau bukan file yang dapat dieksekusi.".to_string()
    })?;
    let workdir = validation
        .resolved_workdir
        .ok_or_else(|| "Direktori kerja OpenCode tidak ditemukan.".to_string())?;
    let terminal = validation.resolved_terminal.ok_or_else(|| {
        "Terminal tidak ditemukan. Pasang xdg-terminal-exec atau pilih terminal yang dikenal."
            .to_string()
    })?;
    let terminal_kind = validation
        .terminal_kind
        .ok_or_else(|| "Jenis terminal tidak didukung.".to_string())?;
    Ok(LaunchPlan {
        terminal,
        terminal_kind,
        wrapper,
        workdir,
    })
}

fn desktop_exec_quote(raw: &str) -> String {
    if !raw.is_empty()
        && raw
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-+:=@%".contains(c))
    {
        return raw.to_string();
    }
    let escaped = raw
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('`', "\\`")
        .replace('$', "\\$");
    format!("\"{escaped}\"")
}

pub fn autostart_contents(exe: &Path, start_hidden: bool) -> String {
    let exec = if start_hidden {
        format!(
            "{} --hidden",
            desktop_exec_quote(&exe.display().to_string())
        )
    } else {
        desktop_exec_quote(&exe.display().to_string())
    };
    format!(
        "[Desktop Entry]\nType=Application\nName=openhop Control Center\nComment=Kontrol openhop lokal\nExec={exec}\nIcon=openhop-control-center\nTerminal=false\nCategories=Utility;Network;\nStartupNotify=false\nX-GNOME-Autostart-enabled=true\n"
    )
}

pub fn apply_autostart_at(
    path: &Path,
    enabled: bool,
    exe: &Path,
    start_hidden: bool,
) -> Result<(), String> {
    if enabled {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Gagal membuat folder autostart: {e}"))?;
        }
        std::fs::write(path, autostart_contents(exe, start_hidden))
            .map_err(|e| format!("Gagal menulis autostart: {e}"))
    } else if path.exists() {
        std::fs::remove_file(path).map_err(|e| format!("Gagal menghapus autostart: {e}"))
    } else {
        Ok(())
    }
}

#[allow(dead_code)]
pub fn settings_from_lang_env() -> (LanguageSetting, ThemeSetting) {
    (LanguageSetting::Auto, ThemeSetting::System)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn temp_home(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "openhop-cfg-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_exe(path: &Path) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(path, "#!/bin/sh\nexit 0\n").unwrap();
        let mut perms = std::fs::metadata(path).unwrap().permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(path, perms).unwrap();
    }

    #[test]
    fn config_roundtrip_and_interval_clamp() {
        let home = temp_home("roundtrip");
        let path = home.join("config.toml");
        let mut settings = Settings::for_home(&home);
        settings.refresh_interval_secs = 25;
        settings.theme = ThemeSetting::Dark;
        settings.language = LanguageSetting::En;
        settings.autostart = true;
        settings.start_hidden = true;
        settings.animations = false;
        save_to(&path, &settings).unwrap();
        let loaded = load_from(&path, "x");
        assert_eq!(loaded, settings);

        // Nilai di luar batas dijepit saat dimuat, file rusak kembali ke default.
        let mut raw = settings.clone();
        raw.refresh_interval_secs = 999;
        save_to(&path, &raw).unwrap();
        let loaded = load_from(&path, "x");
        assert_eq!(loaded.refresh_interval_secs, 60);
        std::fs::write(&path, "bukan toml [[[").unwrap();
        let fallback = load_from(&path, "x");
        assert_eq!(fallback, Settings::default());
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn autostart_writes_and_removes_desktop_file() {
        let home = temp_home("autostart");
        let desktop = home.join(".config/autostart/openhop-control-center.desktop");
        let exe = Path::new("/home/u/.local/bin/openhop-control-center");
        apply_autostart_at(&desktop, true, exe, true).unwrap();
        let text = std::fs::read_to_string(&desktop).unwrap();
        assert!(text.contains("Exec=/home/u/.local/bin/openhop-control-center --hidden"));
        assert!(text.contains("Type=Application"));
        assert!(text.contains("Name=openhop Control Center"));
        apply_autostart_at(&desktop, true, exe, false).unwrap();
        let text = std::fs::read_to_string(&desktop).unwrap();
        assert!(text.contains("Exec=/home/u/.local/bin/openhop-control-center\n"));
        assert!(!text.contains("--hidden"));
        apply_autostart_at(&desktop, false, exe, false).unwrap();
        assert!(!desktop.exists());
        // Menghapus saat file belum ada tetap sukses.
        apply_autostart_at(&desktop, false, exe, false).unwrap();
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn validation_accepts_valid_settings_and_replaces_real_binary() {
        let home = temp_home("valid");
        let public = home.join(".local/bin/opencode");
        let real = home.join(".opencode/bin/opencode");
        write_exe(&public);
        write_exe(&real);
        let bin = home.join("bin");
        write_exe(&bin.join("xdg-terminal-exec"));
        let path_env = format!("{}:/usr/bin:/bin", bin.display());

        let mut settings = Settings::for_home(&home);
        let validation = validate_settings(&settings, &home, &path_env);
        assert!(validation.errors.is_empty(), "{:?}", validation.errors);
        assert!(validation.warnings.is_empty());
        assert_eq!(
            validation.resolved_wrapper.as_deref(),
            Some(public.as_path())
        );
        assert_eq!(
            validation.resolved_terminal.as_deref(),
            Some(bin.join("xdg-terminal-exec").as_path())
        );
        assert_eq!(validation.terminal_kind, Some(TerminalKind::Xdg));

        // Binary asli diganti wrapper publik dan memberi peringatan.
        settings.opencode_wrapper = real.display().to_string();
        let validation = validate_settings(&settings, &home, &path_env);
        assert!(validation.errors.is_empty());
        assert_eq!(
            validation.warning_for("wrapper"),
            Some("settings.warn_wrapper_original")
        );
        assert_eq!(
            validation.normalized.opencode_wrapper,
            public.display().to_string()
        );
        assert_eq!(
            validation.resolved_wrapper.as_deref(),
            Some(public.as_path())
        );

        // Terminal eksplisit yang dikenal diterima.
        settings.terminal = "xdg-terminal-exec".into();
        let validation = validate_settings(&settings, &home, &path_env);
        assert!(validation.errors.is_empty());
        assert_eq!(validation.terminal_kind, Some(TerminalKind::Xdg));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn validation_reports_each_invalid_field() {
        let home = temp_home("invalid");
        let bin = home.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let path_env = format!("{}:/usr/bin:/bin", bin.display());
        let mut settings = Settings::for_home(&home);
        settings.refresh_interval_secs = 2;
        settings.opencode_wrapper = home.join("tidak-ada").display().to_string();
        settings.working_dir = home.join("tidak-ada").display().to_string();
        settings.terminal = "terminal-aneh".into();
        let validation = validate_settings(&settings, &home, &path_env);
        assert_eq!(
            validation.error_for("interval"),
            Some("settings.err_interval")
        );
        assert_eq!(validation.normalized.refresh_interval_secs, 5);
        assert_eq!(
            validation.error_for("wrapper"),
            Some("settings.err_wrapper")
        );
        assert_eq!(
            validation.error_for("working_dir"),
            Some("settings.err_workdir")
        );
        assert_eq!(
            validation.error_for("terminal"),
            Some("settings.err_terminal_unsupported")
        );
        assert!(validation.has_errors());

        // Tanpa terminal di PATH sama sekali.
        settings.terminal.clear();
        let validation = validate_settings(&settings, &home, "");
        assert_eq!(
            validation.error_for("terminal"),
            Some("settings.err_terminal_missing")
        );
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn launch_plan_resolves_terminal_and_wrapper() {
        let home = temp_home("launch");
        let public = home.join(".local/bin/opencode");
        write_exe(&public);
        let terminal = home.join("bin/kitty");
        write_exe(&terminal);
        let path_env = format!("{}:/usr/bin:/bin", home.join("bin").display());
        let mut settings = Settings::for_home(&home);
        settings.terminal = "kitty".into();
        let plan = launch_plan(&settings, &home, &path_env).unwrap();
        assert_eq!(plan.terminal, terminal);
        assert_eq!(plan.terminal_kind, TerminalKind::Kitty);
        assert_eq!(plan.wrapper, public);
        assert_eq!(plan.workdir, home);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn tilde_expansion() {
        let home = Path::new("/home/test");
        assert_eq!(expand_tilde("~/foo", home), "/home/test/foo");
        assert_eq!(expand_tilde("~", home), "/home/test");
        assert_eq!(expand_tilde("/abs", home), "/abs");
    }
}

#[cfg(test)]
mod tests_egress_config {
    use super::*;
    use crate::egress::ProxyKind;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "openhop-cfg2-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn new_fields_roundtrip_with_0600_and_normalization() {
        let home = temp_dir("roundtrip");
        let path = home.join("config.toml");
        let mut settings = Settings::for_home(&home);
        settings.connection_mode = EgressMode::Custom;
        settings.custom_proxy_type = ProxyKind::Http;
        settings.custom_proxies = "a:1 b:2".into();
        settings.custom_proxy_index = 1;
        save_to(&path, &settings).unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        let loaded = load_from(&path, "x");
        assert_eq!(loaded, settings);
        assert_eq!(normalize_on_load(&mut settings), None);

        // Indeks dijepit dan mode custom tanpa daftar valid kembali ke WARP.
        settings.custom_proxy_index = 99;
        assert_eq!(normalize_on_load(&mut settings), None);
        assert_eq!(settings.custom_proxy_index, 1);
        settings.custom_proxies = "tidak valid".into();
        assert_eq!(
            normalize_on_load(&mut settings),
            Some("banner.custom_reset")
        );
        assert_eq!(settings.connection_mode, EgressMode::Warp);
        assert_eq!(settings.custom_proxy_index, 0);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn load_from_validated_returns_banner_for_empty_custom_mode() {
        let home = temp_dir("validated");
        let path = home.join("config.toml");
        let mut settings = Settings::for_home(&home);
        settings.connection_mode = EgressMode::Custom;
        save_to(&path, &settings).unwrap();
        let (loaded, notice) = load_from_validated(&path, "x");
        assert_eq!(notice, Some("banner.custom_reset"));
        assert_eq!(loaded.connection_mode, EgressMode::Warp);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn state_file_roundtrip_with_0600() {
        let home = temp_dir("state");
        let path = home.join("sub/state.toml");
        let state = StateFile { egress_hops: 42 };
        save_state_to(&path, &state).unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        assert_eq!(load_state_from(&path), state);
        assert_eq!(
            load_state_from(&home.join("missing.toml")),
            StateFile::default()
        );
        let _ = std::fs::remove_dir_all(&home);
    }
}
