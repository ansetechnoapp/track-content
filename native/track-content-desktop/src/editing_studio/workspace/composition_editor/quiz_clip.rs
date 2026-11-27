use super::*;

impl CompositionEditorState {
    pub fn drop_quiz_template_on_track(
        &mut self,
        template_id: &str,
        target_track_id: Option<&str>,
        requested_start_us: i64,
        duration_seconds: u32,
    ) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        let manifest = match crate::editing_studio::find_manifest(template_id) {
            Ok(manifest) if manifest.category == "quiz" => manifest,
            _ => {
                self.error = Some("Le template quiz demandé n’existe plus.".into());
                return false;
            }
        };
        let Some(mut candidate) = self.active.clone() else {
            return false;
        };
        if !crate::editing_studio::CompositionAspectRatio::supports_quiz_layout(
            candidate.width,
            candidate.height,
        ) {
            self.error =
                Some("Les templates Quiz nécessitent un format exact 9:16 ou 16:9.".into());
            return false;
        }
        if let Some(track_id) = target_track_id {
            if candidate.track_index(track_id).is_none() {
                self.error = Some("La piste ciblée n’existe plus dans ce montage.".into());
                return false;
            }
            if candidate.track_is_locked(track_id) {
                self.error = Some("La piste de destination est verrouillée.".into());
                return false;
            }
        }

        let [minimum_duration, maximum_duration] = manifest.duration_seconds_range;
        let duration_seconds = duration_seconds.clamp(minimum_duration, maximum_duration);
        let Some(track_id) = target_track_id
            .map(str::to_owned)
            .or_else(|| self.selected_track_id.clone())
            .filter(|track_id| candidate.track_index(track_id).is_some())
            .or_else(|| {
                candidate
                    .tracks
                    .iter()
                    .find(|track| !track.locked)
                    .map(|track| track.track_id.clone())
            })
        else {
            self.error = Some("Aucune piste déverrouillée ne peut accueillir le clip Quiz.".into());
            return false;
        };
        if candidate.track_is_locked(&track_id) {
            self.error = Some("La piste de destination est verrouillée.".into());
            return false;
        }
        let Some((snapped_start_us, duration_us)) = self.preview_quiz_template_drop(
            template_id,
            Some(&track_id),
            requested_start_us,
            duration_seconds,
        ) else {
            self.error =
                Some("Aucun intervalle libre ne peut accueillir ce quiz à cette position.".into());
            return false;
        };
        let mut draft = crate::quiz_video::Draft::for_country("ghana");
        draft.set_template("africa-flags-scanner");
        draft.duration_seconds = (duration_us / 1_000_000) as u32;
        let mut quiz = QuizClip::from_draft(
            uuid::Uuid::new_v4().to_string(),
            track_id.clone(),
            snapped_start_us,
            draft,
        );
        quiz.background_color = "#0b2030".into();
        quiz.accent_color = "#65e6cf".into();
        quiz.secondary_color = "#ffd166".into();
        candidate.quiz_clips.push(quiz.clone());
        if let Err(error) = candidate.validate() {
            self.error = Some(error);
            return false;
        }

        self.snapshot_undo();
        self.active = Some(candidate);
        self.selected_track_id = Some(track_id);
        self.selected_clip_id = Some(quiz.clip_id.clone());
        self.selected_clip_ids.clear();
        self.selected_clip_ids.insert(quiz.clip_id);
        self.set_playhead_us(snapped_start_us);
        self.mark_changed();
        self.notice = Some("Quiz Scanner ajouté comme clip unique et modifiable.".into());
        true
    }

    pub fn preview_quiz_template_drop(
        &self,
        template_id: &str,
        target_track_id: Option<&str>,
        requested_start_us: i64,
        duration_seconds: u32,
    ) -> Option<(i64, i64)> {
        let composition = self.active.as_ref()?;
        if self.read_only() {
            return None;
        }
        if !crate::editing_studio::CompositionAspectRatio::supports_quiz_layout(
            composition.width,
            composition.height,
        ) {
            return None;
        }
        if let Some(track_id) = target_track_id
            && (composition.track_index(track_id).is_none()
                || composition.track_is_locked(track_id))
        {
            return None;
        }
        let manifest = crate::editing_studio::find_manifest(template_id).ok()?;
        if manifest.category != "quiz" {
            return None;
        }
        let [minimum_duration, maximum_duration] = manifest.duration_seconds_range;
        let duration_seconds = duration_seconds.clamp(minimum_duration, maximum_duration);
        let duration_us = i64::from(duration_seconds) * 1_000_000;
        let snapped = snap_to_frame(
            requested_start_us.max(0),
            composition.fps_num,
            composition.fps_den,
        )
        .min(
            crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US
                .saturating_sub(duration_us),
        );
        let start_us = if let Some(track_id) = target_track_id {
            nearest_track_insert_start(composition, track_id, snapped, duration_us, false)?
        } else {
            snapped
        };
        Some((
            start_us,
            duration_us.min(
                crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US
                    .saturating_sub(start_us),
            ),
        ))
    }

    pub fn update_template_instance_parameters(
        &mut self,
        instance_id: &str,
        parameters: &serde_json::Map<String, serde_json::Value>,
    ) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        let Some(mut candidate) = self.active.clone() else {
            return false;
        };
        let Some(instance) = candidate
            .template_instances
            .iter()
            .find(|instance| instance.instance_id == instance_id)
            .cloned()
        else {
            self.error = Some("Le gabarit sélectionné n’existe plus.".into());
            return false;
        };
        if instance
            .track_ids
            .values()
            .any(|track_id| candidate.track_is_locked(track_id))
        {
            self.error = Some("Une piste du gabarit est verrouillée.".into());
            return false;
        }
        let track_visibility: std::collections::HashMap<String, bool> = candidate
            .tracks
            .iter()
            .filter(|track| instance.track_ids.values().any(|id| id == &track.track_id))
            .map(|track| (track.track_id.clone(), track.visible))
            .collect();
        if let Err(error) = crate::editing_studio::apply_template(
            &mut candidate,
            &instance.template_id,
            instance.start_us,
            parameters,
            Some(instance_id),
        ) {
            self.error = Some(error);
            return false;
        }
        for track in &mut candidate.tracks {
            if let Some(&visible) = track_visibility.get(&track.track_id) {
                track.visible = visible;
            }
        }
        if let Err(error) = candidate.validate() {
            self.error = Some(error);
            return false;
        }

        self.snapshot_undo_coalesced(&format!("template-instance:{instance_id}"));
        self.active = Some(candidate);
        self.mark_changed();
        true
    }

    pub fn set_template_instance_collapsed(&mut self, instance_id: &str, collapsed: bool) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        let Some(mut candidate) = self.active.clone() else {
            return false;
        };
        match candidate.set_template_instance_collapsed(instance_id, collapsed) {
            Ok(true) => {
                self.snapshot_undo_coalesced(&format!("template-collapse:{instance_id}"));
                self.active = Some(candidate);
                self.mark_changed();
                true
            }
            Ok(false) => false,
            Err(error) => {
                self.error = Some(error);
                false
            }
        }
    }

    /// Calques masqués sur la timeline tant que leur gabarit reste plié : tous sauf le calque maître.
    pub fn folded_template_member_ids(&self) -> HashSet<String> {
        self.active
            .as_ref()
            .map(|composition| {
                composition
                    .template_instances
                    .iter()
                    .filter(|instance| instance.is_collapsed)
                    .flat_map(|instance| {
                        instance
                            .member_clip_ids
                            .iter()
                            .filter(move |clip_id| **clip_id != instance.master_clip_id)
                            .cloned()
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn detach_template_instance(&mut self, instance_id: &str) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        let Some(mut candidate) = self.active.clone() else {
            return false;
        };
        let Some(instance) = candidate
            .template_instances
            .iter()
            .find(|instance| instance.instance_id == instance_id)
            .cloned()
        else {
            self.error = Some("Le gabarit sélectionné n’existe plus.".into());
            return false;
        };
        candidate
            .template_instances
            .retain(|entry| entry.instance_id != instance_id);
        for group in &mut candidate.linked_clip_groups {
            group.retain(|clip_id| !instance.member_clip_ids.contains(clip_id));
        }
        candidate.normalize_linked_clip_groups();
        if let Err(error) = candidate.validate() {
            self.error = Some(error);
            return false;
        }

        self.snapshot_undo();
        self.active = Some(candidate);
        self.mark_changed();
        self.notice = Some("Gabarit détaché; les calques natifs restent sur la timeline.".into());
        true
    }

    pub fn restore_quiz_template_as_single_clip(&mut self, instance_id: &str) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        let Some(mut candidate) = self.active.clone() else {
            return false;
        };
        let Some(instance) = candidate
            .template_instances
            .iter()
            .find(|instance| {
                instance.instance_id == instance_id
                    && instance.category == "quiz"
                    && instance.template_id == "quiz-scanner-dynamic"
            })
            .cloned()
        else {
            self.error = Some(
                "Cette ancienne instance Quiz ne peut pas être restaurée comme clip unique.".into(),
            );
            return false;
        };
        if !crate::editing_studio::CompositionAspectRatio::supports_quiz_layout(
            candidate.width,
            candidate.height,
        ) {
            self.error = Some(
                "La composition doit être au format exact 9:16 ou 16:9 pour restaurer le Quiz."
                    .into(),
            );
            return false;
        }

        let parameter_text = |key: &str| {
            instance
                .parameters
                .get(key)
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned)
        };
        let Some(question) =
            parameter_text("question").filter(|question| !question.trim().is_empty())
        else {
            self.error = Some("La question de l’ancienne instance Quiz est absente; ses calques ont été conservés.".into());
            return false;
        };
        let Some(options) = instance
            .parameters
            .get("options")
            .and_then(serde_json::Value::as_array)
            .map(|values| {
                values
                    .iter()
                    .filter_map(serde_json::Value::as_str)
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            })
            .filter(|values| values.len() == 3)
        else {
            self.error = Some("Les trois choix de l’ancienne instance Quiz ne sont pas récupérables; ses calques ont été conservés.".into());
            return false;
        };
        let Some(correct_index) = instance
            .parameters
            .get("correctIndex")
            .and_then(serde_json::Value::as_u64)
            .and_then(|index| usize::try_from(index).ok())
            .filter(|index| *index < options.len())
        else {
            self.error = Some("La bonne réponse de l’ancienne instance Quiz est invalide; ses calques ont été conservés.".into());
            return false;
        };
        let duration_seconds = instance
            .parameters
            .get("durationSeconds")
            .and_then(serde_json::Value::as_u64)
            .and_then(|seconds| u32::try_from(seconds).ok())
            .unwrap_or_else(|| (instance.duration_us / 1_000_000) as u32);
        if !(crate::quiz_video::MIN_DURATION_SECONDS..=crate::quiz_video::MAX_DURATION_SECONDS)
            .contains(&duration_seconds)
            || instance.duration_us != i64::from(duration_seconds) * 1_000_000
        {
            self.error = Some("La durée de l’ancienne instance Quiz ne correspond pas à une durée native prise en charge; ses calques ont été conservés.".into());
            return false;
        }

        let country_id = legacy_quiz_flag_country(parameter_text("clueFlag").as_deref());
        let mut draft = crate::quiz_video::Draft::for_country(country_id);
        draft.set_template("africa-flags-scanner");
        draft.title = parameter_text("subject").unwrap_or(draft.title);
        draft.question = question;
        draft.options = options;
        draft.correct_index = correct_index;
        draft.explanation = parameter_text("explanation").unwrap_or(draft.explanation);
        draft.duration_seconds = duration_seconds;
        draft.touch();

        let clue_asset_id = match instance.parameters.get("clueImage") {
            None | Some(serde_json::Value::Null) => None,
            Some(serde_json::Value::String(asset_id)) => {
                if !candidate.assets.iter().any(|asset| {
                    asset.asset_id == *asset_id
                        && asset.kind == crate::editing_studio::CompositionAssetKind::Image
                }) {
                    self.error = Some("L’image indice de l’ancienne instance Quiz est introuvable; ses calques ont été conservés.".into());
                    return false;
                }
                Some(asset_id.clone())
            }
            Some(_) => {
                self.error = Some("La référence à l’image indice de l’ancienne instance Quiz est invalide; ses calques ont été conservés.".into());
                return false;
            }
        };

        let mut quiz = crate::editing_studio::QuizClip::from_draft(
            uuid::Uuid::new_v4().to_string(),
            String::new(),
            instance.start_us,
            draft,
        );
        quiz.background_color =
            parameter_text("backgroundColor").unwrap_or_else(|| "#0b2030".into());
        quiz.accent_color = parameter_text("accentColor").unwrap_or_else(|| "#65e6cf".into());
        quiz.secondary_color = parameter_text("secondaryColor").unwrap_or_else(|| "#ffd166".into());
        quiz.cta_text =
            parameter_text("ctaText").unwrap_or_else(|| "Tu avais bon ? Commente A, B ou C".into());
        quiz.clue_asset_id = clue_asset_id;
        quiz.customized = true;

        let removed_ids = instance
            .member_clip_ids
            .iter()
            .cloned()
            .collect::<HashSet<_>>();
        if removed_ids.is_empty() {
            self.error =
                Some("L’ancienne instance Quiz ne contient aucun calque récupérable.".into());
            return false;
        }
        let other_template_track_ids = candidate
            .template_instances
            .iter()
            .filter(|other| other.instance_id != instance_id)
            .flat_map(|other| other.track_ids.values().cloned())
            .collect::<HashSet<_>>();
        let instance_track_ids = instance.track_ids.values().cloned().collect::<HashSet<_>>();

        candidate
            .video_clips
            .retain(|clip| !removed_ids.contains(&clip.clip_id));
        candidate
            .image_clips
            .retain(|clip| !removed_ids.contains(&clip.clip_id));
        candidate
            .text_clips
            .retain(|clip| !removed_ids.contains(&clip.clip_id));
        candidate
            .audio_clips
            .retain(|clip| !removed_ids.contains(&clip.clip_id));
        candidate
            .quiz_clips
            .retain(|clip| !removed_ids.contains(&clip.clip_id));
        candidate
            .keyframes
            .retain(|keyframe| !removed_ids.contains(&keyframe.clip_id));
        candidate
            .video_playback_rates
            .retain(|clip_id, _| !removed_ids.contains(clip_id));
        candidate
            .video_fit_modes
            .retain(|clip_id, _| !removed_ids.contains(clip_id));
        candidate
            .visual_fit_modes
            .retain(|clip_id, _| !removed_ids.contains(clip_id));
        candidate
            .canvas_background_modes
            .retain(|clip_id, _| !removed_ids.contains(clip_id));
        candidate
            .canvas_background_colors
            .retain(|clip_id, _| !removed_ids.contains(clip_id));
        candidate
            .source_audio_muted_clip_ids
            .retain(|clip_id| !removed_ids.contains(clip_id));
        candidate
            .clip_visual_variations
            .retain(|clip_id, _| !removed_ids.contains(clip_id));
        candidate
            .clip_effects
            .retain(|clip_id, _| !removed_ids.contains(clip_id));
        candidate.prune_text_audio_for_deleted_clips(&instance.member_clip_ids);

        for sequence in &mut candidate.sequences {
            let mut replaced = false;
            let mut clip_ids = Vec::with_capacity(sequence.clip_ids.len());
            for clip_id in &sequence.clip_ids {
                if removed_ids.contains(clip_id) {
                    if !replaced {
                        clip_ids.push(quiz.clip_id.clone());
                        replaced = true;
                    }
                } else {
                    clip_ids.push(clip_id.clone());
                }
            }
            sequence.clip_ids = clip_ids;
        }
        candidate
            .sequences
            .retain(|sequence| !sequence.clip_ids.is_empty());
        for group in &mut candidate.linked_clip_groups {
            let mut replaced = false;
            let mut clip_ids = Vec::with_capacity(group.len());
            for clip_id in group.iter() {
                if removed_ids.contains(clip_id) {
                    if !replaced {
                        clip_ids.push(quiz.clip_id.clone());
                        replaced = true;
                    }
                } else {
                    clip_ids.push(clip_id.clone());
                }
            }
            *group = clip_ids;
        }
        candidate.normalize_linked_clip_groups();
        candidate
            .template_instances
            .retain(|other| other.instance_id != instance_id);

        let mut used_track_ids = candidate
            .video_clips
            .iter()
            .map(|clip| clip.track_id.clone())
            .chain(
                candidate
                    .image_clips
                    .iter()
                    .map(|clip| clip.track_id.clone()),
            )
            .chain(
                candidate
                    .text_clips
                    .iter()
                    .map(|clip| clip.track_id.clone()),
            )
            .chain(
                candidate
                    .audio_clips
                    .iter()
                    .map(|clip| clip.track_id.clone()),
            )
            .chain(
                candidate
                    .quiz_clips
                    .iter()
                    .map(|clip| clip.track_id.clone()),
            )
            .collect::<HashSet<_>>();
        let reusable_track_id = instance_track_ids
            .iter()
            .find(|track_id| {
                !other_template_track_ids.contains(*track_id)
                    && !used_track_ids.contains(*track_id)
                    && candidate.tracks.iter().any(|track| {
                        track.track_id == **track_id && track.name.starts_with("template/")
                    })
            })
            .cloned();
        let target_track_id = if let Some(track_id) = reusable_track_id {
            if let Some(track) = candidate
                .tracks
                .iter_mut()
                .find(|track| track.track_id == track_id)
            {
                track.name = "Quiz".into();
                track.locked = false;
                track.visible = true;
                track.muted = false;
            }
            track_id
        } else if let Some(track_id) = candidate.add_track() {
            if let Some(track) = candidate
                .tracks
                .iter_mut()
                .find(|track| track.track_id == track_id)
            {
                track.name = "Quiz".into();
            }
            track_id
        } else {
            self.error = Some("Aucune piste Quiz ne peut être créée après le nettoyage; les calques d’origine ont été conservés.".into());
            return false;
        };
        quiz.track_id = target_track_id.clone();
        candidate.quiz_clips.push(quiz.clone());
        used_track_ids.insert(target_track_id.clone());
        candidate.tracks.retain(|track| {
            !instance_track_ids.contains(&track.track_id)
                || other_template_track_ids.contains(&track.track_id)
                || used_track_ids.contains(&track.track_id)
                || !track.name.starts_with("template/")
        });

        if let Err(error) = candidate.validate() {
            self.error = Some(error);
            return false;
        }
        self.snapshot_undo();
        self.active = Some(candidate);
        self.selected_track_id = Some(target_track_id);
        self.selected_clip_id = Some(quiz.clip_id.clone());
        self.selected_clip_ids = [quiz.clip_id].into_iter().collect();
        self.set_playhead_us(instance.start_us);
        self.mark_changed();
        self.notice = Some("Ancien gabarit restauré en un seul clip Quiz; les pistes template inutilisées ont été nettoyées. Annuler reste disponible.".into());
        true
    }

    pub fn update_quiz_clip(&mut self, mut updated: QuizClip, edit_key: &str) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        let Some(mut candidate) = self.active.clone() else {
            return false;
        };
        let Some(index) = candidate
            .quiz_clips
            .iter()
            .position(|clip| clip.clip_id == updated.clip_id)
        else {
            return false;
        };
        if candidate.quiz_clips[index].track_id != updated.track_id
            || candidate.quiz_clips[index].start_us != updated.start_us
        {
            self.error =
                Some("L’inspecteur ne peut pas modifier la piste ou le départ du quiz.".into());
            return false;
        }
        if candidate.track_is_locked(&updated.track_id) {
            self.error = Some("La piste du quiz est verrouillée.".into());
            return false;
        }
        let requested_duration = updated.draft.duration_seconds;
        updated.set_duration_seconds(requested_duration);
        candidate.quiz_clips[index] = updated;
        if let Err(error) = candidate.validate() {
            self.error = Some(error);
            return false;
        }
        self.snapshot_undo_coalesced(edit_key);
        self.active = Some(candidate);
        self.mark_changed();
        true
    }

    pub fn unpack_quiz_clip_to_layers(&mut self, clip_id: &str) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        let Some(mut candidate) = self.active.clone() else {
            return false;
        };
        let Some(quiz_index) = candidate
            .quiz_clips
            .iter()
            .position(|clip| clip.clip_id == clip_id)
        else {
            self.error = Some("Le clip quiz à éclater n’existe plus dans ce montage.".into());
            return false;
        };
        let quiz = candidate.quiz_clips[quiz_index].clone();
        let is_landscape = crate::editing_studio::CompositionAspectRatio::from_dimensions(
            candidate.width,
            candidate.height,
        ) == Some(crate::editing_studio::CompositionAspectRatio::Landscape16x9);
        let text_alignment = if is_landscape {
            TextAlignment::Left
        } else {
            TextAlignment::Center
        };
        let right_column_x = if is_landscape { 74.0 } else { 50.0 };
        let previous_group = candidate
            .linked_clip_group(clip_id)
            .map(|group| group.to_vec())
            .unwrap_or_default();
        if candidate.tracks.len().saturating_add(4) > crate::editing_studio::MAX_COMPOSITION_TRACKS
        {
            self.error = Some(format!(
                "Quatre pistes sont nécessaires pour éclater ce quiz; la composition a atteint sa limite de {} pistes.",
                crate::editing_studio::MAX_COMPOSITION_TRACKS
            ));
            return false;
        }
        if candidate.track_is_locked(&quiz.track_id) {
            self.error = Some("La piste du quiz est verrouillée.".into());
            return false;
        }

        let mut layer_tracks = Vec::with_capacity(4);
        for name in ["V_Fond", "V_Indice", "V_Questions", "V_Options"] {
            let Some(track_id) = candidate.add_track() else {
                self.error = Some(format!(
                    "Quatre pistes sont nécessaires pour éclater ce quiz; la composition a atteint sa limite de {} pistes.",
                    crate::editing_studio::MAX_COMPOSITION_TRACKS
                ));
                return false;
            };
            if let Some(track) = candidate
                .tracks
                .iter_mut()
                .find(|track| track.track_id == track_id)
            {
                track.name = name.to_owned();
            }
            layer_tracks.push(track_id);
        }
        let [background_track, clue_track, question_track, options_track] = layer_tracks.as_slice()
        else {
            return false;
        };

        let all_start = quiz.start_us;
        let all_duration = quiz.duration_us;
        let timing = QuizUnpackTiming::from_clip(&candidate, &quiz);
        let fps_num = candidate.fps_num.max(1);
        let fps_den = candidate.fps_den.max(1);
        let local_at = |seconds: f64| local_time_us(fps_num, fps_den, seconds, all_duration);
        let local_end = all_duration;
        let mut group_ids = Vec::new();
        let mut keyframe_targets = Vec::<(String, i64)>::new();
        let mut clue_image_transform = None;

        let background_id = uuid::Uuid::new_v4().to_string();
        candidate.text_clips.push(TextClip {
            clip_id: background_id.clone(),
            track_id: background_track.clone(),
            start_us: all_start,
            duration_us: all_duration,
            text: String::new(),
            font_size_px: 8.0,
            color_hex: "#ffffff".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: false,
            box_style: Some(TextClipBoxStyle {
                width_percent: Some(100.0),
                height_percent: Some(100.0),
                background_color_hex: Some(quiz.background_color.clone()),
                ..TextClipBoxStyle::default()
            }),
        });
        group_ids.push(background_id.clone());
        keyframe_targets.push((background_id, 0));

        let subject_id = push_quiz_text_layer_with_alignment(
            &mut candidate,
            &mut group_ids,
            &mut keyframe_targets,
            all_start,
            all_duration,
            0,
            local_end,
            question_track,
            "QUIZ EXPRESS · DRAPEAUX D’AFRIQUE".into(),
            22.0,
            quiz.accent_color.as_str(),
            right_column_x,
            if is_landscape { 12.0 } else { 9.0 },
            text_alignment,
            true,
            if is_landscape {
                Some(TextClipBoxStyle {
                    width_percent: Some(44.0),
                    ..TextClipBoxStyle::default()
                })
            } else {
                None
            },
        );
        let question_id = push_quiz_text_layer_with_alignment(
            &mut candidate,
            &mut group_ids,
            &mut keyframe_targets,
            all_start,
            all_duration,
            0,
            local_end,
            question_track,
            quiz.draft.question.clone(),
            if is_landscape { 36.0 } else { 48.0 },
            "#f7fbff",
            right_column_x,
            if is_landscape { 24.0 } else { 19.0 },
            text_alignment,
            true,
            if is_landscape {
                Some(TextClipBoxStyle {
                    width_percent: Some(44.0),
                    ..TextClipBoxStyle::default()
                })
            } else {
                None
            },
        );

        let clue_start_local = local_at(timing.flag_start).min(all_duration.saturating_sub(1));
        let clue_start = all_start.saturating_add(clue_start_local);
        let clue_duration = all_duration.saturating_sub(clue_start_local).max(1);
        let clue_id = uuid::Uuid::new_v4().to_string();
        if let Some(asset_id) = quiz.clue_asset_id.as_deref() {
            let asset_dimensions = candidate
                .asset(asset_id)
                .map(|asset| (asset.width.max(1), asset.height.max(1)))
                .unwrap_or((candidate.width.max(1), candidate.height.max(1)));
            candidate.image_clips.push(ImageClip {
                clip_id: clue_id.clone(),
                asset_id: asset_id.to_owned(),
                track_id: clue_track.clone(),
                start_us: clue_start,
                duration_us: clue_duration,
                design_frame_id: None,
                scene_id: None,
                auto_timing: false,
            });
            group_ids.push(clue_id.clone());
            keyframe_targets.push((clue_id.clone(), clue_start_local));
            let image_width = f64::from(asset_dimensions.0);
            let image_height = f64::from(asset_dimensions.1);
            let base_scale = (f64::from(candidate.width.max(1)) / image_width)
                .min(f64::from(candidate.height.max(1)) / image_height);
            let target_width =
                f64::from(candidate.width.max(1)) * if is_landscape { 0.40 } else { 0.76 };
            let target_height =
                f64::from(candidate.height.max(1)) * if is_landscape { 0.60 } else { 0.24 };
            let contain_scale = (target_width / (image_width * base_scale.max(0.0001)))
                .min(target_height / (image_height * base_scale.max(0.0001)))
                .clamp(0.01, 20.0);
            let clue_offset_x = if is_landscape {
                f64::from(candidate.width) * 0.26 - f64::from(candidate.width) * 0.5
            } else {
                0.0
            };
            let clue_offset_y = f64::from(candidate.height)
                * if is_landscape { 0.50 } else { 0.32 }
                - f64::from(candidate.height) * 0.5;
            clue_image_transform =
                Some((clue_id.clone(), clue_offset_x, clue_offset_y, contain_scale));
            push_quiz_text_layer(
                &mut candidate,
                &mut group_ids,
                &mut keyframe_targets,
                all_start,
                all_duration,
                clue_start_local,
                local_end,
                question_track,
                String::new(),
                8.0,
                "#ffffff",
                if is_landscape { 26.0 } else { 50.0 },
                if is_landscape { 50.0 } else { 32.0 },
                false,
                Some(TextClipBoxStyle {
                    width_percent: Some(if is_landscape { 40.0 } else { 76.0 }),
                    height_percent: Some(if is_landscape { 60.0 } else { 24.0 }),
                    border_color_hex: Some(quiz.accent_color.clone()),
                    border_width_px: Some(3.0),
                    corner_radius_px: Some(if is_landscape { 24.0 } else { 30.0 }),
                    ..TextClipBoxStyle::default()
                }),
            );
        } else {
            candidate.text_clips.push(TextClip {
                clip_id: clue_id.clone(),
                track_id: clue_track.clone(),
                start_us: clue_start,
                duration_us: clue_duration,
                text: String::new(),
                font_size_px: 8.0,
                color_hex: "#ffffff".into(),
                x_percent: if is_landscape { 26.0 } else { 50.0 },
                y_percent: if is_landscape { 50.0 } else { 32.0 },
                alignment: TextAlignment::Center,
                bold: false,
                box_style: Some(TextClipBoxStyle {
                    width_percent: Some(if is_landscape { 40.0 } else { 76.0 }),
                    height_percent: Some(if is_landscape { 60.0 } else { 24.0 }),
                    background_color_hex: Some("#f7f7f2".into()),
                    border_color_hex: Some(quiz.accent_color.clone()),
                    border_width_px: Some(3.0),
                    corner_radius_px: Some(if is_landscape { 24.0 } else { 30.0 }),
                    procedural_flag_pattern: Some(quiz.draft.country().flag_pattern.to_owned()),
                    ..TextClipBoxStyle::default()
                }),
            });
            group_ids.push(clue_id.clone());
            keyframe_targets.push((clue_id.clone(), clue_start_local));
        }
        let clue_label_id = push_quiz_text_layer_with_alignment(
            &mut candidate,
            &mut group_ids,
            &mut keyframe_targets,
            all_start,
            all_duration,
            clue_start_local,
            local_end,
            question_track,
            "INDICE VISUEL".into(),
            17.0,
            "#f7fbff",
            if is_landscape { 26.0 } else { 50.0 },
            if is_landscape { 23.0 } else { 22.5 },
            text_alignment,
            true,
            None,
        );

        let options_start_local =
            local_at(timing.options_start).min(all_duration.saturating_sub(1));
        let reveal_start_local = local_at(timing.reveal_start).min(all_duration.saturating_sub(1));
        let instruction_id = push_quiz_text_layer_with_alignment(
            &mut candidate,
            &mut group_ids,
            &mut keyframe_targets,
            all_start,
            all_duration,
            options_start_local,
            reveal_start_local.max(options_start_local + 1),
            options_track,
            "Observe l’indice et choisis une réponse".into(),
            21.0,
            "#9ab0c4",
            right_column_x,
            if is_landscape { 31.0 } else { 43.0 },
            text_alignment,
            false,
            if is_landscape {
                Some(TextClipBoxStyle {
                    width_percent: Some(44.0),
                    ..TextClipBoxStyle::default()
                })
            } else {
                None
            },
        );
        let _ = instruction_id;

        let mut option_ids = Vec::with_capacity(3);
        for index in 0..3 {
            let option_start_local = local_at(timing.options_start + index as f64 * 0.10)
                .min(all_duration.saturating_sub(1));
            let letter = char::from(b'A' + index as u8);
            let option = quiz.draft.options.get(index).cloned().unwrap_or_default();
            let option_id = push_quiz_text_layer_with_alignment(
                &mut candidate,
                &mut group_ids,
                &mut keyframe_targets,
                all_start,
                all_duration,
                option_start_local,
                local_end,
                options_track,
                format!("{letter}  ·  {option}"),
                33.0,
                "#f7fbff",
                right_column_x,
                if is_landscape {
                    38.0 + index as f32 * 10.0
                } else {
                    51.0 + index as f32 * 10.5
                },
                text_alignment,
                true,
                Some(TextClipBoxStyle {
                    width_percent: Some(if is_landscape { 44.0 } else { 84.0 }),
                    height_percent: Some(if is_landscape { 8.0 } else { 8.5 }),
                    background_color_hex: Some("#101d2f".into()),
                    border_color_hex: Some("#f7fbff".into()),
                    border_width_px: Some(2.0),
                    corner_radius_px: Some(22.0),
                    padding_x_px: Some(22.0),
                    padding_y_px: Some(12.0),
                    ..TextClipBoxStyle::default()
                }),
            );
            option_ids.push(option_id);
        }

        let timer_start_local = local_at(timing.timer_start).min(all_duration.saturating_sub(1));
        let timer_window = reveal_start_local.saturating_sub(timer_start_local).max(3);
        for index in 0..3 {
            let start = timer_start_local + timer_window * index / 3;
            let end = (timer_start_local + timer_window * (index + 1) / 3)
                .max(start + 1)
                .min(all_duration);
            let countdown_id = push_quiz_text_layer(
                &mut candidate,
                &mut group_ids,
                &mut keyframe_targets,
                all_start,
                all_duration,
                start,
                end,
                options_track,
                format!("{:02}", 3 - index),
                28.0,
                quiz.accent_color.as_str(),
                if is_landscape { 94.0 } else { 91.0 },
                if is_landscape { 36.0 } else { 82.0 },
                true,
                None,
            );
            let _ = countdown_id;
        }

        let wait_end = reveal_start_local.max(options_start_local + 1);
        let wait_id = push_quiz_text_layer_with_alignment(
            &mut candidate,
            &mut group_ids,
            &mut keyframe_targets,
            all_start,
            all_duration,
            timer_start_local,
            wait_end,
            options_track,
            "Ta réponse ?".into(),
            22.0,
            "#9ab0c4",
            right_column_x,
            if is_landscape { 34.0 } else { 82.0 },
            text_alignment,
            true,
            if is_landscape {
                Some(TextClipBoxStyle {
                    width_percent: Some(44.0),
                    ..TextClipBoxStyle::default()
                })
            } else {
                None
            },
        );
        let _ = wait_id;

        let correct_index = quiz.draft.correct_index.min(2);
        let correct_letter = char::from(b'A' + correct_index as u8);
        let correct_answer = quiz
            .draft
            .options
            .get(correct_index)
            .map(String::as_str)
            .unwrap_or("");
        let answer_id = push_quiz_text_layer_with_alignment(
            &mut candidate,
            &mut group_ids,
            &mut keyframe_targets,
            all_start,
            all_duration,
            reveal_start_local,
            local_end,
            options_track,
            format!("BONNE RÉPONSE · {correct_letter} — {correct_answer}"),
            26.0,
            "#48d597",
            right_column_x,
            if is_landscape { 78.0 } else { 82.0 },
            text_alignment,
            true,
            Some(TextClipBoxStyle {
                width_percent: Some(if is_landscape { 44.0 } else { 84.0 }),
                height_percent: Some(7.5),
                background_color_hex: Some("#123b31".into()),
                border_color_hex: Some("#48d597".into()),
                border_width_px: Some(2.0),
                corner_radius_px: Some(22.0),
                padding_x_px: Some(18.0),
                padding_y_px: Some(10.0),
                ..TextClipBoxStyle::default()
            }),
        );
        let explanation_start_local =
            local_at(timing.explanation_start).min(all_duration.saturating_sub(1));
        let explanation_id = push_quiz_text_layer_with_alignment(
            &mut candidate,
            &mut group_ids,
            &mut keyframe_targets,
            all_start,
            all_duration,
            explanation_start_local,
            local_end,
            options_track,
            quiz.draft.explanation.clone(),
            21.0,
            "#f7fbff",
            right_column_x,
            if is_landscape { 86.0 } else { 89.5 },
            text_alignment,
            false,
            Some(TextClipBoxStyle {
                width_percent: Some(if is_landscape { 44.0 } else { 84.0 }),
                height_percent: Some(if is_landscape { 12.0 } else { 5.8 }),
                background_color_hex: Some("#101d2f".into()),
                border_color_hex: Some("#48d597".into()),
                border_width_px: Some(1.5),
                corner_radius_px: Some(18.0),
                padding_x_px: Some(14.0),
                padding_y_px: Some(8.0),
                ..TextClipBoxStyle::default()
            }),
        );
        let cta_start_local = local_at(timing.cta_start).min(all_duration.saturating_sub(1));
        let cta_id = push_quiz_text_layer_with_alignment(
            &mut candidate,
            &mut group_ids,
            &mut keyframe_targets,
            all_start,
            all_duration,
            cta_start_local,
            local_end,
            question_track,
            quiz.cta_text.clone(),
            20.0,
            "#9ab0c4",
            right_column_x,
            if is_landscape { 94.0 } else { 96.0 },
            text_alignment,
            true,
            Some(TextClipBoxStyle {
                width_percent: Some(if is_landscape { 44.0 } else { 82.0 }),
                height_percent: Some(5.4),
                background_color_hex: Some(quiz.background_color.clone()),
                border_color_hex: Some(quiz.accent_color.clone()),
                border_width_px: Some(1.0),
                corner_radius_px: Some(18.0),
                padding_x_px: Some(12.0),
                padding_y_px: Some(6.0),
                ..TextClipBoxStyle::default()
            }),
        );

        for (target_clip_id, removed_prefix_us) in &keyframe_targets {
            crate::editing_studio::animation::duplicate_keyframes_for_clip(
                &mut candidate,
                clip_id,
                target_clip_id,
                *removed_prefix_us,
            );
        }
        for (target_clip_id, _) in &keyframe_targets {
            crate::editing_studio::animation::prune_keyframes_for_clip(
                &mut candidate,
                target_clip_id,
            );
        }
        if let Some((image_id, offset_x, offset_y, scale)) = clue_image_transform {
            set_quiz_image_transform(&mut candidate, &image_id, offset_x, offset_y, scale);
        }
        add_quiz_entrance(
            &mut candidate,
            &subject_id,
            all_duration,
            300_000,
            18.0,
            0.98,
        );
        add_quiz_entrance(
            &mut candidate,
            &question_id,
            all_duration,
            420_000,
            26.0,
            0.96,
        );
        add_quiz_entrance(&mut candidate, &clue_id, all_duration, 360_000, 18.0, 0.96);
        add_quiz_entrance(
            &mut candidate,
            &clue_label_id,
            all_duration,
            360_000,
            12.0,
            0.98,
        );
        add_quiz_entrance(
            &mut candidate,
            &instruction_id,
            all_duration,
            240_000,
            12.0,
            0.98,
        );
        for option_id in &option_ids {
            add_quiz_entrance(&mut candidate, option_id, all_duration, 300_000, 18.0, 0.97);
        }
        for target_id in [&answer_id, &explanation_id, &cta_id] {
            add_quiz_entrance(&mut candidate, target_id, all_duration, 280_000, 12.0, 0.98);
        }
        candidate.keyframes.retain(|key| key.clip_id != clip_id);
        candidate.quiz_clips.remove(quiz_index);
        if !previous_group.is_empty() {
            candidate.unlink_clip(clip_id);
        }
        let mut replacement_group = previous_group
            .into_iter()
            .filter(|member| member != clip_id)
            .collect::<Vec<_>>();
        replacement_group.extend(group_ids);
        if let Err(error) = candidate.link_clip_group(replacement_group) {
            self.error = Some(error);
            return false;
        }
        if let Err(error) = candidate.validate() {
            self.error = Some(error);
            return false;
        }
        self.snapshot_undo();
        self.active = Some(candidate);
        self.selected_track_id = Some(question_track.clone());
        self.selected_clip_id = Some(question_id.clone());
        self.selected_clip_ids = [question_id].into_iter().collect();
        self.set_playhead_us(all_start);
        self.mark_changed();
        self.notice = Some("Le quiz a été éclaté en calques natifs modifiables et liés.".into());
        true
    }
}

#[derive(Clone, Copy)]
struct QuizUnpackTiming {
    flag_start: f64,
    options_start: f64,
    timer_start: f64,
    reveal_start: f64,
    explanation_start: f64,
    cta_start: f64,
}

impl QuizUnpackTiming {
    fn from_clip(composition: &Composition, quiz: &QuizClip) -> Self {
        let fps_num = composition.fps_num.max(1);
        let fps_den = composition.fps_den.max(1);
        let fps = f64::from(fps_num) / f64::from(fps_den);
        let frame_count = (f64::from(quiz.draft.duration_seconds) * fps)
            .round()
            .max(1.0);
        let duration = frame_count / fps;
        let extended = duration >= 8.0;
        let reveal_start = if extended {
            5.8_f64.max(duration - 3.2)
        } else {
            3.45_f64.max(duration - 1.55)
        };
        let reveal_end = (duration - 0.65).min(reveal_start + 0.85);
        let explanation_start = (reveal_end - 0.15).min(reveal_start + 0.58);
        let cta_start = if extended {
            (explanation_start + 0.75).max(duration - 1.15)
        } else {
            (explanation_start + 0.3).max(duration - 0.55)
        };
        Self {
            flag_start: 0.55,
            options_start: 1.35,
            timer_start: if extended { 2.25 } else { 2.1 },
            reveal_start,
            explanation_start,
            cta_start,
        }
    }
}

fn local_time_us(fps_num: u32, fps_den: u32, seconds: f64, duration_us: i64) -> i64 {
    let frame = (seconds.max(0.0) * f64::from(fps_num.max(1)) / f64::from(fps_den.max(1)))
        .round()
        .clamp(0.0, f64::from(u32::MAX)) as u32;
    let numerator = i128::from(frame) * 1_000_000 * i128::from(fps_den.max(1));
    let denominator = i128::from(fps_num.max(1));
    ((numerator + denominator / 2) / denominator).clamp(0, i128::from(duration_us)) as i64
}

#[allow(clippy::too_many_arguments)]
fn push_quiz_text_layer(
    composition: &mut Composition,
    group_ids: &mut Vec<String>,
    keyframe_targets: &mut Vec<(String, i64)>,
    quiz_start_us: i64,
    quiz_duration_us: i64,
    local_start_us: i64,
    local_end_us: i64,
    track_id: &str,
    text: String,
    font_size_px: f32,
    color_hex: &str,
    x_percent: f32,
    y_percent: f32,
    bold: bool,
    box_style: Option<TextClipBoxStyle>,
) -> String {
    push_quiz_text_layer_with_alignment(
        composition,
        group_ids,
        keyframe_targets,
        quiz_start_us,
        quiz_duration_us,
        local_start_us,
        local_end_us,
        track_id,
        text,
        font_size_px,
        color_hex,
        x_percent,
        y_percent,
        TextAlignment::Center,
        bold,
        box_style,
    )
}

#[allow(clippy::too_many_arguments)]
fn push_quiz_text_layer_with_alignment(
    composition: &mut Composition,
    group_ids: &mut Vec<String>,
    keyframe_targets: &mut Vec<(String, i64)>,
    quiz_start_us: i64,
    quiz_duration_us: i64,
    local_start_us: i64,
    local_end_us: i64,
    track_id: &str,
    text: String,
    font_size_px: f32,
    color_hex: &str,
    x_percent: f32,
    y_percent: f32,
    alignment: TextAlignment,
    bold: bool,
    box_style: Option<TextClipBoxStyle>,
) -> String {
    let local_start_us = local_start_us.clamp(0, quiz_duration_us.saturating_sub(1));
    let local_end_us = local_end_us.clamp(local_start_us.saturating_add(1), quiz_duration_us);
    let clip_id = uuid::Uuid::new_v4().to_string();
    let max_width_percent = box_style.as_ref().and_then(|style| style.width_percent);
    let has_visible_text = !text.is_empty();
    composition.text_clips.push(TextClip {
        clip_id: clip_id.clone(),
        track_id: track_id.to_owned(),
        start_us: quiz_start_us.saturating_add(local_start_us),
        duration_us: local_end_us.saturating_sub(local_start_us),
        text,
        font_size_px,
        color_hex: color_hex.to_owned(),
        x_percent,
        y_percent,
        alignment,
        bold,
        box_style,
    });
    if has_visible_text && let Some(max_width_percent) = max_width_percent {
        let mut treatment = crate::editing_studio::TextTreatment::neutral_for_clip(clip_id.clone());
        treatment.font_weight = if bold { 700 } else { 400 };
        treatment.max_width_percent = max_width_percent;
        treatment.shadow = None;
        composition.text_audio.treatments.push(treatment);
    }
    group_ids.push(clip_id.clone());
    keyframe_targets.push((clip_id.clone(), local_start_us));
    clip_id
}

fn add_quiz_keyframe(
    composition: &mut Composition,
    clip_id: &str,
    property: crate::editing_studio::AnimationProperty,
    frame: u32,
    value: f64,
) {
    composition
        .keyframes
        .push(crate::editing_studio::CompositionKeyframe {
            keyframe_id: uuid::Uuid::new_v4().to_string(),
            clip_id: clip_id.to_owned(),
            property,
            frame,
            value,
            interpolation: crate::editing_studio::KeyframeInterpolation::Linear,
        });
}

fn add_quiz_entrance(
    composition: &mut Composition,
    clip_id: &str,
    duration_us: i64,
    fade_us: i64,
    offset_y_px: f64,
    starting_scale: f64,
) {
    let last_frame = crate::editing_studio::max_keyframe_frame(composition, duration_us);
    let end_frame = crate::editing_studio::us_to_frame(composition, fade_us).min(last_frame);
    if end_frame == 0 {
        return;
    }
    use crate::editing_studio::AnimationProperty;
    if !has_quiz_keyframe(composition, clip_id, AnimationProperty::Opacity) {
        add_quiz_keyframe(composition, clip_id, AnimationProperty::Opacity, 0, 0.0);
        add_quiz_keyframe(
            composition,
            clip_id,
            AnimationProperty::Opacity,
            end_frame,
            1.0,
        );
    }
    if !has_quiz_keyframe(composition, clip_id, AnimationProperty::PositionY) {
        add_quiz_keyframe(
            composition,
            clip_id,
            AnimationProperty::PositionY,
            0,
            offset_y_px,
        );
        add_quiz_keyframe(
            composition,
            clip_id,
            AnimationProperty::PositionY,
            end_frame,
            0.0,
        );
    }
    for property in [AnimationProperty::ScaleX, AnimationProperty::ScaleY] {
        if !has_quiz_keyframe(composition, clip_id, property) {
            add_quiz_keyframe(composition, clip_id, property, 0, starting_scale);
            add_quiz_keyframe(composition, clip_id, property, end_frame, 1.0);
        }
    }
}

fn has_quiz_keyframe(
    composition: &Composition,
    clip_id: &str,
    property: crate::editing_studio::AnimationProperty,
) -> bool {
    composition
        .keyframes
        .iter()
        .any(|key| key.clip_id == clip_id && key.property == property)
}

fn set_quiz_image_transform(
    composition: &mut Composition,
    clip_id: &str,
    offset_x_px: f64,
    offset_y_px: f64,
    scale: f64,
) {
    use crate::editing_studio::AnimationProperty;
    for (property, base_value, is_scale) in [
        (AnimationProperty::PositionX, offset_x_px, false),
        (AnimationProperty::PositionY, offset_y_px, false),
        (AnimationProperty::ScaleX, scale, true),
        (AnimationProperty::ScaleY, scale, true),
    ] {
        let mut found = false;
        for key in composition
            .keyframes
            .iter_mut()
            .filter(|key| key.clip_id == clip_id && key.property == property)
        {
            found = true;
            key.value = if is_scale {
                key.value * base_value
            } else {
                key.value + base_value
            };
        }
        if !found {
            add_quiz_keyframe(composition, clip_id, property, 0, base_value);
        }
    }
}

fn legacy_quiz_flag_country(flag: Option<&str>) -> &'static str {
    match flag.map(str::trim).map(str::to_ascii_lowercase).as_deref() {
        Some("ghana") => "ghana",
        Some("senegal") => "senegal",
        Some("nigeria") => "nigeria",
        _ => "none",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_quiz_flag_migration_preserves_missing_and_unrecognized_flags_as_none() {
        assert_eq!(legacy_quiz_flag_country(None), "none");
        assert_eq!(legacy_quiz_flag_country(Some("none")), "none");
        assert_eq!(legacy_quiz_flag_country(Some("unexpected")), "none");
        assert_eq!(legacy_quiz_flag_country(Some("Sénégal")), "none");
        assert_eq!(legacy_quiz_flag_country(Some("senegal")), "senegal");
    }

    fn portrait_composition() -> Composition {
        let mut composition = Composition::blank("quiz-editor-test", "Quiz test");
        composition.set_aspect_ratio(crate::editing_studio::CompositionAspectRatio::Portrait9x16);
        composition
    }

    #[test]
    fn quiz_drop_supports_portrait_and_landscape_but_rejects_other_ratios() {
        let mut editor = CompositionEditorState::default();
        let mut unsupported = Composition::blank("quiz-editor-test", "Square");
        unsupported.width = 1080;
        unsupported.height = 1080;
        unsupported.aspect_ratio = None;
        editor.active = Some(unsupported);
        assert!(!editor.drop_quiz_template_on_track("quiz-scanner-dynamic", None, 0, 99,));
        assert_eq!(editor.active.as_ref().unwrap().tracks.len(), 1);
        assert_eq!(editor.active.as_ref().unwrap().quiz_clips.len(), 0);
        assert!(editor.error.as_deref().unwrap().contains("9:16 ou 16:9"));

        let mut landscape = Composition::blank("quiz-editor-landscape", "Landscape");
        landscape.set_aspect_ratio(crate::editing_studio::CompositionAspectRatio::Landscape16x9);
        editor.active = Some(landscape);
        editor.error = None;
        assert!(editor.drop_quiz_template_on_track("quiz-scanner-dynamic", None, 0, 9,));
        assert_eq!(editor.active.as_ref().unwrap().quiz_clips.len(), 1);
        assert!(
            editor
                .active
                .as_ref()
                .unwrap()
                .template_instances
                .is_empty()
        );
        assert_eq!(
            editor.active.as_ref().unwrap().quiz_clips[0].duration_us,
            9_000_000
        );
        assert!(editor.active.as_ref().unwrap().validate().is_ok());

        editor.active = Some(portrait_composition());
        editor.error = None;
        assert!(editor.drop_quiz_template_on_track("quiz-scanner-dynamic", None, 0, 99,));
        let composition = editor.active.as_ref().unwrap();
        assert_eq!(composition.quiz_clips.len(), 1);
        assert_eq!(composition.quiz_clips[0].duration_us, 15_000_000);
        assert!(composition.text_clips.is_empty());
        assert_eq!(composition.quiz_clips[0].background_color, "#0b2030");
        assert_eq!(composition.quiz_clips[0].accent_color, "#65e6cf");
        assert_eq!(composition.quiz_clips[0].secondary_color, "#ffd166");
        assert!(composition.validate().is_ok());

        assert!(editor.drop_quiz_template_on_track("quiz-scanner-dynamic", None, 20_000_000, 10));
        let composition = editor.active.as_ref().unwrap();
        assert_eq!(composition.quiz_clips.len(), 2);
        assert_eq!(composition.quiz_clips[1].duration_us, 10_000_000);
        assert!(composition.validate().is_ok());
    }

    #[test]
    fn quiz_scanner_stays_a_single_editable_clip_until_the_user_explodes_it() {
        let mut editor = CompositionEditorState::default();
        editor.active = Some(portrait_composition());
        assert!(editor.drop_quiz_template_on_track("quiz-scanner-dynamic", None, 0, 9));

        let mut clip = editor.active.as_ref().unwrap().quiz_clips[0].clone();
        assert_eq!(clip.draft.template_id, "africa-flags-scanner");
        clip.draft.question = "Quelle est la capitale du Bénin ?".into();
        clip.draft.options = vec!["Porto-Novo".into(), "Lomé".into(), "Cotonou".into()];
        clip.draft.correct_index = 0;
        clip.draft.duration_seconds = 12;
        clip.cta_text = "Commente ta réponse".into();
        assert!(editor.update_quiz_clip(clip.clone(), "quiz-inspector:test"));
        let composition = editor.active.as_ref().unwrap();
        assert_eq!(composition.quiz_clips[0].duration_us, 12_000_000);
        assert_eq!(
            composition.quiz_clips[0].draft.question,
            "Quelle est la capitale du Bénin ?"
        );
        assert_eq!(composition.quiz_clips[0].cta_text, "Commente ta réponse");
        assert!(composition.template_instances.is_empty());
        assert!(composition.text_clips.is_empty());
        assert!(composition.validate().is_ok());

        assert!(editor.unpack_quiz_clip_to_layers(&clip.clip_id));
        let unpacked = editor.active.as_ref().unwrap();
        assert!(unpacked.quiz_clips.is_empty());
        assert!(unpacked.text_clips.len() >= 12);
        assert!(unpacked.validate().is_ok());
    }

    #[test]
    fn legacy_quiz_template_can_be_restored_as_one_clip_and_undone() {
        let mut composition = Composition::blank("quiz-restore", "Ancien gabarit Quiz");
        let mut parameters = serde_json::Map::new();
        for (key, value) in [
            ("subject", serde_json::json!("Géographie")),
            (
                "question",
                serde_json::json!("Quelle ville est la capitale du Sénégal ?"),
            ),
            (
                "options",
                serde_json::json!(["Dakar", "Saint-Louis", "Thiès"]),
            ),
            ("correctIndex", serde_json::json!(0)),
            (
                "explanation",
                serde_json::json!("Dakar est la capitale du Sénégal."),
            ),
            ("durationSeconds", serde_json::json!(11)),
            ("clueFlag", serde_json::json!("senegal")),
            ("backgroundColor", serde_json::json!("#102030")),
            ("accentColor", serde_json::json!("#56e8c2")),
            ("secondaryColor", serde_json::json!("#ffd166")),
            ("ctaText", serde_json::json!("Commente ta réponse")),
        ] {
            parameters.insert(key.into(), value);
        }
        let instance = crate::editing_studio::apply_template(
            &mut composition,
            "quiz-scanner-dynamic",
            2_000_000,
            &parameters,
            None,
        )
        .unwrap();
        let old_layer_count = instance.member_clip_ids.len();
        assert!(old_layer_count > 1);
        assert!(
            composition
                .tracks
                .iter()
                .any(|track| track.name.starts_with("template/"))
        );

        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition);
        assert!(editor.restore_quiz_template_as_single_clip(&instance.instance_id));

        let restored = editor.active.as_ref().unwrap();
        assert_eq!(restored.quiz_clips.len(), 1);
        assert!(restored.text_clips.is_empty());
        assert!(restored.template_instances.is_empty());
        assert!(
            !restored
                .tracks
                .iter()
                .any(|track| track.name.starts_with("template/"))
        );
        let quiz = &restored.quiz_clips[0];
        assert_eq!(quiz.start_us, 2_000_000);
        assert_eq!(quiz.duration_us, 11_000_000);
        assert_eq!(quiz.draft.title, "Géographie");
        assert_eq!(quiz.draft.country_id, "senegal");
        assert_eq!(
            quiz.draft.question,
            "Quelle ville est la capitale du Sénégal ?"
        );
        assert_eq!(quiz.draft.options, vec!["Dakar", "Saint-Louis", "Thiès"]);
        assert_eq!(quiz.draft.correct_index, 0);
        assert_eq!(quiz.background_color, "#102030");
        assert_eq!(quiz.cta_text, "Commente ta réponse");
        assert!(restored.validate().is_ok());

        editor.undo();
        let undone = editor.active.as_ref().unwrap();
        assert!(undone.quiz_clips.is_empty());
        assert_eq!(undone.template_instances.len(), 1);
        assert_eq!(undone.text_clips.len(), old_layer_count);
        assert!(
            undone
                .tracks
                .iter()
                .any(|track| track.name.starts_with("template/"))
        );
        assert!(undone.validate().is_ok());
    }

    #[test]
    fn unpack_replaces_quiz_with_valid_linked_native_layers() {
        let mut composition = portrait_composition();
        let quiz = QuizClip::from_draft(
            "quiz-clip".into(),
            "track-1".into(),
            1_000_000,
            crate::quiz_video::Draft::default(),
        );
        composition.quiz_clips.push(quiz);
        assert!(composition.validate().is_ok());

        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition);
        assert!(editor.unpack_quiz_clip_to_layers("quiz-clip"));

        let unpacked = editor.active.as_ref().unwrap();
        assert!(unpacked.quiz_clips.is_empty());
        assert_eq!(unpacked.tracks.len(), 5);
        assert!(unpacked.text_clips.len() >= 12);
        assert!(unpacked.linked_clip_group("quiz-clip").is_none());
        let selected = editor.selected_clip_id.as_deref().unwrap();
        assert!(unpacked.linked_clip_group(selected).unwrap().len() > 1);
        assert!(unpacked.validate().is_ok());
    }

    #[test]
    fn unpack_landscape_quiz_uses_split_screen_geometry() {
        let mut composition = Composition::blank("quiz-editor-landscape", "Landscape quiz");
        composition.set_aspect_ratio(crate::editing_studio::CompositionAspectRatio::Landscape16x9);
        composition.quiz_clips.push(QuizClip::from_draft(
            "landscape-quiz".into(),
            "track-1".into(),
            0,
            crate::quiz_video::Draft::default(),
        ));

        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition);
        assert!(editor.unpack_quiz_clip_to_layers("landscape-quiz"));

        let unpacked = editor.active.as_ref().unwrap();
        let question = unpacked
            .text_clips
            .iter()
            .find(|clip| clip.clip_id == editor.selected_clip_id.as_deref().unwrap())
            .unwrap();
        assert_eq!(question.x_percent, 74.0);
        assert_eq!(question.y_percent, 24.0);
        assert_eq!(question.font_size_px, 36.0);
        assert_eq!(question.alignment, TextAlignment::Left);

        let clue_frame = unpacked
            .text_clips
            .iter()
            .find(|clip| {
                clip.text.is_empty()
                    && clip.box_style.as_ref().is_some_and(|style| {
                        style.width_percent == Some(40.0) && style.height_percent == Some(60.0)
                    })
            })
            .unwrap();
        assert_eq!(clue_frame.x_percent, 26.0);
        assert_eq!(clue_frame.y_percent, 50.0);

        let option = unpacked
            .text_clips
            .iter()
            .find(|clip| clip.text.starts_with("A  ·"))
            .unwrap();
        assert_eq!(option.x_percent, 74.0);
        assert_eq!(option.y_percent, 38.0);
        assert_eq!(option.alignment, TextAlignment::Left);
        assert_eq!(option.box_style.as_ref().unwrap().width_percent, Some(44.0));
        let option_treatment = unpacked
            .text_audio
            .treatments
            .iter()
            .find(|treatment| treatment.clip_id == option.clip_id)
            .unwrap();
        assert_eq!(option_treatment.max_width_percent, 44.0);
        let explanation = unpacked
            .text_clips
            .iter()
            .find(|clip| {
                clip.x_percent == 74.0
                    && clip.y_percent == 86.0
                    && clip.box_style.as_ref().is_some_and(|style| {
                        style.width_percent == Some(44.0) && style.height_percent == Some(12.0)
                    })
            })
            .unwrap();
        assert!(!explanation.text.is_empty());
        assert!(unpacked.validate().is_ok());
    }
}
