//! Kerangka aplikasi gaya Windows: bilah atas, footer, area konten, banner,
//! strip operasi, toast, modal konfirmasi, dan modal laporan.

pub mod theme;
pub mod widgets;

pub mod icons;

mod activity;
mod advanced;
mod connection;
mod ranking;
mod repair;
mod report_dialog;
mod settings_card;
mod simple;

#[cfg(test)]
mod test_helpers;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_advanced;

use self::theme::{
    BUTTON_RADIUS, CARD_GAP, CONTENT_MAX_WIDTH, CONTENT_PADDING, FOOTER_HEIGHT, TOP_BAR_HEIGHT,
    Tokens,
};
use self::widgets::{Button, Icon};
use crate::app::{ControlCenterApp, ModalKind, TOAST_SECS, View, op_label, views_for_op};
use crate::i18n::{t as say, tr};
use crate::model::{APP_VERSION, Health, Language, Operation};
use crate::worker::Step;
use egui::{
    Align, Align2, Area, CentralPanel, Color32, CornerRadius, Frame, Id, Label, Layout, Margin,
    Modal, Order, Panel, Pos2, Rect, Response, RichText, ScrollArea, Sense, Shape, Stroke,
    StrokeKind, Ui, Vec2, WidgetInfo,
};

pub(crate) fn report_button_id() -> Id {
    Id::unique("header_report_button")
}

pub fn render(app: &mut ControlCenterApp, ui: &mut Ui) {
    let t = app.tokens;
    let lang = app.lang;

    top_bar(ui, app, &t, lang);
    footer(ui, app, &t, lang);
    if app.quit_confirm {
        app.open_modal(ModalKind::Quit);
        app.quit_confirm = false;
    }
    CentralPanel::default()
        .frame(Frame::new().fill(t.bg).inner_margin(Margin::same(0)))
        .show(ui, |ui| {
            ScrollArea::vertical()
                .id_salt("content_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let full = ui.available_width();
                    let outer = full.min(CONTENT_MAX_WIDTH);
                    ui.allocate_ui_with_layout(
                        Vec2::new(full, 0.0),
                        Layout::top_down(Align::Center),
                        |ui| {
                            ui.allocate_ui_with_layout(
                                Vec2::new(outer, 0.0),
                                Layout::top_down(Align::LEFT),
                                |ui| {
                                    ui.set_width(outer);
                                    ui.add_space(18.0);
                                    ui.horizontal(|ui| {
                                        ui.add_space(CONTENT_PADDING);
                                        ui.vertical(|ui| {
                                            ui.set_width(outer - CONTENT_PADDING * 2.0);
                                            content(ui, app, &t, lang);
                                        });
                                    });
                                    ui.add_space(CONTENT_PADDING);
                                },
                            );
                        },
                    );
                });
        });

    toasts(ui, app, &t);
    confirm_modal(ui, app);
    report_dialog::show(ui, app);
}

// ---------------------------------------------------------------------------
// Bilah atas dan footer
// ---------------------------------------------------------------------------

fn centered_bar(ui: &mut Ui, height: f32, add: impl FnOnce(&mut Ui)) {
    let full = ui.available_width();
    let outer = full.min(CONTENT_MAX_WIDTH);
    let side = ((full - outer) / 2.0).max(0.0);
    ui.horizontal(|ui| {
        if side > 0.0 {
            ui.add_space(side);
        }
        ui.allocate_ui_with_layout(
            Vec2::new(outer, height),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_width(outer);
                add(ui);
            },
        );
    });
}

fn top_bar(ui: &mut Ui, app: &mut ControlCenterApp, t: &Tokens, lang: Language) {
    let active_view = app.view;
    let refreshing = app.is_active(Operation::Refresh);
    let installed = app.snapshot.as_ref().map(|s| s.installed).unwrap_or(false);
    let mut switch_view: Option<View> = None;
    let mut open_report = false;
    let mut request_refresh = false;

    Panel::top("topbar")
        .exact_size(TOP_BAR_HEIGHT)
        .resizable(false)
        .show_separator_line(false)
        .frame(
            Frame::new()
                .fill(t.bg)
                .inner_margin(Margin::symmetric(CONTENT_PADDING as i8, 0)),
        )
        .show(ui, |ui| {
            centered_bar(ui, TOP_BAR_HEIGHT, |ui| {
                brand(ui, t);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    // Refresh (paling kanan).
                    ui.push_id("header_refresh", |ui| {
                        if refreshing {
                            let (_, rect) = ui.allocate_space(Vec2::splat(36.0));
                            let icon_rect =
                                Rect::from_center_size(rect.center(), Vec2::splat(18.0));
                            widgets::paint_spinner(ui, icon_rect, t.accent);
                            let resp =
                                ui.interact(rect, ui.make_persistent_id("spinner"), Sense::hover());
                            let tip = say(lang, "header.refreshing");
                            resp.widget_info(|| {
                                WidgetInfo::labeled(egui::Role::Button, false, tip)
                            });
                            let _ = resp.on_hover_text(tip);
                        } else if widgets::icon_button(
                            ui,
                            t,
                            Icon::Refresh,
                            say(lang, "header.refresh_tip"),
                            true,
                            None,
                        )
                        .clicked()
                        {
                            request_refresh = true;
                        }
                    });
                    ui.add_space(4.0);

                    // Pemilih tampilan SIMPLE | ADVANCED | RANKING.
                    if let Some(view) = view_tabs(ui, t, lang, active_view) {
                        switch_view = Some(view);
                    }
                    ui.add_space(8.0);

                    // Tombol lapor masalah (ikon bendera gaya amber garis).
                    let tip = if installed {
                        say(lang, "header.report_tip")
                    } else {
                        say(lang, "header.not_installed_tip")
                    };
                    if report_button(ui, t, tip, installed, Some(tip)).clicked() {
                        open_report = true;
                    }
                    ui.add_space(8.0);

                    widgets::status_pill(ui, t, lang, app.snapshot.as_ref());
                });
            });
        });

    if let Some(view) = switch_view {
        app.view = view;
    }
    if open_report {
        app.report_open = true;
    }
    if request_refresh {
        app.request_refresh();
    }
}

fn brand(ui: &mut Ui, t: &Tokens) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let (_, logo_rect) = ui.allocate_space(Vec2::splat(30.0));
        paint_logo(ui.painter(), logo_rect, t.amber, t.ink);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add(Label::new(
                RichText::new("open")
                    .font(theme::font_semibold(20.0))
                    .color(t.text),
            ));
            ui.add(Label::new(
                RichText::new("hop").font(theme::font(20.0)).color(t.text),
            ));
        });
        Frame::new()
            .fill(t.surface_2)
            .stroke(Stroke::new(1.0, t.border_strong))
            .corner_radius(BUTTON_RADIUS)
            .inner_margin(Margin::symmetric(6, 2))
            .show(ui, |ui| {
                ui.add(Label::new(
                    RichText::new(format!("v{APP_VERSION}"))
                        .font(theme::font_mono(11.0))
                        .color(t.text_muted),
                ));
            });
    });
}

fn paint_logo(painter: &egui::Painter, rect: Rect, amber: Color32, ink: Color32) {
    let s = rect.width() / 100.0;
    let p = |x: f32, y: f32| Pos2::new(rect.left() + x * s, rect.top() + y * s);
    // Kotak amber dengan sudut terpotong.
    let outline = vec![
        p(8.0, 1.0),
        p(92.0, 1.0),
        p(99.0, 8.0),
        p(99.0, 92.0),
        p(92.0, 99.0),
        p(8.0, 99.0),
        p(1.0, 92.0),
        p(1.0, 8.0),
    ];
    painter.add(Shape::convex_polygon(outline, amber, Stroke::NONE));
    // Batang vertikal.
    painter.rect_filled(Rect::from_min_max(p(22.0, 17.0), p(37.0, 83.0)), 0.0, ink);
    // Lengkung "h" dalam tanda tinta.
    let mut pts = Vec::new();
    pts.push(p(41.0, 41.5));
    pts.push(p(51.0, 41.5));
    for i in 1..=12 {
        let u = i as f32 / 12.0;
        let x = (1.0 - u) * (1.0 - u) * 51.0 + 2.0 * (1.0 - u) * u * 68.5 + u * u * 68.5;
        let y = (1.0 - u) * (1.0 - u) * 41.5 + 2.0 * (1.0 - u) * u * 41.5 + u * u * 59.0;
        pts.push(p(x, y));
    }
    pts.push(p(68.5, 83.0));
    painter.add(Shape::line(pts, Stroke::new(15.0 * s, ink)));
}

fn view_tip_key(view: View) -> &'static str {
    match view {
        View::Simple => "view.simple_tip",
        View::Advanced => "view.advanced_tip",
        View::Ranking => "view.ranking_tip",
    }
}

fn view_tabs(ui: &mut Ui, t: &Tokens, lang: Language, active: View) -> Option<View> {
    let font = theme::font_medium(12.5);
    let labels: Vec<String> = crate::app::ALL_VIEWS
        .iter()
        .map(|v| say(lang, v.label_key()).to_string())
        .collect();
    let widths: Vec<f32> = labels
        .iter()
        .map(|l| {
            ui.painter()
                .layout_no_wrap(l.clone(), font.clone(), t.text)
                .size()
                .x
                + 28.0
        })
        .collect();
    let total: f32 = widths.iter().sum();
    let (_, rect) = ui.allocate_space(Vec2::new(total, 34.0));
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(BUTTON_RADIUS),
        theme::mix(t.bg_deep, t.surface, 0.5),
    );
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(BUTTON_RADIUS),
        Stroke::new(1.0, t.border),
        StrokeKind::Inside,
    );
    let mut clicked = None;
    let mut x = rect.left();
    for (i, view) in crate::app::ALL_VIEWS.iter().enumerate() {
        let w = widths[i];
        let seg = Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(w, rect.height()));
        let id = ui.make_persistent_id(("view_tab", view.index()));
        let mut response = ui.interact(seg, id, Sense::click());
        let is_sel = *view == active;
        if is_sel {
            ui.painter().rect_filled(
                seg.shrink(2.0),
                CornerRadius::same(BUTTON_RADIUS),
                t.surface_3,
            );
            ui.painter().hline(
                seg.x_range().shrink(8.0),
                seg.bottom() - 1.5,
                Stroke::new(2.0, t.amber),
            );
        } else if response.hovered() {
            ui.painter().rect_filled(
                seg.shrink(2.0),
                CornerRadius::same(BUTTON_RADIUS),
                t.surface_2,
            );
        }
        if response.has_focus() {
            ui.painter().rect_stroke(
                seg.shrink(2.0),
                CornerRadius::same(BUTTON_RADIUS),
                Stroke::new(2.0, t.focus),
                StrokeKind::Inside,
            );
        }
        let fg = if is_sel {
            t.amber_text
        } else {
            t.text_secondary
        };
        let g = ui
            .painter()
            .layout_no_wrap(labels[i].clone(), font.clone(), fg);
        ui.painter().galley(
            Pos2::new(
                seg.center().x - g.size().x / 2.0,
                seg.center().y - g.size().y / 2.0,
            ),
            g,
            fg,
        );
        response.widget_info(|| {
            WidgetInfo::selected(egui::Role::RadioButton, true, is_sel, labels[i].as_str())
        });
        response = response.on_hover_text(say(lang, view_tip_key(*view)));
        if response.clicked() && !is_sel {
            clicked = Some(*view);
        }
        let _ = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        x += w;
    }
    clicked
}

fn report_button(
    ui: &mut Ui,
    t: &Tokens,
    tooltip: &str,
    enabled: bool,
    disabled_reason: Option<&str>,
) -> Response {
    let (_, outer) = ui.allocate_space(Vec2::splat(36.0));
    let rect = Rect::from_center_size(outer.center(), Vec2::splat(32.0));
    let id = report_button_id();
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let mut response = ui.interact(outer, id, sense);
    let hovered = enabled && response.hovered();
    let focused = response.has_focus();
    let fg = if enabled {
        if hovered { t.amber_hi } else { t.amber }
    } else {
        t.text_muted
    };
    let border = if enabled {
        if hovered { t.amber_hi } else { t.amber }
    } else {
        t.border
    };
    if hovered {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(BUTTON_RADIUS), t.accent_soft);
    }
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(BUTTON_RADIUS),
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    if focused {
        ui.painter().rect_stroke(
            outer.expand(1.0),
            CornerRadius::same(BUTTON_RADIUS + 1),
            Stroke::new(2.0, t.focus),
            StrokeKind::Inside,
        );
    }
    let ir = Rect::from_center_size(rect.center(), Vec2::splat(18.0));
    widgets::paint_icon(ui.painter(), ir, Icon::Flag, fg, 2.0);
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, enabled, tooltip));
    if enabled {
        response = response.on_hover_text(tooltip);
        response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    } else if let Some(reason) = disabled_reason {
        response = response.on_disabled_hover_text(reason);
    }
    response
}

fn footer(ui: &mut Ui, app: &mut ControlCenterApp, t: &Tokens, lang: Language) {
    Panel::bottom("footer")
        .exact_size(FOOTER_HEIGHT)
        .resizable(false)
        .show_separator_line(false)
        .frame(
            Frame::new()
                .fill(t.bg)
                .inner_margin(Margin::symmetric(CONTENT_PADDING as i8, 0)),
        )
        .show(ui, |ui| {
            centered_bar(ui, FOOTER_HEIGHT, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = egui::Vec2::new(6.0, 0.0);
                    widgets::icon(ui, Icon::Info, 13.0, t.dim);
                    ui.add(Label::new(
                        RichText::new(say(lang, "footer.hint"))
                            .font(theme::font(11.5))
                            .color(t.text_muted),
                    ));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add(Label::new(
                            RichText::new(say(lang, "footer.credit"))
                                .font(theme::font(11.5))
                                .color(t.text_muted),
                        ));
                        ui.add_space(12.0);
                        if widgets::button(
                            ui,
                            t,
                            widgets::Button::secondary(say(lang, "common.quit_full"))
                                .icon(Icon::Power),
                        )
                        .clicked()
                        {
                            app.quit_confirm = true;
                        }
                    });
                });
            });
        });
}

// ---------------------------------------------------------------------------
// Konten
// ---------------------------------------------------------------------------

fn content(ui: &mut Ui, app: &mut ControlCenterApp, t: &Tokens, lang: Language) {
    match app.snapshot.clone() {
        None => skeleton(ui, t),
        Some(snap) => {
            if !snap.installed {
                match app.view {
                    View::Simple => not_installed(ui, app, t),
                    View::Advanced => {
                        not_installed(ui, app, t);
                        ui.add_space(CARD_GAP);
                        settings_card::show(ui, app);
                    }
                    View::Ranking => ranking::show(ui, app),
                }
                return;
            }
            match app.view {
                View::Ranking => ranking::show(ui, app),
                View::Simple => {
                    pending_strip(ui, app, t, lang);
                    banners(ui, app, t, lang);
                    simple::show(ui, app, t, &snap);
                }
                View::Advanced => {
                    pending_strip(ui, app, t, lang);
                    banners(ui, app, t, lang);
                    advanced::show(ui, app, t, &snap);
                }
            }
        }
    }
}

fn skeleton(ui: &mut Ui, t: &Tokens) {
    let (_cols, col_w) = widgets::grid_columns(ui, 2, 1);
    widgets::skeleton_card(ui, t, ui.available_width(), 150.0);
    ui.add_space(CARD_GAP);
    widgets::skeleton_card(ui, t, ui.available_width(), 100.0);
    ui.add_space(CARD_GAP);
    widgets::skeleton_card(ui, t, col_w, 180.0);
}

pub(crate) fn not_installed(ui: &mut Ui, app: &mut ControlCenterApp, t: &Tokens) {
    let lang = app.lang;
    widgets::empty_state(
        ui,
        t,
        Icon::Warning,
        say(lang, "not_installed.title"),
        say(lang, "not_installed.body"),
        |ui| {
            let cmd = say(lang, "not_installed.command");
            let copied = widgets::code_block_colored(
                ui,
                t,
                cmd,
                t.surface,
                t.surface_raised,
                Some(say(lang, "common.copy")),
            );
            if copied {
                let ctx = ui.ctx().clone();
                app.copy_text(&ctx, cmd);
            }
            ui.add_space(12.0);
            let refreshing = app.is_active(Operation::Refresh);
            if widgets::button(
                ui,
                t,
                Button::secondary(say(lang, "not_installed.check_again"))
                    .icon(Icon::Refresh)
                    .loading(refreshing),
            )
            .clicked()
            {
                app.request_refresh();
            }
        },
    );
}

fn pending_strip(ui: &mut Ui, app: &mut ControlCenterApp, t: &Tokens, lang: Language) {
    let view = app.view;
    let started: Vec<(Operation, Option<Step>, bool, bool)> = app
        .pending
        .iter()
        .filter(|p| views_for_op(p.op).contains(&view))
        .map(|p| (p.op, p.step, p.slow, p.canceling))
        .collect();
    let queued = app
        .requested
        .iter()
        .filter(|r| views_for_op(r.op).contains(&view) && !app.pending.iter().any(|p| p.op == r.op))
        .count();
    if started.is_empty() && queued == 0 {
        return;
    }
    let mut cancel_clicked = false;
    Frame::new()
        .fill(t.surface)
        .stroke(Stroke::new(1.0, t.border))
        .corner_radius(10)
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            for (op, step, slow, canceling) in &started {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                    widgets::spinner(ui, 16.0, t.accent);
                    let running = tr(lang, "op.running", &[("op", op_label(lang, *op))]);
                    ui.add(Label::new(
                        RichText::new(running)
                            .font(theme::font_medium(14.0))
                            .color(t.text),
                    ));
                    if let Some(step) = step {
                        let step_text = tr(lang, "op.step", &[("step", say(lang, step.key()))]);
                        ui.add(Label::new(
                            RichText::new(step_text)
                                .font(theme::font(12.0))
                                .color(t.text_muted),
                        ));
                    }
                });
                if *op == Operation::Hop && *slow {
                    ui.add_space(8.0);
                    Frame::new()
                        .fill(t.warning_soft)
                        .stroke(Stroke::new(1.0, t.warning))
                        .corner_radius(6)
                        .inner_margin(Margin::symmetric(12, 10))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal_wrapped(|ui| {
                                widgets::icon(ui, Icon::Warning, 16.0, t.warning_text);
                                ui.add(
                                    Label::new(
                                        RichText::new(say(lang, "op.hop_slow"))
                                            .font(theme::font_medium(13.0))
                                            .color(t.warning_text),
                                    )
                                    .wrap(),
                                );
                            });
                            ui.add(
                                Label::new(
                                    RichText::new(say(lang, "op.hop_cancel_warn"))
                                        .font(theme::font(12.0))
                                        .color(t.warning_text),
                                )
                                .wrap(),
                            );
                            ui.add_space(8.0);
                            let label = if *canceling {
                                say(lang, "op.canceling")
                            } else {
                                say(lang, "op.cancel")
                            };
                            let reason = say(lang, "op.canceling");
                            if widgets::button(
                                ui,
                                t,
                                Button::secondary(label)
                                    .icon(Icon::Close)
                                    .enabled(!*canceling, Some(reason))
                                    .loading(*canceling),
                            )
                            .clicked()
                            {
                                cancel_clicked = true;
                            }
                        });
                }
                ui.add_space(6.0);
            }
            if queued > 0 {
                ui.horizontal(|ui| {
                    widgets::icon(ui, Icon::Clock, 14.0, t.text_muted);
                    let text = tr(lang, "op.queued", &[("count", &queued.to_string())]);
                    widgets::label_muted(ui, t, &text);
                });
            }
        });
    if cancel_clicked {
        app.cancel_hop();
    }
    ui.add_space(12.0);
}

fn banners(ui: &mut Ui, app: &mut ControlCenterApp, _t: &Tokens, lang: Language) {
    let view = app.view;
    let mut i = 0;
    let mut shown = false;
    while i < app.banners.len() {
        if !app.banners[i].views.contains(&view) {
            i += 1;
            continue;
        }
        let id = app.banners[i].id;
        let tokens = app.tokens;
        let action = {
            let data = &mut app.banners[i].data;
            widgets::banner(ui, &tokens, lang, data)
        };
        shown = true;
        if action.close {
            app.banners.retain(|b| b.id != id);
            continue;
        }
        if let Some(text) = action.copied {
            let ctx = ui.ctx().clone();
            app.copy_text(&ctx, &text);
        }
        ui.add_space(8.0);
        i += 1;
    }
    if shown {
        ui.add_space(4.0);
    }
}

// ---------------------------------------------------------------------------
// Toast dan modal konfirmasi
// ---------------------------------------------------------------------------

fn toasts(ui: &mut Ui, app: &ControlCenterApp, t: &Tokens) {
    if app.toasts.is_empty() {
        return;
    }
    let ctx = ui.ctx().clone();
    let now = app.now;
    Area::new(Id::unique("toasts_overlay"))
        .anchor(Align2::RIGHT_BOTTOM, Vec2::new(-24.0, -24.0))
        .order(Order::Foreground)
        .interactable(false)
        .show(&ctx, |ui| {
            ui.set_width(360.0);
            ui.vertical(|ui| {
                for toast in &app.toasts {
                    let age = (now - toast.born) as f32;
                    let fade_in = (age / 0.2).clamp(0.0, 1.0);
                    let fade_out = ((TOAST_SECS as f32 - age) / 0.2).clamp(0.0, 1.0);
                    let opacity = fade_in.min(fade_out).clamp(0.0, 1.0);
                    if opacity <= 0.0 {
                        continue;
                    }
                    widgets::toast_card(ui, t, &toast.text, opacity);
                    ui.add_space(8.0);
                }
            });
        });
}

fn confirm_modal(ui: &mut Ui, app: &mut ControlCenterApp) {
    let Some(m) = app.modal.clone() else {
        return;
    };
    let t = app.tokens;
    let lang = app.lang;
    let ctx = ui.ctx().clone();
    let modal_id = Id::unique(("confirm_modal", m.kind as u8));
    let cancel_id = Id::unique("confirm_modal_cancel");
    let confirm_id = Id::unique("confirm_modal_confirm");
    let frame = Frame::new()
        .fill(t.surface)
        .stroke(Stroke::new(1.0, t.border))
        .corner_radius(12)
        .inner_margin(Margin::same(24))
        .shadow(t.shadow_card());
    let title = say(lang, m.kind.title_key());
    let body = say(lang, m.kind.body_key());
    let note = say(lang, m.kind.note_key());
    let confirm_label = say(lang, m.kind.confirm_key());
    let cancel_label = say(lang, "common.cancel");
    let mut cancel_clicked = false;
    let mut confirm_clicked = false;
    let resp = Modal::new(modal_id)
        .frame(frame)
        .backdrop_color(t.overlay)
        .show(&ctx, |ui| {
            ui.set_width(460.0);
            ui.add(
                Label::new(
                    RichText::new(title)
                        .font(theme::font_semibold(18.0))
                        .color(t.text),
                )
                .wrap(),
            );
            ui.add_space(10.0);
            ui.add(
                Label::new(
                    RichText::new(body)
                        .font(theme::font(14.0))
                        .color(t.text_secondary),
                )
                .wrap(),
            );
            ui.add_space(14.0);
            Frame::new()
                .fill(t.surface_raised)
                .stroke(Stroke::new(1.0, t.border))
                .corner_radius(6)
                .inner_margin(Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        widgets::icon(
                            ui,
                            if matches!(
                                m.kind,
                                ModalKind::Hop
                                    | ModalKind::RepairAll
                                    | ModalKind::RestartKeeper
                                    | ModalKind::RestartGuard
                                    | ModalKind::StopKeeper
                                    | ModalKind::StopGuard
                                    | ModalKind::StopTor
                            ) {
                                Icon::Lock
                            } else {
                                Icon::Info
                            },
                            16.0,
                            t.text_muted,
                        );
                        ui.add(
                            Label::new(
                                RichText::new(note)
                                    .font(theme::font(13.0))
                                    .color(t.text_secondary),
                            )
                            .wrap(),
                        );
                    });
                });
            ui.add_space(20.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let confirm_resp =
                    widgets::button(ui, &t, Button::danger(confirm_label).id(confirm_id));
                if confirm_resp.clicked() {
                    confirm_clicked = true;
                }
                ui.add_space(8.0);
                let cancel_resp =
                    widgets::button(ui, &t, Button::secondary(cancel_label).id(cancel_id));
                if cancel_resp.clicked() {
                    cancel_clicked = true;
                }
                if !m.focus_initialized {
                    cancel_resp.request_focus();
                }
            });
        });
    if !m.focus_initialized
        && let Some(state) = app.modal.as_mut()
    {
        state.focus_initialized = true;
    }
    let dismissed = resp.should_close() || resp.backdrop_response.clicked();
    if dismissed || cancel_clicked {
        app.modal = None;
        return;
    }
    if confirm_clicked {
        app.modal = None;
        match m.kind.operation() {
            Some(op) => app.submit(op, None),
            None => {
                // Quit: hentikan program sepenuhnya (keluar dari aplikasi).
                app.request_quit(&ctx);
            }
        }
    }
}

pub(crate) fn card_title(ui: &mut Ui, t: &Tokens, text: &str) {
    ui.add(
        Label::new(
            RichText::new(text)
                .font(theme::font_semibold(16.0))
                .color(t.text),
        )
        .wrap(),
    );
}

#[allow(dead_code)]
fn _keep_health(_: Health) {}
