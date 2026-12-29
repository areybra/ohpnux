//! Modal laporan diagnostik: penjelasan isi, lokasi simpan, validasi,
//! laporan terakhir, dan banner galat di dalam modal.

use crate::app::{ControlCenterApp, View, op_label, report_error_text};
use crate::i18n::{t as say, tr};
use crate::model::Operation;
use crate::report;
use crate::ui::theme;
use crate::ui::widgets::{self, BannerData, Button, Icon};
use crate::util::format_kb;
use egui::{Align, Frame, Id, Label, Layout, Margin, Modal, RichText, Stroke, Ui};

pub fn show(ui: &mut Ui, app: &mut ControlCenterApp) {
    if !app.report_open {
        return;
    }
    let t = app.tokens;
    let lang = app.lang;
    let ctx = ui.ctx().clone();
    let modal_id = Id::unique("report_modal");
    let frame = Frame::new()
        .fill(t.surface)
        .stroke(Stroke::new(1.0, t.border))
        .corner_radius(12)
        .inner_margin(Margin::same(24))
        .shadow(t.shadow_card());

    let mut close_clicked = false;
    let resp = Modal::new(modal_id)
        .frame(frame)
        .backdrop_color(t.overlay)
        .show(&ctx, |ui| {
            ui.set_width(600.0);

            // Judul dan tombol tutup.
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    if widgets::icon_button(
                        ui,
                        &t,
                        Icon::Close,
                        say(lang, "common.close_tip"),
                        true,
                        None,
                    )
                    .clicked()
                    {
                        close_clicked = true;
                    }
                    ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
                        ui.add(
                            Label::new(
                                RichText::new(say(lang, "report.title"))
                                    .font(theme::font_semibold(22.0))
                                    .color(t.text),
                            )
                            .wrap(),
                        );
                    });
                });
            });
            ui.add_space(4.0);
            widgets::label_secondary(ui, &t, say(lang, "report.desc"));
            ui.add_space(14.0);

            // Isi laporan.
            ui.add(Label::new(
                RichText::new(say(lang, "report.contents_title"))
                    .font(theme::font_semibold(15.0))
                    .color(t.text),
            ));
            ui.add_space(8.0);
            let items = [
                (report::FILE_DOCTOR, say(lang, "report.file_doctor")),
                (report::FILE_STATE, say(lang, "report.file_state")),
                (report::FILE_GUARD_LOG, say(lang, "report.file_guard")),
                (report::FILE_SYSTEM, say(lang, "report.file_system")),
                (report::FILE_APP, say(lang, "report.file_app")),
                (report::FILE_EGRESS, say(lang, "report.file_egress")),
            ];
            for (name, desc) in items {
                ui.horizontal(|ui| {
                    widgets::icon(ui, Icon::File, 16.0, t.text_muted);
                    ui.add(Label::new(
                        RichText::new(name)
                            .font(theme::font_mono(13.0))
                            .color(t.text),
                    ));
                    ui.add(
                        Label::new(
                            RichText::new(desc)
                                .font(theme::font(13.0))
                                .color(t.text_secondary),
                        )
                        .wrap(),
                    );
                });
            }
            let doctor_missing = app
                .snapshot
                .as_ref()
                .map(|s| s.doctor.is_none())
                .unwrap_or(false);
            if doctor_missing {
                ui.add_space(4.0);
                widgets::label_muted(ui, &t, say(lang, "report.doctor_missing"));
            }
            ui.add_space(12.0);
            Frame::new()
                .fill(t.warning_soft)
                .stroke(Stroke::new(1.0, t.warning))
                .corner_radius(6)
                .inner_margin(Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        widgets::icon(ui, Icon::Warning, 16.0, t.warning_text);
                        ui.add(
                            Label::new(
                                RichText::new(say(lang, "report.ip_warning"))
                                    .font(theme::font(13.0))
                                    .color(t.warning_text),
                            )
                            .wrap(),
                        );
                    });
                });

            // Lokasi simpan.
            ui.add_space(16.0);
            widgets::field_label(ui, &t, say(lang, "report.path_label"));
            ui.add_space(6.0);
            let active = app.is_active(Operation::BuildReport);
            let has_error = app.report.error.is_some();
            let resp = widgets::text_field(
                ui,
                &t,
                "report_path",
                &mut app.report.input,
                "~/openhop-report-YYYYMMDD-HHMMSS.zip",
                has_error,
                !active,
            );
            if resp.changed() && app.report.error.is_some() {
                app.report.error =
                    report::validate_report_path(&app.report.input, &app.env.home).err();
            }
            ui.add_space(6.0);
            if let Some(err) = app.report.error.clone() {
                let text = report_error_text(lang, &err);
                widgets::field_error(ui, &t, &text);
            }
            widgets::field_help(ui, &t, say(lang, "report.path_help"));

            // Laporan terakhir.
            if let Some((path, size)) = app.report.last_report.clone() {
                ui.add_space(14.0);
                Frame::new()
                    .fill(t.surface_raised)
                    .stroke(Stroke::new(1.0, t.border))
                    .corner_radius(6)
                    .inner_margin(Margin::symmetric(12, 10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.add(Label::new(
                            RichText::new(say(lang, "report.saved_title"))
                                .font(theme::font_semibold(13.5))
                                .color(t.text),
                        ));
                        ui.add_space(4.0);
                        let path_text = path.display().to_string();
                        ui.horizontal(|ui| {
                            if widgets::icon_button(
                                ui,
                                &t,
                                Icon::Copy,
                                say(lang, "common.copy"),
                                true,
                                None,
                            )
                            .clicked()
                            {
                                app.copy_text(&ctx, &path_text);
                            }
                            ui.add(
                                Label::new(
                                    RichText::new(&path_text)
                                        .font(theme::font_mono(12.5))
                                        .color(t.text),
                                )
                                .wrap(),
                            );
                        });
                        ui.add_space(2.0);
                        let text = tr(
                            lang,
                            "report.success",
                            &[("path", &path_text), ("size", &format_kb(size))],
                        );
                        widgets::label_muted(ui, &t, &text);
                    });
            }

            // Banner galat laporan di dalam modal (bila BuildReport gagal).
            let banner_idx = app.banners.iter().position(|b| {
                b.views.contains(&View::Advanced)
                    && b.data.title == say(lang, "banner.report_failed")
            });
            if let Some(idx) = banner_idx {
                ui.add_space(14.0);
                let mut data: BannerData = app.banners[idx].data.clone();
                let action = widgets::banner(ui, &t, lang, &mut data);
                app.banners[idx].data = data;
                if action.close {
                    let id = app.banners[idx].id;
                    app.banners.retain(|b| b.id != id);
                }
                if let Some(text) = action.copied {
                    app.copy_text(&ctx, &text);
                }
            }

            // Baris tombol: Batalkan (kiri) dan Buat laporan (kanan).
            ui.add_space(18.0);
            let reason = tr(
                lang,
                "op.running",
                &[("op", op_label(lang, Operation::BuildReport))],
            );
            ui.horizontal(|ui| {
                let cancel = widgets::button(
                    ui,
                    &t,
                    Button::secondary(say(lang, "common.cancel"))
                        .enabled(!active, Some(&reason))
                        .id(Id::unique("report_modal_cancel")),
                );
                if cancel.clicked() {
                    close_clicked = true;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::button(
                        ui,
                        &t,
                        Button::primary(say(lang, "report.primary"))
                            .icon(Icon::Report)
                            .enabled(!active, Some(&reason))
                            .loading(active)
                            .id(Id::unique("report_modal_submit")),
                    )
                    .clicked()
                    {
                        app.submit_report(&ctx);
                    }
                });
            });
        });

    let dismissed = resp.should_close() || resp.backdrop_response.clicked();
    if dismissed || close_clicked {
        app.report_open = false;
        ctx.memory_mut(|m| m.request_focus(crate::ui::report_button_id()));
    }
}
