use eframe::egui;
use serde_json::{Map, Value, json};
use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use super::app_state::{EditingStudioTemplateCatalogTab, EditingStudioUiState};
use super::editing_studio_theme::*;
use crate::editing_studio::{
    Composition, CompositionAspectRatio, TemplateCatalog, TemplateInstanceMetadata,
    TemplateManifest, TemplateParameter, TemplateParameterKind, Workspace as StudioWorkspace,
    find_any_manifest, find_backdrop_track_entry, is_backdrop_track_name, parse_color,
    refresh_catalog_if_needed,
};

const SCENE_CATEGORIES: [&str; 3] = ["motion", "title", "quiz"];

#[path = "editing_studio_template_ui/reference.rs"]
mod reference;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum TemplateCategoryFilter {
    #[default]
    All,
    Motion,
    Title,
    Quiz,
}

impl TemplateCategoryFilter {
    const ALL: [Self; 4] = [Self::All, Self::Motion, Self::Title, Self::Quiz];

    fn label(self) -> &'static str {
        match self {
            Self::All => "Tous",
            Self::Motion => "Motion",
            Self::Title => "Titres",
            Self::Quiz => "Quiz",
        }
    }

    fn matches(self, category: &str) -> bool {
        match self {
            Self::All => true,
            Self::Motion => category == "motion",
            Self::Title => category == "title",
            Self::Quiz => category == "quiz",
        }
    }
}

#[cfg(feature = "gui-diagnostics")]
pub(super) fn configure_grid_diagnostic(
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    proof: &str,
) -> Result<(), String> {
    use crate::editing_studio::{Composition, CompositionAspectRatio, apply_template};
    let template_id = match proof {
        "graphic" => "fable-css-wave-card",
        "playbook" => "fable-5-2-reel-playbook",
        _ => return Err("Preuve de gabarit Fable inconnue.".into()),
    };
    let mut composition = Composition::blank_with_aspect_ratio(
        "gui-fixture",
        "Grille Fable",
        CompositionAspectRatio::Portrait9x16,
    );
    let instance = apply_template(&mut composition, template_id, 0, &Map::new(), None)?;
    let selected = if proof == "graphic" {
        let grid_clip_id = composition
            .graphic_clips
            .iter()
            .find(|clip| clip.box_style.vector_rig.is_some())
            .map(|clip| clip.clip_id.clone())
            .ok_or("Grille graphique absente de la scène pilote.")?;
        composition.template_instances.clear();
        composition.linked_clip_groups.clear();
        grid_clip_id
    } else {
        composition.template_instances[0].is_collapsed = false;
        instance.master_clip_id
    };
    workspace
        .composition
        .set_diagnostic_composition(composition)?;
    workspace.composition.select_clip(Some(selected));
    workspace.composition.set_playhead_us(1_500_000);
    editor_ui.template_search_query = if proof == "playbook" {
        "fable".into()
    } else {
        "css wave".into()
    };
    Ok(())
}

/// Ce que transporte le glisser-déposer depuis le panneau Templates.
#[derive(Clone, Debug)]
pub(super) struct MotionTemplateDragPayload {
    pub template_id: String,
    pub duration_seconds: u32,
    pub component_track: Option<String>,
    pub transparent_background: bool,
}

pub(super) fn template_duration_label(manifest: &TemplateManifest) -> String {
    let duration_us = manifest.default_duration_us();
    if duration_us % 1_000_000 == 0 {
        (duration_us / 1_000_000).to_string()
    } else {
        format!("{:.1}", duration_us as f64 / 1_000_000.0)
    }
}

/// Les gabarits personnalisés apparaissent dès qu’ils sont écrits sur disque.
#[allow(clippy::type_complexity)]
static SCENE_TEMPLATE_CACHE: OnceLock<
    Mutex<Option<(Instant, Vec<TemplateManifest>, Vec<TemplateManifest>)>>,
> = OnceLock::new();

fn scene_templates() -> Vec<TemplateManifest> {
    cached_template_list(false)
}

fn brick_templates() -> Vec<TemplateManifest> {
    cached_template_list(true)
}

fn cached_template_list(bricks: bool) -> Vec<TemplateManifest> {
    let cache = SCENE_TEMPLATE_CACHE.get_or_init(|| Mutex::new(None));
    let mut guard = match cache.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    let fresh = guard
        .as_ref()
        .is_some_and(|(cached_at, _, _)| cached_at.elapsed() < Duration::from_secs(300));
    if !fresh {
        match refresh_catalog_if_needed(guard.is_none()) {
            Ok(Some(catalog)) => {
                let (scenes, brick_templates) = template_lists_from_catalog(catalog);
                guard.replace((Instant::now(), scenes, brick_templates));
            }
            Ok(None) => {
                if let Some((cached_at, _, _)) = guard.as_mut() {
                    *cached_at = Instant::now();
                }
            }
            Err(_) if guard.is_some() => {
                if let Some((cached_at, _, _)) = guard.as_mut() {
                    *cached_at = Instant::now();
                }
            }
            Err(_) => {}
        }
    }
    guard
        .as_ref()
        .map(|(_, scenes, brick_templates)| {
            if bricks {
                brick_templates.clone()
            } else {
                scenes.clone()
            }
        })
        .unwrap_or_default()
}

fn template_lists_from_catalog(
    catalog: TemplateCatalog,
) -> (Vec<TemplateManifest>, Vec<TemplateManifest>) {
    let mut bricks = catalog
        .manifests
        .iter()
        .filter(|manifest| {
            SCENE_CATEGORIES.contains(&manifest.category.as_str())
                && manifest.kind.as_deref() != Some("playbook")
        })
        .cloned()
        .collect::<Vec<_>>();
    let mut scenes = catalog
        .visible_manifests()
        .into_iter()
        .filter(|manifest| SCENE_CATEGORIES.contains(&manifest.category.as_str()))
        .collect::<Vec<_>>();
    scenes.sort_by(|left, right| left.name.cmp(&right.name));
    bricks.sort_by(|left, right| left.name.cmp(&right.name));
    (scenes, bricks)
}

/// Oublie le catalogue retenu : un gabarit qui vient d’être enregistré doit être posable sur-le-champ.
fn invalidate_scene_templates() {
    if let Some(cache) = SCENE_TEMPLATE_CACHE.get()
        && let Ok(mut guard) = cache.lock()
    {
        *guard = None;
    }
}

fn matches_query(query: &str, manifest: &TemplateManifest) -> bool {
    let query = query.trim().to_lowercase();
    query.is_empty()
        || manifest.name.to_lowercase().contains(&query)
        || manifest.id.contains(&query)
        || manifest.category.to_lowercase().contains(&query)
        || manifest.description.to_lowercase().contains(&query)
        || manifest
            .tone_tags
            .iter()
            .any(|tag| tag.to_lowercase().contains(&query))
        || manifest
            .intent_tags
            .iter()
            .any(|tag| tag.to_lowercase().contains(&query))
        || manifest.beat_markers.iter().any(|marker| {
            marker.id.to_lowercase().contains(&query)
                || marker.label.to_lowercase().contains(&query)
        })
}

pub(super) fn brick_label(template_id: &str, track_name: &str) -> String {
    const LABELS: [(&str, &str, &str); 30] = [
        ("title-card-basic", "V_Titre", "Titre principal"),
        ("quiz-scanner-dynamic", "V_Indice", "Indice visuel & scan"),
        (
            "quiz-scanner-dynamic",
            "V_Question",
            "Question & appel à l’action",
        ),
        (
            "quiz-scanner-dynamic",
            "V_Options",
            "Choix A/B/C, chrono & réponse",
        ),
        ("quiz-mosaic-pop", "V_Tuiles", "Tuiles & indice mosaïque"),
        ("quiz-mosaic-pop", "V_Question", "En-tête & question"),
        (
            "quiz-mosaic-pop",
            "V_Options",
            "Choix pop A/B/C & révélation",
        ),
        (
            "quiz-scoreboard-express",
            "V_Scoreboard",
            "Scoreboard, points & indice",
        ),
        (
            "quiz-scoreboard-express",
            "V_Question",
            "Question & appel à l’action",
        ),
        (
            "quiz-scoreboard-express",
            "V_Options",
            "Choix express, chrono & verdict",
        ),
        ("tech-terminal-punch", "V_Titre_Badge", "Titre + badge fluo"),
        ("tech-terminal-punch", "V_Terminal", "Terminal de commande"),
        ("tech-terminal-punch", "V_Compteur", "Compteur odomètre"),
        ("tech-terminal-punch", "V_Tableau", "Tableau de lignes"),
        (
            "agent-tree-minimal",
            "V_Ligne_Conductrice",
            "Ligne conductrice",
        ),
        ("agent-tree-minimal", "V_Typo_Serif", "Typographie serif"),
        (
            "agent-tree-minimal",
            "V_Arbre_Bezier",
            "Arbre Bézier des agents",
        ),
        ("agent-tree-minimal", "V_Cartes_Agents", "Cartes des agents"),
        ("product-tilt-sphere", "V_Titre_Bicolore", "Titre bicolore"),
        ("product-tilt-sphere", "V_Carte_3D_Tilt", "Carte 3D en tilt"),
        (
            "product-tilt-sphere",
            "V_Badges_Actions",
            "Badges d’actions",
        ),
        (
            "product-tilt-sphere",
            "V_Sphere_Mosaique",
            "Sphère mosaïque",
        ),
        (
            "neural-metric-explainer",
            "V_Stepper_Haut",
            "Stepper d’introduction",
        ),
        (
            "neural-metric-explainer",
            "V_Nuage_Mots_Flou",
            "Nuage de mots flous",
        ),
        (
            "neural-metric-explainer",
            "V_Reseau_Neurones",
            "Réseau de neurones",
        ),
        (
            "neural-metric-explainer",
            "V_Boite_Compteur",
            "Boîte métrique",
        ),
        ("epic-chronology-glow", "V_Horloge_Haut", "Horloge d’époque"),
        (
            "epic-chronology-glow",
            "V_Scene_Particules",
            "Scène de particules",
        ),
        ("epic-chronology-glow", "V_Titre_Epoque", "Titre d’époque"),
        (
            "epic-chronology-glow",
            "V_Frise_Et_Courbe",
            "Frise et courbe",
        ),
    ];
    let exact = LABELS
        .iter()
        .find(|(id, track, _)| *id == template_id && *track == track_name)
        .map(|(_, _, label)| (*label).to_owned());
    if let Some(label) = exact {
        return label;
    }
    if is_backdrop_track_name(track_name) {
        return "Fond opaque".to_owned();
    }
    if track_name == "T_Chapitre" {
        return "Repère numéroté (nombre + titre)".to_owned();
    }
    // Un playbook préfixe les pistes par le type natif (`T_`, `G_`, `I_`, `V_`, `A_`) :
    // le libellé français reste celui de la piste sémantique d'origine.
    let semantic_name = track_name
        .split_once('_')
        .filter(|(prefix, _)| matches!(*prefix, "T" | "G" | "I" | "V" | "A"))
        .map_or(track_name, |(_, remainder)| remainder);
    LABELS
        .iter()
        .find(|(_, track, _)| {
            track
                .split_once('_')
                .is_some_and(|(_, remainder)| remainder == semantic_name)
        })
        .map(|(_, _, label)| (*label).to_owned())
        .unwrap_or_else(|| semantic_name.replace('_', " ").trim().to_owned())
}

fn manifest_parameter<'a>(
    manifest: &'a TemplateManifest,
    key: &str,
) -> Option<&'a TemplateParameter> {
    manifest
        .parameters
        .iter()
        .find(|parameter| parameter.key == key)
}

fn manifest_color(
    manifest: &TemplateManifest,
    key: &str,
    fallback: egui::Color32,
) -> egui::Color32 {
    manifest_parameter(manifest, key)
        .and_then(|parameter| parameter.default.as_str())
        .and_then(parse_color)
        .map_or(fallback, |rgb| {
            egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2])
        })
}

fn to_hex(color: egui::Color32) -> String {
    format!("#{:02X}{:02X}{:02X}", color.r(), color.g(), color.b())
}

fn from_hex(hex: &str, fallback: egui::Color32) -> egui::Color32 {
    parse_color(hex).map_or(fallback, |rgb| {
        egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2])
    })
}

fn contrast_text_color(fill: egui::Color32) -> egui::Color32 {
    let luminance =
        0.299 * f32::from(fill.r()) + 0.587 * f32::from(fill.g()) + 0.114 * f32::from(fill.b());
    if luminance >= 145.0 {
        egui::Color32::from_rgb(15, 20, 28)
    } else {
        egui::Color32::from_rgb(245, 248, 252)
    }
}

fn instance_needs_aspect_ratio_relayout(
    composition: &Composition,
    manifest: &TemplateManifest,
    instance: &TemplateInstanceMetadata,
) -> Option<&'static str> {
    let current_ratio =
        CompositionAspectRatio::from_dimensions(composition.width, composition.height)?;
    let (current_key, other_key) = match current_ratio {
        CompositionAspectRatio::Landscape16x9 => ("16:9", "9:16"),
        CompositionAspectRatio::Portrait9x16 => ("9:16", "16:9"),
    };
    if !manifest
        .supported_aspect_ratios
        .iter()
        .any(|supported| supported == current_key)
    {
        return None;
    }
    for recipe in &manifest.timeline_recipe.clips {
        let cur = recipe.effective_style_for(current_key);
        let other = recipe.effective_style_for(other_key);
        let cx = cur.x_percent.unwrap_or(50.0);
        let cy = cur.y_percent.unwrap_or(50.0);
        let ox = other.x_percent.unwrap_or(50.0);
        let oy = other.y_percent.unwrap_or(50.0);
        if (cx - ox).abs() <= 1.0 && (cy - oy).abs() <= 1.0 {
            continue;
        }
        let Some(clip_ids) = instance.role_clip_ids.get(&recipe.role) else {
            continue;
        };
        for clip_id in clip_ids {
            if let Some(clip) = composition
                .text_clips
                .iter()
                .find(|clip| &clip.clip_id == clip_id)
                && (clip.x_percent - ox).abs() <= 0.6
                && (clip.y_percent - oy).abs() <= 0.6
                && ((clip.x_percent - cx).abs() > 1.0 || (clip.y_percent - cy).abs() > 1.0)
            {
                return Some(current_key);
            }
        }
    }
    None
}

fn visible_category_filters(
    manifests: &[TemplateManifest],
) -> Vec<(TemplateCategoryFilter, usize)> {
    if manifests.is_empty() {
        return Vec::new();
    }
    TemplateCategoryFilter::ALL
        .into_iter()
        .filter_map(|filter| {
            let count = manifests
                .iter()
                .filter(|manifest| filter.matches(&manifest.category))
                .count();
            (count > 0).then_some((filter, count))
        })
        .collect()
}

fn category_filter_bar(
    ui: &mut egui::Ui,
    id_salt: &str,
    manifests: &[TemplateManifest],
) -> TemplateCategoryFilter {
    let filter_id = egui::Id::new(id_salt);
    let mut selected = ui
        .ctx()
        .data(|data| data.get_temp::<TemplateCategoryFilter>(filter_id))
        .unwrap_or_default();
    let visible = visible_category_filters(manifests);

    if !visible.iter().any(|(filter, _)| *filter == selected) {
        selected = TemplateCategoryFilter::All;
    }

    if !visible.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (filter, count) in visible {
                let label = format!("{} ({count})", filter.label());
                if ui
                    .selectable_label(selected == filter, egui::RichText::new(label).small())
                    .clicked()
                {
                    selected = filter;
                }
            }
        });
    }

    ui.ctx()
        .data_mut(|data| data.insert_temp(filter_id, selected));
    selected
}

/// Rangée d’onglets segmentés à hauteur fixe : reste compacte et ne consomme pas
/// toute la hauteur verticale du panneau gauche.
fn segment_tabs<T: Clone + Copy + PartialEq>(
    ui: &mut egui::Ui,
    _id: &str,
    tabs: &[(T, &str, &str)],
    selected: T,
) -> Option<T> {
    const GAP: f32 = 6.0;
    let count = tabs.len().max(1) as f32;
    let width = ((ui.available_width() - GAP * (count - 1.0)) / count).max(40.0);
    let mut clicked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        for (tab, label, tooltip) in tabs {
            let response = ui
                .add_sized(
                    egui::vec2(width, 28.0),
                    egui::Button::selectable(*tab == selected, egui::RichText::new(*label).small()),
                )
                .on_hover_text(*tooltip);
            if response.clicked() {
                clicked = Some(*tab);
            }
        }
    });
    clicked
}

pub(super) fn motion_templates_panel(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    ui.label(
        egui::RichText::new("TEMPLATES · MOTION, TITRES & QUIZ")
            .small()
            .strong()
            .color(ACCENT()),
    );
    ui.label(
        egui::RichText::new(
            "Scènes, titres et quiz repliables sur une piste, plus des briques superposables.",
        )
        .small()
        .color(TEXT_MUTED()),
    );
    ui.add_space(8.0);

    let tabs = [
        (
            EditingStudioTemplateCatalogTab::Scenes,
            "Montages et scènes",
            "Gabarits complets (motion, titres, quiz) à glisser sur la timeline",
        ),
        (
            EditingStudioTemplateCatalogTab::Components,
            "Briques",
            "Un seul composant (motion ou quiz), en overlay transparent",
        ),
        (
            EditingStudioTemplateCatalogTab::WebStyles,
            "Styles web",
            "Gabarits personnalisés et extracteur de style",
        ),
    ];
    if let Some(tab) = segment_tabs(
        ui,
        "studio-template-catalog-tabs",
        &tabs,
        editor_ui.template_catalog_tab,
    ) {
        editor_ui.template_catalog_tab = tab;
    }
    ui.add_space(8.0);

    match editor_ui.template_catalog_tab {
        EditingStudioTemplateCatalogTab::Scenes => {
            scenes_tab(ui, ctx, workspace, editor_ui);
        }
        EditingStudioTemplateCatalogTab::Components => {
            components_tab(ui, ctx, workspace, editor_ui);
        }
        EditingStudioTemplateCatalogTab::WebStyles => {
            web_styles_tab(ui, ctx, workspace, editor_ui);
        }
    }
}

fn scenes_tab(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    let can_edit = workspace.composition.active.is_some() && !workspace.composition.read_only();
    search_field(
        ui,
        &mut editor_ui.template_search_query,
        "Rechercher un gabarit (motion, titre, quiz…)",
    );
    ui.add_space(6.0);

    let query = editor_ui.template_search_query.trim();
    let mut all_matching = scene_templates()
        .into_iter()
        .filter(|manifest| matches_query(query, manifest))
        .collect::<Vec<_>>();
    if !query.is_empty() {
        let visible_ids = all_matching
            .iter()
            .map(|manifest| manifest.id.clone())
            .collect::<HashSet<_>>();
        all_matching.extend(brick_templates().into_iter().filter(|manifest| {
            !visible_ids.contains(&manifest.id) && matches_query(query, manifest)
        }));
    }

    let selected_category =
        category_filter_bar(ui, "studio-template-scenes-category-filter", &all_matching);
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let overlay_label = if editor_ui.template_overlay_transparent {
            "Overlay transparent"
        } else {
            "Avec décor complet"
        };
        if ui
            .selectable_label(editor_ui.template_overlay_transparent, overlay_label)
            .on_hover_text(
                "Active ou désactive la piste de fond du gabarit pour le superposer sur un rush.",
            )
            .clicked()
        {
            editor_ui.template_overlay_transparent = !editor_ui.template_overlay_transparent;
        }
    });
    ui.add_space(6.0);

    let mut templates = all_matching
        .iter()
        .filter(|manifest| selected_category.matches(&manifest.category))
        .cloned()
        .collect::<Vec<_>>();
    if templates.is_empty() && !query.is_empty() && !all_matching.is_empty() {
        templates = all_matching;
    }

    if templates.is_empty() {
        ui.label(
            egui::RichText::new("Aucun gabarit ne correspond à ce filtre.")
                .small()
                .color(TEXT_MUTED()),
        );
        return;
    }

    let mut insert: Option<(String, bool)> = None;
    egui::ScrollArea::vertical()
        .id_salt("studio-motion-template-scenes")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let available_w = ui.available_width();
            const GAP: f32 = 8.0;
            const TARGET_SIZE: f32 = 96.0;
            let cols = (((available_w + GAP) / (TARGET_SIZE + GAP)).floor() as usize).clamp(2, 4);
            let card_w = ((available_w - (cols - 1) as f32 * GAP) / cols as f32).floor();
            for chunk in templates.chunks(cols) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = GAP;
                    for manifest in chunk {
                        let transparent = editor_ui.template_overlay_transparent;
                        scene_card(
                            ui,
                            ctx,
                            manifest,
                            card_w,
                            can_edit,
                            transparent,
                            &mut insert,
                        );
                    }
                });
                ui.add_space(GAP);
            }
        });

    if let Some((template_id, transparent)) = insert {
        insert_scene_at_playhead(workspace, &template_id, transparent);
    }
}

fn scene_card(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    manifest: &TemplateManifest,
    width: f32,
    can_edit: bool,
    transparent: bool,
    insert: &mut Option<(String, bool)>,
) {
    let brick_count = manifest
        .timeline_recipe
        .tracks
        .iter()
        .filter(|track| !is_backdrop_track_name(&track.name))
        .count();
    let formats = manifest.supported_aspect_ratios.join(" · ");
    let inner_w = (width - 12.0).max(64.0);
    let thumb_h = (inner_w * 0.65).max(46.0);

    egui::Frame::new()
        .fill(PANEL_RAISED())
        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(egui::Margin::same(6))
        .show(ui, |ui| {
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(inner_w);
                let thumb_rect = {
                    let (rect, _) = ui.allocate_exact_size(
                        egui::vec2(inner_w, thumb_h),
                        egui::Sense::hover(),
                    );
                    rect
                };
                let card_response = ui.interact(
                    thumb_rect,
                    egui::Id::new(("studio-motion-card", manifest.id.as_str())),
                    egui::Sense::click_and_drag(),
                );
                if card_response.drag_started() && can_edit {
                    egui::DragAndDrop::set_payload(
                        ctx,
                        MotionTemplateDragPayload {
                            template_id: manifest.id.clone(),
                            duration_seconds: manifest.duration_seconds_default,
                            component_track: None,
                            transparent_background: transparent,
                        },
                    );
                }
                if card_response.clicked() && can_edit {
                    *insert = Some((manifest.id.clone(), transparent));
                }
                let is_active = card_response.hovered() || card_response.dragged();
                let painter = ui.painter();
                paint_scene_thumbnail(&ui.painter_at(thumb_rect), thumb_rect, manifest);
                painter.rect_stroke(
                    thumb_rect,
                    egui::CornerRadius::same(4),
                    egui::Stroke::new(
                        if is_active { 1.5 } else { 1.0 },
                        if is_active { ACCENT() } else { SEPARATOR() },
                    ),
                    egui::StrokeKind::Inside,
                );

                let font = egui::FontId::proportional(8.5);
                let duration_label = template_duration_label(manifest);
                let formats_badge = format!("{} · {} s", formats, duration_label);
                let badge_fits = painter
                    .layout_no_wrap(formats_badge.clone(), font.clone(), TEXT_MUTED())
                    .size()
                    .x
                    <= thumb_rect.width() - 14.0;
                let badge_text = if badge_fits {
                    formats_badge
                } else {
                    format!("{} s", duration_label)
                };
                let badge_width = painter
                    .layout_no_wrap(badge_text.clone(), font.clone(), TEXT_MUTED())
                    .size()
                    .x
                    + 8.0;
                let badge_rect = egui::Rect::from_min_size(
                    thumb_rect.left_top() + egui::vec2(4.0, 4.0),
                    egui::vec2(badge_width, 14.0),
                );
                painter.rect_filled(
                    badge_rect,
                    egui::CornerRadius::same(3),
                    egui::Color32::from_black_alpha(160),
                );
                painter.text(
                    badge_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    badge_text,
                    font,
                    if manifest.category == "quiz" {
                        ACCENT()
                    } else {
                        TEXT_MUTED()
                    },
                );

                let icon_center = egui::pos2(thumb_rect.right() - 12.0, thumb_rect.bottom() - 12.0);
                painter.circle_filled(icon_center, 9.0, egui::Color32::from_black_alpha(175));
                painter.circle_stroke(
                    icon_center,
                    9.0,
                    egui::Stroke::new(1.0, egui::Color32::from_white_alpha(50)),
                );
                let icon_color = if !can_edit {
                    TEXT_DISABLED()
                } else if is_active {
                    ACCENT()
                } else {
                    TEXT()
                };
                painter.line_segment(
                    [
                        icon_center - egui::vec2(4.0, 0.0),
                        icon_center + egui::vec2(4.0, 0.0),
                    ],
                    egui::Stroke::new(1.5, icon_color),
                );
                painter.line_segment(
                    [
                        icon_center - egui::vec2(0.0, 4.0),
                        icon_center + egui::vec2(0.0, 4.0),
                    ],
                    egui::Stroke::new(1.5, icon_color),
                );

                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(&manifest.name)
                            .small()
                            .strong()
                            .color(if is_active { ACCENT() } else { TEXT() }),
                    )
                    .truncate(),
                );

                card_response
                    .on_hover_cursor(if can_edit {
                        egui::CursorIcon::Grab
                    } else {
                        egui::CursorIcon::NotAllowed
                    })
                    .on_hover_ui(|ui| {
                        ui.label(egui::RichText::new(&manifest.name).strong().color(TEXT()));
                        ui.label(
                            egui::RichText::new(&manifest.description)
                                .size(TEXT_SMALL)
                                .color(TEXT_MUTED()),
                        );
                        ui.label(
                            egui::RichText::new(format!(
                                "{} s · {} briques · {} · Clique pour insérer à la tête de lecture, glisse sur la timeline pour poser à l’instant voulu",
                                template_duration_label(manifest), brick_count, formats
                            ))
                            .size(TEXT_TINY)
                            .color(ACCENT()),
                        );
                    });
            });
        });
}

fn insert_scene_at_playhead(workspace: &mut StudioWorkspace, template_id: &str, transparent: bool) {
    let playhead_us = workspace.composition.playhead_us;
    if !workspace.composition.drop_motion_template_on_timeline(
        template_id,
        None,
        playhead_us,
        &Map::new(),
    ) {
        return;
    }
    if transparent {
        hide_backdrop_of_posed_scene(workspace, template_id);
    }
}

/// Masque le fond opaque de la scène qui vient d’être posée, pour la lire en superposition.
pub(super) fn hide_backdrop_of_posed_scene(workspace: &mut StudioWorkspace, template_id: &str) {
    let Some(master_clip_id) = workspace.composition.selected_clip_id.clone() else {
        return;
    };
    let instance_id = workspace
        .composition
        .active
        .as_ref()
        .and_then(|composition| {
            composition
                .template_instances
                .iter()
                .find(|instance| {
                    instance.template_id == template_id && instance.master_clip_id == master_clip_id
                })
                .map(|instance| instance.instance_id.clone())
        });
    if let Some(instance_id) = instance_id {
        let backdrop_track = workspace
            .composition
            .active
            .as_ref()
            .and_then(|composition| {
                composition
                    .template_instances
                    .iter()
                    .find(|instance| instance.instance_id == instance_id)
            })
            .and_then(find_backdrop_track_entry)
            .map(|(name, _)| name.to_owned());
        if let Some(track_name) = backdrop_track {
            workspace
                .composition
                .set_template_component_track_visibility(&instance_id, &track_name, false);
        }
    }
}

fn components_tab(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    let can_edit = workspace.composition.active.is_some() && !workspace.composition.read_only();
    ui.label(
        egui::RichText::new(
            "Une brique = une piste sémantique du gabarit, posée seule et sans fond.",
        )
        .small()
        .color(TEXT_MUTED()),
    );
    search_field(
        ui,
        &mut editor_ui.template_search_query,
        "Rechercher une brique (motion, titre, quiz…)",
    );
    ui.add_space(6.0);

    let all_brick_manifests = brick_templates();
    let selected_category = category_filter_bar(
        ui,
        "studio-template-bricks-category-filter",
        &all_brick_manifests,
    );
    ui.add_space(6.0);

    let bricks = all_brick_manifests
        .into_iter()
        .filter(|manifest| selected_category.matches(&manifest.category))
        .flat_map(|manifest| {
            manifest
                .timeline_recipe
                .tracks
                .iter()
                .filter(|track| !is_backdrop_track_name(&track.name))
                .map(|track| (manifest.clone(), track.name.clone()))
                .collect::<Vec<_>>()
        })
        .filter(|(manifest, track_name)| {
            matches_query(&editor_ui.template_search_query, manifest)
                || brick_label(&manifest.id, track_name)
                    .to_lowercase()
                    .contains(
                        editor_ui
                            .template_search_query
                            .trim()
                            .to_lowercase()
                            .as_str(),
                    )
        })
        .collect::<Vec<_>>();

    let mut overlay: Option<(String, String)> = None;
    egui::ScrollArea::vertical()
        .id_salt("studio-motion-template-bricks")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (manifest, track_name) in bricks {
                let clip_count = manifest
                    .timeline_recipe
                    .clips
                    .iter()
                    .filter(|clip| clip.track == track_name)
                    .count();
                let row_id = format!("{}::{}", manifest.id, track_name);
                egui::Frame::new()
                    .fill(PANEL_RAISED())
                    .stroke(egui::Stroke::new(1.0, SEPARATOR()))
                    .corner_radius(egui::CornerRadius::same(6))
                    .inner_margin(egui::Margin::same(6))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            let (rect, _) = ui.allocate_exact_size(
                                egui::vec2(52.0, 30.0),
                                egui::Sense::hover(),
                            );
                            paint_brick_thumbnail(ui.painter(), rect, &manifest, &track_name);
                            let drag_response = ui
                                .interact(
                                    rect,
                                    egui::Id::new(("studio-motion-brick", row_id.as_str())),
                                    egui::Sense::click_and_drag(),
                                )
                                .on_hover_cursor(if can_edit {
                                    egui::CursorIcon::Grab
                                } else {
                                    egui::CursorIcon::NotAllowed
                                })
                                .on_hover_text(if can_edit {
                                    "Glisse sur la piste de ton choix : la brique arrive sans fond."
                                } else {
                                    "Le montage est en lecture seule."
                                });
                            if drag_response.drag_started() && can_edit {
                                egui::DragAndDrop::set_payload(
                                    ctx,
                                    MotionTemplateDragPayload {
                                        template_id: manifest.id.clone(),
                                        duration_seconds: manifest.duration_seconds_default,
                                        component_track: Some(track_name.clone()),
                                        transparent_background: true,
                                    },
                                );
                            }
                            const BRICK_BUTTON_RESERVE: f32 = 84.0;
                            let label_width =
                                (ui.available_width() - BRICK_BUTTON_RESERVE).max(40.0);
                            ui.allocate_ui(egui::vec2(label_width, 30.0), |ui| {
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 1.0;
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(brick_label(
                                                &manifest.id,
                                                &track_name,
                                            ))
                                            .small()
                                            .strong()
                                            .color(if drag_response.hovered() {
                                                ACCENT()
                                            } else {
                                                TEXT()
                                            }),
                                        )
                                        .truncate(),
                                    );
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(format!(
                                                "{} · {} calque{}",
                                                manifest.name,
                                                clip_count,
                                                if clip_count > 1 { "s" } else { "" }
                                            ))
                                            .size(TEXT_TINY)
                                            .color(TEXT_MUTED()),
                                        )
                                        .truncate(),
                                    );
                                });
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let response = ui
                                    .add(
                                        egui::Button::new(
                                            egui::RichText::new("+ Superposer")
                                                .size(TEXT_TINY)
                                                .color(if can_edit { ACCENT() } else { TEXT_DISABLED() }),
                                        )
                                        .frame(false),
                                    )
                                    .on_hover_text(
                                        "Pose cette brique seule, sans fond, à la tête de lecture",
                                    );
                                if response.clicked() && can_edit {
                                    overlay = Some((manifest.id.clone(), track_name.clone()));
                                }
                            });
                        });
                    });
                ui.add_space(4.0);
            }
        });

    if let Some((template_id, track_name)) = overlay {
        let target_track_id = workspace
            .composition
            .selected_track_id
            .clone()
            .filter(|track_id| {
                workspace
                    .composition
                    .active
                    .as_ref()
                    .is_some_and(|composition| composition.track_accepts_motion_brick(track_id))
            });
        let playhead_us = workspace.composition.playhead_us;
        workspace.composition.extract_motion_template_component(
            &template_id,
            &track_name,
            target_track_id.as_deref(),
            playhead_us,
            &Map::new(),
        );
    }
}

fn web_styles_tab(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    let selected_ids = {
        let mut ids = workspace.composition.selected_clip_ids.clone();
        if let Some(clip_id) = workspace.composition.selected_clip_id.clone() {
            ids.insert(clip_id);
        }
        ids
    };
    let has_composition = workspace.composition.active.is_some();
    let selected_text_count = workspace
        .composition
        .active
        .as_ref()
        .map(|composition| {
            composition
                .text_clips
                .iter()
                .filter(|clip| selected_ids.contains(&clip.clip_id))
                .count()
        })
        .unwrap_or(0);
    let media_selected = selected_ids.len() > selected_text_count;
    let save_hint = if !has_composition {
        "Ouvre un montage avant d’enregistrer un gabarit."
    } else if media_selected {
        "Un gabarit ne contient que des calques texte : retire les médias de la sélection."
    } else if selected_text_count < 2 {
        "Sélectionne au moins deux calques texte puis nomme le gabarit."
    } else {
        "Crée un gabarit motion réutilisable avec son fond et ses couleurs."
    };
    egui::Frame::new()
        .fill(PANEL_RAISED())
        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                egui::RichText::new("ENREGISTRER LA SÉLECTION")
                    .small()
                    .strong()
                    .color(ACCENT()),
            );
            ui.label(
                egui::RichText::new(format!(
                    "{} calque{} texte sélectionné{}. Le gabarit est écrit dans tes templates personnels.",
                    selected_text_count,
                    if selected_text_count > 1 { "s" } else { "" },
                    if selected_text_count > 1 { "s" } else { "" }
                ))
                .small()
                .color(TEXT_MUTED()),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut editor_ui.template_custom_name_draft)
                        .hint_text("Nom du gabarit")
                        .desired_width((ui.available_width() - 8.0).max(40.0)),
                );
            });
            let can_save = has_composition
                && !media_selected
                && selected_text_count >= 2
                && !editor_ui.template_custom_name_draft.trim().is_empty()
                && !workspace.composition.read_only();
            let response = ui
                .add_enabled(can_save, egui::Button::new("Enregistrer comme template"))
                .on_hover_text(save_hint);
            if response.clicked() {
                let name = editor_ui.template_custom_name_draft.trim().to_owned();
                if workspace
                    .composition
                    .save_selection_as_motion_template(&name, &name)
                {
                    invalidate_scene_templates();
                    editor_ui.template_custom_name_draft.clear();
                }
            }
        });
    ui.add_space(10.0);

    egui::Frame::new()
        .fill(PANEL_RAISED())
        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                egui::RichText::new("EXTRACTEUR DE STYLE WEB")
                    .small()
                    .strong()
                    .color(ACCENT()),
            );
            ui.label(
                egui::RichText::new(
                    "Analyse une vidéo de référence (30 s max) et produit un blueprint JSON réutilisable.",
                )
                .small()
                .color(TEXT_MUTED()),
            );
            ui.add_space(6.0);
            ui.add(
                egui::TextEdit::singleline(&mut editor_ui.template_web_url_input)
                    .hint_text("URL ou chemin .mp4")
                    .desired_width(ui.available_width()),
            );
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let url = editor_ui.template_web_url_input.trim().to_owned();
                let response = ui
                    .add_enabled(!url.is_empty(), egui::Button::new("Copier commande extracteur"))
                    .on_hover_text(if url.is_empty() {
                        "Colle d’abord l’adresse de la vidéo de référence."
                    } else {
                        "Copie la commande node tools/motion-style-extractor.mjs à confier à l’agent."
                    });
                if response.clicked() {
                    ctx.copy_text(format!(
                        "node tools/motion-style-extractor.mjs \"{url}\""
                    ));
                }
            });
        });
    ui.add_space(10.0);

    let Some(instance) = selected_motion_instance(workspace) else {
        return;
    };
    if ui
        .button("Copier requête CLI template apply")
        .on_hover_text("Copie la requête JSON du gabarit sélectionné pour l’agent CLI.")
        .clicked()
    {
        let request = json!({
            "schema_version": 1,
            "project_id": workspace.project_id,
            "composition_id": workspace.composition.active.as_ref().map(|composition| composition.composition_id.clone()).unwrap_or_default(),
            "expected_revision": workspace.composition.active.as_ref().map(|composition| composition.revision).unwrap_or_default(),
            "template_id": instance.template_id,
            "start_us": instance.start_us,
            "parameters": instance.parameters,
        });
        ctx.copy_text(serde_json::to_string_pretty(&request).unwrap_or_default());
    }
}

fn search_field(ui: &mut egui::Ui, query: &mut String, hint: &str) {
    ui.add(
        egui::TextEdit::singleline(query)
            .hint_text(hint)
            .desired_width(ui.available_width()),
    );
}

fn paint_scene_thumbnail(painter: &egui::Painter, rect: egui::Rect, manifest: &TemplateManifest) {
    let background = manifest_color(manifest, "backgroundColor", PANEL());
    let accent = manifest_color(manifest, "accentColor", ACCENT());
    let secondary = manifest_color(manifest, "secondaryColor", accent);
    painter.rect_filled(rect, egui::CornerRadius::same(4), background);
    match manifest.id.as_str() {
        "quiz-scanner-dynamic" => {
            let card = rect.shrink2(egui::vec2(rect.width() * 0.14, rect.height() * 0.12));
            painter.rect_filled(card, egui::CornerRadius::same(4), PANEL_HEADER());
            painter.rect_stroke(
                card,
                egui::CornerRadius::same(4),
                egui::Stroke::new(1.1, accent),
                egui::StrokeKind::Inside,
            );
            for row in 0..3 {
                let y = card.top() + card.height() * (0.28 + row as f32 * 0.2);
                painter.rect_filled(
                    egui::Rect::from_min_max(
                        egui::pos2(card.left() + 5.0, y),
                        egui::pos2(card.right() - 5.0, y + card.height() * 0.12),
                    ),
                    egui::CornerRadius::same(2),
                    egui::Color32::from_rgb(20, 38, 58),
                );
            }
            painter.line_segment(
                [
                    egui::pos2(card.left() + 5.0, card.bottom() - 4.0),
                    egui::pos2(card.left() + card.width() * 0.62, card.bottom() - 4.0),
                ],
                egui::Stroke::new(2.0, secondary),
            );
        }
        "quiz-mosaic-pop" => {
            let inner = rect.shrink(5.0);
            let tile_w = (inner.width() * 0.44).max(6.0);
            let tile_h = (inner.height() * 0.42).max(6.0);
            let colors = [accent, secondary, alpha(secondary, 170), alpha(accent, 170)];
            for (idx, color) in colors.into_iter().enumerate() {
                let col = (idx % 2) as f32;
                let row = (idx / 2) as f32;
                let origin = egui::pos2(
                    inner.left() + col * (tile_w * 0.5 + 2.0),
                    inner.top() + row * (tile_h + 2.0),
                );
                let tile = egui::Rect::from_min_size(
                    origin,
                    egui::vec2((tile_w * 0.5 - 1.0).max(2.0), (tile_h - 1.0).max(2.0)),
                );
                painter.rect_filled(tile, egui::CornerRadius::same(2), color);
            }
            let right_x = inner.left() + tile_w + 6.0;
            let bar_w = (inner.right() - right_x).max(4.0);
            for row in 0..3 {
                let y = inner.top() + 3.0 + row as f32 * (inner.height() * 0.30);
                let bar = egui::Rect::from_min_size(
                    egui::pos2(right_x, y),
                    egui::vec2(bar_w, (inner.height() * 0.18).max(3.0)),
                );
                painter.rect_filled(bar, egui::CornerRadius::same(2), PANEL_HEADER());
                painter.rect_stroke(
                    bar,
                    egui::CornerRadius::same(2),
                    egui::Stroke::new(1.0, if row == 1 { secondary } else { accent }),
                    egui::StrokeKind::Inside,
                );
            }
        }
        "quiz-scoreboard-express" => {
            let inner = rect.shrink(5.0);
            let header_h = (inner.height() * 0.24).max(6.0);
            let header = egui::Rect::from_min_size(
                inner.left_top(),
                egui::vec2(inner.width() * 0.64, header_h),
            );
            painter.rect_filled(header, egui::CornerRadius::same(2), PANEL_HEADER());
            painter.rect_stroke(
                header,
                egui::CornerRadius::same(2),
                egui::Stroke::new(1.0, secondary),
                egui::StrokeKind::Inside,
            );
            let pts_badge = egui::Rect::from_min_max(
                egui::pos2(header.right() + 3.0, inner.top()),
                egui::pos2(inner.right(), inner.top() + header_h),
            );
            painter.rect_filled(pts_badge, egui::CornerRadius::same(2), accent);
            for row in 0..3 {
                let y = inner.top()
                    + header_h
                    + 4.0
                    + row as f32 * ((inner.height() - header_h - 4.0) / 3.0);
                let bar = egui::Rect::from_min_size(
                    egui::pos2(inner.left(), y),
                    egui::vec2(inner.width(), ((inner.height() - header_h) * 0.22).max(3.0)),
                );
                painter.rect_filled(bar, egui::CornerRadius::same(2), PANEL_HEADER());
                painter.rect_filled(
                    egui::Rect::from_min_size(bar.left_top(), egui::vec2(3.0, bar.height())),
                    egui::CornerRadius::same(1),
                    if row == 0 { accent } else { secondary },
                );
            }
        }
        "tech-terminal-punch" => {
            painter.rect_filled(
                egui::Rect::from_min_max(
                    rect.left_top() + egui::vec2(rect.width() * 0.08, rect.height() * 0.12),
                    rect.left_top() + egui::vec2(rect.width() * 0.52, rect.height() * 0.34),
                ),
                egui::CornerRadius::same(2),
                accent,
            );
            let terminal = egui::Rect::from_min_max(
                rect.left_top() + egui::vec2(rect.width() * 0.08, rect.height() * 0.42),
                rect.right_bottom() - egui::vec2(rect.width() * 0.3, rect.height() * 0.16),
            );
            painter.rect_filled(terminal, egui::CornerRadius::same(2), PANEL_HEADER());
            for line in 0..3 {
                painter.line_segment(
                    [
                        egui::pos2(
                            terminal.left() + 4.0,
                            terminal.top() + 6.0 + line as f32 * 7.0,
                        ),
                        egui::pos2(
                            terminal.left() + 4.0 + terminal.width() * (0.7 - line as f32 * 0.18),
                            terminal.top() + 6.0 + line as f32 * 7.0,
                        ),
                    ],
                    egui::Stroke::new(1.4, accent),
                );
            }
            painter.circle_stroke(
                rect.center() + egui::vec2(rect.width() * 0.3, 0.0),
                rect.height() * 0.16,
                egui::Stroke::new(1.6, secondary),
            );
        }
        "agent-tree-minimal" => {
            let root = rect.center() + egui::vec2(0.0, -rect.height() * 0.24);
            painter.circle_filled(root, rect.height() * 0.09, accent);
            for step in 0..6 {
                let t = step as f32 / 5.0;
                let leaf = egui::pos2(
                    rect.left() + rect.width() * (0.14 + t * 0.72),
                    rect.bottom() - rect.height() * 0.2,
                );
                painter.line_segment([root, leaf], egui::Stroke::new(1.0, alpha(secondary, 190)));
                painter.circle_filled(leaf, rect.height() * 0.06, secondary);
            }
        }
        "product-tilt-sphere" => {
            let card = egui::Rect::from_min_size(
                rect.left_top() + egui::vec2(rect.width() * 0.12, rect.height() * 0.2),
                egui::vec2(rect.width() * 0.42, rect.height() * 0.6),
            );
            let tilted = vec![
                card.center() + egui::vec2(-card.width() * 0.5, -card.height() * 0.5 + 6.0),
                card.center() + egui::vec2(card.width() * 0.5, -card.height() * 0.5),
                card.center() + egui::vec2(card.width() * 0.5, card.height() * 0.5 - 6.0),
                card.center() + egui::vec2(-card.width() * 0.5, card.height() * 0.5),
            ];
            painter.add(egui::Shape::convex_polygon(
                tilted,
                PANEL_HEADER(),
                egui::Stroke::new(1.2, accent),
            ));
            let center = rect.left_top() + egui::vec2(rect.width() * 0.74, rect.height() * 0.52);
            for row in 0..4 {
                for column in 0..3 {
                    let offset = egui::vec2((column as f32 - 1.0) * 7.0, (row as f32 - 1.5) * 7.0);
                    painter.circle_filled(
                        center + offset,
                        2.4,
                        if (row + column) % 2 == 0 {
                            accent
                        } else {
                            secondary
                        },
                    );
                }
            }
        }
        "neural-metric-explainer" => {
            let mut nodes = Vec::new();
            for index in 0..7 {
                let angle = index as f32 * std::f32::consts::TAU / 7.0;
                nodes.push(
                    rect.center()
                        + egui::vec2(
                            angle.cos() * rect.width() * 0.24,
                            angle.sin() * rect.height() * 0.26,
                        ),
                );
            }
            for (index, node) in nodes.iter().enumerate() {
                let next = nodes[(index + 1) % nodes.len()];
                painter.line_segment([*node, next], egui::Stroke::new(0.9, alpha(accent, 150)));
                painter.line_segment(
                    [*node, rect.center()],
                    egui::Stroke::new(0.7, alpha(secondary, 90)),
                );
                painter.circle_filled(*node, 2.6, accent);
            }
            painter.rect_filled(
                egui::Rect::from_min_size(
                    rect.right_bottom() - egui::vec2(rect.width() * 0.34, rect.height() * 0.34),
                    egui::vec2(rect.width() * 0.28, rect.height() * 0.24),
                ),
                egui::CornerRadius::same(2),
                alpha(secondary, 120),
            );
        }
        "epic-chronology-glow" => {
            painter.circle_filled(
                egui::pos2(rect.center().x, rect.bottom() + rect.height() * 0.2),
                rect.height() * 0.55,
                alpha(accent, 120),
            );
            for step in 0..5 {
                let x = rect.left() + rect.width() * (0.12 + step as f32 * 0.19);
                let y = rect.bottom() - rect.height() * (0.3 + (step as f32 * 0.08).sin() * 0.3);
                painter.circle_filled(egui::pos2(x, y), 2.2, secondary);
                painter.line_segment(
                    [egui::pos2(x, y), egui::pos2(x, rect.bottom() - 4.0)],
                    egui::Stroke::new(0.8, alpha(secondary, 120)),
                );
            }
            painter.line_segment(
                [
                    egui::pos2(rect.left() + 4.0, rect.bottom() - 4.0),
                    egui::pos2(rect.right() - 4.0, rect.bottom() - 4.0),
                ],
                egui::Stroke::new(1.3, accent),
            );
        }
        "motion-scenes-collection" => {
            const TILES: [(&str, egui::Color32); 6] = [
                ("1", egui::Color32::from_rgb(0xD9, 0x6B, 0x52)),
                ("2", egui::Color32::from_rgb(0xE5, 0x8E, 0x3C)),
                ("3", egui::Color32::from_rgb(0xF2, 0xB7, 0x28)),
                ("4", egui::Color32::from_rgb(0xC6, 0xFF, 0x33)),
                ("5", egui::Color32::from_rgb(0xF8, 0xC8, 0x4E)),
                ("6", egui::Color32::from_rgb(0x9B, 0x72, 0xFF)),
            ];
            let inner = rect.shrink(4.0);
            let gap = 3.0;
            let tile_width = ((inner.width() - gap * 2.0) / 3.0).max(1.0);
            let tile_height = ((inner.height() - gap) / 2.0).max(1.0);
            for (index, (number, color)) in TILES.iter().enumerate() {
                let column = index % 3;
                let row = index / 3;
                let origin = egui::pos2(
                    inner.left() + column as f32 * (tile_width + gap),
                    inner.top() + row as f32 * (tile_height + gap),
                );
                let tile = egui::Rect::from_min_size(origin, egui::vec2(tile_width, tile_height));
                painter.rect_filled(
                    tile,
                    egui::CornerRadius::same(2),
                    egui::Color32::from_rgb(0x14, 0x17, 0x1F),
                );
                painter.rect_filled(
                    egui::Rect::from_min_size(origin, egui::vec2(tile_width, 2.0)),
                    egui::CornerRadius::same(1),
                    *color,
                );
                painter.text(
                    tile.center(),
                    egui::Align2::CENTER_CENTER,
                    *number,
                    egui::FontId::proportional(9.0),
                    *color,
                );
            }
        }
        _ => {
            let bars = manifest.timeline_recipe.tracks.len().max(1);
            for (index, track) in manifest.timeline_recipe.tracks.iter().enumerate() {
                let top = rect.top() + 3.0 + index as f32 * ((rect.height() - 6.0) / bars as f32);
                let height = ((rect.height() - 6.0) / bars as f32 * 0.62).max(1.5);
                let color = if is_backdrop_track_name(&track.name) {
                    alpha(accent, 60)
                } else {
                    accent
                };
                painter.rect_filled(
                    egui::Rect::from_min_max(
                        egui::pos2(rect.left() + 4.0, top),
                        egui::pos2(rect.right() - 4.0, top + height),
                    ),
                    egui::CornerRadius::same(1),
                    color,
                );
            }
        }
    }
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(4),
        egui::Stroke::new(1.0, SEPARATOR()),
        egui::StrokeKind::Inside,
    );
}

fn paint_brick_thumbnail(
    painter: &egui::Painter,
    rect: egui::Rect,
    manifest: &TemplateManifest,
    track_name: &str,
) {
    let accent = manifest_color(manifest, "accentColor", ACCENT());
    painter.rect_filled(rect, egui::CornerRadius::same(3), PANEL());
    let clips = manifest
        .timeline_recipe
        .clips
        .iter()
        .filter(|clip| clip.track == track_name)
        .collect::<Vec<_>>();
    let span = manifest.default_duration_us().max(1);
    for clip in &clips {
        let left = rect.left() + rect.width() * (clip.offset_us.max(0) as f32 / span as f32);
        let right = (rect.left()
            + rect.width() * ((clip.offset_us + clip.duration_us).max(0) as f32 / span as f32))
            .min(rect.right());
        let top = rect.top() + 3.0 + (rect.height() - 6.0) * 0.5 - 3.0;
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(left, top),
                egui::pos2(right.max(left + 2.0), top + 6.0),
            ),
            egui::CornerRadius::same(2),
            accent,
        );
    }
    if clips.is_empty() {
        painter.line_segment(
            [
                egui::pos2(rect.left() + 4.0, rect.center().y),
                egui::pos2(rect.right() - 4.0, rect.center().y),
            ],
            egui::Stroke::new(1.4, accent),
        );
    }
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(3),
        egui::Stroke::new(1.0, SEPARATOR()),
        egui::StrokeKind::Inside,
    );
}

/// Instance de gabarit du clip sélectionné (motion, titre ou quiz).
pub(super) fn selected_motion_instance(
    workspace: &StudioWorkspace,
) -> Option<TemplateInstanceMetadata> {
    let selected = workspace.composition.selected_clip_id.as_deref()?;
    workspace
        .composition
        .active
        .as_ref()?
        .template_instances
        .iter()
        .find(|instance| {
            instance
                .member_clip_ids
                .iter()
                .any(|member| member == selected)
        })
        .cloned()
}

pub(super) fn motion_template_inspector(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) -> bool {
    let Some(instance) = selected_motion_instance(workspace) else {
        return false;
    };
    let manifest = find_any_manifest(&instance.template_id).ok();
    let read_only = workspace.composition.read_only();
    let kind_prefix = if instance.category == "quiz" {
        "GABARIT QUIZ"
    } else if instance.category == "title" {
        "GABARIT TITRE"
    } else {
        "GABARIT MOTION"
    };

    ui.label(
        egui::RichText::new(format!(
            "{kind_prefix} · {}",
            manifest
                .as_ref()
                .map(|manifest| manifest.name.clone())
                .unwrap_or_else(|| instance.template_id.clone())
                .to_uppercase()
        ))
        .small()
        .strong()
        .color(ACCENT()),
    );
    let component_total = instance.track_ids.len();
    let hidden_tracks = workspace
        .composition
        .active
        .as_ref()
        .map(|composition| composition.folded_template_hidden_track_ids())
        .unwrap_or_default();
    ui.label(
        egui::RichText::new(format!(
            "{} s · {} calques natifs · {}",
            instance.duration_us / 1_000_000,
            instance.member_clip_ids.len(),
            if instance.is_collapsed {
                format!("replié ({component_total} pistes masquées)")
            } else {
                "déplié".to_owned()
            }
        ))
        .small()
        .color(TEXT_MUTED()),
    );
    ui.add_space(8.0);

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let fold_label = if instance.is_collapsed {
            format!("Déplier les {component_total} pistes")
        } else {
            "Replier en piste maître".to_owned()
        };
        let fold_response = ui
            .button(egui::RichText::new(fold_label).small())
            .on_hover_text(
                "Le gabarit garde ses calques natifs : seules les lignes de la timeline changent.",
            );
        if fold_response.clicked() {
            workspace
                .composition
                .set_template_instance_collapsed(&instance.instance_id, !instance.is_collapsed);
        }
        let backdrop_track = find_backdrop_track_entry(&instance);
        if let Some((track_name, track_id)) = backdrop_track {
            let backdrop_visible = workspace
                .composition
                .active
                .as_ref()
                .and_then(|composition| {
                    composition
                        .tracks
                        .iter()
                        .find(|track| track.track_id == track_id)
                        .map(|track| track.visible)
                })
                .unwrap_or(false);
            let overlay_response = ui
                .button(
                    egui::RichText::new(if backdrop_visible {
                        "Fond visible"
                    } else {
                        "Fond transparent"
                    })
                    .small(),
                )
                .on_hover_text(
                    "Masque ou ramène la piste de fond du gabarit (V_Fond, T_Fond ou G_Fond).",
                );
            if overlay_response.clicked() {
                workspace
                    .composition
                    .set_template_component_track_visibility(
                        &instance.instance_id,
                        track_name,
                        !backdrop_visible,
                    );
            }
        }
        let pending_ratio = manifest.as_ref().and_then(|manifest| {
            workspace
                .composition
                .active
                .as_ref()
                .and_then(|composition| {
                    instance_needs_aspect_ratio_relayout(composition, manifest, &instance)
                })
        });
        if let Some(target_ratio) = pending_ratio {
            let accent_fill = ACCENT();
            let relayout_response = ui
                .add_enabled(
                    !read_only,
                    egui::Button::new(
                        egui::RichText::new(format!("Adapter en {target_ratio}"))
                            .small()
                            .strong()
                            .color(contrast_text_color(accent_fill)),
                    )
                    .fill(accent_fill),
                )
                .on_hover_text(
                    "Recale instantanément ce gabarit sur le format courant du montage sans perdre tes textes ni ton fond.",
                );
            if relayout_response.clicked() {
                workspace
                    .composition
                    .relayout_template_instance_for_current_aspect_ratio(&instance.instance_id);
            }
        }
    });
    ui.add_space(6.0);

    let is_playbook = manifest
        .as_ref()
        .is_some_and(|manifest| manifest.kind.as_deref() == Some("playbook"));
    if is_playbook
        && let Some(manifest) = manifest.as_ref()
    {
        parameter_form(ui, workspace, manifest, instance.clone(), read_only);
        ui.add_space(8.0);
        if palette_row(ui, workspace, Some(manifest), &instance, read_only) {
            ui.add_space(8.0);
        }
    }

    if let Some(manifest) = manifest.as_ref() {
        if !is_playbook {
            linked_skill_and_board_block(ui, manifest);
        }
        components_block(
            ui,
            workspace,
            manifest,
            &instance,
            &hidden_tracks,
            read_only,
        );
    }

    ui.add_space(8.0);
    egui::CollapsingHeader::new(
        egui::RichText::new("STRUCTURE")
            .small()
            .strong()
            .color(TEXT_MUTED()),
    )
    .id_salt(("motion-template-structure", instance.instance_id.as_str()))
    .default_open(true)
    .show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let detach_response = ui
                .add_enabled(
                    !read_only,
                    egui::Button::new(egui::RichText::new("Décomposer").small()),
                )
                .on_hover_text(
                    "Garde tous les calques et retire le lien du gabarit : réglage libre ensuite.",
                );
            if detach_response.clicked()
                && workspace
                    .composition
                    .detach_template_instance(&instance.instance_id)
            {
                ui.data_mut(|data| {
                    data.insert_temp(egui::Id::new("studio-inspector-domain-tab"), 0usize);
                });
                editor_ui.template_inspector_show_native_layer = false;
            }
            let remove_response = ui
                .add_enabled(
                    !read_only,
                    egui::Button::new(egui::RichText::new("Supprimer le template").small()),
                )
                .on_hover_text("Retire tous les calques du gabarit et ses pistes devenues vides.");
            if remove_response.clicked() {
                workspace
                    .composition
                    .remove_template_instance(&instance.instance_id);
            }
        });
    });
    ui.add_space(8.0);

    if is_playbook {
        if let Some(manifest) = manifest.as_ref() {
            linked_skill_and_board_block(ui, manifest);
        }
    } else {
        if palette_row(ui, workspace, manifest.as_ref(), &instance, read_only) {
            ui.add_space(8.0);
        }
        if let Some(manifest) = manifest.as_ref() {
            parameter_form(ui, workspace, manifest, instance, read_only);
        }
    }

    ui.add_space(8.0);
    ui.checkbox(
        &mut editor_ui.template_inspector_show_native_layer,
        "Réglage fin du calque sélectionné",
    )
    .on_hover_text("Affiche les contrôles natifs du calque sous le gabarit, sans casser le lien.");
    let _ = ctx;
    editor_ui.template_inspector_show_native_layer
}

fn linked_skill_and_board_block(ui: &mut egui::Ui, manifest: &TemplateManifest) {
    let has_skill = manifest.skill_id.is_some();
    let has_board = manifest.board_sha256.is_some() || !manifest.board_urls.is_empty();
    if !has_skill && !has_board {
        return;
    }
    ui.add_space(6.0);
    egui::Frame::new()
        .fill(PANEL_RAISED())
        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
        .corner_radius(egui::CornerRadius::same(5))
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if let Some(skill_id) = manifest.skill_id.as_deref() {
                if manifest.kind.as_deref() == Some("playbook") {
                    egui::CollapsingHeader::new(
                        egui::RichText::new(format!("SKILL LIÉ · {skill_id}"))
                            .size(TEXT_TINY)
                            .strong()
                            .color(ACCENT()),
                    )
                    .id_salt(("motion-template-linked-skill", manifest.id.as_str()))
                    .default_open(false)
                    .show(ui, |ui| {
                        show_linked_skill_summary(ui, skill_id);
                        if has_board {
                            reference::show(ui, manifest);
                        }
                    });
                } else {
                    ui.label(
                        egui::RichText::new(format!("SKILL LIÉ · {skill_id}"))
                            .size(TEXT_TINY)
                            .strong()
                            .color(ACCENT()),
                    );
                    show_linked_skill_summary(ui, skill_id);
                    if has_board {
                        reference::show(ui, manifest);
                    }
                }
            } else if has_board {
                reference::show(ui, manifest);
            }
        });
}

fn show_linked_skill_summary(ui: &mut egui::Ui, skill_id: &str) {
    if let Ok(Some(skill)) = crate::editing_studio::template_catalog_db::load_linked_skill(skill_id)
        && !skill.summary.is_empty()
    {
        ui.label(
            egui::RichText::new(skill.summary)
                .size(TEXT_TINY)
                .color(TEXT_MUTED()),
        );
    }
}

fn components_block(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    manifest: &TemplateManifest,
    instance: &TemplateInstanceMetadata,
    hidden_tracks: &std::collections::HashSet<String>,
    read_only: bool,
) {
    let tracks = manifest
        .timeline_recipe
        .tracks
        .iter()
        .filter_map(|track| {
            instance
                .track_ids
                .get(&track.name)
                .map(|track_id| (track.name.clone(), track_id.clone()))
        })
        .collect::<Vec<_>>();
    let is_playbook = manifest.kind.as_deref() == Some("playbook");
    let heading = if is_playbook {
        format!("COMPOSANTS DÉCOMPOSABLES · {}", tracks.len())
    } else {
        "COMPOSANTS DÉCOMPOSABLES".to_owned()
    };
    egui::CollapsingHeader::new(
        egui::RichText::new(heading)
            .small()
            .strong()
            .color(TEXT_MUTED()),
    )
    .id_salt(("motion-template-components", instance.instance_id.as_str()))
    .default_open(!is_playbook)
    .show(ui, |ui| {
        let mut action: Option<(&'static str, String)> = None;
        for (track_name, track_id) in &tracks {
            let visible = workspace
                .composition
                .active
                .as_ref()
                .and_then(|composition| {
                    composition
                        .tracks
                        .iter()
                        .find(|track| &track.track_id == track_id)
                        .map(|track| track.visible)
                })
                .unwrap_or(true);
            let count = instance
                .member_clip_ids
                .iter()
                .filter(|clip_id| {
                    workspace
                        .composition
                        .active
                        .as_ref()
                        .is_some_and(|composition| {
                            clip_lives_on_track(composition, clip_id, track_id)
                        })
                })
                .count();
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    const TOGGLE_RESERVE: f32 = 56.0;
                    let title_width = (ui.available_width() - TOGGLE_RESERVE).max(72.0);
                    ui.allocate_ui(egui::vec2(title_width, 16.0), |ui| {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(format!(
                                    "{} ({count})",
                                    brick_label(&manifest.id, track_name)
                                ))
                                .small()
                                .color(if visible { TEXT() } else { TEXT_MUTED() }),
                            )
                            .truncate(),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let eye_response = ui
                            .add_enabled(
                                !read_only,
                                egui::Button::new(
                                    egui::RichText::new(if visible { "Affiché" } else { "Masqué" })
                                        .size(TEXT_TINY)
                                        .strong()
                                        .color(if visible { ACCENT() } else { TEXT_DISABLED() }),
                                )
                                .frame(false),
                            )
                            .on_hover_text(if visible {
                                "Masquer ce composant"
                            } else {
                                "Afficher ce composant"
                            });
                        if eye_response.clicked() {
                            action = Some(("visibility", track_name.clone()));
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if hidden_tracks.contains(track_id) {
                        ui.label(
                            egui::RichText::new("piste repliée")
                                .size(TEXT_TINY)
                                .color(TEXT_DISABLED()),
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let remove_response = ui
                            .add_enabled(
                                !read_only,
                                egui::Button::new(
                                    egui::RichText::new("Retirer")
                                        .size(TEXT_TINY)
                                        .color(TEXT_MUTED()),
                                )
                                .frame(false),
                            )
                            .on_hover_text("Supprime les calques de ce composant et sa piste.");
                        if remove_response.clicked() {
                            action = Some(("remove", track_name.clone()));
                        }
                        let isolate_response = ui
                            .add_enabled(
                                !read_only,
                                egui::Button::new(
                                    egui::RichText::new("Isoler")
                                        .size(TEXT_TINY)
                                        .color(TEXT_MUTED()),
                                )
                                .frame(false),
                            )
                            .on_hover_text("Masque tous les autres composants du gabarit.");
                        if isolate_response.clicked() {
                            action = Some(("isolate", track_name.clone()));
                        }
                        let target_response = ui
                            .add_enabled(
                                !read_only,
                                egui::Button::new(
                                    egui::RichText::new("Cibler")
                                        .size(TEXT_TINY)
                                        .color(TEXT_MUTED()),
                                )
                                .frame(false),
                            )
                            .on_hover_text("Sélectionne les calques de ce composant.");
                        if target_response.clicked() {
                            action = Some(("target", track_name.clone()));
                        }
                    });
                });
            });
            ui.add_space(3.0);
        }
        let action = action
            .as_ref()
            .map(|(kind, track_name)| (*kind, track_name.as_str()));
        match action {
            Some(("remove", track_name)) => {
                workspace
                    .composition
                    .remove_motion_template_component(&instance.instance_id, track_name);
            }
            Some(("isolate", track_name)) => {
                workspace
                    .composition
                    .isolate_motion_template_component(&instance.instance_id, track_name);
            }
            Some(("visibility", track_name)) => {
                let visible = tracks
                    .iter()
                    .find(|(name, _)| name == track_name)
                    .and_then(|(_, track_id)| {
                        workspace
                            .composition
                            .active
                            .as_ref()
                            .and_then(|composition| {
                                composition
                                    .tracks
                                    .iter()
                                    .find(|track| &track.track_id == track_id)
                                    .map(|track| track.visible)
                            })
                    })
                    .unwrap_or(true);
                workspace
                    .composition
                    .set_template_component_track_visibility(
                        &instance.instance_id,
                        track_name,
                        !visible,
                    );
            }
            Some(("target", track_name)) => {
                let clip_ids = instance
                    .member_clip_ids
                    .iter()
                    .filter(|clip_id| {
                        workspace
                            .composition
                            .active
                            .as_ref()
                            .is_some_and(|composition| {
                                tracks
                                    .iter()
                                    .find(|(name, _)| name == track_name)
                                    .is_some_and(|(_, track_id)| {
                                        clip_lives_on_track(composition, clip_id, track_id)
                                    })
                            })
                    })
                    .cloned()
                    .collect::<Vec<_>>();
                if let Some((first, rest)) = clip_ids.split_first() {
                    workspace.composition.select_clip(Some(first.clone()));
                    for clip_id in rest {
                        workspace.composition.toggle_clip_selection(clip_id);
                    }
                }
            }
            _ => {}
        }
    });
}

fn clip_lives_on_track(
    composition: &crate::editing_studio::Composition,
    clip_id: &str,
    track_id: &str,
) -> bool {
    composition
        .clip_timing_on_track(clip_id)
        .is_some_and(|(_, _, clip_track_id)| clip_track_id == track_id)
}

const QUIZ_PALETTES: [(&str, &str, &str, &str); 3] = [
    ("Scanner Cyan", "#0B2030", "#65E6CF", "#FFD166"),
    ("Mosaïque Éclat", "#12182D", "#F8C84E", "#EE5B4D"),
    ("Scoreboard Express", "#24152B", "#FF7B54", "#9E7BFF"),
];

const WEB_PALETTES: [(&str, &str, &str, &str); 5] = [
    ("Fable Néon", "#101216", "#C6FF33", "#EF4444"),
    ("Grafikcem Serif", "#141413", "#D96B52", "#F4F3EF"),
    ("Claude Ambre 3D", "#0D0B07", "#F2B728", "#FFF7E6"),
    ("Neural Cyber", "#05060A", "#9B72FF", "#38BDF8"),
    ("Ember Docu", "#08060C", "#E58E3C", "#E8D468"),
];

fn palette_row(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    manifest: Option<&TemplateManifest>,
    instance: &TemplateInstanceMetadata,
    read_only: bool,
) -> bool {
    let palette_sources: Vec<(&str, &str, &str, &str)> = if instance.category == "quiz" {
        QUIZ_PALETTES.into_iter().chain(WEB_PALETTES).collect()
    } else {
        WEB_PALETTES.to_vec()
    };
    let mut palettes = Vec::new();
    for (label, background, accent, secondary) in palette_sources {
        let mut parameters = instance
            .parameters
            .iter()
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect::<Map<String, Value>>();
        let mut has = false;
        for (key, hex) in [
            ("backgroundColor", background),
            ("accentColor", accent),
            ("secondaryColor", secondary),
        ] {
            let declared = manifest
                .and_then(|manifest| manifest_parameter(manifest, key))
                .is_some_and(|parameter| parameter.kind == TemplateParameterKind::ColorHex);
            if declared && parameters.contains_key(key) {
                parameters.insert(key.to_owned(), Value::String(hex.to_owned()));
                has = true;
            }
        }
        if has {
            palettes.push((label, background, accent, secondary, parameters));
        }
    }
    if palettes.is_empty() {
        return false;
    }

    ui.label(
        egui::RichText::new("PALETTES DE RÉFÉRENCE")
            .small()
            .strong()
            .color(TEXT_MUTED()),
    );
    let mut applied: Option<Map<String, Value>> = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (label, background, accent, secondary, parameters) in palettes {
            let fill = from_hex(accent, PANEL_RAISED());
            let ink = contrast_text_color(fill);
            let response = ui
                .add_enabled(
                    !read_only,
                    egui::Button::new(
                        egui::RichText::new(label)
                            .size(TEXT_TINY)
                            .strong()
                            .color(ink),
                    )
                    .fill(fill)
                    .stroke(egui::Stroke::new(1.0, alpha(egui::Color32::BLACK, 64))),
                )
                .on_hover_text(format!(
                    "Fond {background} · accent {accent} · secondaire {secondary}"
                ));
            if response.clicked() {
                applied = Some(parameters);
            }
        }
    });
    if let Some(parameters) = applied {
        workspace
            .composition
            .update_template_instance_parameters(&instance.instance_id, &parameters);
    }
    true
}

fn parameter_form(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    manifest: &TemplateManifest,
    instance: TemplateInstanceMetadata,
    read_only: bool,
) {
    let has_playbook_sections =
        manifest.kind.as_deref() == Some("playbook") && !manifest.beat_markers.is_empty();
    if !has_playbook_sections {
        ui.label(
            egui::RichText::new("PARAMÈTRES DU GABARIT")
                .small()
                .strong()
                .color(TEXT_MUTED()),
        );
    }
    let mut parameters = instance
        .parameters
        .iter()
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect::<Map<String, Value>>();
    let mut changed = false;
    let image_assets = workspace
        .composition
        .active
        .as_ref()
        .map(|composition| {
            composition
                .assets
                .iter()
                .filter(|asset| asset.kind != crate::editing_studio::CompositionAssetKind::Audio)
                .map(|asset| (asset.asset_id.clone(), asset.name.clone()))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let image_only_assets = workspace
        .composition
        .active
        .as_ref()
        .map(|composition| {
            composition
                .assets
                .iter()
                .filter(|asset| asset.kind == crate::editing_studio::CompositionAssetKind::Image)
                .map(|asset| (asset.asset_id.clone(), asset.name.clone()))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    let mut rendered_keys = HashSet::new();
    if has_playbook_sections {
        for (index, marker) in manifest.beat_markers.iter().enumerate() {
            let scene_prefix = format!("scene{}_", index + 1);
            let marker_prefix = format!("{}_", marker.id);
            rendered_keys.extend(
                manifest
                    .parameters
                    .iter()
                    .filter(|parameter| {
                        parameter.key.starts_with(&scene_prefix)
                            || parameter.key.starts_with(&marker_prefix)
                    })
                    .map(|parameter| parameter.key.clone()),
            );
        }
    }

    let has_quiz_options = manifest_parameter(manifest, "options")
        .is_some_and(|parameter| parameter.kind == TemplateParameterKind::StringList)
        && manifest_parameter(manifest, "correctIndex")
            .is_some_and(|parameter| parameter.kind == TemplateParameterKind::Integer);
    let has_quiz_clue = manifest_parameter(manifest, "clueImage")
        .is_some_and(|parameter| parameter.kind == TemplateParameterKind::AssetId)
        && manifest_parameter(manifest, "clueFlag")
            .is_some_and(|parameter| parameter.kind == TemplateParameterKind::Text);

    if has_quiz_options {
        rendered_keys.insert("options".to_owned());
        rendered_keys.insert("correctIndex".to_owned());
    }
    if has_quiz_clue {
        rendered_keys.insert("clueImage".to_owned());
        rendered_keys.insert("clueFlag".to_owned());
    }

    ui.vertical(|ui| {
        if has_playbook_sections {
            ui.label(
                egui::RichText::new("SECTIONS DU PLAYBOOK")
                    .small()
                    .strong()
                    .color(TEXT_MUTED()),
            );
            let playhead_in_template_us = workspace
                .composition
                .playhead_us
                .saturating_sub(instance.start_us)
                .max(0);
            let active_beat_index = manifest
                .beat_markers
                .iter()
                .rposition(|marker| marker.offset_us <= playhead_in_template_us)
                .unwrap_or(0);
            let beat_order = std::iter::once(active_beat_index).chain(
                (0..manifest.beat_markers.len()).filter(|index| *index != active_beat_index),
            );
            for index in beat_order {
                let marker = &manifest.beat_markers[index];
                let scene_prefix = format!("scene{}_", index + 1);
                let marker_prefix = format!("{}_", marker.id);
                let (scene_name, intent) = marker
                    .label
                    .split_once(" / ")
                    .unwrap_or((marker.label.as_str(), ""));
                let section = egui::CollapsingHeader::new(format!(
                    "{} · {} · {}",
                    index + 1,
                    scene_name,
                    format_beat_offset(marker.offset_us)
                ))
                .id_salt((
                    "motion-template-beat",
                    instance.instance_id.as_str(),
                    marker.id.as_str(),
                ))
                .default_open(index == active_beat_index)
                .open((index == active_beat_index).then_some(true))
                .show(ui, |ui| {
                    for parameter in manifest.parameters.iter().filter(|parameter| {
                        parameter.key.starts_with(&scene_prefix)
                            || parameter.key.starts_with(&marker_prefix)
                    }) {
                        changed |= ui
                            .add_enabled_ui(!read_only, |ui| {
                                render_template_parameter(
                                    ui,
                                    &instance.instance_id,
                                    parameter,
                                    &mut parameters,
                                    &image_assets,
                                )
                            })
                            .inner;
                    }
                });
                if !intent.is_empty() {
                    section.header_response.on_hover_text(intent);
                }
            }
        }

        if has_quiz_options || has_quiz_clue {
            changed |= ui
                .add_enabled_ui(!read_only, |ui| {
                    let mut quiz_changed = false;
                    if has_quiz_options {
                        quiz_changed |= quiz_options_parameter(
                            ui,
                            &instance.instance_id,
                            manifest,
                            &mut parameters,
                        );
                    }
                    if has_quiz_clue {
                        quiz_changed |= quiz_clue_parameter(
                            ui,
                            &instance.instance_id,
                            &mut parameters,
                            &image_only_assets,
                        );
                    }
                    quiz_changed
                })
                .inner;
        }

        let shared_parameters = manifest
            .parameters
            .iter()
            .filter(|parameter| !rendered_keys.contains(&parameter.key))
            .collect::<Vec<_>>();
        if !has_playbook_sections {
            for parameter in shared_parameters {
                changed |= ui
                    .add_enabled_ui(!read_only, |ui| {
                        render_template_parameter(
                            ui,
                            &instance.instance_id,
                            parameter,
                            &mut parameters,
                            &image_assets,
                        )
                    })
                    .inner;
            }
        } else if !shared_parameters.is_empty() {
            egui::CollapsingHeader::new("Réglages communs")
                .id_salt(("motion-template-shared", instance.instance_id.as_str()))
                .default_open(false)
                .show(ui, |ui| {
                    for parameter in shared_parameters {
                        changed |= ui
                            .add_enabled_ui(!read_only, |ui| {
                                render_template_parameter(
                                    ui,
                                    &instance.instance_id,
                                    parameter,
                                    &mut parameters,
                                    &image_assets,
                                )
                            })
                            .inner;
                    }
                });
        }
    });

    if changed {
        workspace
            .composition
            .update_template_instance_parameters(&instance.instance_id, &parameters);
    }
}

fn quiz_options_parameter(
    ui: &mut egui::Ui,
    instance_id: &str,
    manifest: &TemplateManifest,
    parameters: &mut Map<String, Value>,
) -> bool {
    let mut options = parameters
        .get("options")
        .and_then(Value::as_array)
        .map(|values| {
            values
                .iter()
                .map(|value| value.as_str().unwrap_or_default().to_owned())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    if !(2..=4).contains(&options.len()) {
        ui.colored_label(ERROR(), "Le manifeste Quiz doit fournir de 2 à 4 options.");
        return false;
    }
    let mut correct_index = parameters
        .get("correctIndex")
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;
    correct_index = correct_index.min(options.len() - 1);
    let max_chars = manifest_parameter(manifest, "options")
        .and_then(|parameter| parameter.max_chars)
        .unwrap_or(100);

    ui.add_space(5.0);
    ui.label("Options · bonne réponse");
    let mut changed = false;
    let mut options_changed = false;
    for (index, option) in options.iter_mut().enumerate() {
        let letter = char::from(b'A' + index as u8);
        ui.horizontal(|ui| {
            if ui.radio_value(&mut correct_index, index, "").changed() {
                parameters.insert("correctIndex".into(), json!(correct_index));
                changed = true;
            }
            ui.label(
                egui::RichText::new(letter.to_string())
                    .small()
                    .color(TEXT_MUTED()),
            );
            options_changed |= ui
                .add(
                    egui::TextEdit::singleline(option)
                        .id_salt(("quiz-template-option", instance_id, index))
                        .desired_width(ui.available_width())
                        .char_limit(max_chars)
                        .hint_text(format!("Choix {letter}")),
                )
                .changed();
        });
    }
    if options_changed {
        parameters.insert("options".into(), json!(options));
        changed = true;
    }
    changed
}

fn quiz_clue_parameter(
    ui: &mut egui::Ui,
    instance_id: &str,
    parameters: &mut Map<String, Value>,
    image_assets: &[(String, String)],
) -> bool {
    ui.add_space(5.0);
    ui.label("Média de l’indice");
    let current_asset = parameters
        .get("clueImage")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let current_flag = parameters
        .get("clueFlag")
        .and_then(Value::as_str)
        .unwrap_or("none")
        .to_owned();
    let mut selection = current_asset
        .as_ref()
        .map(|asset_id| format!("asset:{asset_id}"))
        .or_else(|| (current_flag != "none").then(|| format!("flag:{current_flag}")))
        .unwrap_or_else(|| "none".to_owned());
    let selected_name = if let Some(asset_id) = current_asset.as_deref() {
        image_assets
            .iter()
            .find(|(id, _)| id == asset_id)
            .map_or_else(
                || "Image importée manquante".to_owned(),
                |(_, name)| name.clone(),
            )
    } else {
        match current_flag.as_str() {
            "ghana" => "Drapeau CSS · Ghana".to_owned(),
            "senegal" => "Drapeau CSS · Sénégal".to_owned(),
            "nigeria" => "Drapeau CSS · Nigeria".to_owned(),
            _ => "Aucun indice".to_owned(),
        }
    };
    egui::ComboBox::from_id_salt(("motion-template-quiz-clue", instance_id))
        .selected_text(selected_name)
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut selection, "none".to_owned(), "Aucun indice");
            ui.selectable_value(
                &mut selection,
                "flag:ghana".to_owned(),
                "Drapeau CSS · Ghana",
            );
            ui.selectable_value(
                &mut selection,
                "flag:senegal".to_owned(),
                "Drapeau CSS · Sénégal",
            );
            ui.selectable_value(
                &mut selection,
                "flag:nigeria".to_owned(),
                "Drapeau CSS · Nigeria",
            );
            for (asset_id, name) in image_assets {
                ui.selectable_value(&mut selection, format!("asset:{asset_id}"), name);
            }
        });
    let (next_asset, next_flag) = if let Some(asset_id) = selection.strip_prefix("asset:") {
        (Some(asset_id.to_owned()), "none")
    } else if let Some(flag) = selection.strip_prefix("flag:") {
        (None, flag)
    } else {
        (None, "none")
    };
    let mut changed = false;
    if next_asset != current_asset {
        parameters.insert(
            "clueImage".into(),
            next_asset.map_or(Value::Null, Value::String),
        );
        changed = true;
    }
    if next_flag != current_flag.as_str() {
        parameters.insert("clueFlag".into(), Value::String(next_flag.to_owned()));
        changed = true;
    }
    changed
}

fn format_beat_offset(offset_us: i64) -> String {
    let milliseconds = offset_us.max(0) / 1_000;
    format!(
        "{:02}:{:02}.{:03}",
        milliseconds / 60_000,
        (milliseconds / 1_000) % 60,
        milliseconds % 1_000
    )
}

fn render_template_parameter(
    ui: &mut egui::Ui,
    instance_id: &str,
    parameter: &TemplateParameter,
    parameters: &mut Map<String, Value>,
    image_assets: &[(String, String)],
) -> bool {
    match parameter.kind {
        TemplateParameterKind::Text => {
            let multiline = parameter.max_chars.unwrap_or(0) > 120;
            text_parameter(ui, instance_id, parameter, parameters, multiline)
        }
        TemplateParameterKind::StringList => list_parameter(ui, instance_id, parameter, parameters),
        TemplateParameterKind::Integer => {
            let minimum = parameter.minimum.unwrap_or(1);
            let maximum = parameter.maximum.unwrap_or(600);
            let mut value = parameters
                .get(&parameter.key)
                .and_then(Value::as_i64)
                .unwrap_or(minimum);
            ui.add_space(4.0);
            ui.label(&parameter.label);
            if ui
                .add(egui::Slider::new(&mut value, minimum..=maximum).suffix(
                    if parameter.key.contains("Seconds") {
                        " s"
                    } else {
                        ""
                    },
                ))
                .changed()
            {
                parameters.insert(parameter.key.clone(), json!(value));
                true
            } else {
                false
            }
        }
        TemplateParameterKind::Number => {
            let minimum = parameter
                .min_number
                .or_else(|| parameter.minimum.map(|v| v as f64))
                .unwrap_or(0.0);
            let maximum = parameter
                .max_number
                .or_else(|| parameter.maximum.map(|v| v as f64))
                .unwrap_or(100.0);
            let mut value = parameters
                .get(&parameter.key)
                .and_then(Value::as_f64)
                .unwrap_or(minimum);
            ui.add_space(4.0);
            ui.label(&parameter.label);
            if ui
                .add(egui::Slider::new(&mut value, minimum..=maximum))
                .changed()
            {
                parameters.insert(parameter.key.clone(), json!(value));
                true
            } else {
                false
            }
        }
        TemplateParameterKind::Boolean => {
            let mut checked = parameters
                .get(&parameter.key)
                .and_then(Value::as_bool)
                .unwrap_or(false);
            ui.add_space(4.0);
            if ui.checkbox(&mut checked, &parameter.label).changed() {
                parameters.insert(parameter.key.clone(), Value::Bool(checked));
                true
            } else {
                false
            }
        }
        TemplateParameterKind::Enum => {
            let options = parameter.options.as_deref().unwrap_or(&[]);
            let current = parameters
                .get(&parameter.key)
                .and_then(Value::as_str)
                .unwrap_or_else(|| options.first().map(String::as_str).unwrap_or(""))
                .to_owned();
            let mut selection = current.clone();
            ui.add_space(4.0);
            ui.label(&parameter.label);
            egui::ComboBox::from_id_salt((
                "motion-template-enum",
                instance_id,
                parameter.key.as_str(),
            ))
            .selected_text(if selection.is_empty() { "—" } else { &selection })
            .show_ui(ui, |ui| {
                for option in options {
                    ui.selectable_value(&mut selection, option.clone(), option);
                }
            });
            if selection != current {
                parameters.insert(parameter.key.clone(), Value::String(selection));
                true
            } else {
                false
            }
        }
        TemplateParameterKind::ColorHex => {
            let hex = parameters
                .get(&parameter.key)
                .and_then(Value::as_str)
                .unwrap_or("#101216")
                .to_owned();
            ui.add_space(4.0);
            let mut changed = false;
            ui.horizontal(|ui| {
                ui.label(&parameter.label);
                let mut color = from_hex(&hex, PANEL_RAISED());
                if ui.color_edit_button_srgba(&mut color).changed() {
                    parameters.insert(parameter.key.clone(), Value::String(to_hex(color)));
                    changed = true;
                }
            });
            changed
        }
        TemplateParameterKind::AssetId => {
            let current = parameters
                .get(&parameter.key)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            ui.add_space(4.0);
            ui.label(&parameter.label);
            let selected_name = image_assets
                .iter()
                .find(|(asset_id, _)| asset_id == &current)
                .map(|(_, name)| name.clone())
                .unwrap_or_else(|| "Aucun média".to_owned());
            let mut selection = current.clone();
            egui::ComboBox::from_id_salt((
                "motion-template-asset",
                instance_id,
                parameter.key.as_str(),
            ))
            .selected_text(selected_name)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut selection, String::new(), "Aucun");
                for (asset_id, name) in image_assets {
                    ui.selectable_value(&mut selection, asset_id.clone(), name);
                }
            });
            if selection != current {
                parameters.insert(
                    parameter.key.clone(),
                    if selection.is_empty() {
                        Value::Null
                    } else {
                        Value::String(selection)
                    },
                );
                true
            } else {
                false
            }
        }
    }
}

fn text_parameter(
    ui: &mut egui::Ui,
    instance_id: &str,
    parameter: &TemplateParameter,
    parameters: &mut Map<String, Value>,
    multiline: bool,
) -> bool {
    let mut text = parameters
        .get(&parameter.key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    ui.add_space(4.0);
    ui.label(&parameter.label);
    let response = if multiline {
        ui.add(
            egui::TextEdit::multiline(&mut text)
                .id_salt(("motion-template-text", instance_id, parameter.key.as_str()))
                .desired_rows(2)
                .desired_width(ui.available_width())
                .char_limit(parameter.max_chars.unwrap_or(2_000)),
        )
    } else {
        ui.add(
            egui::TextEdit::singleline(&mut text)
                .id_salt(("motion-template-text", instance_id, parameter.key.as_str()))
                .desired_width(ui.available_width())
                .char_limit(parameter.max_chars.unwrap_or(240)),
        )
    };
    if response.changed() {
        parameters.insert(parameter.key.clone(), Value::String(text));
        true
    } else {
        false
    }
}

fn list_parameter(
    ui: &mut egui::Ui,
    instance_id: &str,
    parameter: &TemplateParameter,
    parameters: &mut Map<String, Value>,
) -> bool {
    let mut values = parameters
        .get(&parameter.key)
        .and_then(Value::as_array)
        .map(|entries| {
            entries
                .iter()
                .map(|entry| entry.as_str().unwrap_or_default().to_owned())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    ui.add_space(4.0);
    ui.label(&parameter.label);
    let minimum = parameter.min_items.unwrap_or(0);
    let maximum = parameter.max_items.unwrap_or(12);
    let mut changed = false;
    let mut remove_index = None;
    let row_count = values.len();
    for (index, value) in values.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let removed = row_count > minimum
                && ui
                    .add(
                        egui::Button::new(egui::RichText::new("-").size(TEXT_SMALL))
                            .min_size(egui::vec2(20.0, 0.0)),
                    )
                    .on_hover_text("Retirer cette ligne")
                    .clicked();
            if removed {
                remove_index = Some(index);
            }
            changed |= ui
                .add(
                    egui::TextEdit::singleline(value)
                        .id_salt((
                            "motion-template-list",
                            instance_id,
                            parameter.key.as_str(),
                            index,
                        ))
                        .desired_width(ui.available_width().max(40.0)),
                )
                .changed();
        });
    }
    if let Some(index) = remove_index {
        values.remove(index);
        changed = true;
    }
    if values.len() < maximum
        && ui
            .add(
                egui::Button::new(
                    egui::RichText::new("+ Ajouter")
                        .size(TEXT_TINY)
                        .color(ACCENT()),
                )
                .frame(false),
            )
            .clicked()
    {
        values.push(String::new());
        changed = true;
    }
    if changed {
        parameters.insert(
            parameter.key.clone(),
            Value::Array(values.into_iter().map(Value::String).collect()),
        );
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::{
        TemplateCategoryFilter, brick_label, contrast_text_color,
        instance_needs_aspect_ratio_relayout, template_lists_from_catalog,
        visible_category_filters,
    };
    use crate::editing_studio::{
        Composition, CompositionAspectRatio, apply_template, find_manifest, load_template_catalog,
    };
    use eframe::egui;
    use serde_json::Map;

    #[test]
    fn unified_catalog_lists_quiz_in_scenes_and_bricks_with_french_labels() {
        let catalog = load_template_catalog().expect("template catalog loads");
        let (scenes, bricks) = template_lists_from_catalog(catalog);

        for quiz_id in [
            "quiz-scanner-dynamic",
            "quiz-mosaic-pop",
            "quiz-scoreboard-express",
        ] {
            assert!(
                scenes.iter().any(|m| m.id == quiz_id),
                "le gabarit Quiz {quiz_id} doit apparaître dans l'onglet Scènes unifié"
            );
            assert!(
                bricks.iter().any(|m| m.id == quiz_id),
                "le gabarit Quiz {quiz_id} doit exposer ses briques dans l'onglet Briques"
            );
        }
        assert_eq!(
            brick_label("quiz-scanner-dynamic", "V_Indice"),
            "Indice visuel & scan"
        );
        assert_eq!(
            brick_label("quiz-scanner-dynamic", "V_Question"),
            "Question & appel à l’action"
        );
        assert_eq!(
            brick_label("quiz-scanner-dynamic", "V_Options"),
            "Choix A/B/C, chrono & réponse"
        );
        assert_eq!(
            brick_label("quiz-mosaic-pop", "V_Tuiles"),
            "Tuiles & indice mosaïque"
        );
        assert_eq!(
            brick_label("quiz-scoreboard-express", "V_Scoreboard"),
            "Scoreboard, points & indice"
        );
    }

    #[test]
    fn category_filter_isolates_motion_title_and_quiz() {
        assert!(TemplateCategoryFilter::All.matches("quiz"));
        assert!(TemplateCategoryFilter::All.matches("motion"));
        assert!(TemplateCategoryFilter::Quiz.matches("quiz"));
        assert!(!TemplateCategoryFilter::Quiz.matches("motion"));
        assert!(TemplateCategoryFilter::Motion.matches("motion"));
        assert!(TemplateCategoryFilter::Title.matches("title"));
    }

    #[test]
    fn visible_category_filters_hide_zero_count_categories() {
        let catalog = load_template_catalog().expect("template catalog loads");
        let (scenes, _) = template_lists_from_catalog(catalog);

        let filters = visible_category_filters(&scenes);
        assert!(filters.iter().all(|(_, count)| *count > 0));
        assert!(
            filters
                .iter()
                .any(|(filter, count)| *filter == TemplateCategoryFilter::Quiz && *count == 3)
        );

        let without_titles: Vec<_> = scenes
            .into_iter()
            .filter(|manifest| manifest.category != "title")
            .collect();
        let without_title_filters = visible_category_filters(&without_titles);
        assert!(
            !without_title_filters
                .iter()
                .any(|(filter, _)| *filter == TemplateCategoryFilter::Title)
        );
        assert!(visible_category_filters(&[]).is_empty());
    }

    #[test]
    fn contrast_text_color_picks_dark_ink_on_bright_palettes_and_light_ink_on_dark_palettes() {
        let dark_ink = egui::Color32::from_rgb(15, 20, 28);
        let light_ink = egui::Color32::from_rgb(245, 248, 252);

        assert_eq!(
            contrast_text_color(egui::Color32::from_rgb(0x65, 0xE6, 0xCF)),
            dark_ink
        );
        assert_eq!(
            contrast_text_color(egui::Color32::from_rgb(0xF8, 0xC8, 0x4E)),
            dark_ink
        );
        assert_eq!(
            contrast_text_color(egui::Color32::from_rgb(0xC6, 0xFF, 0x33)),
            dark_ink
        );

        assert_eq!(
            contrast_text_color(egui::Color32::from_rgb(0x14, 0x14, 0x13)),
            light_ink
        );
        assert_eq!(
            contrast_text_color(egui::Color32::from_rgb(0x9B, 0x72, 0xFF)),
            light_ink
        );
    }

    #[test]
    fn instance_needs_aspect_ratio_relayout_detects_mismatched_canvas_ratio() {
        let manifest = find_manifest("quiz-mosaic-pop").unwrap();
        let mut composition = Composition::blank_with_aspect_ratio(
            "relayout-detect",
            "Test",
            CompositionAspectRatio::Landscape16x9,
        );
        let instance = apply_template(
            &mut composition,
            "quiz-mosaic-pop",
            0,
            &Map::new(),
            None,
        )
        .unwrap();
        assert_eq!(
            instance_needs_aspect_ratio_relayout(&composition, &manifest, &instance),
            None
        );

        composition.width = 1080;
        composition.height = 1920;
        composition.aspect_ratio = Some(CompositionAspectRatio::Portrait9x16);
        assert_eq!(
            instance_needs_aspect_ratio_relayout(&composition, &manifest, &instance),
            Some("9:16")
        );
    }
}
