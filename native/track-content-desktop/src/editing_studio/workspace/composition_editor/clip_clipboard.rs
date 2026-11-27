use super::*;

use std::process::Command;

use crate::editing_studio::{
    AnimationProperty, CanvasBackgroundMode, ClipVisualVariation, ClipVisualVariations,
    Composition, CompositionAsset, CompositionClipEffect, CompositionKeyframe,
    CompositionRenderEngine, KeyframeInterpolation, MediaFitMode, TextClipBoxStyle, TimelineEdit,
    detect_scene_change_times_in_range, frame_to_us, max_keyframe_frame,
    nearest_unblocked_range_start, scale_video_time_us, us_to_frame, validate_video_playback_rate,
};

/// Une occurrence de timeline capturée par `Ctrl+C`, prête à être reconstruite ailleurs.
#[derive(Clone, Debug)]
pub(crate) enum ClipboardClipItem {
    Video {
        clip: crate::editing_studio::VideoClip,
        asset: Option<CompositionAsset>,
        playback_rate: f64,
        fit_mode: MediaFitMode,
        background_mode: CanvasBackgroundMode,
        background_color: Option<String>,
        variations: ClipVisualVariations,
        source_audio_muted: bool,
        effects: Vec<CompositionClipEffect>,
        keyframes: Vec<CompositionKeyframe>,
        disabled: bool,
    },
    Image {
        clip: crate::editing_studio::ImageClip,
        asset: Option<CompositionAsset>,
        fit_mode: MediaFitMode,
        background_mode: CanvasBackgroundMode,
        background_color: Option<String>,
        effects: Vec<CompositionClipEffect>,
        keyframes: Vec<CompositionKeyframe>,
        disabled: bool,
    },
    Text {
        clip: crate::editing_studio::TextClip,
        keyframes: Vec<CompositionKeyframe>,
        disabled: bool,
    },
    Audio {
        clip: crate::editing_studio::AudioClip,
        asset: Option<CompositionAsset>,
        keyframes: Vec<CompositionKeyframe>,
        disabled: bool,
    },
    Quiz {
        clip: crate::editing_studio::QuizClip,
        fit_mode: MediaFitMode,
        background_mode: CanvasBackgroundMode,
        background_color: Option<String>,
        keyframes: Vec<CompositionKeyframe>,
        disabled: bool,
    },
}

impl ClipboardClipItem {
    pub(super) fn clip_id(&self) -> &str {
        match self {
            Self::Video { clip, .. } => &clip.clip_id,
            Self::Image { clip, .. } => &clip.clip_id,
            Self::Text { clip, .. } => &clip.clip_id,
            Self::Audio { clip, .. } => &clip.clip_id,
            Self::Quiz { clip, .. } => &clip.clip_id,
        }
    }

    pub(super) fn start_us(&self) -> i64 {
        match self {
            Self::Video { clip, .. } => clip.start_us,
            Self::Image { clip, .. } => clip.start_us,
            Self::Text { clip, .. } => clip.start_us,
            Self::Audio { clip, .. } => clip.start_us,
            Self::Quiz { clip, .. } => clip.start_us,
        }
    }

    pub(super) fn duration_us(&self) -> i64 {
        match self {
            Self::Video { clip, .. } => clip.duration_us,
            Self::Image { clip, .. } => clip.duration_us,
            Self::Text { clip, .. } => clip.duration_us,
            Self::Audio { clip, .. } => clip.duration_us,
            Self::Quiz { clip, .. } => clip.duration_us,
        }
    }

    pub(super) fn track_id(&self) -> &str {
        match self {
            Self::Video { clip, .. } => &clip.track_id,
            Self::Image { clip, .. } => &clip.track_id,
            Self::Text { clip, .. } => &clip.track_id,
            Self::Audio { clip, .. } => &clip.track_id,
            Self::Quiz { clip, .. } => &clip.track_id,
        }
    }

    pub(super) fn asset(&self) -> Option<&CompositionAsset> {
        match self {
            Self::Video { asset, .. } | Self::Image { asset, .. } | Self::Audio { asset, .. } => {
                asset.as_ref()
            }
            Self::Text { .. } | Self::Quiz { .. } => None,
        }
    }

    fn effects(&self) -> &[CompositionClipEffect] {
        match self {
            Self::Video { effects, .. } | Self::Image { effects, .. } => effects,
            Self::Text { .. } | Self::Audio { .. } | Self::Quiz { .. } => &[],
        }
    }

    fn keyframes(&self) -> &[CompositionKeyframe] {
        match self {
            Self::Video { keyframes, .. }
            | Self::Image { keyframes, .. }
            | Self::Text { keyframes, .. }
            | Self::Audio { keyframes, .. }
            | Self::Quiz { keyframes, .. } => keyframes,
        }
    }

    fn is_disabled(&self) -> bool {
        match self {
            Self::Video { disabled, .. }
            | Self::Image { disabled, .. }
            | Self::Text { disabled, .. }
            | Self::Audio { disabled, .. }
            | Self::Quiz { disabled, .. } => *disabled,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct ClipClipboardPayload {
    /// `start_us` minimal de la sélection ; origine des décalages relatifs au collage.
    anchor_start_us: i64,
    items: Vec<ClipboardClipItem>,
    /// Groupes liés internes à la sélection, exprimés en indices dans `items`.
    linked_item_indices: Vec<Vec<usize>>,
}

#[derive(Clone, Debug)]
pub(crate) struct CopiedClipAttributes {
    fit_mode: Option<MediaFitMode>,
    background_mode: Option<CanvasBackgroundMode>,
    background_color: Option<String>,
    playback_rate: Option<f64>,
    variations: Option<ClipVisualVariations>,
    source_audio_muted: Option<bool>,
    effects: Vec<CompositionClipEffect>,
    /// Keyframes normalisées en progression `0.0..=1.0` pour survivre à un changement de durée.
    normalized_keyframes: Vec<(AnimationProperty, f64, f64, KeyframeInterpolation)>,
    text_style: Option<CopiedTextStyle>,
    audio_style: Option<CopiedAudioStyle>,
}

#[derive(Clone, Debug)]
pub(crate) struct CopiedTextStyle {
    font_size_px: f32,
    color_hex: String,
    x_percent: f32,
    y_percent: f32,
    alignment: crate::editing_studio::TextAlignment,
    bold: bool,
    box_style: Option<TextClipBoxStyle>,
}

#[derive(Clone, Debug)]
pub(crate) struct CopiedAudioStyle {
    gain: f32,
    fade_in_us: i64,
    fade_out_us: i64,
}

pub(crate) struct SceneSplitWorkerMessage {
    project_id: String,
    composition_id: String,
    clip_id: String,
    /// Frontières de plan en temps absolu du fichier source, telles que ffmpeg les signale.
    result: Result<Vec<i64>, String>,
}

/// Prolonge un clip sans média lorsqu'aucun voisin ne borne sa piste.
const EXTEND_STEP_US: i64 = 2_000_000;

/// Ce que l'extension IA a pu déduire de la piste et du fichier source.
enum ExtendPlan {
    /// Clip média : `TimelineEdit::SetBounds` sait le repositionner.
    Bounds {
        start_us: i64,
        source_in_us: i64,
        duration_us: i64,
    },
    /// Clip texte : `SetBounds` le refuse, il passe par une mutation directe du candidat.
    TextBounds { start_us: i64, duration_us: i64 },
    /// Rien à étendre : message affiché comme information, pas comme erreur.
    Exhausted(String),
}

/// Issue du choix de piste pour l'extraction du son d'un rush.
struct AudioExtractionPlan {
    target_track_id: String,
    creates_track: bool,
}

impl CompositionEditorState {
    /// Sélection multi + clip principal, ordonnée de façon déterministe sur la timeline.
    pub fn effective_selected_clip_ids(&self) -> Vec<String> {
        let Some(composition) = self.active.as_ref() else {
            return Vec::new();
        };
        let mut ids = self.selected_clip_ids.iter().cloned().collect::<Vec<_>>();
        if let Some(clip_id) = self.selected_clip_id.as_ref()
            && !ids.iter().any(|existing| existing == clip_id)
        {
            ids.push(clip_id.clone());
        }
        ids.retain(|clip_id| composition.clip_exists(clip_id));
        let untracked = composition.tracks.len();
        ids.sort_by(|left, right| {
            timing_sort_key(composition, left, untracked).cmp(&timing_sort_key(
                composition,
                right,
                untracked,
            ))
        });
        ids
    }

    pub(crate) fn has_clipboard_clips(&self) -> bool {
        self.clip_clipboard
            .as_ref()
            .is_some_and(|payload| !payload.items.is_empty())
    }

    pub(crate) fn has_copied_attributes(&self) -> bool {
        self.attribute_clipboard.is_some()
    }

    /// `Ctrl+C` — capture la sélection avec ses attributs de présentation et son média.
    pub fn copy_selected_clips(&mut self) -> usize {
        let ids = self.effective_selected_clip_ids();
        if ids.is_empty() {
            return 0;
        }
        let payload = self.active.as_ref().and_then(|composition| {
            let items = ids
                .iter()
                .filter_map(|clip_id| clipboard_item(composition, clip_id))
                .collect::<Vec<_>>();
            let anchor_start_us = items.iter().map(ClipboardClipItem::start_us).min()?;
            Some(ClipClipboardPayload {
                anchor_start_us,
                linked_item_indices: payload_linked_groups(composition, &ids, &items),
                items,
            })
        });
        let Some(payload) = payload else {
            return 0;
        };
        let count = payload.items.len();
        self.clip_clipboard = Some(payload);
        self.notice = Some(format!("{} clip(s) copié(s).", count));
        count
    }

    /// `Ctrl+X` — copie puis retire la sélection ; les trous de timeline sont conservés.
    pub fn cut_selected_clips(&mut self) -> usize {
        if self.read_only() {
            self.reject_read_only_edit();
            return 0;
        }
        let count = self.copy_selected_clips();
        if count == 0 {
            return 0;
        }
        if self.remove_selected() {
            self.notice = Some(format!("{} clip(s) coupé(s).", count));
        }
        count
    }

    /// `Ctrl+V` — reconstruit la sélection au point de lecture en évitant les collisions.
    pub fn paste_clips_at_playhead(&mut self) -> Vec<String> {
        if self.read_only() {
            self.reject_read_only_edit();
            return Vec::new();
        }
        let Some(payload) = self.clip_clipboard.clone() else {
            self.error = Some("Le presse-papiers ne contient aucun clip.".into());
            return Vec::new();
        };
        if payload.items.is_empty() {
            self.error = Some("Le presse-papiers ne contient aucun clip.".into());
            return Vec::new();
        }
        let Some(mut candidate) = self.active.clone() else {
            self.error = Some("Aucun montage actif ne peut recevoir les clips collés.".into());
            return Vec::new();
        };
        let base_start_us = self.playhead_us.max(0);
        let selected_track_id = self.selected_track_id.clone();
        let single_item = payload.items.len() == 1;
        let mut new_ids = Vec::with_capacity(payload.items.len());
        for item in &payload.items {
            let duration_us = item.duration_us();
            if duration_us <= 0 {
                self.error = Some("Un clip copié a une durée nulle ; collage annulé.".into());
                return Vec::new();
            }
            let relative_offset_us = item
                .start_us()
                .saturating_sub(payload.anchor_start_us)
                .max(0);
            let requested_start_us = base_start_us.saturating_add(relative_offset_us);
            let Some(target_track_id) = paste_target_track(
                &mut candidate,
                item.track_id(),
                selected_track_id.as_deref(),
                single_item,
            ) else {
                self.error = Some(
                    "Le montage a atteint le nombre maximal de pistes ; collage annulé.".into(),
                );
                return Vec::new();
            };
            let safe_start_us = unblocked_track_start(
                &candidate,
                &target_track_id,
                requested_start_us,
                duration_us,
            )
            .unwrap_or(requested_start_us);
            let new_clip_id = new_clip_id();
            if let Err(error) = insert_pasted_clip(
                &mut candidate,
                item,
                &new_clip_id,
                &target_track_id,
                safe_start_us,
            ) {
                self.error = Some(error);
                return Vec::new();
            }
            new_ids.push(new_clip_id);
        }
        for group in &payload.linked_item_indices {
            let linked = group
                .iter()
                .filter_map(|index| new_ids.get(*index).cloned())
                .collect::<Vec<_>>();
            if linked.len() >= 2
                && let Err(error) = candidate.link_clip_group(linked)
            {
                self.error = Some(error);
                return Vec::new();
            }
        }
        if let Err(error) = candidate.validate() {
            self.error = Some(format!("Le collage ne peut pas être appliqué : {error}"));
            return Vec::new();
        }
        self.commit_candidate(
            candidate,
            &new_ids,
            &format!("{} clip(s) collé(s).", new_ids.len()),
        );
        new_ids
    }

    /// `Ctrl+D` — recopie la sélection juste après sa fin, sans toucher aux presse-papiers.
    pub fn duplicate_selected_clips(&mut self) -> Vec<String> {
        if self.read_only() {
            self.reject_read_only_edit();
            return Vec::new();
        }
        let ids = self.effective_selected_clip_ids();
        if ids.is_empty() {
            self.error = Some("Sélectionne au moins un clip à dupliquer.".into());
            return Vec::new();
        }
        let Some(selection_end_us) = self.active.as_ref().and_then(|composition| {
            ids.iter()
                .filter_map(|clip_id| {
                    composition
                        .clip_timing_on_track(clip_id)
                        .map(|(start_us, duration_us, _)| start_us.saturating_add(duration_us))
                })
                .max()
        }) else {
            return Vec::new();
        };
        let clipboard_before = self.clip_clipboard.clone();
        let playhead_before = self.playhead_us;
        let selected_track_before = self.selected_track_id.take();
        self.playhead_us = selection_end_us;
        let pasted = if self.copy_selected_clips() == 0 {
            Vec::new()
        } else {
            let pasted = self.paste_clips_at_playhead();
            if pasted.is_empty() {
                Vec::new()
            } else {
                self.notice = Some(format!("{} clip(s) dupliqué(s).", pasted.len()));
                pasted
            }
        };
        self.selected_track_id = selected_track_before;
        self.clip_clipboard = clipboard_before;
        self.playhead_us = playhead_before;
        pasted
    }

    /// `Ctrl+Maj+C` — ne capture que la présentation du clip principal.
    pub fn copy_selected_clip_attributes(&mut self) -> bool {
        let primary = self
            .selected_clip_id
            .clone()
            .or_else(|| self.effective_selected_clip_ids().into_iter().next());
        let Some(clip_id) = primary else {
            self.error = Some("Sélectionne un clip dont copier les attributs.".into());
            return false;
        };
        let attributes = self
            .active
            .as_ref()
            .and_then(|composition| copied_attributes(composition, &clip_id));
        let Some(attributes) = attributes else {
            self.error = Some("Ce clip n'existe plus dans le montage actif.".into());
            return false;
        };
        self.attribute_clipboard = Some(attributes);
        self.notice = Some("Attributs du clip copiés.".into());
        true
    }

    /// `Ctrl+Maj+V` — applique la présentation copiée à chaque clip sélectionné compatible.
    pub fn paste_attributes_to_selected_clips(&mut self) -> usize {
        if self.read_only() {
            self.reject_read_only_edit();
            return 0;
        }
        let Some(attributes) = self.attribute_clipboard.clone() else {
            self.error = Some("Aucun attribut de clip n'a été copié.".into());
            return 0;
        };
        let ids = self.effective_selected_clip_ids();
        if ids.is_empty() {
            self.error = Some("Sélectionne les clips à mettre en forme.".into());
            return 0;
        }
        let Some(mut candidate) = self.active.clone() else {
            self.error = Some("Aucun montage actif ne peut recevoir ces attributs.".into());
            return 0;
        };
        let mut applied = 0_usize;
        let mut skipped_locked = 0_usize;
        let mut skipped_kind = 0_usize;
        for clip_id in &ids {
            if candidate
                .track_id_for_clip(clip_id)
                .is_some_and(|track_id| candidate.track_is_locked(track_id))
            {
                skipped_locked += 1;
                continue;
            }
            match apply_copied_attributes(&mut candidate, clip_id, &attributes) {
                Ok(true) => applied += 1,
                Ok(false) => skipped_kind += 1,
                Err(error) => {
                    self.error = Some(error);
                    return 0;
                }
            }
        }
        if applied == 0 {
            self.error = Some(if skipped_locked > 0 && skipped_kind == 0 {
                "Toutes les pistes de la sélection sont verrouillées.".into()
            } else {
                "Aucun clip sélectionné n'est compatible avec ces attributs.".into()
            });
            return 0;
        }
        if let Err(error) = candidate.validate() {
            self.error = Some(format!(
                "Le collage des attributs ne peut pas être appliqué : {error}"
            ));
            return 0;
        }
        self.commit_candidate(
            candidate,
            &[],
            &format!("Attributs appliqués à {} clip(s).", applied),
        );
        applied
    }

    /// `V` — réactive uniquement si toute la sélection était désactivée.
    pub fn toggle_selected_clips_enabled(&mut self) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        let ids = self.effective_selected_clip_ids();
        if ids.is_empty() {
            self.error = Some("Sélectionne au moins un clip à activer ou désactiver.".into());
            return false;
        }
        let reactivate = self.active.as_ref().is_some_and(|composition| {
            ids.iter()
                .all(|clip_id| composition.clip_is_disabled(clip_id))
        });
        let count = ids.len();
        let applied = self.apply_edit(TimelineEdit::SetClipsEnabled {
            clip_ids: ids,
            enabled: reactivate,
        });
        if applied {
            self.notice = Some(format!(
                "{count} clip(s) {}.",
                if reactivate {
                    "réactivé(s)"
                } else {
                    "désactivé(s)"
                }
            ));
        }
        applied
    }

    /// `Ctrl+Maj+S` — pose le son d'un rush vidéo sur une piste audio libre.
    pub fn extract_audio_from_selected_video(&mut self) -> Option<String> {
        let ids = self.effective_selected_clip_ids();
        let plan = self.active.as_ref().and_then(|composition| {
            let clip = ids.iter().find_map(|clip_id| {
                composition
                    .video_clips
                    .iter()
                    .find(|candidate| candidate.clip_id == *clip_id)
            })?;
            Some((clip.clip_id.clone(), extraction_plan(composition, clip)))
        });
        let Some((video_clip_id, plan)) = plan else {
            self.error = Some(
                "Sélectionne un clip vidéo pour extraire le son de son fichier source.".into(),
            );
            return None;
        };
        let AudioExtractionPlan {
            target_track_id,
            creates_track,
        } = match plan {
            Ok(plan) => plan,
            Err(message) => {
                self.error = Some(message);
                return None;
            }
        };
        let audio_clip_id = new_clip_id();
        let edits = if creates_track {
            vec![
                TimelineEdit::AddTrack {
                    track_id: target_track_id.clone(),
                    name: "Audio extrait".into(),
                },
                TimelineEdit::ExtractVideoAudio {
                    video_clip_id,
                    audio_clip_id: audio_clip_id.clone(),
                    target_track_id,
                },
            ]
        } else {
            vec![TimelineEdit::ExtractVideoAudio {
                video_clip_id,
                audio_clip_id: audio_clip_id.clone(),
                target_track_id,
            }]
        };
        if !self.apply_edits(&edits) {
            return None;
        }
        self.notice = Some("Le son du rush a été extrait sur une piste audio séparée.".into());
        Some(audio_clip_id)
    }

    /// `Ctrl+G` — lie les clips sélectionnés pour qu'ils se déplacent ensemble.
    pub fn group_selected_clips(&mut self) -> bool {
        let ids = self.effective_selected_clip_ids();
        if ids.len() < 2 {
            self.error = Some("Sélectionne au moins deux clips à grouper.".into());
            return false;
        }
        self.apply_candidate_change(
            move |composition| composition.link_clip_group(ids).map(|_| ()),
            "Clips groupés ; annuler restaure les liaisons précédentes.".into(),
        )
    }

    /// `Ctrl+Maj+G` — retire chaque clip sélectionné de son groupe lié ou gabarit.
    pub fn ungroup_selected_clips(&mut self) -> bool {
        let ids = self.effective_selected_clip_ids();
        if ids.is_empty() {
            self.error = Some("Sélectionne les clips à séparer.".into());
            return false;
        }
        self.apply_candidate_change(
            move |composition| {
                let template_instances = composition
                    .template_instances
                    .iter()
                    .filter(|instance| {
                        ids.iter().any(|clip_id| {
                            instance.master_clip_id == *clip_id
                                || instance.member_clip_ids.iter().any(|id| id == clip_id)
                        })
                    })
                    .cloned()
                    .collect::<Vec<_>>();
                let detached = !template_instances.is_empty();
                for instance in &template_instances {
                    composition
                        .template_instances
                        .retain(|entry| entry.instance_id != instance.instance_id);
                    for group in &mut composition.linked_clip_groups {
                        group.retain(|clip_id| !instance.member_clip_ids.contains(clip_id));
                    }
                }
                if detached {
                    composition.normalize_linked_clip_groups();
                }
                let unlinked = ids
                    .iter()
                    .filter(|clip_id| composition.unlink_clip(clip_id))
                    .count();
                if !detached && unlinked == 0 {
                    return Err("Aucun de ces clips n'appartient à un groupe lié.".into());
                }
                Ok(())
            },
            "Groupes liés séparés.".into(),
        )
    }

    /// `Alt+G` — range la sélection dans une séquence narrative (pas un clip imbriqué).
    pub fn create_compound_sequence_from_selection(&mut self) -> Option<String> {
        let ids = self.effective_selected_clip_ids();
        if ids.is_empty() {
            self.error = Some("Sélectionne les clips à regrouper en séquence.".into());
            return None;
        }
        if ids.len() == 1
            && self.active.as_ref().is_some_and(|composition| {
                composition
                    .quiz_clips
                    .iter()
                    .any(|clip| clip.clip_id == ids[0])
            })
        {
            let quiz_clip_id = ids[0].clone();
            if self.unpack_quiz_clip_to_layers(&quiz_clip_id) {
                self.notice = Some("Le clip Quiz a été éclaté en calques natifs.".into());
            }
            return None;
        }
        let sequence_id = format!("seq-{}", uuid::Uuid::new_v4());
        let (sequence_name, spans_several_tracks) = self
            .active
            .as_ref()
            .map(|composition| sequence_plan(composition, &ids))
            .unwrap_or_else(|| ("Sous-projet 1".to_owned(), false));
        let link_group = spans_several_tracks;
        let clip_ids = ids.clone();
        let sequence_id_for_edit = sequence_id.clone();
        let applied = self.apply_candidate_change(
            move |composition| {
                composition.create_sequence(&sequence_id_for_edit, &sequence_name)?;
                for clip_id in &clip_ids {
                    composition.add_clip_to_sequence(&sequence_id_for_edit, clip_id)?;
                }
                if link_group && clip_ids.len() >= 2 {
                    composition.link_clip_group(clip_ids.clone())?;
                }
                Ok(())
            },
            "Séquence narrative créée ; elle ordonne les clips sélectionnés sans les imbriquer."
                .into(),
        );
        if !applied {
            return None;
        }
        Some(sequence_id)
    }

    /// Extension IA : allonge le clip jusqu'à son voisin, dans la limite du fichier source.
    pub fn extend_selected_clip_ai(&mut self) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        let primary = self
            .selected_clip_id
            .clone()
            .or_else(|| self.effective_selected_clip_ids().into_iter().next());
        let Some(clip_id) = primary else {
            self.error = Some("Sélectionne un clip à prolonger.".into());
            return false;
        };
        let plan = self
            .active
            .as_ref()
            .map(|composition| extend_plan(composition, &clip_id));
        match plan {
            None => {
                self.error = Some("Aucun montage actif.".into());
                false
            }
            Some(Err(error)) => {
                self.error = Some(error);
                false
            }
            Some(Ok(ExtendPlan::Exhausted(notice))) => {
                self.notice = Some(notice);
                false
            }
            Some(Ok(ExtendPlan::TextBounds {
                start_us,
                duration_us,
            })) => self.apply_candidate_change(
                move |composition| {
                    set_text_clip_bounds(composition, &clip_id, start_us, duration_us)
                },
                "Clip texte prolongé sur la piste.".into(),
            ),
            Some(Ok(ExtendPlan::Bounds {
                start_us,
                source_in_us,
                duration_us,
            })) => self.apply_edit(TimelineEdit::SetBounds {
                clip_id,
                start_us,
                source_in_us,
                duration_us,
            }),
        }
    }

    /// Ouvre le sélecteur de fichiers puis repointe **ce** clip sur le nouveau média.
    pub fn request_single_clip_replacement(&mut self, clip_id: &str, ctx: &egui::Context) {
        if self.read_only() {
            self.reject_read_only_edit();
            return;
        }
        if self.media_import_pending() {
            self.error = Some("Attends la fin de l’enregistrement ou de l’import en cours.".into());
            return;
        }
        if self.project_id.trim().is_empty() {
            self.error = Some("Sélectionne un projet avant de remplacer un clip.".into());
            return;
        }
        let request = self.active.as_ref().map(|composition| {
            replacement_request(composition, clip_id).map(|(intent, track_id, asset_id)| {
                (intent, track_id, composition.asset(&asset_id).is_some())
            })
        });
        let Some(Some((intent, track_id, asset_present))) = request else {
            self.error = Some(
                "Seuls les clips vidéo, image ou audio dont le média est référencé peuvent être \
                 remplacés par un fichier."
                    .into(),
            );
            return;
        };
        if !asset_present {
            self.error = Some("Le média de ce clip est absent de la composition.".into());
            return;
        }
        self.pending_clip_replace_id = Some(clip_id.to_owned());
        self.open_media_file_dialog(intent, track_id, None, ctx);
    }

    /// Finalise « Remplacer le clip » : le média importé ne repointe que ce clip-là.
    pub(crate) fn commit_single_clip_replacement(
        &mut self,
        asset: CompositionAsset,
        clip_id: &str,
    ) {
        if self.read_only() {
            self.reject_read_only_edit();
            remove_imported_asset(asset);
            return;
        }
        let Some(mut candidate) = self.active.clone() else {
            remove_imported_asset(asset);
            self.error = Some("Aucun montage actif pour recevoir le média de remplacement.".into());
            return;
        };
        let replaceable = candidate.clip_exists(clip_id)
            && !candidate
                .track_id_for_clip(clip_id)
                .is_some_and(|track_id| candidate.track_is_locked(track_id));
        if !replaceable {
            remove_imported_asset(asset);
            self.error = Some(
                "Le clip à remplacer a disparu ou sa piste est verrouillée ; média écarté.".into(),
            );
            return;
        }
        let replacement_path = asset.path.clone();
        let existing_asset_id = candidate
            .assets
            .iter()
            .find(|existing| {
                existing.asset_id == asset.asset_id
                    || (existing.sha256.eq_ignore_ascii_case(&asset.sha256)
                        && existing.path == asset.path)
            })
            .map(|existing| existing.asset_id.clone());
        let new_asset_id = match existing_asset_id.as_ref() {
            Some(existing_id) => existing_id.clone(),
            None => {
                let id = asset.asset_id.clone();
                candidate.assets.push(asset.clone());
                id
            }
        };
        match candidate.apply_timeline_edit(&TimelineEdit::ReplaceClipAsset {
            clip_id: clip_id.to_owned(),
            new_asset_id: new_asset_id.clone(),
        }) {
            Ok(_) => {
                if let Err(error) = candidate.validate() {
                    if existing_asset_id.is_none() {
                        remove_imported_asset(asset);
                    }
                    self.error = Some(format!(
                        "Le média choisi ne peut pas remplacer ce clip : {error}"
                    ));
                    return;
                }
                let notice =
                    "Le clip pointe désormais le média que tu viens de choisir.".to_owned();
                self.commit_candidate(candidate, &[clip_id.to_owned()], &notice);
                self.invalidate_asset_previews();
                self.asset_path_statuses
                    .insert(new_asset_id, (replacement_path, None));
            }
            Err(error) => {
                if existing_asset_id.is_none() {
                    remove_imported_asset(asset);
                }
                self.error = Some(error);
            }
        }
    }

    /// `true` pendant qu'un fil de détection de scènes tient déjà le rush.
    pub fn scene_split_is_pending(&self) -> bool {
        self.scene_split_rx.is_some()
    }

    /// Division de scènes : l'analyse ffmpeg tourne hors du thread d'interface.
    pub fn start_scene_detection_split(&mut self, clip_id: &str, ctx: &egui::Context) {
        if self.read_only() {
            self.reject_read_only_edit();
            return;
        }
        if self.media_import_pending() {
            self.error = Some("Attends la fin de l’opération média en cours.".into());
            return;
        }
        if self.scene_split_rx.is_some() {
            self.error = Some("Une détection de scènes est déjà en cours.".into());
            return;
        }
        let job = self
            .active
            .as_ref()
            .map(|composition| scene_split_job(composition, clip_id))
            .ok_or_else(|| {
                "Seul un clip vidéo dont le média est référencé peut être divisé par scène."
                    .to_owned()
            });
        let job = match job {
            Ok(job) => job,
            Err(error) => {
                self.error = Some(error);
                return;
            }
        };
        let (path, source_in_us, source_duration_us) = match job {
            Ok(job) => job,
            Err(error) => {
                self.error = Some(error);
                return;
            }
        };
        let Some(composition) = self.active.as_ref() else {
            return;
        };
        let (project_id, composition_id) =
            (self.project_id.clone(), composition.composition_id.clone());
        let worker_clip_id = clip_id.to_owned();
        let (tx, rx) = mpsc::channel();
        self.scene_split_rx = Some(rx);
        let repaint = ctx.clone();
        let spawned = thread::Builder::new()
            .name("studio-scene-split-worker".into())
            .spawn(move || {
                let result =
                    detect_scene_change_times_in_range(&path, source_in_us, source_duration_us)
                        .map(|analysis| analysis.source_times_us);
                let _ = tx.send(SceneSplitWorkerMessage {
                    project_id,
                    composition_id,
                    clip_id: worker_clip_id,
                    result,
                });
                repaint.request_repaint();
            });
        if let Err(error) = spawned {
            self.scene_split_rx = None;
            self.error = Some(format!(
                "Impossible de lancer la détection de scènes : {error}"
            ));
            return;
        }
        self.notice = Some("Détection des changements de plan en cours…".into());
        ctx.request_repaint_after(Duration::from_millis(180));
    }

    pub(crate) fn poll_scene_split(&mut self, ctx: &egui::Context) {
        let Some(outcome) = self.scene_split_rx.as_ref().map(|rx| rx.try_recv()) else {
            return;
        };
        match outcome {
            Ok(message) => {
                self.scene_split_rx = None;
                let current = message.project_id == self.project_id
                    && self
                        .active
                        .as_ref()
                        .is_some_and(|active| active.composition_id == message.composition_id);
                if !current {
                    self.error = Some(
                        "Le projet ou le montage a changé ; la division de scènes est annulée."
                            .into(),
                    );
                } else {
                    let (splits, error) = match message.result {
                        Ok(source_times_us) => scene_split_edits(
                            self.active.as_ref(),
                            &message.clip_id,
                            &source_times_us,
                        ),
                        Err(error) => (Vec::new(), Some(error)),
                    };
                    if let Some(error) = error {
                        self.error = Some(error);
                    } else if splits.is_empty() {
                        self.notice =
                            Some("Aucun changement de plan exploitable dans ce rush.".into());
                    } else if self.apply_edits(&splits) {
                        self.notice =
                            Some(format!("Rush divisé en {} segments.", splits.len() + 1));
                    }
                }
                ctx.request_repaint();
            }
            Err(TryRecvError::Disconnected) => {
                self.scene_split_rx = None;
                self.error = Some("La détection de scènes s’est interrompue.".into());
                ctx.request_repaint();
            }
            Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(180)),
        }
    }

    /// « Ouvrir l'emplacement du fichier » — sélectionne le média dans l'explorateur Windows.
    pub fn open_clip_file_location(&mut self, clip_id: &str) {
        let path = self.active.as_ref().and_then(|composition| {
            composition
                .asset(media_asset_id(composition, clip_id)?)
                .map(|asset| PathBuf::from(&asset.path))
        });
        let Some(path) = path else {
            self.error = Some(
                "Seuls les clips vidéo, image ou audio dont le média est référencé ont un fichier \
                 à ouvrir."
                    .into(),
            );
            return;
        };
        if !path.is_file() {
            self.error = Some(format!(
                "Le fichier {} est introuvable ; importe-le à nouveau avant de l'ouvrir.",
                path.display()
            ));
            return;
        }
        let display_path = path.display().to_string();
        match thread::Builder::new()
            .name("studio-open-clip-explorer".into())
            .spawn(move || {
                let _ = Command::new("explorer.exe")
                    .arg("/select,")
                    .arg(&path)
                    .spawn();
            }) {
            Ok(_) => self.notice = Some(format!("Emplacement ouvert : {display_path}")),
            Err(error) => {
                self.error = Some(format!(
                    "Impossible d'ouvrir l'emplacement du fichier : {error}"
                ))
            }
        }
    }

    /// Enregistre une mutation directe déjà validée, en un seul pas d'annulation.
    pub(super) fn commit_candidate(
        &mut self,
        candidate: Composition,
        select: &[String],
        notice: &str,
    ) {
        self.snapshot_undo();
        self.active = Some(candidate);
        self.clear_stale_selection();
        if !select.is_empty() {
            self.set_selected_clips(select.iter().cloned().collect::<HashSet<String>>());
        }
        self.set_playhead_us(self.playhead_us);
        self.mark_changed();
        self.notice = Some(notice.to_owned());
    }

    /// Commit atomique d'une mutation directe du candidat (groupes liés, ordre narratif).
    fn apply_candidate_change(
        &mut self,
        change: impl FnOnce(&mut Composition) -> Result<(), String>,
        success_notice: String,
    ) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        let Some(mut candidate) = self.active.clone() else {
            self.error = Some("Aucun montage actif.".into());
            return false;
        };
        if let Err(error) = change(&mut candidate) {
            self.error = Some(error);
            return false;
        }
        if let Err(error) = candidate.validate() {
            self.error = Some(error);
            return false;
        }
        self.commit_candidate(candidate, &[], &success_notice);
        true
    }
}

fn timing_sort_key(
    composition: &Composition,
    clip_id: &str,
    untracked: usize,
) -> (i64, usize, String) {
    composition
        .clip_timing_on_track(clip_id)
        .map(|(start_us, _, track_id)| {
            (
                start_us,
                composition.track_index(track_id).unwrap_or(untracked),
                clip_id.to_owned(),
            )
        })
        .unwrap_or((i64::MAX, untracked, clip_id.to_owned()))
}

pub(super) fn new_clip_id() -> String {
    format!("clip-{}", uuid::Uuid::new_v4())
}

fn new_effect_id() -> String {
    format!("effect-{}", uuid::Uuid::new_v4())
}

fn replacement_request(
    composition: &Composition,
    clip_id: &str,
) -> Option<(ImportIntent, Option<String>, String)> {
    if let Some(clip) = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
    {
        return Some((
            ImportIntent::Video,
            request_track(composition, clip_id),
            clip.asset_id.clone(),
        ));
    }
    if let Some(clip) = composition
        .image_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
    {
        return Some((
            ImportIntent::Image,
            request_track(composition, clip_id),
            clip.asset_id.clone(),
        ));
    }
    let clip = composition
        .audio_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)?;
    Some((
        ImportIntent::Audio(clip.kind),
        request_track(composition, clip_id),
        clip.asset_id.clone(),
    ))
}

fn request_track(composition: &Composition, clip_id: &str) -> Option<String> {
    let track_id = composition.track_id_for_clip(clip_id)?.to_owned();
    (!composition.track_is_locked(&track_id)).then_some(track_id)
}

/// Piste cible d'un collage : la piste sélectionnée pour un clip unique, sinon celle d'origine.
fn paste_target_track(
    composition: &mut Composition,
    origin_track_id: &str,
    selected_track_id: Option<&str>,
    single_item: bool,
) -> Option<String> {
    if single_item
        && let Some(track_id) = selected_track_id
        && composition.track_index(track_id).is_some()
        && !composition.track_is_locked(track_id)
    {
        return Some(track_id.to_owned());
    }
    if composition.track_index(origin_track_id).is_some()
        && !composition.track_is_locked(origin_track_id)
    {
        return Some(origin_track_id.to_owned());
    }
    let existing = composition
        .tracks
        .iter()
        .find(|track| !track.locked)
        .map(|track| track.track_id.clone());
    existing.or_else(|| composition.add_track())
}

/// Tous les intervalles déjà occupés de `track_id`, quelle que soit la nature du clip.
fn track_blockers(composition: &Composition, track_id: &str) -> Vec<(i64, i64)> {
    let mut ranges = Vec::new();
    for (start_us, duration_us) in composition
        .video_clips
        .iter()
        .filter(|clip| clip.track_id == track_id)
        .map(|clip| (clip.start_us, clip.duration_us))
        .chain(
            composition
                .image_clips
                .iter()
                .filter(|clip| clip.track_id == track_id)
                .map(|clip| (clip.start_us, clip.duration_us)),
        )
        .chain(
            composition
                .text_clips
                .iter()
                .filter(|clip| clip.track_id == track_id)
                .map(|clip| (clip.start_us, clip.duration_us)),
        )
        .chain(
            composition
                .quiz_clips
                .iter()
                .filter(|clip| clip.track_id == track_id)
                .map(|clip| (clip.start_us, clip.duration_us)),
        )
        .chain(
            composition
                .audio_clips
                .iter()
                .filter(|clip| clip.track_id == track_id)
                .map(|clip| (clip.start_us, clip.duration_us)),
        )
    {
        ranges.push((start_us, start_us.saturating_add(duration_us)));
    }
    ranges.sort_unstable();
    ranges
}

pub(super) fn unblocked_track_start(
    composition: &Composition,
    track_id: &str,
    requested_start_us: i64,
    duration_us: i64,
) -> Option<i64> {
    nearest_unblocked_range_start(
        &track_blockers(composition, track_id),
        requested_start_us,
        duration_us,
    )
}

fn track_holds_visual_clips(composition: &Composition, track_id: &str) -> bool {
    composition
        .video_clips
        .iter()
        .map(|clip| clip.track_id.as_str())
        .chain(
            composition
                .image_clips
                .iter()
                .map(|clip| clip.track_id.as_str()),
        )
        .chain(
            composition
                .text_clips
                .iter()
                .map(|clip| clip.track_id.as_str()),
        )
        .chain(
            composition
                .quiz_clips
                .iter()
                .map(|clip| clip.track_id.as_str()),
        )
        .any(|clip_track_id| clip_track_id == track_id)
}

fn extraction_plan(
    composition: &Composition,
    clip: &crate::editing_studio::VideoClip,
) -> Result<AudioExtractionPlan, String> {
    if clip.duration_us <= 0 {
        return Err("La durée de ce rush ne laisse aucun son à extraire.".into());
    }
    if composition.source_audio_is_muted(&clip.clip_id) {
        return Err(
            "Le son source de ce rush est déjà coupé ; désactive la coupure avant l'extraction."
                .into(),
        );
    }
    if composition.track_is_locked(&clip.track_id) {
        return Err("La piste de ce clip est verrouillée.".into());
    }
    let start_us = clip.start_us;
    let duration_us = clip.duration_us;
    let free_audio_track = composition
        .tracks
        .iter()
        .filter(|track| !track.locked && track.track_id != clip.track_id)
        .filter(|track| !track_holds_visual_clips(composition, &track.track_id))
        .find(|track| {
            unblocked_track_start(composition, &track.track_id, start_us, duration_us)
                .is_some_and(|free_start_us| free_start_us == start_us)
        })
        .map(|track| track.track_id.clone());
    if let Some(target_track_id) = free_audio_track {
        return Ok(AudioExtractionPlan {
            target_track_id,
            creates_track: false,
        });
    }
    Ok(AudioExtractionPlan {
        target_track_id: format!("track-{}", uuid::Uuid::new_v4()),
        creates_track: true,
    })
}

fn snap_timeline_to_frame(composition: &Composition, timeline_us: i64) -> i64 {
    frame_to_us(composition, us_to_frame(composition, timeline_us.max(0))).max(0)
}

/// Traduit les frontières absolues du fichier en coupes de timeline, de la fin vers le début.
fn scene_split_edits(
    composition: Option<&Composition>,
    clip_id: &str,
    source_times_us: &[i64],
) -> (Vec<TimelineEdit>, Option<String>) {
    let Some(composition) = composition else {
        return (Vec::new(), Some("Aucun montage actif.".into()));
    };
    let Some(clip) = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
    else {
        return (
            Vec::new(),
            Some("Le clip vidéo a disparu pendant la détection de scènes.".into()),
        );
    };
    if composition.track_is_locked(&clip.track_id) {
        return (
            Vec::new(),
            Some("La piste de ce clip est verrouillée ; division annulée.".into()),
        );
    }
    let playback_rate = composition.video_playback_rate(clip_id);
    let timeline_end_us = clip.start_us.saturating_add(clip.duration_us);
    let frame_us = frame_to_us(composition, 1).max(1);
    let mut candidates = source_times_us
        .iter()
        .filter_map(|source_us| {
            let source_delta_us = source_us.saturating_sub(clip.source_in_us);
            if source_delta_us <= 0 {
                return None;
            }
            let shifted_us = (source_delta_us as f64 / playback_rate.max(f64::EPSILON))
                .round()
                .max(0.0) as i64;
            let timeline_us =
                snap_timeline_to_frame(composition, clip.start_us.saturating_add(shifted_us));
            (timeline_us > clip.start_us && timeline_us < timeline_end_us).then_some(timeline_us)
        })
        .collect::<Vec<_>>();
    candidates.sort_unstable();
    candidates.dedup();
    let mut kept: Vec<i64> = Vec::with_capacity(candidates.len());
    for candidate in candidates {
        if kept
            .last()
            .is_some_and(|previous| candidate.saturating_sub(*previous) < frame_us)
        {
            continue;
        }
        kept.push(candidate);
    }
    // Couper de la fin vers le début conserve l'identifiant du segment de gauche à chaque passe.
    kept.reverse();
    (
        kept.into_iter()
            .map(|at_us| TimelineEdit::Split {
                clip_id: clip_id.to_owned(),
                at_us,
            })
            .collect(),
        None,
    )
}

/// Les paramètres de l'analyse ffmpeg d'un rush, ou la raison de son refus.
fn scene_split_job(
    composition: &Composition,
    clip_id: &str,
) -> Result<(PathBuf, i64, i64), String> {
    let clip = composition
        .video_clips
        .iter()
        .find(|candidate| candidate.clip_id == clip_id)
        .ok_or_else(|| {
            "Seul un clip vidéo dont le média est référencé peut être divisé par scène.".to_owned()
        })?;
    if composition.track_is_locked(&clip.track_id) {
        return Err("La piste de ce clip est verrouillée.".into());
    }
    let asset = composition.asset(&clip.asset_id).ok_or_else(|| {
        "Le média de ce clip n'est plus référencé dans la composition.".to_owned()
    })?;
    let path = PathBuf::from(&asset.path);
    if !path.is_file() {
        return Err("Le fichier vidéo de ce clip est inaccessible.".into());
    }
    Ok((
        path,
        clip.source_in_us,
        scale_video_time_us(clip.duration_us, composition.video_playback_rate(clip_id)),
    ))
}

/// Le média référencé par un clip vidéo, image ou audio ; les clips synthétiques n'en ont pas.
fn media_asset_id<'c>(composition: &'c Composition, clip_id: &str) -> Option<&'c str> {
    if let Some(clip) = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
    {
        return Some(&clip.asset_id);
    }
    if let Some(clip) = composition
        .image_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
    {
        return Some(&clip.asset_id);
    }
    composition
        .audio_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
        .map(|clip| clip.asset_id.as_str())
}

fn sequence_plan(composition: &Composition, ids: &[String]) -> (String, bool) {
    let spans_several_tracks = ids
        .iter()
        .filter_map(|clip_id| composition.track_id_for_clip(clip_id))
        .collect::<HashSet<&str>>()
        .len()
        > 1;
    (
        format!("Sous-projet {}", composition.sequences.len() + 1),
        spans_several_tracks,
    )
}

fn extend_plan(composition: &Composition, clip_id: &str) -> Result<ExtendPlan, String> {
    let (start_us, duration_us, track_id) = composition
        .clip_timing_on_track(clip_id)
        .ok_or_else(|| "Ce clip n'existe plus dans le montage actif.".to_owned())?;
    if composition.track_is_locked(track_id) {
        return Err("La piste de ce clip est verrouillée.".into());
    }
    let is_video = composition
        .video_clips
        .iter()
        .any(|clip| clip.clip_id == clip_id);
    let is_image = composition
        .image_clips
        .iter()
        .any(|clip| clip.clip_id == clip_id);
    let is_text = composition
        .text_clips
        .iter()
        .any(|clip| clip.clip_id == clip_id);
    let is_audio = composition
        .audio_clips
        .iter()
        .any(|clip| clip.clip_id == clip_id);
    if !is_video && !is_image && !is_text && !is_audio {
        return Err("Seuls les clips vidéo, image, texte et audio peuvent être prolongés.".into());
    }
    let end_us = start_us.saturating_add(duration_us);
    let neighbours = composition
        .video_clips
        .iter()
        .map(|clip| (clip.track_id.as_str(), clip.clip_id.as_str(), clip.start_us))
        .chain(
            composition
                .image_clips
                .iter()
                .map(|clip| (clip.track_id.as_str(), clip.clip_id.as_str(), clip.start_us)),
        )
        .chain(
            composition
                .text_clips
                .iter()
                .map(|clip| (clip.track_id.as_str(), clip.clip_id.as_str(), clip.start_us)),
        )
        .chain(
            composition
                .quiz_clips
                .iter()
                .map(|clip| (clip.track_id.as_str(), clip.clip_id.as_str(), clip.start_us)),
        )
        .chain(
            composition
                .audio_clips
                .iter()
                .map(|clip| (clip.track_id.as_str(), clip.clip_id.as_str(), clip.start_us)),
        )
        .filter(|(clip_track, clip, _)| *clip_track == track_id && *clip != clip_id)
        .map(|(_, _, other_start_us)| other_start_us)
        .filter(|other_start_us| *other_start_us >= end_us);
    let neighbour_limit_us = neighbours.min().map_or(i64::MAX, |next_start_us| {
        next_start_us.saturating_sub(start_us).max(0)
    });
    let (source_in_us, asset_id) = if is_video {
        let clip = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == clip_id)
            .ok_or_else(|| "Clip introuvable.".to_owned())?;
        (clip.source_in_us, clip.asset_id.clone())
    } else if is_audio {
        let clip = composition
            .audio_clips
            .iter()
            .find(|clip| clip.clip_id == clip_id)
            .ok_or_else(|| "Clip introuvable.".to_owned())?;
        (clip.source_in_us, clip.asset_id.clone())
    } else {
        (0, String::new())
    };
    let requested_duration_us = if is_video || is_audio {
        let asset = composition
            .asset(&asset_id)
            .ok_or_else(|| "Le média de ce clip est absent de la composition.".to_owned())?;
        let remaining_source_us = asset.duration_us.saturating_sub(source_in_us).max(0);
        let maximum_timeline_us = if is_video {
            let playback_rate = composition.video_playback_rate(clip_id);
            (remaining_source_us as f64 / playback_rate.max(f64::EPSILON))
                .floor()
                .max(0.0) as i64
        } else {
            remaining_source_us
        };
        if maximum_timeline_us <= duration_us {
            return Ok(ExtendPlan::Exhausted(
                "Ce rush utilise déjà toute la durée disponible du fichier source.".into(),
            ));
        }
        maximum_timeline_us.min(neighbour_limit_us)
    } else {
        let stepped_end_us =
            snap_timeline_to_frame(composition, end_us.saturating_add(EXTEND_STEP_US));
        stepped_end_us
            .saturating_sub(start_us)
            .min(neighbour_limit_us)
    };
    if requested_duration_us <= duration_us {
        return Ok(ExtendPlan::Exhausted(
            if neighbour_limit_us <= duration_us {
                "Le clip suivant bloque déjà l'extension sur cette piste.".to_owned()
            } else {
                "Ce clip occupe déjà tout l'espace disponible.".to_owned()
            },
        ));
    }
    if is_text {
        Ok(ExtendPlan::TextBounds {
            start_us,
            duration_us: requested_duration_us,
        })
    } else {
        Ok(ExtendPlan::Bounds {
            start_us,
            source_in_us,
            duration_us: requested_duration_us,
        })
    }
}

/// Le domaine ne connaît que les bornes des clips média ; le texte se pose directement.
fn set_text_clip_bounds(
    composition: &mut Composition,
    clip_id: &str,
    start_us: i64,
    duration_us: i64,
) -> Result<(), String> {
    if duration_us <= 0 {
        return Err("La durée d’un clip texte doit rester positive.".into());
    }
    let clip = composition
        .text_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
        .ok_or("Le clip texte à prolonger est absent de la composition.")?;
    clip.start_us = start_us;
    clip.duration_us = duration_us;
    Ok(())
}

pub(super) fn clipboard_item(
    composition: &Composition,
    clip_id: &str,
) -> Option<ClipboardClipItem> {
    let disabled = composition.clip_is_disabled(clip_id);
    let effects = composition
        .clip_effects
        .get(clip_id)
        .cloned()
        .unwrap_or_default();
    let keyframes = clip_keyframes(composition, clip_id);
    if let Some(clip) = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
    {
        return Some(ClipboardClipItem::Video {
            clip: clip.clone(),
            asset: composition.asset(&clip.asset_id).cloned(),
            playback_rate: composition.video_playback_rate(clip_id),
            fit_mode: composition.video_fit_mode(clip_id),
            background_mode: composition.canvas_background_mode(clip_id),
            background_color: solid_background_color(composition, clip_id),
            variations: composition.clip_visual_variations(clip_id),
            source_audio_muted: composition.source_audio_is_muted(clip_id),
            effects,
            keyframes,
            disabled,
        });
    }
    if let Some(clip) = composition
        .image_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
    {
        return Some(ClipboardClipItem::Image {
            clip: clip.clone(),
            asset: composition.asset(&clip.asset_id).cloned(),
            fit_mode: composition.media_fit_mode(clip_id),
            background_mode: composition.canvas_background_mode(clip_id),
            background_color: solid_background_color(composition, clip_id),
            effects,
            keyframes,
            disabled,
        });
    }
    if let Some(clip) = composition
        .text_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
    {
        return Some(ClipboardClipItem::Text {
            clip: clip.clone(),
            keyframes,
            disabled,
        });
    }
    if let Some(clip) = composition
        .quiz_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
    {
        return Some(ClipboardClipItem::Quiz {
            clip: clip.clone(),
            fit_mode: composition.media_fit_mode(clip_id),
            background_mode: composition.canvas_background_mode(clip_id),
            background_color: solid_background_color(composition, clip_id),
            keyframes,
            disabled,
        });
    }
    composition
        .audio_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
        .map(|clip| ClipboardClipItem::Audio {
            clip: clip.clone(),
            asset: composition.asset(&clip.asset_id).cloned(),
            keyframes,
            disabled,
        })
}

fn clip_keyframes(composition: &Composition, clip_id: &str) -> Vec<CompositionKeyframe> {
    composition
        .keyframes
        .iter()
        .filter(|keyframe| keyframe.clip_id == clip_id)
        .cloned()
        .collect()
}

fn solid_background_color(composition: &Composition, clip_id: &str) -> Option<String> {
    (composition.canvas_background_mode(clip_id) == CanvasBackgroundMode::SolidColor)
        .then(|| composition.canvas_background_color(clip_id).to_owned())
}

pub(super) fn payload_linked_groups(
    composition: &Composition,
    ids: &[String],
    items: &[ClipboardClipItem],
) -> Vec<Vec<usize>> {
    composition
        .linked_clip_groups
        .iter()
        .filter_map(|group| {
            let indices = group
                .iter()
                .filter(|clip_id| ids.iter().any(|id| id == *clip_id))
                .filter_map(|clip_id| {
                    items
                        .iter()
                        .position(|item| item.clip_id() == clip_id.as_str())
                })
                .collect::<Vec<_>>();
            (indices.len() >= 2).then_some(indices)
        })
        .collect()
}

pub(super) fn insert_pasted_clip(
    composition: &mut Composition,
    item: &ClipboardClipItem,
    new_clip_id: &str,
    track_id: &str,
    start_us: i64,
) -> Result<(), String> {
    if let Some(asset) = item.asset()
        && composition.asset(&asset.asset_id).is_none()
    {
        composition.assets.push(asset.clone());
    }
    match item {
        ClipboardClipItem::Video {
            clip,
            playback_rate,
            fit_mode,
            background_mode,
            background_color,
            variations,
            source_audio_muted,
            ..
        } => {
            let mut pasted = clip.clone();
            pasted.clip_id = new_clip_id.to_owned();
            pasted.track_id = track_id.to_owned();
            pasted.start_us = start_us;
            if *playback_rate != 1.0 {
                validate_video_playback_rate(*playback_rate)?;
                composition
                    .video_playback_rates
                    .insert(new_clip_id.to_owned(), *playback_rate);
            }
            composition.video_clips.push(pasted);
            apply_pasted_presentation(
                composition,
                new_clip_id,
                *fit_mode,
                *background_mode,
                background_color.as_deref(),
            )?;
            paste_variations(composition, new_clip_id, variations)?;
            if *source_audio_muted {
                composition
                    .source_audio_muted_clip_ids
                    .insert(new_clip_id.to_owned());
            }
        }
        ClipboardClipItem::Image {
            clip,
            fit_mode,
            background_mode,
            background_color,
            ..
        } => {
            let mut pasted = clip.clone();
            pasted.clip_id = new_clip_id.to_owned();
            pasted.track_id = track_id.to_owned();
            pasted.start_us = start_us;
            composition.image_clips.push(pasted);
            apply_pasted_presentation(
                composition,
                new_clip_id,
                *fit_mode,
                *background_mode,
                background_color.as_deref(),
            )?;
        }
        ClipboardClipItem::Quiz {
            clip,
            fit_mode,
            background_mode,
            background_color,
            ..
        } => {
            let mut pasted = clip.clone();
            pasted.clip_id = new_clip_id.to_owned();
            pasted.track_id = track_id.to_owned();
            pasted.start_us = start_us;
            composition.quiz_clips.push(pasted);
            apply_pasted_presentation(
                composition,
                new_clip_id,
                *fit_mode,
                *background_mode,
                background_color.as_deref(),
            )?;
        }
        ClipboardClipItem::Text { clip, .. } => {
            let mut pasted = clip.clone();
            pasted.clip_id = new_clip_id.to_owned();
            pasted.track_id = track_id.to_owned();
            pasted.start_us = start_us;
            composition.text_clips.push(pasted);
        }
        ClipboardClipItem::Audio { clip, .. } => {
            let mut pasted = clip.clone();
            pasted.clip_id = new_clip_id.to_owned();
            pasted.track_id = track_id.to_owned();
            pasted.start_us = start_us;
            composition.audio_clips.push(pasted);
        }
    }
    paste_effects(composition, new_clip_id, item.effects());
    for keyframe in item.keyframes() {
        composition.keyframes.push(CompositionKeyframe {
            keyframe_id: format!("keyframe-{}", uuid::Uuid::new_v4()),
            clip_id: new_clip_id.to_owned(),
            property: keyframe.property,
            frame: keyframe.frame,
            value: keyframe.value,
            interpolation: keyframe.interpolation.clone(),
        });
    }
    if item.is_disabled() {
        composition.set_clip_disabled(new_clip_id, true)?;
    }
    Ok(())
}

fn apply_pasted_presentation(
    composition: &mut Composition,
    clip_id: &str,
    fit_mode: MediaFitMode,
    background_mode: CanvasBackgroundMode,
    background_color: Option<&str>,
) -> Result<(), String> {
    composition.set_media_fit_mode(clip_id, fit_mode)?;
    composition.set_canvas_background_mode(clip_id, background_mode)?;
    if background_mode == CanvasBackgroundMode::SolidColor
        && let Some(color) = background_color
    {
        composition.set_canvas_background_color(clip_id, color)?;
    }
    Ok(())
}

fn paste_variations(
    composition: &mut Composition,
    clip_id: &str,
    variations: &ClipVisualVariations,
) -> Result<(), String> {
    for (variation, enabled) in [
        (
            ClipVisualVariation::FlipHorizontal,
            variations.flip_horizontal,
        ),
        (ClipVisualVariation::ReframeCrop, variations.reframe_crop),
        (ClipVisualVariation::SlowZoom, variations.slow_zoom),
        (ClipVisualVariation::SubtleLook, variations.subtle_look),
    ] {
        composition.set_clip_variation(clip_id, variation, enabled)?;
    }
    Ok(())
}

fn paste_effects(composition: &mut Composition, clip_id: &str, effects: &[CompositionClipEffect]) {
    if effects.is_empty() {
        return;
    }
    let visual_media_clip = composition
        .video_clips
        .iter()
        .map(|clip| clip.clip_id.as_str())
        .chain(
            composition
                .image_clips
                .iter()
                .map(|clip| clip.clip_id.as_str()),
        )
        .any(|candidate_clip_id| candidate_clip_id == clip_id);
    if !visual_media_clip {
        return;
    }
    composition.clip_effects.insert(
        clip_id.to_owned(),
        effects
            .iter()
            .map(|effect| CompositionClipEffect {
                effect_id: new_effect_id(),
                kind: effect.kind,
                intensity: effect.intensity,
                enabled: effect.enabled,
            })
            .collect(),
    );
}

fn copied_attributes(composition: &Composition, clip_id: &str) -> Option<CopiedClipAttributes> {
    let duration_us = composition
        .clip_timing_on_track(clip_id)
        .map(|(_, duration_us, _)| duration_us)?;
    let maximum_frame = i64::from(max_keyframe_frame(composition, duration_us).max(1));
    let normalized_keyframes = clip_keyframes(composition, clip_id)
        .into_iter()
        .map(|keyframe| {
            (
                keyframe.property,
                i64::from(keyframe.frame) as f64 / maximum_frame as f64,
                keyframe.value,
                keyframe.interpolation,
            )
        })
        .collect();
    let effects = composition
        .clip_effects
        .get(clip_id)
        .cloned()
        .unwrap_or_default();
    if let Some(clip) = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
    {
        let _ = clip;
        return Some(CopiedClipAttributes {
            fit_mode: Some(composition.video_fit_mode(clip_id)),
            background_mode: Some(composition.canvas_background_mode(clip_id)),
            background_color: solid_background_color(composition, clip_id),
            playback_rate: Some(composition.video_playback_rate(clip_id)),
            variations: Some(composition.clip_visual_variations(clip_id)),
            source_audio_muted: Some(composition.source_audio_is_muted(clip_id)),
            effects,
            normalized_keyframes,
            text_style: None,
            audio_style: None,
        });
    }
    if composition
        .image_clips
        .iter()
        .any(|clip| clip.clip_id == clip_id)
        || composition
            .quiz_clips
            .iter()
            .any(|clip| clip.clip_id == clip_id)
    {
        return Some(CopiedClipAttributes {
            fit_mode: Some(composition.media_fit_mode(clip_id)),
            background_mode: Some(composition.canvas_background_mode(clip_id)),
            background_color: solid_background_color(composition, clip_id),
            playback_rate: None,
            variations: None,
            source_audio_muted: None,
            effects,
            normalized_keyframes,
            text_style: None,
            audio_style: None,
        });
    }
    if let Some(clip) = composition
        .text_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
    {
        return Some(CopiedClipAttributes {
            fit_mode: None,
            background_mode: None,
            background_color: None,
            playback_rate: None,
            variations: None,
            source_audio_muted: None,
            effects,
            normalized_keyframes,
            text_style: Some(CopiedTextStyle {
                font_size_px: clip.font_size_px,
                color_hex: clip.color_hex.clone(),
                x_percent: clip.x_percent,
                y_percent: clip.y_percent,
                alignment: clip.alignment,
                bold: clip.bold,
                box_style: clip.box_style.clone(),
            }),
            audio_style: None,
        });
    }
    composition
        .audio_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
        .map(|clip| CopiedClipAttributes {
            fit_mode: None,
            background_mode: None,
            background_color: None,
            playback_rate: None,
            variations: None,
            source_audio_muted: None,
            effects,
            normalized_keyframes,
            text_style: None,
            audio_style: Some(CopiedAudioStyle {
                gain: clip.gain,
                fade_in_us: clip.fade_in_us,
                fade_out_us: clip.fade_out_us,
            }),
        })
}

/// Applique la présentation copiée ; ne touche jamais le contenu ni la durée du clip cible.
fn apply_copied_attributes(
    composition: &mut Composition,
    clip_id: &str,
    attributes: &CopiedClipAttributes,
) -> Result<bool, String> {
    let is_video = composition
        .video_clips
        .iter()
        .any(|clip| clip.clip_id == clip_id);
    let is_image = composition
        .image_clips
        .iter()
        .any(|clip| clip.clip_id == clip_id);
    let is_quiz = composition
        .quiz_clips
        .iter()
        .any(|clip| clip.clip_id == clip_id);
    let mut changed = false;
    if is_video || is_image || is_quiz {
        if let Some(fit_mode) = attributes.fit_mode {
            composition.set_media_fit_mode(clip_id, fit_mode)?;
            changed = true;
        }
        if let Some(background_mode) = attributes.background_mode {
            composition.set_canvas_background_mode(clip_id, background_mode)?;
            if background_mode == CanvasBackgroundMode::SolidColor
                && let Some(color) = attributes.background_color.as_deref()
            {
                composition.set_canvas_background_color(clip_id, color)?;
            }
            changed = true;
        }
        if !attributes.effects.is_empty() && (is_video || is_image) {
            paste_effects(composition, clip_id, &attributes.effects);
            changed = true;
        }
        if is_video {
            if let Some(variations) = attributes.variations {
                paste_variations(composition, clip_id, &variations)?;
                changed = true;
            }
            if let Some(muted) = attributes.source_audio_muted {
                if muted {
                    composition
                        .source_audio_muted_clip_ids
                        .insert(clip_id.to_owned());
                } else {
                    composition.source_audio_muted_clip_ids.remove(clip_id);
                }
                changed = true;
            }
            let transferable_rate = attributes.playback_rate.is_some_and(|rate| {
                rate == 1.0 || composition.render_engine != CompositionRenderEngine::Hyperframes
            });
            if transferable_rate
                && let Some(rate) = attributes.playback_rate
                && rate != composition.video_playback_rate(clip_id)
            {
                validate_video_playback_rate(rate)?;
                if rate == 1.0 {
                    composition.video_playback_rates.remove(clip_id);
                } else {
                    composition
                        .video_playback_rates
                        .insert(clip_id.to_owned(), rate);
                }
                changed = true;
            }
        }
    } else if let Some(style) = attributes.text_style.as_ref()
        && let Some(clip) = composition
            .text_clips
            .iter_mut()
            .find(|clip| clip.clip_id == clip_id)
    {
        clip.font_size_px = style.font_size_px;
        clip.color_hex = style.color_hex.clone();
        clip.x_percent = style.x_percent;
        clip.y_percent = style.y_percent;
        clip.alignment = style.alignment;
        clip.bold = style.bold;
        clip.box_style = style.box_style.clone();
        changed = true;
    } else if let Some(style) = attributes.audio_style.as_ref()
        && let Some(clip) = composition
            .audio_clips
            .iter_mut()
            .find(|clip| clip.clip_id == clip_id)
    {
        let duration_us = clip.duration_us;
        clip.gain = style.gain;
        clip.fade_in_us = style.fade_in_us.min(duration_us).max(0);
        clip.fade_out_us = style.fade_out_us.min(duration_us).max(0);
        changed = true;
    }
    if changed && !attributes.normalized_keyframes.is_empty() {
        remap_normalized_keyframes(composition, clip_id, &attributes.normalized_keyframes)?;
    }
    Ok(changed)
}

/// Réécrit uniquement les propriétés animées copiées, aux frames de la durée cible.
fn remap_normalized_keyframes(
    composition: &mut Composition,
    clip_id: &str,
    normalized: &[(AnimationProperty, f64, f64, KeyframeInterpolation)],
) -> Result<(), String> {
    let duration_us = composition
        .clip_timing_on_track(clip_id)
        .map(|(_, duration_us, _)| duration_us)
        .ok_or_else(|| "Le clip cible a disparu pendant le collage des attributs.".to_owned())?;
    let maximum_frame = max_keyframe_frame(composition, duration_us).max(1);
    let properties = normalized
        .iter()
        .map(|(property, ..)| *property)
        .collect::<HashSet<AnimationProperty>>();
    composition
        .keyframes
        .retain(|keyframe| keyframe.clip_id != clip_id || !properties.contains(&keyframe.property));
    for (property, progress, value, interpolation) in normalized {
        let frame = (progress.clamp(0.0, 1.0) * f64::from(maximum_frame)).round() as u32;
        composition.keyframes.push(CompositionKeyframe {
            keyframe_id: format!("keyframe-{}", uuid::Uuid::new_v4()),
            clip_id: clip_id.to_owned(),
            property: *property,
            frame,
            value: *value,
            interpolation: interpolation.clone(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::{
        AudioClip, AudioClipKind, CompositionAspectRatio, CompositionAssetKind,
        CompositionClipEffectKind, CompositionTrack, ImageClip, TextAlignment, TextClip, VideoClip,
    };

    /// Les tests gardent `editor.project_id` vide : `start_save` refuserait d'écrire le registre.
    fn editor_with(fixture: &str) -> CompositionEditorState {
        let mut composition = Composition::blank("clip-clipboard-test", "Montage presse-papiers");
        composition.width = 1920;
        composition.height = 1080;
        composition.aspect_ratio = Some(CompositionAspectRatio::Landscape16x9);
        composition.tracks = vec![
            CompositionTrack {
                track_id: "track-video".into(),
                name: "Piste vidéo".into(),
                locked: false,
                visible: true,
                muted: false,
            },
            CompositionTrack {
                track_id: "track-audio".into(),
                name: "Piste audio".into(),
                locked: false,
                visible: true,
                muted: false,
            },
        ];
        composition.assets.push(CompositionAsset {
            asset_id: "video-asset".into(),
            kind: CompositionAssetKind::Video,
            name: "Rush".into(),
            path: "C:/media/rush-introuvable.mp4".into(),
            sha256: "a".repeat(64),
            duration_us: 8_000_000,
            width: 1920,
            height: 1080,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
        });
        composition.assets.push(CompositionAsset {
            asset_id: "image-asset".into(),
            kind: CompositionAssetKind::Image,
            name: "Plan".into(),
            path: "C:/media/plan-introuvable.png".into(),
            sha256: "b".repeat(64),
            duration_us: 4_000_000,
            width: 1920,
            height: 1080,
            fps_num: 0,
            fps_den: 1,
            waveform_path: None,
        });
        composition.assets.push(CompositionAsset {
            asset_id: "audio-asset".into(),
            kind: CompositionAssetKind::Audio,
            name: "Ambiance".into(),
            path: "C:/media/ambiance-introuvable.mp3".into(),
            sha256: "c".repeat(64),
            duration_us: 8_000_000,
            width: 0,
            height: 0,
            fps_num: 0,
            fps_den: 0,
            waveform_path: None,
        });
        let video = |clip_id: &str, start_us: i64, duration_us: i64| {
            video_clip(clip_id, start_us, duration_us)
        };
        let image = |clip_id: &str, start_us: i64, duration_us: i64| ImageClip {
            clip_id: clip_id.into(),
            asset_id: "image-asset".into(),
            track_id: "track-video".into(),
            start_us,
            duration_us,
            design_frame_id: None,
            scene_id: None,
            auto_timing: false,
        };
        match fixture {
            "video" => composition
                .video_clips
                .push(video("video-a", 1_000_000, 3_000_000)),
            "video-and-image" => {
                composition
                    .video_clips
                    .push(video("video-a", 1_000_000, 3_000_000));
                composition
                    .image_clips
                    .push(image("image-b", 5_000_000, 2_000_000));
            }
            "multi-track" => {
                composition
                    .video_clips
                    .push(video("video-a", 1_000_000, 3_000_000));
                composition.audio_clips.push(AudioClip {
                    clip_id: "audio-b".into(),
                    asset_id: "audio-asset".into(),
                    track_id: "track-audio".into(),
                    kind: AudioClipKind::Music,
                    start_us: 1_000_000,
                    source_in_us: 0,
                    duration_us: 3_000_000,
                    gain: 0.5,
                    fade_in_us: 100_000,
                    fade_out_us: 200_000,
                    narration_text: String::new(),
                    voiceover_generation: None,
                });
            }
            "busy-audio-track" => {
                composition
                    .video_clips
                    .push(video("video-a", 1_000_000, 3_000_000));
                composition.audio_clips.push(AudioClip {
                    clip_id: "audio-b".into(),
                    asset_id: "audio-asset".into(),
                    track_id: "track-audio".into(),
                    kind: AudioClipKind::Music,
                    start_us: 0,
                    source_in_us: 0,
                    duration_us: 8_000_000,
                    gain: 0.5,
                    fade_in_us: 0,
                    fade_out_us: 0,
                    narration_text: String::new(),
                    voiceover_generation: None,
                });
            }
            "locked-track" => {
                composition
                    .tracks
                    .iter_mut()
                    .find(|track| track.track_id == "track-video")
                    .expect("piste vidéo")
                    .locked = true;
                composition
                    .video_clips
                    .push(video("video-a", 1_000_000, 3_000_000));
            }
            _ => {}
        }
        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition);
        editor
    }

    fn select(editor: &mut CompositionEditorState, ids: &[&str]) {
        editor.selected_clip_id = ids.first().copied().map(str::to_owned);
        editor.selected_clip_ids = ids
            .iter()
            .map(|clip_id| (*clip_id).to_owned())
            .collect::<HashSet<String>>();
    }

    fn composition(editor: &CompositionEditorState) -> &Composition {
        editor.active.as_ref().expect("montage actif")
    }

    #[test]
    fn selection_order_follows_the_timeline_and_drops_ghosts() {
        let editor = editor_with("multi-track");
        let mut editor = editor;
        editor.selected_clip_ids = ["audio-b", "vanished", "video-a"]
            .iter()
            .map(|clip_id| (*clip_id).to_owned())
            .collect();
        editor.selected_clip_id = None;
        assert_eq!(
            editor.effective_selected_clip_ids(),
            vec!["video-a".to_owned(), "audio-b".to_owned()],
            "l'ordre suit (début, piste, identifiant) et les fantômes disparaissent"
        );
    }

    #[test]
    fn copy_captures_presentation_speed_variations_and_disabled_state() {
        let mut editor = editor_with("video");
        {
            let mut active = editor.active.take().expect("montage actif");
            active.video_playback_rates.insert("video-a".into(), 1.5);
            active
                .set_media_fit_mode("video-a", MediaFitMode::Cover)
                .expect("cadrage");
            active
                .set_clip_variation("video-a", ClipVisualVariation::FlipHorizontal, true)
                .expect("variation");
            active
                .set_clip_disabled("video-a", true)
                .expect("désactivation");
            editor.active = Some(active);
        }
        select(&mut editor, &["video-a"]);
        assert_eq!(editor.copy_selected_clips(), 1);
        let payload = editor.clip_clipboard.as_ref().expect("presse-papiers");
        assert_eq!(payload.items.len(), 1);
        assert_eq!(payload.anchor_start_us, 1_000_000);
        assert!(
            matches!(&payload.items[0], ClipboardClipItem::Video { playback_rate, fit_mode, variations, disabled, .. }
                if *playback_rate == 1.5
                    && *fit_mode == MediaFitMode::Cover
                    && variations.flip_horizontal
                    && *disabled),
            "la copie doit conserver vitesse, cadrage, variations et désactivation"
        );
        assert!(editor.has_clipboard_clips());
    }

    #[test]
    fn paste_at_the_playhead_rebuilds_the_clip_with_fresh_identities() {
        let mut editor = editor_with("video");
        select(&mut editor, &["video-a"]);
        editor.copy_selected_clips();
        editor.playhead_us = 7_000_000;
        let pasted = editor.paste_clips_at_playhead();
        assert!(
            editor.error.is_none(),
            "collage refusé : {:?}",
            editor.error
        );
        assert_eq!(pasted.len(), 1);
        let clone = composition(&editor)
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == pasted[0])
            .expect("clip collé");
        assert_eq!(clone.start_us, 7_000_000);
        assert_eq!(clone.source_in_us, 500_000);
        assert_eq!(clone.asset_id, "video-asset");
        assert_eq!(clone.track_id, "track-video");
        assert_eq!(editor.selected_clip_id.as_deref(), Some(pasted[0].as_str()));
        assert_eq!(editor.dirty, true);
        assert!(editor.undo.len() == 1, "un collage doit être annulable");
    }

    #[test]
    fn paste_moves_to_the_next_free_slot_instead_of_overlapping() {
        let mut editor = editor_with("video");
        select(&mut editor, &["video-a"]);
        editor.copy_selected_clips();
        editor.playhead_us = 2_000_000;
        let pasted = editor.paste_clips_at_playhead();
        let clone = composition(&editor)
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == pasted[0])
            .expect("clip collé");
        assert_eq!(
            clone.start_us, 4_000_000,
            "le collage doit sauter le clip déjà posé"
        );
    }

    #[test]
    fn paste_restores_relative_offsets_and_links_across_several_items() {
        let mut editor = editor_with("video-and-image");
        select(&mut editor, &["video-a", "image-b"]);
        editor.copy_selected_clips();
        editor.playhead_us = 10_000_000;
        let pasted = editor.paste_clips_at_playhead();
        assert_eq!(pasted.len(), 2);
        let pasted_starts = composition(&editor)
            .video_clips
            .iter()
            .map(|clip| (clip.clip_id.as_str(), clip.start_us))
            .chain(
                composition(&editor)
                    .image_clips
                    .iter()
                    .map(|clip| (clip.clip_id.as_str(), clip.start_us)),
            )
            .filter(|(clip_id, _)| !["video-a", "image-b"].contains(clip_id))
            .map(|(_, start_us)| start_us)
            .collect::<Vec<_>>();
        assert_eq!(pasted_starts, vec![10_000_000, 14_000_000]);
    }

    #[test]
    fn copy_cut_paste_preserves_multi_clip_offsets_and_generates_new_ids() {
        let mut editor = editor_with("video-and-image");
        select(&mut editor, &["image-b", "video-a"]);
        assert_eq!(editor.cut_selected_clips(), 2);
        assert!(composition(&editor).video_clips.is_empty());
        assert!(composition(&editor).image_clips.is_empty());
        editor.playhead_us = 5_000_000;
        let pasted = editor.paste_clips_at_playhead();
        assert!(
            editor.error.is_none(),
            "collage refusé : {:?}",
            editor.error
        );
        assert_eq!(pasted.len(), 2);
        assert!(
            pasted.iter().collect::<HashSet<_>>().len() == 2,
            "les deux clips collés ne peuvent pas partager un identifiant"
        );
        assert!(
            pasted
                .iter()
                .all(|clip_id| !["video-a", "image-b"].contains(&clip_id.as_str())),
            "le collage doit forger de nouveaux identifiants"
        );
        let active = composition(&editor);
        let pasted_bounds = pasted
            .iter()
            .map(|clip_id| {
                active
                    .clip_timing_on_track(clip_id)
                    .unwrap_or_else(|| panic!("clip collé {clip_id} absent"))
            })
            .collect::<Vec<_>>();
        assert_eq!(
            pasted_bounds,
            vec![
                (5_000_000, 3_000_000, "track-video"),
                (9_000_000, 2_000_000, "track-video")
            ],
            "l'écart de 4 s entre les deux clips et leur piste sont conservés, sans chevauchement"
        );
        editor.undo();
        assert!(composition(&editor).video_clips.is_empty());
        editor.undo();
        assert_eq!(
            composition(&editor)
                .video_clips
                .iter()
                .map(|clip| (clip.clip_id.as_str(), clip.start_us))
                .chain(
                    composition(&editor)
                        .image_clips
                        .iter()
                        .map(|clip| (clip.clip_id.as_str(), clip.start_us)),
                )
                .collect::<Vec<_>>(),
            vec![("video-a", 1_000_000), ("image-b", 5_000_000)],
            "deux annulations ramènent la coupe puis le collage"
        );
    }

    #[test]
    fn paste_without_content_reports_an_empty_clipboard() {
        let mut editor = editor_with("video");
        select(&mut editor, &["video-a"]);
        assert!(editor.paste_clips_at_playhead().is_empty());
        assert!(
            editor
                .error
                .as_deref()
                .is_some_and(|error| error.contains("presse-papiers"))
        );
    }

    #[test]
    fn duplicate_inserts_after_the_selection_and_restores_the_clipboard() {
        let mut editor = editor_with("video-and-image");
        select(&mut editor, &["video-a", "image-b"]);
        editor.clip_clipboard = None;
        editor.playhead_us = 42_000_000;
        let pasted = editor.duplicate_selected_clips();
        assert_eq!(pasted.len(), 2);
        assert_eq!(
            editor.playhead_us, 42_000_000,
            "le point de lecture ne doit pas bouger"
        );
        assert!(
            editor.clip_clipboard.is_none(),
            "Ctrl+D ne doit pas remplir le presse-papiers"
        );
        assert_eq!(composition(&editor).video_clips.len(), 2);
        assert_eq!(composition(&editor).image_clips.len(), 2);
    }

    #[test]
    fn cut_copies_then_removes_and_paste_brings_the_clip_back() {
        let mut editor = editor_with("video");
        select(&mut editor, &["video-a"]);
        assert_eq!(editor.cut_selected_clips(), 1);
        assert!(composition(&editor).video_clips.is_empty());
        assert!(editor.has_clipboard_clips());
        editor.playhead_us = 1_000_000;
        assert_eq!(editor.paste_clips_at_playhead().len(), 1);
        assert_eq!(composition(&editor).video_clips.len(), 1);
    }

    #[test]
    fn attributes_move_from_a_video_to_an_image_without_touching_the_media() {
        let mut editor = editor_with("video-and-image");
        {
            let mut active = editor.active.take().expect("montage actif");
            active
                .set_media_fit_mode("video-a", MediaFitMode::Cover)
                .expect("cadrage");
            active
                .set_canvas_background_mode("video-a", CanvasBackgroundMode::SolidColor)
                .expect("fond");
            active
                .set_canvas_background_color("video-a", "#101820")
                .expect("couleur");
            active.keyframes.push(CompositionKeyframe {
                keyframe_id: "keyframe-a".into(),
                clip_id: "video-a".into(),
                property: AnimationProperty::Opacity,
                frame: 45,
                value: 0.25,
                interpolation: KeyframeInterpolation::Linear,
            });
            active.clip_effects.insert(
                "video-a".into(),
                vec![CompositionClipEffect {
                    effect_id: "effect-a".into(),
                    kind: CompositionClipEffectKind::GaussianBlur,
                    intensity: 0.4,
                    enabled: true,
                }],
            );
            editor.active = Some(active);
        }
        editor.selected_clip_id = Some("video-a".into());
        assert!(editor.copy_selected_clip_attributes());
        select(&mut editor, &["image-b"]);
        assert_eq!(editor.paste_attributes_to_selected_clips(), 1);
        let target = composition(&editor)
            .image_clips
            .iter()
            .find(|clip| clip.clip_id == "image-b")
            .expect("image");
        assert_eq!(target.asset_id, "image-asset", "le média ne change jamais");
        assert_eq!(
            composition(&editor).media_fit_mode("image-b"),
            MediaFitMode::Cover
        );
        assert_eq!(
            composition(&editor).canvas_background_mode("image-b"),
            CanvasBackgroundMode::SolidColor
        );
        assert_eq!(
            composition(&editor).canvas_background_color("image-b"),
            "#101820"
        );
        assert_eq!(composition(&editor).clip_effects["image-b"].len(), 1);
        let keyframe = composition(&editor)
            .keyframes
            .iter()
            .find(|keyframe| keyframe.clip_id == "image-b")
            .expect("keyframe recopiée");
        assert_eq!(keyframe.value, 0.25);
        assert_eq!(
            keyframe.frame, 30,
            "frame 45 sur 3 s (89 frames) devient la même progression sur 2 s (59 frames)"
        );
    }

    #[test]
    fn copy_and_paste_attributes_transfers_effects_variations_and_keyframes() {
        let mut editor = editor_with("video");
        {
            let mut active = editor.active.take().expect("montage actif");
            active
                .video_clips
                .push(video_clip("video-b", 6_000_000, 2_000_000));
            active.video_playback_rates.insert("video-a".into(), 1.5);
            active
                .set_media_fit_mode("video-a", MediaFitMode::Cover)
                .expect("cadrage");
            active
                .set_canvas_background_mode("video-a", CanvasBackgroundMode::SolidColor)
                .expect("fond");
            active
                .set_canvas_background_color("video-a", "#101820")
                .expect("couleur");
            active
                .set_clip_variation("video-a", ClipVisualVariation::FlipHorizontal, true)
                .expect("variation");
            active.keyframes.push(CompositionKeyframe {
                keyframe_id: "keyframe-a".into(),
                clip_id: "video-a".into(),
                property: AnimationProperty::Opacity,
                frame: 45,
                value: 0.25,
                interpolation: KeyframeInterpolation::Linear,
            });
            active.clip_effects.insert(
                "video-a".into(),
                vec![CompositionClipEffect {
                    effect_id: "effect-a".into(),
                    kind: CompositionClipEffectKind::GaussianBlur,
                    intensity: 0.4,
                    enabled: true,
                }],
            );
            editor.active = Some(active);
        }
        editor.selected_clip_id = Some("video-a".into());
        assert!(editor.copy_selected_clip_attributes());
        select(&mut editor, &["video-b"]);
        assert_eq!(editor.paste_attributes_to_selected_clips(), 1);
        let active = composition(&editor);
        assert_eq!(active.video_fit_mode("video-b"), MediaFitMode::Cover);
        assert_eq!(
            active.canvas_background_color("video-b"),
            "#101820",
            "le fond suivi est recopié avec le cadrage"
        );
        assert_eq!(active.video_playback_rate("video-b"), 1.5);
        assert!(
            active.clip_visual_variations("video-b").flip_horizontal,
            "les variations visuelles font partie des attributs"
        );
        let effect = &active.clip_effects["video-b"][0];
        assert_eq!(effect.kind, CompositionClipEffectKind::GaussianBlur);
        assert_eq!(effect.intensity, 0.4);
        assert_ne!(
            effect.effect_id, "effect-a",
            "un effet recopié est un nouvel effet"
        );
        let keyframe = active
            .keyframes
            .iter()
            .find(|keyframe| keyframe.clip_id == "video-b")
            .expect("keyframe recopiée");
        assert_eq!(keyframe.value, 0.25);
        assert_eq!(
            keyframe.frame, 30,
            "la keyframe se repose à la même progression sur la durée de la cible"
        );
        assert_eq!(
            active
                .keyframes
                .iter()
                .filter(|keyframe| keyframe.clip_id == "video-a")
                .count(),
            1,
            "la source garde sa propre keyframe"
        );
        assert_eq!(
            active
                .video_clips
                .iter()
                .find(|clip| clip.clip_id == "video-b")
                .expect("rush cible")
                .asset_id,
            "video-asset",
            "les attributs ne changent jamais le média"
        );
    }

    #[test]
    fn attributes_skip_locked_tracks_and_incompatible_kinds() {
        let mut editor = editor_with("locked-track");
        {
            let mut active = editor.active.take().expect("montage actif");
            active
                .set_media_fit_mode("video-a", MediaFitMode::Cover)
                .expect("cadrage");
            editor.active = Some(active);
        }
        editor.selected_clip_id = Some("video-a".into());
        assert!(editor.copy_selected_clip_attributes());
        select(&mut editor, &["video-a"]);
        assert_eq!(editor.paste_attributes_to_selected_clips(), 0);
        assert!(
            editor
                .error
                .as_deref()
                .is_some_and(|error| error.contains("verrouillées")),
            "une piste verrouillée doit être signalée, pas ignorée en silence"
        );

        let mut editor = editor_with("video");
        select(&mut editor, &["video-a"]);
        assert!(editor.copy_selected_clip_attributes());
        {
            let mut active = editor.active.take().expect("montage actif");
            active.text_clips.push(text_clip("text-a", 6_000_000));
            editor.active = Some(active);
        }
        select(&mut editor, &["text-a"]);
        assert_eq!(
            editor.paste_attributes_to_selected_clips(),
            0,
            "des attributs vidéo ne s'appliquent pas à un clip texte"
        );
    }

    #[test]
    fn toggle_reactivates_only_a_fully_disabled_selection() {
        let mut editor = editor_with("multi-track");
        select(&mut editor, &["video-a", "audio-b"]);
        assert!(editor.toggle_selected_clips_enabled());
        assert!(composition(&editor).clip_is_disabled("video-a"));
        assert!(composition(&editor).clip_is_disabled("audio-b"));
        assert!(editor.toggle_selected_clips_enabled());
        assert!(!composition(&editor).clip_is_disabled("video-a"));
        assert!(!composition(&editor).clip_is_disabled("audio-b"));
        select(&mut editor, &["video-a"]);
        assert!(editor.toggle_selected_clips_enabled());
        assert!(composition(&editor).clip_is_disabled("video-a"));
        assert!(!composition(&editor).clip_is_disabled("audio-b"));
        select(&mut editor, &["video-a", "audio-b"]);
        assert!(editor.toggle_selected_clips_enabled());
        assert!(
            composition(&editor).clip_is_disabled("audio-b"),
            "une sélection partiellement désactivée désactive plutôt qu'elle ne réactive"
        );
        assert!(composition(&editor).clip_is_disabled("video-a"));
    }

    #[test]
    fn disable_clip_toggles_state_and_persists_across_split() {
        let mut editor = editor_with("multi-track");
        select(&mut editor, &["video-a", "audio-b"]);
        assert!(editor.toggle_selected_clips_enabled());
        assert!(composition(&editor).clip_is_disabled("video-a"));
        assert!(composition(&editor).clip_is_disabled("audio-b"));

        assert!(
            editor.apply_edit(TimelineEdit::Split {
                clip_id: "video-a".into(),
                at_us: 2_500_000,
            }),
            "V a désactivé le clip, Ctrl+B doit le diviser sans erreur"
        );
        let halves = composition(&editor)
            .video_clips
            .iter()
            .map(|clip| clip.clip_id.clone())
            .collect::<Vec<_>>();
        assert_eq!(halves.len(), 2, "la division produit deux segments");
        assert!(
            halves
                .iter()
                .all(|clip_id| composition(&editor).clip_is_disabled(clip_id)),
            "les deux moitiés d'un clip désactivé restent désactivées"
        );

        let mut ids = halves.iter().map(String::as_str).collect::<Vec<_>>();
        ids.push("audio-b");
        select(&mut editor, &ids);
        assert!(editor.toggle_selected_clips_enabled());
        assert!(
            halves
                .iter()
                .all(|clip_id| !composition(&editor).clip_is_disabled(clip_id))
                && !composition(&editor).clip_is_disabled("audio-b"),
            "une sélection entièrement désactivée se réactive d'un seul V"
        );
    }

    #[test]
    fn extract_audio_uses_a_free_audio_track_and_silences_the_source() {
        let mut editor = editor_with("video");
        select(&mut editor, &["video-a"]);
        let audio_clip_id = editor
            .extract_audio_from_selected_video()
            .expect("le son doit être extrait");
        let active = composition(&editor);
        let video = active
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == "video-a")
            .expect("rush");
        let extracted = active
            .audio_clips
            .iter()
            .find(|clip| clip.clip_id == audio_clip_id)
            .expect("clip extrait");
        assert_eq!(extracted.track_id, "track-audio");
        assert_eq!(extracted.start_us, video.start_us);
        assert_eq!(extracted.source_in_us, video.source_in_us);
        assert_eq!(extracted.duration_us, video.duration_us);
        assert_eq!(active.source_audio_muted_clip_ids.len(), 1);
        assert!(active.source_audio_muted_clip_ids.contains("video-a"));
        assert!(composition(&editor).source_audio_is_muted("video-a"));
    }

    #[test]
    fn extract_audio_creates_a_dedicated_track_when_nothing_is_free() {
        let mut editor = editor_with("busy-audio-track");
        select(&mut editor, &["video-a"]);
        let audio_clip_id = editor
            .extract_audio_from_selected_video()
            .expect("une piste dédiée doit être créée");
        let extracted = composition(&editor)
            .audio_clips
            .iter()
            .find(|clip| clip.clip_id == audio_clip_id)
            .expect("clip extrait");
        assert_ne!(extracted.track_id, "track-audio");
        assert!(
            composition(&editor)
                .tracks
                .iter()
                .any(|track| track.track_id == extracted.track_id && track.name == "Audio extrait"),
            "la piste créée doit être nommée"
        );
    }

    #[test]
    fn group_and_ungroup_round_trip_on_the_selection() {
        let mut editor = editor_with("multi-track");
        {
            let mut active = editor.active.take().expect("montage actif");
            active
                .video_clips
                .push(video_clip("video-b", 6_000_000, 2_000_000));
            editor.active = Some(active);
        }
        select(&mut editor, &["audio-b", "video-b", "video-a"]);
        assert!(editor.group_selected_clips());
        assert_eq!(
            composition(&editor).linked_clip_groups,
            vec![vec![
                "audio-b".to_owned(),
                "video-a".to_owned(),
                "video-b".to_owned()
            ]],
            "les trois clips sélectionnés entrent dans un seul groupe lié"
        );
        assert!(editor.ungroup_selected_clips());
        assert!(composition(&editor).linked_clip_groups.is_empty());
        select(&mut editor, &["video-a"]);
        assert!(!editor.group_selected_clips(), "un groupe exige deux clips");
    }

    #[test]
    fn narrative_sequence_keeps_timeline_order_and_links_multi_track_selections() {
        let mut editor = editor_with("multi-track");
        select(&mut editor, &["audio-b", "video-a"]);
        let sequence_id = editor
            .create_compound_sequence_from_selection()
            .expect("la séquence narrative doit être créée");
        let sequence = composition(&editor)
            .sequences
            .iter()
            .find(|sequence| sequence.sequence_id == sequence_id)
            .expect("séquence");
        assert_eq!(sequence.name, "Sous-projet 1");
        assert_eq!(
            sequence.clip_ids,
            vec!["video-a".to_owned(), "audio-b".to_owned()],
            "l'ordre suit la timeline, pas l'ordre cliqué"
        );
        assert_eq!(
            composition(&editor).linked_clip_groups.len(),
            1,
            "une sélection multi-pistes est liée pour se déplacer ensemble"
        );
    }

    #[test]
    fn sequence_from_a_single_track_does_not_force_a_link() {
        let mut editor = editor_with("video-and-image");
        select(&mut editor, &["video-a", "image-b"]);
        editor
            .create_compound_sequence_from_selection()
            .expect("deux clips d'une même piste forment une séquence");
        assert!(
            composition(&editor).linked_clip_groups.is_empty(),
            "lier des clips de la même piste n'était pas demandé"
        );
    }

    #[test]
    fn extend_stops_at_the_neighbour_and_at_the_end_of_the_source_file() {
        let mut editor = editor_with("multi-track");
        select(&mut editor, &["video-a"]);
        assert!(editor.extend_selected_clip_ai());
        let extended = composition(&editor)
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == "video-a")
            .expect("rush");
        assert_eq!(
            extended.duration_us, 7_500_000,
            "8 s source moins 0,5 s de tête = 7,5 s de slot"
        );
        assert!(!editor.extend_selected_clip_ai());
        assert!(
            editor
                .notice
                .as_deref()
                .is_some_and(|notice| notice.contains("toute la durée disponible")),
            "un rush épuisé doit être expliqué, pas silencieux"
        );

        let mut editor = editor_with("video");
        {
            let mut active = editor.active.take().expect("montage actif");
            active
                .image_clips
                .push(image("image-b", 6_000_000, 1_000_000));
            editor.active = Some(active);
        }
        select(&mut editor, &["video-a"]);
        assert!(editor.extend_selected_clip_ai());
        assert_eq!(
            composition(&editor)
                .video_clips
                .iter()
                .find(|clip| clip.clip_id == "video-a")
                .expect("rush")
                .duration_us,
            5_000_000,
            "l'extension s'arrête devant l'image suivante"
        );

        let mut editor = editor_with("video");
        {
            let mut active = editor.active.take().expect("montage actif");
            active.text_clips.push(text_clip("text-a", 20_000_000));
            editor.active = Some(active);
        }
        select(&mut editor, &["video-a"]);
        assert!(editor.extend_selected_clip_ai());
        let extended = composition(&editor)
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == "video-a")
            .expect("rush");
        assert_eq!(extended.duration_us, 7_500_000);
        select(&mut editor, &["text-a"]);
        assert!(editor.extend_selected_clip_ai());
        assert_eq!(
            composition(&editor)
                .text_clips
                .iter()
                .find(|clip| clip.clip_id == "text-a")
                .expect("texte")
                .duration_us,
            3_000_000,
            "un clip texte sans média gagne le pas de 2 s"
        );
    }

    #[test]
    fn scene_split_snaps_absolute_source_times_onto_the_timeline() {
        let editor = editor_with("video");
        let (splits, error) = scene_split_edits(
            editor.active.as_ref(),
            "video-a",
            &[500_000, 1_200_000, 2_033_333, 3_400_000, 3_600_000],
        );
        assert_eq!(error, None);
        let points = splits
            .iter()
            .map(|edit| match edit {
                TimelineEdit::Split { clip_id, at_us } => {
                    assert_eq!(clip_id, "video-a");
                    *at_us
                }
                _ => panic!("seule une division est émise"),
            })
            .collect::<Vec<_>>();
        assert_eq!(points, vec![3_900_000, 2_533_333, 1_700_000]);
        assert!(
            points.windows(2).all(|pair| pair[0] > pair[1]),
            "les coupes doivent partir de la fin du clip vers le début"
        );
    }

    #[test]
    fn scene_split_drops_a_frame_apart_candidate_and_refuses_locked_clips() {
        let editor = editor_with("video");
        let (splits, _) = scene_split_edits(
            editor.active.as_ref(),
            "video-a",
            &[2_533_333, 2_543_333, 8_000_000],
        );
        assert_eq!(
            splits.len(),
            1,
            "deux frontières à moins d'une frame ne font qu'une coupe"
        );
        let editor = editor_with("locked-track");
        let (splits, error) = scene_split_edits(editor.active.as_ref(), "video-a", &[2_000_000]);
        assert!(splits.is_empty());
        assert!(error.is_some_and(|error| error.contains("verrouillée")));
        let editor = editor_with("video");
        let (splits, error) = scene_split_edits(editor.active.as_ref(), "gone", &[2_000_000]);
        assert!(splits.is_empty());
        assert!(error.is_some_and(|error| error.contains("disparu")));
    }

    #[test]
    fn file_location_needs_a_referenced_media_clip() {
        let mut editor = editor_with("video");
        editor.open_clip_file_location("text-missing");
        assert!(
            editor
                .error
                .as_deref()
                .is_some_and(|error| error.contains("vidéo, image ou audio")),
            "un clip sans fichier doit être refusé avant l'explorateur"
        );
        {
            let mut active = editor.active.take().expect("montage actif");
            active.video_clips.iter_mut().for_each(|clip| {
                clip.asset_id = "absent".into();
            });
            editor.active = Some(active);
        }
        editor.open_clip_file_location("video-a");
        assert!(
            editor
                .error
                .as_deref()
                .is_some_and(|error| error.contains("référencé")),
            "un média absent de la composition ne doit pas ouvrir l'explorateur"
        );
    }

    #[test]
    fn replacement_intent_only_targets_media_clips() {
        let editor = editor_with("video");
        let (intent, track_id, asset_id) =
            replacement_request(composition(&editor), "video-a").expect("rush remplaçable");
        assert!(matches!(intent, ImportIntent::Video));
        assert_eq!(track_id.as_deref(), Some("track-video"));
        assert_eq!(asset_id, "video-asset");
        {
            let mut active = editor.active.clone().expect("montage actif");
            active.text_clips.push(text_clip("text-a", 6_000_000));
            assert!(replacement_request(&active, "text-a").is_none());
        }
        let locked = editor_with("locked-track");
        let (_, track_id, _) =
            replacement_request(composition(&locked), "video-a").expect("intention conservée");
        assert_eq!(
            track_id, None,
            "une piste verrouillée ne doit pas être proposée comme piste cible"
        );
    }

    #[test]
    fn replace_single_clip_asset_does_not_mutate_sibling_clips_sharing_old_asset() {
        let mut editor = editor_with("video");
        {
            let mut active = editor.active.take().expect("montage actif");
            active
                .video_clips
                .push(video_clip("video-b", 6_000_000, 3_000_000));
            editor.active = Some(active);
        }
        editor.commit_single_clip_replacement(
            CompositionAsset {
                asset_id: "video-replacement".into(),
                kind: CompositionAssetKind::Video,
                name: "Remplacement".into(),
                path: "C:/media/remplacement-introuvable.mp4".into(),
                sha256: "d".repeat(64),
                duration_us: 5_000_000,
                width: 1920,
                height: 1080,
                fps_num: 30,
                fps_den: 1,
                waveform_path: None,
            },
            "video-a",
        );
        assert!(
            editor.error.is_none(),
            "remplacement refusé : {:?}",
            editor.error
        );
        let active = composition(&editor);
        let replaced = active
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == "video-a")
            .expect("clip remplacé");
        assert_eq!(replaced.asset_id, "video-replacement");
        assert_eq!(
            replaced.duration_us, 3_000_000,
            "le slot ne change pas de durée"
        );
        let sibling = active
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == "video-b")
            .expect("clip frère");
        assert_eq!(
            sibling.asset_id, "video-asset",
            "un autre clip du même média n'est jamais repointé"
        );
        assert_eq!(sibling.source_in_us, 500_000);
        assert!(
            active.asset("video-asset").is_some(),
            "le média encore référencé reste dans la composition"
        );
    }

    #[test]
    fn disabled_clips_survive_a_copy_and_paste_cycle() {
        let mut editor = editor_with("video");
        {
            let mut active = editor.active.take().expect("montage actif");
            active
                .set_clip_disabled("video-a", true)
                .expect("désactivation");
            editor.active = Some(active);
        }
        select(&mut editor, &["video-a"]);
        editor.copy_selected_clips();
        editor.playhead_us = 6_000_000;
        let pasted = editor.paste_clips_at_playhead();
        assert!(pasted.len() == 1);
        assert!(
            composition(&editor).clip_is_disabled(&pasted[0]),
            "un clip désactivé doit rester désactivé après collage"
        );
    }

    #[test]
    fn duplicate_keeps_source_track_even_when_another_track_is_selected() {
        let mut editor = editor_with("video");
        editor.selected_track_id = Some("track-audio".into());
        select(&mut editor, &["video-a"]);
        let duplicated = editor.duplicate_selected_clips();
        assert_eq!(duplicated.len(), 1);
        assert_eq!(editor.selected_track_id.as_deref(), Some("track-audio"));
        let clone = composition(&editor)
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == duplicated[0])
            .expect("clip dupliqué");
        assert_eq!(
            clone.track_id, "track-video",
            "la duplication doit rester sur la piste source"
        );
    }

    #[test]
    fn paste_attributes_clears_variations_that_were_disabled_on_source() {
        let mut editor = editor_with("video");
        {
            let mut active = editor.active.take().expect("montage actif");
            active
                .video_clips
                .push(video_clip("video-b", 6_000_000, 2_000_000));
            active
                .set_clip_variation("video-b", ClipVisualVariation::FlipHorizontal, true)
                .expect("variation cible activée");
            editor.active = Some(active);
        }
        editor.selected_clip_id = Some("video-a".into());
        assert!(editor.copy_selected_clip_attributes());
        select(&mut editor, &["video-b"]);
        assert_eq!(editor.paste_attributes_to_selected_clips(), 1);
        assert!(
            !composition(&editor)
                .clip_visual_variations("video-b")
                .flip_horizontal,
            "les variations désactivées sur la source doivent être effacées sur la cible"
        );
    }

    fn video_clip(clip_id: &str, start_us: i64, duration_us: i64) -> VideoClip {
        VideoClip {
            clip_id: clip_id.into(),
            asset_id: "video-asset".into(),
            track_id: "track-video".into(),
            start_us,
            source_in_us: 500_000,
            duration_us,
        }
    }

    fn text_clip(clip_id: &str, start_us: i64) -> TextClip {
        TextClip {
            clip_id: clip_id.into(),
            track_id: "track-video".into(),
            start_us,
            duration_us: 1_000_000,
            text: "Titre".into(),
            font_size_px: 64.0,
            color_hex: "#F7FBFF".into(),
            x_percent: 50.0,
            y_percent: 30.0,
            alignment: TextAlignment::Center,
            bold: true,
            box_style: None,
        }
    }

    fn image(clip_id: &str, start_us: i64, duration_us: i64) -> ImageClip {
        ImageClip {
            clip_id: clip_id.into(),
            asset_id: "image-asset".into(),
            track_id: "track-video".into(),
            start_us,
            duration_us,
            design_frame_id: None,
            scene_id: None,
            auto_timing: false,
        }
    }
}
