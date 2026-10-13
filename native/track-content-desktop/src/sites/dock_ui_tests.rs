//! Exercise the real dock controls without opening a database or a browser.
use super::{
    Workspace, favorites::FavoritesManager, flow_media_controls_inline, navigation_controls_enabled,
};
use crate::webview_host::EmbeddedWebViewHost;
use eframe::egui;

fn draw(ctx: &egui::Context, workspace: &mut Workspace, events: Vec<egui::Event>) -> egui::Rect {
    draw_with_width(ctx, workspace, events, 420.0).0
}

fn draw_with_width(
    ctx: &egui::Context,
    workspace: &mut Workspace,
    events: Vec<egui::Event>,
    width: f32,
) -> (egui::Rect, Option<egui::Rect>) {
    let mut panel = egui::Rect::NOTHING;
    let mut browser = None;
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1600.0, 900.0),
            )),
            events,
            ..Default::default()
        },
        |ctx| {
            panel = egui::SidePanel::right("browser-dock-regression")
                .default_width(width)
                .min_width(260.0)
                .max_width(840.0)
                .frame(egui::Frame::new())
                .show(ctx, |ui| {
                    ui.heading("Navigateur intégré");
                    ui.small("Ouvre un favori ou saisis une adresse HTTP/HTTPS. Tous les domaines sont accessibles.");
                    browser = workspace.compact_browser_ui(
                        ui,
                        &mut EmbeddedWebViewHost::default(),
                        Some(crate::layout::DockPosition::Right),
                    );
                })
                .response
                .rect;
        },
    );
    (panel, browser)
}

fn workspace() -> Workspace {
    Workspace {
        favorites: FavoritesManager::for_ui_test(),
        address: "https://flow.google.com/".into(),
        #[cfg(windows)]
        flow_mode: true,
        ..Workspace::default()
    }
}

#[test]
fn browser_dock_stays_within_requested_width_with_long_addresses() {
    for width in [260.0, 330.0, 500.0, 720.0, 840.0] {
        let ctx = egui::Context::default();
        let mut workspace = workspace();
        workspace.address = format!("https://flow.google.com/{}", "long-path/".repeat(100));
        for frame in 0..60 {
            let (panel, _) = draw_with_width(&ctx, &mut workspace, vec![], width);
            assert!(
                (panel.width() - width).abs() <= 1.0,
                "width {width}, frame {frame}: {panel:?}"
            );
        }
    }
}

#[test]
fn flow_controls_wrap_only_below_the_available_width_threshold() {
    assert!(!flow_media_controls_inline(false, 840.0));
    assert!(!flow_media_controls_inline(true, 519.0));
    assert!(flow_media_controls_inline(true, 520.0));
    assert!(flow_media_controls_inline(true, 840.0));
}

#[test]
fn navigation_is_locked_for_the_entire_import_transition() {
    assert!(navigation_controls_enabled(false));
    assert!(!navigation_controls_enabled(true));
}

#[test]
fn controlled_toolbar_keeps_the_browser_viewport_visible() {
    for width in [260.0, 520.0, 840.0] {
        let ctx = egui::Context::default();
        let mut workspace = workspace();
        #[cfg(windows)]
        workspace.flow_browser.set_ui_test_controlled();

        let (panel, browser) = draw_with_width(&ctx, &mut workspace, vec![], width);
        let browser = browser.expect("the dock should allocate its browser viewport");
        assert!(browser.height() > 250.0, "width {width}: {browser:?}");
        assert!(
            browser.min.y < panel.max.y - 250.0,
            "width {width}: {browser:?} {panel:?}"
        );
    }
}

#[test]
fn browser_dock_does_not_grow_when_idle() {
    let ctx = egui::Context::default();
    let mut workspace = workspace();
    for frame in 0..60 {
        let panel = draw(&ctx, &mut workspace, vec![]);
        assert!(
            (panel.width() - 420.0).abs() <= 1.0,
            "frame {frame}: {panel:?}"
        );
    }
}

#[test]
fn browser_dock_shrinks_and_keeps_released_width() {
    let ctx = egui::Context::default();
    let mut workspace = workspace();
    let initial = draw(&ctx, &mut workspace, vec![]);
    draw(&ctx, &mut workspace, vec![]);
    let grip = egui::pos2(initial.left(), 600.0);
    let target = grip + egui::vec2(120.0, 0.0);
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    draw(&ctx, &mut workspace, vec![egui::Event::PointerMoved(grip)]);
    draw(&ctx, &mut workspace, vec![button(grip, true)]);
    draw(
        &ctx,
        &mut workspace,
        vec![egui::Event::PointerMoved(target)],
    );
    let dragged = draw(&ctx, &mut workspace, vec![]);
    assert!(
        (dragged.width() - 300.0).abs() <= 1.0,
        "dragged: {dragged:?}"
    );
    draw(&ctx, &mut workspace, vec![button(target, false)]);
    for frame in 0..60 {
        let panel = draw(&ctx, &mut workspace, vec![]);
        assert!(
            (panel.width() - 300.0).abs() <= 1.0,
            "released frame {frame}: {panel:?}"
        );
    }
}
