//! Tampilan ADVANCED: kartu berurutan Perlindungan, Aktivitas, Jenis
//! koneksi, Alat perbaikan, dan Aplikasi openhop.

use crate::app::ControlCenterApp;
use crate::model::Snapshot;
use crate::ui::theme::{CARD_GAP, Tokens};
use crate::ui::{activity, connection, ranking, repair, settings_card, simple};
use egui::Ui;

pub fn show(ui: &mut Ui, app: &mut ControlCenterApp, t: &Tokens, snap: &Snapshot) {
    simple::protection_card(ui, app, t, snap);
    ui.add_space(CARD_GAP);
    activity::show(ui, app, t, snap);
    ui.add_space(CARD_GAP);
    connection::show(ui, app, t, snap);
    ui.add_space(CARD_GAP);
    repair::show(ui, app, t, snap);
    ui.add_space(CARD_GAP);
    settings_card::show(ui, app);
    ui.add_space(CARD_GAP);
    ranking::show(ui, app);
    ui.add_space(8.0);
}
