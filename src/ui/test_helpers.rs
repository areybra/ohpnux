//! Helper test UI bersama (AccessKit, frame loop, klik, ketik, SetValue).

//! Test headless untuk seluruh layar, modal, shortcut, pengaturan, laporan, dan log.

use crate::app::{AppEnv, ControlCenterApp};
use crate::config::StateFile;
use crate::fake_backend::FakeBackend;
use crate::model::Settings;
use crate::proxy::EgressRuntime;
use crate::worker::WorkerConfig;
use eframe::egui::accesskit::{self, Node, NodeId, Role};
use eframe::egui::{Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

pub(crate) const SIZE: Vec2 = Vec2::new(1120.0, 740.0);

pub(crate) fn temp_home(tag: &str) -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let n = N.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("openhop-cc-ui-{tag}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

pub(crate) fn make_app(
    backend: Arc<FakeBackend>,
    home: PathBuf,
    initial_refresh: bool,
) -> (Context, ControlCenterApp) {
    let ctx = Context::default();
    ctx.enable_accesskit();
    let env = AppEnv::for_home(home.clone());
    let settings = Settings::for_home(&home);
    let app = ControlCenterApp::new(
        backend,
        &ctx,
        None,
        Some("tray tidak tersedia di test".into()),
        None,
        env,
        settings,
        WorkerConfig {
            interval_secs: 3600,
            slow_after: Duration::from_secs(90),
            initial_refresh,
            ..WorkerConfig::default()
        },
        EgressRuntime::in_memory(),
        StateFile::default(),
        None,
    );
    (ctx, app)
}

pub(crate) fn raw_for(size: Vec2, events: Vec<Event>) -> RawInput {
    RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
        events,
        ..Default::default()
    }
}

pub(crate) fn frame_out(
    ctx: &Context,
    app: &mut ControlCenterApp,
    size: Vec2,
    events: Vec<Event>,
) -> egui::FullOutput {
    let raw = raw_for(size, events);
    let mut out = ctx.run_ui(raw, |ui| {
        let c = ui.ctx().clone();
        app.poll(&c);
        app.render(ui);
    });
    out.textures_delta.clear();
    out
}

pub(crate) fn frame_at(ctx: &Context, app: &mut ControlCenterApp, size: Vec2, events: Vec<Event>) {
    let _ = frame_out(ctx, app, size, events);
}

pub(crate) fn frame(ctx: &Context, app: &mut ControlCenterApp) {
    frame_at(ctx, app, SIZE, Vec::new());
}

pub(crate) fn nodes_of(out: &egui::FullOutput) -> Vec<(NodeId, Node)> {
    out.platform_output
        .accesskit_update
        .as_ref()
        .map(|u| u.nodes.clone())
        .unwrap_or_default()
}

pub(crate) fn pump_until(
    ctx: &Context,
    app: &mut ControlCenterApp,
    timeout: Duration,
    pred: impl Fn(&ControlCenterApp) -> bool,
) -> bool {
    let start = Instant::now();
    loop {
        frame(ctx, app);
        if pred(app) {
            return true;
        }
        if start.elapsed() > timeout {
            return false;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

pub(crate) fn ready_app(tag: &str) -> (Context, ControlCenterApp, Arc<FakeBackend>, PathBuf) {
    let home = temp_home(tag);
    let backend = Arc::new(FakeBackend::new());
    let (ctx, mut app) = make_app(backend.clone(), home.clone(), true);
    assert!(
        pump_until(&ctx, &mut app, Duration::from_secs(3), |a| a
            .snapshot
            .is_some()),
        "snapshot awal tidak datang"
    );
    (ctx, app, backend, home)
}

pub(crate) fn get_nodes_at(
    ctx: &Context,
    app: &mut ControlCenterApp,
    size: Vec2,
) -> Vec<(NodeId, Node)> {
    nodes_of(&frame_out(ctx, app, size, Vec::new()))
}

pub(crate) fn get_nodes(ctx: &Context, app: &mut ControlCenterApp) -> Vec<(NodeId, Node)> {
    get_nodes_at(ctx, app, SIZE)
}

pub(crate) fn find_where(
    nodes: &[(NodeId, Node)],
    pred: impl Fn(&Node) -> bool,
) -> Option<(NodeId, Node)> {
    nodes.iter().find(|(_, n)| pred(n)).cloned()
}

pub(crate) fn find_role_label(nodes: &[(NodeId, Node)], role: Role, label: &str) -> Option<NodeId> {
    find_where(nodes, |n| n.role() == role && n.label() == Some(label)).map(|(id, _)| id)
}

pub(crate) fn find_button(nodes: &[(NodeId, Node)], label: &str) -> Option<NodeId> {
    find_role_label(nodes, Role::Button, label)
}

pub(crate) fn has_text(nodes: &[(NodeId, Node)], text: &str) -> bool {
    nodes
        .iter()
        .any(|(_, n)| n.value() == Some(text) || n.label() == Some(text))
}

pub(crate) fn accesskit_click(id: NodeId) -> Event {
    Event::AccessKitActionRequest(accesskit::ActionRequest {
        action: accesskit::Action::Click,
        target_tree: accesskit::TreeId::ROOT,
        target_node: id,
        data: None,
    })
}

pub(crate) fn accesskit_set_value(id: NodeId, value: &str) -> Event {
    Event::AccessKitActionRequest(accesskit::ActionRequest {
        action: accesskit::Action::SetValue,
        target_tree: accesskit::TreeId::ROOT,
        target_node: id,
        data: Some(accesskit::ActionData::Value(value.into())),
    })
}

pub(crate) fn accesskit_focus(id: NodeId) -> Event {
    Event::AccessKitActionRequest(accesskit::ActionRequest {
        action: accesskit::Action::Focus,
        target_tree: accesskit::TreeId::ROOT,
        target_node: id,
        data: None,
    })
}

pub(crate) fn click_node_at(ctx: &Context, app: &mut ControlCenterApp, size: Vec2, id: NodeId) {
    frame_at(ctx, app, size, vec![accesskit_click(id)]);
}

pub(crate) fn click_node(ctx: &Context, app: &mut ControlCenterApp, id: NodeId) {
    click_node_at(ctx, app, SIZE, id);
}

pub(crate) fn click_button_at(
    ctx: &Context,
    app: &mut ControlCenterApp,
    size: Vec2,
    label: &str,
) -> bool {
    let nodes = get_nodes_at(ctx, app, size);
    let Some(id) = find_button(&nodes, label) else {
        return false;
    };
    click_node_at(ctx, app, size, id);
    true
}

pub(crate) fn click_button(ctx: &Context, app: &mut ControlCenterApp, label: &str) -> bool {
    click_button_at(ctx, app, SIZE, label)
}

pub(crate) fn click_role_label(
    ctx: &Context,
    app: &mut ControlCenterApp,
    role: Role,
    label: &str,
) -> bool {
    let nodes = get_nodes(ctx, app);
    let Some(id) = find_role_label(&nodes, role, label) else {
        return false;
    };
    click_node(ctx, app, id);
    true
}

pub(crate) fn set_text_at(
    ctx: &Context,
    app: &mut ControlCenterApp,
    size: Vec2,
    id: NodeId,
    text: &str,
) {
    frame_at(ctx, app, size, vec![accesskit_set_value(id, text)]);
}

pub(crate) fn text_input_where(
    nodes: &[(NodeId, Node)],
    pred: impl Fn(&str, &str) -> bool,
) -> Option<NodeId> {
    find_where(nodes, |n| {
        matches!(n.role(), Role::TextInput | Role::MultilineTextInput)
            && pred(n.value().unwrap_or(""), n.placeholder().unwrap_or(""))
    })
    .map(|(id, _)| id)
}

pub(crate) fn checkboxes_sorted_y(nodes: &[(NodeId, Node)]) -> Vec<(NodeId, Node)> {
    let mut boxes: Vec<(NodeId, Node)> = nodes
        .iter()
        .filter(|(_, n)| n.role() == Role::CheckBox)
        .cloned()
        .collect();
    boxes.sort_by(|a, b| {
        let ay = a.1.bounds().map(|r| r.y0).unwrap_or(0.0);
        let by = b.1.bounds().map(|r| r.y0).unwrap_or(0.0);
        ay.partial_cmp(&by).unwrap_or(std::cmp::Ordering::Equal)
    });
    boxes
}

pub(crate) fn key_event(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

pub(crate) fn key_press(ctx: &Context, app: &mut ControlCenterApp, key: Key, modifiers: Modifiers) {
    frame_at(ctx, app, SIZE, vec![key_event(key, modifiers)]);
}

pub(crate) fn click_pointer_at(ctx: &Context, app: &mut ControlCenterApp, id: egui::Id) {
    let pos = ctx
        .read_response(id)
        .map(|r| r.rect.center())
        .unwrap_or(Pos2::new(6.0, 6.0));
    frame_at(ctx, app, SIZE, vec![Event::PointerMoved(pos)]);
    frame_at(
        ctx,
        app,
        SIZE,
        vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        }],
    );
    frame_at(
        ctx,
        app,
        SIZE,
        vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }],
    );
}
