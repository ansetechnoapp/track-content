//! Inspecteur du texte natif : onglets `Texte` et `Animation`.
//!
//! Le module ne connaît que le domaine (`TextClip`, `TextTreatment`,
//! `TextRecipe`) et les primitives visuelles partagées de l'inspecteur. Toute
//! écriture passe par `apply_edits`, donc par la validation et l'historique de
//! `CompositionEditorState`.

use eframe::egui;

use super::super::editing_studio_render_ui::format_timestamp;
use super::super::editing_studio_text_audio_ui::apply_edits;
use super::super::editing_studio_theme::*;
use super::{animation, flat_ui};
use crate::editing_studio::{
    BackgroundStyle, Composition, FrameStyle, MAX_COMPOSITION_DURATION_US, OutlineStyle,
    ShadowStyle, TextAlignment, TextAnimationTarget, TextAudioEdit, TextClip, TextRecipe, TextRole,
    TextTreatment, Workspace as StudioWorkspace, parse_color,
};

const LABEL_COL_WIDTH: f32 = 84.0;
const CONTROL_ROW_HEIGHT: f32 = 26.0;
const CONTROL_GAP: f32 = 8.0;
const SECTION_SPACE: f32 = 10.0;
const SUBTAB_HEIGHT: f32 = 28.0;
const PRESET_TILE_HEIGHT: f32 = 40.0;
const ANIM_TILE_HEIGHT: f32 = 66.0;

const TEXT_SUBTAB_ID: &str = "studio-text-inspector-subtab";
const ANIM_SUBTAB_ID: &str = "studio-text-anim-subtab";
const ANIM_SEARCH_ID: &str = "studio-text-anim-search";
const ANIM_FILTER_ID: &str = "studio-text-anim-filter";

const FONT_CHOICES: [&str; 6] = [
    "Inter",
    "Segoe UI",
    "Montserrat",
    "Roboto",
    "Oswald",
    "Consolas",
];

const ANIM_FILTERS: [&str; 4] = ["Tout", "Entrée", "Mot / Groupe", "Cadre"];

// ── Préréglages `Aa` ─────────────────────────────────────────────────────────
//
// Une table statique, sans nouveau champ sérialisé : chaque tuile n'écrit que
// des propriétés déjà portées par `TextClip` et `TextTreatment`.

struct TextStylePreset {
    id: &'static str,
    name: &'static str,
    tile_bg: [u8; 3],
    tile_fg: [u8; 3],
    color_hex: &'static str,
    bold: bool,
    outline: Option<(&'static str, f32)>,
    shadow: Option<(&'static str, f32, f32, f32)>,
    background: Option<(&'static str, f32, f32, f32)>,
    frame: Option<(&'static str, f32, f32, f32)>,
}

const TEXT_STYLE_PRESETS: [TextStylePreset; 10] = [
    TextStylePreset {
        id: "none",
        name: "Aucun",
        tile_bg: [27, 30, 34],
        tile_fg: [160, 169, 178],
        color_hex: "#FFFFFF",
        bold: true,
        outline: None,
        shadow: None,
        background: None,
        frame: None,
    },
    TextStylePreset {
        id: "clean-white",
        name: "Blanc net",
        tile_bg: [27, 30, 34],
        tile_fg: [255, 255, 255],
        color_hex: "#FFFFFF",
        bold: true,
        outline: None,
        shadow: Some(("#000000", 4.0, 2.0, 2.0)),
        background: None,
        frame: None,
    },
    TextStylePreset {
        id: "yellow-outline",
        name: "Jaune contour",
        tile_bg: [27, 30, 34],
        tile_fg: [255, 228, 45],
        color_hex: "#FFE42D",
        bold: true,
        outline: Some(("#000000", 3.5)),
        shadow: Some(("#000000", 6.0, 2.0, 2.0)),
        background: None,
        frame: None,
    },
    TextStylePreset {
        id: "cyan-halo",
        name: "Cyan halo",
        tile_bg: [27, 30, 34],
        tile_fg: [255, 255, 255],
        color_hex: "#FFFFFF",
        bold: true,
        outline: Some(("#08C2CD", 2.0)),
        shadow: Some(("#08C2CD", 10.0, 0.0, 0.0)),
        background: None,
        frame: None,
    },
    TextStylePreset {
        id: "yellow-pill",
        name: "Cartouche jaune",
        tile_bg: [245, 212, 32],
        tile_fg: [17, 19, 21],
        color_hex: "#111315",
        bold: true,
        outline: None,
        shadow: None,
        background: Some(("#F5D420", 16.0, 8.0, 8.0)),
        frame: None,
    },
    TextStylePreset {
        id: "white-pill",
        name: "Cartouche blanc",
        tile_bg: [255, 255, 255],
        tile_fg: [20, 22, 26],
        color_hex: "#14161A",
        bold: true,
        outline: None,
        shadow: None,
        background: Some(("#FFFFFF", 16.0, 8.0, 8.0)),
        frame: None,
    },
    TextStylePreset {
        id: "violet-badge",
        name: "Badge violet",
        tile_bg: [112, 54, 232],
        tile_fg: [255, 255, 255],
        color_hex: "#FFFFFF",
        bold: true,
        outline: None,
        shadow: None,
        background: Some(("#7036E8", 16.0, 8.0, 8.0)),
        frame: None,
    },
    TextStylePreset {
        id: "dark-mint",
        name: "Menthe sombre",
        tile_bg: [18, 22, 26],
        tile_fg: [80, 230, 175],
        color_hex: "#50E6AF",
        bold: true,
        outline: None,
        shadow: None,
        background: Some(("#12161A", 14.0, 8.0, 6.0)),
        frame: Some(("#227858", 1.5, 14.0, 6.0)),
    },
    TextStylePreset {
        id: "red-alert",
        name: "Alerte rouge",
        tile_bg: [220, 58, 58],
        tile_fg: [255, 255, 255],
        color_hex: "#FFFFFF",
        bold: true,
        outline: None,
        shadow: None,
        background: Some(("#DC3A3A", 16.0, 8.0, 8.0)),
        frame: None,
    },
    TextStylePreset {
        id: "amber-title",
        name: "Titre ambre",
        tile_bg: [27, 30, 34],
        tile_fg: [255, 162, 48],
        color_hex: "#FFA230",
        bold: true,
        outline: Some(("#101418", 3.0)),
        shadow: Some(("#000000", 8.0, 2.0, 2.0)),
        background: None,
        frame: None,
    },
];

// ── Entrées publiques ────────────────────────────────────────────────────────

pub(super) fn show_single(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    active_domain_tab: usize,
) {
    if active_domain_tab == 1 {
        show_animation_tab(ui, ctx, workspace);
    } else {
        show_text_tab(ui, ctx, workspace);
    }
}

pub(super) fn show_multi(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    selected_ids: &[String],
    active_domain_tab: usize,
) {
    let read_only = workspace.composition.read_only();
    let Some(composition) = workspace.composition.active.as_ref() else {
        return;
    };
    let clips: Vec<TextClip> = composition
        .text_clips
        .iter()
        .filter(|clip| selected_ids.contains(&clip.clip_id))
        .cloned()
        .collect();
    if clips.is_empty() {
        return;
    }
    let any_track_locked = clips
        .iter()
        .any(|clip| composition.track_is_locked(&clip.track_id));
    let editable = !any_track_locked && !read_only;

    if active_domain_tab == 1 {
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(
                "Sélectionne un seul clip texte pour éditer ses recettes ou images-clés.",
            )
            .size(TEXT_SMALL)
            .color(TEXT_MUTED()),
        );
        ui.add_space(12.0);
        multi_footer(ui, workspace, clips.len(), editable, any_track_locked);
        return;
    }

    ui.label(
        egui::RichText::new(format!("SÉLECTION MULTIPLE · {} CLIPS TEXTE", clips.len()))
            .size(TEXT_TINY)
            .strong()
            .color(ACCENT()),
    );
    ui.add_space(8.0);

    let mut changed_size = None;
    let mut changed_color = None;
    let mut changed_alignment = None;
    let mut changed_pos = None;
    let mut changed_bold = None;

    ui.add_enabled_ui(editable, |ui| {
        let mut placeholder = format!("[ Textes multiples · {} phrases distinctes ]", clips.len());
        ui.add_enabled(
            false,
            egui::TextEdit::multiline(&mut placeholder).desired_rows(2),
        );
        ui.small("Chaque clip conserve son texte individuel.").on_hover_text(
            "La saisie est désactivée en sélection multiple : chaque clip garde son propre texte.",
        );
        ui.add_space(SECTION_SPACE);

        let min_start = clips.iter().map(|clip| clip.start_us).min().unwrap_or(0);
        let max_end = clips
            .iter()
            .map(|clip| clip.start_us.saturating_add(clip.duration_us))
            .max()
            .unwrap_or(0);
        form_row(ui, "Début", |ui| {
            ui.monospace(format_timestamp(min_start as f64 / 1_000_000.0));
        });
        form_row(ui, "Étendue", |ui| {
            ui.monospace(format_timestamp(
                max_end.saturating_sub(min_start) as f64 / 1_000_000.0,
            ));
        });

        let same_size = clips
            .windows(2)
            .all(|pair| (pair[0].font_size_px - pair[1].font_size_px).abs() < 0.1);
        let mut size = clips[0].font_size_px;
        form_row(ui, "Taille", |ui| {
            if size_control(ui, &mut size) {
                changed_size = Some(size);
            }
            if !same_size && changed_size.is_none() {
                ui.small("(variées)");
            }
        });

        let same_color = clips
            .windows(2)
            .all(|pair| pair[0].color_hex == pair[1].color_hex);
        let mut color_hex = clips[0].color_hex.clone();
        form_row(ui, "Couleur", |ui| {
            if color_hex_editor(ui, &mut color_hex) {
                changed_color = Some(color_hex.clone());
            }
            if !same_color && changed_color.is_none() {
                ui.small("(variées)");
            }
        });

        let shared_alignment = [
            TextAlignment::Left,
            TextAlignment::Center,
            TextAlignment::Right,
        ]
        .into_iter()
        .find(|alignment| clips.iter().all(|clip| clip.alignment == *alignment))
        .unwrap_or(TextAlignment::Center);
        form_row(ui, "Alignement", |ui| {
            if let Some(alignment) = alignment_icon_bar(ui, shared_alignment) {
                changed_alignment = Some(alignment);
            }
        });

        let mut x_percent = clips[0].x_percent;
        let mut y_percent = clips[0].y_percent;
        form_row(ui, "Position", |ui| {
            let (x, y) = position_columns(ui, &mut x_percent, &mut y_percent);
            if x || y {
                changed_pos = Some((x_percent, y_percent));
            }
        });

        let all_bold = clips.iter().all(|clip| clip.bold);
        form_row(ui, "Style", |ui| {
            if bold_button(ui, all_bold).clicked() {
                changed_bold = Some(!all_bold);
            }
        });
    });

    let any_change = changed_size.is_some()
        || changed_color.is_some()
        || changed_alignment.is_some()
        || changed_pos.is_some()
        || changed_bold.is_some();
    if any_change {
        let mut operations = Vec::with_capacity(clips.len());
        for mut clip in clips.iter().cloned() {
            if let Some(size) = changed_size {
                clip.font_size_px = size;
            }
            if let Some(ref color) = changed_color {
                clip.color_hex = color.clone();
            }
            if let Some(alignment) = changed_alignment {
                clip.alignment = alignment;
            }
            if let Some((x, y)) = changed_pos {
                clip.x_percent = x;
                clip.y_percent = y;
            }
            if let Some(bold) = changed_bold {
                clip.bold = bold;
            }
            operations.push(TextAudioEdit::UpdateTextClip { clip });
        }
        apply_edits(workspace, operations);
    }

    ui.add_space(12.0);
    multi_footer(ui, workspace, clips.len(), editable, any_track_locked);
}

fn multi_footer(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    count: usize,
    editable: bool,
    any_track_locked: bool,
) {
    section_rule(ui);
    ui.add_space(8.0);
    if !editable {
        if any_track_locked {
            ui.small("Certains clips sélectionnés se trouvent sur une piste verrouillée.");
        } else {
            ui.small("Le montage est en lecture seule : la suppression est désactivée.");
        }
        return;
    }
    let label = format!("Supprimer les {count} clips sélectionnés");
    let delete =
        egui::Button::new(egui::RichText::new(label).color(ERROR())).fill(STATUS_ERROR_BG());
    if ui
        .add_sized(egui::vec2(ui.available_width(), 28.0), delete)
        .clicked()
    {
        workspace.composition.remove_selected();
    }
}

// ── Onglet Texte ─────────────────────────────────────────────────────────────

fn show_text_tab(ui: &mut egui::Ui, ctx: &egui::Context, workspace: &mut StudioWorkspace) {
    let read_only = workspace.composition.read_only();
    let Some(clip_id) = workspace.composition.selected_clip_id.clone() else {
        return;
    };
    let Some(composition) = workspace.composition.active.as_ref() else {
        return;
    };
    let Some(stored_clip) = composition
        .text_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
        .cloned()
    else {
        return;
    };
    let stored_treatment = composition
        .text_audio
        .treatments
        .iter()
        .find(|treatment| treatment.clip_id == clip_id)
        .cloned();
    let track_locked = composition.track_is_locked(&stored_clip.track_id);
    let editable = !track_locked && !read_only;

    let has_stored_treatment = stored_treatment.is_some();
    let mut clip = stored_clip;
    let mut treatment = stored_treatment.unwrap_or_else(|| {
        let mut neutral = TextTreatment::neutral_for_clip(&clip_id);
        neutral.font_weight = if clip.bold { 700 } else { 400 };
        neutral
    });
    let mut clip_changed = false;
    let mut treatment_changed = false;
    let mut pending_preset: Option<usize> = None;

    let subtab = temp_state(ctx, egui::Id::new(TEXT_SUBTAB_ID), 0usize);
    if let Some(next) = segmented_bar(ui, "text-subtab", &["Basique", "Style & Cadre"], subtab) {
        set_temp_state(ctx, egui::Id::new(TEXT_SUBTAB_ID), next);
    }
    ui.add_space(SECTION_SPACE);

    ui.add_enabled_ui(editable, |ui| {
        if subtab == 1 {
            treatment_changed |= style_and_frame_controls(ui, &clip_id, &mut treatment);
        } else {
            let (clip_edit, treatment_edit, preset) = basic_controls(
                ui,
                ctx,
                &clip_id,
                &mut clip,
                &mut treatment,
                has_stored_treatment,
            );
            clip_changed |= clip_edit;
            treatment_changed |= treatment_edit;
            pending_preset = preset;
        }
    });

    clip.start_us = clip
        .start_us
        .clamp(0, MAX_COMPOSITION_DURATION_US.saturating_sub(1));
    clip.duration_us = clip
        .duration_us
        .clamp(1, MAX_COMPOSITION_DURATION_US.saturating_sub(clip.start_us));

    if let Some(index) = pending_preset {
        apply_style_preset(workspace, &clip_id, index);
    } else {
        let mut operations = Vec::new();
        if clip_changed {
            operations.push(TextAudioEdit::UpdateTextClip { clip });
        }
        if treatment_changed {
            operations.push(TextAudioEdit::SetTreatment { treatment });
        }
        if !operations.is_empty() {
            apply_edits(workspace, operations);
        }
    }

    ui.add_space(SECTION_SPACE);
    section_rule(ui);
    ui.add_space(8.0);
    if track_locked {
        ui.small("Piste verrouillée : déverrouille-la pour modifier ce clip.");
    } else if !editable {
        ui.small("Le montage est en lecture seule : la suppression est désactivée.");
    } else {
        let delete = egui::Button::new(egui::RichText::new("Supprimer le clip").color(ERROR()))
            .fill(STATUS_ERROR_BG());
        if ui
            .add_sized(egui::vec2(ui.available_width(), 28.0), delete)
            .on_hover_text("Supprimer ce clip de la timeline (Suppr)")
            .clicked()
        {
            workspace.composition.remove_selected();
        }
    }
}

/// Sous-onglet `Basique`. Retourne `(clip modifié, traitement modifié, préréglage cliqué)`.
fn basic_controls(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    clip_id: &str,
    clip: &mut TextClip,
    treatment: &mut TextTreatment,
    has_stored_treatment: bool,
) -> (bool, bool, Option<usize>) {
    let mut clip_changed = false;
    let mut treatment_changed = false;

    ui.push_id(("text-inspector-body", clip_id), |ui| {
        clip_changed |= ui
            .add_sized(
                egui::vec2(ui.available_width(), 68.0),
                egui::TextEdit::multiline(&mut clip.text)
                    .desired_rows(3)
                    .hint_text("Saisis le texte à afficher…"),
            )
            .changed();
        ui.add_space(SECTION_SPACE);

        form_row(ui, "Police", |ui| {
            if font_family_combo(ui, clip_id, &mut treatment.font_family) {
                treatment_changed = true;
            }
        });

        form_row(ui, "Taille", |ui| {
            if size_control(ui, &mut clip.font_size_px) {
                clip_changed = true;
            }
        });

        form_row(ui, "Style", |ui| {
            if bold_button(ui, clip.bold).clicked() {
                clip.bold = !clip.bold;
                treatment.font_weight = if clip.bold { 700 } else { 400 };
                clip_changed = true;
                if has_stored_treatment {
                    treatment_changed = true;
                }
            }
            if role_combo(ui, clip_id, &mut treatment.role) {
                treatment_changed = true;
            }
        });

        form_row(ui, "Couleur", |ui| {
            if color_hex_editor(ui, &mut clip.color_hex) {
                clip_changed = true;
            }
        });

        form_row(ui, "Espacement", |ui| {
            let mut letter_spacing = treatment.letter_spacing_px;
            let mut line_height = treatment.line_height;
            let (spacing_changed, height_changed) = two_equal_columns(
                ui,
                |ui| {
                    ui.add(
                        egui::DragValue::new(&mut letter_spacing)
                            .range(-8.0..=32.0)
                            .speed(0.25)
                            .prefix("Car. ")
                            .suffix(" px"),
                    )
                    .changed()
                },
                |ui| {
                    ui.add(
                        egui::DragValue::new(&mut line_height)
                            .range(0.7..=2.5)
                            .speed(0.02)
                            .prefix("Ligne "),
                    )
                    .changed()
                },
            );
            if spacing_changed {
                treatment.letter_spacing_px = letter_spacing;
                treatment_changed = true;
            }
            if height_changed {
                treatment.line_height = line_height;
                treatment_changed = true;
            }
        });

        form_row(ui, "Alignement", |ui| {
            if let Some(alignment) = alignment_icon_bar(ui, clip.alignment) {
                clip.alignment = alignment;
                clip_changed = true;
            }
        });

        let _ = ctx;
    });

    let mut pending_preset = None;
    flat_ui::section_header(ui, "Préréglages de style", false);
    if let Some(index) = style_preset_grid(ui, clip, Some(treatment)) {
        pending_preset = Some(index);
    }

    let mut position_changed = false;
    egui::CollapsingHeader::new(
        egui::RichText::new("POSITION & TIMING")
            .size(TEXT_TINY)
            .strong()
            .color(ACCENT()),
    )
    .default_open(true)
    .show(ui, |ui| {
        form_row(ui, "Position", |ui| {
            let (x, y) = position_columns(ui, &mut clip.x_percent, &mut clip.y_percent);
            position_changed |= x || y;
        });
        form_row(ui, "Timing", |ui| {
            let (start, duration) = timing_columns(ui, clip);
            position_changed |= start || duration;
        });
    });

    (
        clip_changed || position_changed,
        treatment_changed,
        pending_preset,
    )
}

fn style_and_frame_controls(
    ui: &mut egui::Ui,
    clip_id: &str,
    treatment: &mut TextTreatment,
) -> bool {
    let mut changed = false;

    flat_ui::section_header(ui, "Retour à la ligne", true);
    form_row(ui, "Largeur max", |ui| {
        let drag_width = 66.0;
        let slider_width = (ui.available_width() - drag_width - CONTROL_GAP).max(40.0);
        ui.spacing_mut().slider_width = slider_width;
        changed |= ui
            .add(
                egui::Slider::new(&mut treatment.max_width_percent, 20.0..=100.0).show_value(false),
            )
            .changed();
        changed |= ui
            .add_sized(
                egui::vec2(drag_width, CONTROL_ROW_HEIGHT),
                egui::DragValue::new(&mut treatment.max_width_percent)
                    .range(20.0..=100.0)
                    .speed(1.0)
                    .suffix(" %"),
            )
            .changed();
    });
    changed |= ui
        .checkbox(
            &mut treatment.wrap,
            egui::RichText::new("Retours à la ligne automatiques").size(TEXT_SMALL),
        )
        .changed();

    flat_ui::section_header(ui, "Contour", false);
    let mut has_outline = treatment.outline.is_some();
    if ui
        .checkbox(
            &mut has_outline,
            egui::RichText::new("Contour").size(TEXT_SMALL),
        )
        .changed()
    {
        treatment.outline = has_outline.then(|| OutlineStyle {
            color_hex: "#000000".into(),
            width_px: 2.0,
        });
        changed = true;
    }
    if let Some(outline) = treatment.outline.as_mut() {
        form_row(ui, "Couleur", |ui| {
            changed |= color_hex_editor(ui, &mut outline.color_hex);
        });
        form_row(ui, "Épaisseur", |ui| {
            changed |= slider_with_suffix(ui, &mut outline.width_px, 0.0..=16.0, " px");
        });
    }

    flat_ui::section_header(ui, "Ombre portée", false);
    let mut has_shadow = treatment.shadow.is_some();
    if ui
        .checkbox(
            &mut has_shadow,
            egui::RichText::new("Ombre portée").size(TEXT_SMALL),
        )
        .changed()
    {
        treatment.shadow = has_shadow.then(|| ShadowStyle {
            color_hex: "#000000".into(),
            blur_px: 4.0,
            offset_x_px: 2.0,
            offset_y_px: 2.0,
        });
        changed = true;
    }
    if let Some(shadow) = treatment.shadow.as_mut() {
        form_row(ui, "Couleur", |ui| {
            changed |= color_hex_editor(ui, &mut shadow.color_hex);
        });
        form_row(ui, "Flou", |ui| {
            changed |= slider_with_suffix(ui, &mut shadow.blur_px, 0.0..=64.0, " px");
        });
        form_row(ui, "Décalage", |ui| {
            let (x_changed, y_changed) = two_equal_columns(
                ui,
                |ui| {
                    ui.add_sized(
                        egui::vec2(ui.available_width(), CONTROL_ROW_HEIGHT),
                        egui::DragValue::new(&mut shadow.offset_x_px)
                            .range(-64.0..=64.0)
                            .speed(0.5)
                            .prefix("X "),
                    )
                    .changed()
                },
                |ui| {
                    ui.add_sized(
                        egui::vec2(ui.available_width(), CONTROL_ROW_HEIGHT),
                        egui::DragValue::new(&mut shadow.offset_y_px)
                            .range(-64.0..=64.0)
                            .speed(0.5)
                            .prefix("Y "),
                    )
                    .changed()
                },
            );
            changed |= x_changed || y_changed;
        });
    }

    flat_ui::section_header(ui, "Fond (pilule)", false);
    let mut has_background = treatment.background.is_some();
    if ui
        .checkbox(
            &mut has_background,
            egui::RichText::new("Fond (pilule)").size(TEXT_SMALL),
        )
        .changed()
    {
        treatment.background = has_background.then(|| BackgroundStyle {
            color_hex: "#1B1E22".into(),
            padding_x_px: 16.0,
            padding_y_px: 8.0,
            radius_px: 8.0,
        });
        changed = true;
    }
    if let Some(background) = treatment.background.as_mut() {
        form_row(ui, "Couleur", |ui| {
            changed |= color_hex_editor(ui, &mut background.color_hex);
        });
        form_row(ui, "Marges H/V", |ui| {
            let (x_changed, y_changed) = two_equal_columns(
                ui,
                |ui| {
                    ui.add_sized(
                        egui::vec2(ui.available_width(), CONTROL_ROW_HEIGHT),
                        egui::DragValue::new(&mut background.padding_x_px)
                            .range(0.0..=160.0)
                            .speed(0.5)
                            .prefix("H "),
                    )
                    .changed()
                },
                |ui| {
                    ui.add_sized(
                        egui::vec2(ui.available_width(), CONTROL_ROW_HEIGHT),
                        egui::DragValue::new(&mut background.padding_y_px)
                            .range(0.0..=160.0)
                            .speed(0.5)
                            .prefix("V "),
                    )
                    .changed()
                },
            );
            changed |= x_changed || y_changed;
        });
        form_row(ui, "Arrondi", |ui| {
            changed |= slider_with_suffix(ui, &mut background.radius_px, 0.0..=80.0, " px");
        });
    }

    flat_ui::section_header(ui, "Cadre", false);
    let mut has_frame = treatment.frame.is_some();
    if ui
        .checkbox(
            &mut has_frame,
            egui::RichText::new("Cadre").size(TEXT_SMALL),
        )
        .changed()
    {
        treatment.frame = has_frame.then(|| FrameStyle {
            color_hex: "#FFFFFF".into(),
            width_px: 2.0,
            padding_px: 18.0,
            radius_px: 10.0,
        });
        changed = true;
    }
    if let Some(frame) = treatment.frame.as_mut() {
        form_row(ui, "Couleur", |ui| {
            changed |= color_hex_editor(ui, &mut frame.color_hex);
        });
        form_row(ui, "Trait", |ui| {
            changed |= slider_with_suffix(ui, &mut frame.width_px, 0.5..=16.0, " px");
        });
        form_row(ui, "Marge / Rayon", |ui| {
            let (padding_changed, radius_changed) = two_equal_columns(
                ui,
                |ui| {
                    ui.add_sized(
                        egui::vec2(ui.available_width(), CONTROL_ROW_HEIGHT),
                        egui::DragValue::new(&mut frame.padding_px)
                            .range(0.0..=160.0)
                            .speed(0.5)
                            .prefix("Marge "),
                    )
                    .changed()
                },
                |ui| {
                    ui.add_sized(
                        egui::vec2(ui.available_width(), CONTROL_ROW_HEIGHT),
                        egui::DragValue::new(&mut frame.radius_px)
                            .range(0.0..=80.0)
                            .speed(0.5)
                            .prefix("Rayon "),
                    )
                    .changed()
                },
            );
            changed |= padding_changed || radius_changed;
        });
    }

    let _ = clip_id;
    changed
}

// ── Onglet Animation ─────────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq)]
enum AnimationClick {
    Idle,
    Clear,
    Recipe(TextRecipe),
}

fn show_animation_tab(ui: &mut egui::Ui, ctx: &egui::Context, workspace: &mut StudioWorkspace) {
    let subtab = temp_state(ctx, egui::Id::new(ANIM_SUBTAB_ID), 0usize);
    if let Some(next) = segmented_bar(ui, "text-anim-subtab", &["Recettes", "Images-clés"], subtab)
    {
        set_temp_state(ctx, egui::Id::new(ANIM_SUBTAB_ID), next);
    }
    ui.add_space(SECTION_SPACE);

    if subtab == 1 {
        animation::inspector_controls(ui, ctx, workspace);
        return;
    }

    let read_only = workspace.composition.read_only();
    let Some(clip_id) = workspace.composition.selected_clip_id.clone() else {
        ui.label(
            egui::RichText::new("Sélectionne un clip texte pour lui appliquer une recette.")
                .size(TEXT_SMALL)
                .color(TEXT_MUTED()),
        );
        return;
    };
    let Some(composition) = workspace.composition.active.as_ref() else {
        return;
    };
    let Some(clip) = composition
        .text_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
        .cloned()
    else {
        return;
    };
    let active_recipe = composition
        .text_audio
        .animations
        .iter()
        .find(|animation| animation.clip_id == clip_id && animation.recipe.is_some())
        .and_then(|animation| animation.recipe);
    let has_animation = composition
        .text_audio
        .animations
        .iter()
        .any(|animation| animation.clip_id == clip_id);
    let editable = !composition.track_is_locked(&clip.track_id) && !read_only;

    let search_id = egui::Id::new(ANIM_SEARCH_ID);
    let filter_id = egui::Id::new(ANIM_FILTER_ID);
    let frames_id = egui::Id::new(("studio-text-anim-frames", clip_id.as_str()));
    let target_id = egui::Id::new(("studio-text-anim-target", clip_id.as_str()));

    let mut search = temp_state(ctx, search_id, String::new());
    let mut filter = temp_state(ctx, filter_id, 0usize);
    let mut frames = temp_state(ctx, frames_id, 18u32);
    let mut target = temp_state(ctx, target_id, 0usize);
    let mut click = AnimationClick::Idle;

    ui.add_enabled_ui(editable, |ui| {
        ui.add_sized(
            egui::vec2(ui.available_width(), CONTROL_ROW_HEIGHT),
            egui::TextEdit::singleline(&mut search).hint_text("Rechercher une animation…"),
        );
        ui.add_space(6.0);
        if let Some(next) = pill_filters(ui, "text-anim-filter", &ANIM_FILTERS, filter) {
            filter = next;
        }
        ui.add_space(SECTION_SPACE);

        let show_none = filter == 0 && search.trim().is_empty();
        let entries: Vec<TextRecipe> = TextRecipe::all()
            .into_iter()
            .filter(|recipe| recipe_matches(*recipe, filter, &search))
            .collect();
        let cols: usize = if ui.available_width() >= 320.0 { 4 } else { 3 };
        let gap = ui.spacing().item_spacing.x;
        let tile_width = (((ui.available_width() - gap * (cols.saturating_sub(1)) as f32 - 2.0)
            / cols as f32)
            .floor())
        .max(48.0);

        ui.horizontal_wrapped(|ui| {
            if show_none {
                let response = animation_card(
                    ui,
                    egui::vec2(tile_width, ANIM_TILE_HEIGHT),
                    "Aucun",
                    None,
                    !has_animation,
                );
                if response.clicked() {
                    click = AnimationClick::Clear;
                }
            }
            for recipe in entries {
                let response = animation_card(
                    ui,
                    egui::vec2(tile_width, ANIM_TILE_HEIGHT),
                    recipe.label(),
                    Some(recipe),
                    active_recipe == Some(recipe),
                );
                if response.clicked() {
                    click = AnimationClick::Recipe(recipe);
                }
            }
        });

        ui.add_space(SECTION_SPACE);
        flat_ui::section_header(ui, "Réglage de la recette", false);
        form_row(ui, "Durée entrée", |ui| {
            let label_width = 92.0;
            let slider_width = (ui.available_width() - label_width - CONTROL_GAP).max(40.0);
            ui.spacing_mut().slider_width = slider_width;
            ui.add(egui::Slider::new(&mut frames, 2..=90).show_value(false));
            let seconds = frames as f32
                / (composition.fps_num.max(1) as f32 / composition.fps_den.max(1) as f32).max(1.0);
            ui.label(
                egui::RichText::new(format!("{frames} im. ({seconds:.2} s)"))
                    .size(TEXT_SMALL)
                    .color(TEXT_MUTED()),
            );
        });
        form_row(ui, "Cible", |ui| {
            if let Some(next) =
                segmented_bar(ui, "text-anim-target", &["Bloc", "Groupe", "Mot"], target)
            {
                target = next;
            }
        });

        if has_animation {
            ui.add_space(6.0);
            if ui
                .add_sized(
                    egui::vec2(ui.available_width(), CONTROL_ROW_HEIGHT),
                    egui::Button::new(egui::RichText::new("Retirer l’animation").size(TEXT_SMALL)),
                )
                .clicked()
            {
                click = AnimationClick::Clear;
            }
        }
    });

    set_temp_state(ctx, search_id, search.clone());
    set_temp_state(ctx, filter_id, filter);
    let frames_changed = temp_state(ctx, frames_id, 18u32) != frames;
    set_temp_state(ctx, frames_id, frames);
    set_temp_state(ctx, target_id, target);

    match click {
        AnimationClick::Idle => {}
        AnimationClick::Clear => remove_clip_animations(workspace, &clip_id),
        AnimationClick::Recipe(recipe) => {
            apply_recipe(workspace, &clip_id, recipe, frames, target);
        }
    }

    if frames_changed && matches!(click, AnimationClick::Idle) {
        if let Some(recipe) = active_recipe {
            apply_recipe(workspace, &clip_id, recipe, frames, target);
        }
    }
}

fn recipe_matches(recipe: TextRecipe, filter: usize, search: &str) -> bool {
    let category_ok = match filter {
        0 => true,
        1 => recipe.category_label() == "Entrée",
        2 => recipe.category_label() == "Mot / Groupe",
        3 => recipe.category_label() == "Cadre",
        _ => true,
    };
    if !category_ok {
        return false;
    }
    let needle = search.trim().to_lowercase();
    needle.is_empty()
        || recipe.label().to_lowercase().contains(&needle)
        || recipe.category_label().to_lowercase().contains(&needle)
        || format!("{recipe:?}").to_lowercase().contains(&needle)
}

fn remove_clip_animations(workspace: &mut StudioWorkspace, clip_id: &str) {
    let Some(composition) = workspace.composition.active.as_ref() else {
        return;
    };
    let operations: Vec<TextAudioEdit> = composition
        .text_audio
        .animations
        .iter()
        .filter(|animation| animation.clip_id == clip_id)
        .map(|animation| TextAudioEdit::RemoveAnimation {
            animation_id: animation.animation_id.clone(),
        })
        .collect();
    if !operations.is_empty() {
        apply_edits(workspace, operations);
    }
}

fn apply_recipe(
    workspace: &mut StudioWorkspace,
    clip_id: &str,
    recipe: TextRecipe,
    frames: u32,
    target: usize,
) {
    let Some(composition) = workspace.composition.active.as_ref() else {
        return;
    };
    let Some(clip) = composition
        .text_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
    else {
        return;
    };
    let targets = recipe_targets(composition, clip_id, target);
    let operations = crate::editing_studio::build_recipe_edits(
        composition,
        clip_id,
        clip.duration_us,
        frames,
        targets,
        recipe,
    );
    apply_edits(workspace, operations);
}

/// Cibles valides pour une recette : une cible `Groupe` ou `Mot` sans
/// identifiant réel retombe sur le bloc entier, sinon `validate_animation`
/// refuserait l'écriture.
fn recipe_targets(
    composition: &Composition,
    clip_id: &str,
    target: usize,
) -> Vec<(TextAnimationTarget, Option<String>)> {
    if target == 0 {
        return vec![(TextAnimationTarget::Block, None)];
    }
    let linked: Vec<&crate::editing_studio::TextPassage> = composition
        .text_audio
        .passages
        .iter()
        .filter(|passage| {
            passage
                .linked_clip_ids
                .iter()
                .chain(&passage.source_clip_ids)
                .any(|linked| linked == clip_id)
        })
        .collect();
    let mut ids: Vec<String> = Vec::new();
    for passage in linked {
        for token in &passage.tokens {
            match target {
                1 => {
                    if let Some(group) = token.group_id.as_ref() {
                        ids.push(group.clone());
                    }
                }
                _ => ids.push(token.token_id.clone()),
            }
        }
    }
    ids.sort();
    ids.dedup();
    if ids.is_empty() {
        return vec![(TextAnimationTarget::Block, None)];
    }
    let kind = if target == 1 {
        TextAnimationTarget::Group
    } else {
        TextAnimationTarget::Token
    };
    ids.into_iter().map(|id| (kind, Some(id))).collect()
}

// ── Primitives visuelles ─────────────────────────────────────────────────────

fn form_row(ui: &mut egui::Ui, label: &str, add_control: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = CONTROL_GAP;
        let (label_rect, _) = ui.allocate_exact_size(
            egui::vec2(LABEL_COL_WIDTH, CONTROL_ROW_HEIGHT),
            egui::Sense::hover(),
        );
        ui.painter().text(
            label_rect.left_center(),
            egui::Align2::LEFT_CENTER,
            label,
            ui_font(ui.ctx(), TEXT_SMALL),
            TEXT_MUTED(),
        );
        let control_width = ui.available_width().max(1.0);
        ui.allocate_ui_with_layout(
            egui::vec2(control_width, CONTROL_ROW_HEIGHT),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_width(control_width);
                add_control(ui);
            },
        );
    });
}

fn two_equal_columns<T, U>(
    ui: &mut egui::Ui,
    left: impl FnOnce(&mut egui::Ui) -> T,
    right: impl FnOnce(&mut egui::Ui) -> U,
) -> (T, U) {
    let half = ((ui.available_width() - CONTROL_GAP) * 0.5).max(40.0);
    let response = ui.horizontal(|ui| {
        let left_result = ui
            .allocate_ui_with_layout(
                egui::vec2(half, CONTROL_ROW_HEIGHT),
                egui::Layout::left_to_right(egui::Align::Center),
                left,
            )
            .inner;
        let right_result = ui
            .allocate_ui_with_layout(
                egui::vec2(half, CONTROL_ROW_HEIGHT),
                egui::Layout::left_to_right(egui::Align::Center),
                right,
            )
            .inner;
        (left_result, right_result)
    });
    response.inner
}

fn segmented_bar(
    ui: &mut egui::Ui,
    id_salt: &str,
    labels: &[&str],
    active: usize,
) -> Option<usize> {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, SUBTAB_HEIGHT), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    let radius = egui::CornerRadius::same(RADIUS_CONTROL);
    painter.rect_filled(rect, radius, INPUT_BG());
    painter.rect_stroke(
        rect,
        radius,
        egui::Stroke::new(1.0, SEPARATOR()),
        egui::StrokeKind::Inside,
    );
    let segment_width = rect.width() / labels.len().max(1) as f32;
    let mut clicked = None;
    for (index, label) in labels.iter().enumerate() {
        let segment = egui::Rect::from_min_size(
            egui::pos2(rect.left() + segment_width * index as f32, rect.top()),
            egui::vec2(segment_width, rect.height()),
        );
        let response = ui.interact(
            segment,
            ui.id().with((id_salt, index)),
            egui::Sense::click(),
        );
        let is_active = index == active;
        if is_active {
            painter.rect_filled(
                segment.shrink(2.0),
                egui::CornerRadius::same(RADIUS_CONTROL.saturating_sub(2)),
                ROW_SELECTED(),
            );
            painter.rect_stroke(
                segment.shrink(2.0),
                egui::CornerRadius::same(RADIUS_CONTROL.saturating_sub(2)),
                egui::Stroke::new(1.0, ACCENT()),
                egui::StrokeKind::Inside,
            );
        } else if response.hovered() {
            painter.rect_filled(
                segment.shrink(2.0),
                egui::CornerRadius::same(RADIUS_CONTROL.saturating_sub(2)),
                HOVER(),
            );
        }
        let color = if is_active {
            TEXT()
        } else if response.hovered() {
            TEXT_ICON()
        } else {
            TEXT_MUTED()
        };
        painter.text(
            segment.center(),
            egui::Align2::CENTER_CENTER,
            *label,
            if is_active {
                bold_font(ui.ctx(), TEXT_SMALL + 0.5)
            } else {
                ui_font(ui.ctx(), TEXT_SMALL + 0.5)
            },
            color,
        );
        if response.clicked() {
            clicked = Some(index);
        }
    }
    clicked
}

fn pill_filters(ui: &mut egui::Ui, id_salt: &str, labels: &[&str], active: usize) -> Option<usize> {
    let mut clicked = None;
    ui.horizontal_wrapped(|ui| {
        for (index, label) in labels.iter().enumerate() {
            let text = egui::RichText::new(*label)
                .size(TEXT_SMALL)
                .color(if index == active {
                    ON_ACCENT()
                } else {
                    TEXT_MUTED()
                });
            let button = egui::Button::new(text)
                .fill(if index == active {
                    ACCENT()
                } else {
                    PANEL_RAISED()
                })
                .stroke(egui::Stroke::new(
                    1.0,
                    if index == active {
                        ACCENT()
                    } else {
                        SEPARATOR()
                    },
                ));
            if ui
                .push_id((id_salt, index), |ui| {
                    ui.add(button.min_size(egui::vec2(0.0, 22.0)))
                })
                .inner
                .clicked()
            {
                clicked = Some(index);
            }
        }
    });
    clicked
}

fn bold_button(ui: &mut egui::Ui, active: bool) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(28.0, CONTROL_ROW_HEIGHT), egui::Sense::click());
    let painter = ui.painter_at(rect);
    let radius = egui::CornerRadius::same(RADIUS_CONTROL);
    painter.rect_filled(
        rect,
        radius,
        if active {
            ROW_SELECTED()
        } else {
            PANEL_RAISED()
        },
    );
    painter.rect_stroke(
        rect,
        radius,
        egui::Stroke::new(1.0, if active { ACCENT() } else { SEPARATOR() }),
        egui::StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "B",
        bold_font(ui.ctx(), TEXT_BODY),
        if active { ACCENT() } else { TEXT() },
    );
    response.on_hover_text("Gras")
}

fn alignment_icon_bar(ui: &mut egui::Ui, current: TextAlignment) -> Option<TextAlignment> {
    let labels = [
        (TextAlignment::Left, "Aligner à gauche"),
        (TextAlignment::Center, "Centrer"),
        (TextAlignment::Right, "Aligner à droite"),
    ];
    let width = ui.available_width();
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(width, CONTROL_ROW_HEIGHT), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    let radius = egui::CornerRadius::same(RADIUS_CONTROL);
    painter.rect_filled(rect, radius, INPUT_BG());
    painter.rect_stroke(
        rect,
        radius,
        egui::Stroke::new(1.0, SEPARATOR()),
        egui::StrokeKind::Inside,
    );
    let segment_width = rect.width() / labels.len() as f32;
    let mut clicked = None;
    for (index, (alignment, tooltip)) in labels.iter().enumerate() {
        let segment = egui::Rect::from_min_size(
            egui::pos2(rect.left() + segment_width * index as f32, rect.top()),
            egui::vec2(segment_width, rect.height()),
        );
        let response = ui.interact(
            segment,
            ui.id().with(("text-alignment", index)),
            egui::Sense::click(),
        );
        let is_active = *alignment == current;
        if is_active || response.hovered() {
            painter.rect_filled(
                segment.shrink(2.0),
                egui::CornerRadius::same(RADIUS_CONTROL.saturating_sub(2)),
                if is_active { ROW_SELECTED() } else { HOVER() },
            );
        }
        let color = if is_active { ACCENT() } else { TEXT_MUTED() };
        paint_alignment_glyph(&painter, segment, *alignment, color);
        let response = response.on_hover_text(*tooltip);
        if response.clicked() {
            clicked = Some(*alignment);
        }
    }
    clicked
}

fn paint_alignment_glyph(
    painter: &egui::Painter,
    rect: egui::Rect,
    alignment: TextAlignment,
    color: egui::Color32,
) {
    let widths = [12.0f32, 8.0, 12.0];
    let gap = 4.0;
    let total = widths.iter().sum::<f32>() + gap * 2.0;
    let left = match alignment {
        TextAlignment::Left => rect.center().x - total * 0.5,
        TextAlignment::Center => rect.center().x - total * 0.5,
        TextAlignment::Right => rect.center().x - total * 0.5,
    };
    let mut y = rect.center().y - (12.0 + gap * 2.0) * 0.5 + 1.0;
    for width in widths {
        let x0 = match alignment {
            TextAlignment::Left => left + 1.0,
            TextAlignment::Center => left + (total - width) * 0.5,
            TextAlignment::Right => left + total - width - 1.0,
        };
        painter.line_segment(
            [egui::pos2(x0, y), egui::pos2(x0 + width, y)],
            egui::Stroke::new(1.5, color),
        );
        y += gap;
    }
}

fn slider_with_suffix(
    ui: &mut egui::Ui,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    suffix: &str,
) -> bool {
    let drag_width = 66.0;
    let slider_width = (ui.available_width() - drag_width - CONTROL_GAP).max(40.0);
    ui.spacing_mut().slider_width = slider_width;
    ui.add(egui::Slider::new(value, range).suffix(suffix))
        .changed()
}

fn size_control(ui: &mut egui::Ui, value: &mut f32) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        let drag_width = 66.0;
        let slider_width = (ui.available_width() - drag_width - CONTROL_GAP).max(40.0);
        ui.spacing_mut().slider_width = slider_width;
        changed |= ui
            .add(egui::Slider::new(value, 8.0..=240.0).show_value(false))
            .changed();
        changed |= ui
            .add_sized(
                egui::vec2(drag_width, CONTROL_ROW_HEIGHT),
                egui::DragValue::new(value)
                    .range(8.0..=512.0)
                    .speed(1.0)
                    .suffix(" px"),
            )
            .changed();
    });
    changed
}

fn position_columns(ui: &mut egui::Ui, x: &mut f32, y: &mut f32) -> (bool, bool) {
    two_equal_columns(
        ui,
        |ui| {
            ui.add_sized(
                egui::vec2(ui.available_width(), CONTROL_ROW_HEIGHT),
                egui::DragValue::new(x)
                    .range(0.0..=100.0)
                    .speed(0.5)
                    .suffix(" % X"),
            )
            .changed()
        },
        |ui| {
            ui.add_sized(
                egui::vec2(ui.available_width(), CONTROL_ROW_HEIGHT),
                egui::DragValue::new(y)
                    .range(0.0..=100.0)
                    .speed(0.5)
                    .suffix(" % Y"),
            )
            .changed()
        },
    )
}

fn timing_columns(ui: &mut egui::Ui, clip: &mut TextClip) -> (bool, bool) {
    let mut start_seconds = clip.start_us as f64 / 1_000_000.0;
    let mut duration_seconds = clip.duration_us as f64 / 1_000_000.0;
    let (changed_start, changed_duration) = two_equal_columns(
        ui,
        |ui| {
            ui.add_sized(
                egui::vec2(ui.available_width(), CONTROL_ROW_HEIGHT),
                egui::DragValue::new(&mut start_seconds)
                    .range(0.0..=3600.0)
                    .speed(0.01)
                    .prefix("Début ")
                    .suffix(" s"),
            )
            .changed()
        },
        |ui| {
            ui.add_sized(
                egui::vec2(ui.available_width(), CONTROL_ROW_HEIGHT),
                egui::DragValue::new(&mut duration_seconds)
                    .range(0.01..=3600.0)
                    .speed(0.01)
                    .prefix("Durée ")
                    .suffix(" s"),
            )
            .changed()
        },
    );
    if changed_start {
        clip.start_us = (start_seconds * 1_000_000.0).round() as i64;
    }
    if changed_duration {
        clip.duration_us = (duration_seconds * 1_000_000.0).round() as i64;
    }
    (changed_start, changed_duration)
}

fn color_hex_editor(ui: &mut egui::Ui, hex: &mut String) -> bool {
    let rgb = parse_color(hex).unwrap_or([255, 255, 255]);
    let mut color = color_from_rgb(rgb);
    let mut changed = false;
    ui.horizontal(|ui| {
        if ui.color_edit_button_srgba(&mut color).changed() {
            *hex = format!("#{:02X}{:02X}{:02X}", color.r(), color.g(), color.b());
            changed = true;
        }
        ui.label(
            egui::RichText::new(hex.as_str())
                .monospace()
                .size(TEXT_SMALL)
                .color(TEXT_MUTED()),
        );
    });
    changed
}

fn font_family_combo(ui: &mut egui::Ui, clip_id: &str, font_family: &mut Option<String>) -> bool {
    let selected = font_family.clone().unwrap_or_else(|| "Système".to_owned());
    let mut chosen = selected.clone();
    egui::ComboBox::from_id_salt(("text-font-family", clip_id))
        .selected_text(egui::RichText::new(selected.clone()).size(TEXT_SMALL))
        .width(ui.available_width())
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut chosen, "Système".to_owned(), "Système");
            if let Some(custom) = font_family.as_deref()
                && !FONT_CHOICES.contains(&custom)
                && custom != "Système"
            {
                ui.selectable_value(&mut chosen, custom.to_owned(), custom);
            }
            for family in FONT_CHOICES {
                ui.selectable_value(&mut chosen, family.to_owned(), family);
            }
        });
    if chosen != selected {
        *font_family = (chosen != "Système").then_some(chosen);
        true
    } else {
        false
    }
}

fn role_combo(ui: &mut egui::Ui, clip_id: &str, role: &mut TextRole) -> bool {
    let previous = *role;
    egui::ComboBox::from_id_salt(("text-role", clip_id))
        .selected_text(egui::RichText::new(role_label(*role)).size(TEXT_SMALL))
        .width(ui.available_width())
        .show_ui(ui, |ui| {
            for (value, label) in [
                (TextRole::Graphic, "Graphique"),
                (TextRole::Subtitle, "Sous-titre"),
                (TextRole::Narration, "Narration"),
            ] {
                ui.selectable_value(role, value, label);
            }
        });
    *role != previous
}

fn role_label(role: TextRole) -> &'static str {
    match role {
        TextRole::Graphic => "Graphique",
        TextRole::Subtitle => "Sous-titre",
        TextRole::Narration => "Narration",
    }
}

fn section_rule(ui: &mut egui::Ui) {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter()
        .rect_filled(rect, egui::CornerRadius::ZERO, alpha(SEPARATOR(), 150));
}

// ── Préréglages ──────────────────────────────────────────────────────────────

fn style_preset_grid(
    ui: &mut egui::Ui,
    clip: &TextClip,
    treatment: Option<&TextTreatment>,
) -> Option<usize> {
    let cols: usize = if ui.available_width() >= 320.0 { 5 } else { 3 };
    let gap = ui.spacing().item_spacing.x;
    let tile_width = (((ui.available_width() - gap * (cols.saturating_sub(1)) as f32 - 2.0)
        / cols as f32)
        .floor())
    .max(40.0);
    let mut clicked = None;
    ui.horizontal_wrapped(|ui| {
        for (index, preset) in TEXT_STYLE_PRESETS.iter().enumerate() {
            let selected = preset_matches(preset, clip, treatment);
            let (rect, response) = ui.allocate_exact_size(
                egui::vec2(tile_width, PRESET_TILE_HEIGHT),
                egui::Sense::click(),
            );
            let painter = ui.painter_at(rect);
            let radius = egui::CornerRadius::same(RADIUS_CONTROL);
            painter.rect_filled(rect, radius, color_from_rgb(preset.tile_bg));
            painter.rect_stroke(
                rect,
                radius,
                egui::Stroke::new(
                    if selected { 2.0 } else { 1.0 },
                    if selected { ACCENT() } else { SEPARATOR() },
                ),
                egui::StrokeKind::Inside,
            );
            if preset.id == "none" {
                let inset = rect.shrink(9.0);
                painter.line_segment(
                    [inset.left_bottom(), inset.right_top()],
                    egui::Stroke::new(1.5, color_from_rgb(preset.tile_fg)),
                );
            } else {
                let font = bold_font(ui.ctx(), TEXT_SMALL + 2.0);
                if let Some((outline_hex, _)) = preset.outline
                    && let Some(rgb) = parse_color(outline_hex)
                {
                    let stroke_color = color_from_rgb(rgb);
                    for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                        painter.text(
                            rect.center() + egui::vec2(dx, dy),
                            egui::Align2::CENTER_CENTER,
                            "Aa",
                            font.clone(),
                            stroke_color,
                        );
                    }
                }
                painter.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "Aa",
                    font,
                    color_from_rgb(preset.tile_fg),
                );
            }
            let response = response.on_hover_text(preset.name);
            if response.clicked() {
                clicked = Some(index);
            }
        }
    });
    clicked
}

fn preset_matches(
    preset: &TextStylePreset,
    clip: &TextClip,
    treatment: Option<&TextTreatment>,
) -> bool {
    if !clip.color_hex.eq_ignore_ascii_case(preset.color_hex) || clip.bold != preset.bold {
        return false;
    }
    let plain = treatment.is_none_or(|treatment| {
        treatment.outline.is_none()
            && treatment.shadow.is_none()
            && treatment.background.is_none()
            && treatment.frame.is_none()
    });
    if preset.id == "none" {
        return plain;
    }
    let Some(treatment) = treatment else {
        return false;
    };
    let outline_matches = match (preset.outline, treatment.outline.as_ref()) {
        (None, None) => true,
        (Some((color, width)), Some(outline)) => {
            outline.color_hex.eq_ignore_ascii_case(color) && (outline.width_px - width).abs() < 0.01
        }
        _ => false,
    };
    let shadow_matches = match (preset.shadow, treatment.shadow.as_ref()) {
        (None, None) => true,
        (Some((color, blur, offset_x, offset_y)), Some(shadow)) => {
            shadow.color_hex.eq_ignore_ascii_case(color)
                && (shadow.blur_px - blur).abs() < 0.01
                && (shadow.offset_x_px - offset_x).abs() < 0.01
                && (shadow.offset_y_px - offset_y).abs() < 0.01
        }
        _ => false,
    };
    let background_matches = match (preset.background, treatment.background.as_ref()) {
        (None, None) => true,
        (Some((color, padding_x, padding_y, radius)), Some(background)) => {
            background.color_hex.eq_ignore_ascii_case(color)
                && (background.padding_x_px - padding_x).abs() < 0.01
                && (background.padding_y_px - padding_y).abs() < 0.01
                && (background.radius_px - radius).abs() < 0.01
        }
        _ => false,
    };
    let frame_matches = match (preset.frame, treatment.frame.as_ref()) {
        (None, None) => true,
        (Some((color, width, padding, radius)), Some(frame)) => {
            frame.color_hex.eq_ignore_ascii_case(color)
                && (frame.width_px - width).abs() < 0.01
                && (frame.padding_px - padding).abs() < 0.01
                && (frame.radius_px - radius).abs() < 0.01
        }
        _ => false,
    };
    outline_matches && shadow_matches && background_matches && frame_matches
}

fn apply_style_preset(workspace: &mut StudioWorkspace, clip_id: &str, index: usize) {
    let Some(preset) = TEXT_STYLE_PRESETS.get(index) else {
        return;
    };
    let Some(composition) = workspace.composition.active.as_ref() else {
        return;
    };
    let Some(stored_clip) = composition
        .text_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
        .cloned()
    else {
        return;
    };
    let stored_treatment = composition
        .text_audio
        .treatments
        .iter()
        .find(|treatment| treatment.clip_id == clip_id)
        .cloned();

    let mut clip = stored_clip;
    clip.color_hex = preset.color_hex.to_owned();
    clip.bold = preset.bold;
    let mut operations = Vec::with_capacity(2);
    operations.push(TextAudioEdit::UpdateTextClip { clip });

    if preset.id == "none" {
        operations.push(TextAudioEdit::RemoveTreatment {
            clip_id: clip_id.to_owned(),
        });
    } else {
        let mut treatment =
            stored_treatment.unwrap_or_else(|| TextTreatment::neutral_for_clip(clip_id));
        treatment.font_weight = if preset.bold { 700 } else { 400 };
        treatment.outline = preset.outline.map(|(color, width)| OutlineStyle {
            color_hex: color.to_owned(),
            width_px: width,
        });
        treatment.shadow = preset
            .shadow
            .map(|(color, blur, offset_x, offset_y)| ShadowStyle {
                color_hex: color.to_owned(),
                blur_px: blur,
                offset_x_px: offset_x,
                offset_y_px: offset_y,
            });
        treatment.background = preset
            .background
            .map(|(color, padding_x, padding_y, radius)| BackgroundStyle {
                color_hex: color.to_owned(),
                padding_x_px: padding_x,
                padding_y_px: padding_y,
                radius_px: radius,
            });
        treatment.frame = preset
            .frame
            .map(|(color, width, padding, radius)| FrameStyle {
                color_hex: color.to_owned(),
                width_px: width,
                padding_px: padding,
                radius_px: radius,
            });
        operations.push(TextAudioEdit::SetTreatment { treatment });
    }
    apply_edits(workspace, operations);
}

// ── Cartes d'animation ───────────────────────────────────────────────────────

fn animation_card(
    ui: &mut egui::Ui,
    size: egui::Vec2,
    label: &str,
    recipe: Option<TextRecipe>,
    active: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let painter = ui.painter_at(rect);
    let radius = egui::CornerRadius::same(RADIUS_CONTROL);
    painter.rect_filled(rect, radius, PANEL_RAISED());
    painter.rect_stroke(
        rect,
        radius,
        egui::Stroke::new(
            if active { 2.0 } else { 1.0 },
            if active { ACCENT() } else { SEPARATOR() },
        ),
        egui::StrokeKind::Inside,
    );
    let icon_rect = egui::Rect::from_min_size(
        rect.min + egui::vec2(6.0, 6.0),
        egui::vec2(rect.width() - 12.0, rect.height() - 26.0),
    );
    paint_recipe_icon(
        &painter,
        icon_rect,
        recipe,
        if active { ACCENT() } else { TEXT_MUTED() },
    );
    painter.text(
        egui::pos2(rect.center().x, rect.bottom() - 10.0),
        egui::Align2::CENTER_CENTER,
        label,
        ui_font(ui.ctx(), TEXT_TINY),
        if active { TEXT() } else { TEXT_MUTED() },
    );
    response.on_hover_text(label)
}

fn paint_recipe_icon(
    painter: &egui::Painter,
    rect: egui::Rect,
    recipe: Option<TextRecipe>,
    color: egui::Color32,
) {
    let bar = |y: f32, width: f32, alpha_factor: f32| {
        let x0 = rect.center().x - width * 0.5;
        painter.line_segment(
            [egui::pos2(x0, y), egui::pos2(x0 + width, y)],
            egui::Stroke::new(2.0, alpha(color, (255.0 * alpha_factor) as u8)),
        );
    };
    let inner = rect.shrink2(egui::vec2(6.0, 2.0));
    match recipe {
        None => {
            painter.line_segment(
                [inner.left_bottom(), inner.right_top()],
                egui::Stroke::new(1.5, color),
            );
        }
        Some(TextRecipe::Fade) => {
            bar(
                inner.top() + inner.height() * 0.25,
                inner.width() * 0.7,
                0.35,
            );
            bar(inner.center().y, inner.width() * 0.8, 0.65);
            bar(
                inner.bottom() - inner.height() * 0.25,
                inner.width() * 0.9,
                1.0,
            );
        }
        Some(TextRecipe::Slide) => {
            bar(inner.center().y, inner.width() * 0.8, 1.0);
            painter.line_segment(
                [
                    egui::pos2(inner.center().x, inner.top() + 1.0),
                    egui::pos2(inner.center().x, inner.center().y - 3.0),
                ],
                egui::Stroke::new(1.5, color),
            );
            painter.line_segment(
                [
                    egui::pos2(inner.center().x - 3.0, inner.top() + 4.0),
                    egui::pos2(inner.center().x, inner.top() + 1.0),
                ],
                egui::Stroke::new(1.5, color),
            );
            painter.line_segment(
                [
                    egui::pos2(inner.center().x + 3.0, inner.top() + 4.0),
                    egui::pos2(inner.center().x, inner.top() + 1.0),
                ],
                egui::Stroke::new(1.5, color),
            );
        }
        Some(TextRecipe::GroupReveal) => {
            for index in 0..3 {
                let width = inner.width() * (0.3 + index as f32 * 0.2);
                bar(
                    inner.top() + 2.0 + index as f32 * (inner.height() - 4.0) / 2.0,
                    width,
                    (index + 1) as f32 / 3.0,
                );
            }
        }
        Some(TextRecipe::WordReveal) => {
            let step = inner.width() / 4.0;
            for index in 0..4 {
                let x0 = inner.left() + step * index as f32 + 1.0;
                painter.line_segment(
                    [
                        egui::pos2(x0, inner.center().y),
                        egui::pos2(x0 + step * 0.6, inner.center().y),
                    ],
                    egui::Stroke::new(
                        2.0,
                        alpha(color, ((index as f32 + 1.0) / 4.0 * 255.0) as u8),
                    ),
                );
            }
        }
        Some(TextRecipe::WordEmphasis) => {
            bar(inner.center().y - 3.0, inner.width() * 0.6, 0.5);
            bar(inner.center().y + 3.0, inner.width() * 0.6, 0.5);
            painter.circle_filled(inner.center(), 3.5, color);
        }
        Some(TextRecipe::FrameReveal) => {
            painter.rect_stroke(
                inner,
                egui::CornerRadius::same(3),
                egui::Stroke::new(1.5, color),
                egui::StrokeKind::Inside,
            );
            bar(inner.center().y, inner.width() * 0.55, 1.0);
        }
    }
}

// ── État temporaire egui ─────────────────────────────────────────────────────

fn temp_state<T: Clone + Send + Sync + 'static>(
    ctx: &egui::Context,
    id: egui::Id,
    default: T,
) -> T {
    ctx.data(|data| data.get_temp::<T>(id)).unwrap_or(default)
}

fn set_temp_state<T: Clone + Send + Sync + 'static>(ctx: &egui::Context, id: egui::Id, value: T) {
    ctx.data_mut(|data| data.insert_temp(id, value));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip_with(color: &str, bold: bool) -> TextClip {
        TextClip {
            clip_id: "clip".into(),
            track_id: "track".into(),
            start_us: 0,
            duration_us: 1_000_000,
            text: "Bonjour".into(),
            font_size_px: 48.0,
            color_hex: color.into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold,
            box_style: None,
        }
    }

    #[test]
    fn text_style_presets_keep_unique_ids_and_parsable_colors() {
        let mut ids = std::collections::HashSet::new();
        for preset in &TEXT_STYLE_PRESETS {
            assert!(ids.insert(preset.id), "identifiant dupliqué: {}", preset.id);
            assert!(
                parse_color(preset.color_hex).is_some(),
                "couleur illisible: {}",
                preset.color_hex
            );
            if let Some((color, _)) = preset.outline {
                assert!(parse_color(color).is_some());
            }
            if let Some((color, _, _, _)) = preset.shadow {
                assert!(parse_color(color).is_some());
            }
            if let Some((color, _, _, _)) = preset.background {
                assert!(parse_color(color).is_some());
            }
            if let Some((color, _, _, _)) = preset.frame {
                assert!(parse_color(color).is_some());
            }
        }
    }

    #[test]
    fn plain_clip_matches_the_none_preset_only() {
        let clip = clip_with("#FFFFFF", true);
        let matched: Vec<&str> = TEXT_STYLE_PRESETS
            .iter()
            .filter(|preset| preset_matches(preset, &clip, None))
            .map(|preset| preset.id)
            .collect();
        assert_eq!(matched, vec!["none"]);
    }

    #[test]
    fn badge_preset_matches_after_application() {
        let clip = clip_with("#FFFFFF", true);
        let treatment = TextTreatment {
            shadow: None,
            background: Some(BackgroundStyle {
                color_hex: "#7036E8".into(),
                padding_x_px: 16.0,
                padding_y_px: 8.0,
                radius_px: 8.0,
            }),
            ..TextTreatment::neutral_for_clip("clip")
        };
        let badge = TEXT_STYLE_PRESETS
            .iter()
            .find(|preset| preset.id == "violet-badge")
            .expect("le préréglage existe");
        assert!(preset_matches(badge, &clip, Some(&treatment)));
    }

    fn text_workspace() -> StudioWorkspace {
        let mut workspace = StudioWorkspace::default();
        let mut composition = Composition::blank("project", "Test Texte");
        composition
            .tracks
            .push(crate::editing_studio::CompositionTrack {
                track_id: "track-text".into(),
                name: "Texte 1".into(),
                locked: false,
                visible: true,
                muted: false,
            });
        composition.text_clips.push(TextClip {
            clip_id: "clip-1".into(),
            track_id: "track-text".into(),
            start_us: 0,
            duration_us: 3_000_000,
            text: "Premier titre".into(),
            font_size_px: 64.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: true,
            box_style: None,
        });
        composition.text_clips.push(TextClip {
            clip_id: "clip-2".into(),
            track_id: "track-text".into(),
            start_us: 3_500_000,
            duration_us: 2_000_000,
            text: "Deuxième titre".into(),
            font_size_px: 48.0,
            color_hex: "#FFE42D".into(),
            x_percent: 50.0,
            y_percent: 70.0,
            alignment: TextAlignment::Left,
            bold: true,
            box_style: None,
        });
        workspace.composition.active = Some(composition);
        workspace.composition.selected_clip_id = Some("clip-1".into());
        workspace
    }

    fn collect_texts(shapes: &[egui::epaint::ClippedShape]) -> Vec<(String, egui::Rect)> {
        fn visit(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
            match shape {
                egui::Shape::Text(text) => {
                    out.push((text.galley.text().to_owned(), text.visual_bounding_rect()));
                }
                egui::Shape::Vec(children) => {
                    for child in children {
                        visit(child, out);
                    }
                }
                _ => {}
            }
        }
        let mut out = Vec::new();
        for clipped in shapes {
            visit(&clipped.shape, &mut out);
        }
        out
    }

    fn click_at(
        ctx: &egui::Context,
        workspace: &mut StudioWorkspace,
        screen: egui::Rect,
        pos: egui::Pos2,
        tab: usize,
    ) -> Vec<(String, egui::Rect)> {
        for pressed in [true, false] {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events: vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        show_single(ui, ctx, workspace, tab);
                    });
                },
            );
        }
        let settle = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    show_single(ui, ctx, workspace, tab);
                });
            },
        );
        collect_texts(&settle.shapes)
    }

    #[test]
    fn font_family_and_role_combos_persist_to_treatment() {
        let ctx = egui::Context::default();
        let mut workspace = text_workspace();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(420.0, 820.0));
        let initial = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    show_single(ui, ctx, &mut workspace, 0);
                });
            },
        );
        let texts = collect_texts(&initial.shapes);
        let system_rect = texts
            .iter()
            .find(|(text, _)| text == "Système")
            .expect("combo Police visible")
            .1;

        let popup_texts = click_at(&ctx, &mut workspace, screen, system_rect.center(), 0);
        let inter_rect = popup_texts
            .iter()
            .find(|(text, _)| text == "Inter")
            .expect("option Inter visible dans la popup")
            .1;
        let after_font = click_at(&ctx, &mut workspace, screen, inter_rect.center(), 0);

        let treatment = workspace
            .composition
            .active
            .as_ref()
            .unwrap()
            .text_audio
            .treatments
            .iter()
            .find(|item| item.clip_id == "clip-1")
            .expect("le choix de police doit créer/persister TextTreatment");
        assert_eq!(treatment.font_family.as_deref(), Some("Inter"));

        let role_rect = after_font
            .iter()
            .find(|(text, _)| text == "Graphique")
            .expect("combo Rôle visible")
            .1;
        let role_popup = click_at(&ctx, &mut workspace, screen, role_rect.center(), 0);
        let subtitle_rect = role_popup
            .iter()
            .find(|(text, _)| text == "Sous-titre")
            .expect("option Sous-titre visible")
            .1;
        click_at(&ctx, &mut workspace, screen, subtitle_rect.center(), 0);

        let treatment = workspace
            .composition
            .active
            .as_ref()
            .unwrap()
            .text_audio
            .treatments
            .iter()
            .find(|item| item.clip_id == "clip-1")
            .unwrap();
        assert_eq!(treatment.role, TextRole::Subtitle);
    }

    #[test]
    fn text_inspector_recipe_apply_and_clear_with_undo() {
        let ctx = egui::Context::default();
        let mut workspace = text_workspace();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(420.0, 820.0));
        let initial = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    show_single(ui, ctx, &mut workspace, 1);
                });
            },
        );
        let texts = collect_texts(&initial.shapes);
        let fade_rect = texts
            .iter()
            .find(|(text, _)| text == "Fondu")
            .expect("carte Fondu visible")
            .1;

        let after_apply = click_at(&ctx, &mut workspace, screen, fade_rect.center(), 1);
        let animations = &workspace
            .composition
            .active
            .as_ref()
            .unwrap()
            .text_audio
            .animations;
        assert_eq!(animations.len(), 1);
        assert_eq!(animations[0].recipe, Some(TextRecipe::Fade));

        let clear_rect = after_apply
            .iter()
            .find(|(text, _)| text == "Retirer l’animation")
            .expect("bouton Retirer l’animation visible")
            .1;
        click_at(&ctx, &mut workspace, screen, clear_rect.center(), 1);
        assert!(
            workspace
                .composition
                .active
                .as_ref()
                .unwrap()
                .text_audio
                .animations
                .is_empty()
        );

        workspace.composition.undo();
        assert_eq!(
            workspace
                .composition
                .active
                .as_ref()
                .unwrap()
                .text_audio
                .animations
                .len(),
            1
        );
    }

    #[test]
    fn text_inspector_multi_selection_preserves_individual_texts() {
        let ctx = egui::Context::default();
        let mut workspace = text_workspace();
        let selected_ids = vec!["clip-1".to_owned(), "clip-2".to_owned()];
        workspace.composition.selected_clip_ids = selected_ids.iter().cloned().collect();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(420.0, 820.0));
        let initial = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    show_multi(ui, &mut workspace, &selected_ids, 0);
                });
            },
        );
        let texts = collect_texts(&initial.shapes);
        let bold_rect = texts
            .iter()
            .find(|(text, _)| text == "B")
            .expect("bouton Gras visible")
            .1;
        for pressed in [true, false] {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events: vec![
                        egui::Event::PointerMoved(bold_rect.center()),
                        egui::Event::PointerButton {
                            pos: bold_rect.center(),
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        show_multi(ui, &mut workspace, &selected_ids, 0);
                    });
                },
            );
        }

        let active = workspace.composition.active.as_ref().unwrap();
        assert_eq!(active.text_clips[0].text, "Premier titre");
        assert_eq!(active.text_clips[1].text, "Deuxième titre");
        assert!(!active.text_clips[0].bold);
        assert!(!active.text_clips[1].bold);
    }
}
