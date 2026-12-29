//! Komponen visual bersama: ikon vektor, tombol, kartu, badge, banner, field,
//! toggle, slider, segmented control, skeleton, empty state, toast.

use crate::i18n::t as say;
use crate::model::Snapshot;
use crate::model::{Health, Language};
use crate::ui::theme::{self, BUTTON_RADIUS, CARD_GAP, CARD_RADIUS, CONTROL_HEIGHT, Tokens};
use egui::{
    Align2, Color32, CornerRadius, FontId, Frame, Id, Label, Layout, Margin, Pos2, Rect, Response,
    RichText, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo,
};

pub use crate::ui::icons::{Icon, icon, paint_icon, paint_spinner, spinner};

// ---------------------------------------------------------------------------
// Tombol
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonKind {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

#[derive(Clone, Debug)]
pub struct Button<'a> {
    pub label: &'a str,
    pub icon: Option<Icon>,
    pub kind: ButtonKind,
    pub enabled: bool,
    pub disabled_reason: Option<&'a str>,
    pub loading: bool,
    pub tooltip: Option<&'a str>,
    pub width: Option<f32>,
    pub full_width: bool,
    pub id: Option<Id>,
    pub accessible_label: Option<&'a str>,
}

impl<'a> Button<'a> {
    pub fn new(label: &'a str, kind: ButtonKind) -> Self {
        Self {
            label,
            icon: None,
            kind,
            enabled: true,
            disabled_reason: None,
            loading: false,
            tooltip: None,
            width: None,
            full_width: false,
            id: None,
            accessible_label: None,
        }
    }

    pub fn primary(label: &'a str) -> Self {
        Self::new(label, ButtonKind::Primary)
    }

    pub fn secondary(label: &'a str) -> Self {
        Self::new(label, ButtonKind::Secondary)
    }

    pub fn ghost(label: &'a str) -> Self {
        Self::new(label, ButtonKind::Ghost)
    }

    pub fn danger(label: &'a str) -> Self {
        Self::new(label, ButtonKind::Danger)
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn enabled(mut self, enabled: bool, reason: Option<&'a str>) -> Self {
        self.enabled = enabled;
        self.disabled_reason = if enabled { None } else { reason };
        self
    }

    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    pub fn tooltip(mut self, text: &'a str) -> Self {
        self.tooltip = Some(text);
        self
    }

    #[allow(dead_code)]
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    #[allow(dead_code)]
    pub fn full_width(mut self) -> Self {
        self.full_width = true;
        self
    }

    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }
}

fn button_colors(
    t: &Tokens,
    kind: ButtonKind,
    enabled: bool,
    hovered: f32,
    active: bool,
) -> (Color32, Color32, Color32) {
    if !enabled {
        let bg = match kind {
            ButtonKind::Primary | ButtonKind::Danger => t.surface_raised,
            ButtonKind::Secondary => t.surface,
            ButtonKind::Ghost => Color32::TRANSPARENT,
        };
        let border = match kind {
            ButtonKind::Secondary => t.border,
            ButtonKind::Primary | ButtonKind::Danger => t.border,
            ButtonKind::Ghost => Color32::TRANSPARENT,
        };
        return (bg, t.text_muted, border);
    }
    match kind {
        ButtonKind::Primary => {
            let base = if active {
                theme::mix(t.accent_hover, Color32::BLACK, 0.12)
            } else {
                theme::mix(t.accent, t.accent_hover, hovered)
            };
            (base, t.on_accent, Color32::TRANSPARENT)
        }
        ButtonKind::Danger => {
            let base = if active {
                theme::mix(t.danger_solid_hover, Color32::BLACK, 0.12)
            } else {
                theme::mix(t.danger_solid, t.danger_solid_hover, hovered)
            };
            (base, t.on_accent, Color32::TRANSPARENT)
        }
        ButtonKind::Secondary => {
            let bg = theme::mix(
                t.surface,
                t.surface_raised,
                hovered.max(if active { 1.0 } else { 0.0 }),
            );
            let border = if active { t.accent } else { t.control_border };
            (bg, t.text, border)
        }
        ButtonKind::Ghost => {
            let bg = if active {
                theme::mix(t.surface_raised, t.control_border, 0.35)
            } else {
                theme::mix(Color32::TRANSPARENT, t.surface_raised, hovered)
            };
            (
                bg,
                if hovered > 0.5 {
                    t.text
                } else {
                    t.text_secondary
                },
                Color32::TRANSPARENT,
            )
        }
    }
}

/// Tombol kustom dengan state hover/active/focus/disabled/loading.
pub fn button(ui: &mut Ui, t: &Tokens, b: Button<'_>) -> Response {
    let enabled = b.enabled && !b.loading;
    let font = theme::font_medium(14.0);
    let galley = ui
        .painter()
        .layout_no_wrap(b.label.to_string(), font.clone(), t.text);
    let text_w = if b.label.is_empty() {
        0.0
    } else {
        galley.size().x
    };
    let has_leading = b.icon.is_some() || b.loading;
    let gap = if has_leading && !b.label.is_empty() {
        8.0
    } else {
        0.0
    };
    let pad_x = if b.kind == ButtonKind::Ghost {
        10.0
    } else {
        14.0
    };
    let natural_w = text_w + pad_x * 2.0 + if has_leading { 16.0 + gap } else { 0.0 };
    let width = if b.full_width {
        ui.available_width()
    } else {
        b.width.unwrap_or(natural_w)
    };
    let height = CONTROL_HEIGHT;
    let (auto_id, rect) = ui.allocate_space(Vec2::new(width, height));
    let id = b.id.unwrap_or(auto_id);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let mut response = ui.interact(rect, id, sense);
    let hovered = enabled && response.hovered();
    let active = enabled && response.is_pointer_button_down_on();
    let focused = response.has_focus();
    let anim = ui.ctx().global_style().animation_time > 0.0;
    let h = theme::hover_t(ui.ctx(), id.with("hov"), hovered, anim);
    let (bg, fg, border) = button_colors(t, b.kind, enabled, h, active);

    if bg != Color32::TRANSPARENT {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(BUTTON_RADIUS), bg);
    }
    if border != Color32::TRANSPARENT {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(BUTTON_RADIUS),
            Stroke::new(1.0, border),
            StrokeKind::Inside,
        );
    }
    if focused {
        ui.painter().rect_stroke(
            rect.expand(2.0),
            CornerRadius::same(BUTTON_RADIUS + 2),
            Stroke::new(2.0, t.focus),
            StrokeKind::Inside,
        );
    }

    let content_w = text_w + if has_leading { 16.0 + gap } else { 0.0 };
    let mut x = if b.full_width || b.width.is_some() {
        rect.center().x - content_w / 2.0
    } else {
        rect.min.x + pad_x
    };
    let cy = rect.center().y;
    if b.loading {
        let sp = Rect::from_center_size(Pos2::new(x + 8.0, cy), Vec2::splat(16.0));
        paint_spinner(ui, sp, fg);
        x += 16.0 + gap;
    } else if let Some(ic) = b.icon {
        let ir = Rect::from_center_size(Pos2::new(x + 8.0, cy), Vec2::splat(16.0));
        paint_icon(ui.painter(), ir, ic, fg, 2.0);
        x += 16.0 + gap;
    }
    if !b.label.is_empty() {
        let galley = ui.painter().layout_no_wrap(b.label.to_string(), font, fg);
        let pos = Pos2::new(x, cy - galley.size().y / 2.0);
        ui.painter().galley(pos, galley, fg);
    }

    let acc_label = b.accessible_label.unwrap_or(b.label);
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, enabled, acc_label));
    if hovered {
        response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    if !enabled && !b.loading {
        if let Some(reason) = b.disabled_reason {
            response = response.on_disabled_hover_text(reason);
        }
    } else if b.loading {
        response = response.on_disabled_hover_text(b.tooltip.unwrap_or(b.label));
    } else if let Some(tip) = b.tooltip {
        response = response.on_hover_text(tip);
    }
    response
}

/// Tombol ikon 32x32 px dengan area klik efektif minimal 36x36 px (padding
/// transparan di sekitar). Nama aksesibel wajib diisi lewat `tooltip`.
pub fn icon_button(
    ui: &mut Ui,
    t: &Tokens,
    icon: Icon,
    tooltip: &str,
    enabled: bool,
    disabled_reason: Option<&str>,
) -> Response {
    let (auto_id, outer) = ui.allocate_space(Vec2::splat(36.0));
    let rect = Rect::from_center_size(outer.center(), Vec2::splat(32.0));
    let id = auto_id;
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let mut response = ui.interact(outer, id, sense);
    let hovered = enabled && response.hovered();
    let active = enabled && response.is_pointer_button_down_on();
    let focused = response.has_focus();
    let anim = ui.ctx().global_style().animation_time > 0.0;
    let h = theme::hover_t(ui.ctx(), id.with("hov"), hovered, anim);
    let fg = if enabled {
        t.text_secondary
    } else {
        t.text_muted
    };
    let fg = if enabled && h > 0.0 {
        theme::mix(fg, t.text, h)
    } else {
        fg
    };
    if hovered || active {
        let bg = if active {
            t.control_border
        } else {
            theme::mix(t.surface, t.surface_raised, h)
        };
        ui.painter()
            .rect_filled(rect, CornerRadius::same(BUTTON_RADIUS), bg);
    }
    if focused {
        ui.painter().rect_stroke(
            outer.expand(1.0),
            CornerRadius::same(BUTTON_RADIUS + 1),
            Stroke::new(2.0, t.focus),
            StrokeKind::Inside,
        );
    }
    let ir = Rect::from_center_size(rect.center(), Vec2::splat(18.0));
    paint_icon(ui.painter(), ir, icon, fg, 2.0);
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, enabled, tooltip));
    if enabled {
        response = response.on_hover_text(tooltip);
    } else if let Some(reason) = disabled_reason {
        response = response.on_disabled_hover_text(reason);
    } else {
        response = response.on_disabled_hover_text(tooltip);
    }
    response
}

// ---------------------------------------------------------------------------
// Kartu, judul, teks
// ---------------------------------------------------------------------------

pub fn card_frame(t: &Tokens) -> Frame {
    chamfer_card_frame(t)
}

/// Bingkai kartu gaya Windows: radius 4 px, garis 1 px, gradien vertikal tipis.
pub fn chamfer_card_frame(t: &Tokens) -> Frame {
    Frame::new()
        .fill(theme::mix(t.surface_2, t.surface, 0.55))
        .stroke(Stroke::new(1.0, t.border))
        .corner_radius(CARD_RADIUS)
        .inner_margin(Margin::same(20))
}

/// Kartu chamfer: radius 4 px, border 1 px, latar `surface` bergradien tipis.
pub fn chamfer_card<R>(ui: &mut Ui, t: &Tokens, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    chamfer_card_frame(t).show(ui, add_contents).inner
}

/// Kartu dengan padding 20 px, latar `surface`, border 1 px, radius 10 px.
pub fn card<R>(ui: &mut Ui, t: &Tokens, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    card_frame(t).show(ui, add_contents).inner
}

/// Kartu polos dalam ukuran tetap (dipakai untuk grid dua kolom).
#[allow(dead_code)]
pub fn card_sized<R>(
    ui: &mut Ui,
    t: &Tokens,
    width: f32,
    min_height: f32,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> R {
    ui.allocate_ui_with_layout(
        Vec2::new(width, min_height),
        Layout::top_down(egui::Align::LEFT),
        |ui| {
            ui.set_min_width(width);
            card_frame(t)
                .show(ui, |ui| {
                    ui.set_min_width(width - 42.0);
                    ui.set_min_height(min_height - 42.0);
                    add_contents(ui)
                })
                .inner
        },
    )
    .inner
}

/// Hitung lebar kolom untuk grid kartu: 2 kolom bila lebar jendela >= 1040 px,
/// selain itu 1 kolom. Mengembalikan (jumlah_kolom, lebar_kolom).
pub fn grid_columns(ui: &Ui, columns_wide: usize, columns_narrow: usize) -> (usize, f32) {
    let window_w = ui.ctx().content_rect().width();
    let wide = window_w >= theme::WIDE_BREAKPOINT;
    let cols = if wide { columns_wide } else { columns_narrow };
    let avail = ui.available_width();
    let total_gap = CARD_GAP * (cols.saturating_sub(1)) as f32;
    let col_w = ((avail - total_gap) / cols as f32).max(80.0);
    (cols, col_w)
}

#[allow(dead_code)]
pub fn label_body(ui: &mut Ui, t: &Tokens, text: &str) -> Response {
    ui.add(Label::new(
        RichText::new(text).font(theme::font(14.0)).color(t.text),
    ))
}

pub fn label_secondary(ui: &mut Ui, t: &Tokens, text: &str) -> Response {
    ui.add(
        Label::new(
            RichText::new(text)
                .font(theme::font(14.0))
                .color(t.text_secondary),
        )
        .wrap(),
    )
}

pub fn label_muted(ui: &mut Ui, t: &Tokens, text: &str) -> Response {
    ui.add(
        Label::new(
            RichText::new(text)
                .font(theme::font(12.0))
                .color(t.text_muted),
        )
        .wrap(),
    )
}

pub fn label_meta(ui: &mut Ui, t: &Tokens, text: &str) -> Response {
    ui.add(Label::new(
        RichText::new(text)
            .font(theme::font(12.0))
            .color(t.text_muted),
    ))
}

#[allow(dead_code)]
pub fn section_title(ui: &mut Ui, t: &Tokens, text: &str) -> Response {
    ui.add(Label::new(
        RichText::new(text)
            .font(theme::font_semibold(16.0))
            .color(t.text),
    ))
}

#[allow(dead_code)]
pub fn small_heading(ui: &mut Ui, t: &Tokens, text: &str) -> Response {
    ui.add(Label::new(
        RichText::new(text)
            .font(theme::font_semibold(14.0))
            .color(t.text),
    ))
}

pub fn value_mono(ui: &mut Ui, t: &Tokens, text: &str, size: f32) -> Response {
    ui.add(Label::new(
        RichText::new(text)
            .font(theme::font_mono(size))
            .color(t.text),
    ))
}

/// Baris label kiri dan nilai kanan (untuk kartu detail).
pub fn kv_row(ui: &mut Ui, t: &Tokens, label: &str, value: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.add(
            Label::new(
                RichText::new(label)
                    .font(theme::font(13.0))
                    .color(t.text_muted),
            )
            .wrap(),
        );
        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
            value(ui);
        });
    });
}

// ---------------------------------------------------------------------------
// Badge dan status
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadgeKind {
    Success,
    Warning,
    Danger,
    Neutral,
    Accent,
}

pub fn badge_colors(t: &Tokens, kind: BadgeKind) -> (Color32, Color32, Color32) {
    match kind {
        BadgeKind::Success => (t.success_soft, t.success_text, t.success),
        BadgeKind::Warning => (t.warning_soft, t.warning_text, t.warning),
        BadgeKind::Danger => (t.danger_soft, t.danger_text, t.danger),
        BadgeKind::Neutral => (t.surface_raised, t.text_secondary, t.text_muted),
        BadgeKind::Accent => (t.accent_soft, t.accent_text, t.accent),
    }
}

pub fn badge(
    ui: &mut Ui,
    t: &Tokens,
    kind: BadgeKind,
    label: &str,
    icon: Option<Icon>,
) -> Response {
    let (bg, fg, _) = badge_colors(t, kind);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), theme::font_medium(12.0), fg);
    let has_icon = icon.is_some();
    let gap = if has_icon { 6.0 } else { 0.0 };
    let w = galley.size().x + 18.0 + if has_icon { 12.0 + gap } else { 0.0 };
    let h = 24.0;
    let (id, rect) = ui.allocate_space(Vec2::new(w, h));
    let response = ui.interact(rect, id, Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(BUTTON_RADIUS), bg);
    let cy = rect.center().y;
    let mut x = rect.min.x + 9.0;
    if let Some(ic) = icon {
        let ir = Rect::from_center_size(Pos2::new(x + 6.0, cy), Vec2::splat(12.0));
        paint_icon(ui.painter(), ir, ic, fg, 2.2);
        x += 12.0 + gap;
    }
    ui.painter()
        .galley(Pos2::new(x, cy - galley.size().y / 2.0), galley, fg);
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Label, true, label));
    response
}

/// Warna dan ikon untuk status kesehatan.
pub fn health_style(t: &Tokens, health: Health) -> (Color32, Color32, Color32, Icon) {
    match health {
        Health::Healthy => (t.success_soft, t.success_text, t.success, Icon::Check),
        Health::Warning => (t.warning_soft, t.warning_text, t.warning, Icon::Warning),
        Health::Critical => (t.danger_soft, t.danger_text, t.danger, Icon::Error),
    }
}

pub fn health_dot_color(t: &Tokens, health: Option<Health>) -> Color32 {
    match health {
        Some(Health::Healthy) => t.success,
        Some(Health::Warning) => t.warning,
        Some(Health::Critical) => t.danger,
        None => t.text_muted,
    }
}

pub fn health_key(health: Option<Health>) -> &'static str {
    match health {
        Some(Health::Healthy) => "health.healthy",
        Some(Health::Warning) => "health.warning",
        Some(Health::Critical) => "health.critical",
        None => "health.unknown",
    }
}

/// Label pil status mengikuti mode dan kesehatan.
pub fn status_label(t: &Tokens, lang: Language, snap: Option<&Snapshot>) -> String {
    let _ = t;
    let Some(snap) = snap else {
        return say(lang, "status.checking").to_string();
    };
    match snap.health() {
        Health::Healthy => match snap.egress.mode {
            crate::model::EgressMode::Warp => {
                if matches!(snap.connection.mode, crate::model::ConnectionMode::Tunnel) {
                    say(lang, "status.warp_pc").to_string()
                } else {
                    say(lang, "status.warp_opencode").to_string()
                }
            }
            crate::model::EgressMode::Tor => say(lang, "status.tor").to_string(),
            crate::model::EgressMode::Custom => {
                let proxy = snap
                    .egress
                    .custom
                    .label
                    .clone()
                    .unwrap_or_else(|| say(lang, "conn.custom_none").to_string());
                crate::i18n::tr(lang, "status.custom", &[("proxy", &proxy)])
            }
        },
        Health::Warning => say(lang, "health.warning").to_string(),
        Health::Critical => say(lang, "health.critical").to_string(),
    }
}

/// Status pill di bilah atas: titik + label; warna mengikuti `Health`.
pub fn status_pill(ui: &mut Ui, t: &Tokens, lang: Language, snap: Option<&Snapshot>) -> Response {
    let health = snap.map(Snapshot::health);
    let label = status_label(t, lang, snap);
    let (bg, fg, border, dot) = match health {
        Some(Health::Healthy) => (
            theme::mix(t.surface, t.ok, 0.16),
            t.ok_text,
            theme::mix(t.surface, t.ok, 0.45),
            t.ok,
        ),
        Some(Health::Warning) => (
            theme::mix(t.surface, t.warn, 0.16),
            t.warn_text,
            theme::mix(t.surface, t.warn, 0.45),
            t.warn,
        ),
        Some(Health::Critical) => (
            theme::mix(t.surface, t.bad, 0.18),
            t.bad_text,
            theme::mix(t.surface, t.bad, 0.5),
            t.bad,
        ),
        None => (
            theme::mix(t.surface, t.info, 0.14),
            t.info_text,
            theme::mix(t.surface, t.info, 0.42),
            t.info,
        ),
    };
    let galley = ui
        .painter()
        .layout_no_wrap(label.clone(), theme::font_medium(12.5), fg);
    let w = galley.size().x + 34.0;
    let (id, rect) = ui.allocate_space(Vec2::new(w, 32.0));
    let response = ui.interact(rect, id, Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(16), bg);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(16),
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    let cy = rect.center().y;
    if health.is_none() {
        paint_spinner(
            ui,
            Rect::from_center_size(Pos2::new(rect.min.x + 17.0, cy), Vec2::splat(12.0)),
            fg,
        );
    } else {
        ui.painter()
            .circle_filled(Pos2::new(rect.min.x + 17.0, cy), 3.5, dot);
    }
    ui.painter().galley(
        Pos2::new(rect.min.x + 27.0, cy - galley.size().y / 2.0),
        galley,
        fg,
    );
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Label, true, label.as_str()));
    response
}

// ---------------------------------------------------------------------------
// Banner dan toast
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BannerKind {
    Warning,
    Error,
    #[allow(dead_code)]
    Info,
}

#[derive(Clone, Debug)]
pub struct BannerData {
    pub kind: BannerKind,
    pub title: String,
    pub hint: Option<String>,
    pub detail: Option<String>,
    pub manual: Option<String>,
    pub detail_open: bool,
}

#[derive(Clone, Debug, Default)]
pub struct BannerAction {
    pub close: bool,
    pub copied: Option<String>,
}

/// Banner persisten dengan detail teknis, salin, dan tutup.
pub fn banner(ui: &mut Ui, t: &Tokens, lang: Language, b: &mut BannerData) -> BannerAction {
    let mut action = BannerAction::default();
    let (bg, fg, border) = match b.kind {
        BannerKind::Warning => (t.warning_soft, t.warning_text, t.warning),
        BannerKind::Error => (t.danger_soft, t.danger_text, t.danger),
        BannerKind::Info => (t.accent_soft, t.accent_text, t.accent),
    };
    let icon = match b.kind {
        BannerKind::Warning => Icon::Warning,
        BannerKind::Error => Icon::Error,
        BannerKind::Info => Icon::Info,
    };
    let frame = Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(CARD_RADIUS)
        .inner_margin(Margin::same(14));
    frame.show(ui, |ui| {
        // Baris judul: ikon, judul, tombol aksi di kanan.
        ui.horizontal(|ui| {
            let ir = Rect::from_center_size(
                Pos2::new(ui.cursor().min.x + 9.0, ui.cursor().min.y + 10.0),
                Vec2::splat(18.0),
            );
            ui.allocate_space(Vec2::new(18.0, 20.0));
            paint_icon(ui.painter(), ir, icon, fg, 2.0);
            ui.add(
                Label::new(
                    RichText::new(&b.title)
                        .font(theme::font_semibold(14.0))
                        .color(fg),
                )
                .wrap(),
            );
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_button(ui, t, Icon::Close, say(lang, "common.close"), true, None).clicked()
                {
                    action.close = true;
                }
                if let Some(detail) = &b.detail {
                    let copy_text = match &b.manual {
                        Some(m) => format!("{}\n{}\n\n{}", b.title, detail, m),
                        None => format!("{}\n{}", b.title, detail),
                    };
                    let lbl = say(lang, "common.copy_detail");
                    if button(
                        ui,
                        t,
                        Button::ghost(lbl)
                            .icon(Icon::Copy)
                            .id(ui.make_persistent_id("banner_copy_detail")),
                    )
                    .clicked()
                    {
                        action.copied = Some(copy_text);
                    }
                }
            });
        });
        if let Some(hint) = &b.hint {
            ui.add(Label::new(RichText::new(hint).font(theme::font(13.0)).color(fg)).wrap());
        }
        if let Some(manual) = &b.manual {
            ui.add_space(4.0);
            if code_block_colored(
                ui,
                t,
                manual,
                bg,
                t.surface,
                Some(say(lang, "common.manual_copy")),
            ) {
                action.copied = Some(manual.clone());
            }
        }
        if let Some(detail) = &b.detail {
            let toggle_label = if b.detail_open {
                say(lang, "common.hide_detail")
            } else {
                say(lang, "common.detail")
            };
            if button(
                ui,
                t,
                Button::ghost(toggle_label).id(ui.make_persistent_id("banner_toggle_detail")),
            )
            .clicked()
            {
                b.detail_open = !b.detail_open;
            }
            if b.detail_open {
                let block = Frame::new()
                    .fill(t.surface)
                    .stroke(Stroke::new(1.0, t.border))
                    .corner_radius(BUTTON_RADIUS)
                    .inner_margin(Margin::same(10));
                block.show(ui, |ui| {
                    ui.set_max_width(ui.available_width());
                    egui::ScrollArea::both()
                        .id_salt("banner_detail_scroll")
                        .max_height(180.0)
                        .show(ui, |ui| {
                            ui.add(
                                Label::new(
                                    RichText::new(detail)
                                        .font(theme::font_mono(12.0))
                                        .color(t.text),
                                )
                                .wrap(),
                            );
                        });
                });
            }
        }
    });
    action
}

/// Kotak kode monospace dengan tombol salin opsional. Mengembalikan true bila
/// tombol salin ditekan.
pub fn code_block_colored(
    ui: &mut Ui,
    t: &Tokens,
    text: &str,
    container_bg: Color32,
    code_bg: Color32,
    copy_label: Option<&str>,
) -> bool {
    let _ = container_bg;
    let mut copied = false;
    Frame::new()
        .fill(code_bg)
        .stroke(Stroke::new(1.0, t.border))
        .corner_radius(BUTTON_RADIUS)
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            ui.set_max_width(ui.available_width());
            if let Some(label) = copy_label {
                ui.with_layout(Layout::right_to_left(egui::Align::TOP), |ui| {
                    if button(
                        ui,
                        t,
                        Button::secondary(label)
                            .icon(Icon::Copy)
                            .id(ui.make_persistent_id("code_copy")),
                    )
                    .clicked()
                    {
                        copied = true;
                    }
                    ui.with_layout(Layout::top_down(egui::Align::LEFT), |ui| {
                        ui.add(
                            Label::new(
                                RichText::new(text)
                                    .font(theme::font_mono(12.0))
                                    .color(t.text),
                            )
                            .wrap(),
                        );
                    });
                });
            } else {
                ui.add(
                    Label::new(
                        RichText::new(text)
                            .font(theme::font_mono(12.0))
                            .color(t.text),
                    )
                    .wrap(),
                );
            }
        });
    copied
}

/// Toast di kanan bawah. `opacity` 0..=1.
pub fn toast_card(ui: &mut Ui, t: &Tokens, text: &str, opacity: f32) {
    let frame = Frame::new()
        .fill(t.surface)
        .stroke(Stroke::new(1.0, t.border))
        .corner_radius(CARD_RADIUS)
        .inner_margin(Margin::symmetric(16, 12))
        .shadow(t.shadow_card());
    ui.set_opacity(opacity.clamp(0.0, 1.0));
    frame.show(ui, |ui| {
        ui.horizontal(|ui| {
            let ir = Rect::from_center_size(
                Pos2::new(ui.cursor().min.x + 9.0, ui.cursor().min.y + 10.0),
                Vec2::splat(18.0),
            );
            ui.allocate_space(Vec2::new(18.0, 20.0));
            paint_icon(ui.painter(), ir, Icon::Check, t.success, 2.0);
            ui.add(
                Label::new(
                    RichText::new(text)
                        .font(theme::font_medium(14.0))
                        .color(t.text),
                )
                .wrap(),
            );
        });
    });
    ui.set_opacity(1.0);
}

// ---------------------------------------------------------------------------
// Field, toggle, slider, segmented control
// ---------------------------------------------------------------------------

/// Input teks satu baris setinggi 36 px dengan border, error, dan focus ring.
pub fn text_field(
    ui: &mut Ui,
    t: &Tokens,
    id_salt: &str,
    value: &mut String,
    placeholder: &str,
    has_error: bool,
    enabled: bool,
) -> Response {
    let id = ui.make_persistent_id(("text_field", id_salt));
    let focused = ui.memory(|m| m.has_focus(id));
    let border = if has_error {
        t.danger
    } else if focused {
        t.accent
    } else {
        t.control_border
    };
    let width = ui.available_width().max(80.0);
    let frame = Frame::new()
        .fill(if enabled { t.surface } else { t.surface_raised })
        .stroke(Stroke::new(1.0, border))
        .corner_radius(BUTTON_RADIUS)
        .inner_margin(Margin::symmetric(12, 9));
    let mut edit = egui::TextEdit::singleline(value)
        .id(id)
        .frame(frame)
        .font(theme::font(14.0))
        .text_color(if enabled { t.text } else { t.text_muted })
        .hint_text(
            RichText::new(placeholder)
                .font(theme::font(14.0))
                .color(t.text_muted),
        )
        .desired_width(f32::INFINITY)
        .min_size(Vec2::new(width, CONTROL_HEIGHT))
        .interactive(enabled);
    if enabled {
        edit = edit.return_key(None);
    }
    let response = ui.add(edit);
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect.expand(2.0),
            CornerRadius::same(8),
            Stroke::new(2.0, t.focus),
            StrokeKind::Inside,
        );
    }
    response
}

pub fn field_label(ui: &mut Ui, t: &Tokens, text: &str) -> Response {
    ui.add(
        Label::new(
            RichText::new(text)
                .font(theme::font_medium(13.0))
                .color(t.text),
        )
        .wrap(),
    )
}

pub fn field_error(ui: &mut Ui, t: &Tokens, text: &str) {
    ui.add(
        Label::new(
            RichText::new(text)
                .font(theme::font(12.0))
                .color(t.danger_text),
        )
        .wrap(),
    );
}

pub fn field_warning(ui: &mut Ui, t: &Tokens, text: &str) {
    ui.add(
        Label::new(
            RichText::new(text)
                .font(theme::font(12.0))
                .color(t.warning_text),
        )
        .wrap(),
    );
}

pub fn field_help(ui: &mut Ui, t: &Tokens, text: &str) {
    ui.add(
        Label::new(
            RichText::new(text)
                .font(theme::font(12.0))
                .color(t.text_muted),
        )
        .wrap(),
    );
}

/// Toggle aksesibel (role Switch/Checkbox) dengan focus ring.
pub fn toggle(ui: &mut Ui, t: &Tokens, id_salt: &str, value: &mut bool, enabled: bool) -> Response {
    let id = ui.make_persistent_id(("toggle", id_salt));
    let (_, rect) = ui.allocate_space(Vec2::new(40.0, 24.0));
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let mut response = ui.interact(rect, id, sense);
    if enabled && response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    let on = *value;
    let track = if !enabled {
        t.border
    } else if on {
        t.accent
    } else {
        t.track_off
    };
    let track_rect = Rect::from_center_size(rect.center(), Vec2::new(40.0, 22.0));
    ui.painter()
        .rect_filled(track_rect, CornerRadius::same(11), track);
    if !on && enabled {
        // Sedikit lebih gelap agar batas track terbaca jelas.
        let (_, _, _) = badge_colors(t, BadgeKind::Neutral);
    }
    let knob_x = if on {
        track_rect.right() - 11.0
    } else {
        track_rect.left() + 11.0
    };
    let knob = Pos2::new(knob_x, track_rect.center().y);
    let knob_color = if enabled { t.on_accent } else { t.text_muted };
    ui.painter().circle_filled(knob, 8.0, knob_color);
    if on && enabled {
        // Ikon centang kecil di dalam track.
        let ir = Rect::from_center_size(
            Pos2::new(track_rect.left() + 11.0, track_rect.center().y),
            Vec2::splat(10.0),
        );
        paint_icon(ui.painter(), ir, Icon::Check, t.on_accent, 2.6);
    }
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(2.0),
            CornerRadius::same(14),
            Stroke::new(2.0, t.focus),
            StrokeKind::Inside,
        );
    }
    let label = if on { "on" } else { "off" };
    response.widget_info(|| WidgetInfo::selected(egui::Role::CheckBox, enabled, on, label));
    if enabled {
        response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    response
}

/// Slider bulat 5..60 dengan dukungan keyboard (panah kiri/kanan, Home/End).
/// Mengembalikan true bila nilai berubah.
pub fn slider(
    ui: &mut Ui,
    t: &Tokens,
    id_salt: &str,
    value: &mut u64,
    min: u64,
    max: u64,
    enabled: bool,
) -> bool {
    let id = ui.make_persistent_id(("slider", id_salt));
    let width = 240.0_f32.min(ui.available_width());
    let (_, rect) = ui.allocate_space(Vec2::new(width, 28.0));
    let sense = if enabled {
        Sense::click_and_drag()
    } else {
        Sense::hover()
    };
    let mut response = ui.interact(rect, id, sense);
    let mut changed = false;
    let span = (max.saturating_sub(min)).max(1);
    if enabled
        && (response.dragged() || response.clicked())
        && let Some(pos) = response.interact_pointer_pos()
    {
        let rail_left = rect.left() + 9.0;
        let rail_right = rect.right() - 9.0;
        let frac = ((pos.x - rail_left) / (rail_right - rail_left)).clamp(0.0, 1.0);
        let new_val = min + (frac * span as f32).round() as u64;
        if new_val != *value {
            *value = new_val.clamp(min, max);
            changed = true;
            response.mark_changed();
        }
    }
    if enabled && response.has_focus() {
        let (left, right, home, end) = ui.input(|i| {
            (
                i.key_pressed(egui::Key::ArrowLeft) || i.key_pressed(egui::Key::ArrowDown),
                i.key_pressed(egui::Key::ArrowRight) || i.key_pressed(egui::Key::ArrowUp),
                i.key_pressed(egui::Key::Home),
                i.key_pressed(egui::Key::End),
            )
        });
        let mut new_val = *value;
        if left {
            new_val = new_val.saturating_sub(1);
        }
        if right {
            new_val = new_val.saturating_add(1);
        }
        if home {
            new_val = min;
        }
        if end {
            new_val = max;
        }
        new_val = new_val.clamp(min, max);
        if new_val != *value {
            *value = new_val;
            changed = true;
            response.mark_changed();
        }
    }
    let rail_left = rect.left() + 9.0;
    let rail_right = rect.right() - 9.0;
    let rail_y = rect.center().y;
    let frac = if max > min {
        (*value).clamp(min, max).saturating_sub(min) as f32 / (max - min) as f32
    } else {
        0.0
    };
    let thumb_x = rail_left + frac * (rail_right - rail_left);
    let rail = Rect::from_min_max(
        Pos2::new(rail_left, rail_y - 3.0),
        Pos2::new(rail_right, rail_y + 3.0),
    );
    let fill = if enabled { t.accent } else { t.border };
    ui.painter().rect_filled(
        rail,
        CornerRadius::same(3),
        if enabled { t.track_off } else { t.border },
    );
    let filled = Rect::from_min_max(rail.min, Pos2::new(thumb_x.max(rail_left), rail.max.y));
    ui.painter()
        .rect_filled(filled, CornerRadius::same(3), fill);
    ui.painter().circle_filled(
        Pos2::new(thumb_x, rail_y),
        8.0,
        if enabled { t.surface } else { t.surface_raised },
    );
    ui.painter()
        .circle_stroke(Pos2::new(thumb_x, rail_y), 8.0, Stroke::new(2.0, fill));
    if response.has_focus() {
        ui.painter()
            .circle_stroke(Pos2::new(thumb_x, rail_y), 11.0, Stroke::new(2.0, t.focus));
    }
    response.widget_info(|| WidgetInfo::drag_value(enabled, *value as f64));
    if enabled {
        let _ = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    changed
}

/// Segmented control. Mengembalikan true bila pilihan berubah.
pub fn segmented(
    ui: &mut Ui,
    t: &Tokens,
    id_salt: &str,
    options: &[&str],
    selected: &mut usize,
    enabled: bool,
    full_width: bool,
) -> bool {
    let mut changed = false;
    let font = theme::font_medium(13.0);
    let galleys: Vec<_> = options
        .iter()
        .map(|o| {
            ui.painter()
                .layout_no_wrap(o.to_string(), font.clone(), t.text)
        })
        .collect();
    let natural: Vec<f32> = galleys.iter().map(|g| g.size().x + 28.0).collect();
    let total_natural: f32 = natural.iter().sum();
    let seg_rect = ui.available_rect_before_wrap();
    let alloc_w = if full_width {
        ui.available_width()
    } else {
        total_natural.min(ui.available_width())
    };
    let height = CONTROL_HEIGHT;
    let (_, rect) = ui.allocate_space(Vec2::new(alloc_w, height));
    let _ = seg_rect;
    let n = options.len() as f32;
    let each = alloc_w / n;
    let track = Frame::new();
    let _ = track;
    ui.painter()
        .rect_filled(rect, CornerRadius::same(8), t.surface_raised);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(8),
        Stroke::new(1.0, t.control_border),
        StrokeKind::Inside,
    );
    for (i, label) in options.iter().enumerate() {
        let x0 = rect.left() + each * i as f32;
        let seg = Rect::from_min_max(
            Pos2::new(x0 + 2.0, rect.top() + 2.0),
            Pos2::new(x0 + each - 2.0, rect.bottom() - 2.0),
        );
        let id = ui.make_persistent_id(("seg", id_salt, i));
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let mut response = ui.interact(seg, id, sense);
        if enabled && response.clicked() && *selected != i {
            *selected = i;
            changed = true;
            response.mark_changed();
        }
        let is_sel = *selected == i;
        if is_sel {
            ui.painter()
                .rect_filled(seg, CornerRadius::same(6), t.accent);
        } else if enabled && response.hovered() {
            ui.painter()
                .rect_filled(seg, CornerRadius::same(6), t.surface);
        }
        if response.has_focus() {
            ui.painter().rect_stroke(
                seg.expand(2.0),
                CornerRadius::same(8),
                Stroke::new(2.0, t.focus),
                StrokeKind::Inside,
            );
        }
        let fg = if !enabled {
            t.text_muted
        } else if is_sel {
            t.on_accent
        } else {
            t.text_secondary
        };
        let g = ui
            .painter()
            .layout_no_wrap(label.to_string(), font.clone(), fg);
        let pos = Pos2::new(
            seg.center().x - g.size().x / 2.0,
            seg.center().y - g.size().y / 2.0,
        );
        ui.painter().galley(pos, g, fg);
        response
            .widget_info(|| WidgetInfo::selected(egui::Role::RadioButton, enabled, is_sel, label));
        if enabled {
            response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
            let _ = response;
        }
    }
    changed
}

// ---------------------------------------------------------------------------
// Skeleton, empty state, spinner loading
// ---------------------------------------------------------------------------

/// Blok skeleton solid (tanpa animasi tata letak).
#[allow(dead_code)]
pub fn skeleton_block(ui: &mut Ui, t: &Tokens, width: f32, height: f32, radius: u8) {
    let (_, rect) = ui.allocate_space(Vec2::new(width, height));
    ui.painter()
        .rect_filled(rect, CornerRadius::same(radius), t.surface_raised);
}

/// Kartu skeleton dengan beberapa baris placeholder.
pub fn skeleton_card(ui: &mut Ui, t: &Tokens, width: f32, height: f32) {
    let (_, rect) = ui.allocate_space(Vec2::new(width, height));
    ui.painter()
        .rect_filled(rect, CornerRadius::same(CARD_RADIUS), t.surface);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(CARD_RADIUS),
        Stroke::new(1.0, t.border),
        StrokeKind::Inside,
    );
    let inner_w = (width - 40.0).max(20.0);
    let x = rect.left() + 20.0;
    let mut y = rect.top() + 20.0;
    for (frac, h) in [(0.45, 18.0), (0.85, 10.0), (0.65, 10.0)] {
        if y + h > rect.bottom() - 12.0 {
            break;
        }
        let r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(inner_w * frac, h));
        ui.painter()
            .rect_filled(r, CornerRadius::same((h / 2.0) as u8), t.surface_raised);
        y += h + 12.0;
    }
}

/// Empty state terpusat: ikon, judul, alasan, lalu konten aksi opsional.
pub fn empty_state(
    ui: &mut Ui,
    t: &Tokens,
    icon: Icon,
    title: &str,
    body: &str,
    add_action: impl FnOnce(&mut Ui),
) {
    card(ui, t, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(20.0);
            let (_, ir) = ui.allocate_space(Vec2::splat(44.0));
            let rect = Rect::from_center_size(
                Pos2::new(ui.max_rect().center().x, ir.center().y),
                Vec2::splat(44.0),
            );
            paint_icon(ui.painter(), rect, icon, t.text_muted, 1.8);
            ui.add_space(12.0);
            ui.add(
                Label::new(
                    RichText::new(title)
                        .font(theme::font_semibold(18.0))
                        .color(t.text),
                )
                .wrap(),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new(body)
                    .font(theme::font(14.0))
                    .color(t.text_secondary),
            );
            ui.add_space(16.0);
            add_action(ui);
            ui.add_space(20.0);
        });
    });
}

/// Area tombol aksi dalam baris yang membungkus.
pub fn action_row<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
        add(ui)
    })
    .inner
}

#[allow(dead_code)]
pub fn tiny_gap(ui: &mut Ui) {
    ui.add_space(4.0);
}

/// Baris label dan kontrol toggle (label di kiri, switch di kanan).
pub fn toggle_row(
    ui: &mut Ui,
    t: &Tokens,
    title: &str,
    help: &str,
    id_salt: &str,
    value: &mut bool,
    enabled: bool,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_max_width((ui.available_width() - 48.0).max(80.0));
            ui.add(
                Label::new(
                    RichText::new(title)
                        .font(theme::font_medium(14.0))
                        .color(t.text),
                )
                .wrap(),
            );
            if !help.is_empty() {
                field_help(ui, t, help);
            }
        });
        ui.with_layout(Layout::right_to_left(egui::Align::Min), |ui| {
            changed = toggle(ui, t, id_salt, value, enabled).changed();
        });
    });
    changed
}

#[allow(dead_code)]
pub fn disabled_reason_or(valid: bool, reason: &str) -> Option<&str> {
    if valid { None } else { Some(reason) }
}

#[allow(dead_code)]
pub fn checkbox_mark(ui: &mut Ui, t: &Tokens, checked: bool) {
    let (_, rect) = ui.allocate_space(Vec2::splat(16.0));
    let r = Rect::from_center_size(rect.center(), Vec2::splat(14.0));
    if checked {
        ui.painter().rect_filled(r, CornerRadius::same(3), t.accent);
        paint_icon(ui.painter(), r.shrink(1.5), Icon::Check, t.on_accent, 3.0);
    } else {
        ui.painter().rect_stroke(
            r,
            CornerRadius::same(3),
            Stroke::new(1.5, t.control_border),
            StrokeKind::Inside,
        );
    }
}

#[allow(dead_code)]
pub fn font_mono() -> FontId {
    theme::font_mono(13.0)
}

#[allow(dead_code)]
pub fn align_center(ui: &mut Ui, size: Vec2, add: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(size, Layout::left_to_right(egui::Align::Center), |ui| {
        add(ui)
    });
}

#[allow(dead_code)]
pub fn unused_anchor() -> Align2 {
    Align2::CENTER_CENTER
}

// ---------------------------------------------------------------------------
// Komponen gaya Windows
// ---------------------------------------------------------------------------

/// Label bagian kecil huruf kapital (kicker).
pub fn section_label(ui: &mut Ui, t: &Tokens, text: &str) -> Response {
    ui.add(Label::new(
        RichText::new(text)
            .font(theme::font_semibold(11.0))
            .color(t.text_muted),
    ))
}

/// Sakelar gaya Windows: hijau saat aktif, abu-abu saat nonaktif.
pub fn switch(ui: &mut Ui, t: &Tokens, id_salt: &str, value: &mut bool, enabled: bool) -> Response {
    let id = ui.make_persistent_id(("switch", id_salt));
    let (_, outer) = ui.allocate_space(Vec2::new(44.0, 24.0));
    let rect = Rect::from_center_size(outer.center(), Vec2::new(42.0, 24.0));
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let mut response = ui.interact(outer, id, sense);
    if enabled && response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    let on = *value;
    let track = if !enabled {
        t.border
    } else if on {
        t.ok
    } else {
        t.border_hard
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(12), track);
    let knob_x = if on {
        rect.right() - 12.0
    } else {
        rect.left() + 12.0
    };
    ui.painter().circle_filled(
        Pos2::new(knob_x, rect.center().y),
        9.0,
        if enabled { t.paper } else { t.text_muted },
    );
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(2.0),
            CornerRadius::same(14),
            Stroke::new(2.0, t.focus),
            StrokeKind::Inside,
        );
    }
    let label = if on { "on" } else { "off" };
    response.widget_info(|| WidgetInfo::selected(egui::Role::CheckBox, enabled, on, label));
    if enabled {
        response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    response
}

/// Stempel status 64 px berisi ikon centang, seru, stop, atau spinner.
pub fn stamp(ui: &mut Ui, t: &Tokens, health: Option<Health>) -> Response {
    let (auto_id, outer) = ui.allocate_space(Vec2::splat(64.0));
    let rect = Rect::from_center_size(outer.center(), Vec2::splat(64.0));
    let (soft, fg, border, icon) = match health {
        Some(Health::Healthy) => (t.success_soft, t.success, t.success, Icon::Check),
        Some(Health::Warning) => (t.warning_soft, t.warning, t.warning, Icon::Alert),
        Some(Health::Critical) => (t.danger_soft, t.danger, t.danger, Icon::Stop),
        None => (t.accent_soft, t.info, t.info, Icon::Spinner),
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(CARD_RADIUS), soft);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(CARD_RADIUS),
        Stroke::new(1.0, theme::mix(soft, border, 0.55)),
        StrokeKind::Inside,
    );
    let ir = Rect::from_center_size(rect.center(), Vec2::splat(34.0));
    if icon == Icon::Spinner {
        paint_spinner(ui, ir, fg);
    } else {
        paint_icon(ui.painter(), ir, icon, fg, 2.4);
    }
    ui.interact(outer, auto_id, Sense::hover())
}

/// Satu fakta: label kecil di atas, nilai di bawah.
pub fn fact(ui: &mut Ui, t: &Tokens, label: &str, value: &str, mono: bool) -> Response {
    ui.vertical(|ui| {
        ui.add(
            Label::new(
                RichText::new(label.to_ascii_uppercase())
                    .font(theme::font_medium(10.5))
                    .color(t.text_muted),
            )
            .wrap(),
        );
        ui.add_space(2.0);
        let font = if mono {
            theme::font_mono(13.5)
        } else {
            theme::font_semibold(15.0)
        };
        ui.add(Label::new(RichText::new(value).font(font).color(t.text)).wrap());
    })
    .response
}

#[derive(Clone, Debug)]
pub struct ActionCard<'a> {
    pub title: &'a str,
    pub subtitle: &'a str,
    pub icon: Icon,
    pub primary: bool,
    pub enabled: bool,
    pub disabled_reason: Option<&'a str>,
    pub loading: bool,
    pub id: Option<Id>,
}

impl<'a> ActionCard<'a> {
    pub fn new(title: &'a str, subtitle: &'a str, icon: Icon) -> Self {
        Self {
            title,
            subtitle,
            icon,
            primary: false,
            enabled: true,
            disabled_reason: None,
            loading: false,
            id: None,
        }
    }

    pub fn primary(mut self) -> Self {
        self.primary = true;
        self
    }

    pub fn enabled(mut self, enabled: bool, reason: Option<&'a str>) -> Self {
        self.enabled = enabled;
        self.disabled_reason = if enabled { None } else { reason };
        self
    }

    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }
}

/// Kartu aksi besar: ikon, judul, subjudul; menyorot saat hover.
pub fn action_card(ui: &mut Ui, t: &Tokens, card: ActionCard<'_>) -> Response {
    let enabled = card.enabled && !card.loading;
    let width = ui.available_width();
    let height = 88.0;
    let (auto_id, rect) = ui.allocate_space(Vec2::new(width, height));
    let id = card.id.unwrap_or(auto_id);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let mut response = ui.interact(rect, id, sense);
    let focused = response.has_focus();
    let anim = ui.ctx().global_style().animation_time > 0.0;
    let h = theme::hover_t(
        ui.ctx(),
        id.with("hov"),
        enabled && response.hovered(),
        anim,
    );
    let (bg_top, bg_bot, fg, sub_fg, border) = if card.primary {
        if !enabled {
            (
                t.surface_raised,
                t.surface_raised,
                t.text_muted,
                t.text_muted,
                t.border,
            )
        } else {
            let hi = theme::mix(t.amber_hi, t.amber, h);
            let lo = theme::mix(t.amber, theme::mix(t.amber, Color32::BLACK, 0.12), h);
            (
                hi,
                lo,
                t.ink,
                theme::mix(t.ink, t.amber, 0.35),
                theme::mix(t.amber, Color32::WHITE, 0.18),
            )
        }
    } else if !enabled {
        (t.surface, t.surface, t.text_muted, t.text_muted, t.border)
    } else {
        let base = theme::mix(t.surface_2, t.surface, 0.55);
        let hi = theme::mix(base, t.surface_3, h);
        let lo = theme::mix(base, t.surface_2, h);
        (
            hi,
            lo,
            t.text,
            t.text_secondary,
            theme::mix(t.border, t.border_hard, h),
        )
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(CARD_RADIUS), bg_bot);
    let top_half = Rect::from_min_max(rect.min, Pos2::new(rect.max.x, rect.center().y));
    ui.painter().rect_filled(
        top_half,
        CornerRadius {
            nw: CARD_RADIUS,
            ne: CARD_RADIUS,
            sw: 0,
            se: 0,
        },
        bg_top,
    );
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(CARD_RADIUS),
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    if focused {
        ui.painter().rect_stroke(
            rect.expand(1.0),
            CornerRadius::same(CARD_RADIUS + 1),
            Stroke::new(2.0, t.focus),
            StrokeKind::Inside,
        );
    }
    // Ikon di kiri atas.
    let ic_rect = Rect::from_min_size(
        Pos2::new(rect.left() + 16.0, rect.top() + 16.0),
        Vec2::splat(20.0),
    );
    if card.loading {
        paint_spinner(ui, ic_rect, fg);
    } else {
        paint_icon(ui.painter(), ic_rect, card.icon, fg, 2.0);
    }
    let title_font = theme::font_semibold(15.0);
    let title_g = ui
        .painter()
        .layout_no_wrap(card.title.to_string(), title_font, fg);
    ui.painter().galley(
        Pos2::new(rect.left() + 44.0, rect.top() + 14.0),
        title_g,
        fg,
    );
    let max_w = (rect.width() - 32.0).max(60.0);
    let sub_font = theme::font(12.5);
    let sub_g = ui
        .painter()
        .layout(card.subtitle.to_string(), sub_font, sub_fg, max_w);
    ui.painter().galley(
        Pos2::new(rect.left() + 16.0, rect.top() + 40.0),
        sub_g,
        sub_fg,
    );
    let acc_label = card.title.to_string();
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, enabled, acc_label.as_str()));
    if enabled {
        response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    } else if let Some(reason) = card.disabled_reason {
        response = response.on_disabled_hover_text(reason);
    }
    response
}

/// Tab bergaya Windows dengan garis bawah amber untuk pilihan aktif.
#[derive(Clone, Copy, Debug)]
pub struct SegTab<'a> {
    pub label: &'a str,
    pub icon: Option<Icon>,
}

/// Tab tersegmentasi dengan ikon opsional. Mengembalikan true bila pilihan berubah.
pub fn segmented_tabs(
    ui: &mut Ui,
    t: &Tokens,
    id_salt: &str,
    tabs: &[SegTab<'_>],
    selected: &mut usize,
    enabled: bool,
    full_width: bool,
) -> bool {
    let mut changed = false;
    let font = theme::font_medium(12.5);
    let mut widths = Vec::with_capacity(tabs.len());
    for tab in tabs {
        let g = ui
            .painter()
            .layout_no_wrap(tab.label.to_string(), font.clone(), t.text);
        widths.push(g.size().x + 26.0 + if tab.icon.is_some() { 20.0 } else { 0.0 });
    }
    let natural: f32 = widths.iter().sum();
    let alloc_w = if full_width {
        ui.available_width()
    } else {
        natural.min(ui.available_width())
    };
    let height = 34.0;
    let (_, rect) = ui.allocate_space(Vec2::new(alloc_w, height));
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
    let each = alloc_w / tabs.len().max(1) as f32;
    for (i, tab) in tabs.iter().enumerate() {
        let seg = Rect::from_min_max(
            Pos2::new(rect.left() + each * i as f32, rect.top()),
            Pos2::new(rect.left() + each * (i + 1) as f32, rect.bottom()),
        );
        let id = ui.make_persistent_id(("segtab", id_salt, i));
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let mut response = ui.interact(seg, id, sense);
        if enabled && response.clicked() && *selected != i {
            *selected = i;
            changed = true;
            response.mark_changed();
        }
        let is_sel = *selected == i;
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
        } else if enabled && response.hovered() {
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
        let fg = if !enabled {
            t.text_muted
        } else if is_sel {
            t.amber_text
        } else {
            t.text_secondary
        };
        let g = ui
            .painter()
            .layout_no_wrap(tab.label.to_string(), font.clone(), fg);
        let content_w = g.size().x + if tab.icon.is_some() { 20.0 } else { 0.0 };
        let mut x = seg.center().x - content_w / 2.0;
        if let Some(ic) = tab.icon {
            let ir = Rect::from_center_size(Pos2::new(x + 7.0, seg.center().y), Vec2::splat(14.0));
            paint_icon(ui.painter(), ir, ic, fg, 2.0);
            x += 20.0;
        }
        ui.painter()
            .galley(Pos2::new(x, seg.center().y - g.size().y / 2.0), g, fg);
        response.widget_info(|| {
            WidgetInfo::selected(egui::Role::RadioButton, enabled, is_sel, tab.label)
        });
        if enabled {
            response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
            let _ = response;
        }
    }
    changed
}
