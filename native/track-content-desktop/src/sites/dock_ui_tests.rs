//! Exercise the real dock controls without opening a database or a browser.
use super::{
    Workspace, browser_tabs_layout, flow_media_controls_inline, navigation_controls_enabled,
    reserve_browser_resize_grip,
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
        address: "https://flow.google.com/".into(),
        #[cfg(windows)]
        flow_mode: true,
        ..Workspace::default()
    }
}

#[cfg(windows)]
#[test]
fn native_browser_commands_wrap_without_widening_the_dock() {
    for width in [260.0, 330.0, 500.0, 720.0] {
        let ctx = egui::Context::default();
        let mut workspace = workspace();
        workspace.flow_browser.set_ui_test_controlled();
        let mut panel = egui::Rect::NOTHING;
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1600.0, 900.0),
                )),
                ..Default::default()
            },
            |ctx| {
                panel = egui::SidePanel::right("native-command-row-regression")
                    .default_width(width)
                    .min_width(260.0)
                    .max_width(840.0)
                    .frame(egui::Frame::new())
                    .show(ctx, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            let _ = ui.button("Favoris");
                            workspace.flow_browser.media_toolbar_buttons_inline_ui(ui);
                            workspace.flow_browser.project_controls_ui(ui);
                        });
                    })
                    .response
                    .rect;
            },
        );
        assert!(
            panel.width() <= width + 1.0,
            "Largeur demandée {width}, rendue {}",
            panel.width()
        );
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
fn browser_page_tabs_switch_layout_at_560_points_and_keep_the_viewport_anchored() {
    for (width, expected_wide, expected_strip) in [
        (330.0, false, 44.0),
        (559.0, false, 44.0),
        (560.0, true, 176.0),
    ] {
        let rect = egui::Rect::from_min_size(egui::pos2(24.0, 36.0), egui::vec2(width, 420.0));
        let (wide, tabs, viewport) = browser_tabs_layout(rect);
        assert_eq!(wide, expected_wide, "width {width}");
        assert!(
            (tabs.width() - expected_strip).abs() < 0.01,
            "width {width}: {tabs:?}"
        );
        assert!(viewport.width() > 0.0, "width {width}: {viewport:?}");
        assert!((viewport.width() - (width - expected_strip)).abs() < 0.01);

        for dock in [
            crate::layout::DockPosition::Right,
            crate::layout::DockPosition::Bottom,
        ] {
            let placed = reserve_browser_resize_grip(viewport, dock, 8.0);
            match dock {
                crate::layout::DockPosition::Right => {
                    assert!((placed.min.x - (viewport.min.x + 8.0)).abs() < 0.01);
                    assert_eq!(placed.min.y, viewport.min.y);
                }
                crate::layout::DockPosition::Bottom => {
                    assert!((placed.min.y - (viewport.min.y + 8.0)).abs() < 0.01);
                    assert_eq!(placed.min.x, viewport.min.x);
                }
            }
            assert!(placed.width() > 0.0 && placed.height() > 0.0);
        }
    }
}

#[cfg(windows)]
#[test]
fn blank_open_starts_the_homepage_and_requests_saved_tabs() {
    let mut workspace = Workspace::default();
    workspace.request_browser_open();
    assert_eq!(workspace.address, super::BROWSER_HOME_URL);
    assert!(workspace.open_requested);
    assert!(workspace.restore_snapshot_requested);
}

#[cfg(windows)]
#[test]
fn selecting_browser_mode_before_first_open_keeps_saved_tab_restoration() {
    let mut workspace = Workspace {
        address: super::BROWSER_HOME_URL.to_owned(),
        open_requested: true,
        ..Workspace::default()
    };

    workspace.agent_browser_mode(true).unwrap();
    workspace.ensure_browser_home_on_entry();

    assert!(workspace.flow_mode);
    assert_eq!(workspace.address, super::BROWSER_HOME_URL);
    assert!(workspace.open_requested);
    assert!(workspace.restore_snapshot_requested);
}

#[cfg(windows)]
#[test]
fn generic_pending_home_open_does_not_suppress_saved_tab_restoration() {
    let mut workspace = Workspace::default();
    workspace.flow_browser.set_ui_test_pending_home_open();

    workspace.agent_browser_mode(true).unwrap();

    assert!(workspace.flow_mode);
    assert_eq!(workspace.address, super::BROWSER_HOME_URL);
    assert!(workspace.open_requested);
    assert!(workspace.restore_snapshot_requested);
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
