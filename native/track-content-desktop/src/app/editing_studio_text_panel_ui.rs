//! Onglet « Texte » de l'atelier Texte & audio : calques texte natifs posés sur la timeline.

use super::{
    app_state::{EditingStudioUiState, TextAudioCompactPanel},
    editing_studio_theme::{
        ACCENT, PANEL, PANEL_RAISED, SEPARATOR, TEXT, TEXT_DISABLED, TEXT_MUTED, bold_font,
    },
    egui,
};
use crate::editing_studio::{CompositionEditorState, TextPresetKind, Workspace as StudioWorkspace};

/// Payload de glisser-déposer partagé par la timeline « Texte & audio » et celle de « Montage vidéo ».
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct TextInsertDragPayload {
    pub preset: TextPresetKind,
}

const CANVAS_SWATCH: egui::Color32 = egui::Color32::from_rgb(10, 13, 16);
const CYAN_SWATCH: egui::Color32 = egui::Color32::from_rgb(0, 193, 205);

/// Rendu de la vignette d'un style : calque optionnel, cadre optionnel, couleur d'exemple.
struct TextPresetSpec {
    preset: TextPresetKind,
    title: &'static str,
    sample: &'static str,
    subtitle: &'static str,
    plate: Option<(egui::Color32, u8)>,
    border: Option<egui::Color32>,
    foreground: egui::Color32,
}

const TEXT_PRESET_SPECS: [TextPresetSpec; 5] = [
    TextPresetSpec {
        preset: TextPresetKind::MainTitle,
        title: "Titre principal",
        sample: "TITRE",
        subtitle: "88 px · contour + ombre",
        plate: None,
        border: None,
        foreground: egui::Color32::from_rgb(255, 255, 255),
    },
    TextPresetSpec {
        preset: TextPresetKind::Subtitle,
        title: "Sous-titre bas",
        sample: "Sous-titre",
        subtitle: "46 px · bandeau bas",
        plate: Some((egui::Color32::from_rgba_premultiplied(16, 23, 25, 204), 8)),
        border: None,
        foreground: egui::Color32::from_rgb(255, 255, 255),
    },
    TextPresetSpec {
        preset: TextPresetKind::AccentBadge,
        title: "Badge accent",
        sample: "POINT CLÉ",
        subtitle: "50 px · pilule accent",
        plate: Some((CYAN_SWATCH, 22)),
        border: None,
        foreground: egui::Color32::from_rgb(15, 20, 24),
    },
    TextPresetSpec {
        preset: TextPresetKind::FramedCallout,
        title: "Carton encadré",
        sample: "À retenir",
        subtitle: "54 px · cadre accent",
        plate: Some((egui::Color32::from_rgba_premultiplied(18, 24, 30, 224), 12)),
        border: Some(CYAN_SWATCH),
        foreground: egui::Color32::from_rgb(255, 255, 255),
    },
    TextPresetSpec {
        preset: TextPresetKind::HighlightYellow,
        title: "Surligné impact",
        sample: "MOT CLÉ",
        subtitle: "68 px · contour épais",
        plate: None,
        border: None,
        foreground: egui::Color32::from_rgb(255, 211, 78),
    },
];

/// Style de texte en cours de glissement depuis l'onglet Texte, s'il y en a un.
pub(super) fn dragged_text_preset(ctx: &egui::Context) -> Option<TextPresetKind> {
    egui::DragAndDrop::payload::<TextInsertDragPayload>(ctx)
        .as_deref()
        .map(|payload| payload.preset)
}

/// Effets d'interface à appliquer après chaque insertion réussie d'un clip texte.
pub(super) fn on_text_clip_inserted(editor_ui: &mut EditingStudioUiState, clip_id: &str) {
    editor_ui.text_audio_selected_passage = None;
    editor_ui.text_audio_selected_token = None;
    editor_ui.text_audio_selected_group = None;
    editor_ui.text_audio_timeline_reveal_clip_id = Some(clip_id.to_owned());
    editor_ui.text_audio_script_last_clip_id = Some(clip_id.to_owned());
    editor_ui.text_audio_open_text_inspector = true;
}

pub(super) fn panel_contents(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    compact: bool,
) {
    let can_add_text = workspace.composition.can_add_text_clip();
    let disabled_tooltip = text_insert_tooltip(&workspace.composition);
    let mut pending: Option<TextPresetKind> = None;

    ui.label(egui::RichText::new("Texte").strong().color(TEXT()));
    ui.label(
        egui::RichText::new("Titres, textes simples et styles rapides à poser sur la timeline.")
            .small()
            .color(TEXT_MUTED()),
    );
    ui.add_space(8.0);
    ui.add(
        egui::TextEdit::singleline(&mut editor_ui.text_audio_text_search)
            .hint_text("Filtrer un style de texte…")
            .desired_width(ui.available_width()),
    );
    ui.add_space(10.0);

    ui.label(
        egui::RichText::new("Ajouter du texte")
            .strong()
            .color(TEXT()),
    );
    ui.add_space(4.0);
    let tile_width = ui.available_width().clamp(72.0, 96.0);
    text_tile(
        ui,
        "default",
        tile_width,
        96.0,
        None,
        can_add_text,
        disabled_tooltip,
        &mut pending,
    );

    ui.add_space(10.0);
    ui.label(
        egui::RichText::new("Styles & modèles de texte")
            .strong()
            .color(TEXT()),
    );
    ui.add_space(4.0);
    let query = editor_ui.text_audio_text_search.trim().to_lowercase();
    let visible: Vec<&TextPresetSpec> = TEXT_PRESET_SPECS
        .iter()
        .filter(|spec| preset_matches(&query, spec))
        .collect();
    if visible.is_empty() {
        ui.small(format!("Aucun style ne correspond à « {} ».", query.trim()));
    } else {
        const GAP: f32 = 8.0;
        const TARGET_SIZE: f32 = 96.0;
        let available_w = ui.available_width();
        let cols = (((available_w + GAP) / (TARGET_SIZE + GAP)).floor() as usize).clamp(1, 3);
        let card_w = ((available_w - (cols - 1) as f32 * GAP) / cols as f32)
            .floor()
            .max(72.0);
        for chunk in visible.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                for spec in chunk {
                    text_tile(
                        ui,
                        spec.title,
                        card_w,
                        118.0,
                        Some(spec),
                        can_add_text,
                        disabled_tooltip,
                        &mut pending,
                    );
                }
            });
            ui.add_space(GAP);
        }
    }

    let inserted = pending.and_then(|preset| workspace.composition.add_text_preset_clip(preset));
    if let Some(clip_id) = inserted.as_deref() {
        on_text_clip_inserted(editor_ui, clip_id);
    }
    let selection_is_text = workspace
        .composition
        .selected_clip_id
        .as_deref()
        .is_some_and(|clip_id| is_text_clip(&workspace.composition, clip_id));

    let text_clip_count = workspace
        .composition
        .active
        .as_ref()
        .map_or(0, |composition| composition.text_clips.len());
    ui.add_space(4.0);
    if workspace.composition.active.is_some() {
        ui.small(format!(
            "{text_clip_count} clip(s) de texte dans le montage actif."
        ));
    } else {
        ui.small("Aucun montage actif.");
    }
    if let Some(notice) = workspace.composition.notice.as_deref() {
        ui.colored_label(ACCENT(), notice);
    }
    if compact {
        let open_inspector = ui.add_enabled_ui(selection_is_text, |ui| {
            ui.small_button("Ouvrir dans l’Inspecteur")
                .on_disabled_hover_text("Sélectionne d’abord un clip texte.")
                .on_hover_text("Afficher l’Inspecteur dans le panneau compact.")
                .clicked()
        });
        if open_inspector.inner {
            editor_ui.text_audio_compact_panel = Some(TextAudioCompactPanel::Inspector);
        }
    } else if selection_is_text {
        ui.small("Contenu, style et animation du clip sélectionné se règlent dans l’Inspecteur.");
    } else {
        ui.small("Sélectionne un clip texte pour l’éditer dans l’Inspecteur.");
    }
}

/// Raison pour laquelle aucune tuile de texte n'est posable actuellement.
fn text_insert_tooltip(composition: &CompositionEditorState) -> &'static str {
    if composition.active.is_none() {
        "Aucun montage actif."
    } else if composition.read_only() {
        "Le montage actif est en lecture seule."
    } else if composition.media_import_pending() {
        "Attends la fin de l’opération média en cours."
    } else {
        "Aucune piste texte libre et la limite de pistes du montage est atteinte."
    }
}

fn is_text_clip(composition: &CompositionEditorState, clip_id: &str) -> bool {
    composition
        .active
        .as_ref()
        .is_some_and(|active| active.text_clips.iter().any(|clip| clip.clip_id == clip_id))
}

fn preset_matches(query: &str, spec: &TextPresetSpec) -> bool {
    if query.is_empty() {
        return true;
    }
    spec.title.to_lowercase().contains(query)
        || spec.subtitle.to_lowercase().contains(query)
        || spec.sample.to_lowercase().contains(query)
}

/// Tuile cliquable + glissable : `spec = None` pour le texte par défaut, sinon vignette de style.
#[allow(clippy::too_many_arguments)]
fn text_tile(
    ui: &mut egui::Ui,
    tag: &str,
    width: f32,
    height: f32,
    spec: Option<&TextPresetSpec>,
    can_add: bool,
    disabled_tooltip: &str,
    pending: &mut Option<TextPresetKind>,
) {
    let preset = spec.map_or(TextPresetKind::Default, |spec| spec.preset);
    let title = spec.map_or("Texte par défaut", |spec| spec.title);
    egui::Frame::new()
        .fill(PANEL_RAISED())
        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(egui::Margin::same(6))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_width((width - 12.0).max(60.0));
                let thumb_height = (height - 42.0).max(42.0);
                let (thumb_rect, response) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), thumb_height),
                    egui::Sense::click_and_drag(),
                );
                paint_thumb(ui, thumb_rect, spec, can_add, response.hovered());
                let badge = paint_add_badge(ui, thumb_rect, tag, can_add);
                let hover_text = if can_add {
                    "Clique pour poser ce texte à la tête de lecture · glisse la vignette sur une piste"
                } else {
                    disabled_tooltip
                };
                let cursor = if can_add {
                    egui::CursorIcon::Grab
                } else {
                    egui::CursorIcon::NotAllowed
                };
                let response = response.on_hover_text(hover_text).on_hover_cursor(cursor);
                let badge = badge.on_hover_text(format!("Ajouter « {title} »"));
                badge.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::Button,
                        can_add,
                        format!("Ajouter « {title} »"),
                    )
                });
                if response.drag_started() && can_add {
                    egui::DragAndDrop::set_payload(ui.ctx(), TextInsertDragPayload { preset });
                }
                if can_add && (response.clicked() || badge.clicked()) {
                    *pending = Some(preset);
                }
                if let Some(spec) = spec {
                    ui.add_space(3.0);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(spec.title)
                                .small()
                                .strong()
                                .color(TEXT()),
                        )
                        .wrap(),
                    );
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(spec.subtitle)
                                .small()
                                .color(TEXT_MUTED()),
                        )
                        .wrap(),
                    );
                } else {
                    ui.add_space(3.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            egui::RichText::new("Texte par\ndéfaut")
                                .small()
                                .strong()
                                .color(if can_add { TEXT() } else { TEXT_DISABLED() }),
                        );
                    });
                }
            // Une ligne horizontale ne doit pas imposer son axe au cadre de la tuile.
            });
        });
}

fn paint_thumb(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    spec: Option<&TextPresetSpec>,
    can_add: bool,
    hovered: bool,
) {
    match spec {
        Some(spec) => paint_preset_thumbnail(&ui.painter_at(rect), rect, spec),
        None => {
            ui.painter()
                .rect_filled(rect, egui::CornerRadius::same(4), PANEL());
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "T",
                bold_font(ui.ctx(), rect.height() * 0.45),
                if can_add { TEXT() } else { TEXT_DISABLED() },
            );
        }
    }
    ui.painter().rect_stroke(
        rect,
        egui::CornerRadius::same(4),
        egui::Stroke::new(
            if hovered && can_add { 1.5 } else { 1.0 },
            if hovered && can_add {
                ACCENT()
            } else {
                SEPARATOR()
            },
        ),
        egui::StrokeKind::Inside,
    );
}

fn paint_preset_thumbnail(painter: &egui::Painter, rect: egui::Rect, spec: &TextPresetSpec) {
    painter.rect_filled(rect, egui::CornerRadius::same(4), CANVAS_SWATCH);
    let font = egui::FontId::proportional((rect.height() * 0.32).clamp(9.0, 15.0));
    let galley = painter.layout_no_wrap(spec.sample.to_owned(), font.clone(), spec.foreground);
    if let Some((color, radius)) = spec.plate {
        let plate_rect = egui::Rect::from_center_size(
            rect.center(),
            egui::vec2(
                (galley.size().x + 18.0).min(rect.width() - 6.0),
                (rect.height() * 0.62).max(16.0),
            ),
        );
        painter.rect_filled(plate_rect, egui::CornerRadius::same(radius), color);
        if let Some(border) = spec.border {
            painter.rect_stroke(
                plate_rect,
                egui::CornerRadius::same(radius),
                egui::Stroke::new(1.5, border),
                egui::StrokeKind::Inside,
            );
        }
    }
    if spec.foreground == egui::Color32::WHITE {
        painter.text(
            rect.center() + egui::vec2(1.0, 1.0),
            egui::Align2::CENTER_CENTER,
            spec.sample,
            font.clone(),
            egui::Color32::from_black_alpha(180),
        );
    }
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        spec.sample,
        font,
        spec.foreground,
    );
}

/// Pastille circulaire « + » ancrée en bas à droite, ciblée séparément de la vignette.
fn paint_add_badge(
    ui: &mut egui::Ui,
    host: egui::Rect,
    tag: &str,
    can_add: bool,
) -> egui::Response {
    let plus_rect = egui::Rect::from_center_size(
        host.right_bottom() - egui::vec2(15.0, 15.0),
        egui::vec2(22.0, 22.0),
    );
    let response = ui.interact(
        plus_rect,
        egui::Id::new(("studio-text-tile-add", tag)),
        if can_add {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        },
    );
    ui.painter().circle_filled(
        plus_rect.center(),
        11.0,
        if can_add { ACCENT() } else { SEPARATOR() },
    );
    let ink = if can_add {
        PANEL_RAISED()
    } else {
        TEXT_DISABLED()
    };
    let center = plus_rect.center();
    for (from, to) in [
        (center - egui::vec2(4.0, 0.0), center + egui::vec2(4.0, 0.0)),
        (center - egui::vec2(0.0, 4.0), center + egui::vec2(0.0, 4.0)),
    ] {
        ui.painter()
            .line_segment([from, to], egui::Stroke::new(2.0, ink));
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::Composition;

    fn screen() -> egui::Rect {
        egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(420.0, 960.0))
    }

    fn workspace_with_composition(read_only: bool) -> StudioWorkspace {
        let mut workspace = StudioWorkspace::default();
        workspace.project_id = "project".into();
        workspace.composition.project_id = "project".into();
        workspace
            .composition
            .set_active(Composition::blank("project", "Atelier texte"), false);
        workspace.composition.proposal_preview_read_only = read_only;
        workspace
    }

    fn collect_text_shapes(shape: &egui::epaint::Shape, out: &mut Vec<(String, egui::Rect)>) {
        match shape {
            egui::epaint::Shape::Text(text) => {
                let rect = text.galley.rect.translate(text.pos.to_vec2());
                out.push((text.galley.text().to_owned(), rect));
            }
            egui::epaint::Shape::Vec(children) => {
                for child in children {
                    collect_text_shapes(child, out);
                }
            }
            _ => {}
        }
    }

    fn panel_texts(
        ctx: &egui::Context,
        workspace: &mut StudioWorkspace,
        editor_ui: &mut EditingStudioUiState,
    ) -> Vec<(String, egui::Rect)> {
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen()),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    panel_contents(ui, workspace, editor_ui, false);
                });
            },
        );
        let mut texts = Vec::new();
        for clipped in &output.shapes {
            collect_text_shapes(&clipped.shape, &mut texts);
        }
        texts
    }

    /// Trois images — survol, appui, relâchement — sur la vignette peignant `sample`.
    fn click_sample(
        ctx: &egui::Context,
        texts: &[(String, egui::Rect)],
        sample: &str,
        workspace: &mut StudioWorkspace,
        editor_ui: &mut EditingStudioUiState,
    ) {
        let thumb = texts
            .iter()
            .find(|(text, _)| text == sample)
            .map(|(_, rect)| *rect)
            .unwrap_or_else(|| panic!("la vignette « {sample} » doit être peinte"));
        let position = thumb.center();
        for events in [
            vec![egui::Event::PointerMoved(position)],
            vec![
                egui::Event::PointerMoved(position),
                egui::Event::PointerButton {
                    pos: position,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            vec![
                egui::Event::PointerMoved(position),
                egui::Event::PointerButton {
                    pos: position,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        ] {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen()),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        panel_contents(ui, workspace, editor_ui, false);
                    });
                },
            );
        }
    }

    #[test]
    fn clicking_a_style_tile_poses_one_layer_and_opens_the_inspector() {
        let ctx = egui::Context::default();
        let mut workspace = workspace_with_composition(false);
        let mut editor_ui = EditingStudioUiState::default();
        editor_ui.text_audio_selected_passage = Some("passage-1".into());
        editor_ui.text_audio_selected_token = Some("token-1".into());
        editor_ui.text_audio_selected_group = Some("groupe-1".into());

        let texts = panel_texts(&ctx, &mut workspace, &mut editor_ui);
        assert!(
            texts
                .iter()
                .any(|(text, _)| text == "Styles & modèles de texte"),
            "l'onglet doit annoncer ses styles rapides"
        );
        click_sample(&ctx, &texts, "TITRE", &mut workspace, &mut editor_ui);

        let active = workspace
            .composition
            .active
            .as_ref()
            .expect("un montage actif");
        assert_eq!(
            active.text_clips.len(),
            1,
            "un clic doit poser exactement un clip texte"
        );
        let clip = &active.text_clips[0];
        assert_eq!(
            workspace.composition.selected_clip_id.as_deref(),
            Some(clip.clip_id.as_str()),
            "le clip posé doit être sélectionné"
        );
        assert_eq!(
            active.text_audio.treatments.len(),
            1,
            "le style doit voyager avec son traitement"
        );
        assert_eq!(
            editor_ui.text_audio_timeline_reveal_clip_id.as_deref(),
            Some(clip.clip_id.as_str())
        );
        assert_eq!(
            editor_ui.text_audio_script_last_clip_id.as_deref(),
            Some(clip.clip_id.as_str())
        );
        assert!(editor_ui.text_audio_open_text_inspector);
        assert!(editor_ui.text_audio_selected_passage.is_none());
        assert!(editor_ui.text_audio_selected_token.is_none());
        assert!(editor_ui.text_audio_selected_group.is_none());
    }

    #[test]
    fn a_read_only_composition_refuses_a_click() {
        let ctx = egui::Context::default();
        let mut workspace = workspace_with_composition(true);
        let mut editor_ui = EditingStudioUiState::default();

        let texts = panel_texts(&ctx, &mut workspace, &mut editor_ui);
        click_sample(&ctx, &texts, "MOT CLÉ", &mut workspace, &mut editor_ui);

        let active = workspace
            .composition
            .active
            .as_ref()
            .expect("un montage actif");
        assert!(
            active.text_clips.is_empty(),
            "la lecture seule ne doit pas accepter de calque texte"
        );
        assert!(!editor_ui.text_audio_open_text_inspector);
    }

    #[test]
    fn without_an_active_composition_the_panel_reports_it_and_inserts_nothing() {
        let ctx = egui::Context::default();
        let mut workspace = StudioWorkspace::default();
        let mut editor_ui = EditingStudioUiState::default();

        let texts = panel_texts(&ctx, &mut workspace, &mut editor_ui);
        assert!(texts.iter().any(|(text, _)| text == "Aucun montage actif."));
        click_sample(&ctx, &texts, "T", &mut workspace, &mut editor_ui);

        assert!(workspace.composition.active.is_none());
        assert!(!editor_ui.text_audio_open_text_inspector);
    }

    #[test]
    fn the_search_field_keeps_only_matching_styles() {
        let ctx = egui::Context::default();
        let mut workspace = workspace_with_composition(false);
        let mut editor_ui = EditingStudioUiState::default();
        editor_ui.text_audio_text_search = "badge".into();

        let texts = panel_texts(&ctx, &mut workspace, &mut editor_ui);
        assert!(texts.iter().any(|(text, _)| text == "Badge accent"));
        assert!(!texts.iter().any(|(text, _)| text == "Carton encadré"));
    }
}
