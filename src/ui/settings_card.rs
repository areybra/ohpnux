//! Kartu Aplikasi openhop: formulir pengaturan, validasi inline, dan bilah Simpan.

use crate::app::{ControlCenterApp, resolve_lang};
use crate::i18n::{t as say, tr};
use crate::model::{Language, LanguageSetting, ThemeSetting};
use crate::ui::theme::{self, CARD_GAP, Tokens};
use crate::ui::widgets::{self, Button, Icon};
use egui::{Align, Frame, Label, Layout, Margin, RichText, Stroke, Ui};

pub fn show(ui: &mut Ui, app: &mut ControlCenterApp) {
    app.revalidate_settings();
    let tokens = app.tokens;
    let t = &tokens;
    let lang = app.lang;
    let focus_wrapper = app.focus_settings;
    app.focus_settings = false;

    widgets::card_frame(t).show(ui, |ui| {
        ui.set_width(ui.available_width());
        crate::ui::card_title(ui, t, say(lang, "adv.settings_title"));
        ui.add_space(12.0);

        save_bar(ui, app, t);
        ui.add_space(CARD_GAP);

        let before = app.draft.clone();
        let mut wrapper_focus_id = None;

        section(ui, t, lang, "settings.monitor_section", |ui| {
            monitor_section(ui, app, t);
        });
        ui.add_space(14.0);
        section(ui, t, lang, "settings.opencode_section", |ui| {
            wrapper_focus_id = opencode_section(ui, app, t, focus_wrapper);
        });
        ui.add_space(14.0);
        section(ui, t, lang, "settings.appearance_section", |ui| {
            appearance_section(ui, app, t);
        });
        ui.add_space(14.0);
        section(ui, t, lang, "settings.behavior_section", |ui| {
            behavior_section(ui, app, t);
        });
        ui.add_space(14.0);
        section(ui, t, lang, "settings.language_section", |ui| {
            language_section(ui, app, t);
        });
        ui.add_space(8.0);

        if app.draft != before {
            app.revalidate_settings();
        }
        if focus_wrapper {
            let id = wrapper_focus_id
                .unwrap_or_else(|| ui.make_persistent_id(("text_field", "settings_wrapper")));
            ui.memory_mut(|m| m.request_focus(id));
        }
    });
}

fn save_bar(ui: &mut Ui, app: &mut ControlCenterApp, t: &Tokens) {
    let lang = app.lang;
    let dirty = app.settings_dirty();
    let has_errors = app.validation.has_errors();
    Frame::new()
        .fill(t.surface_raised)
        .stroke(Stroke::new(1.0, t.border))
        .corner_radius(6)
        .inner_margin(Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                if has_errors {
                    widgets::field_error(ui, t, say(lang, "settings.fix_errors"));
                } else if !dirty {
                    widgets::label_muted(ui, t, say(lang, "settings.no_changes"));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let reason = if has_errors {
                        Some(say(lang, "settings.fix_errors"))
                    } else if !dirty {
                        Some(say(lang, "settings.no_changes"))
                    } else {
                        None
                    };
                    if widgets::button(
                        ui,
                        t,
                        Button::primary(say(lang, "settings.save"))
                            .icon(Icon::Check)
                            .enabled(dirty && !has_errors, reason)
                            .id(ui.make_persistent_id("settings_save")),
                    )
                    .clicked()
                    {
                        let ctx = ui.ctx().clone();
                        app.save_settings(&ctx);
                    }
                });
            });
        });
}

fn section<R>(
    ui: &mut Ui,
    t: &Tokens,
    lang: Language,
    title_key: &str,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    let out = Frame::new()
        .fill(t.surface_raised)
        .stroke(Stroke::new(1.0, t.border))
        .corner_radius(6)
        .inner_margin(Margin::symmetric(16, 14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(
                Label::new(
                    RichText::new(say(lang, title_key))
                        .font(theme::font_semibold(14.0))
                        .color(t.text),
                )
                .wrap(),
            );
            ui.add_space(10.0);
            add(ui)
        });
    out.inner
}

fn monitor_section(ui: &mut Ui, app: &mut ControlCenterApp, t: &Tokens) {
    let lang = app.lang;
    ui.horizontal(|ui| {
        widgets::field_label(ui, t, say(lang, "settings.interval"));
        let value = tr(
            lang,
            "settings.seconds",
            &[("value", &app.draft.refresh_interval_secs.to_string())],
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add(Label::new(
                RichText::new(value)
                    .font(theme::font_medium(14.0))
                    .color(t.text),
            ));
        });
    });
    ui.add_space(6.0);
    let mut interval = app.draft.refresh_interval_secs;
    if widgets::slider(ui, t, "settings_interval", &mut interval, 5, 60, true) {
        app.draft.refresh_interval_secs = interval;
    }
    if let Some(key) = app.validation.error_for("interval") {
        widgets::field_error(ui, t, say(lang, key));
    }
    widgets::field_help(ui, t, say(lang, "settings.interval_help"));
}

fn opencode_section(
    ui: &mut Ui,
    app: &mut ControlCenterApp,
    t: &Tokens,
    focus_wrapper: bool,
) -> Option<egui::Id> {
    let lang = app.lang;
    let mut focus_id = None;
    let err = app.validation.error_for("wrapper");
    widgets::field_label(ui, t, say(lang, "settings.wrapper"));
    ui.add_space(6.0);
    let resp = widgets::text_field(
        ui,
        t,
        "settings_wrapper",
        &mut app.draft.opencode_wrapper,
        "~/.local/bin/opencode",
        err.is_some(),
        true,
    );
    if focus_wrapper {
        focus_id = Some(resp.id);
    }
    if let Some(key) = err {
        widgets::field_error(ui, t, say(lang, key));
    }
    if let Some(key) = app.validation.warning_for("wrapper") {
        widgets::field_warning(ui, t, say(lang, key));
    }
    widgets::field_help(ui, t, say(lang, "settings.wrapper_help"));
    ui.add_space(14.0);

    let err = app.validation.error_for("working_dir");
    widgets::field_label(ui, t, say(lang, "settings.workdir"));
    ui.add_space(6.0);
    widgets::text_field(
        ui,
        t,
        "settings_workdir",
        &mut app.draft.working_dir,
        "~",
        err.is_some(),
        true,
    );
    if let Some(key) = err {
        widgets::field_error(ui, t, say(lang, key));
    }
    widgets::field_help(ui, t, say(lang, "settings.workdir_help"));
    ui.add_space(14.0);

    let err = app.validation.error_for("terminal");
    widgets::field_label(ui, t, say(lang, "settings.terminal"));
    ui.add_space(6.0);
    widgets::text_field(
        ui,
        t,
        "settings_terminal",
        &mut app.draft.terminal,
        say(lang, "settings.terminal_placeholder"),
        err.is_some(),
        true,
    );
    if let Some(key) = err {
        widgets::field_error(ui, t, say(lang, key));
    }
    widgets::field_help(ui, t, say(lang, "settings.terminal_help"));
    if let Some(path) = &app.validation.resolved_terminal {
        widgets::label_meta(ui, t, &path.display().to_string());
    }
    focus_id
}

fn appearance_section(ui: &mut Ui, app: &mut ControlCenterApp, t: &Tokens) {
    let lang = app.lang;
    widgets::field_label(ui, t, say(lang, "settings.theme"));
    ui.add_space(6.0);
    let mut sel = match app.draft.theme {
        ThemeSetting::System => 0usize,
        ThemeSetting::Dark => 1,
        ThemeSetting::Light => 2,
    };
    let options = [
        say(lang, "settings.theme_system"),
        say(lang, "settings.theme_dark"),
        say(lang, "settings.theme_light"),
    ];
    if widgets::segmented(ui, t, "settings_theme", &options, &mut sel, true, true) {
        app.draft.theme = match sel {
            0 => ThemeSetting::System,
            1 => ThemeSetting::Dark,
            _ => ThemeSetting::Light,
        };
    }
    ui.add_space(12.0);
    let mut anim = app.draft.animations;
    if widgets::toggle_row(
        ui,
        t,
        say(lang, "settings.animations"),
        say(lang, "settings.animations_help"),
        "settings_animations",
        &mut anim,
        true,
    ) {
        app.draft.animations = anim;
    }
}

fn behavior_section(ui: &mut Ui, app: &mut ControlCenterApp, t: &Tokens) {
    let lang = app.lang;
    let mut notify = app.draft.notify_critical;
    if widgets::toggle_row(
        ui,
        t,
        say(lang, "settings.notify"),
        say(lang, "settings.notify_help"),
        "settings_notify",
        &mut notify,
        true,
    ) {
        app.draft.notify_critical = notify;
    }
    ui.add_space(10.0);
    let mut hidden = app.draft.start_hidden;
    if widgets::toggle_row(
        ui,
        t,
        say(lang, "settings.start_hidden"),
        say(lang, "settings.start_hidden_help"),
        "settings_start_hidden",
        &mut hidden,
        true,
    ) {
        app.draft.start_hidden = hidden;
    }
    ui.add_space(10.0);
    let mut autostart = app.draft.autostart;
    if widgets::toggle_row(
        ui,
        t,
        say(lang, "settings.autostart"),
        say(lang, "settings.autostart_help"),
        "settings_autostart",
        &mut autostart,
        true,
    ) {
        app.draft.autostart = autostart;
    }
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        widgets::icon(ui, Icon::Info, 14.0, t.text_muted);
        widgets::label_muted(ui, t, say(lang, "settings.autostart_hidden_help"));
    });
}

fn language_section(ui: &mut Ui, app: &mut ControlCenterApp, t: &Tokens) {
    let lang = app.lang;
    widgets::field_label(ui, t, say(lang, "settings.language"));
    ui.add_space(6.0);
    let mut sel = match app.draft.language {
        LanguageSetting::Auto => 0usize,
        LanguageSetting::Id => 1,
        LanguageSetting::En => 2,
    };
    let options = [
        say(lang, "settings.lang_auto"),
        say(lang, "settings.lang_id"),
        say(lang, "settings.lang_en"),
    ];
    if widgets::segmented(ui, t, "settings_language", &options, &mut sel, true, true) {
        let next = match sel {
            0 => LanguageSetting::Auto,
            1 => LanguageSetting::Id,
            _ => LanguageSetting::En,
        };
        app.draft.language = next;
        // Terapkan bahasa segera ke app.lang agar UI merender ulang dengan bahasa baru
        // tanpa harus menekan tombol Simpan terlebih dahulu.
        app.lang = resolve_lang(next, app.env.auto_language);
    }
    if app.draft.language == LanguageSetting::Auto {
        ui.add_space(6.0);
        let auto = match app.env.auto_language {
            Language::Id => say(lang, "settings.lang_id"),
            Language::En => say(lang, "settings.lang_en"),
        };
        widgets::label_meta(ui, t, &format!("{}: {auto}", say(lang, "common.auto")));
    }
}
