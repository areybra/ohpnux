//! Tampilan SIMPLE: status utama, pemakaian token, aksi besar, perlindungan.

use crate::app::{
    ControlCenterApp, ModalKind, StopKind, View, doctor_error_message, mode_label, op_label,
};
use crate::i18n::{t as say, tr};
use crate::model::{
    CheckLevel, EgressMode, Health, IssueSeverity, Language, Operation, ServiceState, Snapshot,
    TokenStats, health_issues,
};
use crate::ui::theme::{self, CARD_GAP, CARD_RADIUS, Tokens};
use crate::ui::widgets::{self, ActionCard, BadgeKind, Button, Icon};
use crate::util::format_short_time;
use egui::{
    Align, Color32, CornerRadius, Frame, Label, Layout, Margin, Pos2, Rect, RichText, Stroke, Ui,
    Vec2,
};

pub fn show(ui: &mut Ui, app: &mut ControlCenterApp, t: &Tokens, snap: &Snapshot) {
    let lang = app.lang;
    status_card(ui, app, t, lang, snap);
    if snap.tokens.available {
        ui.add_space(CARD_GAP);
        token_card(ui, t, lang, &snap.tokens);
    }
    ui.add_space(CARD_GAP);
    actions(ui, app, t, lang, snap);
    ui.add_space(CARD_GAP);
    protection_card(ui, app, t, snap);
    ui.add_space(CARD_GAP);
    more_link(ui, app, t, lang);
}

// ---------------------------------------------------------------------------
// Kartu dengan pita warna di sisi kiri
// ---------------------------------------------------------------------------

fn strip_card(ui: &mut Ui, t: &Tokens, strip: Color32, add: impl FnOnce(&mut Ui)) {
    let resp = Frame::new()
        .fill(theme::mix(t.surface_2, t.surface, 0.55))
        .stroke(Stroke::new(1.0, t.border))
        .corner_radius(CARD_RADIUS)
        .inner_margin(Margin {
            left: 26,
            right: 20,
            top: 20,
            bottom: 20,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
    let rect = resp.response.rect;
    let band = Rect::from_min_max(rect.min, Pos2::new(rect.min.x + 6.0, rect.max.y));
    ui.painter().rect_filled(
        band,
        CornerRadius {
            nw: CARD_RADIUS,
            sw: CARD_RADIUS,
            ne: 0,
            se: 0,
        },
        strip,
    );
}

// ---------------------------------------------------------------------------
// Kartu status
// ---------------------------------------------------------------------------

fn health_strip(t: &Tokens, health: Health) -> Color32 {
    match health {
        Health::Healthy => t.success,
        Health::Warning => t.warning,
        Health::Critical => t.danger,
    }
}

fn healthy_subtitle(lang: Language, snap: &Snapshot) -> String {
    match snap.egress.mode {
        EgressMode::Warp => say(lang, "simple.sub_healthy_warp").to_string(),
        EgressMode::Tor => say(lang, "simple.sub_healthy_tor").to_string(),
        EgressMode::Custom => {
            let label = snap
                .egress
                .custom
                .label
                .clone()
                .unwrap_or_else(|| say(lang, "conn.custom_none").to_string());
            tr(lang, "simple.sub_healthy_custom", &[("label", &label)])
        }
    }
}

fn status_card(
    ui: &mut Ui,
    app: &mut ControlCenterApp,
    t: &Tokens,
    lang: Language,
    snap: &Snapshot,
) {
    let loading = snap.fetched_at == 0;
    let health = snap.health();
    let strip = if loading {
        t.amber
    } else {
        health_strip(t, health)
    };
    let issues = if !loading && health != Health::Healthy {
        health_issues(snap, lang)
    } else {
        Vec::new()
    };
    let show_fix = !loading
        && snap.installed
        && snap.egress.mode == EgressMode::Warp
        && health != Health::Healthy;
    let title_key = if loading {
        "simple.title_loading"
    } else {
        match health {
            Health::Healthy => "simple.title_healthy",
            Health::Warning => "simple.title_warning",
            Health::Critical => "simple.title_critical",
        }
    };
    let subtitle = if loading {
        String::new()
    } else if health == Health::Healthy {
        healthy_subtitle(lang, snap)
    } else if let Some(first) = issues.first() {
        first.title.clone()
    } else {
        say(lang, "health.warning").to_string()
    };

    let repair_active = app.is_active(Operation::RepairAll);
    let repair_reason = tr(
        lang,
        "op.running",
        &[("op", op_label(lang, Operation::RepairAll))],
    );
    let mut fix_clicked = false;
    let mut toggle_detail = false;
    let mut copied: Option<String> = None;

    strip_card(ui, t, strip, |ui| {
        ui.horizontal_top(|ui| {
            widgets::stamp(ui, t, if loading { None } else { Some(health) });
            ui.add_space(14.0);
            let reserve = if show_fix { 156.0 } else { 0.0 };
            let text_w = (ui.available_width() - reserve).max(180.0);
            ui.allocate_ui_with_layout(
                Vec2::new(text_w, 0.0),
                Layout::top_down(Align::LEFT),
                |ui| {
                    ui.set_width(text_w);
                    widgets::section_label(ui, t, say(lang, "simple.kicker"));
                    ui.add_space(4.0);
                    ui.add(
                        Label::new(
                            RichText::new(say(lang, title_key))
                                .font(theme::font_semibold(28.0))
                                .color(t.text),
                        )
                        .wrap(),
                    );
                    if !subtitle.is_empty() {
                        ui.add_space(4.0);
                        ui.add(
                            Label::new(
                                RichText::new(&subtitle)
                                    .font(theme::font(14.0))
                                    .color(t.text_secondary),
                            )
                            .wrap(),
                        );
                    }
                },
            );
            if show_fix {
                ui.with_layout(Layout::top_down(Align::RIGHT), |ui| {
                    let resp = widgets::button(
                        ui,
                        t,
                        Button::primary(say(lang, "repair.action_all"))
                            .icon(Icon::Repair)
                            .enabled(!repair_active, Some(&repair_reason))
                            .loading(repair_active)
                            .id(ui.make_persistent_id("simple_fix_all")),
                    );
                    if resp.clicked() {
                        fix_clicked = true;
                    }
                });
            }
        });

        if snap.doctor_running {
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                widgets::spinner(ui, 16.0, t.amber);
                ui.add(
                    Label::new(
                        RichText::new(say(lang, "doctor.running"))
                            .font(theme::font_medium(13.0))
                            .color(t.text_secondary),
                    )
                    .wrap(),
                );
            });
            ui.add_space(8.0);
            progress_track(ui, t);
        }

        if !issues.is_empty() {
            ui.add_space(14.0);
            for issue in &issues {
                issue_row(ui, t, lang, issue);
                ui.add_space(6.0);
            }
        }

        // Toggle detail teknis.
        if snap.doctor.is_some() || snap.doctor_error.is_some() {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let label = if app.show_doctor_detail {
                        say(lang, "common.hide_detail")
                    } else {
                        say(lang, "common.detail")
                    };
                    if widgets::button(
                        ui,
                        t,
                        Button::ghost(label).id(ui.make_persistent_id("doctor_toggle_detail")),
                    )
                    .clicked()
                    {
                        toggle_detail = true;
                    }
                });
            });
        }
        if app.show_doctor_detail {
            ui.add_space(6.0);
            doctor_detail(ui, t, lang, snap, &mut copied);
        }

        ui.add_space(12.0);
        facts_grid(ui, app, t, lang, snap, &mut copied);
    });

    if fix_clicked {
        app.open_modal(ModalKind::RepairAll);
    }
    if toggle_detail {
        app.show_doctor_detail = !app.show_doctor_detail;
    }
    if let Some(text) = copied {
        let ctx = ui.ctx().clone();
        app.copy_text(&ctx, &text);
    }
}

fn progress_track(ui: &mut Ui, t: &Tokens) {
    let width = ui.available_width();
    let (_, rect) = ui.allocate_space(Vec2::new(width, 4.0));
    ui.painter()
        .rect_filled(rect, CornerRadius::same(2), t.surface_3);
    let time = ui.ctx().input(|i| i.time) as f32;
    let span = (rect.width() * 0.28).max(24.0);
    let travel = rect.width() + span;
    let x = (time * 0.55).fract() * travel - span;
    let x0 = (rect.left() + x).max(rect.left());
    let x1 = (rect.left() + x + span).min(rect.right());
    if x1 > x0 {
        let seg = Rect::from_min_max(Pos2::new(x0, rect.top()), Pos2::new(x1, rect.bottom()));
        ui.painter()
            .rect_filled(seg, CornerRadius::same(2), t.amber);
    }
}

fn issue_row(ui: &mut Ui, t: &Tokens, lang: Language, issue: &crate::model::HealthIssue) {
    let (sev, sev_color) = match issue.severity {
        IssueSeverity::Warn => (say(lang, "issue.warn"), t.warning_text),
        IssueSeverity::Fail => (say(lang, "issue.fail"), t.danger_text),
    };
    Frame::new()
        .fill(theme::mix(t.surface, t.surface_2, 0.35))
        .stroke(Stroke::new(1.0, t.border))
        .corner_radius(CARD_RADIUS)
        .inner_margin(Margin::symmetric(12, 9))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                ui.add_space(2.0);
                ui.add(
                    Label::new(
                        RichText::new(sev)
                            .font(theme::font_semibold(10.5))
                            .color(sev_color),
                    )
                    .wrap(),
                );
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    ui.add(
                        Label::new(
                            RichText::new(&issue.title)
                                .font(theme::font_semibold(13.5))
                                .color(t.text),
                        )
                        .wrap(),
                    );
                    if !issue.detail.trim().is_empty() {
                        ui.add_space(1.0);
                        ui.add(
                            Label::new(
                                RichText::new(&issue.detail)
                                    .font(theme::font(12.0))
                                    .color(t.text_muted),
                            )
                            .wrap(),
                        );
                    }
                });
            });
        });
}

fn check_icon(t: &Tokens, level: CheckLevel) -> (Icon, Color32) {
    match level {
        CheckLevel::Pass => (Icon::Check, t.success),
        CheckLevel::Warn => (Icon::Warning, t.warning),
        CheckLevel::Fail => (Icon::Error, t.danger),
        CheckLevel::Info => (Icon::Info, t.text_muted),
    }
}

fn doctor_detail(
    ui: &mut Ui,
    t: &Tokens,
    lang: Language,
    snap: &Snapshot,
    copied: &mut Option<String>,
) {
    if let Some(err) = &snap.doctor_error {
        let msg = doctor_error_message(lang, err);
        Frame::new()
            .fill(t.warning_soft)
            .stroke(Stroke::new(1.0, t.warning))
            .corner_radius(CARD_RADIUS)
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    widgets::icon(ui, Icon::Warning, 16.0, t.warning_text);
                    ui.add(
                        Label::new(
                            RichText::new(&msg)
                                .font(theme::font(13.0))
                                .color(t.warning_text),
                        )
                        .wrap(),
                    );
                });
                if snap.doctor.is_some() {
                    ui.add(
                        Label::new(
                            RichText::new(say(lang, "doctor.stale"))
                                .font(theme::font(12.0))
                                .color(t.warning_text),
                        )
                        .wrap(),
                    );
                }
            });
        ui.add_space(8.0);
    }

    match &snap.doctor {
        Some(doc) => {
            let updated = tr(
                lang,
                "doctor.updated",
                &[("time", &format_short_time(doc.checked_at))],
            );
            widgets::label_muted(ui, t, &updated);
            if doc.checks.is_empty() {
                ui.add_space(4.0);
                widgets::label_muted(ui, t, say(lang, "doctor.no_checks"));
            } else {
                ui.add_space(6.0);
                for check in &doc.checks {
                    let (ic, color) = check_icon(t, check.level);
                    let text_color = match check.level {
                        CheckLevel::Pass => t.text,
                        CheckLevel::Warn => t.warning_text,
                        CheckLevel::Fail => t.danger_text,
                        CheckLevel::Info => t.text_muted,
                    };
                    ui.horizontal(|ui| {
                        let (_, rect) = ui.allocate_space(Vec2::new(16.0, 20.0));
                        let ir = Rect::from_center_size(
                            Pos2::new(rect.min.x + 8.0, rect.center().y),
                            Vec2::new(14.0, 14.0),
                        );
                        widgets::paint_icon(ui.painter(), ir, ic, color, 2.2);
                        ui.add(
                            Label::new(
                                RichText::new(&check.text)
                                    .font(theme::font(13.0))
                                    .color(text_color),
                            )
                            .wrap(),
                        );
                    });
                }
            }
            if !doc.raw.trim().is_empty() {
                ui.add_space(10.0);
                if widgets::code_block_colored(
                    ui,
                    t,
                    &doc.raw,
                    t.surface,
                    t.surface_raised,
                    Some(say(lang, "common.copy")),
                ) {
                    *copied = Some(doc.raw.clone());
                }
            }
        }
        None => {
            if snap.doctor_error.is_none() && !snap.doctor_running {
                widgets::label_muted(ui, t, say(lang, "doctor.never"));
            }
        }
    }
}

fn facts_grid(
    ui: &mut Ui,
    app: &ControlCenterApp,
    t: &Tokens,
    lang: Language,
    snap: &Snapshot,
    copied: &mut Option<String>,
) {
    let ip = match snap.egress.mode {
        EgressMode::Warp => snap.connection.egress_ip.clone(),
        EgressMode::Tor | EgressMode::Custom => snap.egress.egress_ip.clone(),
    };
    let new_ip = match snap.egress.mode {
        EgressMode::Warp => snap
            .guard_state
            .as_ref()
            .ok()
            .map(|s| s.hops.to_string())
            .unwrap_or_else(|| "—".into()),
        EgressMode::Tor | EgressMode::Custom => app.egress.hops().to_string(),
    };
    let works = if snap.tokens.available {
        let chats = snap.tokens.sessions.to_string();
        let projects = snap.tokens.projects.to_string();
        tr(
            lang,
            "simple.works_value",
            &[("chats", &chats), ("projects", &projects)],
        )
    } else {
        "—".into()
    };
    let ip_text = ip.clone().unwrap_or_else(|| "—".into());
    let facts: [(&str, String, bool, Option<String>); 4] = [
        (
            say(lang, "simple.fact_connection"),
            mode_label(lang, snap.egress.mode),
            false,
            None,
        ),
        (say(lang, "simple.fact_ip"), ip_text, true, ip),
        (say(lang, "simple.fact_new_ip"), new_ip, false, None),
        (say(lang, "simple.fact_works"), works, false, None),
    ];
    // Selalu 2 kolom untuk konsistensi lebar kartu.
    let (cols, col_w) = widgets::grid_columns(ui, 2, 2);
    for chunk in facts.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = CARD_GAP;
            for (label, value, mono, copy) in chunk {
                ui.allocate_ui_with_layout(
                    Vec2::new(col_w, 0.0),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        ui.set_width(col_w);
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
                            let font = if *mono {
                                theme::font_mono(13.5)
                            } else {
                                theme::font_semibold(15.0)
                            };
                            ui.add(
                                Label::new(RichText::new(value).font(font).color(t.text)).wrap(),
                            );
                            if let Some(ip_value) = copy {
                                if widgets::icon_button(
                                    ui,
                                    t,
                                    Icon::Copy,
                                    say(lang, "conn.copy_ip"),
                                    true,
                                    None,
                                )
                                .clicked()
                                {
                                    *copied = Some(ip_value.clone());
                                }
                            }
                        });
                    },
                );
            }
        });
        ui.add_space(10.0);
    }
    ui.add_space(-10.0);
}

// ---------------------------------------------------------------------------
// Kartu pemakaian token
// ---------------------------------------------------------------------------

fn token_card(ui: &mut Ui, t: &Tokens, lang: Language, tokens: &TokenStats) {
    strip_card(ui, t, t.amber, |ui| {
        let reasoning = tokens.reasoning.to_string();
        let cost = format!("{:.2}", tokens.cost);
        let meta = tr(
            lang,
            "token.meta",
            &[("reasoning", &reasoning), ("cost", &cost)],
        );
        let wide = ui.available_width() >= 620.0;
        if wide {
            ui.horizontal_top(|ui| {
                let meta_w = 270.0;
                let text_w = (ui.available_width() - meta_w).max(200.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(text_w, 0.0),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        ui.set_width(text_w);
                        token_header(ui, t, lang);
                    },
                );
                ui.with_layout(Layout::top_down(Align::RIGHT), |ui| {
                    ui.add(
                        Label::new(
                            RichText::new(&meta)
                                .font(theme::font(12.5))
                                .color(t.text_muted),
                        )
                        .wrap(),
                    );
                });
            });
        } else {
            token_header(ui, t, lang);
            ui.add_space(4.0);
            widgets::label_muted(ui, t, &meta);
        }
        ui.add_space(14.0);

        // Selalu 2 kolom untuk konsistensi.
        let items: [(&str, String, bool); 4] = [
            (say(lang, "token.total"), tokens.total().to_string(), true),
            (
                say(lang, "token.io"),
                format!("{} / {}", tokens.input, tokens.output),
                false,
            ),
            (
                say(lang, "token.cache"),
                format!("{} / {}", tokens.cache_read, tokens.cache_write),
                false,
            ),
            (
                say(lang, "token.chats"),
                format!("{} / {}", tokens.sessions, tokens.projects),
                false,
            ),
        ];
        let (cols, col_w) = widgets::grid_columns(ui, 2, 2);
        for chunk in items.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = CARD_GAP;
                for (label, value, large) in chunk {
                    ui.allocate_ui_with_layout(
                        Vec2::new(col_w, 0.0),
                        Layout::top_down(Align::LEFT),
                        |ui| {
                            ui.set_width(col_w);
                            ui.add(
                                Label::new(
                                    RichText::new(label.to_ascii_uppercase())
                                        .font(theme::font_medium(10.5))
                                        .color(t.text_muted),
                                )
                                .wrap(),
                            );
                            ui.add_space(2.0);
                            let font = if *large {
                                theme::font_semibold(26.0)
                            } else {
                                theme::font_mono(13.5)
                            };
                            ui.add(
                                Label::new(RichText::new(value).font(font).color(t.text)).wrap(),
                            );
                        },
                    );
                }
            });
            ui.add_space(10.0);
        }
        ui.add_space(-10.0);
    });
}

fn token_header(ui: &mut Ui, t: &Tokens, lang: Language) {
    widgets::section_label(ui, t, say(lang, "token.kicker"));
    ui.add_space(4.0);
    ui.add(
        Label::new(
            RichText::new(say(lang, "token.subtitle"))
                .font(theme::font(14.0))
                .color(t.text_secondary),
        )
        .wrap(),
    );
}

// ---------------------------------------------------------------------------
// Aksi besar (full-width, simetris)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SimpleAct {
    Launch,
    Hop,
    RepairAll,
}

fn actions(ui: &mut Ui, app: &mut ControlCenterApp, t: &Tokens, lang: Language, snap: &Snapshot) {
    let health = snap.health();
    let loading = snap.fetched_at == 0;
    let mode = snap.egress.mode;
    let hop_active = mode == EgressMode::Warp && app.is_active(Operation::Hop);
    let repair_active = app.is_active(Operation::RepairAll);
    let hop_reason = tr(
        lang,
        "op.running",
        &[("op", op_label(lang, Operation::Hop))],
    );
    let repair_reason = tr(
        lang,
        "op.running",
        &[("op", op_label(lang, Operation::RepairAll))],
    );
    let hop_sub = match mode {
        EgressMode::Warp => say(lang, "simple.new_ip_warp_sub"),
        EgressMode::Tor => say(lang, "simple.new_ip_tor_sub"),
        EgressMode::Custom => say(lang, "simple.new_ip_custom_sub"),
    };

    let mut items: Vec<(ActionCard<'_>, SimpleAct)> = Vec::new();
    items.push((
        ActionCard::new(
            say(lang, "dash.open_opencode"),
            say(lang, "simple.open_sub"),
            Icon::Terminal,
        )
        .primary()
        .id(ui.make_persistent_id("simple_action_open")),
        SimpleAct::Launch,
    ));
    items.push((
        ActionCard::new(say(lang, "conn.new_ip"), hop_sub, Icon::Shuffle)
            .enabled(!hop_active, Some(&hop_reason))
            .loading(hop_active)
            .id(ui.make_persistent_id("simple_action_hop")),
        SimpleAct::Hop,
    ));
    if !loading && mode == EgressMode::Warp && health != Health::Healthy {
        items.push((
            ActionCard::new(
                say(lang, "repair.action_all"),
                say(lang, "simple.repair_sub"),
                Icon::Repair,
            )
            .enabled(!repair_active, Some(&repair_reason))
            .loading(repair_active)
            .id(ui.make_persistent_id("simple_action_repair")),
            SimpleAct::RepairAll,
        ));
    }

    // Kartu aksi selalu full-width, satu kolom, semua sama lebar dan rata.
    let mut clicked: Vec<SimpleAct> = Vec::new();
    for (card, act) in &items {
        let resp = ui
            .allocate_ui_with_layout(
                Vec2::new(ui.available_width(), 0.0),
                Layout::top_down(Align::LEFT),
                |ui| {
                    ui.set_width(ui.available_width());
                    widgets::action_card(ui, t, card.clone())
                },
            )
            .inner;
        ui.add_space(CARD_GAP);
        if resp.clicked() {
            clicked.push(*act);
        }
    }
    if !items.is_empty() {
        // Buang spasi terakhir.
        let _ = clicked;
    }

    for act in clicked {
        match act {
            SimpleAct::Launch => app.launch_opencode(),
            SimpleAct::Hop => {
                let ctx = ui.ctx().clone();
                app.request_hop(&ctx);
            }
            SimpleAct::RepairAll => app.open_modal(ModalKind::RepairAll),
        }
    }
}

// ---------------------------------------------------------------------------
// Kartu perlindungan
// ---------------------------------------------------------------------------

pub(crate) fn protection_card(
    ui: &mut Ui,
    app: &mut ControlCenterApp,
    t: &Tokens,
    snap: &Snapshot,
) {
    let lang = app.lang;
    widgets::section_label(ui, t, say(lang, "protect.title"));
    ui.add_space(8.0);

    let keeper_busy = app.is_active(Operation::StartKeeper) || app.is_active(Operation::StopKeeper);
    let guard_busy = app.is_active(Operation::StartGuard) || app.is_active(Operation::StopGuard);
    let mut keeper_on = snap.services.keeper.is_active();
    let mut guard_on = snap.services.guard.is_active();
    let mut keeper_changed = false;
    let mut guard_changed = false;

    widgets::card_frame(t).show(ui, |ui| {
        ui.set_width(ui.available_width());
        keeper_changed = protection_row(
            ui,
            t,
            lang,
            say(lang, "protect.keeper"),
            say(lang, "protect.keeper_sub"),
            None,
            snap.services.keeper,
            "protect_keeper",
            keeper_busy,
            "protect.keeper_on_tip",
            "protect.keeper_off_tip",
            &mut keeper_on,
        );
        ui.add_space(12.0);
        ui.separator();
        ui.add_space(12.0);
        let extra = if snap.egress.mode != EgressMode::Warp {
            Some(say(lang, "protect.non_warp_note"))
        } else {
            None
        };
        guard_changed = protection_row(
            ui,
            t,
            lang,
            say(lang, "protect.guard"),
            say(lang, "protect.guard_sub"),
            extra,
            snap.services.guard,
            "protect_guard",
            guard_busy,
            "protect.guard_on_tip",
            "protect.guard_off_tip",
            &mut guard_on,
        );
    });

    if keeper_changed {
        if keeper_on {
            app.start_service(Operation::StartKeeper);
        } else {
            app.request_stop_service(StopKind::Keeper);
        }
    }
    if guard_changed {
        if guard_on {
            app.start_service(Operation::StartGuard);
        } else {
            app.request_stop_service(StopKind::Guard);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn protection_row(
    ui: &mut Ui,
    t: &Tokens,
    lang: Language,
    title: &str,
    sub: &str,
    extra: Option<&str>,
    state: ServiceState,
    id_salt: &str,
    busy: bool,
    tip_on: &str,
    tip_off: &str,
    value: &mut bool,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        let sw_w = 44.0 + if busy { 26.0 } else { 0.0 };
        let text_w = (ui.available_width() - sw_w - 8.0).max(120.0);
        ui.allocate_ui_with_layout(
            Vec2::new(text_w, 0.0),
            Layout::top_down(Align::LEFT),
            |ui| {
                ui.set_width(text_w);
                ui.horizontal(|ui| {
                    ui.add(
                        Label::new(
                            RichText::new(title)
                                .font(theme::font_semibold(15.0))
                                .color(t.text),
                        )
                        .wrap(),
                    );
                    service_tag(ui, t, lang, state);
                });
                ui.add_space(2.0);
                ui.add(
                    Label::new(
                        RichText::new(sub)
                            .font(theme::font(13.0))
                            .color(t.text_muted),
                    )
                    .wrap(),
                );
                if let Some(note) = extra {
                    ui.add_space(2.0);
                    ui.add(
                        Label::new(
                            RichText::new(note)
                                .font(theme::font(12.0))
                                .color(t.text_muted),
                        )
                        .wrap(),
                    );
                }
            },
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let enabled = !busy;
            let tip = if *value { tip_on } else { tip_off };
            let resp = widgets::switch(ui, t, id_salt, value, enabled);
            if resp.changed() {
                changed = true;
            }
            let resp = if enabled {
                resp.on_hover_text(say(lang, tip))
            } else {
                resp.on_disabled_hover_text(say(lang, "op.running"))
            };
            let _ = resp;
            if busy {
                widgets::spinner(ui, 14.0, t.amber);
            }
        });
    });
    changed
}

fn service_tag(ui: &mut Ui, t: &Tokens, lang: Language, state: ServiceState) {
    let (kind, key) = match state {
        ServiceState::Active => (BadgeKind::Success, "service.active"),
        ServiceState::Inactive => (BadgeKind::Neutral, "service.inactive"),
        ServiceState::Failed => (BadgeKind::Danger, "service.failed"),
        ServiceState::Unknown => (BadgeKind::Neutral, "service.unknown"),
    };
    widgets::badge(ui, t, kind, say(lang, key), None);
}

// ---------------------------------------------------------------------------
// Tautan ke Advanced
// ---------------------------------------------------------------------------

fn more_link(ui: &mut Ui, app: &mut ControlCenterApp, t: &Tokens, lang: Language) {
    let clicked = widgets::button(
        ui,
        t,
        Button::ghost(say(lang, "simple.more_link"))
            .icon(Icon::Arrow)
            .id(ui.make_persistent_id("simple_more_link")),
    )
    .clicked();
    if clicked {
        app.view = View::Advanced;
    }
}
