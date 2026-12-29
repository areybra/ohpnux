//! Titik masuk openhop Control Center.

mod app;
mod commands;
mod config;
mod egress;
#[cfg(test)]
mod fake_backend;
mod i18n;
mod icon;
mod model;
mod proxy;
mod report;
mod single_instance;
mod sources;
mod tray;
mod ui;
mod util;
mod worker;

use crate::app::{AppEnv, ControlCenterApp};
use crate::model::{APP_VERSION, Settings};
use crate::proxy::{EgressRuntime, ProxyServer};
use crate::sources::RealBackend;
use crate::tray::Tray;
use crate::worker::WorkerConfig;
use eframe::egui;
use std::sync::Arc;

/// Bungkus aplikasi dengan ProxyServer agar listener hidup selama jendela hidup
/// dan ditutup otomatis saat aplikasi keluar.
struct Root {
    app: ControlCenterApp,
    _proxy: Option<ProxyServer>,
}

impl eframe::App for Root {
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.app.logic(ctx, frame);
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.app.ui(ui, frame);
    }

    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        self.app.on_exit(gl);
    }
}

/// Jendela hanya boleh disembunyikan bila tray tersedia untuk membukanya kembali.
fn should_start_hidden(start_hidden: bool, tray_available: bool) -> bool {
    start_hidden && tray_available
}

/// Siapkan runtime egress dan proxy lokal untuk port tertentu.
fn start_proxy(
    settings: &Settings,
    hops: u64,
    port: u16,
) -> (Arc<EgressRuntime>, Option<ProxyServer>) {
    let runtime = EgressRuntime::from_settings(settings, hops);
    let server = match ProxyServer::start(runtime.clone(), port) {
        Ok(server) => Some(server),
        Err(_) => None,
    };
    (runtime, server)
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("{} {APP_VERSION}", env!("CARGO_PKG_NAME"));
        return Ok(());
    }
    let start_hidden = args.iter().any(|a| a == "--hidden");

    // Single instance: instance kedua meminta instance utama menampilkan jendela lalu keluar.
    let sock = single_instance::default_socket_path();
    let (instance_guard, instance_events, mut tray_warning) = match single_instance::acquire(&sock)
    {
        Ok(single_instance::Acquire::Primary {
            guard,
            events,
            warning,
        }) => (Some(guard), Some(events), warning),
        Ok(single_instance::Acquire::Secondary) => return Ok(()),
        Err(err) => (None, None, Some(err)),
    };

    let env = AppEnv::from_env();
    let (settings, config_notice) =
        config::load_from_validated(&env.config_path, &env.home.to_string_lossy());
    let state = config::load_state_from(&config::state_file_path());
    let lang = app::resolve_lang(settings.language, env.auto_language);

    // Proxy lokal dibuka sebelum tray/jendela agar start tersembunyi langsung melayani mode.
    let (runtime, proxy) = start_proxy(&settings, state.egress_hops, egress::PROXY_PORT);

    let tray = match Tray::new(lang) {
        Ok(t) => Some(t),
        Err(err) => {
            tray_warning = Some(err);
            None
        }
    };
    let hidden = should_start_hidden(start_hidden, tray.is_some());

    let worker_config = WorkerConfig {
        interval_secs: settings.refresh_interval_secs,
        ..WorkerConfig::default()
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(app::window_title(lang))
            .with_inner_size([1120.0, 740.0])
            .with_min_inner_size([900.0, 620.0])
            .with_app_id("openhop-control-center")
            .with_icon(Arc::new(egui::IconData {
                rgba: icon::window_rgba(256),
                width: 256,
                height: 256,
            }))
            .with_visible(!hidden),
        ..Default::default()
    };

    let backend = Arc::new(RealBackend::from_env(runtime.clone()));
    let app_name = app::window_title(lang).to_string();
    eframe::run_native(
        &app_name,
        options,
        Box::new(move |cc| {
            let mut app = ControlCenterApp::new(
                backend,
                &cc.egui_ctx,
                tray,
                tray_warning,
                instance_events,
                env,
                settings,
                worker_config,
                runtime,
                state,
                config_notice,
            );
            app.hidden = hidden;
            app.instance_guard = instance_guard;
            Ok(Box::new(Root { app, _proxy: proxy }))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_proxy_binds_and_marks_listening() {
        let settings = Settings::default();
        let (runtime, server) = start_proxy(&settings, 3, 0);
        assert!(server.is_some());
        assert!(runtime.snapshot().proxy_listening);
        assert_eq!(runtime.hops(), 3);
    }

    #[test]
    fn start_proxy_bind_failure_keeps_runtime_error() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let settings = Settings::default();
        let (runtime, server) = start_proxy(&settings, 0, port);
        assert!(server.is_none());
        let snap = runtime.snapshot();
        assert!(!snap.proxy_listening);
        assert!(snap.proxy_error.is_some());
    }

    #[test]
    fn hidden_mode_requires_tray() {
        assert!(should_start_hidden(true, true));
        assert!(!should_start_hidden(true, false));
        assert!(!should_start_hidden(false, true));
        assert!(!should_start_hidden(false, false));
    }

    #[test]
    fn start_proxy_with_saved_modes_serves_or_fails_closed_with_tor_issue() {
        use crate::model::{
            EgressMode, Health, IssueSeverity, Language, Snapshot, TorStatus, health_issues,
        };
        use std::io::{Read, Write};

        // Mode kustom tersimpan dipertahankan oleh runtime yang dibuat dari Settings.
        let custom = Settings {
            connection_mode: EgressMode::Custom,
            custom_proxies: "127.0.0.1:1080".into(),
            custom_proxy_index: 0,
            ..Settings::default()
        };
        let (custom_rt, custom_server) = start_proxy(&custom, 2, 0);
        let custom_server = custom_server.expect("proxy kustom harus melayani");
        assert_eq!(custom_rt.mode(), EgressMode::Custom);
        assert_eq!(custom_rt.snapshot().custom.count, 1);
        assert_eq!(custom_rt.hops(), 2);
        // Port uji benar-benar terbuka.
        drop(std::net::TcpStream::connect(custom_server.local_addr()).unwrap());
        drop(custom_server);

        // Mode Tor tersimpan tanpa Tor: proxy tetap melayani tetapi fail-closed.
        let tor_settings = Settings {
            connection_mode: EgressMode::Tor,
            ..Settings::default()
        };
        let (runtime, server) = start_proxy(&tor_settings, 0, 0);
        let server = server.expect("proxy Tor harus mendengarkan");
        assert_eq!(runtime.mode(), EgressMode::Tor);
        let closed_port = {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            l.local_addr().unwrap().port()
        };
        let warp_listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        warp_listener.set_nonblocking(true).unwrap();
        runtime.set_tor_port(closed_port);
        runtime.set_warp_port(warp_listener.local_addr().unwrap().port());

        let mut client = std::net::TcpStream::connect(server.local_addr()).unwrap();
        client
            .set_read_timeout(Some(std::time::Duration::from_secs(5)))
            .unwrap();
        client
            .write_all(b"CONNECT example.test:443 HTTP/1.1\r\nHost: example.test:443\r\n\r\n")
            .unwrap();
        let mut head = [0u8; 64];
        let n = client.read(&mut head).unwrap();
        let head = String::from_utf8_lossy(&head[..n]);
        assert!(head.starts_with("HTTP/1.1 502"), "{head}");
        match warp_listener.accept() {
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Ok(_) => panic!("mode Tor tidak boleh fallback ke WARP"),
            Err(e) => panic!("accept error tak terduga: {e}"),
        }

        runtime.set_tor_status(TorStatus::NotRunning);
        let mut snap = Snapshot::default();
        snap.installed = true;
        snap.egress = runtime.snapshot();
        assert!(snap.egress.proxy_listening);
        let issues = health_issues(&snap, Language::Id);
        assert!(
            issues.iter().any(|issue| {
                issue.severity == IssueSeverity::Fail && issue.title == "Tor belum berjalan"
            }),
            "{issues:?}"
        );
        assert_eq!(snap.health(), Health::Critical);
    }
}
