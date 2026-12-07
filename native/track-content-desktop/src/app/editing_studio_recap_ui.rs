//! Fenêtre native du générateur de teaser du Studio de montage.
//!
//! Le teaser se fabrique entièrement dans l'application : le style est calculé depuis la
//! composition active, cuit par le moteur HyperFrames, puis inséré comme un seul clip
//! annulable. Aucun brouillon CapCut n'est écrit et l'utilisateur ne quitte jamais le montage.

use std::{
    collections::HashSet,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender, TryRecvError},
    },
    thread,
};

use crate::editing_studio::{
    Composition, CompositionEditorState, PreparedRecapClip, RECAP_TRACK_NAME, RecapClipReceipt,
    RecapPlacement, RecapScope, RecapStyle, RecapWorkspace, RECAP_DURATIONS_US, RECAP_MIN_SOURCES,
    TimelineRecapConfig, collect_recap_sources, extract_recap_frames, import_recap_media,
    plan_recap_shots, render_recap,
};

use super::{editing_studio_theme as theme, egui};

/// Ce que promet chaque style, en une ligne, pour la carte de la modale.
pub(super) fn style_intent(style: RecapStyle) -> &'static str {
    match style {
        RecapStyle::FlashZapping => {
            "Plein écran, coupes brutales, léger punch-in alterné · jusqu’à 12 plans"
        }
        RecapStyle::FilmstripSlide => {
            "Bande horizontale qui défile à travers ses perforures · jusqu’à 8 plans"
        }
        RecapStyle::GridMosaic => {
            "Grille qui s’allume en rythme puis zoome sur la cellule centrale · jusqu’à 9 plans"
        }
        RecapStyle::InvestigationCards => {
            "Tirages inclinés qui tombent sur fond sombre, flash final · jusqu’à 6 plans"
        }
    }
}

/// Nombre de rushs visibles que le périmètre choisi peut fournir, ou la raison du refus.
pub(super) fn recap_source_count(
    composition: &Composition,
    config: &TimelineRecapConfig,
    selected_clip_ids: &HashSet<String>,
) -> Result<usize, String> {
    Ok(collect_recap_sources(composition, &config.scope, selected_clip_ids)?.len())
}

/// Le menu « + » ne propose le teaser que quand la timeline visible peut en fournir un.
pub(super) fn recap_can_open_from_timeline(
    editor: &CompositionEditorState,
    state: &RecapUiState,
) -> bool {
    if state.running() {
        return false;
    }
    let Some(composition) = editor.active.as_ref() else {
        return false;
    };
    // Le périmètre par défaut est la timeline visible tout entière.
    let probe = RecapUiState::default().config();
    recap_source_count(composition, &probe, &editor.selected_clip_ids)
        .is_ok_and(|count| count >= RECAP_MIN_SOURCES)
}

/// Message envoyé par le fil de rendu : une ligne d'avancement, puis le résultat final.
#[allow(clippy::large_enum_variant)]
enum RecapWorkerMessage {
    Progress(String),
    Finished(Result<PreparedRecapClip, String>),
}

/// Tout ce que le fil de rendu doit connaître, figé au moment du clic.
struct RecapRenderRequest {
    source: Composition,
    workspace: RecapWorkspace,
    config: TimelineRecapConfig,
    selected_clip_ids: HashSet<String>,
    project_id: String,
    composition_id: String,
    edit_revision: u64,
    replaces_clip_id: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RecapScopeChoice {
    AllVisibleTracks,
    SelectedClips,
    SpecificTrack,
}

pub(super) struct RecapUiState {
    pub(super) open: bool,
    project_id: String,
    composition_id: String,
    edit_revision: u64,
    style: RecapStyle,
    duration_us: i64,
    include_sfx: bool,
    placement: RecapPlacement,
    scope_choice: RecapScopeChoice,
    scope_track_id: String,
    /// Teaser que ce rendu remplace, quand l'utilisateur refait une recette existante.
    replaces_clip_id: Option<String>,
    receiver: Option<Receiver<RecapWorkerMessage>>,
    cancel: Option<Arc<AtomicBool>>,
    status: Option<String>,
    workspace: Option<RecapWorkspace>,
    error: Option<String>,
    notice: Option<String>,
}

impl RecapUiState {
    /// Feedback surfaced to `desktop status` without exposing the whole UI state.
    pub(super) fn agent_feedback(&self) -> (Option<&str>, Option<&str>) {
        (self.error.as_deref(), self.notice.as_deref())
    }
}

impl Default for RecapUiState {
    fn default() -> Self {
        Self {
            open: false,
            project_id: String::new(),
            composition_id: String::new(),
            edit_revision: 0,
            style: RecapStyle::FlashZapping,
            duration_us: 3_000_000,
            include_sfx: true,
            placement: RecapPlacement::Playhead,
            scope_choice: RecapScopeChoice::AllVisibleTracks,
            scope_track_id: String::new(),
            replaces_clip_id: None,
            receiver: None,
            cancel: None,
            status: None,
            workspace: None,
            error: None,
            notice: None,
        }
    }
}

impl RecapUiState {
    pub(super) fn running(&self) -> bool {
        self.receiver.is_some()
    }

    fn config(&self) -> TimelineRecapConfig {
        let scope = match self.scope_choice {
            RecapScopeChoice::AllVisibleTracks => RecapScope::AllVisibleTracks,
            RecapScopeChoice::SelectedClips => RecapScope::SelectedClipsOnly,
            RecapScopeChoice::SpecificTrack => RecapScope::SpecificTrack {
                track_id: self.scope_track_id.clone(),
            },
        };
        TimelineRecapConfig {
            scope,
            style: self.style,
            duration_us: self.duration_us,
            include_sfx: self.include_sfx,
            // Un remplacement se pose toujours là où jouait le teaser qu'il reprend.
            placement: if self.replaces_clip_id.is_some() {
                RecapPlacement::CompositionStart
            } else {
                self.placement
            },
        }
    }

    fn reset_for(&mut self, composition: &Composition) {
        self.project_id.clone_from(&composition.project_id);
        self.composition_id.clone_from(&composition.composition_id);
        self.error = None;
        self.notice = None;
        self.status = None;
    }
}

/// Ouvre la fenêtre pour un nouveau teaser, avec le périmètre qui vient d'être choisi.
pub(super) fn open_recap_generator(
    state: &mut RecapUiState,
    editor: &CompositionEditorState,
    scope: RecapScope,
) {
    let Some(composition) = editor.active.as_ref() else {
        return;
    };
    let context_changed =
        state.project_id != composition.project_id || state.composition_id != composition.composition_id;
    if context_changed {
        if state.running() {
            state.error = Some(
                "Un teaser est en cours de rendu pour un autre montage ; attends sa fin pour ouvrir celui-ci."
                    .to_owned(),
            );
            return;
        }
        *state = RecapUiState::default();
        state.reset_for(composition);
    }
    apply_scope(state, scope);
    state.replaces_clip_id = None;
    state.edit_revision = editor.edit_revision();
    state.open = true;
}

/// Ouvre la fenêtre sur la recette d'un teaser déjà inséré, pour la refaire ailleurs.
/// `style` force un style différent ; `None` rejoue la recette à l'identique.
pub(super) fn open_recap_recipe(
    state: &mut RecapUiState,
    editor: &CompositionEditorState,
    clip_id: &str,
    style: Option<RecapStyle>,
) {
    let Some(composition) = editor.active.as_ref() else {
        return;
    };
    let Some(recipe) = composition.teaser_recipes.get(clip_id) else {
        return;
    };
    if state.running() {
        return;
    }
    state.reset_for(composition);
    state.style = style.unwrap_or(recipe.config.style);
    state.duration_us = recipe.config.duration_us;
    state.include_sfx = recipe.config.include_sfx;
    state.placement = recipe.config.placement;
    apply_scope(state, recipe.config.scope.clone());
    state.replaces_clip_id = Some(clip_id.to_owned());
    state.edit_revision = editor.edit_revision();
    state.open = true;
}

fn apply_scope(state: &mut RecapUiState, scope: RecapScope) {
    state.scope_choice = match scope {
        RecapScope::AllVisibleTracks => RecapScopeChoice::AllVisibleTracks,
        RecapScope::SelectedClipsOnly => RecapScopeChoice::SelectedClips,
        RecapScope::SpecificTrack { track_id } => {
            state.scope_track_id = track_id;
            RecapScopeChoice::SpecificTrack
        }
    };
}

/// Action de l'inspecteur en sélection multiple.
pub(super) fn recap_selection_button(
    ui: &mut egui::Ui,
    editor: &CompositionEditorState,
    state: &mut RecapUiState,
    selected_count: usize,
) {
    let ready = selected_count >= RECAP_MIN_SOURCES
        && editor.active.is_some()
        && !editor.read_only()
        && !state.running();
    let response = ui
        .add_enabled(
            ready,
            egui::Button::new(format!(
                "Générer un teaser à partir de ces {selected_count} rushs"
            )),
        )
        .on_disabled_hover_text(if state.running() {
            "Attends la fin du teaser en cours."
        } else if selected_count < RECAP_MIN_SOURCES {
            "Un teaser demande au moins trois rushs visibles sélectionnés."
        } else {
            "Le montage est en lecture seule."
        });
    if response.clicked() {
        open_recap_generator(state, editor, RecapScope::SelectedClipsOnly);
    }
}

/// Carte de recette dans l'inspecteur : le clip inséré reste rééditable.
pub(super) fn recap_recipe_inspector(
    ui: &mut egui::Ui,
    editor: &CompositionEditorState,
    state: &mut RecapUiState,
    clip_id: &str,
) {
    let Some(recipe) = editor.recap_recipe_for_clip(clip_id) else {
        return;
    };
    ui.add_space(6.0);
    ui.separator();
    section_label(ui, "TEASER NATIF");
    ui.label(
        egui::RichText::new(format!(
            "{} · {} s · {} plans",
            recipe.config.style.label(),
            recipe.config.duration_us / 1_000_000,
            recipe.shot_count
        ))
        .color(theme::TEXT()),
    );
    ui.label(
        egui::RichText::new(if recipe.config.include_sfx {
            "Bruitages intégrés"
        } else {
            "Sans bruitages"
        })
        .small()
        .color(theme::TEXT_MUTED()),
    );
    let busy = state.running();
    ui.horizontal(|ui| {
        if ui
            .add_enabled(!busy, egui::Button::new("Regénérer"))
            .on_disabled_hover_text("Attends la fin du teaser en cours.")
            .clicked()
        {
            open_recap_recipe(state, editor, clip_id, None);
        }
        if ui
            .add_enabled(!busy, egui::Button::new("Changer de style"))
            .on_disabled_hover_text("Attends la fin du teaser en cours.")
            .clicked()
        {
            let next = RecapStyle::ALL
                .iter()
                .position(|style| *style == recipe.config.style)
                .map_or(RecapStyle::FlashZapping, |index| {
                    RecapStyle::ALL[(index + 1) % RecapStyle::ALL.len()]
                });
            open_recap_recipe(state, editor, clip_id, Some(next));
        }
    });
}

pub(super) fn recap_panel_ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    editor: &mut CompositionEditorState,
    state: &mut RecapUiState,
) {
    poll_recap_worker(ctx, editor, state);
    if editor.active.is_none() {
        ui.label(
            egui::RichText::new("Charge une composition pour préparer le teaser.")
                .color(theme::TEXT_MUTED()),
        );
        return;
    }
    ui.label(
        egui::RichText::new("Configure et insère un teaser ou récapitulatif animé.")
            .small()
            .color(theme::TEXT_MUTED()),
    );
    ui.add_space(8.0);
    let ready = !state.running() && !editor.read_only();
    if ui
        .add_enabled(ready, egui::Button::new("Ouvrir le configurateur de teaser"))
        .clicked()
    {
        open_recap_generator(state, editor, RecapScope::AllVisibleTracks);
    }
    if let Some(error) = state.error.as_deref() {
        ui.add_space(4.0);
        ui.colored_label(theme::ERROR(), error);
    }
}

pub(super) fn show_recap_modal(
    ctx: &egui::Context,
    editor: &mut CompositionEditorState,
    state: &mut RecapUiState,
) {
    poll_recap_worker(ctx, editor, state);
    if !state.open {
        return;
    }
    let Some(composition) = editor.active.as_ref().cloned() else {
        state.error = Some("Aucun montage actif ne peut recevoir de teaser.".into());
        state.open = false;
        return;
    };
    if composition.project_id != state.project_id
        || composition.composition_id != state.composition_id
    {
        state.error = Some(
            "Le projet ou le montage actif a changé. Ferme la fenêtre puis rouvre-la depuis la composition voulue."
                .into(),
        );
        state.open = false;
        return;
    }
    let selected_ids = &editor.selected_clip_ids;
    let config = state.config();
    let sources = recap_source_count(&composition, &config, selected_ids);
    let viewport = ctx.content_rect().size();
    let modal_width = (viewport.x - 48.0).clamp(660.0, 980.0);
    let modal_height = (viewport.y - 48.0).clamp(520.0, 720.0);

    egui::Modal::new(egui::Id::new("studio-recap-generator-modal"))
        .backdrop_color(theme::BACKDROP())
        .frame(
            egui::Frame::new()
                .fill(theme::PANEL())
                .stroke(egui::Stroke::new(1.0, theme::SEPARATOR()))
                .corner_radius(egui::CornerRadius::same(10))
                .inner_margin(egui::Margin::same(18)),
        )
        .show(ctx, |ui| {
            ui.set_width(modal_width);
            ui.set_max_height(modal_height);
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.heading(
                            egui::RichText::new(if state.replaces_clip_id.is_some() {
                                "REFAIRE CE TEASER"
                            } else {
                                "TEASER / RÉCAPITULATIF ANIMÉ"
                            })
                            .size(18.0)
                            .strong()
                            .color(theme::TEXT()),
                        );
                        ui.label(
                            egui::RichText::new(format!(
                                "Studio de montage · {}",
                                composition.name
                            ))
                            .small()
                            .color(theme::TEXT_MUTED()),
                        );
                    });
                    ui.with_layout(
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            if ui
                                .add_enabled(!state.running(), egui::Button::new("Fermer"))
                                .clicked()
                            {
                                close_recap_modal(state);
                            }
                        },
                    );
                });
                ui.add_space(8.0);
                egui::ScrollArea::vertical()
                    .id_salt("studio-recap-modal-scroll")
                    .auto_shrink([false, false])
                    .max_height((modal_height - 180.0).max(280.0))
                    .show(ui, |ui| {
                        source_section(ui, state, &composition, sources.as_ref());
                        ui.add_space(10.0);
                        style_section(ui, state);
                        ui.add_space(10.0);
                        rhythm_section(ui, state);
                        ui.add_space(10.0);
                        destination_section(ui, state, &composition);
                    });
                ui.add_space(7.0);
                if let Some(error) = state.error.as_deref() {
                    ui.colored_label(theme::ERROR(), error);
                }
                if let Some(notice) = state.notice.as_deref() {
                    ui.colored_label(theme::ACCENT(), notice);
                }
                if let Some(status) = state.status.as_deref() {
                    ui.colored_label(theme::TEXT_MUTED(), status);
                }
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Insertion en une opération · Annuler avec Ctrl+Z")
                            .small()
                            .color(theme::TEXT_MUTED()),
                    );
                    ui.with_layout(
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            if state.running()
                                && ui
                                    .add_enabled(
                                        state.cancel.is_some(),
                                        egui::Button::new("Arrêter le rendu"),
                                    )
                                    .clicked()
                            {
                                request_recap_cancellation(state);
                            }
                            let enough_sources = sources
                                .as_ref()
                                .is_ok_and(|count| *count >= RECAP_MIN_SOURCES);
                            let can_render = editor.edit_revision() == state.edit_revision
                                && enough_sources
                                && config.validate().is_ok()
                                && !state.running()
                                && !editor.read_only()
                                && !editor.media_import_pending();
                            let label = if state.running() {
                                "Rendu en cours…"
                            } else {
                                "GÉNÉRER ET INSÉRER SUR LA TIMELINE"
                            };
                            let button = ui.add_enabled(
                                can_render,
                                egui::Button::new(
                                    egui::RichText::new(label)
                                        .strong()
                                        .color(theme::ON_ACCENT()),
                                )
                                .fill(theme::ACCENT())
                                .stroke(egui::Stroke::NONE),
                            );
                            let button = if let Ok(count) = sources.as_ref() {
                                button.on_hover_text(format!(
                                    "{count} rushs · {} · {} s",
                                    state.style.label(),
                                    state.duration_us / 1_000_000
                                ))
                            } else {
                                button
                            };
                            if can_render && button.clicked() {
                                start_recap_render(state, editor, &composition, ctx);
                            }
                            if ui
                                .add_enabled(!state.running(), egui::Button::new("Annuler"))
                                .clicked()
                            {
                                close_recap_modal(state);
                            }
                        },
                    );
                });
            });
        });
}

fn close_recap_modal(state: &mut RecapUiState) {
    state.open = false;
    state.replaces_clip_id = None;
    if !state.running() {
        discard_recap_intermediates(state);
    }
}

fn request_recap_cancellation(state: &mut RecapUiState) {
    if let Some(cancel) = state.cancel.as_ref() {
        cancel.store(true, Ordering::SeqCst);
        state.status = Some("Arrêt du rendu demandé…".to_owned());
    }
}

fn discard_recap_intermediates(state: &mut RecapUiState) {
    if let Some(workspace) = state.workspace.take() {
        let _ = workspace.discard_intermediate_media();
    }
}

/// Le rendu n'a rien posé sur le montage : le dossier du teaser, manifeste et rapport
/// compris, ne prouve plus rien et serait une fuite.
fn discard_recap_workspace(state: &mut RecapUiState) {
    if let Some(workspace) = state.workspace.take() {
        let _ = workspace.discard();
    }
}

/// Ce que la fenêtre affiche quand le teaser est posé sur la timeline.
fn receipt_notice(receipt: &RecapClipReceipt) -> String {
    format!(
        "Teaser « {} » · {} s inséré sur la piste {RECAP_TRACK_NAME} · annulation avec Ctrl+Z.",
        receipt.style.label(),
        receipt.duration_us / 1_000_000
    )
}

fn poll_recap_worker(
    ctx: &egui::Context,
    editor: &mut CompositionEditorState,
    state: &mut RecapUiState,
) {
    let Some(receiver) = state.receiver.as_ref() else {
        return;
    };
    match receiver.try_recv() {
        Ok(RecapWorkerMessage::Progress(line)) => {
            state.status = Some(line);
            ctx.request_repaint();
        }
        Ok(RecapWorkerMessage::Finished(result)) => {
            state.receiver = None;
            state.cancel = None;
            state.status = None;
            match result.and_then(|prepared| editor.apply_recap_clip(prepared)) {
                Ok(receipt) => {
                    state.notice = Some(receipt_notice(&receipt));
                    state.error = None;
                    state.open = false;
                    state.replaces_clip_id = None;
                    discard_recap_intermediates(state);
                }
                Err(error) => {
                    state.error = Some(error);
                    discard_recap_workspace(state);
                }
            }
            ctx.request_repaint();
        }
        Err(TryRecvError::Disconnected) => {
            state.receiver = None;
            state.cancel = None;
            state.status = None;
            state.error = Some("Le rendu du teaser s’est interrompu.".into());
            discard_recap_workspace(state);
            ctx.request_repaint();
        }
        Err(TryRecvError::Empty) => {
            ctx.request_repaint_after(std::time::Duration::from_millis(120));
        }
    }
}

fn start_recap_render(
    state: &mut RecapUiState,
    editor: &CompositionEditorState,
    composition: &Composition,
    ctx: &egui::Context,
) {
    let config = state.config();
    if let Err(error) = config.validate() {
        state.error = Some(error);
        return;
    }
    let workspace = match RecapWorkspace::create(
        &composition.project_id,
        &uuid::Uuid::new_v4().to_string(),
    ) {
        Ok(workspace) => workspace,
        Err(error) => {
            state.error = Some(error);
            return;
        }
    };
    let request = RecapRenderRequest {
        source: composition.clone(),
        workspace: workspace.clone(),
        config,
        selected_clip_ids: editor.selected_clip_ids.clone(),
        project_id: composition.project_id.clone(),
        composition_id: composition.composition_id.clone(),
        edit_revision: editor.edit_revision(),
        replaces_clip_id: state.replaces_clip_id.clone(),
    };
    let (sender, receiver) = mpsc::channel();
    let cancel = Arc::new(AtomicBool::new(false));
    state.receiver = Some(receiver);
    state.cancel = Some(Arc::clone(&cancel));
    state.workspace = Some(workspace);
    state.error = None;
    state.notice = None;
    state.status = Some("Recherche des images les plus nettes…".to_owned());
    let ctx = ctx.clone();
    let spawned = thread::Builder::new()
        .name("studio-teaser-render".into())
        .spawn(move || {
            let outcome = run_recap_render(&request, &sender, &cancel, &ctx);
            if let Err(mpsc::SendError(message)) = sender.send(RecapWorkerMessage::Finished(outcome))
            {
                // Plus personne pour recevoir le résultat : rien ne sera inséré, rien ne reste.
                if let RecapWorkerMessage::Finished(Ok(prepared)) = message {
                    prepared.discard_uncommitted_copies();
                }
                let _ = request.workspace.discard();
            }
            ctx.request_repaint();
        });
    if let Err(error) = spawned {
        state.receiver = None;
        state.cancel = None;
        state.status = None;
        state.error = Some(format!("Impossible de démarrer le teaser : {error}"));
        discard_recap_intermediates(state);
    }
}

/// Chaîne complète du teaser, hors du fil UI : plans, images, cuisson, import du fichier cuit.
fn run_recap_render(
    request: &RecapRenderRequest,
    sender: &Sender<RecapWorkerMessage>,
    cancel: &AtomicBool,
    ctx: &egui::Context,
) -> Result<PreparedRecapClip, String> {
    let sources = collect_recap_sources(
        &request.source,
        &request.config.scope,
        &request.selected_clip_ids,
    )?;
    let shots = plan_recap_shots(
        &sources,
        request.config.style,
        request.config.duration_us,
    )?;
    let frames = extract_recap_frames(&request.workspace, &shots, cancel)?;
    if cancel.load(Ordering::SeqCst) {
        return Err("Le teaser a été arrêté avant le rendu.".to_owned());
    }
    let mut progress = |line: String| {
        let _ = sender.send(RecapWorkerMessage::Progress(line));
        ctx.request_repaint();
    };
    let baked = render_recap(
        &request.source,
        &request.workspace,
        &request.config,
        &frames,
        &mut progress,
        cancel,
    )?;
    let (asset, copied_path) = import_recap_media(
        &request.project_id,
        &request.composition_id,
        &baked,
    )?;
    Ok(PreparedRecapClip {
        project_id: request.project_id.clone(),
        composition_id: request.composition_id.clone(),
        edit_revision: request.edit_revision,
        config: request.config.clone(),
        teaser_composition_id: request.workspace.teaser_composition_id.clone(),
        render_key: baked.render_key,
        shot_count: frames.len(),
        asset,
        copied_path,
        replaces_clip_id: request.replaces_clip_id.clone(),
    })
}

fn source_section(
    ui: &mut egui::Ui,
    state: &mut RecapUiState,
    composition: &Composition,
    sources: Result<&usize, &String>,
) {
    section_label(ui, "RUSHS DU TEASER");
    let visible_tracks = composition
        .tracks
        .iter()
        .filter(|track| track.visible)
        .cloned()
        .collect::<Vec<_>>();
    ui.horizontal_wrapped(|ui| {
        for (choice, label) in [
            (
                RecapScopeChoice::AllVisibleTracks,
                "Toute la timeline visible",
            ),
            (RecapScopeChoice::SelectedClips, "Sélection uniquement"),
            (RecapScopeChoice::SpecificTrack, "Une piste"),
        ] {
            if ui
                .radio_value(&mut state.scope_choice, choice, label)
                .changed()
                && choice == RecapScopeChoice::SpecificTrack
                && !visible_tracks
                    .iter()
                    .any(|track| track.track_id == state.scope_track_id)
                && let Some(track) = visible_tracks.first() {
                    state.scope_track_id.clone_from(&track.track_id);
                }
        }
    });
    if state.scope_choice == RecapScopeChoice::SpecificTrack {
        egui::ComboBox::from_id_salt("studio-recap-track")
            .selected_text(
                visible_tracks
                    .iter()
                    .find(|track| track.track_id == state.scope_track_id)
                    .map(|track| track.name.clone())
                    .unwrap_or_else(|| "Choisir une piste visible".to_owned()),
            )
            .show_ui(ui, |ui| {
                for track in &visible_tracks {
                    ui.selectable_value(
                        &mut state.scope_track_id,
                        track.track_id.clone(),
                        track.name.as_str(),
                    );
                }
            });
    }
    match sources {
        Ok(count) => {
            let color = if *count < RECAP_MIN_SOURCES {
                theme::ERROR()
            } else {
                theme::TEXT_MUTED()
            };
            ui.colored_label(color, format!("Sources disponibles : {count}"));
        }
        Err(error) => {
            ui.colored_label(theme::ERROR(), error);
        }
    }
    ui.label(
        egui::RichText::new(
            "Les pistes masquées ne fournissent jamais d’image ; les pistes verrouillées peuvent en fournir mais n’en reçoivent jamais.",
        )
        .small()
        .color(theme::TEXT_MUTED()),
    );
}

fn style_section(ui: &mut egui::Ui, state: &mut RecapUiState) {
    section_label(ui, "INTENTION");
    let card_width = (ui.available_width() - 16.0) / 2.0;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
        for style in RecapStyle::ALL {
            let selected = state.style == style;
            let card = egui::Frame::new()
                .fill(if selected {
                    theme::PANEL_RAISED()
                } else {
                    theme::INPUT_BG()
                })
                .stroke(egui::Stroke::new(
                    if selected { 1.5 } else { 1.0 },
                    if selected {
                        theme::ACCENT()
                    } else {
                        theme::SEPARATOR()
                    },
                ))
                .corner_radius(egui::CornerRadius::same(8))
                .inner_margin(egui::Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    ui.set_width(card_width - 24.0);
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new(style.label())
                                .strong()
                                .color(if selected {
                                    theme::ACCENT()
                                } else {
                                    theme::TEXT()
                                }),
                        );
                        ui.label(
                            egui::RichText::new(style_intent(style))
                                .small()
                                .color(theme::TEXT_MUTED()),
                        );
                    });
                })
                .response;
            if card.interact(egui::Sense::click()).clicked() {
                state.style = style;
            }
        }
    });
}

fn rhythm_section(ui: &mut egui::Ui, state: &mut RecapUiState) {
    section_label(ui, "RYTHME ET SON");
    ui.horizontal(|ui| {
        for duration_us in RECAP_DURATIONS_US {
            ui.radio_value(
                &mut state.duration_us,
                duration_us,
                format!("{} s", duration_us / 1_000_000),
            );
        }
    });
    ui.checkbox(&mut state.include_sfx, "Bruitages intégrés");
    ui.label(
        egui::RichText::new(match state.style {
            RecapStyle::FlashZapping => "Micro-wooshs sur chaque coupe.",
            RecapStyle::FilmstripSlide => "Obturateur mécanique à chaque passage de cellule.",
            RecapStyle::GridMosaic => "Bips graphiques à l’allumage, woosh sur le zoom central.",
            RecapStyle::InvestigationCards => "Impact feutré par tirage, nappe du flash final.",
        })
        .small()
        .color(theme::TEXT_MUTED()),
    );
}

fn destination_section(ui: &mut egui::Ui, state: &mut RecapUiState, composition: &Composition) {
    section_label(ui, "DESTINATION");
    if let Some(clip_id) = state.replaces_clip_id.as_deref() {
        let name = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == clip_id)
            .and_then(|clip| {
                composition
                    .assets
                    .iter()
                    .find(|asset| asset.asset_id == clip.asset_id)
                    .map(|asset| asset.name.clone())
            })
            .unwrap_or_else(|| "teaser existant".to_owned());
        ui.label(
            egui::RichText::new(format!(
                "Le nouveau rendu remplacera « {name} » à sa position actuelle."
            ))
            .color(theme::TEXT()),
        );
        return;
    }
    ui.horizontal(|ui| {
        ui.radio_value(
            &mut state.placement,
            RecapPlacement::Playhead,
            "À la tête de lecture",
        );
        ui.radio_value(
            &mut state.placement,
            RecapPlacement::CompositionStart,
            "Au début du montage",
        );
    });
    ui.label(
        egui::RichText::new(format!(
            "Le clip se pose sur la piste {RECAP_TRACK_NAME}, créée si nécessaire, et garde la recette qui l’a produit."
        ))
        .small()
        .color(theme::TEXT_MUTED()),
    );
}

fn section_label(ui: &mut egui::Ui, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .small()
            .strong()
            .color(theme::TEXT_MUTED()),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::{
        CompositionAsset, CompositionAssetKind, CompositionTrack, ImageClip, RecapRecipe,
    };

    fn composition_with_clips(tracks: usize, clips_per_track: usize) -> Composition {
        let mut composition = Composition::blank("teaser-ui-test", "Montage");
        composition.width = 1920;
        composition.height = 1080;
        composition.tracks.clear();
        for track_index in 0..tracks {
            let track_id = format!("track-{track_index}");
            composition.tracks.push(CompositionTrack {
                track_id: track_id.clone(),
                name: format!("Piste {track_index}"),
                locked: false,
                visible: true,
                muted: false,
            });
            for clip_index in 0..clips_per_track {
                let asset_id = format!("asset-{track_index}-{clip_index}");
                composition.assets.push(CompositionAsset {
                    asset_id: asset_id.clone(),
                    kind: CompositionAssetKind::Image,
                    name: format!("{asset_id}.png"),
                    path: format!("C:/media/{asset_id}.png"),
                    sha256: format!("{track_index:0>63}{clip_index}"),
                    duration_us: 1_000_000,
                    width: 1920,
                    height: 1080,
                    fps_num: 30,
                    fps_den: 1,
                    waveform_path: None,
                });
                composition.image_clips.push(ImageClip {
                    clip_id: format!("clip-{track_index}-{clip_index}"),
                    asset_id,
                    track_id: track_id.clone(),
                    start_us: clip_index as i64 * 2_000_000,
                    duration_us: 2_000_000,
                    design_frame_id: None,
                    scene_id: None,
                    auto_timing: false,
                });
            }
        }
        composition
    }

    fn config(scope: RecapScope) -> TimelineRecapConfig {
        TimelineRecapConfig {
            scope,
            style: RecapStyle::FlashZapping,
            duration_us: 3_000_000,
            include_sfx: true,
            placement: RecapPlacement::Playhead,
        }
    }

    #[test]
    fn a_hidden_track_never_counts_as_a_teaser_source() {
        let mut composition = composition_with_clips(2, 3);
        composition.tracks[1].visible = false;

        assert_eq!(
            recap_source_count(&composition, &config(RecapScope::AllVisibleTracks), &HashSet::new()),
            Ok(3)
        );
    }

    #[test]
    fn the_selection_scope_only_uses_the_picked_clips() {
        let composition = composition_with_clips(2, 3);
        let scope_config = config(RecapScope::SelectedClipsOnly);
        let selected = ["clip-0-0", "clip-1-1", "clip-1-2"]
            .iter()
            .map(|id| (*id).to_owned())
            .collect::<HashSet<_>>();

        assert_eq!(recap_source_count(&composition, &scope_config, &selected), Ok(3));
        assert!(
            recap_source_count(&composition, &scope_config, &HashSet::new()).is_err(),
            "rien de sélectionné ne peut pas faire un teaser"
        );
    }

    #[test]
    fn every_style_promise_names_the_layout_it_ships() {
        for style in RecapStyle::ALL {
            let intent = style_intent(style);
            let advertised = intent
                .split("plans")
                .next()
                .and_then(|head| head.split_whitespace().last())
                .and_then(|count| count.parse::<usize>().ok())
                .unwrap_or_else(|| panic!("« {intent} » doit annoncer un nombre de plans"));
            assert_eq!(
                advertised,
                style.shot_limit(),
                "le nombre de plans promis à l’écran doit être celui du planificateur"
            );
            assert!(intent.chars().count() < 110, "{style:?} doit rester lisible");
        }
    }

    #[test]
    fn the_insertion_notice_points_at_the_teaser_track() {
        let receipt = RecapClipReceipt {
            clip_id: "clip-1".to_owned(),
            asset_id: "asset-1".to_owned(),
            track_id: "teaser-1".to_owned(),
            start_us: 7_500_000,
            duration_us: 3_000_000,
            style: RecapStyle::GridMosaic,
            replaced_clip_id: None,
            undo_available: true,
        };

        let notice = receipt_notice(&receipt);

        assert!(notice.contains("Mosaïque"), "{notice}");
        assert!(notice.contains("3 s"), "{notice}");
        assert!(notice.contains(RECAP_TRACK_NAME), "{notice}");
        assert!(notice.contains("Ctrl+Z"), "{notice}");
    }

    #[test]
    fn a_closed_modal_forgets_which_teaser_it_was_retaking() {
        let mut state = RecapUiState::default();
        state.open = true;
        state.replaces_clip_id = Some("teaser-clip".to_owned());

        close_recap_modal(&mut state);

        assert!(!state.open);
        assert!(state.replaces_clip_id.is_none());
    }

    #[test]
    fn retaking_a_recipe_keeps_its_rhythm_and_its_sound() {
        let mut editor = CompositionEditorState::default();
        let mut composition = composition_with_clips(1, 4);
        let clip_id = "clip-0-1".to_owned();
        composition.teaser_recipes.insert(
            clip_id.clone(),
            RecapRecipe {
                config: config(RecapScope::SelectedClipsOnly),
                teaser_composition_id: uuid::Uuid::new_v4().to_string(),
                render_key: "c".repeat(64),
                shot_count: 6,
            },
        );
        editor.active = Some(composition);
        let mut state = RecapUiState::default();

        open_recap_recipe(&mut state, &editor, &clip_id, Some(RecapStyle::GridMosaic));

        assert!(state.open);
        assert_eq!(state.style, RecapStyle::GridMosaic, "changer de style ne change que ça");
        assert_eq!(state.duration_us, 3_000_000);
        assert!(state.include_sfx);
        assert_eq!(state.scope_choice, RecapScopeChoice::SelectedClips);
        assert_eq!(state.replaces_clip_id.as_deref(), Some(clip_id.as_str()));
        assert_eq!(
            state.config().placement,
            RecapPlacement::CompositionStart,
            "un remplacement se pose sur la piste du teaser, pas au curseur"
        );
    }
}
