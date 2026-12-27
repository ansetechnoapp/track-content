//! Occlusion partielle : les surfaces flottantes de WebView2 restent au-dessus de
//! la page Chromium sans masquer tout le navigateur (Lot B4).

use super::cef_compositor::PixelRect;
use crate::ui_bridge::browser::BrowserViewportRect;

/// Au-delà, le découpage coûte plus qu’il n’apporte : la page est masquée.
const MAX_PARTIAL_OVERLAYS: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum OcclusionPlan {
    /// La page reste visible, privée de ces rectangles.
    Partial(Vec<PixelRect>),
    /// Les surfaces couvrent l’essentiel de la page.
    FullMask,
}

/// Convertit les surfaces logiques en pixels bornés à `viewport`, puis choisit
/// entre découpe partielle et masque complet.
pub(super) fn plan_viewport_occlusion(
    viewport: PixelRect,
    overlays: &[BrowserViewportRect],
    scale: f32,
) -> OcclusionPlan {
    let area = |rect: PixelRect| i64::from(rect.width()) * i64::from(rect.height());
    let scale = f64::from(scale);
    let mut clipped = Vec::new();
    for overlay in overlays {
        let edges = [
            overlay.x,
            overlay.y,
            overlay.x + overlay.width,
            overlay.y + overlay.height,
        ];
        if edges.iter().any(|edge| !edge.is_finite()) {
            continue;
        }
        let rect = PixelRect {
            left: ((edges[0] * scale).floor() as i32).max(viewport.left),
            top: ((edges[1] * scale).floor() as i32).max(viewport.top),
            right: ((edges[2] * scale).ceil() as i32).min(viewport.right),
            bottom: ((edges[3] * scale).ceil() as i32).min(viewport.bottom),
        };
        if rect.is_non_empty() {
            clipped.push(rect);
        }
    }
    let covered: i64 = clipped.iter().copied().map(area).sum();
    if clipped.len() > MAX_PARTIAL_OVERLAYS || covered * 4 >= area(viewport) * 3 {
        OcclusionPlan::FullMask
    } else {
        OcclusionPlan::Partial(clipped)
    }
}

#[cfg(test)]
mod tests {
    use super::{BrowserViewportRect, OcclusionPlan, PixelRect, plan_viewport_occlusion};

    const VIEWPORT: PixelRect = PixelRect {
        left: 240,
        top: 48,
        right: 1348,
        bottom: 852,
    };

    fn overlay(x: f64, y: f64, width: f64, height: f64) -> BrowserViewportRect {
        BrowserViewportRect { x, y, width, height }
    }

    #[test]
    fn overlay_beside_the_page_leaves_it_whole() {
        assert_eq!(
            plan_viewport_occlusion(VIEWPORT, &[overlay(12.0, 48.0, 200.0, 300.0)], 1.0),
            OcclusionPlan::Partial(Vec::new())
        );
    }

    #[test]
    fn popover_is_clipped_to_the_page_at_any_dpi() {
        assert_eq!(
            plan_viewport_occlusion(VIEWPORT, &[overlay(150.0, 30.0, 200.0, 120.0)], 1.5),
            OcclusionPlan::Partial(vec![PixelRect {
                left: 240,
                top: 48,
                right: 525,
                bottom: 225,
            }])
        );
    }

    #[test]
    fn large_or_numerous_overlays_mask_the_page() {
        assert_eq!(
            plan_viewport_occlusion(VIEWPORT, &[overlay(240.0, 48.0, 1100.0, 800.0)], 1.0),
            OcclusionPlan::FullMask
        );
        // Une neuvième surface ne doit jamais passer sous la page en silence.
        let small = (0..9)
            .map(|index| overlay(300.0 + 20.0 * f64::from(index), 100.0, 10.0, 10.0))
            .collect::<Vec<_>>();
        assert_eq!(plan_viewport_occlusion(VIEWPORT, &small, 1.0), OcclusionPlan::FullMask);
        assert!(matches!(
            plan_viewport_occlusion(VIEWPORT, &small[..8], 1.0),
            OcclusionPlan::Partial(rects) if rects.len() == 8
        ));
    }

    #[test]
    fn invalid_geometry_is_ignored() {
        let invalid = [
            overlay(f64::NAN, 60.0, 100.0, 100.0),
            overlay(300.0, 100.0, -50.0, 40.0),
        ];
        assert_eq!(
            plan_viewport_occlusion(VIEWPORT, &invalid, 1.0),
            OcclusionPlan::Partial(Vec::new())
        );
    }
}
