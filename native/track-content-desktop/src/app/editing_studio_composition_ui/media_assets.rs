use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum MediaAssetFilter {
    #[default]
    All,
    Video,
    Image,
    Audio,
}

impl MediaAssetFilter {
    pub(super) fn accepts(self, kind: CompositionAssetKind) -> bool {
        match self {
            Self::All => true,
            Self::Video => kind == CompositionAssetKind::Video,
            Self::Image => kind == CompositionAssetKind::Image,
            Self::Audio => kind == CompositionAssetKind::Audio,
        }
    }
}

pub(super) fn kind_filter(
    ui: &mut egui::Ui,
    assets: &[crate::editing_studio::CompositionAsset],
) -> MediaAssetFilter {
    let id = egui::Id::new("studio-media-asset-kind-filter");
    let mut selected = ui
        .ctx()
        .data(|data| data.get_temp::<MediaAssetFilter>(id))
        .unwrap_or_default();
    let count = |kind: CompositionAssetKind| {
        assets.iter().filter(|asset| asset.kind == kind).count()
    };
    let options = [
        (MediaAssetFilter::All, format!("Tous ({})", assets.len())),
        (
            MediaAssetFilter::Video,
            format!("Vidéo ({})", count(CompositionAssetKind::Video)),
        ),
        (
            MediaAssetFilter::Image,
            format!("Image fixe ({})", count(CompositionAssetKind::Image)),
        ),
        (
            MediaAssetFilter::Audio,
            format!("Audio ({})", count(CompositionAssetKind::Audio)),
        ),
    ];
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (filter, label) in options {
            if ui.selectable_label(selected == filter, label).clicked() {
                selected = filter;
            }
        }
    });
    ui.ctx().data_mut(|data| data.insert_temp(id, selected));
    selected
}

pub(super) fn add_to_timeline_button(
    ui: &mut egui::Ui,
    thumbnail_rect: egui::Rect,
    asset_id: &str,
    enabled: bool,
) -> egui::Response {
    let rect = egui::Rect::from_center_size(
        thumbnail_rect.right_bottom() + egui::vec2(-13.0, -13.0),
        egui::vec2(22.0, 22.0),
    );
    let response = ui.interact(
        rect,
        egui::Id::new(("studio-media-add", asset_id)),
        if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        },
    );
    let fill = if response.hovered() && enabled {
        ACCENT()
    } else {
        STATUS_ACCENT_BG()
    };
    ui.painter()
        .rect_filled(rect, egui::CornerRadius::same(11), fill);
    ui.painter().rect_stroke(
        rect,
        egui::CornerRadius::same(11),
        egui::Stroke::new(1.0, ACCENT()),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "+",
        bold_font(ui.ctx(), 16.0),
        if enabled { TEXT() } else { TEXT_DISABLED() },
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            enabled,
            "Ajouter au montage à la tête de lecture",
        )
    });
    let response = response.on_hover_cursor(if enabled {
            egui::CursorIcon::PointingHand
        } else {
            egui::CursorIcon::NotAllowed
        });
    if enabled {
        response.on_hover_text("Ajouter au montage à la tête de lecture")
    } else {
        response.on_disabled_hover_text(
            "Le montage est en lecture seule ou une opération média est en cours.",
        )
    }
}
