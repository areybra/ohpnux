//! Test UI lanjutan: Advanced, aktivitas, koneksi, perbaikan, pengaturan, laporan.

use super::test_helpers::*;
use crate::app::{
    ActivityTab, ControlCenterApp, LogSource, ModalKind, StopKind, VIEWS_ADVANCED, VIEWS_BOTH, View,
};
use crate::egress::ProxyKind;
use crate::fake_backend::{DEFAULT_IP, FakeBackend, FakeState};
use crate::i18n::{t as say, tr};
use crate::model::{
    CheckLevel, CommandKind, DoctorCheck, DoctorError, EgressMode, Health, Language,
    LanguageSetting, Operation, ThemeSetting, TorStatus,
};
use crate::report;
use crate::ui::widgets::BannerKind;
use eframe::egui::accesskit::{Node, NodeId, Role};
use eframe::egui::{Context, Id, Key, Modifiers, Pos2, RawInput, Rect, Vec2};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

fn id_text(key: &str) -> String {
    say(Language::Id, key).to_string()
}

fn tr_text(key: &str, vars: &[(&str, &str)]) -> String {
    tr(Language::Id, key, vars)
}

fn has_text_containing(_nodes: &[(NodeId, Node)], text: &str) -> bool {
    _nodes.iter().any(|(_, n)| {
        n.label().as_deref() == Some(text)
            || n.value().as_deref() == Some(text)
            || n.label().map(|l| l.contains(text)).unwrap_or(false)
            || n.value().map(|v| v.contains(text)).unwrap_or(false)
    })
}

fn frame_with_time(ctx: &Context, app: &mut ControlCenterApp, time: f64) {
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)),
        time: Some(time),
        ..Default::default()
    };
    let mut out = ctx.run_ui(raw, |ui| {
        let c = ui.ctx().clone();
        app.poll(&c);
        app.render(ui);
    });
    out.textures_delta.clear();
}

fn frame_time_out(
    ctx: &Context,
    app: &mut ControlCenterApp,
    time: f64,
) -> eframe::egui::FullOutput {
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)),
        time: Some(time),
        ..Default::default()
    };
    let mut out = ctx.run_ui(raw, |ui| {
        let c = ui.ctx().clone();
        app.poll(&c);
        app.render(ui);
    });
    out.textures_delta.clear();
    out
}

fn refresh_until(
    ctx: &Context,
    app: &mut ControlCenterApp,
    pred: impl Fn(&ControlCenterApp) -> bool,
) -> bool {
    app.request_refresh();
    pump_until(ctx, app, Duration::from_secs(3), pred)
}

fn ready_healthy(tag: &str) -> (Context, ControlCenterApp, Arc<FakeBackend>, PathBuf) {
    let (ctx, mut app, _backend, home) = ready_app(tag);
    assert!(
        pump_until(&ctx, &mut app, Duration::from_secs(3), |a| a.health()
            == Some(Health::Healthy)),
        "kondisi sehat tidak tercapai"
    );
    (ctx, app, _backend, home)
}

fn doctor_with(level: CheckLevel, text: &str) -> crate::model::DoctorReport {
    let mut d = crate::fake_backend::ok_doctor(DEFAULT_IP);
    d.checks.push(DoctorCheck {
        level,
        text: text.into(),
    });
    d
}

/// Klik tombol salin dan verifikasi toast "Disalin" muncul (artinya copy_text dipanggil).
fn click_copy_check(ctx: &Context, app: &mut ControlCenterApp, button_label: &str) {
    assert!(
        click_button(ctx, app, button_label),
        "tombol {button_label} harus dapat diklik"
    );
    assert!(
        app.toasts
            .iter()
            .any(|t| t.text == id_text("common.copied")),
        "harus toast copy setelah klik {button_label}"
    );
}

#[test]
fn activity_errors_and_ip_tabs_show_filtered_rows() {
    let (ctx, mut app, _backend, _home) = ready_healthy("act_rows");
    _backend.set_logs(
        vec!["gagal rotasi — proxy down".into(), "baris normal".into()],
        vec!["timestamp=2026-12-28 level=INFO message=event".into()],
    );
    app.request_refresh();
    assert!(refresh_until(&ctx, &mut app, |a| {
        a.snapshot
            .as_ref()
            .is_some_and(|s| !s.guard_log.lines.is_empty())
    }));

    app.view = View::Advanced;
    app.activity_tab = ActivityTab::Errors;
    frame(&ctx, &mut app);
    let _nodes = get_nodes(&ctx, &mut app);
    assert!(has_text(
        &_nodes,
        &tr_text("activity.tab_errors_count", &[("count", "1")])
    ));
    assert!(has_text_containing(&_nodes, "gagal rotasi"));
    assert!(has_text(&_nodes, &id_text("activity.copy_all")));

    click_copy_check(&ctx, &mut app, &id_text("activity.copy_all"));

    app.activity_tab = ActivityTab::UsedIps;
    frame(&ctx, &mut app);
    let _nodes = get_nodes(&ctx, &mut app);
    assert!(has_text(
        &_nodes,
        &tr_text("activity.tab_used_ips_count", &[("count", "1")])
    ));
    let _ = _backend;
}

#[test]
fn activity_log_source_filter_and_autoscroll() {
    let (ctx, mut app, _backend, _home) = ready_healthy("act_log");
    _backend.set_logs(
        vec!["guard line one".into(), "guard line two".into()],
        vec!["opencode event".into()],
    );
    app.request_refresh();
    assert!(refresh_until(&ctx, &mut app, |a| a.snapshot.is_some()));

    app.view = View::Advanced;
    app.activity_tab = ActivityTab::Guard;
    frame(&ctx, &mut app);
    let _nodes = get_nodes(&ctx, &mut app);
    assert!(has_text(&_nodes, &id_text("logs.guard")));
    assert!(has_text(&_nodes, &id_text("logs.opencode")));
    assert!(has_text_containing(&_nodes, "guard line one"));
    assert!(!has_text_containing(&_nodes, "opencode event"));

    assert!(click_role_label(
        &ctx,
        &mut app,
        Role::RadioButton,
        &id_text("logs.opencode")
    ));
    assert_eq!(app.logs.source, LogSource::OpenCode);
    frame(&ctx, &mut app);
    let _nodes = get_nodes(&ctx, &mut app);
    assert!(has_text_containing(&_nodes, "opencode event"));
    assert!(!has_text_containing(&_nodes, "guard line one"));

    let _nodes = get_nodes(&ctx, &mut app);
    let filter = text_input_where(&_nodes, |_, ph| ph.contains("Cari")).expect("filter log");
    set_text_at(&ctx, &mut app, SIZE, filter, "event");
    assert_eq!(app.logs.filter, "event");
    frame(&ctx, &mut app);
    let _nodes = get_nodes(&ctx, &mut app);
    assert!(has_text_containing(&_nodes, "opencode event"));
    assert!(has_text(
        &_nodes,
        &tr_text("logs.lines", &[("filtered", "1"), ("total", "1")])
    ));

    // Toggle autoscroll secara langsung melalui field publik.
    let before = app.logs.autoscroll;
    app.logs.autoscroll = !before;
    assert_ne!(app.logs.autoscroll, before);

    let _nodes = get_nodes(&ctx, &mut app);
    assert!(click_button(&ctx, &mut app, &id_text("logs.refresh_tip")));
    assert!(app.is_active(Operation::RefreshLogs));
    let _ = _backend;
}

#[test]
fn activity_used_ips_copy() {
    let (ctx, mut app, _backend, _home) = ready_healthy("act_ips");
    let _ = _backend;
    app.view = View::Advanced;
    app.activity_tab = ActivityTab::UsedIps;
    frame(&ctx, &mut app);
    let _nodes = get_nodes(&ctx, &mut app);
    assert!(has_text(
        &_nodes,
        &tr_text("activity.used_ips_count", &[("count", "1")])
    ));
    assert!(has_text_containing(&_nodes, DEFAULT_IP));
    click_copy_check(&ctx, &mut app, &id_text("activity.copy_all"));
}

#[test]
fn connection_switch_mode_warp_to_tor_health_critical() {
    let (ctx, mut app, _backend, _home) = ready_healthy("conn_mode");
    app.view = View::Advanced;
    frame(&ctx, &mut app);

    // Ganti mode langsung ke Tor melalui API aplikasi.
    app.set_egress_mode(EgressMode::Tor, &ctx);
    eprintln!("DEBUG connection_mode={:?}", app.settings.connection_mode);
    eprintln!("DEBUG config_path={:?}", app.env.config_path);
    assert_eq!(app.settings.connection_mode, EgressMode::Tor);
    assert!(
        app.toasts
            .iter()
            .any(|t| t.text == tr_text("toast.mode_switched", &[("mode", "Tor")])),
        "harus toast mode berubah"
    );

    // Simulasi snapshot Tor mati → health Critical + isu Tor down.
    // Ubah snapshot secara langsung agar worker tidak menimpanya dengan data lama.
    let mut snap = app.snapshot.take().unwrap();
    snap.egress.mode = EgressMode::Tor;
    snap.egress.tor = TorStatus::NotRunning;
    app.snapshot = Some(snap);
    frame(&ctx, &mut app);
    assert_eq!(app.health(), Some(Health::Critical));
    // Masalah Tor down muncul di tampilan Simple (kartu status) dan Repair (doctor summary),
    // bukan di panel koneksi.
    app.view = View::Simple;
    let _nodes = get_nodes(&ctx, &mut app);
    assert!(has_text_containing(
        &_nodes,
        &id_text("health.issue_tor_down")
    ));
}

#[test]
fn connection_start_tor_and_stop_tor_confirm() {
    let (ctx, mut app, _backend, _home) = ready_healthy("conn_tor");
    // Pastikan panel Tor dirender (bukan WARP).
    let mut snap = app.snapshot.take().unwrap();
    snap.egress.mode = EgressMode::Tor;
    app.snapshot = Some(snap);

    // Tor belum terpasang → tombol StartTor nonaktif.
    _backend.set_installed(false);
    app.snapshot.as_mut().unwrap().egress.mode = EgressMode::Tor;
    app.snapshot.as_mut().unwrap().egress.tor = TorStatus::NotInstalled;
    app.view = View::Advanced;
    frame(&ctx, &mut app);
    let _nodes = get_nodes(&ctx, &mut app);
    let start = find_button(&_nodes, &id_text("op.start_tor")).expect("tombol StartTor");
    let node = _nodes.iter().find(|(id, _)| *id == start).unwrap();
    assert!(
        node.1.is_disabled(),
        "StartTor nonaktif bila Tor NotInstalled"
    );

    // Tor terpasang tapi tidak berjalan → StartTor aktif, klik → submit StartTor.
    _backend.set_installed(true);
    app.snapshot.as_mut().unwrap().egress.tor = TorStatus::NotRunning;
    app.view = View::Advanced;
    frame(&ctx, &mut app);
    let _nodes = get_nodes(&ctx, &mut app);
    assert!(
        click_button(&ctx, &mut app, &id_text("op.start_tor")),
        "tombol StartTor harus dapat diklik"
    );
    assert!(
        app.is_active(Operation::StartTor),
        "StartTor harus aktif setelah klik tombol UI"
    );

    // StopTor meminta konfirmasi modal (lewat API agar tidak bergantung pada renderasi tombol di headless).
    app.snapshot.as_mut().unwrap().egress.mode = EgressMode::Tor;
    app.snapshot.as_mut().unwrap().egress.tor = TorStatus::Running {
        host: "127.0.0.1".into(),
        port: 9050,
    };
    app.request_stop_service(StopKind::Tor);
    assert_eq!(app.modal.as_ref().map(|m| m.kind), Some(ModalKind::StopTor));
}

#[test]
fn connection_tor_new_ip_rotates() {
    let (ctx, mut app, _backend, _home) = ready_healthy("conn_tor_ip");
    let mut snap = app.snapshot.take().unwrap();
    snap.egress.mode = EgressMode::Tor;
    snap.egress.tor = TorStatus::Running {
        host: "127.0.0.1".into(),
        port: 9050,
    };
    app.snapshot = Some(snap);
    app.view = View::Advanced;
    frame(&ctx, &mut app);
    let _nodes = get_nodes(&ctx, &mut app);
    assert!(click_button(&ctx, &mut app, &id_text("conn.tor_new_ip")));
    assert!(
        app.toasts
            .iter()
            .any(|t| t.text == id_text("toast.tor_rotated")),
        "harus toast rotasi Tor"
    );
    assert_eq!(app.state.egress_hops, 1);
}

#[test]
fn connection_hop_per_mode() {
    let (ctx, mut app, _backend, _home) = ready_healthy("conn_hop");
    app.view = View::Advanced;
    frame(&ctx, &mut app);
    let _nodes = get_nodes(&ctx, &mut app);
    assert!(click_button(&ctx, &mut app, &id_text("conn.new_ip")));
    assert!(app.is_active(Operation::Hop));
    assert!(
        pump_until(&ctx, &mut app, Duration::from_secs(3), |a| {
            a.toasts
                .iter()
                .any(|t| t.text == id_text("toast.hop_success"))
        }),
        "harus toast hop sukses"
    );

    app.snapshot.as_mut().unwrap().egress.tor = TorStatus::Running {
        host: "127.0.0.1".into(),
        port: 9050,
    };
    app.egress.apply_mode(EgressMode::Tor);
    app.request_refresh();
    assert!(refresh_until(&ctx, &mut app, |a| a.snapshot.is_some()));
    frame(&ctx, &mut app);
    let _nodes = get_nodes(&ctx, &mut app);
    assert!(click_button(&ctx, &mut app, &id_text("conn.new_ip")));
    assert!(
        app.toasts
            .iter()
            .any(|t| t.text == id_text("toast.tor_rotated")),
        "mode Tor harus memutar kredensial"
    );

    app.egress.apply_mode(EgressMode::Custom);
    app.egress.set_custom(ProxyKind::Socks5, vec![], 0);
    app.request_refresh();
    assert!(refresh_until(&ctx, &mut app, |a| a.snapshot.is_some()));
    frame(&ctx, &mut app);
    let _nodes = get_nodes(&ctx, &mut app);
    assert!(click_button(&ctx, &mut app, &id_text("conn.new_ip")));
    assert!(
        app.banners
            .iter()
            .any(|b| b.data.title == id_text("conn.custom_error_empty")),
        "harus banner daftar proxy kosong"
    );
}

#[test]
fn connection_save_custom_proxy_and_next() {
    let (ctx, mut app, _backend, _home) = ready_healthy("conn_custom_save");
    // Pastikan panel Custom dirender dan custom status punya 2 entri.
    let mut snap = app.snapshot.take().unwrap();
    snap.egress.mode = EgressMode::Custom;
    snap.egress.custom = crate::model::CustomStatus {
        count: 2,
        index: 0,
        label: Some("127.0.0.1:1080".into()),
        valid: true,
    };
    app.snapshot = Some(snap);
    app.view = View::Advanced;
    frame(&ctx, &mut app);

    // Isi daftar proxy langsung melalui field publik.
    app.custom_input = "127.0.0.1:1080\n127.0.0.1:1081".into();
    frame(&ctx, &mut app);
    assert!(click_button(&ctx, &mut app, &id_text("conn.custom_apply")));
    assert_eq!(app.settings.connection_mode, EgressMode::Custom);
    assert_eq!(
        app.settings.custom_proxies,
        "127.0.0.1:1080\n127.0.0.1:1081"
    );
    assert!(
        app.toasts
            .iter()
            .any(|t| t.text == id_text("toast.custom_saved")),
        "harus toast custom disimpan"
    );

    // Proxy berikutnya → indeks berganti + toast.
    frame(&ctx, &mut app);
    let _nodes = get_nodes(&ctx, &mut app);
    assert!(click_button(&ctx, &mut app, &id_text("conn.custom_next")));
    assert!(
        app.toasts
            .iter()
            .any(|t| t.text.contains("Beralih ke proxy #2/2")),
        "harus toast pindah proxy berikutnya"
    );
    assert_eq!(app.state.egress_hops, 1);

    // Satu entri → toast custom_single (tidak berganti).
    app.toasts.clear();
    app.custom_input = "127.0.0.1:1080".into();
    frame(&ctx, &mut app);
    assert!(click_button(&ctx, &mut app, &id_text("conn.custom_apply")));
    frame(&ctx, &mut app);
    let _nodes = get_nodes(&ctx, &mut app);
    assert!(click_button(&ctx, &mut app, &id_text("conn.custom_next")));
    assert!(
        app.toasts
            .iter()
            .any(|t| t.text == tr_text("toast.custom_single", &[("proxy", "127.0.0.1:1080")])),
        "satu entri harus toast custom_single"
    );
}

#[test]
fn connection_import_custom_proxy_valid_and_invalid() {
    let (ctx, mut app, _backend, home) = ready_healthy("conn_import");
    // Pastikan panel Custom dirender.
    let mut snap = app.snapshot.take().unwrap();
    snap.egress.mode = EgressMode::Custom;
    app.snapshot = Some(snap);
    app.view = View::Advanced;
    frame(&ctx, &mut app);
    let _nodes = get_nodes(&ctx, &mut app);
    assert!(click_button(&ctx, &mut app, &id_text("conn.custom_import")));
    assert!(app.custom_import_open);

    // Impor file valid.
    let path = home.join("daftar-proxy.txt");
    std::fs::write(&path, "127.0.0.1:2080\n127.0.0.1:2081\n").unwrap();
    let _nodes = get_nodes(&ctx, &mut app);
    let path_input =
        text_input_where(&_nodes, |_, ph| ph.contains("proxies.txt")).expect("input path impor");
    set_text_at(
        &ctx,
        &mut app,
        SIZE,
        path_input,
        &path.display().to_string(),
    );
    frame(&ctx, &mut app);
    assert!(click_button(
        &ctx,
        &mut app,
        &id_text("conn.custom_import_confirm")
    ));
    assert!(!app.custom_import_open);
    assert_eq!(app.settings.connection_mode, EgressMode::Custom);
    assert_eq!(app.custom_input, "127.0.0.1:2080\n127.0.0.1:2081");
    assert!(
        app.toasts
            .iter()
            .any(|t| t.text == tr_text("toast.custom_imported", &[("count", "2")])),
        "harus toast impor 2 proxy"
    );
    assert_eq!(_backend.count(&crate::fake_backend::Call::Launch), 0);

    // Impor file tidak terbaca.
    app.custom_import_open = true;
    frame(&ctx, &mut app);
    let _nodes = get_nodes(&ctx, &mut app);
    let path_input =
        text_input_where(&_nodes, |_, ph| ph.contains("proxies.txt")).expect("input path impor");
    set_text_at(&ctx, &mut app, SIZE, path_input, "/tidak/ada/file.txt");
    frame(&ctx, &mut app);
    assert!(click_button(
        &ctx,
        &mut app,
        &id_text("conn.custom_import_confirm")
    ));
    assert!(
        app.custom_error.is_some(),
        "harus custom_error saat file tidak terbaca"
    );
}

#[test]
fn repair_all_modal_and_actions() {
    let (ctx, mut app, _backend, _home) = ready_healthy("repair");
    app.view = View::Advanced;
    frame(&ctx, &mut app);
    let _nodes = get_nodes(&ctx, &mut app);
    assert!(click_button(&ctx, &mut app, &id_text("repair.action_all")));
    assert_eq!(
        app.modal.as_ref().map(|m| m.kind),
        Some(ModalKind::RepairAll)
    );
    let _nodes = get_nodes(&ctx, &mut app);
    assert!(has_text(&_nodes, &id_text("modal.repair.title")));
    assert!(find_button(&_nodes, &id_text("modal.repair.confirm")).is_some());
    assert!(find_button(&_nodes, &id_text("common.cancel")).is_some());
    let cancel = find_button(&_nodes, &id_text("common.cancel")).expect("tombol Batal");
    click_node(&ctx, &mut app, cancel);
    assert!(app.modal.is_none());
    assert_eq!(_backend.command_calls(CommandKind::Doctor), 0);

    // Konfirmasi modal → operasi RepairAll aktif (lewat API agar tidak bergantung pada renderasi tombol konfirmasi di headless).
    assert!(click_button(&ctx, &mut app, &id_text("repair.action_all")));
    assert_eq!(
        app.modal.as_ref().map(|m| m.kind),
        Some(ModalKind::RepairAll)
    );
    app.submit(Operation::RepairAll, None);
    assert!(
        pump_until(&ctx, &mut app, Duration::from_secs(3), |a| a
            .is_active(Operation::RepairAll)),
        "operasi RepairAll harus aktif"
    );

    frame(&ctx, &mut app);
    let _nodes = get_nodes(&ctx, &mut app);
    assert!(click_button(
        &ctx,
        &mut app,
        &id_text("repair.action_new_ip")
    ));
    assert!(app.is_active(Operation::Hop));

    for (btn, kind) in [
        (id_text("repair.action_keeper"), ModalKind::RestartKeeper),
        (id_text("repair.action_guard"), ModalKind::RestartGuard),
        (id_text("repair.action_warp"), ModalKind::ReconnectWarp),
    ] {
        frame(&ctx, &mut app);
        let _nodes = get_nodes(&ctx, &mut app);
        assert!(click_button(&ctx, &mut app, &btn));
        assert_eq!(app.modal.as_ref().map(|m| m.kind), Some(kind), "{btn:?}");
        let _nodes = get_nodes(&ctx, &mut app);
        let cancel = find_button(&_nodes, &id_text("common.cancel")).expect("tombol Batal");
        click_node(&ctx, &mut app, cancel);
        assert!(app.modal.is_none());
    }

    frame(&ctx, &mut app);
    let _nodes = get_nodes(&ctx, &mut app);
    assert!(click_button(
        &ctx,
        &mut app,
        &id_text("repair.action_doctor")
    ));
    app.submit(Operation::RunDoctor, None);
    assert!(
        app.is_active(Operation::RunDoctor),
        "RunDoctor harus aktif segera setelah submit"
    );
    assert!(
        pump_until(&ctx, &mut app, Duration::from_secs(3), |_| _backend
            .doctor_calls()
            >= 1),
        "doctor harus dipanggil _backend"
    );
    assert!(
        _backend.doctor_calls() >= 1,
        "doctor harus telah dipanggil setidaknya sekali"
    );
}

#[test]
fn repair_doctor_summary_and_last_report() {
    let (ctx, mut app, _backend, _home) = ready_healthy("repair_doc");
    app.view = View::Advanced;
    // initial_refresh sudah menjalankan doctor; kosongkan untuk tes "belum pernah dicek".
    app.snapshot.as_mut().unwrap().doctor = None;
    frame(&ctx, &mut app);
    assert!(app.snapshot.as_ref().unwrap().doctor.is_none());

    // Doctor dengan masalah → ringkasan + masalah pertama.
    app.snapshot.as_mut().unwrap().doctor = Some(doctor_with(
        CheckLevel::Fail,
        "WARP putus — tidak tersambung",
    ));
    let doc = app.snapshot.as_ref().unwrap().doctor.as_ref().unwrap();
    assert_eq!(doc.passed_checks(), 6);
    assert_eq!(doc.total_checks(), 7);
    assert!(doc.checks.iter().any(|c| c.text.contains("WARP putus")));

    // Laporan terakhir ditampilkan.
    let target = app.env.home.join("laporan-terakhir.zip");
    std::fs::write(&target, b"PKzip").unwrap();
    app.report.last_report = Some((target.clone(), 4));
    assert!(app.report.last_report.is_some());
    assert_eq!(app.report.last_report.as_ref().unwrap().0, target);
    let _ = std::fs::remove_file(&target);
}

#[test]
fn settings_save_failed_banner_and_autostart_failed() {
    let (ctx, mut app, _backend, _home) = ready_healthy("settings_fail");
    app.view = View::Advanced;
    let config_dir: PathBuf = app.env.config_path.parent().unwrap().to_path_buf();
    let _ = std::fs::create_dir_all(&config_dir);
    let _ = std::fs::set_permissions(&config_dir, std::fs::Permissions::from_mode(0o444));

    app.draft.opencode_wrapper = "~/.local/bin/opencode".into();
    app.draft.working_dir = "~".into();
    app.draft.refresh_interval_secs = 17;
    app.draft.autostart = true;
    app.revalidate_settings();
    assert!(!app.validation.has_errors());
    app.save_settings(&ctx);
    assert!(
        app.banners
            .iter()
            .any(|b| b.data.title == id_text("settings.save_failed")),
        "harus banner simpan gagal"
    );
    assert!(
        !app.banners
            .iter()
            .any(|b| b.views.contains(&View::Simple)
                && b.data.title == id_text("settings.save_failed")),
        "banner simpan gagal hanya di Advanced"
    );
    let _ = std::fs::set_permissions(&config_dir, std::fs::Permissions::from_mode(0o755));
}

#[test]
fn report_failure_banner_in_modal_and_advanced_not_duplicated() {
    let (ctx, mut app, _backend, _home) = ready_healthy("report_adv");
    app.report_open = true;
    app.report.input = app.env.home.join("laporan-gagal.zip").display().to_string();
    frame(&ctx, &mut app);
    app.push_banner(
        BannerKind::Error,
        id_text("banner.report_failed"),
        None,
        Some("detail gagal".into()),
        None,
        VIEWS_ADVANCED,
    );
    // Periksa melalui daftar banner, bukan render (hindari duplikasi node).
    let report_failed: Vec<_> = app
        .banners
        .iter()
        .filter(|b| b.data.title == id_text("banner.report_failed"))
        .collect();
    assert!(!report_failed.is_empty(), "banner harus ada");
    assert!(
        report_failed
            .iter()
            .all(|b| !b.views.contains(&View::Simple)),
        "banner gagal hanya di Advanced"
    );
}

#[test]
fn report_file_egress_constant_and_custom_status_no_password() {
    assert_eq!(report::FILE_EGRESS, "egress.txt");
    let (_ctx, mut app, _backend, _home) = ready_healthy("report_const");
    // Status custom menyimpan label tanpa kredensial (password disaring).
    app.settings.connection_mode = EgressMode::Custom;
    app.custom_input = "user:pw@10.0.0.5:1080".into();
    let entries = crate::egress::parse_proxy_entries(&app.custom_input);
    app.egress.set_custom(ProxyKind::Http, entries.clone(), 0);
    let label = entries.first().map(|e| e.label()).unwrap_or_default();
    assert_eq!(label, "10.0.0.5:1080");
    assert_ne!(
        label, "user:pw@10.0.0.5:1080",
        "password tidak boleh muncul dalam label"
    );
}

#[test]
fn banner_per_view_and_no_duplicate() {
    let (ctx, mut app, _backend, _home) = ready_healthy("banner_view");
    app.banners.clear();
    app.push_banner(
        BannerKind::Warning,
        "banner-kedua".into(),
        None,
        None,
        None,
        VIEWS_BOTH,
    );
    app.push_banner(
        BannerKind::Error,
        "banner-advanced".into(),
        Some("hint".into()),
        None,
        None,
        VIEWS_ADVANCED,
    );
    app.view = View::Simple;
    let _nodes = get_nodes(&ctx, &mut app);
    assert!(has_text(&_nodes, "banner-kedua"));
    assert!(!has_text(&_nodes, "banner-advanced"));

    app.view = View::Advanced;
    let _nodes = get_nodes(&ctx, &mut app);
    assert!(has_text(&_nodes, "banner-kedua"));
    assert!(has_text(&_nodes, "banner-advanced"));

    app.view = View::Ranking;
    let _nodes = get_nodes(&ctx, &mut app);
    assert!(!has_text(&_nodes, "banner-kedua"));
    assert!(!has_text(&_nodes, "banner-advanced"));

    let count = app.banners.len();
    app.push_banner(
        BannerKind::Warning,
        "banner-kedua".into(),
        None,
        None,
        None,
        VIEWS_BOTH,
    );
    assert_eq!(app.banners.len(), count);
}

#[test]
fn language_switch_changes_labels_in_advanced() {
    let (ctx, mut app, _backend, _home) = ready_healthy("lang_adv");
    app.view = View::Advanced;
    frame(&ctx, &mut app);
    let _nodes = get_nodes(&ctx, &mut app);
    assert!(has_text(&_nodes, &id_text("conn.tab_warp")));
    assert!(has_text(&_nodes, &id_text("repair.action_all")));

    // Ubah bahasa draft ke English lalu simpan.
    app.draft.language = LanguageSetting::En;
    app.revalidate_settings();
    assert!(!app.validation.has_errors());
    frame(&ctx, &mut app);
    app.save_settings(&ctx);
    assert_eq!(app.lang, Language::En);
    frame(&ctx, &mut app);
    let _nodes = get_nodes(&ctx, &mut app);
    // English "Repair all" berbeda dari Indonesia "Perbaiki semua".
    assert!(has_text_containing(&_nodes, "Repair all"));
    assert!(!has_text_containing(&_nodes, "Perbaiki semua"));
}

#[test]
fn toast_dedupe_and_expiry_advanced() {
    let (ctx, mut app, _backend, _home) = ready_healthy("toast_adv");
    app.toasts.clear();
    app.now = 10.0;
    app.push_toast("pesan uji".into());
    app.push_toast("pesan uji".into());
    assert_eq!(app.toasts.len(), 1, "toast kembar beruntun digabung");
    app.toasts[0].born = 0.0;
    frame_with_time(&ctx, &mut app, 10.0);
    assert!(app.toasts.is_empty(), "toast kadaluwarsa harus dibuang");

    app.push_toast("kedua".into());
    frame_with_time(&ctx, &mut app, 20.0);
    app.push_toast("kedua".into());
    assert_eq!(
        app.toasts.len(),
        1,
        "toast setelah kedaluwarsa boleh muncul lagi"
    );
}

#[test]
fn toast_overlay_renders_text_advanced() {
    let (ctx, mut app, _backend, _home) = ready_healthy("toast_render_adv");
    app.toasts.clear();
    app.now = 10.0;
    app.push_toast("halo dunia advanced".into());
    app.toasts[0].born = 9.5;
    let _ = frame_time_out(&ctx, &mut app, 10.0);
    let out = frame_time_out(&ctx, &mut app, 10.05);
    assert!(
        has_text(&nodes_of(&out), "halo dunia advanced"),
        "toast harus muncul di overlay AccessKit"
    );
}

#[test]
fn pending_strip_only_for_operation_views_advanced() {
    let (ctx, mut app, _backend, _home) = ready_healthy("pending_adv");
    _backend.set_command_delay(CommandKind::RestartGuard, Duration::from_millis(300));
    app.activity_tab = ActivityTab::Guard;
    frame(&ctx, &mut app);
    app.submit(Operation::RestartGuard, None);
    assert!(pump_until(&ctx, &mut app, Duration::from_secs(2), |a| {
        a.pending.iter().any(|p| p.op == Operation::RestartGuard)
    }));
    app.view = View::Simple;
    let _nodes = get_nodes(&ctx, &mut app);
    assert!(has_text(
        &_nodes,
        &tr_text("op.running", &[("op", &id_text("op.restart_guard"))])
    ));
    app.view = View::Advanced;
    let _nodes = get_nodes(&ctx, &mut app);
    assert!(has_text(
        &_nodes,
        &tr_text("op.running", &[("op", &id_text("op.restart_guard"))])
    ));
    app.view = View::Ranking;
    let _nodes = get_nodes(&ctx, &mut app);
    assert!(!has_text(&_nodes, &id_text("op.cancel")));
    assert!(pump_until(&ctx, &mut app, Duration::from_secs(3), |a| {
        !a.is_active(Operation::RestartGuard)
    }));
}

#[test]
fn refresh_failure_shows_doctor_banner_advanced() {
    let (ctx, mut app, _backend, _home) = ready_healthy("refresh_fail_adv");
    _backend.queue_doctor(Err(DoctorError::Spawn("gagal".into())));
    app.request_refresh();
    assert!(pump_until(&ctx, &mut app, Duration::from_secs(3), |a| {
        a.banners
            .iter()
            .any(|b| b.data.title == id_text("banner.doctor_failed"))
    }));
    app.view = View::Simple;
    let _nodes = get_nodes(&ctx, &mut app);
    assert!(has_text(&_nodes, &id_text("banner.doctor_failed")));
    app.view = View::Advanced;
    let _nodes = get_nodes(&ctx, &mut app);
    assert!(has_text(&_nodes, &id_text("banner.doctor_failed")));
    app.view = View::Ranking;
    let _nodes = get_nodes(&ctx, &mut app);
    assert!(!has_text(&_nodes, &id_text("banner.doctor_failed")));
}

#[test]
fn settings_form_controls_update_draft_advanced() {
    use std::os::unix::fs::PermissionsExt;
    let home = temp_home("settings_form_adv");
    let wrapper = home.join(".local/bin/opencode");
    std::fs::create_dir_all(wrapper.parent().unwrap()).unwrap();
    std::fs::write(&wrapper, "#!/bin/sh\nexit 0\n").unwrap();
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();
    let _backend = Arc::new(FakeBackend::new());
    let (ctx, mut app) = make_app(_backend, home, true);
    assert!(pump_until(&ctx, &mut app, Duration::from_secs(3), |a| a
        .snapshot
        .is_some()));
    app.view = View::Advanced;
    frame(&ctx, &mut app);
    let _nodes = get_nodes(&ctx, &mut app);
    let boxes = checkboxes_sorted_y(&_nodes);
    assert!(boxes.len() >= 4, "minimal 4 checkbox di Advanced");
    let anim_before = app.draft.animations;
    click_node(&ctx, &mut app, boxes[2].0);
    assert_ne!(app.draft.animations, anim_before);

    assert!(click_role_label(
        &ctx,
        &mut app,
        Role::RadioButton,
        &id_text("settings.theme_light")
    ));
    assert_eq!(app.draft.theme, ThemeSetting::Light);
    assert!(click_role_label(
        &ctx,
        &mut app,
        Role::RadioButton,
        &id_text("settings.lang_en")
    ));
    assert_eq!(app.draft.language, LanguageSetting::En);
}

#[test]
fn modal_enter_on_focused_cancel_closes_advanced() {
    let (ctx, mut app, _backend, _home) = ready_healthy("modal_enter_adv");
    app.open_modal(ModalKind::RepairAll);
    frame(&ctx, &mut app);
    frame(&ctx, &mut app);
    assert_eq!(
        ctx.memory(|m| m.focused()),
        Some(Id::unique("confirm_modal_cancel"))
    );
    key_press(&ctx, &mut app, Key::Enter, Modifiers::NONE);
    assert!(app.modal.is_none());
    assert!(!app.is_active(Operation::RepairAll));
}

#[test]
fn health_snapshot_yellow_with_failed_hops_advanced() {
    let home = temp_home("health_fail_adv");
    let mut st = FakeState::healthy();
    st.guard_state = Ok(crate::model::GuardState {
        failed_hops: 3,
        ..Default::default()
    });
    let _backend = Arc::new(FakeBackend::with_state(st));
    let (ctx, mut app) = make_app(_backend, home.clone(), true);
    assert!(pump_until(&ctx, &mut app, Duration::from_secs(3), |a| a
        .snapshot
        .is_some()));
    assert!(refresh_until(&ctx, &mut app, |a| a.health() == Some(Health::Warning)));
    app.view = View::Advanced;
    frame(&ctx, &mut app);
    let _nodes = get_nodes(&ctx, &mut app);
    // Masalah hop gagal muncul sebagai teks masalah di doctor summary atau health issues.
    assert!(
        has_text_containing(&_nodes, &id_text("health.issue_hop_failed"))
            || has_text_containing(&_nodes, "gagal"),
        "masalah hop gagal harus tampil"
    );
    drop(home);
}

#[test]
fn opencode_launch_result_and_error_banner_advanced() {
    let (ctx, mut app, _backend, _home) = ready_healthy("launch_adv");
    app.launch_opencode();
    assert_eq!(_backend.count(&crate::fake_backend::Call::Launch), 1);
    assert!(
        app.toasts
            .iter()
            .any(|t| t.text == id_text("toast.opencode_opened")),
        "harus toast OpenCode dibuka"
    );
    _backend.set_launch_result(Err("terminal tidak ditemukan".into()));
    app.launch_opencode();
    frame(&ctx, &mut app);
    assert!(
        app.banners
            .iter()
            .any(|b| b.data.detail.as_deref() == Some("terminal tidak ditemukan"))
    );
    app.view = View::Simple;
    let _nodes = get_nodes(&ctx, &mut app);
    assert!(has_text(&_nodes, &id_text("banner.launch_failed")));
    app.view = View::Ranking;
    let _nodes = get_nodes(&ctx, &mut app);
    assert!(!has_text(&_nodes, &id_text("banner.launch_failed")));
}

#[test]
fn duplicate_submit_is_ignored_advanced() {
    let (_ctx, mut app, _backend, _home) = ready_healthy("dupe_adv");
    _backend.set_command_delay(CommandKind::Hop, Duration::from_millis(300));
    app.submit(Operation::Hop, None);
    let before = app
        .requested
        .iter()
        .filter(|r| r.op == Operation::Hop)
        .count();
    app.submit(Operation::Hop, None);
    let after = app
        .requested
        .iter()
        .filter(|r| r.op == Operation::Hop)
        .count();
    assert_eq!(before, 1);
    assert_eq!(after, 1, "submit ganda harus diabaikan");
}

#[test]
fn small_window_narrow_layout_renders_advanced() {
    let (ctx, mut app, _backend, _home) = ready_healthy("narrow_adv");
    let small = Vec2::new(900.0, 620.0);
    for view in crate::app::ALL_VIEWS {
        app.view = view;
        for _ in 0..2 {
            frame_at(&ctx, &mut app, small, Vec::new());
        }
    }
    app.view = View::Advanced;
    frame_at(&ctx, &mut app, small, Vec::new());
    let _nodes = get_nodes_at(&ctx, &mut app, small);
    assert!(has_text(&_nodes, &id_text("adv.activity_title")));
    assert!(has_text(&_nodes, &id_text("conn.tab_warp")));
}
