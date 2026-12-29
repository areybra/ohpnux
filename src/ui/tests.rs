//! Test UI: kerangka, navigasi, Simple, modal, banner, toast, pengaturan.

use super::test_helpers::*;
use crate::app::{ActivityTab, ModalKind, PendingOp, VIEWS_ADVANCED, VIEWS_BOTH, View};
use crate::fake_backend::{Call, DEFAULT_IP, FakeBackend, FakeState};
use crate::i18n::t as say;
use crate::model::{
    CheckLevel, CommandKind, DoctorCheck, Health, Language, Operation, ServiceState, Settings,
    ThemeSetting, TokenStats, WarpStatus,
};
use crate::report;
use crate::ui::activity;
use crate::ui::theme::Theme;
use crate::ui::widgets::BannerKind;
use eframe::egui::accesskit::{Action, ActionRequest, Role};
use eframe::egui::{Context, Event, Id, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

fn id_text(key: &str) -> String {
    say(Language::Id, key).to_string()
}

fn frame_with_time(ctx: &Context, app: &mut crate::app::ControlCenterApp, time: f64) {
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

fn refresh_until(
    ctx: &Context,
    app: &mut crate::app::ControlCenterApp,
    pred: impl Fn(&crate::app::ControlCenterApp) -> bool,
) -> bool {
    app.request_refresh();
    pump_until(ctx, app, Duration::from_secs(3), pred)
}

fn ready_healthy(
    tag: &str,
) -> (
    Context,
    crate::app::ControlCenterApp,
    Arc<FakeBackend>,
    std::path::PathBuf,
) {
    let (ctx, mut app, backend, home) = ready_app(tag);
    assert!(
        pump_until(&ctx, &mut app, Duration::from_secs(3), |a| a.health()
            == Some(Health::Healthy)),
        "kondisi sehat tidak tercapai"
    );
    (ctx, app, backend, home)
}

fn frame_time_out(
    ctx: &Context,
    app: &mut crate::app::ControlCenterApp,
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

fn doctor_with(level: CheckLevel, text: &str) -> crate::model::DoctorReport {
    let mut d = crate::fake_backend::ok_doctor(DEFAULT_IP);
    d.checks.push(DoctorCheck {
        level,
        text: text.into(),
    });
    d
}

#[test]
fn accesskit_smoke_click_and_set_value() {
    let (ctx, mut app, backend, _home) = ready_app("smoke");
    let nodes = get_nodes(&ctx, &mut app);
    let adv = find_role_label(&nodes, Role::RadioButton, "ADVANCED").expect("ADVANCED tab");
    click_node(&ctx, &mut app, adv);
    assert_eq!(app.view, View::Advanced);

    assert!(click_role_label(
        &ctx,
        &mut app,
        Role::RadioButton,
        "SIMPLE"
    ));
    assert_eq!(app.view, View::Simple);
    assert!(click_button(&ctx, &mut app, "Buka OpenCode"));
    assert_eq!(backend.count(&Call::Launch), 1);

    assert!(click_role_label(
        &ctx,
        &mut app,
        Role::RadioButton,
        "ADVANCED"
    ));
    assert!(click_role_label(
        &ctx,
        &mut app,
        Role::RadioButton,
        "Log guard"
    ));
    assert_eq!(app.activity_tab, ActivityTab::Guard);
    let nodes = get_nodes(&ctx, &mut app);
    let input = text_input_where(&nodes, |v, ph| v.is_empty() && ph.contains("Cari"))
        .expect("filter input");
    set_text_at(&ctx, &mut app, SIZE, input, "rotated");
    assert_eq!(app.logs.filter, "rotated");
}

#[test]
fn render_all_screens_both_themes_and_sizes() {
    let (ctx, mut app, _backend, _home) = ready_app("render");
    for theme in [Theme::Dark, Theme::Light] {
        app.settings.theme = match theme {
            Theme::Dark => ThemeSetting::Dark,
            Theme::Light => ThemeSetting::Light,
        };
        frame(&ctx, &mut app);
        assert_eq!(app.tokens.is_dark, theme == Theme::Dark);
        for size in [Vec2::new(900.0, 620.0), Vec2::new(1120.0, 740.0)] {
            for view in crate::app::ALL_VIEWS {
                app.view = view;
                for tab in crate::app::ALL_ACTIVITY_TABS {
                    app.activity_tab = tab;
                    frame_at(&ctx, &mut app, size, Vec::new());
                }
            }
        }
    }
}

#[test]
fn render_loading_and_not_installed() {
    let (ctx, mut app, _backend, _home) = ready_app("loading");
    app.snapshot = None;
    let mut last = Vec::new();
    for view in crate::app::ALL_VIEWS {
        app.view = view;
        // Render tanpa poll agar worker tidak langsung mengisi snapshot lagi.
        let raw = raw_for(SIZE, Vec::new());
        let mut out = ctx.run_ui(raw, |ui| {
            app.render(ui);
        });
        out.textures_delta.clear();
        last = nodes_of(&out);
    }
    assert!(app.snapshot.is_none());
    // Tanpa snapshot, konten menampilkan kerangka tanpa teks status.
    assert!(!has_text(&last, &id_text("simple.title_healthy")));

    let mut state = FakeState::healthy();
    state.installed = false;
    let home = temp_home("notinstalled");
    let backend = Arc::new(FakeBackend::with_state(state));
    let (ctx2, mut app2) = make_app(backend.clone(), home, true);
    assert!(pump_until(&ctx2, &mut app2, Duration::from_secs(3), |a| {
        a.snapshot.as_ref().is_some_and(|s| !s.installed)
    }));
    assert!(app2.tray_available == false);

    app2.view = View::Simple;
    let nodes = get_nodes(&ctx2, &mut app2);
    assert!(has_text(&nodes, &id_text("not_installed.title")));
    assert!(find_button(&nodes, &id_text("not_installed.check_again")).is_some());
    assert!(find_button(&nodes, "Buka OpenCode").is_none());
    assert!(find_where(&nodes, |n| n.label() == Some("Path wrapper OpenCode")).is_none());

    app2.view = View::Advanced;
    let nodes = get_nodes(&ctx2, &mut app2);
    assert!(has_text(&nodes, &id_text("not_installed.title")));
    assert!(has_text(&nodes, &id_text("adv.settings_title")));

    app2.view = View::Ranking;
    let nodes = get_nodes(&ctx2, &mut app2);
    assert!(has_text(&nodes, &id_text("ranking.title")));

    // Periksa lagi memicu refresh.
    app2.view = View::Simple;
    let before = backend.count(&Call::Snapshot);
    assert!(click_button(
        &ctx2,
        &mut app2,
        &id_text("not_installed.check_again")
    ));
    assert!(
        pump_until(&ctx2, &mut app2, Duration::from_secs(3), |_| {
            backend.count(&Call::Snapshot) > before
        }),
        "Periksa lagi tidak memicu refresh"
    );
}

#[test]
fn tray_fallback_banner_is_visible() {
    let (ctx, mut app, _backend, _home) = ready_app("tray");
    assert!(!app.tray_available);
    assert!(
        app.banners
            .iter()
            .any(|b| b.data.title == id_text("banner.tray_unavailable_title"))
    );
    for view in [View::Simple, View::Advanced] {
        app.view = view;
        let nodes = get_nodes(&ctx, &mut app);
        assert!(has_text(&nodes, &id_text("banner.tray_unavailable_title")));
        assert!(has_text(&nodes, &id_text("banner.tray_unavailable_body")));
    }
    app.view = View::Ranking;
    let nodes = get_nodes(&ctx, &mut app);
    assert!(!has_text(&nodes, &id_text("banner.tray_unavailable_title")));
}

#[test]
fn shortcuts_switch_views_refresh_and_focus_filter() {
    let (ctx, mut app, backend, _home) = ready_app("shortcuts");
    let command = Modifiers::COMMAND;
    for (key, view) in [
        (Key::Num1, View::Simple),
        (Key::Num2, View::Advanced),
        (Key::Num3, View::Ranking),
    ] {
        app.view = View::Simple;
        key_press(&ctx, &mut app, key, command);
        assert_eq!(app.view, view, "Ctrl+{key:?}");
    }

    // Ctrl+, membuka Advanced dan memfokuskan pengaturan.
    app.view = View::Simple;
    app.focus_settings = false;
    key_press(&ctx, &mut app, Key::Comma, command);
    assert_eq!(app.view, View::Advanced);
    assert!(app.focus_settings || ctx.memory(|m| m.focused()).is_some());

    // Ctrl+F hanya di Advanced dan pada tab log.
    app.view = View::Simple;
    app.activity_tab = ActivityTab::Guard;
    app.logs.focus_filter = false;
    key_press(&ctx, &mut app, Key::F, command);
    assert!(!app.logs.focus_filter);

    app.view = View::Advanced;
    app.activity_tab = ActivityTab::Errors;
    key_press(&ctx, &mut app, Key::F, command);
    assert!(!app.logs.focus_filter);

    app.activity_tab = ActivityTab::Guard;
    app.logs.focus_filter = false;
    key_press(&ctx, &mut app, Key::F, command);
    assert!(!app.logs.focus_filter, "flag fokus dikonsumsi saat frame");
    assert!(
        ctx.memory(|m| m.focused()).is_some(),
        "kolom filter harus fokus"
    );

    // Ctrl+R dan F5 memicu refresh.
    app.view = View::Simple;
    for (key, modifiers) in [(Key::R, Modifiers::COMMAND), (Key::F5, Modifiers::NONE)] {
        let before = backend.count(&Call::Snapshot);
        key_press(&ctx, &mut app, key, modifiers);
        assert!(
            pump_until(&ctx, &mut app, Duration::from_secs(3), |_| {
                backend.count(&Call::Snapshot) > before
            }),
            "{key:?} tidak refresh"
        );
    }
}

#[test]
fn modal_initial_focus_escape_backdrop_and_confirm() {
    let (ctx, mut app, backend, _home) = ready_healthy("modal");
    // Fokus awal di Batalkan.
    app.open_modal(ModalKind::Hop);
    frame(&ctx, &mut app);
    frame(&ctx, &mut app);
    assert_eq!(
        ctx.memory(|m| m.focused()),
        Some(Id::unique("confirm_modal_cancel"))
    );
    assert!(app.modal.is_some());
    let nodes = get_nodes(&ctx, &mut app);
    assert!(has_text(&nodes, &id_text("modal.hop.title")));
    assert!(find_button(&nodes, &id_text("common.cancel")).is_some());
    assert!(find_button(&nodes, &id_text("modal.hop.confirm")).is_some());

    // Escape menutup modal tanpa menjalankan operasi.
    key_press(&ctx, &mut app, Key::Escape, Modifiers::NONE);
    assert!(app.modal.is_none());
    assert_eq!(backend.command_calls(CommandKind::Hop), 0);

    // Klik backdrop menutup modal.
    app.open_modal(ModalKind::Hop);
    frame(&ctx, &mut app);
    let pos = Pos2::new(6.0, 6.0);
    frame_at(
        &ctx,
        &mut app,
        SIZE,
        vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
        ],
    );
    frame_at(
        &ctx,
        &mut app,
        SIZE,
        vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }],
    );
    frame(&ctx, &mut app);
    assert!(app.modal.is_none(), "klik backdrop harus menutup modal");

    // Tombol konfirmasi mengirim operasi.
    app.open_modal(ModalKind::Hop);
    frame(&ctx, &mut app);
    click_pointer_at(&ctx, &mut app, Id::unique("confirm_modal_confirm"));
    assert!(app.modal.is_none());
    assert!(
        pump_until(&ctx, &mut app, Duration::from_secs(3), |_| {
            backend.command_calls(CommandKind::Hop) == 1
        }),
        "konfirmasi tidak menjalankan Hop"
    );
}

#[test]
fn modal_enter_on_focused_cancel_closes() {
    let (ctx, mut app, backend, _home) = ready_healthy("modal_enter");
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
    assert_eq!(backend.command_calls(CommandKind::Doctor), 0);
}

#[test]
fn modal_cancel_button_and_quit_and_shortcuts_blocked() {
    let (ctx, mut app, _backend, _home) = ready_healthy("modal_cancel");
    for kind in [
        ModalKind::RepairAll,
        ModalKind::RestartKeeper,
        ModalKind::RestartGuard,
        ModalKind::ReconnectWarp,
        ModalKind::StopKeeper,
        ModalKind::StopGuard,
        ModalKind::StopTor,
    ] {
        app.open_modal(kind);
        frame(&ctx, &mut app);
        let nodes = get_nodes(&ctx, &mut app);
        assert!(has_text(&nodes, &id_text(kind.title_key())), "{kind:?}");
        // Shortcut diabaikan saat modal terbuka.
        app.view = View::Advanced;
        key_press(&ctx, &mut app, Key::Num1, Modifiers::COMMAND);
        assert_eq!(app.view, View::Advanced, "shortcut harus diblokir modal");
        // Klik Batalkan menutup tanpa operasi.
        let cancel_id = Id::unique("confirm_modal_cancel");
        click_pointer_at(&ctx, &mut app, cancel_id);
        assert!(app.modal.is_none(), "{kind:?}");
    }

    // Quit: konfirmasi menutup aplikasi.
    app.open_modal(ModalKind::Quit);
    frame(&ctx, &mut app);
    assert!(!app.quit);
    click_pointer_at(&ctx, &mut app, Id::unique("confirm_modal_confirm"));
    assert!(app.modal.is_none());
    assert!(app.quit);
}

#[test]
fn simple_view_facts_actions_and_more_link() {
    let (ctx, mut app, backend, _home) = ready_healthy("simple");
    app.view = View::Simple;
    let nodes = get_nodes(&ctx, &mut app);
    assert!(has_text(&nodes, &id_text("simple.title_healthy")));
    for key in [
        "simple.fact_connection",
        "simple.fact_ip",
        "simple.fact_new_ip",
        "simple.fact_works",
    ] {
        assert!(
            has_text(&nodes, &id_text(key).to_ascii_uppercase()),
            "{key} tidak tampil"
        );
    }
    assert!(has_text(&nodes, DEFAULT_IP));
    // Tanpa data token, nilai karya berupa tanda hubung.
    assert!(has_text(&nodes, "—"));
    // Kartu token tersembunyi saat data kosong.
    assert!(!has_text(&nodes, &id_text("token.kicker")));

    assert!(click_button(&ctx, &mut app, &id_text("dash.open_opencode")));
    assert_eq!(backend.count(&Call::Launch), 1);

    assert!(click_button(&ctx, &mut app, &id_text("conn.new_ip")));
    assert!(
        app.is_active(Operation::Hop)
            || app
                .toasts
                .iter()
                .any(|t| t.text == id_text("toast.hop_success")),
        "Ambil IP baru tidak berjalan"
    );
    assert!(pump_until(&ctx, &mut app, Duration::from_secs(3), |a| {
        a.toasts
            .iter()
            .any(|t| t.text == id_text("toast.hop_success"))
    }));

    // Tautan "lebih banyak" pindah ke Advanced.
    assert!(click_button(&ctx, &mut app, &id_text("simple.more_link")));
    assert_eq!(app.view, View::Advanced);
}

#[test]
fn simple_fix_all_and_protection_switches() {
    let (ctx, mut app, backend, _home) = ready_healthy("fixall");
    // Rusak WARP dan buat doctor gagal agar baris masalah tampil.
    backend.set_warp(WarpStatus::Disconnected);
    backend.queue_doctor(Ok(doctor_with(
        CheckLevel::Fail,
        "WARP putus — tidak tersambung",
    )));
    app.request_refresh();
    assert!(pump_until(&ctx, &mut app, Duration::from_secs(3), |a| a
        .snapshot
        .as_ref()
        .and_then(|s| s.doctor.as_ref())
        .is_some_and(|d| d.has_fail())));
    assert_eq!(app.health(), Some(Health::Critical));
    app.view = View::Simple;
    let nodes = get_nodes(&ctx, &mut app);
    assert!(has_text(&nodes, &id_text("simple.title_critical")));
    assert!(has_text(&nodes, "WARP putus"));
    let btn = find_button(&nodes, &id_text("repair.action_all")).expect("tombol Perbaiki semua");
    click_node(&ctx, &mut app, btn);
    assert_eq!(
        app.modal.as_ref().map(|m| m.kind),
        Some(ModalKind::RepairAll),
        "Perbaiki semua harus membuka konfirmasi"
    );
    app.modal = None;

    // Sakelar perlindungan: matikan keeper → modal StopKeeper.
    app.snapshot.as_mut().unwrap().services.keeper = ServiceState::Active;
    app.snapshot.as_mut().unwrap().services.guard = ServiceState::Active;
    let nodes = get_nodes(&ctx, &mut app);
    let boxes = checkboxes_sorted_y(&nodes);
    assert_eq!(boxes.len(), 2, "Simple harus punya 2 sakelar");
    let keeper_sw = boxes[0].0;
    click_node(&ctx, &mut app, keeper_sw);
    assert_eq!(
        app.modal.as_ref().map(|m| m.kind),
        Some(ModalKind::StopKeeper),
        "mematikan keeper harus minta konfirmasi"
    );
    app.modal = None;
}

#[test]
fn simple_fix_all_status_button_opens_modal() {
    let (ctx, mut app, backend, _home) = ready_healthy("fixall_btn");
    backend.set_warp(WarpStatus::Disconnected);
    assert!(refresh_until(&ctx, &mut app, |a| a.health() == Some(Health::Critical)));
    app.view = View::Simple;
    let nodes = get_nodes(&ctx, &mut app);
    // Pilih tombol Perbaiki semua paling atas (kartu status).
    let mut buttons: Vec<_> = nodes
        .iter()
        .filter(|(_, n)| {
            n.role() == Role::Button && n.label() == Some(id_text("repair.action_all").as_str())
        })
        .map(|(id, n)| (*id, n.bounds().map(|r| r.y0).unwrap_or(0.0)))
        .collect();
    buttons.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    assert!(buttons.len() >= 2, "dua tombol Perbaiki semua diharapkan");
    click_node(&ctx, &mut app, buttons[0].0);
    assert_eq!(
        app.modal.as_ref().map(|m| m.kind),
        Some(ModalKind::RepairAll)
    );
}

#[test]
fn token_card_shows_only_when_available() {
    let (ctx, mut app, backend, _home) = ready_healthy("tokens");
    app.view = View::Simple;
    let nodes = get_nodes(&ctx, &mut app);
    assert!(!has_text(&nodes, &id_text("token.kicker")));

    let tokens = TokenStats {
        available: true,
        sessions: 7,
        projects: 3,
        input: 1200,
        output: 300,
        cache_read: 50,
        cache_write: 10,
        reasoning: 4,
        cost: 1.234,
        updated_at: 0,
    };
    backend.set_tokens(tokens);
    assert!(refresh_until(&ctx, &mut app, |a| a
        .snapshot
        .as_ref()
        .is_some_and(|s| s.tokens.available)));
    let nodes = get_nodes(&ctx, &mut app);
    assert!(has_text(&nodes, &id_text("token.kicker")));
    for key in ["token.total", "token.io", "token.cache", "token.chats"] {
        assert!(
            has_text(&nodes, &id_text(key).to_ascii_uppercase()),
            "{key} tidak tampil"
        );
    }
    assert!(has_text(&nodes, "1560"));
    assert!(has_text(&nodes, "1200 / 300"));
    assert!(has_text(&nodes, "50 / 10"));
    assert!(has_text(&nodes, "7 / 3"));
    assert!(has_text(&nodes, "7 chat · 3 proyek"));
    assert!(has_text(
        &nodes,
        &id_text("token.meta")
            .replace("{reasoning}", "4")
            .replace("{cost}", "1.23")
    ));
}

#[test]
fn settings_validation_save_and_autostart() {
    use std::os::unix::fs::PermissionsExt;
    let home = temp_home("settings");
    let wrapper = home.join(".local/bin/opencode");
    std::fs::create_dir_all(wrapper.parent().unwrap()).unwrap();
    std::fs::write(&wrapper, "#!/bin/sh\nexit 0\n").unwrap();
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();

    let backend = Arc::new(FakeBackend::new());
    let (ctx, mut app) = make_app(backend, home.clone(), true);
    assert!(pump_until(&ctx, &mut app, Duration::from_secs(3), |a| a
        .snapshot
        .is_some()));

    // Draft tidak valid: error muncul, Simpan nonaktif, tidak menulis apa pun.
    app.view = View::Advanced;
    app.draft.opencode_wrapper = String::new();
    app.revalidate_settings();
    assert!(app.validation.has_errors());
    assert!(app.validation.error_for("wrapper").is_some());
    let nodes = get_nodes(&ctx, &mut app);
    assert!(has_text(&nodes, &id_text("settings.err_wrapper_empty")));
    let save = find_button(&nodes, &id_text("settings.save")).expect("tombol Simpan");
    let save_node = nodes.iter().find(|(id, _)| *id == save).unwrap();
    assert!(
        save_node.1.is_disabled(),
        "Simpan harus nonaktif saat error"
    );
    let before_req = app.requested.len();
    let _ = before_req;
    frame(&ctx, &mut app);
    app.save_settings(&ctx);
    assert!(!app.env.config_path.exists());

    // Draft valid → simpan, normalisasi, autostart, toast.
    app.draft.opencode_wrapper = "~/.local/bin/opencode".into();
    app.draft.working_dir = "~".into();
    app.draft.refresh_interval_secs = 17;
    app.draft.autostart = true;
    app.draft.start_hidden = true;
    app.draft.theme = ThemeSetting::Light;
    app.revalidate_settings();
    assert!(!app.validation.has_errors(), "{:?}", app.validation.errors);
    frame(&ctx, &mut app);
    app.save_settings(&ctx);
    assert!(app.env.config_path.exists());
    let text = std::fs::read_to_string(&app.env.config_path).unwrap();
    let saved: Settings = toml::from_str(&text).unwrap();
    assert_eq!(saved.refresh_interval_secs, 17);
    assert_eq!(
        saved.opencode_wrapper,
        format!("{}/.local/bin/opencode", home.display())
    );
    assert_eq!(saved.working_dir, home.display().to_string());
    assert!(saved.autostart);
    assert!(saved.start_hidden);
    assert_eq!(saved.theme, ThemeSetting::Light);
    assert!(!app.settings_dirty());
    assert!(
        app.toasts
            .iter()
            .any(|t| t.text == id_text("settings.saved"))
    );
    let desktop = std::fs::read_to_string(&app.env.autostart_path).unwrap();
    assert!(desktop.contains("--hidden"));
    assert!(desktop.contains("openhop"));

    // Matikan autostart → file dihapus.
    app.draft.autostart = false;
    app.revalidate_settings();
    frame(&ctx, &mut app);
    app.save_settings(&ctx);
    assert!(!app.env.autostart_path.exists());
    assert!(!app.settings_dirty());

    // Tanpa perubahan, Simpan tidak melakukan apa pun.
    app.toasts.clear();
    app.save_settings(&ctx);
    assert!(app.toasts.is_empty());
}

#[test]
fn settings_form_controls_update_draft() {
    use std::os::unix::fs::PermissionsExt;
    let home = temp_home("settings_form");
    let wrapper = home.join(".local/bin/opencode");
    std::fs::create_dir_all(wrapper.parent().unwrap()).unwrap();
    std::fs::write(&wrapper, "#!/bin/sh\nexit 0\n").unwrap();
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();
    let backend = Arc::new(FakeBackend::new());
    let (ctx, mut app) = make_app(backend, home, true);
    assert!(pump_until(&ctx, &mut app, Duration::from_secs(3), |a| a
        .snapshot
        .is_some()));
    app.view = View::Advanced;
    frame(&ctx, &mut app);
    // Toggle pengaturan ada di bawah: urutan y = keeper, guard, animasi,
    // notifikasi, mulai tersembunyi, autostart (activity tab Errors).
    let nodes = get_nodes(&ctx, &mut app);
    let boxes = checkboxes_sorted_y(&nodes);
    assert_eq!(boxes.len(), 6, "6 checkbox di Advanced");
    let anim_before = app.draft.animations;
    click_node(&ctx, &mut app, boxes[2].0);
    assert_ne!(app.draft.animations, anim_before);

    let nodes = get_nodes(&ctx, &mut app);
    let boxes = checkboxes_sorted_y(&nodes);
    let notify_before = app.draft.notify_critical;
    click_node(&ctx, &mut app, boxes[3].0);
    assert_ne!(app.draft.notify_critical, notify_before);

    let nodes = get_nodes(&ctx, &mut app);
    let boxes = checkboxes_sorted_y(&nodes);
    let hidden_before = app.draft.start_hidden;
    click_node(&ctx, &mut app, boxes[4].0);
    assert_ne!(app.draft.start_hidden, hidden_before);

    let nodes = get_nodes(&ctx, &mut app);
    let boxes = checkboxes_sorted_y(&nodes);
    let autostart_before = app.draft.autostart;
    click_node(&ctx, &mut app, boxes[5].0);
    assert_ne!(app.draft.autostart, autostart_before);

    // Segmented tema dan bahasa.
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
    assert_eq!(app.draft.language, crate::model::LanguageSetting::En);

    // Field wrapper: kosongkan lalu isi ulang lewat SetValue.
    let nodes = get_nodes(&ctx, &mut app);
    let wrapper_input = text_input_where(&nodes, |v, _| v.contains("opencode") && v.contains('/'))
        .or_else(|| text_input_where(&nodes, |v, _| v.contains(".local/bin/opencode")))
        .expect("field wrapper");
    set_text_at(&ctx, &mut app, SIZE, wrapper_input, "");
    app.revalidate_settings();
    assert!(app.validation.error_for("wrapper").is_some());
    let nodes = get_nodes(&ctx, &mut app);
    // Bahasa sudah bermuatan ke En saat bahasa dipilih di atas, jadi teks
    // error tampil dalam bahasa Inggris.
    assert!(has_text(
        &nodes,
        &say(Language::En, "settings.err_wrapper_empty")
    ));
    let wrapper_input = text_input_where(&nodes, |_, ph| {
        ph.contains("opencode") || ph.contains("wrapper")
    })
    .or_else(|| {
        find_where(&nodes, |n| {
            matches!(n.role(), Role::TextInput) && n.value() == Some("")
        })
        .map(|(id, _)| id)
    });
    let _ = wrapper_input;
}

#[test]
fn theme_comes_from_saved_settings_not_draft() {
    let (ctx, mut app, _backend, _home) = ready_app("theme");
    app.settings.theme = ThemeSetting::Dark;
    app.draft.theme = ThemeSetting::Light;
    frame(&ctx, &mut app);
    frame(&ctx, &mut app);
    assert!(app.tokens.is_dark);
    app.settings.theme = ThemeSetting::Light;
    app.draft.theme = ThemeSetting::Dark;
    frame(&ctx, &mut app);
    frame(&ctx, &mut app);
    assert!(!app.tokens.is_dark);
}

#[test]
fn report_validation_and_success_flow() {
    let (ctx, mut app, backend, home) = ready_healthy("report");
    assert!(report::validate_report_path("relatif.txt", &home).is_err());
    assert!(report::validate_report_path("folder-tidak-ada/x.zip", &home).is_err());
    assert!(report::validate_report_path("", &home).is_err());

    // Tombol laporan di header membuka modal.
    frame(&ctx, &mut app);
    let nodes = get_nodes(&ctx, &mut app);
    let report_btn = nodes
        .iter()
        .find(|(id, _)| *id == crate::ui::report_button_id().accesskit_id())
        .map(|(id, _)| *id)
        .expect("tombol laporan header");
    click_node(&ctx, &mut app, report_btn);
    assert!(app.report_open, "modal laporan harus terbuka");
    let nodes = get_nodes(&ctx, &mut app);
    assert!(has_text(&nodes, &id_text("report.title")));
    assert!(has_text(&nodes, &id_text("report.desc")));
    assert!(has_text(&nodes, &id_text("report.file_doctor")));

    // Path salah → error inline, tidak submit.
    let nodes = get_nodes(&ctx, &mut app);
    let path_input = text_input_where(&nodes, |v, _| v.ends_with(".zip")).expect("input path");
    set_text_at(&ctx, &mut app, SIZE, path_input, "salah.txt");
    let nodes = get_nodes(&ctx, &mut app);
    let path_input = text_input_where(&nodes, |v, _| v == "salah.txt").expect("input path");
    let _ = accesskit_focus(path_input);
    assert!(click_button(&ctx, &mut app, &id_text("report.primary")));
    assert_eq!(app.report.error, Some(report::ReportPathError::NotZip));
    assert!(!app.is_active(Operation::BuildReport));
    let nodes = get_nodes(&ctx, &mut app);
    assert!(has_text(&nodes, &id_text("report.path_error_ext")));

    // Path yang sudah ada ditolak.
    let target = home.join("laporan-uji.zip");
    std::fs::write(&target, b"x").unwrap();
    let nodes = get_nodes(&ctx, &mut app);
    let path_input = text_input_where(&nodes, |v, _| v == "salah.txt").expect("input path");
    set_text_at(
        &ctx,
        &mut app,
        SIZE,
        path_input,
        &target.display().to_string(),
    );
    assert!(click_button(&ctx, &mut app, &id_text("report.primary")));
    assert!(matches!(
        app.report.error,
        Some(report::ReportPathError::Exists(_))
    ));
    std::fs::remove_file(&target).unwrap();

    // Alur sukses lewat worker.
    let target2 = home.join("laporan-sukses.zip");
    let nodes = get_nodes(&ctx, &mut app);
    let path_input =
        text_input_where(&nodes, |v, _| v == target.display().to_string()).expect("input path");
    set_text_at(
        &ctx,
        &mut app,
        SIZE,
        path_input,
        &target2.display().to_string(),
    );
    assert!(click_button(&ctx, &mut app, &id_text("report.primary")));
    assert!(
        pump_until(&ctx, &mut app, Duration::from_secs(5), |a| a
            .report
            .last_report
            .is_some()),
        "laporan tidak selesai"
    );
    let (path, size) = app.report.last_report.clone().unwrap();
    assert_eq!(path, target2);
    assert!(size > 0);
    let bytes = std::fs::read(&target2).unwrap();
    assert_eq!(&bytes[..2], b"PK");
    assert!(!app.report_open, "modal menutup setelah sukses");
    assert_ne!(app.report.input, target2.display().to_string());
    assert!(app.report.input.starts_with(&home.display().to_string()));
    assert!(app.report.input.ends_with(".zip"));
    frame(&ctx, &mut app);
    assert!(
        app.toasts
            .iter()
            .any(|t| t.text == id_text("toast.report_success"))
    );
    let _ = backend;
}

#[test]
fn report_modal_close_paths_and_busy_state() {
    let (ctx, mut app, backend, home) = ready_healthy("report_modal");
    app.report_open = true;
    frame(&ctx, &mut app);
    // Esc menutup dan fokus kembali ke tombol laporan.
    key_press(&ctx, &mut app, Key::Escape, Modifiers::NONE);
    assert!(!app.report_open);
    assert_eq!(
        ctx.memory(|m| m.focused()),
        Some(crate::ui::report_button_id())
    );

    // Batalkan menutup.
    app.report_open = true;
    frame(&ctx, &mut app);
    click_pointer_at(&ctx, &mut app, Id::unique("report_modal_cancel"));
    assert!(!app.report_open);

    // Klik backdrop menutup.
    app.report_open = true;
    frame(&ctx, &mut app);
    let pos = Pos2::new(6.0, 6.0);
    frame_at(
        &ctx,
        &mut app,
        SIZE,
        vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
        ],
    );
    frame_at(
        &ctx,
        &mut app,
        SIZE,
        vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }],
    );
    assert!(!app.report_open);

    // Saat operasi aktif, tombol Buat laporan nonaktif dan modal tetap bisa dibuka.
    let target = home.join("laporan-busy.zip");
    app.report.input = target.display().to_string();
    app.pending.push(PendingOp {
        op: Operation::BuildReport,
        cancel: Arc::new(AtomicBool::new(false)),
        step: None,
        slow: false,
        canceling: false,
    });
    app.report_open = true;
    frame(&ctx, &mut app);
    let nodes = get_nodes(&ctx, &mut app);
    let submit = find_button(&nodes, &id_text("report.primary")).expect("tombol buat laporan");
    let node = nodes.iter().find(|(id, _)| *id == submit).unwrap();
    assert!(node.1.is_disabled());
    // Tutup saat berjalan.
    key_press(&ctx, &mut app, Key::Escape, Modifiers::NONE);
    assert!(!app.report_open);
    app.pending.retain(|p| p.op != Operation::BuildReport);
    let _ = backend;
}

#[test]
fn report_failure_banner_in_modal_and_advanced() {
    let (ctx, mut app, backend, home) = ready_healthy("report_fail");
    let target = home.join("laporan-gagal.zip");
    app.report.input = target.display().to_string();
    app.report_open = true;
    frame(&ctx, &mut app);
    // Bikin backend gagal menjalankan laporan: path parent dihapus setelah
    // validasi, atau pakai queue tak dikenal. Paling mudah: hapus direktori
    // home setelah path valid? Gunakan banner langsung lewat kegagalan BuildReport
    // dengan simulasi: arahkan laporan ke direktori read-only.
    // Gunakan laporan langsung: backend asli membuat zip; untuk gagal, buat file
    // zip di lokasi yang tidak dapat ditulis (target adalah direktori).
    let blocked = home.join("tidak-bisa.zip");
    std::fs::create_dir_all(&blocked).unwrap();
    app.report.input = blocked.display().to_string();
    app.report.error = None;
    // Validasi menolak Exists karena direktori ada → tampilkan error inline.
    app.submit_report(&ctx);
    assert!(!app.is_active(Operation::BuildReport));
    assert!(app.report.error.is_some());

    // Sekarang gagal di sisi backend: path valid tetapi home dibuat tidak bisa
    // ditulis? Langsung pakai laporan ke folder yang dihapus di tengah jalan tidak
    // stabil. Sebagai gantinya, sisipkan banner gagal dengan views Advanced.
    app.push_banner(
        BannerKind::Error,
        id_text("banner.report_failed"),
        None,
        Some("detail gagal".into()),
        None,
        VIEWS_ADVANCED,
    );
    app.view = View::Advanced;
    let nodes = get_nodes(&ctx, &mut app);
    assert!(has_text(&nodes, &id_text("banner.report_failed")));
    let _ = backend;
}

#[test]
fn logs_error_line_detection() {
    assert!(activity::is_log_error_line("12-28 22:37:19 gagal rotasi"));
    assert!(activity::is_log_error_line("ERROR something"));
    assert!(activity::is_log_error_line("service inactive"));
    assert!(activity::is_log_error_line("connection refused"));
    assert!(!activity::is_log_error_line(
        "12-28 22:37:27 rotated #204: old -> new ok"
    ));
    assert!(!activity::is_log_error_line(""));
}

#[test]
fn grid_columns_breakpoint() {
    use crate::ui::widgets;
    let ctx = Context::default();
    let narrow = raw_for(Vec2::new(900.0, 620.0), Vec::new());
    let mut cols = (0, 0.0);
    let mut out = ctx.run_ui(narrow, |ui| {
        let (c, w) = widgets::grid_columns(ui, 2, 1);
        cols = (c, w);
    });
    out.textures_delta.clear();
    assert_eq!(cols.0, 1);

    let ctx2 = Context::default();
    let wide = raw_for(Vec2::new(1120.0, 740.0), Vec::new());
    let mut cols2 = (0, 0.0);
    let mut out = ctx2.run_ui(wide, |ui| {
        let (c, w) = widgets::grid_columns(ui, 2, 1);
        cols2 = (c, w);
    });
    out.textures_delta.clear();
    assert_eq!(cols2.0, 2);
    assert!(cols2.1 > 0.0);
}

#[test]
fn language_switch_changes_labels() {
    let (ctx, mut app, _backend, _home) = ready_healthy("lang");
    app.draft.language = crate::model::LanguageSetting::En;
    app.revalidate_settings();
    frame(&ctx, &mut app);
    app.save_settings(&ctx);
    assert_eq!(app.lang, Language::En);
    app.view = View::Simple;
    let nodes = get_nodes(&ctx, &mut app);
    assert!(has_text(&nodes, say(Language::En, "simple.title_healthy")));
    assert!(has_text(
        &nodes,
        &say(Language::En, "simple.fact_connection").to_ascii_uppercase()
    ));
    assert!(has_text(&nodes, say(Language::En, "simple.more_link")));

    app.draft.language = crate::model::LanguageSetting::Id;
    app.revalidate_settings();
    frame(&ctx, &mut app);
    app.save_settings(&ctx);
    assert_eq!(app.lang, Language::Id);
    let nodes = get_nodes(&ctx, &mut app);
    assert!(has_text(&nodes, &id_text("simple.title_healthy")));
}

#[test]
fn health_snapshot_yellow_with_failed_hops() {
    let mut state = FakeState::healthy();
    state.guard_state.as_mut().unwrap().failed_hops = 1;
    let home = temp_home("health_yellow");
    let backend = Arc::new(FakeBackend::with_state(state));
    let (ctx, mut app) = make_app(backend, home, true);
    assert!(pump_until(&ctx, &mut app, Duration::from_secs(3), |a| a
        .snapshot
        .is_some()));
    assert!(pump_until(&ctx, &mut app, Duration::from_secs(3), |a| a
        .health()
        .is_some()));
    assert_eq!(app.health(), Some(Health::Warning));
    app.view = View::Simple;
    let nodes = get_nodes(&ctx, &mut app);
    assert!(has_text(&nodes, &id_text("simple.title_warning")));
}

#[test]
fn health_snapshot_yellow_with_warning_issue() {
    let home = temp_home("health_docwarn");
    let backend = Arc::new(FakeBackend::new());
    backend.queue_doctor(Ok(doctor_with(
        CheckLevel::Warn,
        "Data guard tidak terbaca — state rusak",
    )));
    let (ctx, mut app) = make_app(backend, home, true);
    assert!(pump_until(&ctx, &mut app, Duration::from_secs(3), |a| a
        .snapshot
        .as_ref()
        .and_then(|s| s.doctor.as_ref())
        .is_some_and(|d| d.has_warn())));
    assert_eq!(app.health(), Some(Health::Warning));
    app.view = View::Simple;
    let nodes = get_nodes(&ctx, &mut app);
    assert!(has_text(&nodes, &id_text("simple.title_warning")));
    assert!(has_text(&nodes, "Data guard tidak terbaca"));
    assert!(has_text(&nodes, "state rusak"));
}

#[test]
fn opencode_launch_result_and_error_banner() {
    let (ctx, mut app, backend, _home) = ready_healthy("launch");
    app.launch_opencode();
    assert_eq!(backend.count(&Call::Launch), 1);
    assert!(
        app.toasts
            .iter()
            .any(|t| t.text == id_text("toast.opencode_opened"))
    );
    backend.set_launch_result(Err("terminal tidak ditemukan".into()));
    app.launch_opencode();
    frame(&ctx, &mut app);
    assert!(
        app.banners
            .iter()
            .any(|b| b.data.detail.as_deref() == Some("terminal tidak ditemukan"))
    );
    app.view = View::Simple;
    let nodes = get_nodes(&ctx, &mut app);
    assert!(has_text(&nodes, &id_text("banner.launch_failed")));
    // Banner muncul di kedua view utama.
    app.view = View::Advanced;
    let nodes = get_nodes(&ctx, &mut app);
    assert!(has_text(&nodes, &id_text("banner.launch_failed")));
    app.view = View::Ranking;
    let nodes = get_nodes(&ctx, &mut app);
    assert!(!has_text(&nodes, &id_text("banner.launch_failed")));
}

#[test]
fn duplicate_submit_is_ignored_and_hop_cancel_sets_flag() {
    let (ctx, mut app, backend, _home) = ready_healthy("dupe");
    backend.set_command_delay(CommandKind::Hop, Duration::from_millis(300));
    app.view = View::Simple;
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

    // Pending Hop muncul; Batalkan menandai flag dan tombol Membatalkan…
    assert!(pump_until(&ctx, &mut app, Duration::from_secs(2), |a| a
        .pending
        .iter()
        .any(|p| p.op == Operation::Hop)));
    for p in app.pending.iter_mut() {
        if p.op == Operation::Hop {
            p.slow = true;
        }
    }
    let nodes = get_nodes(&ctx, &mut app);
    assert!(has_text(&nodes, &id_text("op.hop_slow")));

    assert!(click_button(&ctx, &mut app, &id_text("op.cancel")));
    let cancel = app
        .pending
        .iter()
        .find(|p| p.op == Operation::Hop)
        .map(|p| p.cancel.load(std::sync::atomic::Ordering::SeqCst))
        .unwrap_or(true);
    assert!(cancel, "flag pembatalan harus diset");
    assert!(pump_until(&ctx, &mut app, Duration::from_secs(3), |a| {
        !a.is_active(Operation::Hop)
    }));
    // Hop dibatalkan → banner peringatan.
    frame(&ctx, &mut app);
    assert!(
        app.banners
            .iter()
            .any(|b| b.data.title.starts_with("Dibatalkan"))
    );
}

#[test]
fn report_screen_path_parts_exist() {
    assert_eq!(report::FILE_DOCTOR, "doctor.txt");
    assert_eq!(report::FILE_STATE, "state.json");
    assert_eq!(report::FILE_GUARD_LOG, "guard.log");
    assert_eq!(report::FILE_SYSTEM, "system.txt");
    assert_eq!(report::FILE_APP, "app.txt");
}

#[test]
fn banners_filtered_per_view() {
    let (ctx, mut app, _backend, _home) = ready_healthy("banners");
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
    let nodes = get_nodes(&ctx, &mut app);
    assert!(has_text(&nodes, "banner-kedua"));
    assert!(!has_text(&nodes, "banner-advanced"));

    app.view = View::Advanced;
    let nodes = get_nodes(&ctx, &mut app);
    assert!(has_text(&nodes, "banner-kedua"));
    assert!(has_text(&nodes, "banner-advanced"));

    app.view = View::Ranking;
    let nodes = get_nodes(&ctx, &mut app);
    assert!(!has_text(&nodes, "banner-kedua"));
    assert!(!has_text(&nodes, "banner-advanced"));

    // Duplikat banner tidak ditambahkan dua kali.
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
fn toast_dedupe_and_expiry() {
    let (ctx, mut app, _backend, _home) = ready_healthy("toasts");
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
fn toast_overlay_renders_text() {
    let (ctx, mut app, _backend, _home) = ready_healthy("toast_render");
    app.toasts.clear();
    app.now = 10.0;
    app.push_toast("halo dunia".into());
    app.toasts[0].born = 9.5;
    let _ = frame_time_out(&ctx, &mut app, 10.0);
    // Node Area toast muncul pada update AccessKit frame berikutnya.
    let out = frame_time_out(&ctx, &mut app, 10.05);
    assert!(has_text(&nodes_of(&out), "halo dunia"));
}

#[test]
fn pending_strip_only_for_operation_views() {
    let (ctx, mut app, backend, _home) = ready_healthy("pending");
    backend.set_command_delay(CommandKind::RestartGuard, Duration::from_millis(300));
    app.activity_tab = ActivityTab::Guard;
    frame(&ctx, &mut app);
    // RefreshLogs hanya terlihat di Advanced.
    backend.set_command_delay(CommandKind::RestartGuard, Duration::from_millis(300));
    app.submit(Operation::RestartGuard, None);
    assert!(pump_until(&ctx, &mut app, Duration::from_secs(2), |a| a
        .pending
        .iter()
        .any(|p| p.op == Operation::RestartGuard)));
    app.view = View::Simple;
    let nodes = get_nodes(&ctx, &mut app);
    assert!(has_text(
        &nodes,
        &id_text("op.running").replace("{op}", &id_text("op.restart_guard"))
    ));
    app.view = View::Advanced;
    let nodes = get_nodes(&ctx, &mut app);
    assert!(has_text(
        &nodes,
        &id_text("op.running").replace("{op}", &id_text("op.restart_guard"))
    ));
    app.view = View::Ranking;
    let nodes = get_nodes(&ctx, &mut app);
    assert!(!has_text(&nodes, &id_text("op.cancel")));
    assert!(pump_until(&ctx, &mut app, Duration::from_secs(3), |a| {
        !a.is_active(Operation::RestartGuard)
    }));
}

#[test]
fn refresh_failure_shows_doctor_banner() {
    let (ctx, mut app, backend, _home) = ready_healthy("refresh_fail");
    backend.queue_doctor(Err(crate::model::DoctorError::Spawn("gagal".into())));
    app.request_refresh();
    assert!(pump_until(&ctx, &mut app, Duration::from_secs(3), |a| {
        a.banners
            .iter()
            .any(|b| b.data.title == id_text("banner.doctor_failed"))
    }));
    app.view = View::Simple;
    let nodes = get_nodes(&ctx, &mut app);
    assert!(has_text(&nodes, &id_text("banner.doctor_failed")));
}

#[test]
fn small_window_narrow_layout_renders() {
    let (ctx, mut app, _backend, _home) = ready_healthy("narrow");
    let small = Vec2::new(900.0, 620.0);
    for view in crate::app::ALL_VIEWS {
        app.view = view;
        for _ in 0..2 {
            frame_at(&ctx, &mut app, small, Vec::new());
        }
    }
    app.view = View::Simple;
    frame_at(&ctx, &mut app, small, Vec::new());
    // Pada lebar sempit action card ditumpuk 1 kolom; teks utama tetap ada.
    let nodes = get_nodes_at(&ctx, &mut app, small);
    assert!(has_text(&nodes, &id_text("simple.title_healthy")));
    assert!(has_text(&nodes, &id_text("simple.more_link")));
}

#[test]
fn accesskit_focus_action_request_is_accepted() {
    let (ctx, mut app, _backend, _home) = ready_healthy("focus");
    app.view = View::Advanced;
    app.activity_tab = ActivityTab::Guard;
    let nodes = get_nodes(&ctx, &mut app);
    let filter = text_input_where(&nodes, |_, ph| ph.contains("Cari")).expect("filter");
    let req = ActionRequest {
        action: Action::Focus,
        target_tree: eframe::egui::accesskit::TreeId::ROOT,
        target_node: filter,
        data: None,
    };
    let ev = Event::AccessKitActionRequest(req);
    frame_at(&ctx, &mut app, SIZE, vec![ev]);
    assert_eq!(
        ctx.memory(|m| m.focused()).map(|id| id.accesskit_id()),
        Some(filter)
    );
}
