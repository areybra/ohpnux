//! Kartu Alat perbaikan: perbaikan menyeluruh dan aksi individual.

use crate::app::{ControlCenterApp, ModalKind, doctor_error_message, op_label};
use crate::i18n::{t as say, tr};
use crate::model::{CheckLevel, EgressMode, Language, Operation, Snapshot};
use crate::ui::theme::{self, CARD_GAP, CARD_RADIUS, Tokens};
use crate::ui::widgets::{self, Button, Icon};
use crate::util::{format_kb, format_short_time};
use egui::{Align, Frame, Label, Layout, Margin, RichText, Stroke, Ui};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RepAct {
    RepairAll,
    Hop,
    RestartKeeper,
    RestartGuard,
    ReconnectWarp,
    RunDoctor,
}

struct Item {
    act: RepAct,
    title: &'static str,
    desc: &'static str,
    btn: &'static str,
    icon: Icon,
    enabled: bool,
    loading: bool,
    reason: String,
}

pub fn show(ui: &mut Ui, app: &mut ControlCenterApp, t: &Tokens, snap: &Snapshot) {
    let lang = app.lang;
    let mode = snap.egress.mode;

    // Status aktif tiap operasi dihitung sebelum closure agar pinjaman app singkat.
    let mut items: Vec<Item> = Vec::with_capacity(6);
    let push_op = |items: &mut Vec<Item>,
                   act: RepAct,
                   op: Operation,
                   title: &'static str,
                   desc: &'static str,
                   btn: &'static str,
                   icon: Icon| {
        let active = app.is_active(op)
            || (matches!(op, Operation::RunDoctor) && app.is_active(Operation::Refresh));
        let reason = tr(lang, "op.running", &[("op", op_label(lang, op))]);
        items.push(Item {
            act,
            title,
            desc,
            btn,
            icon,
            enabled: !active,
            loading: active,
            reason,
        });
    };
    push_op(
        &mut items,
        RepAct::RepairAll,
        Operation::RepairAll,
        say(lang, "repair.action_all"),
        say(lang, "repair.all_desc"),
        say(lang, "repair.action_all"),
        Icon::Repair,
    );
    let hop_desc = match mode {
        EgressMode::Warp => say(lang, "repair.new_ip_desc_warp"),
        EgressMode::Tor => say(lang, "repair.new_ip_desc_tor"),
        EgressMode::Custom => say(lang, "repair.new_ip_desc_custom"),
    };
    let hop_active = mode == EgressMode::Warp && app.is_active(Operation::Hop);
    let hop_reason = tr(
        lang,
        "op.running",
        &[("op", op_label(lang, Operation::Hop))],
    );
    items.push(Item {
        act: RepAct::Hop,
        title: say(lang, "repair.action_new_ip"),
        desc: hop_desc,
        btn: say(lang, "repair.action_new_ip"),
        icon: Icon::Shuffle,
        enabled: !hop_active,
        loading: hop_active,
        reason: hop_reason,
    });
    push_op(
        &mut items,
        RepAct::RestartKeeper,
        Operation::RestartKeeper,
        say(lang, "repair.action_keeper"),
        say(lang, "repair.keeper_desc"),
        say(lang, "repair.action_keeper"),
        Icon::Rotate,
    );
    push_op(
        &mut items,
        RepAct::RestartGuard,
        Operation::RestartGuard,
        say(lang, "repair.action_guard"),
        say(lang, "repair.guard_desc"),
        say(lang, "repair.action_guard"),
        Icon::Shield,
    );
    push_op(
        &mut items,
        RepAct::ReconnectWarp,
        Operation::ReconnectWarp,
        say(lang, "repair.action_warp"),
        say(lang, "repair.warp_desc"),
        say(lang, "repair.action_warp"),
        Icon::Zap,
    );
    push_op(
        &mut items,
        RepAct::RunDoctor,
        Operation::RunDoctor,
        say(lang, "repair.action_doctor"),
        say(lang, "repair.doctor_desc"),
        say(lang, "repair.action_doctor"),
        Icon::Search,
    );

    let last_report = app.report.last_report.clone();

    widgets::card_frame(t).show(ui, |ui| {
        ui.set_width(ui.available_width());
        crate::ui::card_title(ui, t, say(lang, "adv.repair_title"));
        ui.add_space(6.0);
        widgets::label_secondary(ui, t, say(lang, "repair.desc"));
        ui.add_space(6.0);
        ui.add(
            Label::new(
                RichText::new(say(lang, "repair.flow"))
                    .font(theme::font_mono(12.5))
                    .color(t.text_muted),
            )
            .wrap(),
        );
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            widgets::icon(ui, Icon::Lock, 14.0, t.text_muted);
            widgets::label_muted(ui, t, say(lang, "repair.root_note"));
        });
        ui.add_space(14.0);

        // Setiap aksi dalam kartu penuh lebar, simetris, rata.
        let mut clicked: Option<RepAct> = None;
        for (idx, item) in items.iter().enumerate() {
            Frame::new()
                .fill(t.surface_raised)
                .stroke(Stroke::new(1.0, t.border))
                .corner_radius(CARD_RADIUS)
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        ui.vertical(|ui| {
                            ui.set_width(ui.available_width() * 0.6);
                            ui.add(
                                Label::new(
                                    RichText::new(item.title)
                                        .font(theme::font_semibold(14.0))
                                        .color(t.text),
                                )
                                .wrap(),
                            );
                            ui.add_space(3.0);
                            ui.add(
                                Label::new(
                                    RichText::new(item.desc)
                                        .font(theme::font(12.5))
                                        .color(t.text_secondary),
                                )
                                .wrap(),
                            );
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let builder = if item.act == RepAct::RepairAll {
                                Button::danger(item.btn)
                            } else {
                                Button::secondary(item.btn)
                            };
                            let resp = widgets::button(
                                ui,
                                t,
                                builder
                                    .icon(item.icon)
                                    .enabled(item.enabled, Some(&item.reason))
                                    .loading(item.loading)
                                    .id(ui.make_persistent_id(("repair_btn", idx))),
                            );
                            if resp.clicked() {
                                clicked = Some(item.act);
                            }
                        });
                    });
                });
            ui.add_space(CARD_GAP);
        }
        if !items.is_empty() {
            ui.add_space(-CARD_GAP);
        }

        // Ringkasan doctor terakhir.
        ui.add_space(14.0);
        ui.separator();
        ui.add_space(12.0);
        doctor_summary(ui, t, lang, snap);

        // Laporan terakhir bila ada.
        if let Some((path, size)) = last_report {
            ui.add_space(12.0);
            ui.add(
                Label::new(
                    RichText::new(say(lang, "report.saved_title"))
                        .font(theme::font_semibold(13.0))
                        .color(t.text),
                )
                .wrap(),
            );
            ui.add_space(4.0);
            let path_text = path.display().to_string();
            ui.add(
                Label::new(
                    RichText::new(&path_text)
                        .font(theme::font_mono(12.5))
                        .color(t.text),
                )
                .wrap(),
            );
            let success = tr(
                lang,
                "report.success",
                &[("path", &path_text), ("size", &format_kb(size))],
            );
            widgets::label_muted(ui, t, &success);
        }

        if let Some(act) = clicked {
            match act {
                RepAct::RepairAll => app.open_modal(ModalKind::RepairAll),
                RepAct::Hop => {
                    let ctx = ui.ctx().clone();
                    app.request_hop(&ctx);
                }
                RepAct::RestartKeeper => app.open_modal(ModalKind::RestartKeeper),
                RepAct::RestartGuard => app.open_modal(ModalKind::RestartGuard),
                RepAct::ReconnectWarp => app.open_modal(ModalKind::ReconnectWarp),
                RepAct::RunDoctor => app.submit(Operation::RunDoctor, None),
            }
        }
    });
}

fn doctor_summary(ui: &mut Ui, t: &Tokens, lang: Language, snap: &Snapshot) {
    if let Some(doc) = &snap.doctor {
        let passed = doc.passed_checks();
        let total = doc.total_checks();
        let summary = tr(
            lang,
            "doctor.summary",
            &[
                ("passed", &passed.to_string()),
                ("total", &total.to_string()),
            ],
        );
        let updated = tr(
            lang,
            "doctor.updated",
            &[("time", &format_short_time(doc.checked_at))],
        );
        let line = format!("{summary} · {updated}");
        if let Some(problem) = doc.first_problem() {
            let color = if problem.level == CheckLevel::Fail {
                t.danger_text
            } else {
                t.warning_text
            };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                widgets::icon(ui, Icon::Warning, 15.0, color);
                ui.add(
                    Label::new(
                        RichText::new(&line)
                            .font(theme::font(13.0))
                            .color(t.text_secondary),
                    )
                    .wrap(),
                );
            });
            ui.add(
                Label::new(
                    RichText::new(&problem.text)
                        .font(theme::font(13.0))
                        .color(color),
                )
                .wrap(),
            );
        } else {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                widgets::icon(ui, Icon::Check, 15.0, t.success);
                ui.add(
                    Label::new(
                        RichText::new(&line)
                            .font(theme::font(13.0))
                            .color(t.text_secondary),
                    )
                    .wrap(),
                );
            });
        }
    } else if let Some(err) = &snap.doctor_error {
        let msg = doctor_error_message(lang, err);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            widgets::icon(ui, Icon::Warning, 15.0, t.warning_text);
            ui.add(
                Label::new(
                    RichText::new(msg)
                        .font(theme::font(13.0))
                        .color(t.warning_text),
                )
                .wrap(),
            );
        });
    } else {
        widgets::label_muted(ui, t, say(lang, "doctor.never"));
    }
}
