use std::{
    collections::{BTreeMap, BTreeSet},
    sync::mpsc::TryRecvError,
    thread,
};

use super::{
    app_state::{
        CreativeProposalLoadMessage, CreativeProposalPreviewSession, EditingStudioUiState,
    },
    editing_studio_theme::*,
    egui,
};
use crate::editing_studio::{
    AudioAnchorKind, Composition, CompositionAsset, CompositionAssetKind, CompositionRenderEngine,
    CreativeCostProfile, CreativeProposal, MotionAnchorKind, MotionElement, MotionElementKind,
    MotionElementStyle, ProposalOperation, ProposalPreview, ProposalPreviewStatus, ProposalSet,
    StudioStore, TextAlignment, TextRecipe, TextRole, VideoClip, Workspace as StudioWorkspace,
    creative_catalog, creative_pack, engine_capabilities, ensure_revision_current,
};

pub(super) fn update_creative_proposal_state(
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    state: &mut EditingStudioUiState,
) {
    let Some((project_id, composition_id)) = workspace
        .composition
        .active
        .as_ref()
        .map(|active| (active.project_id.clone(), active.composition_id.clone()))
    else {
        if state.creative_proposal_preview.is_some() {
            stop_local_preview(workspace, state);
        }
        state.creative_proposal_context = None;
        state.creative_proposal_set = None;
        state.creative_proposal_loaded = false;
        state.creative_proposal_loading = false;
        state.creative_proposal_load_attempted = false;
        state.creative_proposal_load_rx = None;
        return;
    };
    poll_proposals(ctx, state, &project_id, &composition_id);
    synchronize_local_preview(workspace, state, &project_id, &composition_id);
}

pub(super) fn creative_system_section(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    state: &mut EditingStudioUiState,
) {
    let Some(active) = workspace.composition.active.as_ref() else {
        ui.label("Charge une composition pour consulter son système créatif.");
        return;
    };
    let (project_id, composition_id) = (active.project_id.clone(), active.composition_id.clone());
    if ui.button("Actualiser les lots").clicked() {
        state.creative_proposal_load_rx = None;
        state.creative_proposal_loading = false;
        state.creative_proposal_loaded = false;
        state.creative_proposal_load_attempted = false;
        state.creative_proposal_error = None;
        state.creative_proposal_notice = None;
        state.creative_proposal_discard_confirmation = None;
        poll_proposals(ctx, state, &project_id, &composition_id);
    }

    let creative = active.text_audio.creative.clone();
    let text_clips = active.text_clips.clone();
    let text_audio = active.text_audio.clone();
    let audio_clips = active.audio_clips.clone();
    let composition_engine = active.render_engine;
    ui.label(egui::RichText::new("Profils de coût des aperçus").strong());
    let mut selected_profile = creative.cost_profile;
    let mut profile_changed = false;
    ui.add_enabled_ui(!workspace.composition.proposal_preview_read_only, |ui| {
        ui.horizontal_wrapped(|ui| {
            for profile in CreativeCostProfile::ALL {
                if ui
                    .add(egui::Button::selectable(
                        selected_profile == profile,
                        profile.label(),
                    ))
                    .clicked()
                    && selected_profile != profile
                {
                    selected_profile = profile;
                    profile_changed = true;
                }
            }
        });
    });
    ui.small(
        egui::RichText::new(format!(
            "{} px · jusqu’à {} éléments motion actifs",
            selected_profile.preview_short_side_px(),
            selected_profile.max_active_motion_elements()
        ))
        .color(TEXT_MUTED),
    );
    if profile_changed {
        workspace.composition.snapshot_undo();
        if let Some(active) = workspace.composition.active.as_mut() {
            active.text_audio.creative.cost_profile = selected_profile;
        }
        workspace.composition.mark_changed();
    }

    let direction_open = !creative.intention.trim().is_empty();
    egui::CollapsingHeader::new("Direction et intention")
        .default_open(direction_open)
        .show(ui, |ui| {
            if creative.intention.trim().is_empty() {
                ui.label(egui::RichText::new("Aucune intention renseignée.").color(TEXT_MUTED));
            } else {
                ui.label(&creative.intention);
            }
            if let Some(pack_id) = creative.pack_id.as_deref() {
                match creative_pack(pack_id) {
                    Ok((pack, direction)) => {
                        ui.small(format!("Pack : {} · {}", pack.title, direction.title));
                        ui.small(egui::RichText::new(&pack.summary).color(TEXT_MUTED));
                    }
                    Err(error) => {
                        ui.small(
                            egui::RichText::new(format!("Pack indisponible : {error}"))
                                .color(WARNING),
                        );
                    }
                }
            } else {
                ui.small(egui::RichText::new("Aucun pack créatif associé.").color(TEXT_MUTED));
            }
            if creative.constraints.is_empty() {
                ui.small(egui::RichText::new("Aucune contrainte éditoriale.").color(TEXT_MUTED));
            } else {
                for item in creative.constraints.iter().take(5) {
                    ui.label(egui::RichText::new(format!("• {item}")).color(TEXT_MUTED));
                }
                if creative.constraints.len() > 5 {
                    ui.small(format!("et {} autre(s)", creative.constraints.len() - 5));
                }
            }
            ui.collapsing("Exemples et références", |ui| match creative_catalog() {
                Ok(catalog) => {
                    for pack in catalog.packs.iter().take(6) {
                        ui.small(format!("{} · {}", pack.title, pack.summary));
                    }
                    if catalog.packs.len() > 6 {
                        ui.small(format!("et {} autre(s) pack(s)", catalog.packs.len() - 6));
                    }
                    for demo in catalog.demos.iter().take(3) {
                        ui.small(format!(
                            "Démo synthétique · {} · {}",
                            demo.title, demo.summary
                        ));
                    }
                }
                Err(error) => {
                    ui.small(egui::RichText::new(error).color(ERROR));
                }
            });
        });

    ui.collapsing("Typographie et hiérarchie", |ui| {
        if text_clips.is_empty() {
            ui.label(egui::RichText::new("Aucun clip texte.").color(TEXT_MUTED));
        } else {
            for clip in text_clips.iter().take(5) {
                let treatment = text_audio
                    .treatments
                    .iter()
                    .find(|item| item.clip_id == clip.clip_id);
                let role = treatment
                    .map(|item| text_role_label(item.role))
                    .unwrap_or("Graphique");
                let font = treatment
                    .and_then(|item| item.font_family.as_deref())
                    .unwrap_or("Police de la composition");
                ui.label(
                    egui::RichText::new(clip.text.chars().take(48).collect::<String>()).strong(),
                );
                ui.small(
                    egui::RichText::new(format!(
                        "{role} · {font} · {} px · {} · {}",
                        clip.font_size_px,
                        if clip.bold { "gras" } else { "normal" },
                        alignment_label(clip.alignment),
                    ))
                    .color(TEXT_MUTED),
                );
            }
            if text_clips.len() > 5 {
                ui.small(format!("et {} autre(s) clip(s)", text_clips.len() - 5));
            }
        }
        ui.small(
            egui::RichText::new("Les réglages complets restent dans Texte & mouvement.")
                .color(TEXT_MUTED),
        );
    });

    ui.collapsing("Apparition, sortie et transitions", |ui| {
        if text_audio.animations.is_empty() && text_audio.decorations.is_empty() {
            ui.label(
                egui::RichText::new("Aucune animation ni décoration typographique.")
                    .color(TEXT_MUTED),
            );
        }
        for animation in text_audio.animations.iter().take(6) {
            let recipe = animation
                .recipe
                .map(text_recipe_label)
                .unwrap_or("Images clés personnalisées");
            ui.small(format!(
                "{} · {} · {} clé(s)",
                animation.clip_id,
                recipe,
                animation.keys.len()
            ));
        }
        for decoration in text_audio.decorations.iter().take(4) {
            let name = match decoration.kind {
                crate::editing_studio::TextDecorationKind::Underline => "Soulignement",
                crate::editing_studio::TextDecorationKind::Arrow => "Flèche",
            };
            ui.small(format!("{name} · clip {}", decoration.clip_id));
        }
        ui.small(
            egui::RichText::new("Les commandes d’animation restent dans Texte & mouvement.")
                .color(TEXT_MUTED),
        );
    });

    ui.collapsing("Cadres, badges et checklists", |ui| {
        show_motion_elements(
            ui,
            &text_audio.motion_elements,
            &[
                MotionElementKind::Frame,
                MotionElementKind::Badge,
                MotionElementKind::Checklist,
            ],
        );
        let styled_text_frames = text_audio
            .treatments
            .iter()
            .filter(|item| item.frame.is_some())
            .count();
        if styled_text_frames > 0 {
            ui.small(format!("{} cadre(s) de texte", styled_text_frames));
        }
    });

    ui.collapsing("Texte 2D et profondeur typographique", |ui| {
        let depth_count = text_audio
            .motion_elements
            .iter()
            .filter(|item| item.kind() == MotionElementKind::DepthText)
            .count();
        if depth_count == 0 {
            ui.label(
                egui::RichText::new(
                    "Aucun texte en profondeur. Les clips typographiques restent en 2D.",
                )
                .color(TEXT_MUTED),
            );
        } else {
            show_motion_elements(
                ui,
                &text_audio.motion_elements,
                &[MotionElementKind::DepthText],
            );
        }
        ui.small("La profondeur V1 utilise perspective, rotation et extrusion visuelle.");
    });

    let mut selected_engine = composition_engine;
    let mut engine_changed = false;
    let read_only = workspace.composition.proposal_preview_read_only;
    ui.collapsing("Motion design et composants HyperFrames", |ui| {
        show_motion_elements(ui, &text_audio.motion_elements, &[MotionElementKind::Accent]);
        ui.label(egui::RichText::new("Moteur de rendu").strong());
        ui.add_enabled_ui(!read_only, |ui| {
            ui.horizontal_wrapped(|ui| {
                for engine in CompositionRenderEngine::ALL {
                    let engine_available = engine_capabilities(engine).preview_available;
                    let label = if engine_available {
                        engine.label().to_owned()
                    } else {
                        format!("{} · indisponible", engine.label())
                    };
                    let response = ui
                        .add_enabled(
                            engine_available || engine == selected_engine,
                            egui::Button::selectable(selected_engine == engine, label),
                        )
                        .on_disabled_hover_text("L’aperçu de ce moteur est indisponible.");
                    if response.clicked() && selected_engine != engine {
                        selected_engine = engine;
                        engine_changed = true;
                    }
                }
            });
        });
        if read_only {
            ui.small(
                egui::RichText::new("Verrouillé pendant la prévisualisation d’une proposition.")
                    .color(TEXT_MUTED),
            );
        }
        let capabilities = engine_capabilities(selected_engine);
        if !capabilities.preview_available {
            ui.small(egui::RichText::new("Aucun aperçu disponible pour ce moteur.").color(WARNING));
        } else if !capabilities.motion_export_available
            && !text_audio.motion_elements.is_empty()
        {
            ui.small(egui::RichText::new("Le parcours d’export motion de ce moteur n’est pas qualifié de bout en bout.").color(WARNING));
        } else {
            ui.small(egui::RichText::new("Les aperçus utilisent le moteur sélectionné; les capacités absentes renvoient une erreur explicite.").color(TEXT_MUTED));
        }
    });
    if engine_changed {
        workspace.composition.snapshot_undo();
        if let Some(active) = workspace.composition.active.as_mut() {
            active.render_engine = selected_engine;
        }
        workspace.composition.mark_changed();
    }

    ui.collapsing("Synchronisation voix, musique et effets", |ui| {
        if audio_clips.is_empty() {
            ui.label(egui::RichText::new("Aucun clip audio.").color(TEXT_MUTED));
        } else {
            for clip in audio_clips.iter().take(6) {
                let treatment = text_audio
                    .audio
                    .iter()
                    .find(|item| item.clip_id == clip.clip_id);
                let anchor = treatment
                    .and_then(|item| item.anchor.as_ref())
                    .map(|item| audio_anchor_label(item.kind))
                    .unwrap_or("Sans ancrage explicite");
                let ducking = treatment
                    .and_then(|item| item.ducking.as_ref())
                    .map(|_| " · ducking")
                    .unwrap_or("");
                ui.small(format!(
                    "{} · {:.1} s · {anchor}{ducking}",
                    clip.kind.label(),
                    clip.duration_us as f64 / 1_000_000.0
                ));
            }
            if audio_clips.len() > 6 {
                ui.small(format!("et {} autre(s) clip(s)", audio_clips.len() - 6));
            }
        }
        ui.small(egui::RichText::new("Les réglages audio restent dans Son.").color(TEXT_MUTED));
    });

    ui.add_space(10.0);
    ui.separator();
    ui.label(egui::RichText::new("Propositions créatives").strong());
    if state.creative_proposal_loading {
        ui.small(egui::RichText::new("Lecture du lot actif…").color(TEXT_MUTED));
    } else if state.creative_proposal_set.is_none()
        && let Some(error) = state.creative_proposal_error.as_deref()
    {
        ui.small(egui::RichText::new(error).color(ERROR));
    } else if state.creative_proposal_set.is_none() && state.creative_proposal_loaded {
        ui.label(egui::RichText::new("Aucun lot actif pour cette composition.").color(TEXT_MUTED));
    } else if state.creative_proposal_set.is_none() {
        ui.small(
            egui::RichText::new("Le lot actif sera chargé depuis StudioStore.").color(TEXT_MUTED),
        );
    }
    if let Some(error) = state.creative_proposal_error.as_deref()
        && state.creative_proposal_set.is_some()
    {
        ui.small(egui::RichText::new(error).color(ERROR));
    }
    if let Some(notice) = state.creative_proposal_notice.as_deref() {
        ui.small(egui::RichText::new(notice).color(ACCENT));
    }
    if let Some(set) = state
        .creative_proposal_set
        .clone()
        .filter(ProposalSet::is_active)
    {
        proposal_set_discard_controls(ui, &set, workspace, state);
    }
}

fn show_motion_elements(
    ui: &mut egui::Ui,
    elements: &[MotionElement],
    kinds: &[MotionElementKind],
) {
    let matching = elements
        .iter()
        .filter(|element| kinds.contains(&element.kind()))
        .collect::<Vec<_>>();
    if matching.is_empty() {
        ui.label(egui::RichText::new("Aucun élément configuré.").color(TEXT_MUTED));
        return;
    }
    for element in matching.iter().take(6) {
        ui.label(egui::RichText::new(&element.label).strong());
        ui.small(
            egui::RichText::new(format!(
                "{} · {} clé(s) · {}",
                anchor_label(element.anchor.kind),
                element.keys.len(),
                motion_style_summary(&element.style),
            ))
            .color(TEXT_MUTED),
        );
    }
    if matching.len() > 6 {
        ui.small(format!("et {} autre(s) élément(s)", matching.len() - 6));
    }
}

fn motion_style_summary(style: &MotionElementStyle) -> String {
    match style {
        MotionElementStyle::Frame {
            color_hex,
            width_px,
            ..
        } => format!("contour {color_hex} · {width_px:.0} px"),
        MotionElementStyle::Badge { text, corner, .. } => {
            let corner = match corner {
                crate::editing_studio::BadgeCorner::TopLeft => "haut gauche",
                crate::editing_studio::BadgeCorner::TopRight => "haut droite",
                crate::editing_studio::BadgeCorner::BottomLeft => "bas gauche",
                crate::editing_studio::BadgeCorner::BottomRight => "bas droite",
            };
            format!(
                "« {} » · {corner}",
                text.chars().take(24).collect::<String>()
            )
        }
        MotionElementStyle::Checklist { items, .. } => format!("{} ligne(s)", items.len()),
        MotionElementStyle::Accent {
            shape,
            color_hex,
            length_percent,
            ..
        } => {
            let shape = match shape {
                crate::editing_studio::AccentShape::Line => "Ligne",
                crate::editing_studio::AccentShape::Circle => "Cercle",
                crate::editing_studio::AccentShape::Highlight => "Surlignement",
                crate::editing_studio::AccentShape::Bracket => "Crochet",
            };
            format!("{shape} · {color_hex} · {length_percent:.0} %")
        }
        MotionElementStyle::DepthText {
            text,
            depth_px,
            rotation_x_deg,
            rotation_y_deg,
            ..
        } => format!(
            "« {} » · profondeur {depth_px:.0} px · rotations {rotation_x_deg:.0}° / {rotation_y_deg:.0}°",
            text.chars().take(24).collect::<String>()
        ),
    }
}

fn text_role_label(role: TextRole) -> &'static str {
    match role {
        TextRole::Narration => "Narration",
        TextRole::Subtitle => "Sous-titre",
        TextRole::Graphic => "Graphique",
    }
}

fn alignment_label(alignment: TextAlignment) -> &'static str {
    match alignment {
        TextAlignment::Left => "aligné à gauche",
        TextAlignment::Center => "centré",
        TextAlignment::Right => "aligné à droite",
    }
}

fn text_recipe_label(recipe: TextRecipe) -> &'static str {
    match recipe {
        TextRecipe::Fade => "Fondu",
        TextRecipe::Slide => "Glissement",
        TextRecipe::GroupReveal => "Révélation par groupe",
        TextRecipe::WordReveal => "Révélation mot à mot",
        TextRecipe::WordEmphasis => "Accentuation des mots",
        TextRecipe::FrameReveal => "Révélation de cadre",
    }
}

fn audio_anchor_label(kind: AudioAnchorKind) -> &'static str {
    match kind {
        AudioAnchorKind::Passage => "Ancré au passage",
        AudioAnchorKind::Token => "Ancré au mot",
        AudioAnchorKind::Time => "Ancré au temps",
    }
}

fn poll_proposals(
    ctx: &egui::Context,
    state: &mut EditingStudioUiState,
    project: &str,
    composition: &str,
) {
    let requested = (project.to_owned(), composition.to_owned());
    if state.creative_proposal_context.as_ref() != Some(&requested) {
        state.creative_proposal_context = Some(requested);
        state.creative_proposal_set = None;
        state.creative_proposal_loaded = false;
        state.creative_proposal_load_attempted = false;
        state.creative_proposal_loading = false;
        state.creative_proposal_error = None;
        state.creative_proposal_notice = None;
        state.creative_proposal_discard_confirmation = None;
        state.creative_proposal_load_rx = None;
    }
    let reply = state
        .creative_proposal_load_rx
        .as_ref()
        .map(|rx| rx.try_recv());
    match reply {
        Some(Ok(message)) => {
            state.creative_proposal_load_rx = None;
            state.creative_proposal_loading = false;
            if message.project_id == project && message.composition_id == composition {
                state.creative_proposal_loaded = true;
                match message.result {
                    Ok(set) => {
                        state.creative_proposal_set = set;
                        state.creative_proposal_error = None;
                    }
                    Err(error) => {
                        state.creative_proposal_set = None;
                        state.creative_proposal_error = Some(error);
                    }
                }
            }
        }
        Some(Err(TryRecvError::Disconnected)) => {
            state.creative_proposal_load_rx = None;
            state.creative_proposal_loading = false;
            state.creative_proposal_load_attempted = true;
            state.creative_proposal_error =
                Some("Le chargement du lot actif s’est interrompu.".into());
        }
        Some(Err(TryRecvError::Empty)) | None => {}
    }
    if !state.creative_proposal_loaded
        && !state.creative_proposal_loading
        && !state.creative_proposal_load_attempted
    {
        start_proposal_load(ctx, state, project, composition);
    }
    if state.creative_proposal_loading {
        ctx.request_repaint_after(std::time::Duration::from_millis(200));
    }
}

fn start_proposal_load(
    ctx: &egui::Context,
    state: &mut EditingStudioUiState,
    project: &str,
    composition: &str,
) {
    let (sender, receiver) = std::sync::mpsc::channel();
    let project_id = project.to_owned();
    let composition_id = composition.to_owned();
    let worker_project = project_id.clone();
    let worker_composition = composition_id.clone();
    let repaint = ctx.clone();
    match thread::Builder::new()
        .name("studio-active-creative-proposal-read".into())
        .spawn(move || {
            let result = StudioStore::open()
                .and_then(|store| store.active_proposal_set(&worker_project, &worker_composition));
            let _ = sender.send(CreativeProposalLoadMessage {
                project_id: worker_project,
                composition_id: worker_composition,
                result,
            });
            repaint.request_repaint();
        }) {
        Ok(_) => {
            state.creative_proposal_load_rx = Some(receiver);
            state.creative_proposal_load_attempted = true;
            state.creative_proposal_loading = true;
            state.creative_proposal_error = None;
        }
        Err(error) => {
            state.creative_proposal_load_attempted = true;
            state.creative_proposal_error =
                Some(format!("Impossible de lancer la lecture du lot : {error}"));
        }
    }
}

pub(super) fn proposal_row_visible(state: &EditingStudioUiState) -> bool {
    state.creative_proposal_loading
        || state.creative_proposal_error.is_some()
        || state
            .creative_proposal_set
            .as_ref()
            .is_some_and(ProposalSet::is_active)
}

pub(super) fn proposal_row_height(compact: bool) -> f32 {
    if compact { 182.0 } else { 168.0 }
}

fn common_preview_window(set: &ProposalSet) -> Option<(i64, i64)> {
    let mut ready_by_window = BTreeMap::<(i64, i64), usize>::new();
    for proposal in &set.proposals {
        let mut proposal_windows = BTreeSet::new();
        for preview in &proposal.previews {
            if preview.status == ProposalPreviewStatus::Completed {
                proposal_windows.insert((preview.start_us, preview.end_us));
            }
        }
        for window in proposal_windows {
            *ready_by_window.entry(window).or_default() += 1;
        }
    }
    ready_by_window
        .into_iter()
        .find_map(|(window, proposal_count)| (proposal_count >= 2).then_some(window))
}

fn completed_indices_for_window(set: &ProposalSet, window: (i64, i64)) -> Vec<usize> {
    set.proposals
        .iter()
        .enumerate()
        .filter_map(|(index, proposal)| {
            proposal
                .previews
                .iter()
                .any(|preview| {
                    preview.status == ProposalPreviewStatus::Completed
                        && (preview.start_us, preview.end_us) == window
                })
                .then_some(index)
        })
        .collect()
}

pub(super) fn proposal_timeline_row(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    state: &mut EditingStudioUiState,
    compact: bool,
) {
    if !proposal_row_visible(state) {
        return;
    }
    let width = ui.available_width();
    let row_height = proposal_row_height(compact);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, row_height), egui::Sense::hover());
    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("text-audio-proposal-row")
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    row.spacing_mut().item_spacing = egui::vec2(8.0, 3.0);
    let set = state
        .creative_proposal_set
        .clone()
        .filter(ProposalSet::is_active);
    let comparison_window = set.as_ref().and_then(common_preview_window);
    let comparison_indices = set
        .as_ref()
        .zip(comparison_window)
        .map(|(set, window)| completed_indices_for_window(set, window))
        .unwrap_or_default();
    let can_compare = set.as_ref().is_some_and(|set| {
        let Some(active) = workspace.composition.active.as_ref() else {
            return false;
        };
        let same_preview_context = state
            .creative_proposal_preview
            .as_ref()
            .is_some_and(|preview| preview.set_id == set.set_id);
        comparison_indices.len() >= 2
            && active.project_id == set.project_id
            && active.composition_id == set.composition_id
            && workspace.project_id == set.project_id
            && !workspace.composition.dirty
            && !workspace.composition.saving
            && !workspace.composition.loading
            && !workspace.composition.media_import_pending()
            && !workspace.composition_render.running()
            && (!workspace.composition.proposal_preview_read_only || same_preview_context)
            && set
                .proposals
                .iter()
                .all(|proposal| proposal.base_revision == active.revision)
    });
    let mut compare_clicked = false;
    row.horizontal(|ui| {
        ui.label(egui::RichText::new("PROPOSITIONS CRÉATIVES").strong());
        if state.creative_proposal_loading {
            ui.small(egui::RichText::new("Chargement…").color(TEXT_MUTED));
        } else if let Some(set) = set.as_ref() {
            ui.small(egui::RichText::new(format!("Lot {}", set.set_id)).color(TEXT_MUTED));
            if let Some((start_us, end_us)) = comparison_window {
                ui.small(
                    egui::RichText::new(format!(
                        "Fenêtre commune · {:.1}–{:.1} s",
                        start_us as f64 / 1_000_000.0,
                        end_us as f64 / 1_000_000.0
                    ))
                    .color(ACCENT),
                );
            }
        } else if let Some(error) = state.creative_proposal_error.as_deref() {
            ui.small(egui::RichText::new(error).color(ERROR));
        } else {
            ui.small(egui::RichText::new("Aucun lot actif").color(TEXT_MUTED));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            compare_clicked = ui
                .add_enabled(can_compare, egui::Button::new("Comparer"))
                .on_hover_text(
                    "Charge le rendu suivant dans le lecteur partagé; clique à nouveau pour alterner.",
                )
                .clicked();
        });
    });

    if compare_clicked
        && let Some(set) = set.as_ref()
        && !comparison_indices.is_empty()
    {
        let current_index = state
            .creative_proposal_preview
            .as_ref()
            .filter(|preview| preview.set_id == set.set_id)
            .and_then(|preview| {
                set.proposals
                    .iter()
                    .position(|proposal| proposal.proposal_id == preview.proposal_id)
            })
            .unwrap_or(state.creative_proposal_selected);
        let next_index = comparison_indices
            .iter()
            .copied()
            .find(|index| *index > current_index)
            .unwrap_or(comparison_indices[0]);
        state.creative_proposal_selected = next_index;
        if let Some(proposal) = set.proposals.get(next_index) {
            start_local_preview(ctx, set, proposal, comparison_window, workspace, state);
        }
    }

    let Some(set) = set else {
        row.label(
            egui::RichText::new(if state.creative_proposal_loading {
                "Le lot actif est en cours de lecture."
            } else {
                "Le lot de propositions n’a pas pu être chargé."
            })
            .small()
            .color(if state.creative_proposal_error.is_some() {
                ERROR
            } else {
                TEXT_MUTED
            }),
        );
        return;
    };

    if compact && width < 840.0 {
        row.horizontal(|ui| {
            for (index, variant) in ["A", "B", "C"].into_iter().enumerate() {
                ui.selectable_value(&mut state.creative_proposal_selected, index, variant);
            }
        });
        let index = state.creative_proposal_selected.min(2);
        let card_width = row.available_width();
        row.allocate_ui_with_layout(
            egui::vec2(card_width, row.available_height()),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                if let Some(proposal) = set.proposals.get(index) {
                    proposal_card(
                        ui,
                        ctx,
                        ["A", "B", "C"][index],
                        &set,
                        proposal,
                        index,
                        workspace,
                        state,
                    );
                } else {
                    ui.small(egui::RichText::new("Proposition absente du lot.").color(WARNING));
                }
            },
        );
    } else {
        let card_width = ((row.available_width() - 16.0) / 3.0).max(0.0);
        row.horizontal(|ui| {
            for (index, variant) in ["A", "B", "C"].into_iter().enumerate() {
                ui.allocate_ui_with_layout(
                    egui::vec2(card_width, ui.available_height()),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        if let Some(proposal) = set.proposals.get(index) {
                            proposal_card(
                                ui, ctx, variant, &set, proposal, index, workspace, state,
                            );
                        } else {
                            ui.small(
                                egui::RichText::new("Proposition absente du lot.").color(WARNING),
                            );
                        }
                    },
                );
            }
        });
    }
}

fn proposal_set_discard_controls(
    ui: &mut egui::Ui,
    set: &ProposalSet,
    workspace: &mut StudioWorkspace,
    state: &mut EditingStudioUiState,
) {
    let confirming = state.creative_proposal_discard_confirmation.as_deref() == Some(&set.set_id);
    let can_discard = workspace.project_id == set.project_id
        && !workspace.composition.dirty
        && !workspace.composition.saving
        && !workspace.composition.loading
        && !workspace.composition.media_import_pending()
        && !workspace.composition_render.running()
        && !workspace.composition.proposal_preview_read_only;
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(
                can_discard,
                egui::Button::new(if confirming {
                    "Confirmer l’écartement du lot"
                } else {
                    "Écarter les trois propositions"
                }),
            )
            .clicked()
        {
            if confirming {
                discard_proposal_set(set, workspace, state);
            } else {
                state.creative_proposal_discard_confirmation = Some(set.set_id.clone());
            }
        }
        if confirming {
            if ui.button("Annuler").clicked() {
                state.creative_proposal_discard_confirmation = None;
            }
            ui.small(
                egui::RichText::new("Les fichiers des aperçus seront retirés.").color(WARNING),
            );
        }
    });
}

fn proposal_card(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    variant: &str,
    set: &ProposalSet,
    proposal: &CreativeProposal,
    index: usize,
    workspace: &mut StudioWorkspace,
    state: &mut EditingStudioUiState,
) {
    let revision = workspace
        .composition
        .active
        .as_ref()
        .map(|item| item.revision)
        .unwrap_or_default();
    let (freshness, color) = if workspace.composition.dirty {
        ("À revalider · modifications locales", WARNING)
    } else if proposal.base_revision == revision {
        ("À jour", ACCENT)
    } else {
        ("Périmé · révision différente", WARNING)
    };
    let active_identity_matches = workspace.composition.active.as_ref().is_some_and(|active| {
        active.project_id == set.project_id
            && active.composition_id == set.composition_id
            && workspace.project_id == set.project_id
    });
    let preview_session = state.creative_proposal_preview.as_ref();
    let switching_preview = preview_session.is_some_and(|preview| {
        preview.project_id == set.project_id
            && preview.composition_id == set.composition_id
            && preview.set_id == set.set_id
    });
    let can_change = active_identity_matches
        && !workspace.composition.dirty
        && !workspace.composition.saving
        && !workspace.composition.loading
        && !workspace.composition.media_import_pending()
        && !workspace.composition_render.running()
        && !workspace.composition.proposal_preview_read_only
        && proposal.base_revision == revision;
    let preview_available = engine_capabilities(proposal.engine).preview_available;
    let latest_preview = proposal.previews.last();
    let playable_preview = proposal
        .previews
        .iter()
        .rev()
        .find(|preview| preview.status == ProposalPreviewStatus::Completed);
    let local_preview_active = preview_session.is_some_and(|preview| {
        preview.project_id == set.project_id
            && preview.composition_id == set.composition_id
            && preview.set_id == set.set_id
            && preview.proposal_id == proposal.proposal_id
            && proposal
                .previews
                .iter()
                .any(|artifact| artifact.run_id == preview.run_id)
    });
    let preview_ready = playable_preview.is_some();
    let can_preview = active_identity_matches
        && !workspace.composition.dirty
        && !workspace.composition.saving
        && !workspace.composition.loading
        && !workspace.composition.media_import_pending()
        && !workspace.composition_render.running()
        && (!workspace.composition.proposal_preview_read_only || switching_preview)
        && proposal.base_revision == revision
        && preview_available
        && preview_ready;
    egui::Frame::new()
        .fill(PANEL_RAISED)
        .stroke(egui::Stroke::new(
            1.0,
            if state.creative_proposal_selected == index {
                ACCENT
            } else {
                SEPARATOR
            },
        ))
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(7, 5))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.horizontal(|ui| {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(format!("{variant} · {}", proposal.label)).strong(),
                    )
                    .truncate(),
                )
                .on_hover_text(&proposal.label);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.small(proposal.engine.label());
                });
            });
            ui.add(egui::Label::new(&proposal.intention).truncate())
                .on_hover_text(&proposal.intention);
            ui.horizontal(|ui| {
                ui.small(
                    egui::RichText::new(proposal_scope_summary(
                        proposal,
                        workspace.composition.active.as_ref(),
                    ))
                    .color(TEXT_MUTED),
                );
                ui.small(
                    egui::RichText::new(format!("base rév. {}", proposal.base_revision))
                        .color(TEXT_MUTED),
                );
                ui.small(egui::RichText::new(freshness).color(color));
            });
            if let Some(preview) = latest_preview {
                let (status, status_color) = match preview.status {
                    ProposalPreviewStatus::Pending => ("En attente", TEXT_MUTED),
                    ProposalPreviewStatus::Rendering => ("Rendu en cours", ACCENT),
                    ProposalPreviewStatus::Completed => ("MP4 vérifié", ACCENT),
                    ProposalPreviewStatus::Failed => ("Échec", ERROR),
                    ProposalPreviewStatus::EngineUnavailable => ("Moteur indisponible", WARNING),
                };
                ui.small(
                    egui::RichText::new(format!(
                        "{status} · {:.1}–{:.1} s",
                        preview.start_us as f64 / 1_000_000.0,
                        preview.end_us as f64 / 1_000_000.0
                    ))
                    .color(status_color),
                );
                if let Some(error) = preview
                    .error
                    .as_deref()
                    .filter(|value| !value.trim().is_empty())
                {
                    ui.small(egui::RichText::new(error).color(ERROR).small());
                }
            } else {
                ui.small(egui::RichText::new("Aucun rendu MP4 associé.").color(TEXT_MUTED));
            }
            ui.horizontal(|ui| {
                if local_preview_active {
                    if ui.small_button("Arrêter").clicked() {
                        stop_local_preview(workspace, state);
                        ctx.request_repaint();
                    }
                } else if ui
                    .add_enabled(can_preview, egui::Button::new("Lire l’aperçu"))
                    .on_disabled_hover_text(if !preview_ready {
                        "Un rendu MP4 terminé est nécessaire pour lire cette proposition."
                    } else {
                        "La proposition ou la révision doit être à jour."
                    })
                    .clicked()
                {
                    state.creative_proposal_selected = index;
                    start_local_preview(ctx, set, proposal, None, workspace, state);
                }
                if ui
                    .add_enabled(can_change, egui::Button::new("Appliquer"))
                    .clicked()
                {
                    apply_selected_proposal(set, proposal, workspace, state);
                }
            });
        });
}

fn proposal_scope_summary(
    proposal: &CreativeProposal,
    composition: Option<&Composition>,
) -> String {
    let mut passage_ids = BTreeSet::new();
    for operation in &proposal.operations {
        let element = match operation {
            ProposalOperation::AddMotionElement { element }
            | ProposalOperation::UpdateMotionElement { element } => Some(element),
            _ => None,
        };
        if let Some(passage_id) = element.and_then(|element| element.anchor.passage_id.as_deref()) {
            passage_ids.insert(passage_id);
        }
    }
    let passages = composition
        .into_iter()
        .flat_map(|composition| composition.text_audio.passages.iter())
        .filter(|passage| passage_ids.contains(passage.passage_id.as_str()))
        .filter_map(|passage| {
            let snippet = passage
                .text
                .split_whitespace()
                .take(5)
                .collect::<Vec<_>>()
                .join(" ");
            (!snippet.is_empty()).then_some(snippet)
        })
        .collect::<Vec<_>>();
    if passages.is_empty() {
        format!("{} opérations", proposal.operations.len())
    } else {
        format!(
            "{} · {} op.",
            passages.join(" / "),
            proposal.operations.len()
        )
    }
}

fn synchronize_local_preview(
    workspace: &mut StudioWorkspace,
    state: &mut EditingStudioUiState,
    project_id: &str,
    composition_id: &str,
) {
    let Some(session) = state.creative_proposal_preview.as_ref() else {
        return;
    };
    let still_current = workspace.composition.active.as_ref().is_some_and(|active| {
        active.project_id == project_id
            && active.composition_id == composition_id
            && active.revision == session.playback_composition.revision
            && workspace.project_id == session.project_id
            && session.project_id == project_id
            && session.composition_id == composition_id
            && workspace.composition.playhead_us >= session.start_us
            && workspace.composition.playhead_us < session.end_us
    }) && state.creative_proposal_set.as_ref().is_some_and(|set| {
        set.is_active()
            && set.set_id == session.set_id
            && set.proposal(&session.proposal_id).is_some_and(|proposal| {
                proposal.previews.iter().any(|preview| {
                    preview.run_id == session.run_id
                        && preview.status == ProposalPreviewStatus::Completed
                        && preview.start_us == session.start_us
                        && preview.end_us == session.end_us
                })
            })
    });
    if !still_current {
        stop_local_preview(workspace, state);
        state.creative_proposal_notice =
            Some("Aperçu interrompu : le projet, la révision ou le reçu a changé.".into());
    }
}

fn start_local_preview(
    ctx: &egui::Context,
    expected_set: &ProposalSet,
    expected_proposal: &CreativeProposal,
    preferred_window: Option<(i64, i64)>,
    workspace: &mut StudioWorkspace,
    state: &mut EditingStudioUiState,
) {
    let Some(original) = workspace.composition.active.as_ref().cloned() else {
        state.creative_proposal_error = Some("Aucun montage actif à prévisualiser.".into());
        return;
    };
    let switching_this_preview = state
        .creative_proposal_preview
        .as_ref()
        .is_some_and(|session| {
            session.project_id == expected_set.project_id
                && session.composition_id == expected_set.composition_id
        });
    if workspace.composition.dirty
        || workspace.composition.saving
        || workspace.composition.loading
        || workspace.composition.media_import_pending()
        || workspace.composition_render.running()
        || (workspace.composition.proposal_preview_read_only && !switching_this_preview)
        || original.project_id != expected_set.project_id
        || original.composition_id != expected_set.composition_id
        || original.revision != expected_proposal.base_revision
    {
        state.creative_proposal_error = Some(
            "Le montage a changé ou une opération est en cours; recharge les propositions avant l’aperçu.".into(),
        );
        return;
    }

    let prepared = (|| -> Result<(String, i64, i64, Composition), String> {
        let store = StudioStore::open()?;
        let latest_set = store
            .active_proposal_set(&expected_set.project_id, &expected_set.composition_id)?
            .ok_or_else(|| "Ce lot n’est plus le lot actif de la composition.".to_owned())?;
        if &latest_set != expected_set {
            return Err("Le lot de propositions a changé; recharge-le avant l’aperçu.".into());
        }
        let persisted = store
            .list_compositions(&expected_set.project_id)?
            .into_iter()
            .find(|item| item.composition_id == expected_set.composition_id)
            .ok_or_else(|| "La composition enregistrée est introuvable.".to_owned())?;
        if persisted.revision != original.revision {
            return Err(
                "La révision enregistrée a changé; recharge le montage avant l’aperçu.".into(),
            );
        }
        let proposal = latest_set
            .proposal(&expected_proposal.proposal_id)
            .ok_or_else(|| "Cette variante n’existe plus dans le lot actif.".to_owned())?;
        ensure_revision_current(&original, proposal)?;
        if !engine_capabilities(proposal.engine).preview_available {
            return Err(format!(
                "L’aperçu du moteur {} n’est pas raccordé; aucun moteur de remplacement n’a été utilisé.",
                proposal.engine.label()
            ));
        }
        let preview = proposal
            .previews
            .iter()
            .rev()
            .find(|preview| {
                preview.status == ProposalPreviewStatus::Completed
                    && preferred_window
                        .is_none_or(|window| (preview.start_us, preview.end_us) == window)
            })
            .ok_or_else(|| {
                "Aucun rendu MP4 terminé ne correspond à cette proposition et à cette fenêtre."
                    .to_owned()
            })?;
        let (video_path, video_sha256) = validate_proposal_preview_receipt(
            &store,
            &latest_set,
            proposal,
            preview,
            original.revision,
        )?;
        let playback_composition =
            proposal_playback_composition(&original, proposal, preview, video_path, video_sha256);
        Ok((
            preview.run_id.clone(),
            preview.start_us,
            preview.end_us,
            playback_composition,
        ))
    })();

    match prepared {
        Ok((run_id, start_us, end_us, playback_composition)) => {
            if switching_this_preview {
                state.creative_proposal_preview = None;
            }
            if workspace.composition.playhead_us < start_us
                || workspace.composition.playhead_us >= end_us
            {
                workspace.composition.playhead_us = start_us;
            }
            state.creative_proposal_preview = Some(CreativeProposalPreviewSession {
                project_id: expected_set.project_id.clone(),
                composition_id: expected_set.composition_id.clone(),
                set_id: expected_set.set_id.clone(),
                proposal_id: expected_proposal.proposal_id.clone(),
                run_id,
                start_us,
                end_us,
                playback_composition,
            });
            workspace.composition.proposal_preview_read_only = true;
            workspace.is_playing = true;
            state.creative_proposal_error = None;
            state.creative_proposal_notice = Some(format!(
                "Rendu vérifié « {} » chargé dans l’aperçu partagé; le montage reste inchangé.",
                expected_proposal.label
            ));
            ctx.request_repaint();
        }
        Err(error) => state.creative_proposal_error = Some(error),
    }
}

fn stop_local_preview(workspace: &mut StudioWorkspace, state: &mut EditingStudioUiState) {
    if state.creative_proposal_preview.take().is_none() {
        return;
    }
    workspace.composition.proposal_preview_read_only = false;
    workspace.is_playing = false;
    state.creative_proposal_notice =
        Some("Aperçu arrêté; le montage actif est resté intact.".into());
}

fn validate_proposal_preview_receipt(
    store: &StudioStore,
    set: &ProposalSet,
    proposal: &CreativeProposal,
    preview: &ProposalPreview,
    revision: u64,
) -> Result<(std::path::PathBuf, String), String> {
    if preview.start_us < 0 || preview.end_us <= preview.start_us {
        return Err("La plage du rendu MP4 est invalide.".into());
    }
    let (video_path, report_path) =
        store.proposal_preview_artifacts(&set.project_id, &set.composition_id, &preview.run_id)?;
    let report_metadata = std::fs::metadata(&report_path)
        .map_err(|error| format!("Le reçu du rendu est inaccessible : {error}"))?;
    if report_metadata.len() > 256 * 1024 {
        return Err("Le reçu du rendu dépasse la taille autorisée.".into());
    }
    let report: serde_json::Value = serde_json::from_slice(
        &std::fs::read(&report_path)
            .map_err(|error| format!("Le reçu du rendu est illisible : {error}"))?,
    )
    .map_err(|error| format!("Le reçu du rendu est invalide : {error}"))?;
    let expected_version = match proposal.engine {
        CompositionRenderEngine::PixiWebcodecs => "8.19.0",
        CompositionRenderEngine::Hyperframes => "0.8.41",
    };
    let reported_video = report["renderedVideo"]["path"]
        .as_str()
        .map(std::path::PathBuf::from)
        .ok_or_else(|| "Le reçu ne déclare pas le chemin MP4.".to_owned())?
        .canonicalize()
        .map_err(|error| format!("Le MP4 déclaré dans le reçu est inaccessible : {error}"))?;
    let expected_video = video_path
        .canonicalize()
        .map_err(|error| format!("Le MP4 du rendu est inaccessible : {error}"))?;
    let sha256 = report["renderedVideo"]["sha256"]
        .as_str()
        .filter(|hash| hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .ok_or_else(|| "Le reçu ne contient pas une empreinte SHA-256 valide.".to_owned())?
        .to_owned();
    if report["status"] != "completed"
        || report["runId"] != preview.run_id
        || report["projectId"] != set.project_id
        || report["compositionId"] != set.composition_id
        || report["compositionRevision"].as_u64() != Some(revision)
        || report["engine"]["id"] != proposal.engine.as_str()
        || !report["engine"]["version"]
            .as_str()
            .is_some_and(|version| version.contains(expected_version))
        || reported_video != expected_video
        || report["requestedRange"]["startUs"].as_i64() != Some(preview.start_us)
        || report["requestedRange"]["endUs"].as_i64() != Some(preview.end_us)
    {
        return Err(
            "Le reçu ne correspond pas au projet, à la révision, au moteur ou à la plage du rendu demandé."
                .into(),
        );
    }
    Ok((video_path, sha256))
}

fn proposal_playback_composition(
    original: &Composition,
    proposal: &CreativeProposal,
    preview: &ProposalPreview,
    video_path: std::path::PathBuf,
    sha256: String,
) -> Composition {
    let duration_us = preview.end_us.saturating_sub(preview.start_us);
    let mut composition = Composition::blank(
        &original.project_id,
        &format!("Aperçu — {}", proposal.label),
    );
    composition.composition_id = format!("proposal-preview-{}", preview.run_id);
    composition.revision = original.revision;
    composition.width = original.width;
    composition.height = original.height;
    composition.fps_num = original.fps_num;
    composition.fps_den = original.fps_den;
    composition.render_engine = proposal.engine;
    composition.updated_at_ms = original.updated_at_ms;
    let asset_id = format!("proposal-preview-{}", preview.run_id);
    composition.assets.push(CompositionAsset {
        asset_id: asset_id.clone(),
        kind: CompositionAssetKind::Video,
        name: format!("Aperçu — {}", proposal.label),
        path: video_path.to_string_lossy().into_owned(),
        sha256,
        duration_us,
        width: original.width,
        height: original.height,
        fps_num: original.fps_num,
        fps_den: original.fps_den,
        waveform_path: None,
    });
    composition.video_clips.push(VideoClip {
        clip_id: format!("proposal-preview-{}", preview.run_id),
        asset_id,
        track_id: "track-1".into(),
        start_us: preview.start_us,
        source_in_us: 0,
        duration_us,
    });
    composition
}

fn apply_selected_proposal(
    expected_set: &ProposalSet,
    proposal: &CreativeProposal,
    workspace: &mut StudioWorkspace,
    state: &mut EditingStudioUiState,
) {
    let Some((project_id, composition_id, revision)) =
        workspace.composition.active.as_ref().map(|active| {
            (
                active.project_id.clone(),
                active.composition_id.clone(),
                active.revision,
            )
        })
    else {
        state.creative_proposal_error = Some("Aucun montage actif à modifier.".into());
        return;
    };
    if workspace.composition.dirty
        || workspace.composition.saving
        || workspace.composition.loading
        || workspace.composition.media_import_pending()
        || workspace.composition_render.running()
        || workspace.composition.proposal_preview_read_only
        || workspace.project_id != expected_set.project_id
        || project_id != expected_set.project_id
        || composition_id != expected_set.composition_id
        || revision != proposal.base_revision
    {
        state.creative_proposal_error = Some(
            "Application refusée : le montage n’est plus propre ou la révision a changé.".into(),
        );
        return;
    }

    let result = (|| -> Result<crate::editing_studio::AppliedProposal, String> {
        let mut store = StudioStore::open()?;
        let latest_set = store
            .active_proposal_set(&expected_set.project_id, &expected_set.composition_id)?
            .ok_or_else(|| "Ce lot n’est plus le lot actif de la composition.".to_owned())?;
        if &latest_set != expected_set {
            return Err(
                "Le lot de propositions a changé; recharge-le avant de l’appliquer.".into(),
            );
        }
        let persisted = store
            .list_compositions(&expected_set.project_id)?
            .into_iter()
            .find(|item| item.composition_id == expected_set.composition_id)
            .ok_or_else(|| "La composition enregistrée est introuvable.".to_owned())?;
        if persisted.revision != revision {
            return Err(
                "La révision enregistrée a changé; recharge le montage avant application.".into(),
            );
        }
        store.apply_proposal(&expected_set.set_id, &proposal.proposal_id)
    })();

    match result {
        Ok(applied) => {
            let label = proposal.label.clone();
            workspace.composition.set_active(applied.composition, false);
            state.creative_proposal_set = Some(applied.set);
            state.creative_proposal_error = None;
            state.creative_proposal_notice = Some(format!(
                "« {label} » appliquée et enregistrée dans le montage."
            ));
            state.creative_proposal_discard_confirmation = None;
        }
        Err(error) if is_post_commit_cleanup_error(&error) => {
            refresh_after_committed_proposal_mutation(&error, expected_set, workspace, state);
        }
        Err(error) => state.creative_proposal_error = Some(error),
    }
}

fn discard_proposal_set(
    expected_set: &ProposalSet,
    workspace: &mut StudioWorkspace,
    state: &mut EditingStudioUiState,
) {
    let result = (|| -> Result<(), String> {
        let mut store = StudioStore::open()?;
        let latest_set = store
            .active_proposal_set(&expected_set.project_id, &expected_set.composition_id)?
            .ok_or_else(|| "Ce lot n’est plus le lot actif de la composition.".to_owned())?;
        if &latest_set != expected_set {
            return Err("Le lot a changé; actualise-le avant de l’écarter.".into());
        }
        store.discard_proposal_set(&expected_set.set_id)?;
        Ok(())
    })();
    match result {
        Ok(()) => {
            state.creative_proposal_set = None;
            state.creative_proposal_loaded = true;
            state.creative_proposal_error = None;
            state.creative_proposal_notice = Some(
                "Lot écarté; les fichiers d’aperçu suivent le nettoyage vérifié du Studio.".into(),
            );
            state.creative_proposal_discard_confirmation = None;
        }
        Err(error) if is_post_commit_cleanup_error(&error) => {
            refresh_after_committed_proposal_mutation(&error, expected_set, workspace, state);
        }
        Err(error) => state.creative_proposal_error = Some(error),
    }
}

fn is_post_commit_cleanup_error(error: &str) -> bool {
    error.starts_with(
        "La variante et sa composition sont appliquées dans SQLite, mais le nettoyage différé reste à reprendre :",
    ) || error.starts_with(
        "Le lot est écarté dans SQLite, mais le nettoyage différé reste à reprendre :",
    )
}

fn refresh_after_committed_proposal_mutation(
    committed_error: &str,
    expected_set: &ProposalSet,
    workspace: &mut StudioWorkspace,
    state: &mut EditingStudioUiState,
) {
    let refreshed = (|| -> Result<_, String> {
        let store = StudioStore::open()?;
        let composition = store
            .list_compositions(&expected_set.project_id)?
            .into_iter()
            .find(|item| item.composition_id == expected_set.composition_id)
            .ok_or_else(|| {
                "La composition enregistrée est introuvable après le commit.".to_owned()
            })?;
        let proposal_set = match store
            .active_proposal_set(&expected_set.project_id, &expected_set.composition_id)?
        {
            Some(active) => Some(active),
            None => store.load_proposal_set(&expected_set.set_id)?,
        }
        .filter(|set| {
            set.project_id == expected_set.project_id
                && set.composition_id == expected_set.composition_id
        });
        Ok((composition, proposal_set))
    })();

    state.creative_proposal_discard_confirmation = None;
    state.creative_proposal_load_rx = None;
    state.creative_proposal_loading = false;
    match refreshed {
        Ok((composition, proposal_set)) => {
            install_committed_proposal_snapshot(
                composition,
                proposal_set,
                committed_error,
                workspace,
                state,
            );
        }
        Err(refresh_error) => {
            state.creative_proposal_set = None;
            state.creative_proposal_loaded = false;
            state.creative_proposal_load_attempted = true;
            state.creative_proposal_error = Some(format!(
                "{committed_error}; relecture de la composition et du lot impossible : {refresh_error}"
            ));
        }
    }
}

fn install_committed_proposal_snapshot(
    composition: crate::editing_studio::Composition,
    proposal_set: Option<ProposalSet>,
    committed_error: &str,
    workspace: &mut StudioWorkspace,
    state: &mut EditingStudioUiState,
) {
    workspace.composition.set_active(composition, false);
    state.creative_proposal_set = proposal_set;
    state.creative_proposal_loaded = true;
    state.creative_proposal_load_attempted = true;
    state.creative_proposal_error = Some(committed_error.to_owned());
}

fn anchor_label(kind: MotionAnchorKind) -> &'static str {
    match kind {
        MotionAnchorKind::Clip => "Ancré au clip",
        MotionAnchorKind::Passage => "Ancré au passage",
        MotionAnchorKind::Token => "Ancré au mot",
        MotionAnchorKind::Time => "Ancré au temps",
    }
}

#[cfg(test)]
mod tests {
    use super::{
        EditingStudioUiState, common_preview_window, completed_indices_for_window,
        install_committed_proposal_snapshot, is_post_commit_cleanup_error,
        proposal_playback_composition,
    };
    use crate::editing_studio::{
        Composition, CompositionRenderEngine, CreativeProposal, PROPOSALS_SCHEMA_VERSION,
        ProposalPreview, ProposalPreviewStatus, ProposalSet, ProposalSetStatus,
        Workspace as StudioWorkspace,
    };

    #[test]
    fn proposal_preview_uses_a_temporary_single_clip_manifest_and_keeps_the_source_unchanged() {
        let original = Composition::blank("project", "Montage d’origine");
        let source_before = original.clone();
        let proposal = CreativeProposal {
            proposal_id: "proposal-a".into(),
            label: "Titre animé".into(),
            engine: CompositionRenderEngine::Hyperframes,
            intention: "Faire ressortir le résultat".into(),
            explanation: "Rythme court et clair".into(),
            base_revision: original.revision,
            operations: Vec::new(),
            previews: Vec::new(),
        };
        let preview = ProposalPreview {
            run_id: "run-1".into(),
            status: ProposalPreviewStatus::Completed,
            start_us: 2_000_000,
            end_us: 10_000_000,
            error: None,
        };

        let playback = proposal_playback_composition(
            &original,
            &proposal,
            &preview,
            std::path::PathBuf::from("C:/Desktop/editing-studio/preview.mp4"),
            "a".repeat(64),
        );

        assert_eq!(original, source_before);
        assert_eq!(playback.project_id, original.project_id);
        assert_eq!(playback.render_engine, CompositionRenderEngine::Hyperframes);
        assert_eq!(playback.video_clips.len(), 1);
        assert_eq!(playback.video_clips[0].start_us, preview.start_us);
        assert_eq!(playback.video_clips[0].source_in_us, 0);
        assert_eq!(playback.video_clips[0].duration_us, 8_000_000);
        assert_eq!(playback.duration_us(), preview.end_us);
        assert!(playback.text_clips.is_empty());
        assert!(playback.audio_clips.is_empty());
        assert!(playback.text_audio.motion_elements.is_empty());
    }

    #[test]
    fn only_explicit_post_commit_cleanup_errors_trigger_a_snapshot_reload() {
        assert!(is_post_commit_cleanup_error(
            "La variante et sa composition sont appliquées dans SQLite, mais le nettoyage différé reste à reprendre : reçu absent."
        ));
        assert!(is_post_commit_cleanup_error(
            "Le lot est écarté dans SQLite, mais le nettoyage différé reste à reprendre : permission refusée."
        ));
        assert!(!is_post_commit_cleanup_error(
            "La composition a changé ailleurs. Recharge-la avant de continuer."
        ));
    }

    #[test]
    fn committed_reload_installs_the_persisted_composition_and_set_and_keeps_the_warning() {
        let composition = Composition::blank("project", "Montage validé");
        let set = ProposalSet {
            schema_version: PROPOSALS_SCHEMA_VERSION,
            set_id: "set-applied".into(),
            project_id: composition.project_id.clone(),
            composition_id: composition.composition_id.clone(),
            created_at_ms: 1,
            proposals: Vec::new(),
            status: ProposalSetStatus::Applied {
                proposal_id: "proposal-a".into(),
            },
        };
        let mut workspace = StudioWorkspace::default();
        let mut state = EditingStudioUiState::default();
        let warning = "La variante et sa composition sont appliquées dans SQLite, mais le nettoyage reste à reprendre.";

        install_committed_proposal_snapshot(
            composition.clone(),
            Some(set),
            warning,
            &mut workspace,
            &mut state,
        );

        assert_eq!(workspace.composition.active.as_ref(), Some(&composition));
        assert_eq!(
            state.creative_proposal_set.as_ref().unwrap().set_id,
            "set-applied"
        );
        assert!(matches!(
            &state.creative_proposal_set.as_ref().unwrap().status,
            ProposalSetStatus::Applied { proposal_id } if proposal_id == "proposal-a"
        ));
        assert_eq!(state.creative_proposal_error.as_deref(), Some(warning));
        assert!(state.creative_proposal_loaded);
        assert!(state.creative_proposal_load_attempted);
    }

    #[test]
    fn compare_uses_only_completed_previews_with_a_shared_window() {
        let preview = |run_id: &str, status| ProposalPreview {
            run_id: run_id.into(),
            status,
            start_us: 0,
            end_us: 8_000_000,
            error: None,
        };
        let proposal = |proposal_id: &str, previews| CreativeProposal {
            proposal_id: proposal_id.into(),
            label: proposal_id.into(),
            engine: CompositionRenderEngine::PixiWebcodecs,
            intention: "Fixture de comparaison".into(),
            explanation: "Fixture synthétique".into(),
            base_revision: 1,
            operations: Vec::new(),
            previews,
        };
        let set = ProposalSet {
            schema_version: PROPOSALS_SCHEMA_VERSION,
            set_id: "set-compare".into(),
            project_id: "project".into(),
            composition_id: "composition".into(),
            created_at_ms: 1,
            proposals: vec![
                proposal(
                    "a",
                    vec![preview("run-a", ProposalPreviewStatus::Completed)],
                ),
                proposal(
                    "b",
                    vec![preview("run-b", ProposalPreviewStatus::Completed)],
                ),
                proposal(
                    "c",
                    vec![preview("run-c", ProposalPreviewStatus::Rendering)],
                ),
            ],
            status: ProposalSetStatus::Active,
        };

        let window = common_preview_window(&set).unwrap();
        assert_eq!(window, (0, 8_000_000));
        assert_eq!(completed_indices_for_window(&set, window), vec![0, 1]);

        let mut disjoint = set;
        disjoint.proposals[1].previews[0].start_us = 8_000_000;
        disjoint.proposals[1].previews[0].end_us = 16_000_000;
        assert_eq!(common_preview_window(&disjoint), None);
    }
}
