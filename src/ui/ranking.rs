//! Tampilan RANKING: penjelasan mengapa ranking tidak tersedia di Linux.

use crate::app::ControlCenterApp;
use crate::i18n::t as say;
use crate::ui::theme;
use crate::ui::widgets::{self, BadgeKind, Icon, card_frame};
use egui::{Align, Label, Layout, RichText, Ui};

pub fn show(ui: &mut Ui, app: &mut ControlCenterApp) {
    let t = app.tokens;
    let lang = app.lang;
    widgets::empty_state(
        ui,
        &t,
        Icon::Ranking,
        say(lang, "ranking.title"),
        say(lang, "ranking.body"),
        |ui| {
            let points = [
                say(lang, "ranking.point_account"),
                say(lang, "ranking.point_online"),
                say(lang, "ranking.point_clean"),
            ];
            ui.vertical(|ui| {
                ui.set_max_width(460.0);
                for point in points {
                    card_frame(&t).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            widgets::icon(ui, Icon::Info, 16.0, t.text_muted);
                            ui.add(
                                Label::new(
                                    RichText::new(point).font(theme::font(14.0)).color(t.text),
                                )
                                .wrap(),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                widgets::badge(
                                    ui,
                                    &t,
                                    BadgeKind::Neutral,
                                    say(lang, "ranking.unavailable"),
                                    None,
                                );
                            });
                        });
                    });
                    ui.add_space(8.0);
                }
            });
        },
    );
    ui.add_space(8.0);
}
