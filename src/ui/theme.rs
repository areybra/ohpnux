//! Token warna, font bundel, dan gaya global egui.

use crate::model::ThemeSetting;
use egui::epaint::text::FontData;
use egui::{
    Color32, Context, CornerRadius, FontFamily, FontId, Margin, Pos2, Shadow, Stroke, Style,
    TextStyle, ThemePreference, Vec2, Visuals,
};
use std::collections::BTreeMap;
use std::sync::Arc;

pub const CONTENT_MAX_WIDTH: f32 = 1040.0;
pub const TOP_BAR_HEIGHT: f32 = 64.0;
pub const FOOTER_HEIGHT: f32 = 30.0;
pub const CONTENT_PADDING: f32 = 24.0;
pub const CONTROL_HEIGHT: f32 = 36.0;
pub const CARD_GAP: f32 = 16.0;
pub const WIDE_BREAKPOINT: f32 = 1040.0;
pub const NARROW_BREAKPOINT: f32 = 960.0;
pub const CARD_RADIUS: u8 = 4;
pub const BUTTON_RADIUS: u8 = 3;

pub const FAMILY_MEDIUM: &str = "Inter Medium";
pub const FAMILY_SEMIBOLD: &str = "Inter SemiBold";

const INTER_REGULAR: &[u8] = include_bytes!("../../assets/fonts/Inter-Regular.ttf");
const INTER_MEDIUM: &[u8] = include_bytes!("../../assets/fonts/Inter-Medium.ttf");
const INTER_SEMIBOLD: &[u8] = include_bytes!("../../assets/fonts/Inter-SemiBold.ttf");
const JETBRAINS_MONO: &[u8] = include_bytes!("../../assets/fonts/JetBrainsMono-Regular.ttf");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    Dark,
    Light,
}

impl Theme {
    #[allow(dead_code)]
    pub fn is_dark(self) -> bool {
        self == Theme::Dark
    }

    pub fn tokens(self) -> Tokens {
        match self {
            Theme::Dark => Tokens::dark(),
            Theme::Light => Tokens::light(),
        }
    }

    pub fn egui_theme(self) -> egui::Theme {
        match self {
            Theme::Dark => egui::Theme::Dark,
            Theme::Light => egui::Theme::Light,
        }
    }
}

/// Pilih tema efektif dari pengaturan dan preferensi sistem.
pub fn resolve_theme(setting: ThemeSetting, system: Option<egui::Theme>) -> Theme {
    match setting {
        ThemeSetting::Dark => Theme::Dark,
        ThemeSetting::Light => Theme::Light,
        ThemeSetting::System => match system {
            Some(egui::Theme::Light) => Theme::Light,
            _ => Theme::Dark,
        },
    }
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| (x as f32 * (1.0 - t) + y as f32 * t).round() as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

/// Token semantik persis bagian 5 spesifikasi UI Windows, ditambah alias untuk
/// komponen lama dan turunan khusus tombol bahaya.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tokens {
    pub is_dark: bool,
    pub bg: Color32,
    pub bg_deep: Color32,
    pub surface: Color32,
    pub surface_2: Color32,
    pub surface_3: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub border_hard: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub dim: Color32,
    pub amber: Color32,
    pub amber_hi: Color32,
    pub amber_text: Color32,
    pub ink: Color32,
    pub paper: Color32,
    pub ok: Color32,
    pub ok_text: Color32,
    pub warn: Color32,
    pub warn_text: Color32,
    pub bad: Color32,
    pub bad_text: Color32,
    pub info: Color32,
    pub info_text: Color32,

    // Alias dan turunan untuk komponen bersama.
    pub surface_raised: Color32,
    pub control_border: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub on_accent: Color32,
    pub accent_text: Color32,
    pub accent_soft: Color32,
    pub focus: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub success_text: Color32,
    pub success_soft: Color32,
    pub warning_text: Color32,
    pub warning_soft: Color32,
    pub danger_text: Color32,
    pub danger_soft: Color32,
    pub danger_solid: Color32,
    pub danger_solid_hover: Color32,
    pub track_off: Color32,
    pub overlay: Color32,
    pub shadow: Color32,
}

impl Tokens {
    pub const fn dark() -> Self {
        let bg = rgb(0x151619);
        let bg_deep = rgb(0x101113);
        let surface = rgb(0x1d1f23);
        let surface_2 = rgb(0x24262b);
        let surface_3 = rgb(0x2c2f35);
        let border = rgb(0x2b2c2f);
        let border_strong = rgb(0x36363a);
        let border_hard = rgb(0x47474a);
        let text = rgb(0xecebe4);
        let muted = rgb(0xa8a59b);
        let dim = rgb(0x7a776f);
        let amber = rgb(0xf2b318);
        let amber_hi = rgb(0xffc535);
        let amber_text = rgb(0xf7cc5c);
        let ink = rgb(0x1f2125);
        let paper = rgb(0xefede6);
        let ok = rgb(0x3fb97a);
        let ok_text = rgb(0x8edcb1);
        let warn = rgb(0xf07d3a);
        let warn_text = rgb(0xffb185);
        let bad = rgb(0xe5534b);
        let bad_text = rgb(0xffa29b);
        let info = rgb(0x6fa8d6);
        let info_text = rgb(0xb4d4ef);
        Self {
            is_dark: true,
            bg,
            bg_deep,
            surface,
            surface_2,
            surface_3,
            border,
            border_strong,
            border_hard,
            text,
            muted,
            dim,
            amber,
            amber_hi,
            amber_text,
            ink,
            paper,
            ok,
            ok_text,
            warn,
            warn_text,
            bad,
            bad_text,
            info,
            info_text,
            surface_raised: surface_2,
            control_border: rgb(0x6e7078),
            text_secondary: rgb(0xc9c6bc),
            text_muted: muted,
            accent: amber,
            accent_hover: amber_hi,
            on_accent: ink,
            accent_text: amber_text,
            accent_soft: rgb(0x3b2f12),
            focus: amber_hi,
            success: ok,
            warning: warn,
            danger: bad,
            success_text: ok_text,
            success_soft: rgb(0x17352a),
            warning_text: warn_text,
            warning_soft: rgb(0x3a2517),
            danger_text: bad_text,
            danger_soft: rgb(0x3b1d1b),
            danger_solid: rgb(0xc9403a),
            danger_solid_hover: rgb(0xb2352f),
            track_off: rgb(0x6b6e75),
            overlay: Color32::from_rgba_premultiplied(8, 9, 11, 190),
            shadow: Color32::from_rgba_premultiplied(0, 0, 0, 110),
        }
    }

    const fn light() -> Self {
        let bg = rgb(0xf4f2ec);
        let bg_deep = rgb(0xe9e6dc);
        let surface = rgb(0xffffff);
        let surface_2 = rgb(0xefede6);
        let surface_3 = rgb(0xe5e2d8);
        let border = rgb(0xd9d5c9);
        let border_strong = rgb(0xc4c0b4);
        let border_hard = rgb(0x9a968b);
        let text = rgb(0x1f2125);
        let muted = rgb(0x5c5a54);
        let dim = rgb(0x77746c);
        let amber = rgb(0xf2b318);
        let amber_hi = rgb(0xffc535);
        let amber_text = rgb(0x8a5a00);
        let ink = rgb(0x1f2125);
        let paper = rgb(0xf4f2ec);
        let ok = rgb(0x2f8f5b);
        let ok_text = rgb(0x176b3d);
        let warn = rgb(0xc8641f);
        let warn_text = rgb(0x94410f);
        let bad = rgb(0xc9403a);
        let bad_text = rgb(0xa4261f);
        let info = rgb(0x3f83b8);
        let info_text = rgb(0x1d5684);
        Self {
            is_dark: false,
            bg,
            bg_deep,
            surface,
            surface_2,
            surface_3,
            border,
            border_strong,
            border_hard,
            text,
            muted,
            dim,
            amber,
            amber_hi,
            amber_text,
            ink,
            paper,
            ok,
            ok_text,
            warn,
            warn_text,
            bad,
            bad_text,
            info,
            info_text,
            surface_raised: surface_2,
            control_border: rgb(0x78756c),
            text_secondary: rgb(0x3c3a35),
            text_muted: muted,
            accent: amber,
            accent_hover: amber_hi,
            on_accent: ink,
            accent_text: amber_text,
            accent_soft: rgb(0xfbe7b5),
            focus: rgb(0x8a5a00),
            success: ok,
            warning: warn,
            danger: bad,
            success_text: ok_text,
            success_soft: rgb(0xdff3e8),
            warning_text: warn_text,
            warning_soft: rgb(0xfde8d8),
            danger_text: bad_text,
            danger_soft: rgb(0xfde0de),
            danger_solid: rgb(0xc9403a),
            danger_solid_hover: rgb(0xb2352f),
            track_off: rgb(0x8b887f),
            overlay: Color32::from_rgba_premultiplied(31, 33, 37, 110),
            shadow: Color32::from_rgba_premultiplied(31, 33, 37, 36),
        }
    }

    pub fn shadow_card(&self) -> Shadow {
        Shadow {
            offset: [0, 6],
            blur: 18,
            spread: 0,
            color: self.shadow,
        }
    }

    #[allow(dead_code)]
    pub fn danger_solid_bg(&self) -> Color32 {
        self.danger_solid
    }
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

pub fn font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn font_medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(Arc::from(FAMILY_MEDIUM)))
}

pub fn font_semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(Arc::from(FAMILY_SEMIBOLD)))
}

pub fn font_mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

/// Pasang font bundel. Aman dipanggil berulang.
pub fn install_fonts(ctx: &Context) {
    let key = egui::Id::unique("openhop_fonts_installed");
    if ctx.data(|d| d.get_temp::<bool>(key).unwrap_or(false)) {
        return;
    }
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "inter_regular".into(),
        Arc::new(FontData::from_static(INTER_REGULAR)),
    );
    fonts.font_data.insert(
        "inter_medium".into(),
        Arc::new(FontData::from_static(INTER_MEDIUM)),
    );
    fonts.font_data.insert(
        "inter_semibold".into(),
        Arc::new(FontData::from_static(INTER_SEMIBOLD)),
    );
    fonts.font_data.insert(
        "jetbrains_mono".into(),
        Arc::new(FontData::from_static(JETBRAINS_MONO)),
    );

    let proportional = fonts.families.entry(FontFamily::Proportional).or_default();
    proportional.insert(0, "inter_regular".into());

    let monospace = fonts.families.entry(FontFamily::Monospace).or_default();
    monospace.insert(0, "jetbrains_mono".into());

    fonts.families.insert(
        FontFamily::Name(Arc::from(FAMILY_MEDIUM)),
        vec![
            "inter_medium".into(),
            "inter_regular".into(),
            "jetbrains_mono".into(),
        ],
    );
    fonts.families.insert(
        FontFamily::Name(Arc::from(FAMILY_SEMIBOLD)),
        vec![
            "inter_semibold".into(),
            "inter_regular".into(),
            "jetbrains_mono".into(),
        ],
    );

    ctx.set_fonts(fonts);
    ctx.data_mut(|d| d.insert_temp(key, true));
}

fn apply_style(style: &mut Style, t: &Tokens, animations: bool) {
    let mut text_styles = BTreeMap::new();
    text_styles.insert(TextStyle::Small, font(12.0));
    text_styles.insert(TextStyle::Body, font(14.0));
    text_styles.insert(TextStyle::Button, font_medium(14.0));
    text_styles.insert(TextStyle::Heading, font_semibold(22.0));
    text_styles.insert(TextStyle::Monospace, font_mono(13.0));
    style.text_styles = text_styles;

    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.button_padding = Vec2::new(12.0, 8.0);
    style.spacing.window_margin = Margin::same(0);
    style.spacing.menu_margin = Margin::same(8);
    style.spacing.interact_size = Vec2::new(36.0, CONTROL_HEIGHT);
    style.spacing.slider_width = 240.0;
    style.spacing.combo_width = 200.0;
    style.spacing.text_edit_width = 240.0;
    style.spacing.indent = 16.0;
    style.spacing.tooltip_width = 360.0;

    style.interaction.tooltip_delay = 0.4;
    style.interaction.selectable_labels = false;
    style.animation_time = if animations { 0.12 } else { 0.0 };
    style.wrap_mode = Some(egui::TextWrapMode::Wrap);

    let mut v = Visuals::dark();
    v.dark_mode = t.is_dark;
    v.override_text_color = Some(t.text);
    v.weak_text_color = Some(t.muted);
    v.weak_text_alpha = 1.0;
    v.hyperlink_color = t.amber_text;
    v.faint_bg_color = t.surface_2;
    v.extreme_bg_color = t.surface;
    v.text_edit_bg_color = Some(t.bg_deep);
    v.warn_fg_color = t.warn_text;
    v.error_fg_color = t.bad_text;
    v.window_corner_radius = CornerRadius::same(6);
    v.window_fill = t.surface;
    v.window_stroke = Stroke::new(1.0, t.border_strong);
    v.window_shadow = t.shadow_card();
    v.menu_corner_radius = CornerRadius::same(4);
    v.panel_fill = t.bg;
    v.popup_shadow = t.shadow_card();
    v.resize_corner_size = 0.0;
    v.code.bg_color = t.surface_2;
    v.code.stroke = Stroke::new(1.0, t.border_strong);
    v.code.text_color = Some(t.text);
    v.code.corner_radius = CornerRadius::same(4);
    v.selection.bg_fill = t.amber;
    v.selection.stroke = Stroke::new(1.0, t.ink);
    v.text_cursor.stroke = Stroke::new(2.0, t.text);

    let widget = |bg: Color32, fg: Color32, border: Color32| egui::style::WidgetVisuals {
        bg_fill: bg,
        weak_bg_fill: bg,
        bg_stroke: Stroke::new(1.0, border),
        corner_radius: CornerRadius::same(BUTTON_RADIUS),
        fg_stroke: Stroke::new(1.0, fg),
        expansion: 0.0,
    };
    v.widgets.noninteractive = widget(t.surface, t.text, t.border);
    v.widgets.inactive = widget(t.surface, t.text, t.control_border);
    v.widgets.hovered = widget(t.surface_2, t.text, t.border_hard);
    v.widgets.active = widget(t.surface_3, t.text, t.amber);
    v.widgets.open = widget(t.surface_2, t.text, t.border_hard);

    style.visuals = v;
}

/// Terapkan font dan gaya untuk tema aktif.
pub fn apply(ctx: &Context, theme: Theme, animations: bool) {
    install_fonts(ctx);
    let t = theme.tokens();
    let egui_theme = theme.egui_theme();
    ctx.style_mut_of(egui_theme, |style| apply_style(style, &t, animations));
    ctx.set_theme(match theme {
        Theme::Dark => ThemePreference::Dark,
        Theme::Light => ThemePreference::Light,
    });
}

/// Warna untuk lapisan hover dengan animasi 120 ms.
pub fn hover_t(ctx: &Context, id: egui::Id, hovered: bool, animations: bool) -> f32 {
    if animations {
        ctx.animate_bool_with_time(id, hovered, 0.12)
    } else if hovered {
        1.0
    } else {
        0.0
    }
}

#[allow(dead_code)]
pub fn point(x: f32, y: f32) -> Pos2 {
    Pos2::new(x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channel(v: u8) -> f32 {
        let c = v as f32 / 255.0;
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }

    fn luminance(c: Color32) -> f32 {
        0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
    }

    pub fn contrast(a: Color32, b: Color32) -> f32 {
        let la = luminance(a);
        let lb = luminance(b);
        let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
        (hi + 0.05) / (lo + 0.05)
    }

    fn assert_text(fg: Color32, bg: Color32, name: &str) {
        let c = contrast(fg, bg);
        assert!(c >= 4.5, "{name}: kontras {c:.2} < 4.5");
    }

    fn assert_control(fg: Color32, bg: Color32, name: &str) {
        let c = contrast(fg, bg);
        assert!(c >= 3.0, "{name}: kontras {c:.2} < 3.0");
    }

    #[test]
    fn token_hex_matches_spec() {
        let d = Tokens::dark();
        assert_eq!(d.bg, Color32::from_rgb(0x15, 0x16, 0x19));
        assert_eq!(d.bg_deep, Color32::from_rgb(0x10, 0x11, 0x13));
        assert_eq!(d.surface, Color32::from_rgb(0x1d, 0x1f, 0x23));
        assert_eq!(d.surface_2, Color32::from_rgb(0x24, 0x26, 0x2b));
        assert_eq!(d.surface_3, Color32::from_rgb(0x2c, 0x2f, 0x35));
        assert_eq!(d.border, Color32::from_rgb(0x2b, 0x2c, 0x2f));
        assert_eq!(d.border_strong, Color32::from_rgb(0x36, 0x36, 0x3a));
        assert_eq!(d.border_hard, Color32::from_rgb(0x47, 0x47, 0x4a));
        assert_eq!(d.text, Color32::from_rgb(0xec, 0xeb, 0xe4));
        assert_eq!(d.muted, Color32::from_rgb(0xa8, 0xa5, 0x9b));
        assert_eq!(d.dim, Color32::from_rgb(0x7a, 0x77, 0x6f));
        assert_eq!(d.amber, Color32::from_rgb(0xf2, 0xb3, 0x18));
        assert_eq!(d.amber_hi, Color32::from_rgb(0xff, 0xc5, 0x35));
        assert_eq!(d.amber_text, Color32::from_rgb(0xf7, 0xcc, 0x5c));
        assert_eq!(d.ink, Color32::from_rgb(0x1f, 0x21, 0x25));
        assert_eq!(d.paper, Color32::from_rgb(0xef, 0xed, 0xe6));
        assert_eq!(d.ok, Color32::from_rgb(0x3f, 0xb9, 0x7a));
        assert_eq!(d.ok_text, Color32::from_rgb(0x8e, 0xdc, 0xb1));
        assert_eq!(d.warn, Color32::from_rgb(0xf0, 0x7d, 0x3a));
        assert_eq!(d.warn_text, Color32::from_rgb(0xff, 0xb1, 0x85));
        assert_eq!(d.bad, Color32::from_rgb(0xe5, 0x53, 0x4b));
        assert_eq!(d.bad_text, Color32::from_rgb(0xff, 0xa2, 0x9b));
        assert_eq!(d.info, Color32::from_rgb(0x6f, 0xa8, 0xd6));
        assert_eq!(d.info_text, Color32::from_rgb(0xb4, 0xd4, 0xef));

        let l = Tokens::light();
        assert_eq!(l.bg, Color32::from_rgb(0xf4, 0xf2, 0xec));
        assert_eq!(l.surface, Color32::from_rgb(0xff, 0xff, 0xff));
        assert_eq!(l.surface_2, Color32::from_rgb(0xef, 0xed, 0xe6));
        assert_eq!(l.text, Color32::from_rgb(0x1f, 0x21, 0x25));
        assert_eq!(l.muted, Color32::from_rgb(0x5c, 0x5a, 0x54));
        assert_eq!(l.amber, Color32::from_rgb(0xf2, 0xb3, 0x18));
        assert_eq!(l.ink, Color32::from_rgb(0x1f, 0x21, 0x25));
    }

    #[test]
    fn text_contrast_at_least_4_5_in_both_themes() {
        for (name, t) in [("dark", Tokens::dark()), ("light", Tokens::light())] {
            for surface in [
                ("bg", t.bg),
                ("surface", t.surface),
                ("surface_2", t.surface_2),
                ("surface_3", t.surface_3),
            ] {
                assert_text(t.text, surface.1, &format!("{name} text/{}", surface.0));
                assert_text(
                    t.text_secondary,
                    surface.1,
                    &format!("{name} secondary/{}", surface.0),
                );
                assert_text(t.muted, surface.1, &format!("{name} muted/{}", surface.0));
                assert_text(
                    t.amber_text,
                    surface.1,
                    &format!("{name} amber-text/{}", surface.0),
                );
            }
            assert_text(t.ink, t.amber, &format!("{name} ink/amber"));
            assert_text(t.ink, t.amber_hi, &format!("{name} ink/amber-hi"));
            assert_text(t.text, t.accent_soft, &format!("{name} text/accent-soft"));
            assert_text(
                t.amber_text,
                t.accent_soft,
                &format!("{name} amber-text/accent-soft"),
            );
            assert_text(t.ok_text, t.success_soft, &format!("{name} ok-text"));
            assert_text(t.warn_text, t.warning_soft, &format!("{name} warn-text"));
            assert_text(t.bad_text, t.danger_soft, &format!("{name} bad-text"));
            assert_text(
                Color32::WHITE,
                t.danger_solid,
                &format!("{name} white/danger-solid"),
            );
            assert_text(
                Color32::WHITE,
                t.danger_solid_hover,
                &format!("{name} white/danger-solid-hover"),
            );
        }
    }

    #[test]
    fn icon_and_control_boundaries_at_least_3_to_1() {
        for (name, t) in [("dark", Tokens::dark()), ("light", Tokens::light())] {
            let amber = if name == "light" {
                t.amber_text
            } else {
                t.amber
            };
            for surface in [("bg", t.bg), ("surface", t.surface)] {
                for (iname, c) in [
                    ("ok", t.ok),
                    ("bad", t.bad),
                    ("amber", amber),
                    ("focus", t.focus),
                    ("control-border", t.control_border),
                    ("track-off", t.track_off),
                ] {
                    assert_control(c, surface.1, &format!("{name} {iname}/{}", surface.0));
                }
            }
            assert_control(t.focus, t.accent_soft, &format!("{name} focus/accent-soft"));
            assert_control(t.warn, t.surface, &format!("{name} warn/surface"));
            assert_control(t.info, t.surface, &format!("{name} info/surface"));
        }
    }

    #[test]
    fn theme_resolution() {
        assert_eq!(
            resolve_theme(ThemeSetting::Dark, Some(egui::Theme::Light)),
            Theme::Dark
        );
        assert_eq!(
            resolve_theme(ThemeSetting::Light, Some(egui::Theme::Dark)),
            Theme::Light
        );
        assert_eq!(
            resolve_theme(ThemeSetting::System, Some(egui::Theme::Light)),
            Theme::Light
        );
        assert_eq!(
            resolve_theme(ThemeSetting::System, Some(egui::Theme::Dark)),
            Theme::Dark
        );
        assert_eq!(resolve_theme(ThemeSetting::System, None), Theme::Dark);
    }

    #[test]
    fn apply_sets_fonts_and_styles_without_panicking() {
        let ctx = Context::default();
        apply(&ctx, Theme::Dark, true);
        assert_eq!(ctx.theme(), egui::Theme::Dark);
        apply(&ctx, Theme::Light, false);
        assert_eq!(ctx.theme(), egui::Theme::Light);
        let style = ctx.global_style();
        assert_eq!(style.animation_time, 0.0);
        assert_eq!(style.interaction.tooltip_delay, 0.4);
    }
}
