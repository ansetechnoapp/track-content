use super::*;
use std::collections::BTreeMap;

use crate::editing_studio::{
    TemplateManifest, TemplateParameter, TemplateParameterKind, TemplateRecipeBoxStyle,
    TemplateRecipeClip, TemplateRecipeClipKind, TemplateRecipeStyle, TemplateRecipeTrack,
    TemplateRecipeTrackKind, TemplateTimelineRecipe, all_manifests, apply_template,
    apply_template_component, find_any_manifest, save_custom_manifest,
};

const MOTION_CATEGORY: &str = "motion";
const TITLE_CATEGORY: &str = "title";

/// Scènes réutilisables du panneau Templates : gabarits motion et cartes de titre.
fn is_scene_category(category: &str) -> bool {
    matches!(category, MOTION_CATEGORY | TITLE_CATEGORY)
}
const MOTION_MINIMUM_SECONDS: u32 = 5;
const MOTION_MAXIMUM_SECONDS: u32 = 30;
/// `V_Fond` garde la première des cinq pistes sémantiques d’un gabarit motion.
const MOTION_MAXIMUM_COMPONENT_TRACKS: usize = 4;
const BACKDROP_TRACK_NAME: &str = "V_Fond";
const BACKDROP_ROLE: &str = "fond";
const BACKDROP_DEFAULT_COLOR: &str = "#101216";
const BACKDROP_PROCEDURAL_PATTERN: &str = "paper_grain_backdrop";

fn motion_slug(value: &str) -> String {
    let mut slug = String::new();
    let mut pending_separator = false;
    for ch in value.trim().to_lowercase().chars() {
        if ch.is_ascii_lowercase() || ch.is_ascii_digit() {
            if pending_separator && !slug.is_empty() {
                slug.push('-');
            }
            pending_separator = false;
            slug.push(ch);
        } else if !slug.is_empty() {
            pending_separator = true;
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    slug
}

/// Les gabarits motion restent des calques natifs : le studio ne plie que leurs lignes de timeline.
impl CompositionEditorState {
    #[allow(dead_code)]
    pub fn motion_template_catalogue() -> Vec<TemplateManifest> {
        all_manifests()
            .unwrap_or_default()
            .into_iter()
            .filter(|manifest| is_scene_category(&manifest.category))
            .collect()
    }

    pub fn preview_motion_template_drop(
        &self,
        template_id: &str,
        target_track_id: Option<&str>,
        requested_start_us: i64,
    ) -> Option<(i64, i64)> {
        let composition = self.active.as_ref()?;
        if self.read_only() {
            return None;
        }
        let manifest = find_any_manifest(template_id).ok()?;
        if !is_scene_category(&manifest.category) {
            return None;
        }
        let ratio = if composition.width > composition.height {
            "16:9"
        } else {
            "9:16"
        };
        if !manifest.supported_aspect_ratios.iter().any(|supported| supported == ratio) {
            return None;
        }
        if let Some(track_id) = target_track_id
            && (composition.track_index(track_id).is_none()
                || composition.track_is_locked(track_id))
        {
            return None;
        }
        let duration_us = i64::from(manifest.duration_seconds_default) * 1_000_000;
        let snapped = snap_to_frame(
            requested_start_us.max(0),
            composition.fps_num,
            composition.fps_den,
        )
        .min(crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US - duration_us);
        let start_us = if let Some(track_id) = target_track_id {
            nearest_track_insert_start(composition, track_id, snapped, duration_us, false)?
        } else {
            snapped
        };
        Some((start_us, duration_us))
    }

    pub fn drop_motion_template_on_timeline(
        &mut self,
        template_id: &str,
        target_track_id: Option<&str>,
        requested_start_us: i64,
        parameters: &serde_json::Map<String, serde_json::Value>,
    ) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        let manifest = match find_any_manifest(template_id) {
            Ok(manifest) if is_scene_category(&manifest.category) => manifest,
            _ => {
                self.error = Some("Le gabarit motion demandé n’existe plus.".into());
                return false;
            }
        };
        let Some(mut candidate) = self.active.clone() else {
            return false;
        };
        let Some((start_us, _)) =
            self.preview_motion_template_drop(template_id, target_track_id, requested_start_us)
        else {
            self.error = Some(
                "Ce gabarit motion ne peut pas être posé ici : format non pris en charge ou piste indisponible."
                    .into(),
            );
            return false;
        };
        let instance = match apply_template(&mut candidate, template_id, start_us, parameters, None)
        {
            Ok(instance) => instance,
            Err(error) => {
                self.error = Some(error);
                return false;
            }
        };
        if let Err(error) = candidate.validate() {
            self.error = Some(error);
            return false;
        }

        self.snapshot_undo();
        self.active = Some(candidate);
        self.selected_clip_id = Some(instance.master_clip_id.clone());
        self.selected_clip_ids = instance.member_clip_ids.iter().cloned().collect();
        self.set_playhead_us(start_us);
        self.mark_changed();
        self.notice = Some(format!(
            "Gabarit « {} » posé en {} calques natifs reliés.",
            manifest.name,
            instance.member_clip_ids.len()
        ));
        true
    }

    /// Insère une seule piste sémantique d’un gabarit motion, en brique librement déplaçable.
    pub fn extract_motion_template_component(
        &mut self,
        template_id: &str,
        component_track_name: &str,
        target_track_id: Option<&str>,
        requested_start_us: i64,
        parameters: &serde_json::Map<String, serde_json::Value>,
    ) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        let manifest = match find_any_manifest(template_id) {
            Ok(manifest) if is_scene_category(&manifest.category) => manifest,
            _ => {
                self.error = Some("Le gabarit motion demandé n’existe plus.".into());
                return false;
            }
        };
        if !manifest
            .timeline_recipe
            .tracks
            .iter()
            .any(|track| track.name == component_track_name)
        {
            self.error = Some("Cette brique n’appartient pas au gabarit demandé.".into());
            return false;
        }
        let Some(start_us) = self
            .preview_motion_template_drop(template_id, target_track_id, requested_start_us)
            .map(|(start_us, _)| start_us)
        else {
            self.error = Some("La brique ne peut pas être posée à cette position.".into());
            return false;
        };
        let Some(mut candidate) = self.active.clone() else {
            return false;
        };
        let created = match apply_template_component(
            &mut candidate,
            template_id,
            component_track_name,
            target_track_id,
            start_us,
            parameters,
        ) {
            Ok(created) => created,
            Err(error) => {
                self.error = Some(error);
                return false;
            }
        };
        if let Err(error) = candidate.validate() {
            self.error = Some(error);
            return false;
        }

        self.snapshot_undo();
        self.active = Some(candidate);
        self.selected_clip_id = created.first().cloned();
        self.selected_clip_ids = created.iter().cloned().collect();
        self.set_playhead_us(start_us);
        self.mark_changed();
        self.notice = Some(format!(
            "Brique « {component_track_name} » extraite du gabarit {}.",
            manifest.name
        ));
        true
    }

    pub fn set_template_component_track_visibility(
        &mut self,
        instance_id: &str,
        component_track_name: &str,
        visible: bool,
    ) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        let Some(composition) = self.active.as_mut() else {
            return false;
        };
        let Some(track_id) = composition
            .template_instances
            .iter()
            .find(|instance| instance.instance_id == instance_id)
            .and_then(|instance| instance.track_ids.get(component_track_name))
            .cloned()
        else {
            self.error = Some("Cette piste ne provient pas du gabarit sélectionné.".into());
            return false;
        };
        if composition.track_is_locked(&track_id) {
            self.error = Some("La piste du gabarit est verrouillée.".into());
            return false;
        }
        let Some(track) = composition
            .tracks
            .iter()
            .find(|track| track.track_id == track_id)
        else {
            self.error = Some("Cette piste ne provient pas du gabarit sélectionné.".into());
            return false;
        };
        if track.visible == visible {
            return false;
        }
        self.snapshot_undo_coalesced(&format!(
            "template-track-visibility:{instance_id}:{component_track_name}"
        ));
        if let Some(track) = self
            .active
            .as_mut()
            .and_then(|composition| composition.tracks.iter_mut().find(|track| track.track_id == track_id))
        {
            track.visible = visible;
        }
        self.mark_changed();
        true
    }

    /// Supprime tous les calques d’une instance et les pistes vides qu’elle laissait derrière elle.
    pub fn remove_template_instance(&mut self, instance_id: &str) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        let Some(composition) = self.active.as_ref() else {
            return false;
        };
        let Some(instance) = composition
            .template_instances
            .iter()
            .find(|instance| instance.instance_id == instance_id)
            .cloned()
        else {
            self.error = Some("Le gabarit sélectionné n’existe plus.".into());
            return false;
        };
        self.selected_clip_id = None;
        self.selected_clip_ids = instance.member_clip_ids.iter().cloned().collect();
        if !self.remove_selected_with_ripple(false) {
            return false;
        }
        if let Some(composition) = self.active.as_mut() {
            composition.template_instances.retain(|entry| entry.instance_id != instance_id);
            composition.prune_empty_template_tracks();
        }
        self.selected_clip_ids.clear();
        self.notice = Some("Gabarit retiré du montage.".into());
        true
    }

    /// Isole un composant : masque les autres pistes du gabarit en un seul état d’annulation.
    pub fn isolate_motion_template_component(
        &mut self,
        instance_id: &str,
        component_track_name: &str,
    ) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        let changes = match self.active.as_ref() {
            None => return false,
            Some(composition) => {
                let Some(instance) = composition
                    .template_instances
                    .iter()
                    .find(|instance| instance.instance_id == instance_id)
                else {
                    self.error = Some("Le gabarit sélectionné n’existe plus.".into());
                    return false;
                };
                if !instance.track_ids.contains_key(component_track_name) {
                    self.error = Some("Cette piste ne provient pas du gabarit sélectionné.".into());
                    return false;
                }
                let mut changes = Vec::new();
                for (name, track_id) in &instance.track_ids {
                    let Some(track) = composition
                        .tracks
                        .iter()
                        .find(|track| &track.track_id == track_id)
                    else {
                        continue;
                    };
                    let desired = name == component_track_name;
                    if track.visible == desired {
                        continue;
                    }
                    if track.locked {
                        self.error = Some("La piste du gabarit est verrouillée.".into());
                        return false;
                    }
                    changes.push((track_id.clone(), desired));
                }
                changes
            }
        };
        if changes.is_empty() {
            return false;
        }
        self.snapshot_undo();
        if let Some(composition) = self.active.as_mut() {
            for (track_id, desired) in &changes {
                if let Some(track) = composition
                    .tracks
                    .iter_mut()
                    .find(|track| &track.track_id == track_id)
                {
                    track.visible = *desired;
                }
            }
        }
        self.mark_changed();
        self.notice = Some(format!(
            "Composant « {component_track_name} » isolé dans le gabarit."
        ));
        true
    }

    /// Retire un seul composant du gabarit : ses calques, sa piste et ses métadonnées.
    pub fn remove_motion_template_component(
        &mut self,
        instance_id: &str,
        component_track_name: &str,
    ) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        let removed_ids = match self.active.as_ref() {
            None => return false,
            Some(composition) => {
                let Some(instance) = composition
                    .template_instances
                    .iter()
                    .find(|instance| instance.instance_id == instance_id)
                else {
                    self.error = Some("Le gabarit sélectionné n’existe plus.".into());
                    return false;
                };
                let Some(track_id) = instance.track_ids.get(component_track_name).cloned() else {
                    self.error = Some("Cette piste ne provient pas du gabarit sélectionné.".into());
                    return false;
                };
                if composition.track_is_locked(&track_id) {
                    self.error = Some("La piste du gabarit est verrouillée.".into());
                    return false;
                }
                let on_track = |clip_id: &str| {
                    composition.text_clips.iter().any(|clip| {
                        clip.clip_id == clip_id && clip.track_id == track_id
                    }) || composition.image_clips.iter().any(|clip| {
                        clip.clip_id == clip_id && clip.track_id == track_id
                    }) || composition.video_clips.iter().any(|clip| {
                        clip.clip_id == clip_id && clip.track_id == track_id
                    }) || composition.audio_clips.iter().any(|clip| {
                        clip.clip_id == clip_id && clip.track_id == track_id
                    })
                };
                instance
                    .member_clip_ids
                    .iter()
                    .filter(|clip_id| on_track(clip_id))
                    .cloned()
                    .collect::<Vec<_>>()
            }
        };
        if removed_ids.is_empty() {
            self.error = Some("Cette piste ne provient pas du gabarit sélectionné.".into());
            return false;
        }
        self.selected_clip_id = removed_ids.first().cloned();
        self.selected_clip_ids = removed_ids.iter().cloned().collect();
        if !self.remove_selected_with_ripple(false) {
            return false;
        }
        let removed: std::collections::HashSet<String> = removed_ids.into_iter().collect();
        let Some(mut candidate) = self.active.clone() else {
            return false;
        };
        {
            let composition = &mut candidate;
            let live_keyframes: std::collections::HashSet<String> = composition
                .keyframes
                .iter()
                .map(|keyframe| keyframe.keyframe_id.clone())
                .collect();
            let mut drop_instance = false;
            if let Some(instance) = composition
                .template_instances
                .iter_mut()
                .find(|instance| instance.instance_id == instance_id)
            {
                instance.track_ids.remove(component_track_name);
                for clip_ids in instance.role_clip_ids.values_mut() {
                    clip_ids.retain(|clip_id| !removed.contains(clip_id));
                }
                instance.role_clip_ids.retain(|_, clip_ids| !clip_ids.is_empty());
                let mapped = instance
                    .role_clip_ids
                    .values()
                    .flatten()
                    .cloned()
                    .collect::<std::collections::HashSet<_>>();
                instance.member_clip_ids.retain(|clip_id| mapped.contains(clip_id));
                if !instance
                    .member_clip_ids
                    .contains(&instance.master_clip_id)
                {
                    instance.master_clip_id =
                        instance.member_clip_ids.first().cloned().unwrap_or_default();
                }
                instance
                    .generated_keyframe_ids
                    .retain(|keyframe_id| live_keyframes.contains(keyframe_id));
                drop_instance = instance.member_clip_ids.len() < 2;
            }
            if drop_instance {
                composition
                    .template_instances
                    .retain(|instance| instance.instance_id != instance_id);
            }
            composition.prune_empty_template_tracks();
            composition.normalize_linked_clip_groups();
        }
        // Les métadonnées ont été réécrites hors du chemin d’édition classique : le document
        // complet doit rester valide avant d’être publié, comme le fait toute autre mutation.
        if let Err(error) = candidate.validate() {
            self.error = Some(error);
            return false;
        }
        self.active = Some(candidate);
        self.selected_clip_id = None;
        self.selected_clip_ids.clear();
        self.notice = Some(format!(
            "Composant « {component_track_name} » retiré du gabarit."
        ));
        true
    }

    /// Enregistre la sélection de calques texte comme gabarit motion réutilisable.
    pub fn save_selection_as_motion_template(&mut self, template_id: &str, name: &str) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        if self.active.is_none() {
            self.error = Some(
                "Aucun montage actif : impossible d’enregistrer un gabarit.".into(),
            );
            return false;
        }
        let slug = motion_slug(template_id);
        if slug.len() < 3 {
            self.error = Some(
                "Le nom du gabarit doit contenir au moins trois lettres ou chiffres non accentués."
                    .into(),
            );
            return false;
        }
        let Some(composition) = self.active.as_ref() else {
            return false;
        };
        let mut selected = self.selected_clip_ids.clone();
        if let Some(clip_id) = self.selected_clip_id.as_ref() {
            selected.insert(clip_id.clone());
        }
        let mut clips = composition
            .text_clips
            .iter()
            .filter(|clip| selected.contains(&clip.clip_id))
            .collect::<Vec<_>>();
        let non_text_selected = selected.len() - clips.len();
        if non_text_selected > 0 {
            self.error = Some(format!(
                "Un gabarit motion se compose uniquement de calques texte : {non_text_selected} \
                 calque(s) média à retirer de la sélection."
            ));
            return false;
        }
        if clips.is_empty() {
            self.error = Some(
                "Un gabarit motion se construit à partir d’au moins un calque texte sélectionné."
                    .into(),
            );
            return false;
        }
        clips.sort_by_key(|clip| (clip.start_us, clip.clip_id.as_str()));
        let component_track_count = clips
            .iter()
            .map(|clip| clip.track_id.as_str())
            .collect::<std::collections::HashSet<_>>()
            .len();
        if component_track_count > MOTION_MAXIMUM_COMPONENT_TRACKS {
            self.error = Some(format!(
                "Un gabarit motion garde {MOTION_MAXIMUM_COMPONENT_TRACKS} pistes de briques au plus : \
                 la sélection en occupe {component_track_count}."
            ));
            return false;
        }
        let origin_us = clips.first().map(|clip| clip.start_us).unwrap_or(0);
        let end_us = clips
            .iter()
            .map(|clip| clip.start_us.saturating_add(clip.duration_us))
            .max()
            .unwrap_or(0);
        let span_us = (end_us - origin_us).max(1);
        let default_seconds = ((span_us + 999_999) / 1_000_000).clamp(
            i64::from(MOTION_MINIMUM_SECONDS),
            i64::from(MOTION_MAXIMUM_SECONDS),
        ) as u32;
        if span_us > i64::from(MOTION_MAXIMUM_SECONDS) * 1_000_000 {
            self.error = Some(format!(
                "La sélection dépasse {} secondes : un gabarit motion reste sous cette limite.",
                MOTION_MAXIMUM_SECONDS
            ));
            return false;
        }

        // Le fond est toujours généré : c’est lui que le mode « overlay transparent » retire.
        let mut tracks = vec![TemplateRecipeTrack {
            name: BACKDROP_TRACK_NAME.to_owned(),
            kind: TemplateRecipeTrackKind::Video,
        }];
        let mut parameters = vec![TemplateParameter {
            key: "backgroundColor".to_owned(),
            kind: TemplateParameterKind::ColorHex,
            label: "Fond".to_owned(),
            default: serde_json::Value::String(BACKDROP_DEFAULT_COLOR.to_owned()),
            required: false,
            target_clip_role: Some(BACKDROP_ROLE.to_owned()),
            max_chars: None,
            min_items: None,
            max_items: None,
            minimum: None,
            maximum: None,
        }];
        let mut recipe_clips = vec![TemplateRecipeClip {
            role: BACKDROP_ROLE.to_owned(),
            kind: TemplateRecipeClipKind::Text,
            track: BACKDROP_TRACK_NAME.to_owned(),
            offset_us: 0,
            duration_us: i64::from(default_seconds) * 1_000_000,
            text_template: String::new(),
            parameter_key: None,
            list_index: None,
            source_in_us: 0,
            audio_kind: None,
            style: TemplateRecipeStyle {
                font_size_px: Some(8.0),
                line_height: None,
                color_hex: Some("#FFFFFF".to_owned()),
                color_parameter: None,
                x_percent: Some(50.0),
                y_percent: Some(50.0),
                align: Some(crate::editing_studio::TextAlignment::Center),
                font_weight: None,
                bold: None,
                box_style: Some(TemplateRecipeBoxStyle {
                    width_percent: Some(100.0),
                    height_percent: Some(100.0),
                    background_color_parameter: Some("backgroundColor".to_owned()),
                    procedural_pattern: Some(BACKDROP_PROCEDURAL_PATTERN.to_owned()),
                    ..TemplateRecipeBoxStyle::default()
                }),
            },
            aspect_ratio_styles: BTreeMap::new(),
            keyframes: Vec::new(),
        }];
        let mut track_names = BTreeMap::<String, String>::new();
        for (index, clip) in clips.iter().enumerate() {
            let track_name = track_names.get(&clip.track_id).cloned().unwrap_or_else(|| {
                let generated = format!("Piste {}", tracks.len());
                tracks.push(TemplateRecipeTrack {
                    name: generated.clone(),
                    kind: TemplateRecipeTrackKind::Video,
                });
                track_names.insert(clip.track_id.clone(), generated.clone());
                generated
            });
            let role = format!("calque-{}", index + 1);
            let key = format!("calque{}", index + 1);
            let color_key = format!("couleur{}", index + 1);
            let color_is_reusable =
                crate::editing_studio::composition::parse_color(&clip.color_hex).is_some();
            // Un calque purement graphique (cadre, particules) n’a pas de texte à exposer.
            let text_is_editable = !clip.text.trim().is_empty();
            if text_is_editable {
                let text_label = clip.text.trim().chars().take(48).collect::<String>();
                parameters.push(TemplateParameter {
                    key: key.clone(),
                    kind: TemplateParameterKind::Text,
                    label: text_label,
                    default: serde_json::Value::String(clip.text.clone()),
                    required: false,
                    target_clip_role: Some(role.clone()),
                    max_chars: Some(clip.text.chars().count().max(400)),
                    min_items: None,
                    max_items: None,
                    minimum: None,
                    maximum: None,
                });
            }
            if color_is_reusable {
                parameters.push(TemplateParameter {
                    key: color_key.clone(),
                    kind: TemplateParameterKind::ColorHex,
                    label: format!("Couleur du calque {}", index + 1),
                    default: serde_json::Value::String(clip.color_hex.clone()),
                    required: false,
                    target_clip_role: Some(role.clone()),
                    max_chars: None,
                    min_items: None,
                    max_items: None,
                    minimum: None,
                    maximum: None,
                });
            }
            let box_style = clip.box_style.as_ref().map(|style| TemplateRecipeBoxStyle {
                width_percent: style.width_percent,
                height_percent: style.height_percent,
                background_color_hex: style.background_color_hex.clone(),
                background_color_parameter: None,
                border_color_hex: style.border_color_hex.clone(),
                border_color_parameter: None,
                border_width_px: style.border_width_px,
                corner_radius_px: style.corner_radius_px,
                padding_x_px: style.padding_x_px,
                padding_y_px: style.padding_y_px,
                procedural_flag_pattern_parameter: None,
                procedural_pattern: style.procedural_pattern.clone(),
                procedural_pattern_parameter: None,
            });
            recipe_clips.push(TemplateRecipeClip {
                role,
                kind: TemplateRecipeClipKind::Text,
                track: track_name,
                offset_us: clip.start_us - origin_us,
                duration_us: clip.duration_us,
                text_template: if text_is_editable {
                    format!("{{{{{key}}}}}")
                } else {
                    String::new()
                },
                parameter_key: None,
                list_index: None,
                source_in_us: 0,
                audio_kind: None,
                style: TemplateRecipeStyle {
                    font_size_px: Some(clip.font_size_px),
                    line_height: None,
                    color_hex: Some(clip.color_hex.clone()),
                    color_parameter: color_is_reusable.then(|| color_key.clone()),
                    x_percent: Some(clip.x_percent),
                    y_percent: Some(clip.y_percent),
                    align: Some(clip.alignment),
                    font_weight: None,
                    bold: Some(clip.bold),
                    box_style,
                },
                aspect_ratio_styles: BTreeMap::new(),
                keyframes: Vec::new(),
            });
        }

        let manifest = TemplateManifest {
            schema: None,
            id: slug.clone(),
            version: 1,
            category: MOTION_CATEGORY.to_owned(),
            name: if name.trim().is_empty() {
                slug.clone()
            } else {
                name.trim().to_owned()
            },
            description: format!(
                "Gabarit motion personnel de {} calques texte, créé dans le Studio de montage.",
                clips.len()
            ),
            duration_seconds_default: default_seconds,
            duration_seconds_range: [MOTION_MINIMUM_SECONDS, MOTION_MAXIMUM_SECONDS],
            supported_aspect_ratios: vec!["16:9".into(), "9:16".into()],
            parameters,
            timeline_recipe: TemplateTimelineRecipe {
                tracks,
                clips: recipe_clips,
            },
        };
        match save_custom_manifest(&manifest) {
            Ok(path) => {
                self.snapshot_undo_coalesced(&format!("template-save:{slug}"));
                self.mark_changed();
                self.notice = Some(format!(
                    "Gabarit « {} » enregistré : {}.",
                    manifest.name,
                    path.display()
                ));
                true
            }
            Err(error) => {
                self.error = Some(error);
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::{
        Composition, CompositionAspectRatio, CompositionSequence, CompositionTrack,
        TemplateInstanceMetadata, TextAlignment, TextClip, TextClipBoxStyle, custom_templates_dir,
    };
    use serde_json::Map;

    const MOTION_TEMPLATE: &str = "tech-terminal-punch";
    const MOTION_TRACK: &str = "V_Titre_Badge";

    fn text_layer(clip_id: &str, track_id: &str, start_us: i64, text: &str) -> TextClip {
        TextClip {
            clip_id: clip_id.to_owned(),
            track_id: track_id.to_owned(),
            start_us,
            duration_us: 4_000_000,
            text: text.to_owned(),
            font_size_px: 64.0,
            color_hex: "#F7FBFF".to_owned(),
            x_percent: 50.0,
            y_percent: 40.0,
            alignment: TextAlignment::Center,
            bold: true,
            box_style: Some(TextClipBoxStyle {
                width_percent: Some(80.0),
                height_percent: Some(20.0),
                background_color_hex: Some("#101216".to_owned()),
                border_color_hex: Some("#C6FF33".to_owned()),
                border_width_px: Some(2.0),
                corner_radius_px: Some(16.0),
                padding_x_px: Some(24.0),
                padding_y_px: Some(12.0),
                procedural_flag_pattern: None,
                procedural_pattern: Some("angled_neon_badge".to_owned()),
            }),
        }
    }

    fn motion_editor() -> CompositionEditorState {
        let mut editor = CompositionEditorState::default();
        editor.project_id = "motion-template-test".to_owned();
        let mut composition = Composition::blank("motion-template-test", "Montage motion");
        composition.width = 1080;
        composition.height = 1920;
        composition.aspect_ratio = Some(CompositionAspectRatio::Portrait9x16);
        editor.active = Some(composition);
        editor
    }

    fn recipe_clip_count(template_id: &str, track_name: &str) -> usize {
        find_any_manifest(template_id)
            .unwrap()
            .timeline_recipe
            .clips
            .iter()
            .filter(|clip| clip.track == track_name)
            .count()
    }

    fn dropped(editor: &mut CompositionEditorState) -> TemplateInstanceMetadata {
        let parameters = Map::new();
        assert!(
            editor.drop_motion_template_on_timeline(MOTION_TEMPLATE, None, 0, &parameters),
            "{:?}",
            editor.error
        );
        editor
            .active
            .as_ref()
            .unwrap()
            .template_instances
            .last()
            .unwrap()
            .clone()
    }

    /// Le fichier écrit dans le profil Desktop de l’utilisateur ne doit pas survivre au test.
    struct CustomTemplate(PathBuf);

    impl Drop for CustomTemplate {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    #[test]
    fn a_slug_keeps_letters_and_digits_and_never_starts_on_a_separator() {
        assert_eq!(motion_slug("  Mon Gabarit  Ultra ! "), "mon-gabarit-ultra");
        assert_eq!(motion_slug("Caps 2026 — Studio"), "caps-2026-studio");
        assert_eq!(motion_slug("---"), "");
    }

    #[test]
    fn the_scene_catalogue_lists_motion_and_title_but_never_quiz() {
        let catalogue = CompositionEditorState::motion_template_catalogue();
        assert!(
            catalogue.len() >= 5,
            "les cinq gabarits motion livrés doivent être visibles"
        );
        assert!(
            catalogue
                .iter()
                .all(|manifest| is_scene_category(&manifest.category)),
            "l'onglet Scènes ne liste que des gabarits posables en scène complète"
        );
        let ids = catalogue
            .iter()
            .map(|manifest| manifest.id.as_str())
            .collect::<Vec<_>>();
        assert!(ids.contains(&MOTION_TEMPLATE));
        assert!(
            ids.contains(&"title-card-basic"),
            "une carte de titre se pose aussi comme scène"
        );
        assert!(!ids.contains(&"quiz-scanner-dynamic"));
    }

    #[test]
    fn the_drop_preview_snaps_to_the_frame_grid_and_refuses_unusable_tracks() {
        let editor = motion_editor();
        let first_track = editor.active.as_ref().unwrap().tracks[0].track_id.clone();
        assert_eq!(
            editor.preview_motion_template_drop(MOTION_TEMPLATE, None, 0),
            Some((0, 15_000_000))
        );
        assert_eq!(
            editor.preview_motion_template_drop(MOTION_TEMPLATE, Some(&first_track), 1_234_567),
            Some(nearest_track_insert_start(
                editor.active.as_ref().unwrap(),
                &first_track,
                1_233_333,
                15_000_000,
                false,
            )
            .map(|start_us| (start_us, 15_000_000))
            .unwrap()),
            "la position demandée est d’abord recalée sur la grille d’images"
        );

        let mut locked = motion_editor();
        locked.active.as_mut().unwrap().tracks[0].locked = true;
        assert_eq!(
            locked.preview_motion_template_drop(MOTION_TEMPLATE, Some(&first_track), 0),
            None
        );
        assert_eq!(
            locked.preview_motion_template_drop(MOTION_TEMPLATE, Some("piste-inconnue"), 0),
            None
        );
        assert_eq!(
            locked.preview_motion_template_drop("quiz-scanner-dynamic", None, 0),
            None,
            "un gabarit quiz ne se dépose pas depuis le panneau Motion"
        );
        assert_eq!(
            locked.preview_motion_template_drop("gabarit-fantome", None, 0),
            None
        );
    }

    #[test]
    fn dropping_a_gabarit_creates_linked_native_layers() {
        let mut editor = motion_editor();
        let clips_before = editor.active.as_ref().unwrap().text_clips.len();
        let instance = dropped(&mut editor);
        let composition = editor.active.as_ref().unwrap();

        assert_eq!(composition.template_instances.len(), 1);
        assert_eq!(instance.template_id, MOTION_TEMPLATE);
        assert_eq!(instance.category, MOTION_CATEGORY);
        assert_eq!(instance.start_us, 0);
        assert!(
            instance.is_collapsed,
            "un gabarit qui vient d’être posé tient sur une seule ligne de timeline"
        );
        assert_eq!(
            instance.member_clip_ids.len(),
            composition.text_clips.len() - clips_before
        );
        assert_eq!(instance.master_clip_id, instance.member_clip_ids[0]);
        assert_eq!(
            instance
                .track_ids
                .keys()
                .map(|name| name.as_str())
                .collect::<std::collections::BTreeSet<_>>(),
            find_any_manifest(MOTION_TEMPLATE)
                .unwrap()
                .timeline_recipe
                .tracks
                .iter()
                .map(|track| track.name.as_str())
                .collect::<std::collections::BTreeSet<_>>(),
            "chaque piste sémantique du gabarit retrouve sa piste native"
        );
        for clip_id in &instance.member_clip_ids {
            assert!(
                composition
                    .text_clips
                    .iter()
                    .any(|clip| &clip.clip_id == clip_id),
                "les calques du gabarit sont des calques natifs de la timeline"
            );
        }
        assert_eq!(editor.selected_clip_id.as_deref(), Some(instance.master_clip_id.as_str()));
        assert_eq!(editor.selected_clip_ids.len(), instance.member_clip_ids.len());
        assert!(editor.notice.as_ref().unwrap().contains("calques natifs reliés"));
        assert!(editor.error.is_none());
        assert!(composition.validate().is_ok());
    }

    #[test]
    fn a_refused_drop_leaves_the_montage_untouched() {
        let mut editor = motion_editor();
        let before = editor.active.clone().unwrap();
        let parameters = Map::new();

        assert!(!editor.drop_motion_template_on_timeline("gabarit-fantome", None, 0, &parameters));
        assert_eq!(editor.active.as_ref().unwrap(), &before);
        assert!(editor.error.as_ref().unwrap().contains("n’existe plus"));

        let first_track = before.tracks[0].track_id.clone();
        editor.active.as_mut().unwrap().tracks[0].locked = true;
        assert!(
            !editor.drop_motion_template_on_timeline(
                MOTION_TEMPLATE,
                Some(&first_track),
                0,
                &parameters
            )
        );
        assert!(editor.active.as_ref().unwrap().text_clips.is_empty());
    }

    #[test]
    fn a_folded_instance_hides_every_layer_but_its_master() {
        let mut editor = motion_editor();
        let instance = dropped(&mut editor);

        let folded = editor.folded_template_member_ids();
        assert_eq!(folded.len(), instance.member_clip_ids.len() - 1);
        for clip_id in &instance.member_clip_ids {
            assert_eq!(
                folded.contains(clip_id),
                clip_id != &instance.master_clip_id,
                "seul le calque maître reste visible quand le gabarit est plié"
            );
        }

        assert!(editor.set_template_instance_collapsed(&instance.instance_id, false));
        assert!(editor.folded_template_member_ids().is_empty());
        assert!(
            !editor.set_template_instance_collapsed(&instance.instance_id, false),
            "déplier deux fois ne produit aucune modification ni capture d’annulation"
        );

        assert!(editor.set_template_instance_collapsed(&instance.instance_id, true));
        assert!(!editor.set_template_instance_collapsed("instance-fantom", true));
        assert!(editor.error.as_ref().unwrap().contains("n’existe plus"));

        editor.undo();
        assert!(
            editor.active.as_ref().unwrap().template_instances[0].is_collapsed,
            "une rafale de plis/déplis ne capture qu’un seul état annulable : celui d’avant la rafale"
        );
    }

    #[test]
    fn a_folded_gabarit_ne_se_cache_pas_une_piste_quil_ne_partage_pas_seul() {
        let mut editor = motion_editor();
        let instance = dropped(&mut editor);
        let master_track = editor
            .active
            .as_ref()
            .unwrap()
            .clip_timing_on_track(&instance.master_clip_id)
            .map(|(_, _, track_id)| track_id.to_owned())
            .unwrap();
        let brick_track_id = instance.track_ids[MOTION_TRACK].clone();
        let hidden = editor
            .active
            .as_ref()
            .unwrap()
            .folded_template_hidden_track_ids();
        assert!(
            !hidden.contains(&master_track),
            "la piste maître reste affichée quelle que soit la pliure"
        );
        assert!(
            hidden.contains(&brick_track_id),
            "une piste entièrement possédée par le gabarit replié se masque"
        );

        let mut foreign = editor
            .active
            .as_ref()
            .unwrap()
            .text_clips
            .iter()
            .find(|clip| clip.track_id == brick_track_id)
            .cloned()
            .expect("la piste de brique porte au moins un calque");
        foreign.clip_id = "calque-etranger".into();
        let composition = editor.active.as_mut().unwrap();
        composition.text_clips.push(foreign);
        let hidden = composition.folded_template_hidden_track_ids();
        assert!(
            !hidden.contains(&brick_track_id),
            "un calque étranger à la piste empêche le pli de l’effacer de la timeline"
        );
        assert!(
            !hidden.is_empty(),
            "les autres pistes du gabarit restent pliées"
        );
    }

    #[test]
    fn a_brick_visibility_toggle_only_touches_its_own_track() {
        let mut editor = motion_editor();
        let instance = dropped(&mut editor);
        let brick_track_id = instance.track_ids[MOTION_TRACK].clone();
        let backdrop_track_id = instance.track_ids["V_Fond"].clone();
        let tracks_before = editor.active.as_ref().unwrap().tracks.clone();

        assert!(editor.set_template_component_track_visibility(
            &instance.instance_id,
            MOTION_TRACK,
            false
        ));
        let composition = editor.active.as_ref().unwrap();
        assert_eq!(composition.tracks.len(), tracks_before.len());
        for track in &composition.tracks {
            assert_eq!(
                track.visible,
                track.track_id != brick_track_id,
                "les autres pistes du gabarit restent visibles"
            );
        }
        assert_eq!(
            editor
                .active
                .as_ref()
                .unwrap()
                .text_clips
                .iter()
                .filter(|clip| clip.track_id == brick_track_id)
                .count(),
            recipe_clip_count(MOTION_TEMPLATE, MOTION_TRACK),
            "masquer une brique ne touche aucun calque"
        );

        assert!(
            !editor.set_template_component_track_visibility(
                &instance.instance_id,
                MOTION_TRACK,
                false
            ),
            "une piste déjà masquée ne génère pas d’enregistrement inutile"
        );
        assert!(!editor.set_template_component_track_visibility(
            &instance.instance_id,
            "Piste-du-voisin",
            false
        ));
        assert!(editor.error.as_ref().unwrap().contains("pas du gabarit"));
        assert!(!editor.set_template_component_track_visibility(
            "instance-fantom",
            MOTION_TRACK,
            false
        ));

        editor.undo();
        assert!(
            editor
                .active
                .as_ref()
                .unwrap()
                .tracks
                .iter()
                .any(|track| track.track_id == brick_track_id && track.visible),
            "l’annulation rend l’état de visibilité précédent"
        );

        let backdrop_index = editor
            .active
            .as_ref()
            .unwrap()
            .tracks
            .iter()
            .position(|track| track.track_id == backdrop_track_id)
            .unwrap();
        editor.active.as_mut().unwrap().tracks[backdrop_index].locked = true;
        assert!(!editor.set_template_component_track_visibility(
            &instance.instance_id,
            "V_Fond",
            false
        ));
        assert!(editor.error.as_ref().unwrap().contains("verrouillée"));
    }

    #[test]
    fn extracting_a_brick_poses_one_free_track_without_a_template_instance() {
        let mut editor = motion_editor();
        let parameters = Map::new();
        let expected = recipe_clip_count(MOTION_TEMPLATE, MOTION_TRACK);

        assert!(
            editor.extract_motion_template_component(
                MOTION_TEMPLATE,
                MOTION_TRACK,
                None,
                2_000_000,
                &parameters
            ),
            "{:?}",
            editor.error
        );
        let composition = editor.active.as_ref().unwrap();
        assert!(
            composition.template_instances.is_empty(),
            "une brique seule doit rester librement déplaçable"
        );
        assert_eq!(composition.text_clips.len(), expected);
        let track_ids = composition
            .text_clips
            .iter()
            .map(|clip| clip.track_id.clone())
            .collect::<std::collections::HashSet<_>>();
        assert_eq!(track_ids.len(), 1, "une brique tient sur une seule piste");
        assert_eq!(editor.selected_clip_ids.len(), expected);
        assert_eq!(editor.playhead_us, 2_000_000);
        assert!(editor.notice.as_ref().unwrap().contains(MOTION_TRACK));
        assert!(composition.validate().is_ok());
    }

    #[test]
    fn a_brick_outside_the_gabarit_is_refused() {
        let mut editor = motion_editor();
        let parameters = Map::new();
        let before = editor.active.clone().unwrap();

        assert!(
            !editor.extract_motion_template_component(
                MOTION_TEMPLATE,
                "V_Quitte_n_existe_pas",
                None,
                0,
                &parameters
            )
        );
        assert_eq!(editor.active.as_ref().unwrap(), &before);
        assert!(editor.error.as_ref().unwrap().contains("n’appartient pas"));

        assert!(
            !editor.extract_motion_template_component(
                "quiz-scanner-dynamic",
                "V_Question",
                None,
                0,
                &parameters
            )
        );
        assert!(editor.error.as_ref().unwrap().contains("n’existe plus"));
    }

    #[test]
    fn removing_an_instance_withdraws_its_layers_and_their_tracks() {
        let mut editor = motion_editor();
        let tracks_before = editor.active.as_ref().unwrap().tracks.len();
        let instance = dropped(&mut editor);
        assert!(editor.active.as_ref().unwrap().tracks.len() > tracks_before);

        assert!(editor.remove_template_instance(&instance.instance_id));
        let composition = editor.active.as_ref().unwrap();
        assert!(composition.template_instances.is_empty());
        for clip_id in &instance.member_clip_ids {
            assert!(
                composition
                    .text_clips
                    .iter()
                    .all(|clip| &clip.clip_id != clip_id)
            );
        }
        assert_eq!(
            composition.tracks.len(),
            tracks_before,
            "les pistes créées pour le gabarit disparaissent avec lui"
        );
        assert!(editor.selected_clip_ids.is_empty());
        assert!(editor.notice.as_ref().unwrap().contains("retiré"));
        assert!(composition.validate().is_ok());

        assert!(!editor.remove_template_instance(&instance.instance_id));
        assert!(editor.error.as_ref().unwrap().contains("n’existe plus"));
    }

    #[test]
    fn a_selection_of_text_layers_saves_as_a_custom_gabarit() {
        let mut editor = motion_editor();
        let first_track = editor.active.as_ref().unwrap().tracks[0].track_id.clone();
        let second_track = "piste-seconde".to_owned();
        editor.active.as_mut().unwrap().tracks.push(CompositionTrack {
            track_id: second_track.clone(),
            name: "Piste 2".into(),
            locked: false,
            visible: true,
            muted: false,
        });
        for (index, track_id) in [first_track.as_str(), second_track.as_str()]
            .into_iter()
            .enumerate()
        {
            let clip_id = format!("calque-{}", index + 1);
            editor.active.as_mut().unwrap().text_clips.push(text_layer(
                &clip_id,
                track_id,
                index as i64 * 2_000_000,
                &format!("Titre {}", index + 1),
            ));
            editor.selected_clip_ids.insert(clip_id);
        }
        editor
            .active
            .as_mut()
            .unwrap()
            .validate()
            .expect("the fixture document is valid");

        let slug = format!("test-motion-{}", uuid::Uuid::new_v4().simple());
        assert!(
            editor.save_selection_as_motion_template(&slug, "Mon gabarit test"),
            "{:?}",
            editor.error
        );
        let _guard = CustomTemplate(
            custom_templates_dir()
                .expect("the Desktop data folder is available")
                .join(format!("{slug}.v1.json")),
        );

        let manifest = find_any_manifest(&slug).expect("the saved gabarit is readable back");
        assert_eq!(manifest.category, MOTION_CATEGORY);
        assert_eq!(manifest.name, "Mon gabarit test");
        assert_eq!(manifest.duration_seconds_default, 6);
        assert_eq!(manifest.duration_seconds_range, [5, 30]);
        assert_eq!(manifest.supported_aspect_ratios, vec!["16:9", "9:16"]);
        assert_eq!(
            manifest
                .timeline_recipe
                .tracks
                .iter()
                .map(|track| track.name.as_str())
                .collect::<Vec<_>>(),
            vec!["V_Fond", "Piste 1", "Piste 2"],
            "le fond généré ouvre la recette et les calques gardent leur ordre"
        );
        let backdrop = &manifest.timeline_recipe.clips[0];
        assert_eq!(backdrop.role, BACKDROP_ROLE);
        assert_eq!(backdrop.duration_us, 6_000_000);
        assert_eq!(
            backdrop
                .style
                .box_style
                .as_ref()
                .unwrap()
                .procedural_pattern
                .as_deref(),
            Some(BACKDROP_PROCEDURAL_PATTERN)
        );
        assert_eq!(
            manifest
                .timeline_recipe
                .clips
                .iter()
                .map(|clip| clip.offset_us)
                .collect::<Vec<_>>(),
            vec![0, 0, 2_000_000],
            "les décalages se rejouent depuis le début de la sélection"
        );
        assert_eq!(
            manifest.timeline_recipe.clips[1]
                .style
                .box_style
                .as_ref()
                .unwrap()
                .procedural_pattern
                .as_deref(),
            Some("angled_neon_badge"),
            "le motif motion réglé sur le calque survit à l’enregistrement"
        );
        assert_eq!(
            manifest
                .parameters
                .iter()
                .map(|parameter| parameter.key.as_str())
                .collect::<Vec<_>>(),
            vec!["backgroundColor", "calque1", "couleur1", "calque2", "couleur2"],
            "les textes et les couleurs choisis deviennent des paramètres"
        );
        assert_eq!(manifest.parameters[1].default, serde_json::json!("Titre 1"));

        let mut reopened = motion_editor();
        let parameters = Map::from_iter([(
            "calque1".to_owned(),
            serde_json::Value::String("Titre remplacé".to_owned()),
        )]);
        assert!(
            reopened.drop_motion_template_on_timeline(&slug, None, 1_000_000, &parameters),
            "{:?}",
            reopened.error
        );
        let placed = reopened.active.as_ref().unwrap();
        assert_eq!(placed.text_clips.len(), 3);
        let texts = placed
            .text_clips
            .iter()
            .map(|clip| clip.text.as_str())
            .collect::<Vec<_>>();
        assert!(texts.contains(&"Titre remplacé"), "{texts:?}");
        assert!(texts.contains(&"Titre 2"), "{texts:?}");
        assert_eq!(placed.template_instances[0].template_id, slug);
        assert_eq!(
            placed.template_instances[0].track_ids["V_Fond"],
            placed.text_clips[0].track_id
        );
    }

    #[test]
    fn a_selection_that_is_not_a_motion_gabarit_is_refused() {
        let mut editor = motion_editor();
        assert!(!editor.save_selection_as_motion_template("gabarit-test", "Vide"));
        assert!(editor
            .error
            .as_ref()
            .unwrap()
            .contains("au moins un calque texte"));

        editor.selected_clip_ids.insert("rush-inconnu".to_owned());
        assert!(!editor.save_selection_as_motion_template("gabarit-test", "Mixte"));
        assert!(editor
            .error
            .as_ref()
            .unwrap()
            .contains("uniquement de calques texte"));

        editor.selected_clip_ids.clear();
        let track_id = editor.active.as_ref().unwrap().tracks[0].track_id.clone();
        editor.active.as_mut().unwrap().text_clips.push(text_layer(
            "calque-unique",
            &track_id,
            0,
            "Un seul calque",
        ));
        editor.selected_clip_ids.insert("calque-unique".to_owned());
        assert!(!editor.save_selection_as_motion_template("ab", "Identifiant trop court"));
        assert!(editor
            .error
            .as_ref()
            .unwrap()
            .contains("au moins trois lettres"));

        for index in 1..=MOTION_MAXIMUM_COMPONENT_TRACKS {
            let extra_track = format!("piste-{index}");
            let clip_id = format!("calque-extra-{index}");
            editor.active.as_mut().unwrap().tracks.push(CompositionTrack {
                track_id: extra_track.clone(),
                name: format!("Piste {}", index + 2),
                locked: false,
                visible: true,
                muted: false,
            });
            editor.active.as_mut().unwrap().text_clips.push(text_layer(
                &clip_id,
                &extra_track,
                0,
                "Calque de plus",
            ));
            editor.selected_clip_ids.insert(clip_id);
        }
        assert!(!editor.save_selection_as_motion_template("gabarit-test", "Trop de pistes"));
        assert!(editor
            .error
            .as_ref()
            .unwrap()
            .contains("pistes de briques au plus"));

        editor.selected_clip_ids.clear();
        editor.selected_clip_ids.insert("calque-unique".to_owned());
        editor.active.as_mut().unwrap().text_clips.push(text_layer(
            "calque-lointain",
            &track_id,
            40_000_000,
            "Loin après la limite",
        ));
        editor.selected_clip_ids.insert("calque-lointain".to_owned());
        assert!(!editor.save_selection_as_motion_template("gabarit-test", "Trop long"));
        assert!(editor.error.as_ref().unwrap().contains("dépasse 30 secondes"));
    }

    #[test]
    fn all_five_motion_templates_drop_at_requested_time_alongside_long_sequence_track() {
        let mut editor = motion_editor();
        let first_track = editor.active.as_ref().unwrap().tracks[0].track_id.clone();
        let mut broll_clip = text_layer("broll-seq-1", &first_track, 0, "Séquence B-roll");
        broll_clip.duration_us = 900_000_000;
        {
            let composition = editor.active.as_mut().unwrap();
            composition.text_clips.push(broll_clip);
            composition.sequences.push(CompositionSequence {
                sequence_id: "seq-broll".to_owned(),
                name: "B-roll".to_owned(),
                clip_ids: vec!["broll-seq-1".to_owned()],
            });
            assert!(!composition.track_accepts_motion_brick(&first_track));
        }

        let templates = [
            "tech-terminal-punch",
            "agent-tree-minimal",
            "product-tilt-sphere",
            "neural-metric-explainer",
            "epic-chronology-glow",
        ];
        for (index, template_id) in templates.iter().enumerate() {
            let requested_start_us = (index as i64) * 35_000_000 + 2_000_000;
            let frame_step_us = 1_000_000 / 30;
            assert!(
                editor.drop_motion_template_on_timeline(
                    template_id,
                    None,
                    requested_start_us,
                    &Map::new(),
                ),
                "le dépôt de {template_id} a échoué : {:?}",
                editor.error
            );
            let instance = editor
                .active
                .as_ref()
                .unwrap()
                .template_instances
                .last()
                .unwrap();
            assert_eq!(instance.template_id, *template_id);
            assert!(
                (instance.start_us - requested_start_us).abs() <= frame_step_us,
                "{template_id} aurait dû démarrer vers {requested_start_us} µs, pas à {}",
                instance.start_us
            );
        }

        let brick_target = editor
            .active
            .as_ref()
            .filter(|composition| composition.track_accepts_motion_brick(&first_track))
            .map(|_| first_track.as_str());
        assert!(brick_target.is_none());
        assert!(
            editor.extract_motion_template_component(
                MOTION_TEMPLATE,
                "V_Titre_Badge",
                brick_target,
                5_000_000,
                &Map::new(),
            ),
            "{:?}",
            editor.error
        );
        let composition = editor.active.as_ref().unwrap();
        let brick_track_id = composition
            .tracks
            .iter()
            .find(|track| track.name == format!("brique/{MOTION_TEMPLATE}/V_Titre_Badge"))
            .expect("la brique crée sa piste superposée dédiée")
            .track_id
            .clone();
        let brick_clip = composition
            .text_clips
            .iter()
            .find(|clip| clip.track_id == brick_track_id)
            .expect("la brique pose son calque sur la piste superposée dédiée");
        assert!((brick_clip.start_us - 5_000_000).abs() <= 1_000_000 / 30);
        assert!(composition.validate().is_ok());
    }

    #[test]
    fn updating_motion_template_parameters_preserves_backdrop_visibility_and_unfolded_state() {
        let mut editor = motion_editor();
        let instance = dropped(&mut editor);
        assert!(instance.is_collapsed);
        assert!(editor.set_template_component_track_visibility(
            &instance.instance_id,
            "V_Fond",
            false,
        ));
        assert!(editor.set_template_instance_collapsed(&instance.instance_id, false));

        let mut parameters = Map::new();
        parameters.insert(
            "accentColor".to_owned(),
            serde_json::Value::String("#FF4D00".to_owned()),
        );
        parameters.insert(
            "hookTitle".to_owned(),
            serde_json::Value::String("Build OK".to_owned()),
        );
        assert!(
            editor.update_template_instance_parameters(&instance.instance_id, &parameters),
            "{:?}",
            editor.error
        );

        let composition = editor.active.as_ref().unwrap();
        let updated = composition
            .template_instances
            .iter()
            .find(|entry| entry.instance_id == instance.instance_id)
            .unwrap();
        assert!(!updated.is_collapsed);
        assert_eq!(
            updated.parameters.get("accentColor").and_then(|v| v.as_str()),
            Some("#FF4D00")
        );
        let backdrop_track_id = updated.track_ids.get("V_Fond").unwrap();
        assert!(!composition.track_is_visible(backdrop_track_id));
    }

    #[test]
    fn moving_motion_template_group_updates_instance_start_for_subsequent_parameter_edits() {
        let mut editor = motion_editor();
        let instance = dropped(&mut editor);
        editor.begin_timeline_drag(&instance.master_clip_id, TimelineDragMode::Move);
        editor.update_timeline_drag(3_000_000, None);
        editor.finish_timeline_drag();

        let moved_start_us = editor
            .active
            .as_ref()
            .unwrap()
            .template_instances
            .iter()
            .find(|entry| entry.instance_id == instance.instance_id)
            .unwrap()
            .start_us;
        assert_eq!(moved_start_us, 3_000_000);

        let mut parameters = Map::new();
        parameters.insert(
            "hookTitle".to_owned(),
            serde_json::Value::String("Post-déplacement".to_owned()),
        );
        assert!(
            editor.update_template_instance_parameters(&instance.instance_id, &parameters),
            "{:?}",
            editor.error
        );

        let composition = editor.active.as_ref().unwrap();
        let updated = composition
            .template_instances
            .iter()
            .find(|entry| entry.instance_id == instance.instance_id)
            .unwrap();
        assert_eq!(updated.start_us, 3_000_000);
        assert!(composition.validate().is_ok());
    }
}
