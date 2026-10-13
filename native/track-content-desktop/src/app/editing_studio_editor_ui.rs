use std::collections::BTreeMap;

use super::{
    app_state::{EditingStudioLibraryTab, EditingStudioUiState},
    editing_studio_ui::{
        format_timestamp, open_comment_at_playhead, reader_ui, render_list_ui, review_panel_ui,
        timeline_group_window,
    },
    egui,
};
use crate::editing_studio::{Comment, Workspace as StudioWorkspace};

const COMPACT_WIDTH: f32 = 1100.0;
const MIN_REVIEW_WIDTH: f32 = 320.0;
const MAX_REVIEW_WIDTH: f32 = 520.0;
const PANEL_GAP: f32 = 6.0;
const RESIZE_GRIP: f32 = 6.0;

const PANEL_FILL: egui::Color32 = egui::Color32::from_rgb(250, 251, 250);
const PANEL_STROKE: egui::Color32 = egui::Color32::from_rgb(216, 224, 220);
const TIMELINE_FILL: egui::Color32 = egui::Color32::from_rgb(22, 30, 33);
const TIMELINE_CANVAS: egui::Color32 = egui::Color32::from_rgb(15, 22, 24);
const ACCENT: egui::Color32 = egui::Color32::from_rgb(0, 137, 107);

pub(super) fn render_editor_workspace(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) -> (Option<egui::Rect>, bool) {
    let side_inset = 4.0;
    let available_size =
        (ui.available_size() - egui::vec2(side_inset * 2.0, 0.0)).max(egui::vec2(1.0, 1.0));
    let compact = available_size.x < COMPACT_WIDTH;
    let review_width = workspace
        .right_width
        .clamp(MIN_REVIEW_WIDTH, MAX_REVIEW_WIDTH)
        .min((available_size.x * 0.43).max(MIN_REVIEW_WIDTH));
    let library_width = if compact {
        0.0
    } else {
        workspace.left_width.clamp(250.0, 340.0)
    };
    let left_gutter = if compact {
        0.0
    } else {
        PANEL_GAP * 2.0 + RESIZE_GRIP
    };
    let right_gutter = 3.0 + RESIZE_GRIP;
    let center_width =
        (available_size.x - library_width - review_width - left_gutter - right_gutter).max(260.0);
    let timeline_share = if compact { 0.30 } else { 0.43 };
    let minimum_timeline_height = if compact { 120.0 } else { 142.0 };
    let timeline_height = workspace
        .timeline_height
        .clamp(190.0, 360.0)
        .min((available_size.y * timeline_share).max(minimum_timeline_height));
    let upper_height = (available_size.y - timeline_height - PANEL_GAP).clamp(180.0, 559.0);
    let mut add_render_requested = false;

    let (reader_rect, left_delta, right_delta) = ui
        .horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(side_inset);
            let mut left_delta = 0.0;
            if !compact {
                let add_render = ui
                    .allocate_ui_with_layout(
                        egui::vec2(library_width, upper_height),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| library_panel_ui(ui, workspace, editor_ui, Some(upper_height)),
                    )
                    .inner;
                add_render_requested |= add_render;
                ui.add_space(PANEL_GAP);
                let grip = resize_grip(ui, upper_height, true);
                ui.add_space(PANEL_GAP);
                if grip.dragged() {
                    left_delta = ui.input(|i| i.pointer.delta().x);
                }
            }

            let mut reader_rect = None;
            ui.allocate_ui_with_layout(
                egui::vec2(center_width, upper_height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    reader_rect = player_panel_ui(ui, workspace, upper_height);
                },
            );
            ui.add_space(1.5);
            let review_grip = resize_grip(ui, upper_height, false);
            ui.add_space(1.5);
            let right_delta = if review_grip.dragged() {
                ui.input(|i| i.pointer.delta().x)
            } else {
                0.0
            };
            ui.allocate_ui_with_layout(
                egui::vec2(review_width, upper_height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    egui::Frame::new()
                        .fill(PANEL_FILL)
                        .stroke(egui::Stroke::new(1.0, PANEL_STROKE))
                        .corner_radius(egui::CornerRadius::same(8))
                        .inner_margin(egui::Margin::same(12))
                        .show(ui, |ui| review_panel_ui(ui, workspace, ctx));
                },
            );
            (reader_rect, left_delta, right_delta)
        })
        .inner;

    if left_delta != 0.0 && !compact {
        workspace.left_width = (workspace.left_width + left_delta).clamp(250.0, 340.0);
    }
    if right_delta != 0.0 {
        workspace.right_width =
            (workspace.right_width - right_delta).clamp(MIN_REVIEW_WIDTH, MAX_REVIEW_WIDTH);
    }

    if compact && editor_ui.library_drawer_open {
        if let Some(response) = egui::Window::new("Bibliothèque")
            .id(egui::Id::new("editing-studio-library-drawer"))
            .default_pos(egui::pos2(32.0, 150.0))
            .default_width(286.0)
            .resizable(true)
            .show(ctx, |ui| library_panel_ui(ui, workspace, editor_ui, None))
        {
            add_render_requested |= response.inner.unwrap_or(false);
        }
    }

    let available_width = ui.available_width();
    ui.spacing_mut().item_spacing.y = 0.0;
    let grip = ui.allocate_response(egui::vec2(available_width, 6.0), egui::Sense::drag());
    ui.painter().hline(
        grip.rect.x_range(),
        grip.rect.center().y,
        egui::Stroke::new(
            1.0,
            if grip.hovered() || grip.dragged() {
                ACCENT
            } else {
                PANEL_STROKE
            },
        ),
    );
    if grip.dragged() {
        workspace.timeline_height = (workspace.timeline_height
            - ui.input(|input| input.pointer.delta().y))
        .clamp(190.0, 360.0);
    }
    editor_timeline_ui(ui, ctx, workspace, timeline_height);
    (reader_rect, add_render_requested)
}

fn resize_grip(ui: &mut egui::Ui, height: f32, left: bool) -> egui::Response {
    let grip = ui.allocate_response(egui::vec2(RESIZE_GRIP, height), egui::Sense::drag());
    ui.painter().vline(
        grip.rect.center().x,
        grip.rect.y_range(),
        egui::Stroke::new(
            1.0,
            if grip.hovered() || grip.dragged() {
                ACCENT
            } else {
                PANEL_STROKE
            },
        ),
    );
    if left {
        grip.on_hover_text("Glisser pour redimensionner la bibliothèque")
    } else {
        grip.on_hover_text("Glisser pour redimensionner les commentaires")
    }
}

fn player_panel_ui(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    height: f32,
) -> Option<egui::Rect> {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("LECTEUR PROGRAMME").small().strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if workspace.frame_index.is_none() && workspace.current_version().is_some() {
                ui.small("Indexation précise des images…");
                ui.spinner();
            } else {
                ui.label(egui::RichText::new("16:9 · aperçu proposé").small().weak());
            }
        });
    });
    ui.add_space(4.0);
    reader_ui(ui, workspace, height - 24.0)
}

fn library_panel_ui(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    minimum_height: Option<f32>,
) -> bool {
    let mut add_render_requested = false;
    egui::Frame::new()
        .fill(PANEL_FILL)
        .stroke(egui::Stroke::new(1.0, PANEL_STROKE))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::same(11))
        .show(ui, |ui| {
            if let Some(height) = minimum_height {
                ui.set_min_height((height - 22.0).max(0.0));
            }
            ui.horizontal(|ui| {
                library_tab(
                    ui,
                    editor_ui,
                    EditingStudioLibraryTab::Compositions,
                    "Compositions",
                );
                library_tab(ui, editor_ui, EditingStudioLibraryTab::Assets, "Assets");
                library_tab(ui, editor_ui, EditingStudioLibraryTab::Renders, "Rendus");
            });
            ui.add_space(9.0);
            ui.add(
                egui::TextEdit::singleline(&mut editor_ui.library_search)
                    .desired_width(ui.available_width())
                    .hint_text("Rechercher dans le projet…"),
            );
            ui.add_space(10.0);

            match editor_ui.library_tab {
                EditingStudioLibraryTab::Compositions => compositions_tab(ui),
                EditingStudioLibraryTab::Assets => assets_tab(ui),
                EditingStudioLibraryTab::Renders => {
                    ui.horizontal(|ui| {
                        if ui.small_button("Actualiser").clicked() {
                            workspace.refresh(true);
                        }
                        if ui.small_button("＋ Ajouter un rendu…").clicked() {
                            add_render_requested = true;
                        }
                    });
                    ui.add_space(8.0);
                    ui.separator();
                    render_list_ui(ui, workspace, &editor_ui.library_search);
                }
            }
        });
    add_render_requested
}

fn library_tab(
    ui: &mut egui::Ui,
    editor_ui: &mut EditingStudioUiState,
    tab: EditingStudioLibraryTab,
    label: &str,
) {
    let selected = editor_ui.library_tab == tab;
    let response = ui.selectable_label(selected, label);
    if response.clicked() {
        editor_ui.library_tab = tab;
    }
}

fn compositions_tab(ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("SÉQUENCES").small().strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_enabled(false, egui::Button::new("＋"))
                .on_hover_text(
                    "La création de compositions sera disponible avec le modèle d’édition.",
                );
        });
    });
    ui.separator();
    ui.add_space(10.0);
    egui::Frame::new()
        .fill(egui::Color32::from_rgb(244, 247, 245))
        .stroke(egui::Stroke::new(1.0, PANEL_STROKE))
        .corner_radius(egui::CornerRadius::same(7))
        .inner_margin(egui::Margin::same(14))
        .show(ui, |ui| {
            ui.strong("Aucune composition enregistrée");
            ui.add_space(5.0);
            ui.label("Les séquences du projet apparaîtront ici.");
            ui.add_space(10.0);
            ui.add_enabled(false, egui::Button::new("＋ Nouvelle composition"))
                .on_hover_text("La composition et son historique d’édition restent à définir.");
        });
    ui.add_space(8.0);
    ui.label(
        egui::RichText::new("ÉDITEUR MULTIPISTE · PROPOSITION")
            .small()
            .weak(),
    );
}

fn assets_tab(ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("MÉDIAS DU PROJET").small().strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_enabled(false, egui::Button::new("Importer"))
                .on_hover_text(
                    "L’import et la reliaison des sources ne sont pas encore disponibles.",
                );
        });
    });
    ui.separator();
    ui.add_space(10.0);
    egui::Frame::new()
        .fill(egui::Color32::from_rgb(244, 247, 245))
        .stroke(egui::Stroke::new(1.0, PANEL_STROKE))
        .corner_radius(egui::CornerRadius::same(7))
        .inner_margin(egui::Margin::same(14))
        .show(ui, |ui| {
            ui.strong("Bibliothèque Assets proposée");
            ui.add_space(5.0);
            ui.label("Aucune source média n’est gérée par cette vue pour le moment.");
        });
}

fn editor_timeline_ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    height: f32,
) {
    egui::Frame::new()
        .fill(TIMELINE_FILL)
        .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(47, 61, 64)))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.spacing_mut().interact_size.y = 27.0;
            let toolbar = ui.horizontal_wrapped(|ui| {
                ui.heading(
                    egui::RichText::new("Timeline").color(egui::Color32::from_rgb(233, 239, 237)),
                );
                ui.separator();
                ui.label(
                    egui::RichText::new(if workspace.current_version().is_some() {
                        "Rendu sélectionné · lecture seule"
                    } else {
                        "Aucune composition active"
                    })
                    .small()
                    .color(egui::Color32::from_rgb(177, 190, 187)),
                );
                ui.add_enabled(false, egui::Button::new("Annuler"));
                ui.add_enabled(false, egui::Button::new("Rétablir"));
                egui::Frame::new()
                    .fill(egui::Color32::from_rgb(0, 107, 87))
                    .corner_radius(egui::CornerRadius::same(5))
                    .inner_margin(egui::Margin::symmetric(11, 5))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new("Sélection")
                                .small()
                                .strong()
                                .color(egui::Color32::WHITE),
                        );
                    });
                for tool in ["Lame", "Aimant", "Lier", "+ Piste"] {
                    ui.add_enabled(false, egui::Button::new(tool))
                        .on_hover_text("L’édition des clips sera activée avec les compositions.");
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Ajuster").clicked() {
                        workspace.timeline_zoom = 1.0;
                        workspace.timeline_start_seconds = 0.0;
                    }
                    if ui.small_button("＋").clicked() {
                        workspace.zoom_timeline(1.4);
                    }
                    if ui.small_button("−").clicked() {
                        workspace.zoom_timeline(1.0 / 1.4);
                    }
                    ui.label(format!(
                        "Zoom {} %",
                        (workspace.timeline_zoom * 100.0).round() as u32
                    ));
                });
            });
            let toolbar_height = toolbar.response.rect.height();

            let (rect, response) = ui.allocate_exact_size(
                egui::vec2(
                    ui.available_width(),
                    (height - toolbar_height - 40.0).max(48.0),
                ),
                egui::Sense::click_and_drag(),
            );
            paint_timeline(ui, workspace, rect, &response);
            ui.horizontal(|ui| {
                ui.small("Verrouiller · afficher · solo/muet");
                ui.separator();
                ui.small("Marqueurs de commentaire liés à l’image");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.small("PROPOSITION · MULTIPISTE");
                });
            });
        });
    timeline_group_window(ctx, workspace);
}

fn paint_timeline(
    ui: &egui::Ui,
    workspace: &mut StudioWorkspace,
    rect: egui::Rect,
    response: &egui::Response,
) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, egui::CornerRadius::same(4), TIMELINE_CANVAS);
    let duration = workspace
        .current_version()
        .map_or(0.0, |version| version.duration_seconds());
    let header_width = (rect.width() * 0.115).clamp(118.0, 184.0);
    let ruler_height = 30.0_f32.min(rect.height() * 0.25);
    let row_count = if rect.height() >= 174.0 { 4 } else { 2 };
    let row_height = ((rect.height() - ruler_height) / row_count as f32).max(28.0);
    let timeline_left = rect.left() + header_width;
    let timeline_width = (rect.right() - timeline_left - 4.0).max(1.0);
    let span = if duration > 0.0 {
        (duration / workspace.timeline_zoom as f64).clamp(0.1, duration)
    } else {
        0.0
    };
    let start = if duration > 0.0 {
        workspace
            .timeline_start_seconds
            .clamp(0.0, (duration - span).max(0.0))
    } else {
        0.0
    };
    let end = (start + span).min(duration);
    let px_per_second = if span > 0.0 {
        timeline_width as f64 / span
    } else {
        0.0
    };

    painter.rect_filled(
        egui::Rect::from_min_size(rect.min, egui::vec2(header_width, rect.height())),
        egui::CornerRadius::same(4),
        egui::Color32::from_rgb(19, 27, 30),
    );
    let tracks: [(&str, &str); 4] = [
        ("V2", "TITRES"),
        ("V1", "VIDÉO"),
        ("A1", "VOIX OFF"),
        ("A2", "MUSIQUE"),
    ];
    for tick in 0..=8 {
        let ratio = tick as f32 / 8.0;
        let x = timeline_left + timeline_width * ratio;
        painter.line_segment(
            [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
            egui::Stroke::new(1.0, egui::Color32::from_rgb(45, 58, 61)),
        );
        if duration > 0.0 {
            let seconds = start + (end - start) * ratio as f64;
            painter.text(
                egui::pos2(x + 4.0, rect.top() + 4.0),
                egui::Align2::LEFT_TOP,
                format_timestamp(seconds),
                egui::FontId::monospace(9.0),
                egui::Color32::from_rgb(179, 192, 189),
            );
        }
    }

    let visible_tracks = if row_count == 2 {
        &tracks[1..3]
    } else {
        &tracks[..]
    };
    for (index, (code, label)) in visible_tracks.iter().enumerate() {
        let row_top = rect.top() + ruler_height + row_height * index as f32;
        let row = egui::Rect::from_min_size(
            egui::pos2(rect.left(), row_top),
            egui::vec2(rect.width(), row_height.min(rect.bottom() - row_top)),
        );
        painter.rect_filled(
            row,
            egui::CornerRadius::ZERO,
            if index % 2 == 0 {
                egui::Color32::from_rgb(22, 31, 34)
            } else {
                egui::Color32::from_rgb(25, 34, 37)
            },
        );
        painter.line_segment(
            [row.left_bottom(), row.right_bottom()],
            egui::Stroke::new(1.0, egui::Color32::from_rgb(49, 62, 64)),
        );
        painter.text(
            egui::pos2(rect.left() + 12.0, row.center().y - 5.0),
            egui::Align2::LEFT_CENTER,
            *code,
            egui::FontId::proportional(12.0),
            egui::Color32::from_rgb(228, 236, 233),
        );
        painter.text(
            egui::pos2(rect.left() + 39.0, row.center().y - 5.0),
            egui::Align2::LEFT_CENTER,
            *label,
            egui::FontId::proportional(9.0),
            egui::Color32::from_rgb(153, 170, 166),
        );
        for (label, x) in [
            ("Voir", rect.left() + header_width - 50.0),
            ("Verrou", rect.left() + header_width - 34.0),
        ] {
            painter.text(
                egui::pos2(x, row.center().y + 8.0),
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::proportional(7.0),
                egui::Color32::from_rgb(102, 120, 118),
            );
        }
    }

    let mut comment_groups: BTreeMap<i32, Vec<&Comment>> = BTreeMap::new();
    if duration > 0.0 {
        for comment in &workspace.comments {
            let seconds = comment.timestamp_us as f64 / 1_000_000.0;
            if seconds < start || seconds > end {
                continue;
            }
            let x = timeline_left + ((seconds - start) * px_per_second) as f32;
            comment_groups
                .entry((x / 9.0).round() as i32)
                .or_default()
                .push(comment);
        }
    }

    let video_row_index = if row_count == 2 { 0 } else { 1 };
    if duration > 0.0 {
        let clip_top = rect.top() + ruler_height + row_height * video_row_index as f32 + 6.0;
        let clip_bottom =
            rect.top() + ruler_height + row_height * (video_row_index + 1) as f32 - 6.0;
        let clip = egui::Rect::from_min_max(
            egui::pos2(timeline_left + 2.0, clip_top),
            egui::pos2(timeline_left + timeline_width - 2.0, clip_bottom),
        );
        painter.rect_filled(
            clip,
            egui::CornerRadius::same(5),
            egui::Color32::from_rgb(39, 66, 84),
        );
        painter.rect_stroke(
            clip,
            egui::CornerRadius::same(5),
            egui::Stroke::new(1.0, egui::Color32::from_rgb(83, 119, 144)),
            egui::StrokeKind::Inside,
        );
        let version_number = workspace
            .current_version()
            .map_or(0, |version| version.version_number);
        painter.text(
            clip.left_top() + egui::vec2(9.0, 8.0),
            egui::Align2::LEFT_TOP,
            format!("Rendu · Version {version_number} · lecture seule"),
            egui::FontId::proportional(10.0),
            egui::Color32::from_rgb(230, 239, 238),
        );
    } else {
        painter.text(
            egui::pos2(
                timeline_left + 12.0,
                rect.top() + ruler_height + row_height * 0.55,
            ),
            egui::Align2::LEFT_CENTER,
            "Sélectionnez un rendu dans Rendus pour afficher sa durée.",
            egui::FontId::proportional(10.0),
            egui::Color32::from_rgb(151, 168, 165),
        );
    }

    let marker_y = rect.top() + ruler_height - 5.0;
    for comments in comment_groups.values() {
        let comment = comments[0];
        let seconds = comment.timestamp_us as f64 / 1_000_000.0;
        let x = timeline_left + ((seconds - start) * px_per_second) as f32;
        let color = if comments.iter().any(|item| item.status == "to_verify") {
            egui::Color32::from_rgb(115, 180, 236)
        } else if comments.iter().any(|item| item.status == "resolved") {
            egui::Color32::from_rgb(91, 164, 126)
        } else {
            egui::Color32::from_rgb(238, 185, 77)
        };
        let marker = [
            egui::pos2(x, marker_y - 5.0),
            egui::pos2(x - 5.0, marker_y + 4.0),
            egui::pos2(x + 5.0, marker_y + 4.0),
        ];
        painter.add(egui::Shape::convex_polygon(
            marker.to_vec(),
            color,
            egui::Stroke::NONE,
        ));
        if comments.len() > 1 {
            painter.text(
                egui::pos2(x + 7.0, marker_y - 3.0),
                egui::Align2::LEFT_CENTER,
                comments.len().to_string(),
                egui::FontId::proportional(9.0),
                egui::Color32::WHITE,
            );
        }
    }

    if duration > 0.0 {
        let playhead_x =
            timeline_left + ((workspace.current_time_seconds - start) * px_per_second) as f32;
        painter.line_segment(
            [
                egui::pos2(playhead_x, rect.top() + ruler_height - 1.0),
                egui::pos2(playhead_x, rect.bottom()),
            ],
            egui::Stroke::new(2.0, egui::Color32::from_rgb(28, 180, 143)),
        );
        painter.circle_filled(
            egui::pos2(playhead_x, rect.top() + ruler_height),
            4.0,
            egui::Color32::from_rgb(28, 180, 143),
        );
    }

    if (response.clicked() || response.dragged()) && duration > 0.0 {
        if let Some(pointer) = response.interact_pointer_pos() {
            let marker_hit = comment_groups
                .values()
                .find(|comments| {
                    let seconds = comments[0].timestamp_us as f64 / 1_000_000.0;
                    let x = timeline_left + ((seconds - start) * px_per_second) as f32;
                    (x - pointer.x).abs() < 8.0 && (marker_y - pointer.y).abs() < 10.0
                })
                .map(|comments| {
                    comments
                        .iter()
                        .map(|comment| comment.comment_id.clone())
                        .collect::<Vec<_>>()
                });
            if let Some(ids) = marker_hit {
                if ids.len() > 1 {
                    workspace.timeline_group = Some(ids);
                } else if let Some(id) = ids.first() {
                    open_comment_at_playhead(workspace, id);
                }
            } else if pointer.x >= timeline_left {
                let ratio = ((pointer.x - timeline_left) / timeline_width).clamp(0.0, 1.0);
                workspace.seek_seconds(start + (end - start) * ratio as f64);
            }
        }
    }
    if response.hovered() && ui.input(|input| input.modifiers.ctrl) {
        let delta = ui.input(|input| input.raw_scroll_delta.y);
        if delta.abs() > 0.0 {
            workspace.zoom_timeline(if delta > 0.0 { 1.12 } else { 1.0 / 1.12 });
        }
    }
}
