//! Ikon tray StatusNotifier (ksni) dan menu kanan.

use crate::i18n::t;
use crate::icon;
use crate::model::{Health, Language};
use tray_icon::menu::{Menu, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

pub const MENU_OPEN: &str = "openhop.open";
pub const MENU_HOP: &str = "openhop.hop";
pub const MENU_REPAIR: &str = "openhop.repair";
pub const MENU_QUIT: &str = "openhop.quit";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayEvent {
    Open,
    Hop,
    RepairAll,
    Quit,
}

fn tooltip(lang: Language, health: Option<Health>, note: Option<&str>) -> String {
    let status = match health {
        Some(Health::Healthy) => t(lang, "health.healthy"),
        Some(Health::Warning) => t(lang, "health.warning"),
        Some(Health::Critical) => t(lang, "health.critical"),
        None => t(lang, "health.unknown"),
    };
    let base = t(lang, "tray.tooltip").replace("{status}", status);
    match note {
        Some(note) if !note.trim().is_empty() => format!("{base} · {note}"),
        _ => note.map(str::to_string).unwrap_or(base),
    }
}

fn build_menu(lang: Language) -> Result<Menu, String> {
    let menu = Menu::new();
    let open = MenuItem::with_id(MENU_OPEN, t(lang, "tray.show"), true, None);
    let hop = MenuItem::with_id(MENU_HOP, t(lang, "tray.new_ip"), true, None);
    let repair = MenuItem::with_id(MENU_REPAIR, t(lang, "tray.repair"), true, None);
    let sep = PredefinedMenuItem::separator();
    let quit = MenuItem::with_id(MENU_QUIT, t(lang, "tray.quit"), true, None);
    menu.append_items(&[&open, &hop, &repair, &sep, &quit])
        .map_err(|e| format!("gagal menyusun menu tray: {e}"))?;
    Ok(menu)
}

/// Pegangan ikon tray yang aktif. Jika host tray tidak ada, `new` mengembalikan error.
pub struct Tray {
    icon: TrayIcon,
    lang: Language,
    health: Option<Health>,
    note: Option<String>,
}

impl Tray {
    pub fn new(lang: Language) -> Result<Self, String> {
        let menu = build_menu(lang)?;
        let rgba = icon::status_rgba(None, 32);
        let image =
            Icon::from_rgba(rgba, 32, 32).map_err(|e| format!("ikon tray tidak valid: {e}"))?;
        let icon = TrayIconBuilder::new()
            .with_tooltip(tooltip(lang, None, None))
            .with_menu(Box::new(menu))
            .with_icon(image)
            .with_menu_on_left_click(false)
            .build()
            .map_err(|e| format!("host tray tidak tersedia: {e}"))?;
        Ok(Self {
            icon,
            lang,
            health: None,
            note: None,
        })
    }

    /// Perbarui ikon, tooltip, dan bahasa menu bila perlu.
    pub fn update(&mut self, health: Option<Health>, lang: Language, note: Option<&str>) {
        let note_changed = self.note.as_deref() != note;
        if lang != self.lang {
            self.lang = lang;
            if let Ok(menu) = build_menu(lang) {
                self.icon.set_menu(Some(Box::new(menu)));
            }
        }
        if health != self.health || lang != self.lang || note_changed {
            self.health = health;
            self.note = note.map(str::to_string);
            let rgba = icon::status_rgba(health, 32);
            if let Ok(image) = Icon::from_rgba(rgba, 32, 32) {
                let _ = self.icon.set_icon(Some(image));
            }
            let _ = self.icon.set_tooltip(Some(tooltip(lang, health, note)));
            self.icon.set_title(Some(crate::model::APP_NAME));
        }
    }
}

/// Kuras antrean event tray dan menu menjadi perintah aplikasi.
pub fn poll_events() -> Vec<TrayEvent> {
    let mut events = Vec::new();
    while let Ok(event) = TrayIconEvent::receiver().try_recv() {
        if let TrayIconEvent::Click {
            button,
            button_state,
            ..
        } = event
            && button == MouseButton::Left
            && button_state == MouseButtonState::Up
        {
            events.push(TrayEvent::Open);
        }
    }
    while let Ok(event) = tray_icon::menu::MenuEvent::receiver().try_recv() {
        let mapped = match event.id.0.as_str() {
            MENU_OPEN => Some(TrayEvent::Open),
            MENU_HOP => Some(TrayEvent::Hop),
            MENU_REPAIR => Some(TrayEvent::RepairAll),
            MENU_QUIT => Some(TrayEvent::Quit),
            _ => None,
        };
        if let Some(ev) = mapped {
            events.push(ev);
        }
    }
    events
}

/// Terjemahkan event tray ke aksi aplikasi yang sama dengan UI.
#[allow(dead_code)]
pub fn map_menu_id(id: &str) -> Option<TrayEvent> {
    match id {
        MENU_OPEN => Some(TrayEvent::Open),
        MENU_HOP => Some(TrayEvent::Hop),
        MENU_REPAIR => Some(TrayEvent::RepairAll),
        MENU_QUIT => Some(TrayEvent::Quit),
        _ => None,
    }
}

/// Apakah error pembuatan tray berarti host tray tidak ada (bukan bug lain).
#[allow(dead_code)]
pub fn is_unavailable_error(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    lower.contains("host tray tidak tersedia")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_ids_map_to_actions() {
        assert_eq!(map_menu_id(MENU_OPEN), Some(TrayEvent::Open));
        assert_eq!(map_menu_id(MENU_HOP), Some(TrayEvent::Hop));
        assert_eq!(map_menu_id(MENU_REPAIR), Some(TrayEvent::RepairAll));
        assert_eq!(map_menu_id(MENU_QUIT), Some(TrayEvent::Quit));
        assert_eq!(map_menu_id("lain"), None);
    }

    #[test]
    fn unavailable_error_detection() {
        assert!(is_unavailable_error("host tray tidak tersedia: no dbus"));
        assert!(!is_unavailable_error("ikon tray tidak valid"));
    }
}
