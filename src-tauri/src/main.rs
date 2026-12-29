//! Titik masuk Tauri untuk openhop Control Center.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use openhop_control_center::config;
use openhop_control_center::egress::PROXY_PORT;
use openhop_control_center::single_instance;
use openhop_control_center::{
    APP_VERSION, AppEnv, EgressRuntime, ProxyServer, RealBackend, WorkerConfig,
};
use std::sync::{Arc, Mutex};
use tauri::Manager;

mod app_state;
mod commands;

use app_state::AppState;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("openhop-control-center {APP_VERSION}");
        return;
    }
    let start_hidden_arg = args.iter().any(|a| a == "--hidden");

    // Single instance: instance kedua meminta instance utama menampilkan jendela lalu keluar.
    let sock = single_instance::default_socket_path();
    let (instance_guard, instance_events) = match single_instance::acquire(&sock) {
        Ok(single_instance::Acquire::Primary {
            guard,
            events,
            warning,
        }) => {
            if let Some(warning) = warning {
                eprintln!("peringatan single instance: {warning}");
            }
            (Some(guard), Some(events))
        }
        Ok(single_instance::Acquire::Secondary) => return,
        Err(err) => {
            eprintln!("peringatan single instance: {err}");
            (None, None)
        }
    };

    tauri::Builder::default()
        .setup(move |app| {
            // Simpan guard agar socket single instance hidup selama aplikasi berjalan.
            if let Some(guard) = instance_guard {
                app.manage(guard);
            }
            if let Some(events) = instance_events {
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    while events.recv().is_ok() {
                        if let Some(window) = handle.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.unminimize();
                            let _ = window.set_focus();
                        }
                    }
                });
            }

            let env = AppEnv::from_env();
            let home_str = env.home.to_string_lossy().to_string();

            // Muat konfigurasi dan state.
            let (settings, _config_notice) =
                config::load_from_validated(&env.config_path, &home_str);
            let state_path = env
                .config_path
                .parent()
                .map(|p| p.join(config::STATE_FILE_NAME))
                .unwrap_or_else(config::state_file_path);
            let state = config::load_state_from(&state_path);
            let start_hidden = start_hidden_arg || settings.start_hidden;

            // Runtime egress + server proxy lokal.
            let runtime = EgressRuntime::from_settings(&settings, state.egress_hops);
            let proxy = ProxyServer::start(runtime.clone(), PROXY_PORT).ok();

            // Backend nyata dan worker latar.
            let backend = Arc::new(RealBackend::from_env(runtime.clone()));
            let worker_config = WorkerConfig {
                interval_secs: settings.refresh_interval_secs,
                ..WorkerConfig::default()
            };

            let app_state =
                AppState::new(env, settings, state, runtime, backend, worker_config, proxy);
            app.manage(Arc::new(Mutex::new(app_state)));

            // Jendela: mulai tersembunyi bila diminta; tombol Close (X) hanya
            // menyembunyikan jendela, backend tetap berjalan.
            if let Some(window) = app.get_webview_window("main") {
                if start_hidden {
                    let _ = window.hide();
                } else {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
                let window_clone = window.clone();
                window.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = window_clone.hide();
                    }
                });
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_status,
            commands::get_settings,
            commands::save_settings,
            commands::switch_mode,
            commands::get_new_ip,
            commands::repair_all,
            commands::restart_keeper,
            commands::restart_guard,
            commands::reconnect_warp,
            commands::run_doctor,
            commands::start_keeper,
            commands::stop_keeper,
            commands::start_guard,
            commands::stop_guard,
            commands::start_tor,
            commands::stop_tor,
            commands::tor_new_ip,
            commands::save_custom_proxy,
            commands::next_custom_proxy,
            commands::import_custom_proxy,
            commands::create_report,
            commands::launch_opencode,
            commands::quit_application,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
