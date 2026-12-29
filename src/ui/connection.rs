//! Kartu Jenis koneksi: WARP, Tor, dan proxy kustom.

use crate::app::{ControlCenterApp, StopKind, op_label};
use crate::egress::ProxyKind;
use crate::i18n::{t as say, tr};
use crate::model::{
    ConnectionMode, EgressMode, Language, Operation, Snapshot, TorStatus, WarpStatus,
};
use crate::ui::theme::{self, BUTTON_RADIUS, CARD_GAP, Tokens};
use crate::ui::widgets::{self, BadgeKind, Button, Icon, SegTab};
use egui::{Color32, Frame, Label, Layout, Margin, RichText, Stroke, Ui, Vec2};

enum Action {
    SwitchMode(EgressMode),
    TorNewIp,
    StartTor,
    StopTor,
    SaveCustom,
    ImportCustom,
    NextCustom,
}

pub fn show(ui: &mut Ui, app: &mut ControlCenterApp, t: &Tokens, snap: &Snapshot) {
    let lang = app.lang;
    let mut action: Option<Action> = None;

    widgets::card_frame(t).show(ui, |ui| {
        ui.set_width(ui.available_width());

        // Judul, badge mode aktif, dan deskripsi satu kalimat.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            crate::ui::card_title(ui, t, say(lang, "conn.mode_title"));
            widgets::badge(
                ui,
                t,
                BadgeKind::Accent,
                say(lang, "conn.current_badge"),
                None,
            );
        });
        ui.add_space(6.0);
        widgets::label_secondary(ui, t, mode_desc(lang, snap.egress.mode));
        ui.add_space(14.0);

        // Tiga tab mode: Cloudflare WARP, Tor, Proxy kustom.
        let tabs = [
            SegTab {
                label: say(lang, "conn.tab_warp"),
                icon: Some(Icon::Zap),
            },
            SegTab {
                label: say(lang, "conn.tab_tor"),
                icon: Some(Icon::Layers),
            },
            SegTab {
                label: say(lang, "conn.tab_custom"),
                icon: Some(Icon::Globe),
            },
        ];
        let mut sel = match snap.egress.mode {
            EgressMode::Warp => 0usize,
            EgressMode::Tor => 1,
            EgressMode::Custom => 2,
        };
        let current = snap.egress.mode;
        if widgets::segmented_tabs(ui, t, "conn_mode_tabs", &tabs, &mut sel, true, true) {
            let mode = match sel {
                0 => EgressMode::Warp,
                1 => EgressMode::Tor,
                _ => EgressMode::Custom,
            };
            if mode != current {
                action = Some(Action::SwitchMode(mode));
            }
        }
        ui.add_space(16.0);

        let panel_action = match snap.egress.mode {
            EgressMode::Warp => {
                warp_panel(ui, app, t, lang, snap);
                None
            }
            EgressMode::Tor => tor_panel(ui, app, t, lang, snap),
            EgressMode::Custom => custom_panel(ui, app, t, lang, snap),
        };
        if panel_action.is_some() {
            action = panel_action;
        }

        ui.add_space(18.0);
        ui.separator();
        ui.add_space(14.0);
        facts_row(ui, app, t, lang, snap);
    });

    let ctx = ui.ctx().clone();
    match action {
        Some(Action::SwitchMode(mode)) => app.set_egress_mode(mode, &ctx),
        Some(Action::TorNewIp) => app.request_tor_new_ip(&ctx),
        Some(Action::StartTor) => app.submit(Operation::StartTor, None),
        Some(Action::StopTor) => app.request_stop_service(StopKind::Tor),
        Some(Action::SaveCustom) => {
            let kind = app.custom_type;
            let input = app.custom_input.clone();
            app.save_custom_proxy(kind, &input, &ctx);
        }
        Some(Action::ImportCustom) => {
            let path = app.custom_import_path.clone();
            app.import_custom_proxy(&path, &ctx);
        }
        Some(Action::NextCustom) => app.next_custom_proxy(&ctx),
        None => {}
    }
}

fn mode_desc(lang: Language, mode: EgressMode) -> &'static str {
    match mode {
        EgressMode::Warp => say(lang, "conn.desc_warp"),
        EgressMode::Tor => say(lang, "conn.desc_tor"),
        EgressMode::Custom => say(lang, "conn.desc_custom"),
    }
}

fn warp_label(lang: Language, status: WarpStatus) -> &'static str {
    match status {
        WarpStatus::Connected => say(lang, "conn.warp_connected"),
        WarpStatus::Disconnected => say(lang, "conn.warp_disconnected"),
        WarpStatus::Unknown => say(lang, "conn.warp_unknown"),
    }
}

fn copy_ip_button(ui: &mut Ui, app: &mut ControlCenterApp, t: &Tokens, lang: Language, ip: &str) {
    let tip = say(lang, "conn.copy_ip");
    if widgets::icon_button(ui, t, Icon::Copy, tip, true, None).clicked() {
        let ctx = ui.ctx().clone();
        app.copy_text(&ctx, ip);
    }
}

fn ip_fact_value(
    ui: &mut Ui,
    app: &mut ControlCenterApp,
    t: &Tokens,
    lang: Language,
    ip: Option<&str>,
) {
    match ip {
        Some(ip) => {
            copy_ip_button(ui, app, t, lang, ip);
            widgets::value_mono(ui, t, ip, 13.0);
        }
        None => {
            ui.add(
                Label::new(
                    RichText::new("—")
                        .font(theme::font_mono(13.0))
                        .color(t.text_muted),
                )
                .wrap(),
            );
        }
    }
}

fn warp_panel(
    ui: &mut Ui,
    app: &mut ControlCenterApp,
    t: &Tokens,
    lang: Language,
    snap: &Snapshot,
) {
    let conn = &snap.connection;
    widgets::kv_row(ui, t, say(lang, "conn.mode_fact"), |ui| {
        ui.add(Label::new(
            RichText::new(say(lang, "conn.mode_warp"))
                .font(theme::font_medium(13.5))
                .color(t.text),
        ));
    });
    ui.add_space(8.0);
    widgets::kv_row(ui, t, say(lang, "conn.tunnel"), |ui| {
        let (icon, color) = match conn.warp_status {
            WarpStatus::Connected => (Icon::Wifi, t.success),
            WarpStatus::Disconnected => (Icon::WifiOff, t.danger),
            WarpStatus::Unknown => (Icon::WifiOff, t.text_muted),
        };
        widgets::icon(ui, icon, 15.0, color);
        ui.add(Label::new(
            RichText::new(warp_label(lang, conn.warp_status))
                .font(theme::font_medium(13.5))
                .color(t.text),
        ));
    });
    ui.add_space(8.0);
    widgets::kv_row(ui, t, say(lang, "conn.protocol"), |ui| {
        let proto = if conn.protocol.trim().is_empty() {
            say(lang, "common.unknown").to_string()
        } else {
            conn.protocol.clone()
        };
        widgets::value_mono(ui, t, &proto, 13.0);
    });
    ui.add_space(8.0);
    widgets::kv_row(ui, t, say(lang, "conn.egress_ip"), |ui| {
        ip_fact_value(ui, app, t, lang, conn.egress_ip.as_deref());
    });

    ui.add_space(16.0);
    Frame::new()
        .fill(t.surface_raised)
        .stroke(Stroke::new(1.0, t.border))
        .corner_radius(6)
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                widgets::icon(ui, Icon::Lock, 16.0, t.text_muted);
                ui.add(Label::new(
                    RichText::new(say(lang, "conn.change_mode_title"))
                        .font(theme::font_medium(14.0))
                        .color(t.text),
                ));
            });
            ui.add_space(4.0);
            widgets::label_secondary(ui, t, say(lang, "conn.change_mode_body"));
            ui.add_space(8.0);
            let other_mode = match conn.mode {
                ConnectionMode::Proxy { .. } => "warp",
                ConnectionMode::Tunnel => "proxy",
                ConnectionMode::Unknown => "warp",
            };
            let cmd = tr(lang, "conn.change_mode_cmd", &[("mode", other_mode)]);
            let copied = widgets::code_block_colored(
                ui,
                t,
                &cmd,
                t.surface_raised,
                t.surface,
                Some(say(lang, "common.copy")),
            );
            if copied {
                let ctx = ui.ctx().clone();
                app.copy_text(&ctx, &cmd);
            }
        });

    ui.add_space(10.0);
    let scope_key = match conn.mode {
        ConnectionMode::Proxy { .. } => "conn.scope_opencode",
        ConnectionMode::Tunnel | ConnectionMode::Unknown => "conn.scope_pc",
    };
    let scope = say(lang, scope_key);
    let note = tr(lang, "conn.scope_note", &[("scope", scope)]);
    widgets::label_muted(ui, t, &note);
}

fn status_dot(ui: &mut Ui, color: Color32) {
    let (_, rect) = ui.allocate_space(Vec2::new(10.0, 10.0));
    ui.painter().circle_filled(rect.center(), 4.0, color);
}

fn tor_panel(
    ui: &mut Ui,
    app: &ControlCenterApp,
    t: &Tokens,
    lang: Language,
    snap: &Snapshot,
) -> Option<Action> {
    let tor = &snap.egress.tor;
    let running = matches!(tor, TorStatus::Running { .. });
    let not_installed = matches!(tor, TorStatus::NotInstalled);
    let start_active = app.is_active(Operation::StartTor);
    let stop_active = app.is_active(Operation::StopTor);
    let (dot, text) = match tor {
        TorStatus::Running { .. } => (t.ok, say(lang, "conn.tor_running")),
        TorStatus::NotRunning => (t.dim, say(lang, "conn.tor_stopped")),
        TorStatus::NotInstalled => (t.warning, say(lang, "conn.tor_missing")),
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        status_dot(ui, dot);
        ui.add(
            Label::new(
                RichText::new(text)
                    .font(theme::font_medium(14.0))
                    .color(t.text),
            )
            .wrap(),
        );
    });
    if start_active && !running {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            widgets::spinner(ui, 14.0, t.amber);
            ui.add(Label::new(
                RichText::new(say(lang, "conn.tor_connecting"))
                    .font(theme::font(13.0))
                    .color(t.amber_text),
            ));
        });
    }

    ui.add_space(12.0);
    let new_tip = say(lang, "conn.tor_new_ip_tip_disabled");
    let start_reason = if running {
        say(lang, "conn.tor_start_running_tip").to_string()
    } else if not_installed {
        say(lang, "conn.tor_start_tip_disabled").to_string()
    } else {
        tr(
            lang,
            "op.running",
            &[("op", op_label(lang, Operation::StartTor))],
        )
    };
    let stop_reason = if !running {
        say(lang, "conn.tor_stop_stopped_tip").to_string()
    } else {
        tr(
            lang,
            "op.running",
            &[("op", op_label(lang, Operation::StopTor))],
        )
    };
    let mut action: Option<Action> = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
        if widgets::button(
            ui,
            t,
            Button::primary(say(lang, "conn.tor_new_ip"))
                .icon(Icon::Shuffle)
                .enabled(running, Some(new_tip))
                .id(ui.make_persistent_id("conn_tor_new_ip")),
        )
        .clicked()
        {
            action = Some(Action::TorNewIp);
        }
        if widgets::button(
            ui,
            t,
            Button::secondary(say(lang, "op.start_tor"))
                .icon(Icon::Power)
                .enabled(
                    !running && !not_installed && !start_active,
                    Some(&start_reason),
                )
                .loading(start_active)
                .id(ui.make_persistent_id("conn_tor_start")),
        )
        .clicked()
        {
            action = Some(Action::StartTor);
        }
        if widgets::button(
            ui,
            t,
            Button::secondary(say(lang, "op.stop_tor"))
                .icon(Icon::Stop)
                .enabled(running && !stop_active, Some(&stop_reason))
                .loading(stop_active)
                .id(ui.make_persistent_id("conn_tor_stop")),
        )
        .clicked()
        {
            action = Some(Action::StopTor);
        }
    });
    ui.add_space(12.0);
    widgets::label_muted(ui, t, say(lang, "conn.tor_note"));
    action
}

fn custom_panel(
    ui: &mut Ui,
    app: &mut ControlCenterApp,
    t: &Tokens,
    lang: Language,
    snap: &Snapshot,
) -> Option<Action> {
    let mut action: Option<Action> = None;

    // Tipe proxy: SOCKS5 / HTTP.
    widgets::field_label(ui, t, say(lang, "conn.custom_type"));
    ui.add_space(6.0);
    let mut sel = match app.custom_type {
        ProxyKind::Socks5 => 0usize,
        ProxyKind::Http => 1,
    };
    let type_opts = [say(lang, "conn.type_socks5"), say(lang, "conn.type_http")];
    if widgets::segmented(ui, t, "conn_custom_type", &type_opts, &mut sel, true, false) {
        app.custom_type = if sel == 0 {
            ProxyKind::Socks5
        } else {
            ProxyKind::Http
        };
    }
    ui.add_space(12.0);

    // Area teks multi-baris untuk daftar proxy.
    widgets::field_label(ui, t, say(lang, "conn.custom_list_label"));
    ui.add_space(6.0);
    let has_error = app.custom_error.is_some();
    let border = if has_error {
        t.danger
    } else {
        t.control_border
    };
    let frame = Frame::new()
        .fill(t.surface)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(BUTTON_RADIUS)
        .inner_margin(Margin::symmetric(12, 9));
    ui.add(
        egui::TextEdit::multiline(&mut app.custom_input)
            .id(ui.make_persistent_id("custom_proxy_input"))
            .frame(frame)
            .font(theme::font_mono(13.0))
            .text_color(t.text)
            .hint_text(
                RichText::new(say(lang, "conn.custom_placeholder"))
                    .font(theme::font_mono(12.5))
                    .color(t.text_muted),
            )
            .desired_width(f32::INFINITY)
            .desired_rows(4)
            .min_size(Vec2::new(ui.available_width(), 120.0)),
    );
    if let Some(err) = app.custom_error.clone() {
        ui.add_space(4.0);
        widgets::field_error(ui, t, &err);
    }
    ui.add_space(10.0);

    // Baris tombol: Pakai daftar ini, Impor daftar (.txt), Proxy berikutnya.
    let custom = &snap.egress.custom;
    let next_enabled = snap.egress.mode == EgressMode::Custom && custom.count > 1;
    let next_tip = say(lang, "conn.custom_next_disabled");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
        if widgets::button(
            ui,
            t,
            Button::primary(say(lang, "conn.custom_apply"))
                .icon(Icon::Check)
                .id(ui.make_persistent_id("conn_custom_apply")),
        )
        .clicked()
        {
            action = Some(Action::SaveCustom);
        }
        if widgets::button(
            ui,
            t,
            Button::secondary(say(lang, "conn.custom_import"))
                .icon(Icon::Folder)
                .id(ui.make_persistent_id("conn_custom_import_toggle")),
        )
        .clicked()
        {
            app.custom_import_open = !app.custom_import_open;
        }
        if widgets::button(
            ui,
            t,
            Button::secondary(say(lang, "conn.custom_next"))
                .icon(Icon::Arrow)
                .enabled(next_enabled, Some(next_tip))
                .id(ui.make_persistent_id("conn_custom_next")),
        )
        .clicked()
        {
            action = Some(Action::NextCustom);
        }
    });

    if app.custom_import_open {
        ui.add_space(10.0);
        Frame::new()
            .fill(t.surface_raised)
            .stroke(Stroke::new(1.0, t.border))
            .corner_radius(6)
            .inner_margin(Margin::symmetric(12, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                widgets::field_label(ui, t, say(lang, "conn.custom_import_path_label"));
                ui.add_space(6.0);
                widgets::text_field(
                    ui,
                    t,
                    "custom_import_path",
                    &mut app.custom_import_path,
                    "~/Downloads/proxies.txt",
                    false,
                    true,
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                    if widgets::button(
                        ui,
                        t,
                        Button::primary(say(lang, "conn.custom_import_confirm"))
                            .icon(Icon::Check)
                            .id(ui.make_persistent_id("conn_custom_import_confirm")),
                    )
                    .clicked()
                    {
                        action = Some(Action::ImportCustom);
                    }
                    if widgets::button(
                        ui,
                        t,
                        Button::secondary(say(lang, "conn.custom_import_cancel"))
                            .id(ui.make_persistent_id("conn_custom_import_cancel")),
                    )
                    .clicked()
                    {
                        app.custom_import_open = false;
                    }
                });
            });
    }

    ui.add_space(10.0);
    let status = if custom.count == 0 {
        say(lang, "conn.custom_status_empty").to_string()
    } else if let Some(label) = &custom.label {
        let count = custom.count.to_string();
        let index = (custom.index + 1).min(custom.count).to_string();
        tr(
            lang,
            "conn.custom_status",
            &[("count", &count), ("proxy", label), ("index", &index)],
        )
    } else {
        let count = custom.count.to_string();
        tr(lang, "conn.custom_status_count", &[("count", &count)])
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        widgets::icon(ui, Icon::Info, 14.0, t.text_muted);
        widgets::label_muted(ui, t, &status);
    });
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (_, rect) = ui.allocate_space(Vec2::new(14.0, 14.0));
        widgets::paint_icon(ui.painter(), rect, Icon::Lock, t.text_muted, 2.0);
        widgets::label_muted(ui, t, say(lang, "conn.custom_note"));
    });

    ui.add_space(2.0);
    action
}

fn fact_cell(
    ui: &mut Ui,
    app: &mut ControlCenterApp,
    t: &Tokens,
    lang: Language,
    label: &str,
    value: &str,
    mono: bool,
    copy: Option<&str>,
) {
    ui.add(
        Label::new(
            RichText::new(label.to_ascii_uppercase())
                .font(theme::font_medium(10.5))
                .color(t.text_muted),
        )
        .wrap(),
    );
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        if let Some(text) = copy {
            copy_ip_button(ui, app, t, lang, text);
        }
        let font = if mono {
            theme::font_mono(13.0)
        } else {
            theme::font_medium(13.5)
        };
        ui.add(Label::new(RichText::new(value).font(font).color(t.text)).wrap());
    });
}

fn facts_row(ui: &mut Ui, app: &mut ControlCenterApp, t: &Tokens, lang: Language, snap: &Snapshot) {
    let mode = snap.egress.mode;
    let mode_text = match mode {
        EgressMode::Warp => say(lang, "conn.mode_warp"),
        EgressMode::Tor => say(lang, "conn.mode_tor"),
        EgressMode::Custom => say(lang, "conn.mode_custom"),
    };
    let egress_ip = match mode {
        EgressMode::Warp => snap.connection.egress_ip.clone(),
        EgressMode::Tor | EgressMode::Custom => snap.egress.egress_ip.clone(),
    };
    let ip_text = egress_ip.clone().unwrap_or_else(|| "—".to_string());
    let rotations = match mode {
        EgressMode::Warp => snap
            .guard_state
            .as_ref()
            .map(|g| g.hops.to_string())
            .unwrap_or_else(|_| "—".to_string()),
        EgressMode::Tor | EgressMode::Custom => app.state.egress_hops.to_string(),
    };

    let (cols, col_w) = widgets::grid_columns(ui, 4, 2);
    let cells = [
        (
            say(lang, "conn.fact_mode"),
            mode_text.to_string(),
            false,
            None::<String>,
        ),
        (
            say(lang, "conn.fact_path"),
            "127.0.0.1:41987".to_string(),
            true,
            None,
        ),
        (say(lang, "conn.fact_egress"), ip_text, true, egress_ip),
        (say(lang, "conn.fact_rotations"), rotations, true, None),
    ];
    for chunk in cells.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = CARD_GAP;
            for (label, value, mono, copy) in chunk {
                ui.allocate_ui_with_layout(
                    Vec2::new(col_w, 0.0),
                    Layout::top_down(egui::Align::LEFT),
                    |ui| {
                        ui.set_width(col_w);
                        fact_cell(ui, app, t, lang, label, value, *mono, copy.as_deref());
                    },
                );
            }
        });
        ui.add_space(10.0);
    }
    ui.add_space(-10.0);
}
