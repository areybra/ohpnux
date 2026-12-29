//! openhop Control Center library — logika backend yang dapat digunakan
//! baik oleh UI egui maupun frontend Tauri.

pub mod app;
pub mod commands;
pub mod config;
pub mod egress;
#[cfg(test)]
pub(crate) mod fake_backend;
pub mod i18n;
pub mod icon;
pub mod model;
pub mod proxy;
pub mod report;
pub mod single_instance;
pub mod sources;
pub mod tray;
pub mod ui;
pub mod util;
pub mod worker;

// Re-export yang sering dipakai frontend Tauri.
pub use app::{AppEnv, ControlCenterApp, ModalKind, StopKind, VIEWS_ADVANCED, VIEWS_BOTH, View};
pub use config::{StateFile, validate_settings};
pub use egress::ProxyKind;
pub use model::{APP_NAME, APP_VERSION, EgressMode, Health, Language, Settings, Snapshot};
pub use proxy::{EgressRuntime, ProxyServer};
pub use sources::{Backend, RealBackend};
pub use worker::{WorkerConfig, WorkerHandle};
