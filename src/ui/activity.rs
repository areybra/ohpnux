//! Kartu Aktivitas: Kesalahan, Log guard, Log OpenCode, IP terpakai.

use crate::app::{ALL_ACTIVITY_TABS, ActivityTab, ControlCenterApp, LogSource, op_label};
use crate::i18n::{t as say, tr};
use crate::model::{Language, Operation, Snapshot};
use crate::ui::theme::{self, CARD_RADIUS, Tokens};
use crate::ui::widgets::{self, Button, Icon, SegTab};
use egui::{Align, Frame, Label, Layout, Margin, RichText, ScrollArea, Stroke, TextWrapMode, Ui};

/// Deteksi baris log yang menandakan kegagalan rotasi atau service mati.
pub(crate) fn is_log_error_line(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    const NEEDLES: &[&str] = &[
        "gagal",
        "failed",
        "failure",
        "error",
        "fatal",
        "panic",
        "dead",
        "mati",
        "inactive",
        "not active",
        "timeout",
        "✗",
        "exit status",
        "traceback",
        "exception",
        "refused",
        "unreachable",
    ];
    NEEDLES.iter().any(|n| lower.contains(n))
}

pub fn show(ui: &mut Ui, app: &mut ControlCenterApp, t: &Tokens, snap: &Snapshot) {
    let lang = app.lang;
    widgets::section_label(ui, t, say(lang, "adv.activity_title"));
    ui.add_space(8.0);
    widgets::card_frame(t).show(ui, |ui| {
        ui.set_width(ui.available_width());
        tabs(ui, app, t, snap);
        ui.add_space(14.0);
        match app.activity_tab {
            ActivityTab::Errors => errors_view(ui, app, t, lang, snap),
            ActivityTab::Guard | ActivityTab::Opencode => logs_view(ui, app, t, lang, snap),
            ActivityTab::UsedIps => used_ips_view(ui, app, t, lang, snap),
        }
    });
}

fn error_count(log: &crate::model::LogTail) -> usize {
    log.lines
        .iter()
        .filter(|line| is_log_error_line(line))
        .count()
}

fn tabs(ui: &mut Ui, app: &mut ControlCenterApp, t: &Tokens, snap: &Snapshot) {
    let lang = app.lang;
    let errors = error_count(&snap.guard_log) + error_count(&snap.opencode_log);
    let ips = snap
        .guard_state
        .as_ref()
        .map(|s| s.used_up_count())
        .unwrap_or(0);
    let err_count = errors.to_string();
    let ip_count = ips.to_string();
    let labels = [
        tr(lang, "activity.tab_errors_count", &[("count", &err_count)]),
        say(lang, "activity.tab_guard").to_string(),
        say(lang, "activity.tab_opencode").to_string(),
        tr(lang, "activity.tab_used_ips_count", &[("count", &ip_count)]),
    ];
    let icons = [Icon::Alert, Icon::Shield, Icon::Terminal, Icon::Globe];
    let seg: Vec<SegTab<'_>> = labels
        .iter()
        .zip(icons)
        .map(|(label, icon)| SegTab {
            label: label.as_str(),
            icon: Some(icon),
        })
        .collect();
    let mut sel = app.activity_tab.index();
    if widgets::segmented_tabs(ui, t, "activity_tabs", &seg, &mut sel, true, true) {
        let tab = ALL_ACTIVITY_TABS
            .get(sel)
            .copied()
            .unwrap_or(ActivityTab::Errors);
        app.activity_tab = tab;
        match tab {
            ActivityTab::Guard => app.logs.source = LogSource::Guard,
            ActivityTab::Opencode => app.logs.source = LogSource::OpenCode,
            _ => {}
        }
    }
}

fn errors_view(
    ui: &mut Ui,
    app: &mut ControlCenterApp,
    t: &Tokens,
    lang: Language,
    snap: &Snapshot,
) {
    let lines: Vec<&str> = snap
        .guard_log
        .lines
        .iter()
        .chain(snap.opencode_log.lines.iter())
        .map(String::as_str)
        .filter(|line| is_log_error_line(line))
        .collect();
    let joined = lines.join("\n");
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let enabled = !lines.is_empty();
            let reason = say(lang, "activity.errors_empty");
            if widgets::button(
                ui,
                t,
                Button::secondary(say(lang, "activity.copy_all"))
                    .icon(Icon::Copy)
                    .enabled(enabled, Some(reason)),
            )
            .clicked()
            {
                let ctx = ui.ctx().clone();
                app.copy_text(&ctx, &joined);
            }
        });
    });
    if lines.is_empty() {
        ui.add_space(4.0);
        widgets::label_muted(ui, t, say(lang, "activity.errors_empty"));
        return;
    }
    ui.add_space(8.0);
    ScrollArea::vertical()
        .id_salt("activity_errors_scroll")
        .max_height(280.0)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            for line in &lines {
                ui.add(
                    Label::new(
                        RichText::new(*line)
                            .font(theme::font_mono(12.0))
                            .color(t.danger_text),
                    )
                    .wrap(),
                );
            }
        });
}

fn used_ips_view(
    ui: &mut Ui,
    app: &mut ControlCenterApp,
    t: &Tokens,
    lang: Language,
    snap: &Snapshot,
) {
    let ips: Vec<&str> = match &snap.guard_state {
        Ok(state) => state
            .blacklist
            .iter()
            .map(String::as_str)
            .filter(|ip| !ip.trim().is_empty())
            .collect(),
        Err(_) => Vec::new(),
    };
    let joined = ips.join("\n");
    ui.horizontal(|ui| {
        let count = ips.len().to_string();
        let text = tr(lang, "activity.used_ips_count", &[("count", &count)]);
        ui.add(
            Label::new(
                RichText::new(text)
                    .font(theme::font_medium(13.0))
                    .color(t.text_secondary),
            )
            .wrap(),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let enabled = !ips.is_empty();
            let reason = say(lang, "activity.used_ips_empty");
            if widgets::button(
                ui,
                t,
                Button::secondary(say(lang, "activity.copy_all"))
                    .icon(Icon::Copy)
                    .enabled(enabled, Some(reason)),
            )
            .clicked()
            {
                let ctx = ui.ctx().clone();
                app.copy_text(&ctx, &joined);
            }
        });
    });
    if ips.is_empty() {
        ui.add_space(6.0);
        widgets::label_muted(ui, t, say(lang, "activity.used_ips_empty"));
        return;
    }
    ui.add_space(8.0);
    ScrollArea::vertical()
        .id_salt("activity_ips_scroll")
        .max_height(280.0)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            for ip in &ips {
                ui.add(
                    Label::new(
                        RichText::new(*ip)
                            .font(theme::font_mono(12.0))
                            .color(t.text),
                    )
                    .wrap(),
                );
            }
        });
}

fn sub_card(ui: &mut Ui, t: &Tokens, add: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(t.surface)
        .stroke(Stroke::new(1.0, t.border))
        .corner_radius(CARD_RADIUS)
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
}

fn logs_view(ui: &mut Ui, app: &mut ControlCenterApp, t: &Tokens, lang: Language, snap: &Snapshot) {
    let tail = match app.logs.source {
        LogSource::Guard => &snap.guard_log,
        LogSource::OpenCode => &snap.opencode_log,
    };
    let filter = app.logs.filter.trim().to_lowercase();
    let filtered: Vec<&str> = tail
        .lines
        .iter()
        .map(String::as_str)
        .filter(|line| filter.is_empty() || line.to_lowercase().contains(&filter))
        .collect();
    let total = tail.lines.len();
    let guard_errors: Vec<&str> = snap
        .guard_log
        .lines
        .iter()
        .map(String::as_str)
        .filter(|line| is_log_error_line(line))
        .collect();
    let mut copy_text: Option<String> = None;

    // Kontrol: sumber, muat ulang, salin, filter, ikuti terbaru.
    sub_card(ui, t, |ui| {
        ui.horizontal(|ui| {
            ui.add(Label::new(
                RichText::new(say(lang, "logs.source"))
                    .font(theme::font_medium(13.0))
                    .color(t.text),
            ));
            let mut sel = match app.logs.source {
                LogSource::Guard => 0usize,
                LogSource::OpenCode => 1usize,
            };
            let opts = [say(lang, "logs.guard"), say(lang, "logs.opencode")];
            if widgets::segmented(ui, t, "logs_source", &opts, &mut sel, true, false) {
                app.logs.source = if sel == 0 {
                    LogSource::Guard
                } else {
                    LogSource::OpenCode
                };
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let refreshing = app.is_active(Operation::RefreshLogs);
                let reason = tr(
                    lang,
                    "op.running",
                    &[("op", op_label(lang, Operation::RefreshLogs))],
                );
                if widgets::button(
                    ui,
                    t,
                    Button::secondary(say(lang, "logs.refresh_tip"))
                        .icon(Icon::Refresh)
                        .tooltip(say(lang, "logs.refresh_tip"))
                        .enabled(!refreshing, Some(&reason))
                        .loading(refreshing),
                )
                .clicked()
                {
                    app.submit(Operation::RefreshLogs, None);
                }
                let copy_enabled = !filtered.is_empty();
                let reason = if let Some(err) = &tail.error {
                    tr(lang, "logs.error", &[("error", err)])
                } else if total == 0 {
                    say(lang, "logs.empty").to_string()
                } else {
                    say(lang, "logs.empty_filter").to_string()
                };
                if widgets::button(
                    ui,
                    t,
                    Button::secondary(say(lang, "logs.copy"))
                        .icon(Icon::Copy)
                        .enabled(copy_enabled, Some(&reason)),
                )
                .clicked()
                {
                    copy_text = Some(filtered.join("\n"));
                }
            });
        });
        ui.add_space(10.0);

        if app.logs.focus_filter {
            let id = ui.make_persistent_id(("text_field", "logs_filter"));
            ui.memory_mut(|m| m.request_focus(id));
            app.logs.focus_filter = false;
        }
        widgets::text_field(
            ui,
            t,
            "logs_filter",
            &mut app.logs.filter,
            say(lang, "logs.filter_placeholder"),
            false,
            true,
        );
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let mut auto = app.logs.autoscroll;
            if widgets::toggle(ui, t, "logs_autoscroll", &mut auto, true).changed() {
                app.logs.autoscroll = auto;
            }
            ui.add(Label::new(
                RichText::new(say(lang, "logs.auto_scroll"))
                    .font(theme::font(13.0))
                    .color(t.text_secondary),
            ));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let filtered_n = filtered.len().to_string();
                let total_n = total.to_string();
                let counts = tr(
                    lang,
                    "logs.lines",
                    &[("filtered", &filtered_n), ("total", &total_n)],
                );
                widgets::label_muted(ui, t, &counts);
            });
        });
    });
    ui.add_space(10.0);

    // Riwayat error dari log guard.
    sub_card(ui, t, |ui| {
        ui.add(Label::new(
            RichText::new(say(lang, "logs.errors_title"))
                .font(theme::font_semibold(14.0))
                .color(t.text),
        ));
        ui.add_space(6.0);
        if guard_errors.is_empty() {
            widgets::label_muted(ui, t, say(lang, "logs.errors_none"));
        } else {
            for line in guard_errors.iter().rev().take(5) {
                ui.add(
                    Label::new(
                        RichText::new(*line)
                            .font(theme::font_mono(12.0))
                            .color(t.danger_text),
                    )
                    .wrap(),
                );
            }
        }
    });
    ui.add_space(10.0);

    // Penampil log.
    sub_card(ui, t, |ui| {
        if let Some(err) = &tail.error {
            let msg = tr(lang, "logs.error", &[("error", err)]);
            widgets::icon(ui, Icon::Warning, 20.0, t.warning_text);
            ui.add_space(4.0);
            ui.add(
                Label::new(
                    RichText::new(msg)
                        .font(theme::font(14.0))
                        .color(t.warning_text),
                )
                .wrap(),
            );
            return;
        }
        if total == 0 {
            widgets::icon(ui, Icon::Logs, 24.0, t.text_muted);
            ui.add_space(4.0);
            ui.add(Label::new(
                RichText::new(say(lang, "logs.empty"))
                    .font(theme::font_medium(14.0))
                    .color(t.text),
            ));
            widgets::label_muted(ui, t, say(lang, "logs.empty_source"));
            return;
        }
        if filtered.is_empty() {
            widgets::icon(ui, Icon::Search, 24.0, t.text_muted);
            ui.add_space(4.0);
            ui.add(Label::new(
                RichText::new(say(lang, "logs.empty_filter"))
                    .font(theme::font_medium(14.0))
                    .color(t.text),
            ));
            return;
        }
        let remaining = (ui.available_height() - 44.0).max(160.0).min(420.0);
        ScrollArea::both()
            .id_salt("logs_view")
            .stick_to_bottom(app.logs.autoscroll)
            .max_height(remaining)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                for (idx, line) in filtered.iter().enumerate() {
                    let is_err = is_log_error_line(line);
                    let color = if is_err { t.danger_text } else { t.text };
                    ui.horizontal(|ui| {
                        ui.add(Label::new(
                            RichText::new(format!("{:>4}", idx + 1))
                                .font(theme::font_mono(12.0))
                                .color(t.text_muted),
                        ));
                        ui.add(
                            Label::new(
                                RichText::new(*line)
                                    .font(theme::font_mono(13.0))
                                    .color(color),
                            )
                            .wrap_mode(TextWrapMode::Extend),
                        );
                    });
                }
            });
    });

    if let Some(text) = copy_text {
        let ctx = ui.ctx().clone();
        app.copy_text(&ctx, &text);
    }
}
