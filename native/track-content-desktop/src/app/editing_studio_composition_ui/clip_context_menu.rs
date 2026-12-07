//! Menu contextuel du clic droit sur un clip de la timeline, dans l'ordre CapCut.

use super::super::{
    editing_studio_ab_ui, editing_studio_audio_ui, editing_studio_broll_ui,
    editing_studio_recap_ui,
};
use super::*;
use crate::editing_studio::{CanvasBackgroundMode, MediaFitMode, RecapScope};

/// Largeur du menu racine, en points egui.
const MENU_WIDTH: f32 = 268.0;
/// Largeur des sous-menus : le menu racine moins ses marges internes.
const SUBMENU_WIDTH: f32 = 252.0;
const MENU_ROW_HEIGHT: f32 = 24.0;
const MENU_ROW_PADDING: f32 = 8.0;
const MENU_COLUMN_GAP: f32 = 8.0;
#[allow(non_snake_case)]
fn MENU_HOVER_BG() -> egui::Color32 { super::HOVER() }
#[allow(non_snake_case)]
fn MENU_PRESSED_BG() -> egui::Color32 { super::ACTIVE() }
/// Fond des badges d'opération locale, à la place des badges « Pro » payants de CapCut.
#[allow(non_snake_case)]
fn MENU_BADGE_LOCAL_BG() -> egui::Color32 { super::ROW_SELECTED() }
const MENU_BADGE_LOCAL_LABEL: &str = "Local";

const RIGHT_CLICK_TIME_ID: &str = "studio-clip-right-click-time-us";
const INSPECTOR_DOMAIN_TAB_ID: &str = "studio-inspector-domain-tab";

#[allow(clippy::too_many_arguments)]
pub(in crate::app) fn attach(
    project_title: &str,
    ctx: &egui::Context,
    response: &egui::Response,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    clip: &TimelineClip,
    track_layout: &[TimelineTrack],
    start: f64,
    timeline_left: f32,
    px_per_second: f64,
    is_voiceover_candidate: bool,
    any_clip_interacted: &mut bool,
) {
    if response.secondary_clicked() {
        *any_clip_interacted = true;
        select_clip_for_menu(workspace, clip, track_layout);
        let time_us = cursor_time_us(ctx, clip, start, timeline_left, px_per_second);
        ctx.data_mut(|data| data.insert_temp(egui::Id::new(RIGHT_CLICK_TIME_ID), time_us));
    }
    let right_click_time_us = ctx
        .data(|data| data.get_temp::<Option<i64>>(egui::Id::new(RIGHT_CLICK_TIME_ID)))
        .flatten();
    let track_locked = track_layout.get(clip.row).is_some_and(|track| track.locked);
    let facts = ClipFacts::read(workspace, clip);
    let mut menu = ClipMenu {
        ctx,
        project_title,
        workspace,
        editor_ui,
        clip,
        facts,
        is_voiceover_candidate,
        track_locked,
        right_click_time_us,
    };
    response.clone().context_menu(|root| menu.show(root));
}

/// Le clic droit sélectionne la cible de l'action sans casser une multi-sélection existante.
fn select_clip_for_menu(
    workspace: &mut StudioWorkspace,
    clip: &TimelineClip,
    track_layout: &[TimelineTrack],
) {
    if workspace.composition.is_clip_selected(&clip.id) {
        workspace.composition.selected_clip_id = Some(clip.id.clone());
        return;
    }
    if let Some(track) = track_layout.get(clip.row) {
        let track_id = track.track_id.clone();
        workspace.composition.select_track(&track_id);
    }
    workspace.composition.select_timeline_clip(&clip.id);
}

/// Timecode sous le curseur, mémorisé pour que « Couper le clip » scinde où l'utilisateur a cliqué.
fn cursor_time_us(
    ctx: &egui::Context,
    clip: &TimelineClip,
    start: f64,
    timeline_left: f32,
    px_per_second: f64,
) -> Option<i64> {
    let cursor = ctx.input(|input| input.pointer.interact_pos())?;
    clip_time_under_cursor(
        cursor.x,
        clip.start_us,
        clip.start_us.saturating_add(clip.duration_us),
        start,
        timeline_left,
        px_per_second,
    )
}

/// Le clic ne vaut position de coupe que s'il tombe dans le clip ; la mesure reprend la géométrie
/// du ruban pour que le menu coupe exactement sous le curseur.
fn clip_time_under_cursor(
    cursor_x: f32,
    clip_start_us: i64,
    clip_end_us: i64,
    start: f64,
    timeline_left: f32,
    px_per_second: f64,
) -> Option<i64> {
    let time_us = timeline_pointer_time_us(cursor_x, timeline_left, start, px_per_second);
    (time_us > clip_start_us && time_us < clip_end_us).then_some(time_us)
}

struct ClipMenu<'a> {
    ctx: &'a egui::Context,
    project_title: &'a str,
    workspace: &'a mut StudioWorkspace,
    editor_ui: &'a mut EditingStudioUiState,
    clip: &'a TimelineClip,
    facts: ClipFacts,
    is_voiceover_candidate: bool,
    track_locked: bool,
    right_click_time_us: Option<i64>,
}

impl ClipMenu<'_> {
    fn show(&mut self, root: &mut egui::Ui) {
        begin_clip_menu(root);
        if self.clip.kind == TimelineClipKind::Sequencer {
            self.sequencer_group(root);
        }
        self.voiceover_group(root);
        self.edit_pilot_group(root);
        self.clipboard_group(root);
        self.transform_ai_audio_group(root);
        self.subproject_group(root);
        self.operation_file_group(root);
        self.interval_render_group(root);
    }

    fn editable(&self) -> bool {
        !self.workspace.composition.read_only() && !self.workspace.composition.media_import_pending()
    }

    fn close(&self, ui: &mut egui::Ui) {
        ui.close();
    }

    fn notice(&mut self, message: String) {
        self.workspace.composition.notice = Some(message);
    }

    fn apply(&mut self, edits: Vec<TimelineEdit>) {
        self.workspace.composition.apply_edits(&edits);
    }

    fn sequencer_group(&mut self, ui: &mut egui::Ui) {
        let clip_id = self.clip.id.clone();
        let read_only = self.workspace.composition.read_only();
        let import_pending = self.workspace.composition.media_import_pending();
        let has_assigned_images = self
            .workspace
            .composition
            .active
            .as_ref()
            .and_then(|composition| {
                composition
                    .image_sequencers
                    .iter()
                    .find(|instance| instance.instance_id == clip_id)
            })
            .is_some_and(|instance| instance.has_assigned_images());
        let can_decompose =
            !read_only && !import_pending && !self.track_locked && has_assigned_images;
        let hint = if read_only {
            "Le montage est en lecture seule."
        } else if import_pending {
            "Attends la fin de l’opération média en cours."
        } else if self.track_locked {
            "Déverrouille la piste avant de décomposer le séquenceur."
        } else if !has_assigned_images {
            "Ajoute au moins une image au séquenceur avant de le décomposer."
        } else {
            "Extrait chaque slot renseigné sous forme de clip Image indépendant sur la timeline."
        };
        self.row(
            ui,
            "📦 Décomposer en clips d'images libres",
            None,
            None,
            can_decompose,
            Some(hint),
            move |menu| {
                let instance = menu
                    .workspace
                    .composition
                    .active
                    .as_ref()
                    .and_then(|composition| {
                        composition
                            .image_sequencers
                            .iter()
                            .find(|instance| instance.instance_id == clip_id)
                            .cloned()
                    });
                if let Some(instance) = instance.filter(|instance| instance.has_assigned_images()) {
                    super::super::editing_studio_sequencer_ui::decompose_sequencer_to_clips(
                        menu.workspace,
                        &instance,
                    );
                }
            },
        );
        ui.separator();
    }

    /// Les prompts d’agent existants décrivent la zone In/Out : on cale cette zone sur le clip.
    fn copy_prompt_for_clip(&mut self, kind: super::work_area::PromptKind) {
        let (start_us, end_us) = (self.facts.clip_start_us, self.facts.clip_end_us);
        self.workspace.composition.set_work_area_bounds(start_us, end_us);
        let project_title = self.project_title.to_owned();
        let ctx = self.ctx;
        super::work_area::copy_action_prompt(ctx, self.workspace, &project_title, kind);
    }

    /// Une ligne cliquée applique son action puis ferme le menu, comme dans CapCut.
    #[allow(clippy::too_many_arguments)]
    fn row(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        shortcut: Option<&str>,
        badge: Option<&str>,
        enabled: bool,
        hint: Option<&str>,
        action: impl FnOnce(&mut Self),
    ) {
        if menu_row(ui, label, shortcut, badge, enabled, hint) {
            action(self);
            self.close(ui);
        }
    }

    fn submenu(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        enabled: bool,
        hint: Option<&str>,
        body: impl FnOnce(&mut Self, &mut egui::Ui),
    ) {
        let title = format!("{label} ▸");
        ui.add_enabled_ui(enabled, |ui| {
            let response = ui.menu_button(title.as_str(), |child| {
                child.set_min_width(SUBMENU_WIDTH);
                child.set_max_width(SUBMENU_WIDTH);
                child.spacing_mut().item_spacing.y = 2.0;
                body(self, child);
            });
            if let Some(hint) = hint {
                response.response.on_hover_text(hint);
            }
        });
    }

    fn voiceover_group(&mut self, ui: &mut egui::Ui) {
        if !self.is_voiceover_candidate {
            return;
        }
        let clip_id = self.clip.id.clone();
        self.row(
            ui,
            "Valider la prise",
            Some("Entrée"),
            None,
            self.editable(),
            Some("Remplace la prise candidate par la voix définitive."),
            |menu| {
                menu.workspace.composition.validate_voiceover_candidate(&clip_id);
            },
        );
        self.row(
            ui,
            "Régénérer…",
            None,
            None,
            true,
            Some("Relance une génération de voix sur ce clip."),
            |menu| {
                let clip_id = clip_id.clone();
                editing_studio_audio_ui::start_voiceover_regeneration(
                    menu.workspace,
                    menu.editor_ui,
                    &clip_id,
                    menu.ctx,
                );
            },
        );
        let solo_label = if self.facts.voiceover_soloed {
            "Arrêter le solo de la piste Voix"
        } else {
            "Écoute solo de la piste Voix"
        };
        self.row(
            ui,
            solo_label,
            None,
            None,
            true,
            Some("N’écoute que la piste Voix, sans modifier le montage."),
            move |menu| {
                menu.workspace
                    .composition
                    .toggle_temporary_voiceover_solo(&clip_id);
            },
        );
        ui.separator();
        self.row(
            ui,
            "Rejeter / supprimer",
            None,
            None,
            self.editable() && self.workspace.composition.can_delete_selected(),
            Some("Supprime la prise candidate de la timeline."),
            |menu| {
                menu.workspace.composition.remove_selected();
            },
        );
        ui.separator();
    }

    fn edit_pilot_group(&mut self, ui: &mut egui::Ui) {
        let continuation = self.facts.continuation;
        self.submenu(ui, "EditPilot", true, None, |menu, child| {
            menu.copy_clip_context_json(child);
            if menu.editor_ui.view == EditingStudioView::Rhythm {
                child.separator();
                menu.toggle_passage_selection(child);
            }
            child.separator();
            menu.continue_cuts_from_rush(child, continuation);
        });
        ui.separator();
    }

    /// EditPilot (a) : le contexte JSON du clip, prêt à coller pour l’agent.
    fn copy_clip_context_json(&mut self, ui: &mut egui::Ui) {
        let project_title = self.project_title.to_owned();
        let clip_id = self.clip.id.clone();
        let enabled = self.workspace.composition.active.is_some();
        self.row(
            ui,
            "Copier le contexte JSON du clip pour l’agent",
            None,
            None,
            enabled,
            Some("Copie le manifeste du clip : timecodes, contenu et chemins médias absolus."),
            move |menu| {
                let payload = menu.workspace.composition.active.as_ref().and_then(|composition| {
                    selection_payload(
                        &project_title,
                        None,
                        composition,
                        menu.workspace.composition.edit_revision(),
                        menu.workspace.composition.dirty,
                        menu.workspace.composition.playhead_us,
                        Some(&clip_id),
                    )
                    .ok()
                });
                match payload {
                    Some(mut payload) => {
                        super::work_area::absolutize_manifest_paths(&mut payload.manifest);
                        match serde_json::to_string_pretty(&payload.manifest) {
                            Ok(json) => {
                                menu.ctx.copy_text(json);
                                menu.notice(
                                    "Contexte JSON du clip copié pour l’agent.".to_owned(),
                                );
                            }
                            Err(error) => {
                                menu.workspace.composition.error =
                                    Some(format!("Le contexte du clip n’a pas pu être sérialisé : {error}"));
                            }
                        }
                    }
                    None => menu.notice(
                        "Aucun montage actif : rien à copier pour l’agent.".to_owned(),
                    ),
                }
            },
        );
    }

    /// EditPilot (b) : mode sélection de passages, avec ce clip comme première cible.
    fn toggle_passage_selection(&mut self, ui: &mut egui::Ui) {
        let clip_id = self.clip.id.clone();
        let already_active = {
            let selection = self.workspace.composition.timeline_share_selection();
            selection.enabled()
                && super::share_selection::selection_clip_target_index(selection.targets(), &clip_id)
                    .is_some()
        };
        self.row(
            ui,
            if already_active {
                "Désactiver la sélection de passages"
            } else {
                "Activer la sélection de passages sur ce clip"
            },
            None,
            None,
            true,
            Some("Découpe la timeline en passages partageables avec l’agent."),
            move |menu| {
                let clip_id = clip_id.clone();
                let selection = menu.workspace.composition.timeline_share_selection_mut();
                if already_active {
                    selection.toggle_clip(&clip_id);
                    if selection.targets().is_empty() {
                        selection.set_enabled(false);
                    }
                } else {
                    if !selection.enabled() {
                        selection.set_enabled(true);
                    }
                    if super::share_selection::selection_clip_target_index(selection.targets(), &clip_id)
                        .is_none()
                    {
                        selection.toggle_clip(&clip_id);
                    }
                }
            },
        );
    }

    /// EditPilot (c) : reprise des découpes, uniquement si le rush peut en fournir.
    fn continue_cuts_from_rush(&mut self, ui: &mut egui::Ui, continuation: Option<(usize, usize)>) {
        let hint = continuation.map(|(clip_count, cut_count)| {
            format!("{clip_count} rushes entiers sélectionnés, {cut_count} découpe(s) à reprendre.")
        });
        let project_title = self.project_title.to_owned();
        self.row(
            ui,
            "Continuer les découpes à partir de ce rush",
            None,
            None,
            continuation.is_some(),
            hint.as_deref().or(Some(
                "Nécessite au moins trois clips entiers contigus du même rush, sélectionnés en mode partage.",
            )),
            move |menu| {
                let payload = menu.workspace.composition.active.as_ref().and_then(|composition| {
                    continue_cuts_payload(
                        &project_title,
                        None,
                        composition,
                        menu.workspace.composition.edit_revision(),
                        menu.workspace.composition.dirty,
                        menu.workspace.composition.playhead_us,
                    )
                    .ok()
                });
                let Some(payload) = payload else {
                    menu.notice(
                        "Le montage doit être sauvegardé et trois clips entiers contigus sélectionnés pour reprendre les découpes."
                            .to_owned(),
                    );
                    return;
                };
                if let Err(error) = menu
                    .editor_ui
                    .context_share
                    .start(ShareSurface::CompositionShareMenu, payload)
                {
                    menu.workspace.composition.error = Some(error);
                }
            },
        );
    }

    fn clipboard_group(&mut self, ui: &mut egui::Ui) {
        let clipboard_has_clips = self.facts.clipboard_has_clips;
        let clipboard_has_attributes = self.facts.clipboard_has_attributes;
        let can_delete = self.facts.can_delete;
        let has_selection = !self.facts.selected_ids.is_empty();
        let editable = self.editable();
        let locked = self.track_locked;
        self.row(
            ui,
            "Copier",
            Some("Ctrl+C"),
            None,
            has_selection,
            Some("Copie la sélection dans le presse-papiers du montage."),
            |menu| {
                let _ = menu.workspace.composition.copy_selected_clips();
            },
        );
        self.row(
            ui,
            "Couper",
            Some("Ctrl+X"),
            None,
            editable && !locked,
            None,
            |menu| {
                let _ = menu.workspace.composition.cut_selected_clips();
            },
        );
        self.row(
            ui,
            "Coller",
            Some("Ctrl+V"),
            None,
            editable && clipboard_has_clips,
            Some("Colle à la position du curseur, en décalant si la place est prise."),
            |menu| {
                let _ = menu.workspace.composition.paste_clips_at_playhead();
            },
        );
        self.row(
            ui,
            "Dupliquer",
            Some("Ctrl+D"),
            None,
            editable && !locked && has_selection,
            None,
            |menu| {
                let _ = menu.workspace.composition.duplicate_selected_clips();
            },
        );
        self.row(
            ui,
            "Copier les attributs",
            Some("Ctrl+Maj+C"),
            None,
            has_selection,
            Some("Copie vitesse, effets, variations et cadrage, sans les médias."),
            |menu| {
                menu.workspace.composition.copy_selected_clip_attributes();
            },
        );
        self.row(
            ui,
            "Coller les attributs",
            Some("Ctrl+Maj+V"),
            None,
            editable && !locked && clipboard_has_attributes,
            None,
            |menu| {
                let _ = menu.workspace.composition.paste_attributes_to_selected_clips();
            },
        );
        self.row(
            ui,
            "Supprimer",
            Some("Suppr"),
            None,
            editable && can_delete,
            None,
            |menu| {
                menu.workspace.composition.remove_selected();
            },
        );
        ui.separator();
    }

    fn transform_ai_audio_group(&mut self, ui: &mut egui::Ui) {
        self.modifier_submenu(ui);
        self.generate_video_submenu(ui);
        self.ai_editing_submenu(ui);
        let editable = self.editable();
        let locked = self.track_locked;
        self.row(
            ui,
            "Extension IA",
            None,
            Some(MENU_BADGE_LOCAL_LABEL),
            editable && !locked,
            Some("Prolonge la source du clip jusqu’à son prochain voisin."),
            |menu| {
                menu.workspace.composition.extend_selected_clip_ai();
            },
        );
        let is_video = self.clip.kind == TimelineClipKind::Video;
        self.row(
            ui,
            "Division de scènes",
            None,
            Some(MENU_BADGE_LOCAL_LABEL),
            is_video && editable && !locked && !self.facts.scene_split_pending,
            Some("Détecte les changements de plan puis coupe le clip en scènes."),
            |menu| {
                let clip_id = menu.clip.id.clone();
                let ctx = menu.ctx;
                menu.workspace.composition.start_scene_detection_split(&clip_id, ctx);
            },
        );
        self.row(
            ui,
            "Transcription",
            None,
            Some(MENU_BADGE_LOCAL_LABEL),
            matches!(self.clip.kind, TimelineClipKind::Video | TimelineClipKind::Audio),
            Some("Ouvre l’atelier Texte & Voix sur ce clip."),
            |menu| {
                let clip_id = menu.clip.id.clone();
                menu.workspace.composition.select_timeline_clip(&clip_id);
                menu.editor_ui.view = EditingStudioView::TextAudioWorkshop;
            },
        );
        self.isolate_voice_submenu(ui);
        self.row(
            ui,
            "Extraire le son",
            Some("Ctrl+Maj+S"),
            None,
            is_video && editable && !locked,
            Some("Crée un clip audio distinct et coupe l’audio source du rush."),
            |menu| {
                menu.workspace.composition.extract_audio_from_selected_video();
            },
        );
        self.row(
            ui,
            "Synchroniser la vidéo et le contenu audio",
            None,
            None,
            self.facts.selection_has_visual && self.facts.selection_has_audio && editable && !locked,
            Some("Lie les clips sélectionnés pour qu’ils se déplacent ensemble."),
            |menu| {
                menu.workspace.composition.group_selected_clips();
            },
        );
        ui.separator();
    }

    fn modifier_submenu(&mut self, ui: &mut egui::Ui) {
        let is_audio = self.clip.kind == TimelineClipKind::Audio;
        self.submenu(
            ui,
            "Modifier",
            !is_audio && self.editable() && !self.track_locked,
            Some("Transformations appliquées à la sélection."),
            |menu, child| {
                menu.variation_row(
                    child,
                    "Miroir horizontal",
                    ClipVisualVariation::FlipHorizontal,
                    menu.facts.flip_horizontal,
                );
                menu.rotation_row(child, "Pivoter de 90° (horaire)", 90.0);
                menu.rotation_row(child, "Pivoter de 90° (anti-horaire)", -90.0);
                menu.variation_row(
                    child,
                    "Recadrage +4 %",
                    ClipVisualVariation::ReframeCrop,
                    menu.facts.reframe_crop,
                );
                menu.variation_row(
                    child,
                    "Zoom lent",
                    ClipVisualVariation::SlowZoom,
                    menu.facts.slow_zoom,
                );
                menu.variation_row(
                    child,
                    "Look doux",
                    ClipVisualVariation::SubtleLook,
                    menu.facts.subtle_look,
                );
                child.separator();
                let framing_allowed =
                    matches!(menu.clip.kind, TimelineClipKind::Video | TimelineClipKind::Image);
                let contain_active = checked_label(
                    "Cadrage : Contenir (Contain)",
                    menu.facts.fit_mode == MediaFitMode::Contain,
                );
                menu.row(
                    child,
                    &contain_active,
                    None,
                    None,
                    framing_allowed,
                    Some("Le média entier reste visible."),
                    |menu| menu.set_framing(MediaFitMode::Contain),
                );
                let cover_active = checked_label(
                    "Cadrage : Remplir (Cover)",
                    menu.facts.fit_mode == MediaFitMode::Cover,
                );
                menu.row(
                    child,
                    &cover_active,
                    None,
                    None,
                    framing_allowed,
                    Some("Le média remplit le cadre, les bords peuvent être coupés."),
                    |menu| menu.set_framing(MediaFitMode::Cover),
                );
                child.separator();
                menu.row(
                    child,
                    "Réinitialiser les transformations",
                    None,
                    None,
                    true,
                    Some("Retire variations, cadrage, vitesse et rotation posés par ce menu."),
                    |menu| menu.reset_transformations(),
                );
            },
        );
    }

    /// Les transformations s’appliquent à la sélection ; la rotation reste par clip, les clés
    /// d’animation étant définies clip par clip.
    fn transformation_targets(&self) -> Vec<String> {
        if self.facts.selected_ids.is_empty() {
            vec![self.clip.id.clone()]
        } else {
            self.facts.selected_ids.clone()
        }
    }

    fn variation_row(&mut self, ui: &mut egui::Ui, label: &str, variation: ClipVisualVariation, active: bool) {
        let targets = self.facts.selected_ids.clone();
        let fallback = self.clip.id.clone();
        self.row(
            ui,
            &checked_label(label, active),
            None,
            None,
            true,
            Some("Bascule cette variation sur les clips sélectionnés."),
            move |menu| {
                let clip_ids = if targets.is_empty() { vec![fallback] } else { targets };
                menu.apply(vec![TimelineEdit::SetClipVariation {
                    clip_ids,
                    variation,
                    enabled: !active,
                }]);
            },
        );
    }

    fn rotation_row(&mut self, ui: &mut egui::Ui, label: &str, degrees: f64) {
        let clip_id = self.clip.id.clone();
        let current = self.facts.rotation_degrees;
        let active = (current - degrees).abs() < 0.01;
        self.row(
            ui,
            &checked_label(label, active),
            None,
            None,
            true,
            Some("Rotation portée par une clé d’animation à la première image du clip."),
            move |menu| {
                let value = if active { 0.0 } else { degrees };
                menu.apply(vec![TimelineEdit::SetKeyframe {
                    clip_id,
                    property: AnimationProperty::RotationDegrees,
                    frame: 0,
                    value,
                    interpolation: KeyframeInterpolation::Hold,
                }]);
            },
        );
    }

    /// Le cadrage se pose clip par clip : `SetFramingMode` ne reçoit pas une liste.
    fn set_framing(&mut self, fit_mode: MediaFitMode) {
        let clip_ids = self.transformation_targets();
        let edits = clip_ids
            .into_iter()
            .map(|clip_id| TimelineEdit::SetFramingMode {
                clip_id,
                fit_mode,
                background_mode: CanvasBackgroundMode::None,
            })
            .collect();
        self.apply(edits);
    }

    fn reset_transformations(&mut self) {
        let clip_ids = self.transformation_targets();
        let clip_id = self.clip.id.clone();
        let rotation_at_first_frame = self.facts.rotation_degrees != 0.0;
        let mut edits = vec![TimelineEdit::SetPlaybackRate {
            clip_id: clip_id.clone(),
            playback_rate: 1.0,
        }];
        edits.extend(clip_ids.iter().cloned().map(|clip_id| {
            TimelineEdit::SetFramingMode {
                clip_id,
                fit_mode: MediaFitMode::Contain,
                background_mode: CanvasBackgroundMode::None,
            }
        }));
        for variation in [
            ClipVisualVariation::FlipHorizontal,
            ClipVisualVariation::ReframeCrop,
            ClipVisualVariation::SlowZoom,
            ClipVisualVariation::SubtleLook,
            ClipVisualVariation::MuteSourceAudio,
        ] {
            edits.push(TimelineEdit::SetClipVariation {
                clip_ids: clip_ids.clone(),
                variation,
                enabled: false,
            });
        }
        if rotation_at_first_frame {
            edits.push(TimelineEdit::RemoveKeyframe {
                clip_id,
                property: AnimationProperty::RotationDegrees,
                frame: 0,
            });
        }
        self.apply(edits);
    }

    fn generate_video_submenu(&mut self, ui: &mut egui::Ui) {
        let has_recipe = self.facts.teaser_recipe;
        let recap_ready = has_recipe
            || editing_studio_recap_ui::recap_can_open_from_timeline(
                &self.workspace.composition,
                &self.editor_ui.recap,
            );
        self.submenu(
            ui,
            "Générer une vidéo",
            self.editable(),
            None,
            |menu, child| {
                let clip_id = menu.clip.id.clone();
                menu.row(
                    child,
                    "Teaser / Récapitulatif animé…",
                    None,
                    Some(MENU_BADGE_LOCAL_LABEL),
                    recap_ready && menu.editable(),
                    Some(if has_recipe {
                        "Rejoue la recette du teaser déjà inséré pour ce clip."
                    } else {
                        "Ouvre le générateur de teaser sur la sélection."
                    }),
                    move |menu| {
                        let clip_id = clip_id.clone();
                        if has_recipe {
                            let editor = &menu.workspace.composition;
                            editing_studio_recap_ui::open_recap_recipe(
                                &mut menu.editor_ui.recap,
                                editor,
                                &clip_id,
                                None,
                            );
                        } else {
                            let editor = &menu.workspace.composition;
                            editing_studio_recap_ui::open_recap_generator(
                                &mut menu.editor_ui.recap,
                                editor,
                                RecapScope::SelectedClipsOnly,
                            );
                        }
                    },
                );
                if menu.editor_ui.view == EditingStudioView::Rhythm {
                    menu.row(
                        child,
                        "Habiller cette plage en B-roll…",
                        None,
                        None,
                        menu.editable(),
                        Some("Ouvre l’atelier d’habillage par des plans de couverture."),
                        |menu| {
                            let editor = &menu.workspace.composition;
                            let ctx = menu.ctx;
                            editing_studio_broll_ui::begin_broll_assembly(
                                &mut menu.editor_ui.broll_assembly,
                                editor,
                                ctx,
                            );
                        },
                    );
                }
            },
        );
    }

    fn ai_editing_submenu(&mut self, ui: &mut egui::Ui) {
        self.submenu(ui, "Édition IA", self.editable(), None, |menu, child| {
            let is_video_with_audio = menu.clip.kind == TimelineClipKind::Video
                || menu.clip.kind == TimelineClipKind::Audio;
            let clip_id = menu.clip.id.clone();
            menu.row(
                child,
                "Détecter et couper les silences acoustiques",
                None,
                Some(MENU_BADGE_LOCAL_LABEL),
                is_video_with_audio && menu.editable() && !menu.track_locked,
                Some(
                    "Analyse la source du clip : les plages apparaissent sur le clip et dans la revue des pauses de l’inspecteur.",
                ),
                move |menu| {
                    let clip_id = clip_id.clone();
                    menu.workspace.composition.select_timeline_clip(&clip_id);
                    let project_id = menu.workspace.project_id.clone();
                    if let Err(error) = menu.workspace.composition_silence.start_analysis(
                        &menu.workspace.composition,
                        &project_id,
                    ) {
                        menu.workspace.composition_silence.error = Some(error);
                    } else {
                        menu.open_inspector(0);
                    }
                },
            );
            let still_frame = matches!(menu.clip.kind, TimelineClipKind::Image | TimelineClipKind::Video);
            menu.row(
                child,
                "Animer ce plan statique (prompt agent)",
                None,
                None,
                still_frame,
                Some("Copie le prompt d’animation du plan, timecodes inclus."),
                |menu| menu.copy_prompt_for_clip(super::work_area::PromptKind::AnimateStill),
            );
            menu.row(
                child,
                "Trouver du B-roll pour ce passage (prompt agent)",
                None,
                None,
                true,
                Some("Copie le prompt de recherche de plans de couverture."),
                |menu| menu.copy_prompt_for_clip(super::work_area::PromptKind::FindBroll),
            );
        });
    }

    fn isolate_voice_submenu(&mut self, ui: &mut egui::Ui) {
        let voice_clip = matches!(self.clip.kind, TimelineClipKind::Video | TimelineClipKind::Audio);
        self.submenu(
            ui,
            "Isoler la voix",
            voice_clip && self.editable(),
            None,
            |menu, child| {
                let clip_id = menu.clip.id.clone();
                let muted = menu.facts.source_muted;
                let targets = menu.facts.selected_ids.clone();
                menu.row(
                    child,
                    if muted {
                        "Rétablir l’audio source"
                    } else {
                        "Couper l’audio source du rush"
                    },
                    None,
                    None,
                    true,
                    Some("Sans effet sur une voix générée : seulement sur le son du rush."),
                    move |menu| {
                        let clip_ids = if targets.is_empty() { vec![clip_id] } else { targets };
                        menu.apply(vec![TimelineEdit::SetClipVariation {
                            clip_ids,
                            variation: ClipVisualVariation::MuteSourceAudio,
                            enabled: !muted,
                        }]);
                    },
                );
                let speech_clip = menu.clip.kind == TimelineClipKind::Video;
                menu.row(
                    child,
                    "Analyser les pauses et la voix",
                    None,
                    Some(MENU_BADGE_LOCAL_LABEL),
                    speech_clip && menu.editable(),
                    Some("Analyse la voix du clip ; la revue s’affiche dans l’inspecteur."),
                    |menu| {
                        let clip_id = menu.clip.id.clone();
                        menu.workspace.composition.select_timeline_clip(&clip_id);
                        let project_id = menu.workspace.project_id.clone();
                        let sensitivity = menu.workspace.composition_speech.sensitivity.clone();
                        let keep_ambiguous = menu.workspace.composition_speech.keep_ambiguous;
                        let merge_short_gaps = menu.workspace.composition_speech.merge_short_gaps;
                        if let Err(error) = menu.workspace.composition_speech.start_analysis(
                            &menu.workspace.composition,
                            &project_id,
                            &sensitivity,
                            keep_ambiguous,
                            merge_short_gaps,
                        ) {
                            menu.workspace.composition_speech.error = Some(error);
                        }
                        menu.open_inspector(0);
                    },
                );
                menu.row(
                    child,
                    if menu.facts.voiceover_soloed {
                        "Arrêter l’écoute solo de la piste"
                    } else {
                        "Écoute solo de la piste"
                    },
                    None,
                    None,
                    menu.is_voiceover_candidate,
                    Some("Disponible pour les prises voix candidates."),
                    |menu| {
                        let clip_id = menu.clip.id.clone();
                        menu.workspace
                            .composition
                            .toggle_temporary_voiceover_solo(&clip_id);
                    },
                );
            },
        );
    }

    fn subproject_group(&mut self, ui: &mut egui::Ui) {
        let editable = self.editable();
        let locked = self.track_locked;
        let selection_len = self.facts.selected_ids.len();
        self.row(
            ui,
            "Créer un clip combiné (sous-projet)",
            Some("Alt+G"),
            None,
            selection_len >= 1 && editable && !locked,
            Some("Regroupe la sélection dans une séquence narrative combinée."),
            |menu| {
                menu.workspace.composition.create_compound_sequence_from_selection();
            },
        );
        let is_video = self.clip.kind == TimelineClipKind::Video;
        if self.editor_ui.view == EditingStudioView::Rhythm {
            self.row(
                ui,
                "Assembler A/B (multi-caméra)",
                None,
                None,
                is_video && editable && !locked,
                Some("Sélectionne deux angles puis lance l’assemblage alterné."),
                |menu| {
                    let project_id = menu.workspace.composition.project_id.clone();
                    let Some(composition_id) = menu
                        .workspace
                        .composition
                        .active
                        .as_ref()
                        .map(|composition| composition.composition_id.clone())
                    else {
                        return;
                    };
                    let clip_id = menu.clip.id.clone();
                    menu.editor_ui.video_ab_assembly.begin(&project_id, &composition_id);
                    let workspace = &mut *menu.workspace;
                    editing_studio_ab_ui::select_timeline_clip(
                        &mut menu.editor_ui.video_ab_assembly,
                        workspace,
                        &clip_id,
                    );
                },
            );
        }
        let is_text = self.clip.kind == TimelineClipKind::Text;
        let preset_enabled = if is_text {
            editable && !locked
        } else {
            !self.facts.selected_ids.is_empty()
        };
        self.row(
            ui,
            "Enregistrer le préréglage",
            None,
            None,
            preset_enabled,
            Some(if is_text {
                "Ouvre le panneau Gabarits où le gabarit d’animation est nommé puis enregistré."
            } else {
                "Copie la présentation visuelle ; les gabarits d’animation concernent les titres."
            }),
            move |menu| {
                if is_text {
                    menu.editor_ui.timeline_workspace_panel_open = true;
                    menu.editor_ui.timeline_composition_panel =
                        EditingStudioCompositionPanel::Template;
                    menu.notice(
                        "Saisis le nom du gabarit dans le panneau Gabarits pour l’enregistrer."
                            .to_owned(),
                    );
                } else {
                    menu.workspace.composition.copy_selected_clip_attributes();
                }
            },
        );
        self.row(
            ui,
            "Grouper",
            Some("Ctrl+G"),
            None,
            selection_len >= 2 && editable && !locked,
            None,
            |menu| {
                menu.workspace.composition.group_selected_clips();
            },
        );
        self.row(
            ui,
            "Séparer",
            Some("Ctrl+Maj+G"),
            None,
            self.facts.linked_group_len >= 2 && editable && !locked,
            None,
            |menu| {
                menu.workspace.composition.ungroup_selected_clips();
            },
        );
        ui.separator();
    }

    fn operation_file_group(&mut self, ui: &mut egui::Ui) {
        let editable = self.editable();
        let locked = self.track_locked;
        self.row(
            ui,
            "Exporter les clips sélectionnés",
            None,
            None,
            self.facts.selection_bounds.is_some() && editable,
            Some("Cale la zone In/Out sur la sélection puis lance le rendu test."),
            |menu| {
                let Some((in_us, out_us)) = menu.facts.selection_bounds else {
                    return;
                };
                menu.workspace.composition.set_work_area_bounds(in_us, out_us);
                match menu.workspace.start_work_area_preview() {
                    Ok((run_id, _)) => menu.notice(format!(
                        "Rendu test {run_id} en cours sur la zone In/Out de la sélection."
                    )),
                    Err(error) => menu.notice(error),
                }
            },
        );
        let disabled = self.facts.disabled;
        self.row(
            ui,
            if disabled {
                "Activer le clip"
            } else {
                "Désactiver le clip"
            },
            Some("V"),
            None,
            editable && !locked,
            Some("Un clip désactivé reste en place mais ne se lit ni ne s’exporte."),
            |menu| {
                menu.workspace.composition.toggle_selected_clips_enabled();
            },
        );
        self.row(
            ui,
            "Couper le clip",
            Some("Ctrl+B"),
            None,
            editable && !locked && self.split_time_us().is_some(),
            Some("Scinde au curseur, sinon à l’image cliquée."),
            |menu| {
                let Some(at_us) = menu.split_time_us() else {
                    return;
                };
                let clip_id = menu.clip.id.clone();
                menu.apply(vec![TimelineEdit::Split { clip_id, at_us }]);
            },
        );
        let replaceable = matches!(
            self.clip.kind,
            TimelineClipKind::Video | TimelineClipKind::Image | TimelineClipKind::Audio
        );
        self.row(
            ui,
            "Remplacer le clip",
            None,
            None,
            replaceable && editable && !locked,
            Some("Choisit un autre fichier média pour ce clip, durée adaptée."),
            |menu| {
                let clip_id = menu.clip.id.clone();
                let ctx = menu.ctx;
                menu.workspace
                    .composition
                    .request_single_clip_replacement(&clip_id, ctx);
            },
        );
        self.effects_submenu(ui);
        let asset_id = self.facts.asset.as_ref().map(|asset| asset.asset_id.clone());
        self.row(
            ui,
            "Lien vers le fichier multimédia",
            None,
            None,
            self.facts.asset.as_ref().is_some_and(|asset| asset.unavailable.is_some()),
            Some("Le fichier est introuvable : indique son nouvel emplacement."),
            move |menu| {
                let Some(asset_id) = asset_id else {
                    return;
                };
                let ctx = menu.ctx;
                menu.workspace
                    .composition
                    .request_missing_asset_replacement(&asset_id, ctx);
            },
        );
        self.row(
            ui,
            "Ouvrir l’emplacement du fichier",
            None,
            None,
            self.facts.asset.is_some(),
            None,
            |menu| {
                let clip_id = menu.clip.id.clone();
                menu.workspace.composition.open_clip_file_location(&clip_id);
            },
        );
        ui.separator();
    }

    fn effects_submenu(&mut self, ui: &mut egui::Ui) {
        let visual = matches!(self.clip.kind, TimelineClipKind::Video | TimelineClipKind::Image);
        self.submenu(
            ui,
            "Restaurer / Appliquer LUT & Effets",
            visual && self.editable() && !self.track_locked,
            None,
            |menu, child| {
                menu.variation_row(child, "Look doux", ClipVisualVariation::SubtleLook, menu.facts.subtle_look);
                for kind in CompositionClipEffectKind::ALL {
                    let effect_ids = menu.facts.effect_ids_of(kind);
                    let active = !effect_ids.is_empty();
                    let label = checked_label(kind.label(), active);
                    menu.row(
                        child,
                        &label,
                        None,
                        None,
                        true,
                        Some(kind.description()),
                        move |menu| {
                            let clip_id = menu.clip.id.clone();
                            let edits = if active {
                                effect_ids
                                    .into_iter()
                                    .map(|effect_id| TimelineEdit::RemoveClipEffect {
                                        clip_id: clip_id.clone(),
                                        effect_id,
                                    })
                                    .collect()
                            } else {
                                vec![TimelineEdit::AddClipEffect {
                                    clip_id,
                                    effect_id: uuid::Uuid::new_v4().to_string(),
                                    kind,
                                    intensity: 1.0,
                                }]
                            };
                            menu.apply(edits);
                        },
                    );
                }
                child.separator();
                menu.row(
                    child,
                    "Restaurer (retirer tous les effets)",
                    None,
                    None,
                    !menu.facts.effects.is_empty(),
                    None,
                    |menu| {
                        let clip_id = menu.clip.id.clone();
                        let edits = menu
                            .facts
                            .effects
                            .iter()
                            .map(|(effect_id, _)| TimelineEdit::RemoveClipEffect {
                                clip_id: clip_id.clone(),
                                effect_id: effect_id.clone(),
                            })
                            .collect();
                        menu.apply(edits);
                    },
                );
            },
        );
    }

    fn interval_render_group(&mut self, ui: &mut egui::Ui) {
        self.row(
            ui,
            "Modifier les effets",
            None,
            None,
            true,
            Some("Ouvre l’inspecteur sur le premier onglet du clip."),
            |menu| menu.open_inspector(0),
        );
        self.row(
            ui,
            "Afficher l’animation à vitesse variable",
            None,
            None,
            true,
            Some("Ouvre l’inspecteur sur l’onglet Vitesse ou Animation."),
            |menu| {
                let tab = speed_tab_index(menu.clip.kind);
                menu.open_inspector(tab);
            },
        );
        self.interval_submenu(ui);
        self.render_submenu(ui);
    }

    fn open_inspector(&mut self, tab: usize) {
        self.editor_ui.timeline_inspector_panel_open = true;
        self.ctx.data_mut(|data| {
            data.insert_temp(egui::Id::new(INSPECTOR_DOMAIN_TAB_ID), tab);
        });
    }

    fn interval_submenu(&mut self, ui: &mut egui::Ui) {
        self.submenu(ui, "Intervalle", true, None, |menu, child| {
            let editable = menu.editable();
            menu.row(
                child,
                "Définir la zone In/Out sur le clip",
                Some("X"),
                None,
                true,
                None,
                |menu| {
                    menu.workspace.composition.mark_work_area_clip();
                    menu.workspace.stop_subrender_preview();
                },
            );
            let playhead_us = menu.facts.playhead_us;
            menu.row(
                child,
                "Définir le point d’entrée (In) au curseur",
                Some("I"),
                None,
                true,
                None,
                move |menu| {
                    menu.workspace.composition.set_work_area_in(playhead_us);
                    menu.workspace.stop_subrender_preview();
                },
            );
            let playhead_us = menu.facts.playhead_us;
            menu.row(
                child,
                "Définir le point de sortie (Out) au curseur",
                Some("O"),
                None,
                true,
                None,
                move |menu| {
                    menu.workspace.composition.set_work_area_out(playhead_us);
                    menu.workspace.stop_subrender_preview();
                },
            );
            let can_delete_side = menu.workspace.composition.can_delete_selected_side();
            menu.row(
                child,
                "Supprimer à gauche du curseur",
                None,
                None,
                can_delete_side && editable,
                None,
                |menu| {
                    menu.workspace.composition.delete_left_of_playhead();
                },
            );
            let can_delete_side = menu.workspace.composition.can_delete_selected_side();
            menu.row(
                child,
                "Supprimer à droite du curseur",
                None,
                None,
                can_delete_side && editable,
                None,
                |menu| {
                    menu.workspace.composition.delete_right_of_playhead();
                },
            );
            menu.row(
                child,
                "Effacer la zone In/Out",
                Some("Alt+X"),
                None,
                menu.workspace.composition.work_area.is_some(),
                None,
                |menu| {
                    menu.workspace.stop_subrender_preview();
                    menu.workspace.composition.clear_work_area();
                },
            );
        });
    }

    fn render_submenu(&mut self, ui: &mut egui::Ui) {
        self.submenu(ui, "Rendu", self.editable(), None, |menu, child| {
            let (start_us, end_us) = (menu.clip.start_us, menu.facts.clip_end_us);
            menu.row(
                child,
                "Rendu test isolé du clip (MP4 en boucle)",
                None,
                None,
                menu.editable(),
                Some("Rendu court de la zone du clip, en boucle dans le lecteur."),
                move |menu| {
                    menu.workspace.composition.set_work_area_bounds(start_us, end_us);
                    match menu.workspace.start_work_area_preview() {
                        Ok((run_id, _)) => menu.notice(format!(
                            "Rendu test {run_id} en cours sur la zone du clip."
                        )),
                        Err(error) => menu.notice(error),
                    }
                },
            );
            menu.row(
                child,
                "Exporter la timeline complète",
                None,
                None,
                menu.workspace.composition.active.is_some() && menu.editable(),
                Some("Met le montage entier en file dans le moteur de rendu natif."),
                |menu| {
                    if let Err(error) = menu.workspace.start_composition_render() {
                        menu.notice(error);
                    }
                },
            );
        });
    }

    /// Temps de coupe : le curseur s’il est dans le clip, sinon l’image cliquée.
    fn split_time_us(&self) -> Option<i64> {
        let candidate = choose_split_time(
            self.facts.clip_start_us,
            self.facts.clip_end_us,
            self.facts.playhead_us,
            self.right_click_time_us,
        )?;
        let composition = self.workspace.composition.active.as_ref()?;
        Some(frame_to_us(composition, us_to_frame(composition, candidate)))
    }
}

/// La courbe de vitesse variable est portée par l’onglet « Vitesse » (position 2 pour la vidéo,
/// 1 pour l’audio) ; les autres clips n’ont qu’un onglet « Animation », en position 1.
fn speed_tab_index(kind: TimelineClipKind) -> usize {
    match kind {
        TimelineClipKind::Video => 2,
        TimelineClipKind::Audio
        | TimelineClipKind::Image
        | TimelineClipKind::Text
        | TimelineClipKind::Graphic
        | TimelineClipKind::Quiz
        | TimelineClipKind::Sequencer => 1,
    }
}

/// Le playhead prime ; on ne scinde sur le clic que quand le curseur est hors du clip.
fn choose_split_time(
    clip_start_us: i64,
    clip_end_us: i64,
    playhead_us: i64,
    right_click_time_us: Option<i64>,
) -> Option<i64> {
    let candidate = if (clip_start_us..clip_end_us).contains(&playhead_us) {
        playhead_us
    } else {
        right_click_time_us?
    };
    (candidate > clip_start_us && candidate < clip_end_us).then_some(candidate)
}

fn checked_label(label: &str, checked: bool) -> String {
    if checked {
        format!("✓ {label}")
    } else {
        format!("  {label}")
    }
}

/// Cadre commun des menus contextuels de clip : largeur CapCut et interligne des lignes.
pub(crate) fn begin_clip_menu(ui: &mut egui::Ui) {
    ui.set_min_width(MENU_WIDTH);
    ui.set_max_width(MENU_WIDTH);
    ui.spacing_mut().item_spacing.y = 2.0;
}

/// Ligne de menu CapCut : libellé à gauche, badge puis raccourci alignés à droite.
/// Exposée à l’onglet Audio pour que les deux menus gardent la même fidélité.
pub(crate) fn menu_row(
    ui: &mut egui::Ui,
    label: &str,
    shortcut: Option<&str>,
    badge: Option<&str>,
    enabled: bool,
    hover_hint: Option<&str>,
) -> bool {
    let badge = badge.map(|text| (text, MENU_BADGE_LOCAL_BG()));
    let (rect, response) = ui.allocate_at_least(
        egui::vec2(ui.available_width(), MENU_ROW_HEIGHT),
        egui::Sense::click(),
    );
    let background = if !enabled {
        egui::Color32::TRANSPARENT
    } else if response.is_pointer_button_down_on() {
        MENU_PRESSED_BG()
    } else if response.hovered() {
        MENU_HOVER_BG()
    } else {
        egui::Color32::TRANSPARENT
    };
    if background != egui::Color32::TRANSPARENT {
        ui.painter()
            .rect_filled(rect, egui::CornerRadius::same(4), background);
    }
    let inner = rect.shrink(MENU_ROW_PADDING);
    let center_y = inner.center().y;
    let mut right = inner.right();
    if let Some(shortcut) = shortcut {
        let galley = ui
            .painter()
            .layout_no_wrap(shortcut.to_owned(), ui_font(ui.ctx(), TEXT_SMALL), TEXT_MUTED());
        let size = galley.size();
        right -= size.x;
        ui.painter()
            .galley(egui::pos2(right, center_y - size.y * 0.5), galley, TEXT_MUTED());
        right -= MENU_COLUMN_GAP;
    }
    if let Some((badge_text, badge_background)) = badge {
        let galley = ui
            .painter()
            .layout_no_wrap(badge_text.to_owned(), ui_font(ui.ctx(), TEXT_TINY), ACCENT());
        let size = galley.size();
        let badge_rect = egui::Rect::from_min_size(
            egui::pos2(right - size.x - 6.0, center_y - size.y * 0.5 - 2.0),
            egui::vec2(size.x + 12.0, size.y + 4.0),
        );
        ui.painter().rect_filled(
            badge_rect,
            egui::CornerRadius::same(3),
            badge_background,
        );
        ui.painter().galley(
            egui::pos2(badge_rect.left() + 6.0, badge_rect.top() + 2.0),
            galley,
            ACCENT(),
        );
        right = badge_rect.left() - MENU_COLUMN_GAP;
    }
    let label_rect = egui::Rect::from_min_max(
        egui::pos2(inner.left(), inner.top()),
        egui::pos2(right.max(inner.left()), inner.bottom()),
    );
    let label_color = if enabled { TEXT() } else { TEXT_DISABLED() };
    let label_font = ui_font(ui.ctx(), TEXT_BODY);
    ui.scope_builder(egui::UiBuilder::new().max_rect(label_rect), |cell| {
        cell.add(
            egui::Label::new(egui::RichText::new(label).font(label_font).color(label_color))
                .truncate(),
        );
    });
    let clicked = enabled && response.clicked();
    if let Some(hover_hint) = hover_hint {
        response.on_hover_text(hover_hint);
    }
    clicked
}

/// Instantané des données du clip, copié avant l’ouverture du menu pour éviter d’immobiliser
/// la composition pendant que les lignes réclament des mutations.
struct ClipFacts {
    clip_start_us: i64,
    clip_end_us: i64,
    playhead_us: i64,
    selected_ids: Vec<String>,
    selection_bounds: Option<(i64, i64)>,
    selection_has_visual: bool,
    selection_has_audio: bool,
    clipboard_has_clips: bool,
    clipboard_has_attributes: bool,
    can_delete: bool,
    linked_group_len: usize,
    disabled: bool,
    flip_horizontal: bool,
    reframe_crop: bool,
    slow_zoom: bool,
    subtle_look: bool,
    source_muted: bool,
    fit_mode: MediaFitMode,
    rotation_degrees: f64,
    effects: Vec<(String, CompositionClipEffectKind)>,
    asset: Option<AssetFacts>,
    teaser_recipe: bool,
    scene_split_pending: bool,
    voiceover_soloed: bool,
    continuation: Option<(usize, usize)>,
}

struct AssetFacts {
    asset_id: String,
    unavailable: Option<String>,
}

impl ClipFacts {
    fn read(workspace: &StudioWorkspace, clip: &TimelineClip) -> Self {
        let selected_ids = workspace.composition.effective_selected_clip_ids();
        let Some(composition) = workspace.composition.active.as_ref() else {
            return Self::empty(selected_ids, clip, workspace);
        };
        let variations = composition.clip_visual_variations(&clip.id);
        let asset = clip_asset(composition, &workspace.composition, clip);
        Self {
            clip_start_us: clip.start_us,
            clip_end_us: clip.start_us.saturating_add(clip.duration_us),
            playhead_us: workspace.composition.playhead_us,
            selection_bounds: selection_bounds(composition, &selected_ids),
            selection_has_visual: selected_ids.iter().any(|clip_id| {
                matches!(
                    clip_kind(composition, clip_id),
                    Some(
                        TimelineClipKind::Video
                            | TimelineClipKind::Image
                            | TimelineClipKind::Text
                            | TimelineClipKind::Quiz
                            | TimelineClipKind::Sequencer
                    )
                )
            }),
            selection_has_audio: selected_ids
                .iter()
                .any(|clip_id| clip_kind(composition, clip_id) == Some(TimelineClipKind::Audio)),
            clipboard_has_clips: workspace.composition.has_clipboard_clips(),
            clipboard_has_attributes: workspace.composition.has_copied_attributes(),
            can_delete: workspace.composition.can_delete_selected(),
            linked_group_len: composition
                .linked_clip_group(&clip.id)
                .map_or(0, |group| group.len()),
            disabled: composition.clip_is_disabled(&clip.id),
            flip_horizontal: variations.flip_horizontal,
            reframe_crop: variations.reframe_crop,
            slow_zoom: variations.slow_zoom,
            subtle_look: variations.subtle_look,
            source_muted: composition.source_audio_is_muted(&clip.id),
            fit_mode: composition.media_fit_mode(&clip.id),
            rotation_degrees: evaluate_property(
                composition,
                &clip.id,
                AnimationProperty::RotationDegrees,
                0,
            ),
            effects: composition
                .clip_effects
                .get(&clip.id)
                .map(|effects| {
                    effects
                        .iter()
                        .map(|effect| (effect.effect_id.clone(), effect.kind))
                        .collect()
                })
                .unwrap_or_default(),
            asset,
            teaser_recipe: composition.teaser_recipes.contains_key(&clip.id),
            scene_split_pending: workspace.composition.scene_split_is_pending(),
            voiceover_soloed: workspace
                .composition
                .voiceover_candidate_track_is_soloed(&clip.id),
            continuation: continue_cuts_availability(
                None,
                Some(composition),
                workspace.composition.edit_revision(),
                workspace.composition.dirty,
            )
            .ok(),
            selected_ids,
        }
    }

    fn empty(
        selected_ids: Vec<String>,
        clip: &TimelineClip,
        workspace: &StudioWorkspace,
    ) -> Self {
        Self {
            clip_start_us: clip.start_us,
            clip_end_us: clip.start_us.saturating_add(clip.duration_us),
            playhead_us: workspace.composition.playhead_us,
            selected_ids,
            selection_bounds: None,
            selection_has_visual: false,
            selection_has_audio: false,
            clipboard_has_clips: workspace.composition.has_clipboard_clips(),
            clipboard_has_attributes: workspace.composition.has_copied_attributes(),
            can_delete: false,
            linked_group_len: 0,
            disabled: false,
            flip_horizontal: false,
            reframe_crop: false,
            slow_zoom: false,
            subtle_look: false,
            source_muted: false,
            fit_mode: MediaFitMode::default(),
            rotation_degrees: 0.0,
            effects: Vec::new(),
            asset: None,
            teaser_recipe: false,
            scene_split_pending: workspace.composition.scene_split_is_pending(),
            voiceover_soloed: false,
            continuation: None,
        }
    }
}

impl ClipFacts {
    fn effect_ids_of(&self, kind: CompositionClipEffectKind) -> Vec<String> {
        self.effects
            .iter()
            .filter(|(_, effect_kind)| *effect_kind == kind)
            .map(|(effect_id, _)| effect_id.clone())
            .collect()
    }
}

fn clip_asset(
    composition: &Composition,
    editor: &CompositionEditorState,
    clip: &TimelineClip,
) -> Option<AssetFacts> {
    let asset_id = match &clip.media {
        Some(TimelineClipMedia::Video { asset_id, .. })
        | Some(TimelineClipMedia::Image { asset_id, .. })
        | Some(TimelineClipMedia::Audio { asset_id, .. }) => asset_id.clone(),
        None => return None,
    };
    let asset = composition.asset(&asset_id)?;
    Some(AssetFacts {
        asset_id,
        unavailable: editor
            .asset_path_unavailable(&asset.asset_id, &asset.path)
            .filter(|(missing, _)| *missing)
            .map(|(_, reason)| reason),
    })
}

fn clip_kind(composition: &Composition, clip_id: &str) -> Option<TimelineClipKind> {
    if composition
        .video_clips
        .iter()
        .any(|clip| clip.clip_id == clip_id)
    {
        Some(TimelineClipKind::Video)
    } else if composition
        .image_clips
        .iter()
        .any(|clip| clip.clip_id == clip_id)
    {
        Some(TimelineClipKind::Image)
    } else if composition
        .text_clips
        .iter()
        .any(|clip| clip.clip_id == clip_id)
    {
        Some(TimelineClipKind::Text)
    } else if composition
        .quiz_clips
        .iter()
        .any(|clip| clip.clip_id == clip_id)
    {
        Some(TimelineClipKind::Quiz)
    } else if composition
        .audio_clips
        .iter()
        .any(|clip| clip.clip_id == clip_id)
    {
        Some(TimelineClipKind::Audio)
    } else if composition
        .image_sequencers
        .iter()
        .any(|instance| instance.instance_id == clip_id)
    {
        Some(TimelineClipKind::Sequencer)
    } else {
        None
    }
}

fn selection_bounds(composition: &Composition, ids: &[String]) -> Option<(i64, i64)> {
    let mut bounds: Option<(i64, i64)> = None;
    for (start_us, duration_us) in clip_ranges(composition)
        .into_iter()
        .filter(|(clip_id, _, _)| ids.iter().any(|selected| selected == clip_id))
        .map(|(_, start_us, duration_us)| (start_us, duration_us))
    {
        let end_us = start_us.saturating_add(duration_us);
        bounds = Some(match bounds {
            Some((first_us, last_us)) => (first_us.min(start_us), last_us.max(end_us)),
            None => (start_us, end_us),
        });
    }
    bounds
}

fn clip_ranges(composition: &Composition) -> Vec<(String, i64, i64)> {
    composition
        .video_clips
        .iter()
        .map(|clip| (clip.clip_id.clone(), clip.start_us, clip.duration_us))
        .chain(
            composition
                .image_clips
                .iter()
                .map(|clip| (clip.clip_id.clone(), clip.start_us, clip.duration_us)),
        )
        .chain(
            composition
                .text_clips
                .iter()
                .map(|clip| (clip.clip_id.clone(), clip.start_us, clip.duration_us)),
        )
        .chain(
            composition
                .quiz_clips
                .iter()
                .map(|clip| (clip.clip_id.clone(), clip.start_us, clip.duration_us)),
        )
        .chain(
            composition
                .audio_clips
                .iter()
                .map(|clip| (clip.clip_id.clone(), clip.start_us, clip.duration_us)),
        )
        .chain(composition.image_sequencers.iter().map(|instance| {
            (
                instance.instance_id.clone(),
                instance.start_us,
                instance.duration_us,
            )
        }))
        .collect()
}

/// Touches qui peuvent désigner une opération presse-papiers, de groupe ou de clip.
const CLIP_SHORTCUT_KEYS: [egui::Key; 6] = [
    egui::Key::C,
    egui::Key::D,
    egui::Key::G,
    egui::Key::S,
    egui::Key::V,
    egui::Key::X,
];

/// Une ligne du menu contextuel exposée au clavier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ClipShortcut {
    Copy,
    Cut,
    Paste,
    Duplicate,
    CopyAttributes,
    PasteAttributes,
    ExtractAudio,
    Group,
    Ungroup,
    CompoundSequence,
    ToggleDisabled,
}

impl ClipShortcut {
    /// Le clavier suit la ligne du menu : l'opération porte sur la sélection courante.
    pub(super) fn apply(self, editor: &mut CompositionEditorState) {
        match self {
            Self::Copy => {
                editor.copy_selected_clips();
            }
            Self::Cut => {
                editor.cut_selected_clips();
            }
            Self::Paste => {
                editor.paste_clips_at_playhead();
            }
            Self::Duplicate => {
                editor.duplicate_selected_clips();
            }
            Self::CopyAttributes => {
                editor.copy_selected_clip_attributes();
            }
            Self::PasteAttributes => {
                editor.paste_attributes_to_selected_clips();
            }
            Self::ExtractAudio => {
                editor.extract_audio_from_selected_video();
            }
            Self::Group => {
                editor.group_selected_clips();
            }
            Self::Ungroup => {
                editor.ungroup_selected_clips();
            }
            Self::CompoundSequence => {
                editor.create_compound_sequence_from_selection();
            }
            Self::ToggleDisabled => {
                editor.toggle_selected_clips_enabled();
            }
        }
    }
}

/// Le raccourci de la ligne concernée pour une touche pressée ; `None` quand la combinaison
/// appartient à un autre geste du ruban (zone In/Out, coupe, suppression).
pub(super) fn clip_shortcut_for(
    modifiers: egui::Modifiers,
    key: egui::Key,
) -> Option<ClipShortcut> {
    if modifiers.alt {
        let plain = !modifiers.command && !modifiers.ctrl && !modifiers.shift;
        return (plain && key == egui::Key::G).then_some(ClipShortcut::CompoundSequence);
    }
    let command = modifiers.command || modifiers.ctrl;
    match (command, modifiers.shift, key) {
        (true, false, egui::Key::C) => Some(ClipShortcut::Copy),
        (true, true, egui::Key::C) => Some(ClipShortcut::CopyAttributes),
        (true, false, egui::Key::X) => Some(ClipShortcut::Cut),
        (true, false, egui::Key::V) => Some(ClipShortcut::Paste),
        (true, true, egui::Key::V) => Some(ClipShortcut::PasteAttributes),
        (true, false, egui::Key::D) => Some(ClipShortcut::Duplicate),
        (true, true, egui::Key::S) => Some(ClipShortcut::ExtractAudio),
        (true, false, egui::Key::G) => Some(ClipShortcut::Group),
        (true, true, egui::Key::G) => Some(ClipShortcut::Ungroup),
        (false, false, egui::Key::V) => Some(ClipShortcut::ToggleDisabled),
        _ => None,
    }
}

/// Le raccourci clip pressé ce cliché, parmi les touches du contrat.
pub(super) fn pressed_clip_shortcut(ctx: &egui::Context) -> Option<ClipShortcut> {
    ctx.input(|input| {
        CLIP_SHORTCUT_KEYS
            .iter()
            .filter(|key| input.key_pressed(**key))
            .find_map(|key| clip_shortcut_for(input.modifiers, *key))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::{AudioClip, VideoClip};

    #[test]
    fn checked_label_keeps_the_indent_of_unchecked_rows() {
        assert_eq!(checked_label("Miroir", true), "✓ Miroir");
        assert_eq!(checked_label("Miroir", false), "  Miroir");
        assert_eq!(
            checked_label("Miroir", true).chars().count(),
            checked_label("Miroir", false).chars().count()
        );
    }

    #[test]
    fn the_variable_speed_row_lands_on_the_tab_that_hosts_the_curve() {
        assert_eq!(speed_tab_index(TimelineClipKind::Video), 2);
        assert_eq!(speed_tab_index(TimelineClipKind::Audio), 1);
        assert_eq!(speed_tab_index(TimelineClipKind::Image), 1);
        assert_eq!(speed_tab_index(TimelineClipKind::Text), 1);
        assert_eq!(speed_tab_index(TimelineClipKind::Quiz), 1);
    }

    fn modifiers(ctrl: bool, shift: bool, alt: bool) -> egui::Modifiers {
        let mut modifiers = egui::Modifiers::NONE;
        modifiers.ctrl = ctrl;
        modifiers.command = ctrl;
        modifiers.shift = shift;
        modifiers.alt = alt;
        modifiers
    }

    #[test]
    fn clip_shortcuts_keep_the_ruler_gestures_untouched() {
        let ctrl = modifiers(true, false, false);
        let ctrl_shift = modifiers(true, true, false);
        let alt = modifiers(false, false, true);
        let plain = modifiers(false, false, false);
        assert_eq!(clip_shortcut_for(ctrl, egui::Key::C), Some(ClipShortcut::Copy));
        assert_eq!(
            clip_shortcut_for(ctrl_shift, egui::Key::C),
            Some(ClipShortcut::CopyAttributes)
        );
        assert_eq!(clip_shortcut_for(ctrl, egui::Key::X), Some(ClipShortcut::Cut));
        assert_eq!(
            clip_shortcut_for(ctrl, egui::Key::V),
            Some(ClipShortcut::Paste)
        );
        assert_eq!(
            clip_shortcut_for(ctrl_shift, egui::Key::V),
            Some(ClipShortcut::PasteAttributes)
        );
        assert_eq!(
            clip_shortcut_for(ctrl, egui::Key::D),
            Some(ClipShortcut::Duplicate)
        );
        assert_eq!(
            clip_shortcut_for(ctrl_shift, egui::Key::S),
            Some(ClipShortcut::ExtractAudio)
        );
        assert_eq!(
            clip_shortcut_for(ctrl, egui::Key::G),
            Some(ClipShortcut::Group)
        );
        assert_eq!(
            clip_shortcut_for(ctrl_shift, egui::Key::G),
            Some(ClipShortcut::Ungroup)
        );
        assert_eq!(
            clip_shortcut_for(alt, egui::Key::G),
            Some(ClipShortcut::CompoundSequence)
        );
        assert_eq!(
            clip_shortcut_for(plain, egui::Key::V),
            Some(ClipShortcut::ToggleDisabled)
        );
        // X et D sans modificateur restent des gestes de la zone In/Out ; S seul n'est rien.
        assert_eq!(clip_shortcut_for(plain, egui::Key::X), None);
        assert_eq!(clip_shortcut_for(plain, egui::Key::D), None);
        assert_eq!(clip_shortcut_for(plain, egui::Key::S), None);
        assert_eq!(clip_shortcut_for(alt, egui::Key::C), None);
    }

    #[test]
    fn right_click_time_reuses_the_ruler_geometry_and_stays_inside_the_clip() {
        // Le ruban affiche t = 4 s à son bord gauche : un clic 2 s plus loin vaut 6 s.
        assert_eq!(
            clip_time_under_cursor(120.0, 4_000_000, 8_000_000, 4.0, 20.0, 50.0),
            Some(6_000_000)
        );
        // Sur le bord gauche du clip, puis après sa fin : aucune position de coupe.
        assert_eq!(
            clip_time_under_cursor(20.0, 4_000_000, 8_000_000, 4.0, 20.0, 50.0),
            None
        );
        assert_eq!(
            clip_time_under_cursor(240.0, 4_000_000, 8_000_000, 4.0, 20.0, 50.0),
            None
        );
    }

    #[test]
    fn split_prefers_the_playhead_and_falls_back_on_the_click() {
        assert_eq!(choose_split_time(0, 10_000_000, 3_000_000, Some(7_000_000)), Some(3_000_000));
        assert_eq!(choose_split_time(0, 10_000_000, 12_000_000, Some(7_000_000)), Some(7_000_000));
        assert_eq!(choose_split_time(0, 10_000_000, 12_000_000, None), None);
        assert_eq!(choose_split_time(0, 10_000_000, 12_000_000, Some(12_000_000)), None);
        assert_eq!(choose_split_time(0, 10_000_000, 0, Some(0)), None);
    }

    #[test]
    fn selection_bounds_spans_every_selected_clip() {
        let mut composition = Composition::blank("project-menu", "Montage menu");
        composition.video_clips.push(VideoClip {
            clip_id: "video-a".to_owned(),
            asset_id: "asset-video".to_owned(),
            track_id: "track-video".to_owned(),
            start_us: 4_000_000,
            source_in_us: 0,
            duration_us: 2_000_000,
        });
        composition.audio_clips.push(AudioClip {
            clip_id: "audio-b".to_owned(),
            asset_id: "asset-audio".to_owned(),
            track_id: "track-audio".to_owned(),
            kind: AudioClipKind::Voiceover,
            start_us: 1_000_000,
            source_in_us: 0,
            duration_us: 8_000_000,
            gain: 0.0,
            fade_in_us: 0,
            fade_out_us: 0,
            narration_text: String::new(),
            voiceover_generation: None,
        });
        let selected = ["video-a".to_owned(), "audio-b".to_owned()];
        assert_eq!(
            selection_bounds(&composition, &selected),
            Some((1_000_000, 9_000_000))
        );
        assert_eq!(selection_bounds(&composition, &["video-a".to_owned()]), Some((4_000_000, 6_000_000)));
        assert_eq!(selection_bounds(&composition, &[]), None);
        assert_eq!(
            clip_kind(&composition, "audio-b"),
            Some(TimelineClipKind::Audio)
        );
        assert_eq!(clip_kind(&composition, "inconnu"), None);
    }

    #[test]
    fn image_sequencer_is_a_visual_clip_with_selection_bounds() {
        let mut composition = Composition::blank("project-menu", "Montage menu");
        composition.image_sequencers.push(
            crate::editing_studio::image_sequencer::ImageSequencerInstance::new(
                "sequencer-a",
                "track-sequencer",
                3_000_000,
                2_000_000,
                vec![crate::editing_studio::image_sequencer::SequencerSlot::new(
                    "slot-a",
                    0,
                    Some("asset-image".to_owned()),
                    2_000_000,
                )],
            ),
        );

        assert_eq!(
            clip_kind(&composition, "sequencer-a"),
            Some(TimelineClipKind::Sequencer)
        );
        assert_eq!(
            selection_bounds(&composition, &["sequencer-a".to_owned()]),
            Some((3_000_000, 5_000_000))
        );
    }
}
