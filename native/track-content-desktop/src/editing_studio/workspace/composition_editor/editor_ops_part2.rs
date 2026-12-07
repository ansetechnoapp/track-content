impl CompositionEditorState {
    pub fn select_composition(&mut self, composition_id: &str) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        let blocked = if self.loading {
            Some("Attends la fin du chargement avant de changer de chronologie.")
        } else if self.file_dialog_rx.is_some() {
            Some("Termine ou annule la sélection du fichier avant de changer de chronologie.")
        } else if self.import_rx.is_some() {
            Some("Attends la fin de l’import avant de changer de chronologie.")
        } else if self.missing_asset_removal_rx.is_some() {
            Some("Attends la fin du retrait du média avant de changer de chronologie.")
        } else if self
            .chronology_save_rx
            .iter()
            .any(|(pending_id, _)| pending_id == composition_id)
        {
            Some("Attends la fin de l’enregistrement de cette chronologie.")
        } else {
            None
        };
        if let Some(reason) = blocked {
            self.error = Some(reason.into());
            return false;
        }
        if self
            .active
            .as_ref()
            .is_some_and(|active| active.composition_id == composition_id)
        {
            return true;
        }
        if let Some(active) = self.active.clone() {
            if let Some(slot) = self
                .compositions
                .iter_mut()
                .find(|item| item.composition_id == active.composition_id)
            {
                *slot = active;
            }
            if self.dirty && !self.saving {
                self.start_save();
            }
        }
        let Some(composition) = self
            .compositions
            .iter()
            .find(|composition| composition.composition_id == composition_id)
            .cloned()
        else {
            self.error = Some("Cette chronologie n’existe plus dans le projet actif.".into());
            return false;
        };
        self.set_active(composition, false);
        true
    }

    pub fn set_active(&mut self, mut composition: Composition, persist: bool) {
        if self.read_only() {
            self.reject_read_only_edit();
            return;
        }
        self.auto_blank_ephemeral = false;
        let share_notice = {
            let selection = self.timeline_tools.share_selection_mut();
            selection.invalidate_for_context_change();
            selection.take_notice()
        };
        composition.normalize_linked_clip_groups();
        let (source_sync_changed, source_sync_notice) =
            match composition.sync_text_audio_from_source_track() {
                Ok(changed) => (changed, None),
                Err(error) => (false, Some(error)),
            };
        self.timeline_tools.cancel_link();
        self.selected_clip_id = None;
        self.selected_track_id = composition
            .tracks
            .first()
            .map(|track| track.track_id.clone());
        self.playhead_us = 0;
        self.work_area = None;
        self.undo.clear();
        self.redo.clear();
        self.undo_edit_deadline = None;
        self.undo_edit_key = None;
        self.pending_missing_asset_removal = None;
        self.cancel_chronology_rename();
        self.video_preview_textures.clear();
        self.video_preview_attempted.clear();
        self.video_preview_errors.clear();
        self.video_preview_rx = None;
        self.asset_path_statuses.clear();
        self.asset_path_fingerprints.clear();
        self.asset_path_scan_rx = None;
        self.asset_path_scan_at = None;
        self.active = Some(composition.clone());
        if let Some(item) = self
            .compositions
            .iter_mut()
            .find(|item| item.composition_id == composition.composition_id)
        {
            *item = composition;
        } else {
            self.compositions.push(composition);
        }
        self.dirty = persist || source_sync_changed;
        self.error = None;
        self.notice = source_sync_notice.or(share_notice);
        self.edit_revision = self.edit_revision.wrapping_add(1);
        if self.dirty {
            self.start_save();
        }
    }

    #[cfg(feature = "gui-diagnostics")]
    pub fn set_diagnostic_composition(&mut self, composition: Composition) -> Result<(), String> {
        composition.validate()?;
        self.project_id = composition.project_id.clone();
        self.compositions.clear();
        self.set_active(composition, false);
        self.loaded_project_id = self.project_id.clone();
        self.selected_clip_id = Some("mixed-text".to_owned());
        self.playhead_us = 9_000_000;
        self.dirty = false;
        self.sync_at = Instant::now() + Duration::from_secs(60);
        Ok(())
    }

    pub fn snapshot_undo(&mut self) {
        self.push_undo_snapshot();
        self.undo_edit_deadline = None;
        self.undo_edit_key = None;
    }

    pub fn snapshot_undo_coalesced(&mut self, edit_key: &str) {
        let now = Instant::now();
        if self.undo_edit_key.as_deref() != Some(edit_key)
            || self
                .undo_edit_deadline
                .is_none_or(|deadline| now >= deadline)
        {
            self.push_undo_snapshot();
        }
        self.undo_edit_deadline = Some(now + Duration::from_millis(450));
        self.undo_edit_key = Some(edit_key.to_owned());
    }

    fn invalidate_asset_previews(&mut self) {
        // A single worker receiver is shared by thumbnails. Clear its caches
        // together so a late result cannot paint the replaced source under its
        // stable asset ID; the visible cards request fresh previews next frame.
        self.video_preview_textures.clear();
        self.video_preview_attempted.clear();
        self.video_preview_errors.clear();
        self.video_preview_rx = None;
        self.waveform_textures.clear();
        self.waveform_attempted.clear();
        self.waveform_rx = None;
        self.peak_profiles.clear();
        self.peak_attempted.clear();
        self.peak_rx = None;
    }

    fn push_undo_snapshot(&mut self) {
        if let Some(active) = &self.active {
            self.undo.push(active.clone());
            if self.undo.len() > MAX_UNDO_STEPS {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
    }

    pub fn undo(&mut self) {
        if self.media_import_pending() {
            self.error =
                Some("Attends la fin de l’opération média en cours avant d’annuler.".into());
            return;
        }
        if self.read_only() {
            self.reject_read_only_edit();
            return;
        }
        self.undo_edit_deadline = None;
        self.undo_edit_key = None;
        let Some(mut previous) = self.undo.pop() else {
            return;
        };
        if let Some(active) = self.active.take() {
            previous.revision = active.revision;
            self.redo.push(active);
        }
        self.active = Some(previous);
        self.clear_stale_selection();
        self.invalidate_asset_previews();
        self.asset_path_statuses.clear();
        self.asset_path_fingerprints.clear();
        self.asset_path_scan_rx = None;
        self.asset_path_scan_at = None;
        self.mark_changed();
    }

    pub fn redo(&mut self) {
        if self.media_import_pending() {
            self.error =
                Some("Attends la fin de l’opération média en cours avant de rétablir.".into());
            return;
        }
        if self.read_only() {
            self.reject_read_only_edit();
            return;
        }
        self.undo_edit_deadline = None;
        self.undo_edit_key = None;
        let Some(mut next) = self.redo.pop() else {
            return;
        };
        if let Some(active) = self.active.take() {
            next.revision = active.revision;
            self.undo.push(active);
        }
        self.active = Some(next);
        self.clear_stale_selection();
        self.invalidate_asset_previews();
        self.asset_path_statuses.clear();
        self.asset_path_fingerprints.clear();
        self.asset_path_scan_rx = None;
        self.asset_path_scan_at = None;
        self.mark_changed();
    }

    fn clear_stale_selection(&mut self) {
        if self.selected_track_id.as_deref().is_some_and(|track_id| {
            self.active
                .as_ref()
                .is_none_or(|composition| composition.track_index(track_id).is_none())
        }) {
            self.selected_track_id = self
                .active
                .as_ref()
                .and_then(|composition| composition.tracks.first())
                .map(|track| track.track_id.clone());
        }
        if self
            .timeline_tools
            .pending_link_source()
            .is_some_and(|clip_id| {
                self.active
                    .as_ref()
                    .is_none_or(|composition| !composition.clip_exists(clip_id))
            })
        {
            self.timeline_tools.cancel_link();
        }
        if let Some(composition) = &self.active {
            self.selected_clip_ids
                .retain(|clip_id| composition.clip_exists(clip_id));
        } else {
            self.selected_clip_ids.clear();
        }
        let Some(selected_id) = self.selected_clip_id.as_deref() else {
            if !self.selected_clip_ids.is_empty() {
                self.selected_clip_id = self.selected_clip_ids.iter().next().cloned();
            }
            return;
        };
        let exists = self.active.as_ref().is_some_and(|composition| {
            composition
                .video_clips
                .iter()
                .any(|clip| clip.clip_id == selected_id)
                || composition
                    .image_clips
                    .iter()
                    .any(|clip| clip.clip_id == selected_id)
                || composition
                    .text_clips
                    .iter()
                    .any(|clip| clip.clip_id == selected_id)
                || composition
                    .audio_clips
                    .iter()
                    .any(|clip| clip.clip_id == selected_id)
        });
        if !exists {
            self.selected_clip_id = self.selected_clip_ids.iter().next().cloned();
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.read_only() && !self.media_import_pending() && !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.read_only() && !self.media_import_pending() && !self.redo.is_empty()
    }

    pub fn edit_revision(&self) -> u64 {
        self.edit_revision
    }

    pub fn bump_edit_revision(&mut self) {
        self.edit_revision = self.edit_revision.wrapping_add(1);
    }

    /// Force le lecteur à transmettre un manifeste temporaire ou restauré,
    /// sans marquer la composition modifiée ni déclencher une sauvegarde.
    #[cfg(test)]
    pub fn invalidate_preview_manifest(&mut self) {
        self.edit_revision = self.edit_revision.wrapping_add(1);
    }

    pub fn timeline_share_selection(&self) -> &super::timeline_tools::TimelineShareSelection {
        self.timeline_tools.share_selection()
    }

    pub fn timeline_share_selection_mut(
        &mut self,
    ) -> &mut super::timeline_tools::TimelineShareSelection {
        self.timeline_tools.share_selection_mut()
    }

    pub fn mark_changed(&mut self) {
        if self.read_only() {
            self.reject_read_only_edit();
            return;
        }
        let Some(active) = self.active.as_mut() else {
            return;
        };
        let active_project_id = active.project_id.clone();
        let source_sync_notice = active.sync_text_audio_from_source_track().err();
        active.updated_at_ms = now_ms();
        let active_snapshot = active.clone();
        let share_notice = {
            let selection = self.timeline_tools.share_selection_mut();
            selection.invalidate_for_edit();
            selection.take_notice()
        };
        if share_notice.is_some() {
            self.notice = share_notice;
        }
        if source_sync_notice.is_some() {
            self.notice = source_sync_notice;
        }
        if let Some(slot) = self
            .compositions
            .iter_mut()
            .find(|composition| composition.composition_id == active_snapshot.composition_id)
        {
            *slot = active_snapshot.clone();
        } else {
            self.compositions.push(active_snapshot.clone());
        }
        for composition in self
            .compositions
            .iter_mut()
            .filter(|composition| composition.project_id == active_project_id)
        {
            for asset in &active_snapshot.assets {
                if !composition
                    .assets
                    .iter()
                    .any(|existing| existing.asset_id == asset.asset_id)
                {
                    composition.assets.push(asset.clone());
                }
            }
        }
        self.dirty = true;
        self.error = None;
        self.edit_revision = self.edit_revision.wrapping_add(1);
        self.start_save();
    }

    pub fn can_add_text_clip(&self) -> bool {
        let Some(composition) = self.active.as_ref() else {
            return false;
        };
        !self.read_only()
            && !self.media_import_pending()
            && (composition.tracks.iter().any(|track| {
                !track.locked
                    && matches!(
                        track_content_role(composition, &track.track_id),
                        TrackContentRole::Text | TrackContentRole::Empty
                    )
            }) || self.can_add_track())
    }

    pub fn add_text_preset_clip(&mut self, preset: TextPresetKind) -> Option<String> {
        if self.read_only() {
            self.reject_read_only_edit();
            return None;
        }
        if self.media_import_pending() {
            self.error = Some("Attends la fin de l’opération média en cours.".into());
            return None;
        }
        let preferred_track_id = self.active_track_id();
        self.add_text_preset_clip_at(preferred_track_id.as_deref(), self.playhead_us, preset)
    }

    pub fn add_text_preset_clip_at(
        &mut self,
        preferred_track_id: Option<&str>,
        requested_start_us: i64,
        preset: TextPresetKind,
    ) -> Option<String> {
        if self.read_only() {
            self.reject_read_only_edit();
            return None;
        }
        if self.media_import_pending() {
            self.error = Some("Attends la fin de l’opération média en cours.".into());
            return None;
        }
        let active = self.active.as_ref()?;
        let requested_start_us = requested_start_us.max(0);
        let duration_us = DEFAULT_TEXT_DURATION_US.min(
            crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US
                .saturating_sub(requested_start_us),
        );
        if duration_us <= 0 {
            self.error = Some("La tête de lecture a atteint la durée maximale du montage.".into());
            return None;
        }
        let mut candidate = active.clone();
        let Some((track_id, start_us)) = resolve_or_create_capcut_track(
            &mut candidate,
            preferred_track_id,
            TrackContentRole::Text,
            requested_start_us,
            duration_us,
        ) else {
            self.error = Some(
                "Aucune piste texte disponible; le nombre maximal de pistes est atteint.".into(),
            );
            return None;
        };
        self.commit_text_preset_clip(
            candidate,
            track_id,
            start_us,
            duration_us,
            requested_start_us,
            preset,
        )
    }

    fn commit_text_preset_clip(
        &mut self,
        mut candidate: Composition,
        track_id: String,
        start_us: i64,
        duration_us: i64,
        requested_start_us: i64,
        preset: TextPresetKind,
    ) -> Option<String> {
        let clip_id = uuid::Uuid::new_v4().to_string();
        let (clip, treatment) = build_preset_clip_and_treatment(
            clip_id.clone(),
            track_id.clone(),
            start_us,
            duration_us,
            preset,
        );
        candidate.text_clips.push(clip);
        if let Some(treatment) = treatment {
            candidate
                .text_audio
                .treatments
                .retain(|existing| existing.clip_id != clip_id);
            candidate.text_audio.treatments.push(treatment);
        }
        if let Err(error) = candidate.validate() {
            self.error = Some(error);
            return None;
        }
        self.snapshot_undo();
        self.active = Some(candidate);
        self.selected_track_id = Some(track_id);
        self.selected_clip_id = Some(clip_id.clone());
        self.mark_changed();
        self.notice = (start_us != requested_start_us)
            .then(|| "Le texte a été placé dans le créneau libre le plus proche.".into());
        Some(clip_id)
    }

    pub fn drop_text_preset_on_track(
        &mut self,
        target_track_id: &str,
        requested_start_us: i64,
        preset: TextPresetKind,
    ) -> Option<String> {
        self.add_text_preset_clip_at(Some(target_track_id), requested_start_us, preset)
    }

    pub fn drop_text_preset_on_new_track(
        &mut self,
        requested_start_us: i64,
        preset: TextPresetKind,
    ) -> Option<String> {
        if self.read_only() {
            self.reject_read_only_edit();
            return None;
        }
        if self.media_import_pending() {
            self.error = Some("Attends la fin de l’opération média en cours.".into());
            return None;
        }
        let Some(mut candidate) = self.active.clone() else {
            return None;
        };
        if candidate.tracks.len() >= crate::editing_studio::composition::MAX_COMPOSITION_TRACKS {
            self.error = Some(crate::editing_studio::track_limit_reached_message());
            return None;
        }
        let Some(track_id) = candidate.add_track() else {
            self.error = Some("Impossible de créer une piste texte.".into());
            return None;
        };
        let Some(index) = candidate.track_index(&track_id) else {
            return None;
        };
        let new_track = candidate.tracks.remove(index);
        candidate.tracks.insert(0, new_track);
        let requested_start_us = requested_start_us.max(0);
        let duration_us = DEFAULT_TEXT_DURATION_US.min(
            crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US
                .saturating_sub(requested_start_us),
        );
        if duration_us <= 0 {
            self.error = Some("La tête de lecture a atteint la durée maximale du montage.".into());
            return None;
        }
        self.commit_text_preset_clip(
            candidate,
            track_id,
            requested_start_us,
            duration_us,
            requested_start_us,
            preset,
        )
    }

    pub fn insert_asset_at_playhead(
        &mut self,
        asset_id: &str,
        audio_kind: Option<AudioClipKind>,
    ) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        if self.media_import_pending() {
            self.error = Some("Attends la fin de l’opération média en cours.".into());
            return false;
        }
        let Some(active) = self.active.as_ref() else {
            return false;
        };
        let Some(asset) = active.asset(asset_id).cloned() else {
            self.error = Some("Cette source n’existe plus dans le chutier du projet.".into());
            return false;
        };
        let intent = match asset.kind {
            CompositionAssetKind::Image => ImportIntent::Image,
            CompositionAssetKind::Video => ImportIntent::Video,
            CompositionAssetKind::Audio => {
                ImportIntent::Audio(audio_kind.unwrap_or(AudioClipKind::Music))
            }
        };
        let preferred_track_id = self
            .active_track_id()
            .unwrap_or_else(|| DEFAULT_TRACK_ID.to_owned());
        let insertion = build_imported_asset_composition(
            active,
            &asset,
            intent,
            &preferred_track_id,
            self.playhead_us,
        );
        match insertion {
            Ok((candidate, clip_id, start_us, shifted)) => {
                let inserted_track_id = candidate
                    .clip_timing_on_track(&clip_id)
                    .map(|(_, _, track_id)| track_id.to_owned());
                self.snapshot_undo();
                self.active = Some(candidate);
                self.selected_track_id = inserted_track_id;
                self.selected_clip_id = Some(clip_id);
                self.mark_changed();
                self.notice = Some(if shifted {
                    format!(
                        "Le média a été placé dans un intervalle libre à {:.3} s.",
                        start_us as f64 / 1_000_000.0
                    )
                } else {
                    "Média ajouté au montage à la tête de lecture.".into()
                });
                true
            }
            Err(error) => {
                self.error = Some(error);
                false
            }
        }
    }

    pub fn can_split_selected(&self) -> bool {
        if self.read_only() {
            return false;
        }
        let Some(composition) = self.active.as_ref() else {
            return false;
        };
        let targets: Vec<&str> = if self.selected_clip_ids.is_empty() {
            let Some(clip_id) = self.selected_clip_id.as_deref() else {
                return false;
            };
            vec![clip_id]
        } else {
            self.selected_clip_ids.iter().map(String::as_str).collect()
        };
        !targets.is_empty()
            && targets.iter().all(|clip_id| {
                !composition
                    .quiz_clips
                    .iter()
                    .any(|clip| clip.clip_id == *clip_id)
                    && !composition
                        .image_sequencers
                        .iter()
                        .any(|instance| instance.instance_id == *clip_id)
                    && composition.clip_timing_on_track(clip_id).is_some_and(
                        |(start, duration, track_id)| {
                            !composition.track_is_locked(track_id)
                                && self.playhead_us > start
                                && self.playhead_us < start.saturating_add(duration)
                        },
                    )
            })
    }

    pub fn can_delete_selected(&self) -> bool {
        if self.read_only() {
            return false;
        }
        let Some(composition) = self.active.as_ref() else {
            return false;
        };
        let targets: Vec<&str> = if self.selected_clip_ids.is_empty() {
            let Some(clip_id) = self.selected_clip_id.as_deref() else {
                return false;
            };
            vec![clip_id]
        } else {
            self.selected_clip_ids.iter().map(String::as_str).collect()
        };
        !targets.is_empty()
            && targets
                .iter()
                .all(|clip_id| composition.clip_timing_on_track(clip_id).is_some())
    }

    pub fn can_delete_selected_side(&self) -> bool {
        !self.read_only() && self.selected_clip_ids.len() <= 1 && self.can_split_selected()
    }

    pub fn delete_left_of_playhead(&mut self) -> bool {
        self.delete_selected_side(true)
    }

    pub fn delete_right_of_playhead(&mut self) -> bool {
        self.delete_selected_side(false)
    }

    fn delete_selected_side(&mut self, delete_left: bool) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        if !self.can_delete_selected_side() {
            return false;
        }
        let Some(clip_id) = self.selected_clip_id.clone() else {
            return false;
        };
        let Some((clip_start_us, _, track_id)) = self
            .active
            .as_ref()
            .and_then(|composition| composition.clip_timing_on_track(&clip_id))
        else {
            return false;
        };
        let track_id = track_id.to_owned();
        let playhead_us = self.playhead_us;
        let Some(mut updated) = self.active.clone() else {
            return false;
        };
        let retained_clip_id = match updated.apply_timeline_edit(&TimelineEdit::Split {
            clip_id: clip_id.clone(),
            at_us: playhead_us,
        }) {
            Ok(Some(suffix_id)) => suffix_id,
            Ok(None) => {
                self.error = Some("La coupe n’a créé aucun segment à conserver.".into());
                return false;
            }
            Err(error) => {
                self.error = Some(error);
                return false;
            }
        };
        let deleted_clip_id = if delete_left {
            clip_id.clone()
        } else {
            retained_clip_id.clone()
        };
        let main_track_id = updated.tracks.first().map(|track| track.track_id.clone());
        let sequence_ripple = updated.sequences.iter().any(|sequence| {
            sequence
                .clip_ids
                .iter()
                .any(|member| member == &deleted_clip_id)
        });
        let track_magnet_ripple = !sequence_ripple
            && self.timeline_tools.main_track_magnet_enabled()
            && main_track_id.as_deref() == Some(track_id.as_str());
        let delete_result = if track_magnet_ripple {
            updated.apply_timeline_edit(&TimelineEdit::DeleteWithTrackRipple {
                clip_id: deleted_clip_id,
                track_id: track_id.clone(),
            })
        } else {
            updated.apply_timeline_edit(&TimelineEdit::Delete {
                clip_id: deleted_clip_id,
                ripple: false,
            })
        };
        if let Err(error) = delete_result {
            self.error = Some(error);
            return false;
        }

        self.snapshot_undo();
        self.active = Some(updated);
        self.select_clip(Some(if delete_left {
            retained_clip_id
        } else {
            clip_id
        }));
        self.set_playhead_us(if delete_left {
            clip_start_us
        } else {
            playhead_us
        });
        self.clear_stale_selection();
        self.mark_changed();
        self.notice = Some(if track_magnet_ripple {
            if delete_left {
                "La partie gauche a été supprimée; la piste principale est raccordée au curseur."
                    .into()
            } else {
                "La partie droite a été supprimée; la piste principale est raccordée au curseur."
                    .into()
            }
        } else if sequence_ripple {
            if delete_left {
                "La partie gauche a été supprimée; la séquence narrative est raccordée au curseur."
                    .into()
            } else {
                "La partie droite a été supprimée; la séquence narrative est raccordée au curseur."
                    .into()
            }
        } else if delete_left {
            "La partie gauche a été supprimée; les autres clips gardent leur position.".into()
        } else {
            "La partie droite a été supprimée; les autres clips gardent leur position.".into()
        });
        true
    }

    pub fn can_add_timeline_marker(&self) -> bool {
        !self.read_only() && self.active.is_some()
    }

    pub fn add_timeline_marker(&mut self) -> bool {
        if !self.can_add_timeline_marker() {
            if self.read_only() {
                self.reject_read_only_edit();
            }
            return false;
        }
        let label_index = self
            .active
            .as_ref()
            .map_or(1, |composition| composition.timeline_markers.len() + 1);
        self.apply_edit(TimelineEdit::AddMarker {
            marker_id: uuid::Uuid::new_v4().to_string(),
            time_us: self.playhead_us,
            label: format!("Marqueur {label_index}"),
        })
    }

    pub fn apply_edit(&mut self, edit: TimelineEdit) -> bool {
        self.apply_edits(&[edit])
    }

    /// Moves one graphic layer inside the canvas as one undoable edit.
    pub fn update_graphic_clip_position(&mut self, clip_id: &str, x_percent: f32, y_percent: f32) {
        let _ = self.apply_edit(TimelineEdit::UpdateGraphicClip {
            clip_id: clip_id.to_owned(),
            label: None,
            color_hex: None,
            x_percent: Some(x_percent),
            y_percent: Some(y_percent),
            box_style: None,
        });
    }

    /// Adds the reviewed three-track speech classification as one undoable
    /// composition change. The selected source clip remains untouched.
    pub fn apply_speech_classification(
        &mut self,
        source_clip_id: &str,
        intervals: &[ReviewedSpeechInterval],
    ) -> Result<SpeechClassificationTracks, String> {
        if self.read_only() {
            return Err(
                "Le montage est en lecture seule; le classement ne peut pas être appliqué.".into(),
            );
        }
        if self.media_import_pending() {
            return Err("Attends la fin de l’enregistrement ou de l’import en cours avant de créer les pistes.".into());
        }
        if self.selected_clip_id.as_deref() != Some(source_clip_id) {
            return Err(
                "La vidéo sélectionnée a changé. Relance l’analyse sur le clip courant.".into(),
            );
        }
        let mut updated = self
            .active
            .clone()
            .ok_or("Aucun montage actif ne peut recevoir les pistes classées.")?;
        let result = updated.create_speech_classification_tracks(source_clip_id, intervals)?;

        self.snapshot_undo();
        self.active = Some(updated);
        self.clear_stale_selection();
        self.set_playhead_us(self.playhead_us);
        self.mark_changed();
        self.notice = Some(
            "Les trois pistes classées ont été créées et masquées pour préserver l’image actuelle. L’audio source reste inchangé.".into(),
        );
        Ok(result)
    }

    /// Commits the A/B timeline transformation as one undoable composition edit.
    #[allow(dead_code)]
    pub fn assemble_video_ab(&mut self, clip_a_id: &str, clip_b_id: &str) -> bool {
        self.assemble_video_ab_with_options(
            clip_a_id,
            clip_b_id,
            crate::editing_studio::VideoAbOptions::default(),
        )
    }

    /// Commits the A/B timeline transformation with user options as one undoable composition edit.
    pub fn assemble_video_ab_with_options(
        &mut self,
        clip_a_id: &str,
        clip_b_id: &str,
        options: crate::editing_studio::VideoAbOptions,
    ) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        let Some(mut updated) = self.active.clone() else {
            return false;
        };
        let result = match updated.assemble_video_ab_with_options(clip_a_id, clip_b_id, options) {
            Ok(result) => result,
            Err(error) => {
                self.error = Some(error);
                return false;
            }
        };

        self.snapshot_undo();
        self.active = Some(updated);
        self.selected_clip_id = Some(result.first_clip_id);
        self.clear_stale_selection();
        self.set_playhead_us(result.start_us);
        self.mark_changed();
        self.notice = Some(
            "Alternance A/B créée dans la séquence active. Annuler restaure l’ordre précédent."
                .into(),
        );
        true
    }

    pub fn apply_edits(&mut self, edits: &[TimelineEdit]) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        let Some(mut updated) = self.active.clone() else {
            return false;
        };
        let mut selected = self.selected_clip_id.clone();
        for edit in edits {
            match updated.apply_timeline_edit(edit) {
                Ok(id)
                    if !matches!(
                        edit,
                        TimelineEdit::AddTrack { .. }
                            | TimelineEdit::RenameTrack { .. }
                            | TimelineEdit::MoveTrack { .. }
                            | TimelineEdit::DeleteTrack { .. }
                            | TimelineEdit::SetTrackState { .. }
                            | TimelineEdit::SetAspectRatio { .. }
                            | TimelineEdit::SetRenderEngine { .. }
                            | TimelineEdit::SetFitMode { .. }
                            | TimelineEdit::SetFramingMode { .. }
                            | TimelineEdit::SetClipVariation { .. }
                            | TimelineEdit::SetClipsEnabled { .. }
                            | TimelineEdit::AddMarker { .. }
                            | TimelineEdit::DeleteMarker { .. }
                            | TimelineEdit::LinkClipGroup { .. }
                            | TimelineEdit::UnlinkClipGroup { .. }
                    ) =>
                {
                    selected = id
                }
                Ok(_) => {}
                Err(error) => {
                    self.error = Some(error);
                    return false;
                }
            }
        }
        self.snapshot_undo();
        self.active = Some(updated);
        self.selected_clip_id = selected;
        self.clear_stale_selection();
        self.set_playhead_us(self.playhead_us);
        self.mark_changed();
        true
    }

    /// Commits the prepared B-roll assets and clips as one undoable composition
    /// change. All validation happens on a clone before the current state moves.
    pub fn apply_broll_assembly(
        &mut self,
        prepared: PreparedBrollAssembly,
        scaling_mode: VideoScalingMode,
    ) -> Result<BrollAssemblyReceipt, String> {
        let reject = |error: String, copied_paths: &[PathBuf]| {
            for path in copied_paths {
                let _ = std::fs::remove_file(path);
            }
            error
        };
        if self.read_only() {
            self.reject_read_only_edit();
            return Err(reject(
                self.error
                    .clone()
                    .unwrap_or_else(|| "Le montage est temporairement en lecture seule.".into()),
                &prepared.copied_paths,
            ));
        }
        if self.loading || self.saving || self.media_import_pending() {
            let error = "Attends la fin du chargement, de l’enregistrement ou de l’import avant d’appliquer le B-roll.";
            self.error = Some(error.into());
            return Err(reject(error.into(), &prepared.copied_paths));
        }
        if self.edit_revision != prepared.edit_revision {
            return Err(reject(
                "Le montage a changé pendant la préparation; aucun clip n’a été inséré.".into(),
                &prepared.copied_paths,
            ));
        }
        let Some(mut candidate) = self.active.clone() else {
            return Err(reject(
                "Aucune composition active ne peut recevoir les B-rolls.".into(),
                &prepared.copied_paths,
            ));
        };
        if candidate.project_id != prepared.project_id
            || candidate.composition_id != prepared.composition_id
        {
            return Err(reject(
                "Le projet ou la composition a changé pendant la préparation B-roll.".into(),
                &prepared.copied_paths,
            ));
        }
        let Some(track) = candidate
            .tracks
            .iter()
            .find(|track| track.track_id == prepared.plan.target_track_id)
        else {
            return Err(reject(
                "La piste cible n’existe plus dans la composition.".into(),
                &prepared.copied_paths,
            ));
        };
        if track.locked {
            return Err(reject(
                "La piste cible a été verrouillée pendant la préparation.".into(),
                &prepared.copied_paths,
            ));
        }
        for asset in prepared.assets {
            if let Some(existing) = candidate.asset(&asset.asset_id) {
                if existing != &asset {
                    return Err(reject(
                        "Un identifiant média B-roll existe déjà avec un contenu différent.".into(),
                        &prepared.copied_paths,
                    ));
                }
            } else {
                candidate.assets.push(asset);
            }
        }
        let first_clip_id = prepared.plan.clips.first().map(|clip| clip.clip_id.clone());
        for planned in &prepared.plan.clips {
            candidate.video_clips.push(VideoClip {
                clip_id: planned.clip_id.clone(),
                asset_id: planned.asset_id.clone(),
                track_id: planned.track_id.clone(),
                start_us: planned.start_us,
                source_in_us: planned.source_in_us,
                duration_us: planned.duration_us,
            });
            candidate
                .source_audio_muted_clip_ids
                .insert(planned.clip_id.clone());
            let fit_result = match scaling_mode {
                VideoScalingMode::CenterCrop => {
                    candidate.set_media_fit_mode(&planned.clip_id, MediaFitMode::Cover)
                }
                VideoScalingMode::FitBlurBackdrop => candidate
                    .set_media_fit_mode(&planned.clip_id, MediaFitMode::Contain)
                    .and_then(|()| {
                        candidate.set_canvas_background_mode(
                            &planned.clip_id,
                            CanvasBackgroundMode::Blur,
                        )
                    }),
            };
            if let Err(error) = fit_result {
                return Err(reject(error, &prepared.copied_paths));
            }
        }
        let target_track_clips = candidate
            .video_clips
            .iter()
            .filter(|clip| clip.track_id == prepared.plan.target_track_id)
            .cloned()
            .collect::<Vec<_>>();
        if let Err(error) =
            super::super::timeline_edit::validate_video_sequence(&target_track_clips)
        {
            return Err(reject(
                format!("La piste cible ne peut pas recevoir ces B-rolls : {error}"),
                &prepared.copied_paths,
            ));
        }
        if let Err(error) = candidate.validate() {
            return Err(reject(
                format!("La transaction B-roll invalide a été annulée : {error}"),
                &prepared.copied_paths,
            ));
        }
        self.snapshot_undo();
        self.active = Some(candidate);
        self.selected_clip_id = first_clip_id;
        self.selected_track_id = Some(prepared.plan.target_track_id.clone());
        self.set_playhead_us(prepared.plan.start_us);
        self.mark_changed();
        self.notice = Some(format!(
            "{} clip(s) B-roll inséré(s) · annulation disponible avec Ctrl+Z.",
            prepared.plan.clips.len()
        ));
        Ok(BrollAssemblyReceipt {
            status: "applied",
            project_id: prepared.plan.project_id,
            composition_id: prepared.plan.composition_id,
            target_track_id: prepared.plan.target_track_id,
            start_us: prepared.plan.start_us,
            end_us: prepared.plan.coverage_end_us,
            requested_duration_us: prepared.plan.requested_duration_us,
            coverage_us: prepared.plan.coverage_us,
            inserted_clip_count: prepared.plan.clips.len(),
            clips: prepared.plan.clips,
            warnings: prepared.plan.warnings,
            undo_available: self.can_undo(),
        })
    }

    fn apply_sequence_change(
        &mut self,
        change: impl FnOnce(&mut Composition) -> Result<(), String>,
        success_notice: &'static str,
    ) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        let Some(mut updated) = self.active.clone() else {
            return false;
        };
        if let Err(error) = change(&mut updated) {
            self.error = Some(error);
            return false;
        }
        if let Err(error) = updated.validate() {
            self.error = Some(error);
            return false;
        }
        self.snapshot_undo();
        self.active = Some(updated);
        self.clear_stale_selection();
        self.mark_changed();
        self.notice = Some(success_notice.into());
        true
    }

    pub fn create_sequence_from_selected_clip(&mut self) -> bool {
        let Some(clip_id) = self.selected_clip_id.clone() else {
            self.error = Some("Sélectionne un clip pour créer la séquence narrative.".into());
            return false;
        };
        let sequence_id = format!("sequence-{}", uuid::Uuid::new_v4());
        self.apply_sequence_change(
            move |composition| {
                composition.create_sequence(&sequence_id, "Séquence narrative")?;
                composition.add_clip_to_sequence(&sequence_id, &clip_id)
            },
            "Ordre narratif créé; la Timeline est synchronisée.",
        )
    }

    pub fn add_selected_clip_to_sequence(&mut self, sequence_id: &str) -> bool {
        let Some(clip_id) = self.selected_clip_id.clone() else {
            self.error = Some("Sélectionne un clip à ajouter à la séquence.".into());
            return false;
        };
        let sequence_id = sequence_id.to_owned();
        self.apply_sequence_change(
            move |composition| composition.add_clip_to_sequence(&sequence_id, &clip_id),
            "Clip ajouté à l’ordre narratif; la Timeline est synchronisée.",
        )
    }

    pub fn reorder_sequence_clip(
        &mut self,
        sequence_id: &str,
        clip_id: &str,
        index: usize,
    ) -> bool {
        let sequence_id = sequence_id.to_owned();
        let clip_id = clip_id.to_owned();
        self.apply_sequence_change(
            move |composition| composition.reorder_sequence_clip(&sequence_id, &clip_id, index),
            "Ordre narratif modifié; la Timeline est synchronisée.",
        )
    }

    pub fn move_sequence_clip(
        &mut self,
        sequence_id: &str,
        clip_id: &str,
        index: usize,
        track_id: &str,
    ) -> bool {
        let sequence_id = sequence_id.to_owned();
        let clip_id = clip_id.to_owned();
        let track_id = track_id.to_owned();
        self.apply_sequence_change(
            move |composition| {
                composition.move_sequence_clip(&sequence_id, &clip_id, index, &track_id)
            },
            "Clip narratif déplacé; l’ordre et les liens sont synchronisés.",
        )
    }

    pub fn move_sequence_clip_to(
        &mut self,
        sequence_id: &str,
        clip_id: &str,
        index: usize,
        track_id: &str,
        target_start_us: i64,
    ) -> bool {
        let sequence_id = sequence_id.to_owned();
        let clip_id = clip_id.to_owned();
        let track_id = track_id.to_owned();
        self.apply_sequence_change(
            move |composition| {
                composition.move_sequence_clip_to(
                    &sequence_id,
                    &clip_id,
                    index,
                    &track_id,
                    target_start_us,
                )
            },
            "Séquence déplacée; l’ordre, les liens et la piste sont synchronisés.",
        )
    }

    pub fn move_sequence_clip_to_new_track(
        &mut self,
        sequence_id: &str,
        clip_id: &str,
        index: usize,
        target_start_us: Option<i64>,
    ) -> bool {
        let sequence_id = sequence_id.to_owned();
        let clip_id = clip_id.to_owned();
        let mut created_track_id = None;
        let moved = self.apply_sequence_change(
            |composition| {
                let track_id = composition
                    .add_track()
                    .ok_or_else(crate::editing_studio::track_limit_reached_message)?;
                if let Some(target_start_us) = target_start_us {
                    composition.move_sequence_clip_to(
                        &sequence_id,
                        &clip_id,
                        index,
                        &track_id,
                        target_start_us,
                    )?;
                } else {
                    composition.move_sequence_clip(&sequence_id, &clip_id, index, &track_id)?;
                }
                created_track_id = Some(track_id);
                Ok(())
            },
            "Clip narratif déplacé vers une nouvelle piste; l’ordre et les liens sont synchronisés.",
        );
        if moved {
            self.selected_track_id = created_track_id;
        }
        moved
    }

    pub fn resolve_sequence_drag_start(
        &self,
        sequence_id: &str,
        clip_id: &str,
        requested_start_us: i64,
        snap_enabled: bool,
        snap_tolerance_us: i64,
        playhead_us: i64,
    ) -> Option<i64> {
        let composition = self.active.as_ref()?;
        let sequence = composition
            .sequences
            .iter()
            .find(|sequence| sequence.sequence_id == sequence_id)?;
        if !sequence.clip_ids.iter().any(|member| member == clip_id) {
            return None;
        }
        let original = timeline_clip_data(composition, clip_id)?;
        let (original_start_us, _) = timeline_clip_bounds(&original);
        let mut moved_clip_ids = sequence.clip_ids.iter().cloned().collect::<HashSet<_>>();
        for member_id in &sequence.clip_ids {
            if let Some(group) = composition.linked_clip_group(member_id) {
                moved_clip_ids.extend(group.iter().cloned());
            }
        }
        let drag = TimelineDrag {
            clip_id: clip_id.to_owned(),
            mode: TimelineDragMode::Move,
            original,
            linked_originals: Vec::new(),
            last_requested_delta_us: 0,
        };
        let requested_delta_us = quantize_delta_to_frame(
            requested_start_us.saturating_sub(original_start_us),
            composition.fps_num,
            composition.fps_den,
        );
        let resolved_delta_us = if snap_enabled {
            snap_timeline_drag_delta(
                composition,
                &drag,
                requested_delta_us,
                playhead_us,
                snap_tolerance_us,
                &moved_clip_ids,
            )
        } else {
            requested_delta_us
        };
        Some(original_start_us.saturating_add(resolved_delta_us).max(0))
    }

    pub fn trim_sequence_clip_by_delta(
        &mut self,
        clip_id: &str,
        mode: TimelineDragMode,
        requested_delta_us: i64,
    ) -> bool {
        let Some(composition) = self.active.as_ref() else {
            return false;
        };
        let fps_num = composition.fps_num;
        let fps_den = composition.fps_den;
        let clip_bounds = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == clip_id)
            .map(|clip| {
                (
                    clip.start_us,
                    clip.source_in_us,
                    clip.duration_us,
                    composition
                        .asset(&clip.asset_id)
                        .map(|asset| asset.duration_us),
                )
            })
            .or_else(|| {
                composition
                    .image_clips
                    .iter()
                    .find(|clip| clip.clip_id == clip_id)
                    .map(|clip| (clip.start_us, 0, clip.duration_us, None))
            })
            .or_else(|| {
                composition
                    .text_clips
                    .iter()
                    .find(|clip| clip.clip_id == clip_id)
                    .map(|clip| (clip.start_us, 0, clip.duration_us, None))
            })
            .or_else(|| {
                composition
                    .audio_clips
                    .iter()
                    .find(|clip| clip.clip_id == clip_id)
                    .map(|clip| {
                        (
                            clip.start_us,
                            clip.source_in_us,
                            clip.duration_us,
                            composition
                                .asset(&clip.asset_id)
                                .map(|asset| asset.duration_us),
                        )
                    })
            });
        let Some((start_us, source_in_us, duration_us, source_duration_us)) = clip_bounds else {
            self.error = Some("Le clip sélectionné n’existe plus.".into());
            return false;
        };
        if !matches!(
            mode,
            TimelineDragMode::TrimStart | TimelineDragMode::TrimEnd
        ) {
            return false;
        }
        let delta_us = quantize_delta_to_frame(requested_delta_us, fps_num, fps_den);
        let minimum_duration_us = frame_duration_us(fps_num, fps_den).min(duration_us.max(1));
        let (next_source_in_us, next_duration_us) = match mode {
            TimelineDragMode::Move => unreachable!(),
            TimelineDragMode::TrimStart => {
                let minimum_delta =
                    source_duration_us.map_or(-start_us, |_| -start_us.min(source_in_us));
                let actual_delta = delta_us.clamp(
                    minimum_delta,
                    duration_us.saturating_sub(minimum_duration_us),
                );
                (
                    if source_duration_us.is_some() {
                        source_in_us.saturating_add(actual_delta)
                    } else {
                        0
                    },
                    duration_us.saturating_sub(actual_delta),
                )
            }
            TimelineDragMode::TrimEnd => {
                let mut maximum_duration_us =
                    crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US
                        .saturating_sub(start_us);
                if let Some(source_duration_us) = source_duration_us {
                    maximum_duration_us =
                        maximum_duration_us.min(source_duration_us.saturating_sub(source_in_us));
                }
                if maximum_duration_us < minimum_duration_us {
                    self.error = Some("Le clip ne peut pas être rogné davantage.".into());
                    return false;
                }
                (
                    source_in_us,
                    duration_us
                        .saturating_add(delta_us)
                        .clamp(minimum_duration_us, maximum_duration_us),
                )
            }
        };
        self.apply_edit(TimelineEdit::Trim {
            clip_id: clip_id.to_owned(),
            source_in_us: next_source_in_us,
            duration_us: next_duration_us,
        })
    }

    pub fn split_selected(&mut self) -> bool {
        let targets: Vec<String> = if !self.selected_clip_ids.is_empty() {
            self.selected_clip_ids.iter().cloned().collect()
        } else if let Some(clip_id) = &self.selected_clip_id {
            vec![clip_id.clone()]
        } else {
            return false;
        };
        if self.active.as_ref().is_some_and(|composition| {
            targets.iter().any(|clip_id| {
                composition
                    .quiz_clips
                    .iter()
                    .any(|clip| clip.clip_id == *clip_id)
            })
        }) {
            self.error = Some(
                "Un clip Quiz est atomique; éclate-le en calques natifs avant de le couper.".into(),
            );
            return false;
        }
        if !self.can_split_selected() {
            return false;
        }
        let edits: Vec<TimelineEdit> = targets
            .into_iter()
            .map(|clip_id| TimelineEdit::Split {
                clip_id,
                at_us: self.playhead_us,
            })
            .collect();
        self.apply_edits(&edits)
    }

    pub fn remove_selected(&mut self) -> bool {
        self.remove_selected_with_ripple(false)
    }

    pub fn remove_selected_with_ripple(&mut self, ripple: bool) -> bool {
        let targets: Vec<String> = if !self.selected_clip_ids.is_empty() {
            self.selected_clip_ids.iter().cloned().collect()
        } else if let Some(clip_id) = &self.selected_clip_id {
            vec![clip_id.clone()]
        } else {
            return false;
        };
        let clears_temporary_solo = self
            .temporary_soloed_voiceover_clip_id
            .as_deref()
            .is_some_and(|soloed_id| targets.iter().any(|target| target == soloed_id));
        let main_track_id = self
            .active
            .as_ref()
            .and_then(|composition| composition.tracks.first())
            .map(|track| track.track_id.clone());
        let main_track_magnet_enabled = self.timeline_tools.main_track_magnet_enabled();
        let image_sequencers_present = self
            .active
            .as_ref()
            .is_some_and(|composition| !composition.image_sequencers.is_empty());
        let magnet_ripple_deferred =
            !ripple && main_track_magnet_enabled && image_sequencers_present;
        let edits: Vec<TimelineEdit> = targets
            .into_iter()
            .map(|clip_id| {
                let selected_is_main_track = main_track_magnet_enabled
                    && main_track_id.as_deref().is_some_and(|main_track_id| {
                        self.active.as_ref().is_some_and(|composition| {
                            composition
                                .clip_timing_on_track(&clip_id)
                                .is_some_and(|(_, _, clip_track_id)| clip_track_id == main_track_id)
                        })
                    });
                if !ripple && selected_is_main_track && !image_sequencers_present {
                    if let Some(track_id) = main_track_id.clone() {
                        TimelineEdit::DeleteWithTrackRipple { clip_id, track_id }
                    } else {
                        TimelineEdit::Delete { clip_id, ripple }
                    }
                } else {
                    TimelineEdit::Delete { clip_id, ripple }
                }
            })
            .collect();
        let success = self.apply_edits(&edits);
        if success {
            if clears_temporary_solo {
                self.temporary_soloed_voiceover_clip_id = None;
            }
            self.selected_clip_ids.clear();
            self.selected_clip_id = None;
            if magnet_ripple_deferred {
                self.notice = Some(
                    "La suppression a été appliquée sans ripple : le ripple multi-piste reste bloqué tant qu’un séquenceur d’images est présent.".into(),
                );
            }
        }
        success
    }

    pub fn select_clip(&mut self, clip_id: Option<String>) {
        self.selected_clip_id = clip_id.clone();
        self.selected_clip_ids.clear();
        if let Some(id) = clip_id {
            self.selected_clip_ids.insert(id);
        }
    }

    pub fn toggle_media_asset_selection(&mut self, asset_id: &str, additive: bool) {
        if !additive {
            self.selected_media_asset_ids.clear();
        }
        if additive && self.selected_media_asset_ids.contains(asset_id) {
            self.selected_media_asset_ids.remove(asset_id);
        } else {
            self.selected_media_asset_ids.insert(asset_id.to_owned());
        }
    }

    /// Replaces one sequencer slot with an image from the composition media panel.
    pub fn assign_image_sequencer_slot_asset(
        &mut self,
        instance_id: &str,
        slot_id: &str,
        asset_id: &str,
    ) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        if self.media_import_pending() {
            self.error = Some("Attends la fin de l’import avant de remplacer cette image.".into());
            return false;
        }
        let Some(mut updated) = self.active.clone() else {
            self.error = Some("Aucun montage actif ne peut recevoir cette image.".into());
            return false;
        };
        let Some(instance) = updated
            .image_sequencers
            .iter()
            .find(|instance| instance.instance_id == instance_id)
        else {
            self.error = Some("Le séquenceur ciblé n’existe plus.".into());
            return false;
        };
        if updated.track_is_locked(&instance.track_id) {
            self.error = Some("La piste du séquenceur est verrouillée.".into());
            return false;
        }
        let track_id = instance.track_id.clone();
        let Some(asset) = updated.asset(asset_id) else {
            self.error = Some("L’image déposée n’appartient plus à ce montage.".into());
            return false;
        };
        if asset.kind != CompositionAssetKind::Image {
            self.error = Some("Un slot de séquenceur accepte uniquement une image.".into());
            return false;
        }
        let asset_name = asset.name.clone();
        let Some(slot_index) = instance
            .slots
            .iter()
            .position(|slot| slot.slot_id == slot_id)
        else {
            self.error = Some("Le slot ciblé n’existe plus dans ce séquenceur.".into());
            return false;
        };
        if instance.slots[slot_index].asset_id.as_deref() == Some(asset_id) {
            return false;
        }
        if let Err(error) = updated.update_sequencer_slot(instance_id, slot_index, |slot| {
            slot.asset_id = Some(asset_id.to_owned());
            slot.custom_label = asset_name;
        }) {
            self.error = Some(error);
            return false;
        }

        self.snapshot_undo();
        self.active = Some(updated);
        self.selected_track_id = Some(track_id);
        self.select_clip(Some(instance_id.to_owned()));
        self.mark_changed();
        self.error = None;
        self.notice = Some("L’image du slot a été remplacée depuis le panneau Médias.".into());
        true
    }

    /// Creates one undoable image-sequencer container from the selected image assets.
    /// An empty selection creates one unassigned slot that can be filled in the inspector.
    pub fn create_image_sequencer(&mut self, asset_ids: &[String]) -> bool {
        self.create_image_sequencer_with_config(
            asset_ids,
            crate::editing_studio::image_sequencer::SequencerLayout::default(),
            crate::editing_studio::image_sequencer::DEFAULT_SEQUENCER_CADENCE_US,
        )
    }

    /// Creates one image-sequencer container with its initial layout and cadence in one undo step.
    pub fn create_image_sequencer_with_config(
        &mut self,
        asset_ids: &[String],
        layout: crate::editing_studio::image_sequencer::SequencerLayout,
        cadence_us: i64,
    ) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        if self.media_import_pending() {
            self.error = Some("Attends la fin de l’import avant de créer un séquenceur.".into());
            return false;
        }
        let Some(mut updated) = self.active.clone() else {
            self.error = Some("Aucun montage actif ne peut recevoir ce séquenceur.".into());
            return false;
        };
        let track_id = self
            .active_track_id()
            .unwrap_or_else(|| "track-v1".to_owned());
        if updated.track_index(&track_id).is_none() {
            self.error = Some("La piste cible du séquenceur n’existe plus.".into());
            return false;
        }
        if updated.track_is_locked(&track_id) {
            self.error = Some("La piste cible du séquenceur est verrouillée.".into());
            return false;
        }

        let mut ordered_asset_ids = Vec::new();
        let mut seen_asset_ids = HashSet::new();
        for asset_id in asset_ids {
            if !seen_asset_ids.insert(asset_id.as_str()) {
                continue;
            }
            let Some(asset) = updated.asset(asset_id) else {
                self.error = Some("Une image sélectionnée n’appartient plus à ce montage.".into());
                return false;
            };
            if asset.kind != CompositionAssetKind::Image {
                self.error = Some("Un séquenceur d’images accepte uniquement des images.".into());
                return false;
            }
            ordered_asset_ids.push(asset_id.clone());
        }

        let instance_id = format!("sequencer-{}", uuid::Uuid::new_v4().simple());
        let cadence_us = cadence_us.clamp(
            crate::editing_studio::image_sequencer::MIN_SEQUENCER_CADENCE_US,
            crate::editing_studio::image_sequencer::MAX_SEQUENCER_CADENCE_US,
        );
        let slot_count = ordered_asset_ids.len().max(1);
        let duration_us = cadence_us.saturating_mul(slot_count as i64);
        let start_us = self.playhead_us.clamp(
            0,
            crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US
                .saturating_sub(duration_us),
        );
        let slots = ordered_asset_ids
            .iter()
            .enumerate()
            .map(|(index, asset_id)| {
                let mut slot = crate::editing_studio::image_sequencer::SequencerSlot::new(
                    format!("{instance_id}-slot-{}", index + 1),
                    index,
                    Some(asset_id.clone()),
                    cadence_us,
                );
                slot.custom_label = updated
                    .asset(asset_id)
                    .map_or_else(String::new, |asset| asset.name.clone());
                slot
            })
            .chain((ordered_asset_ids.is_empty()).then(|| {
                crate::editing_studio::image_sequencer::SequencerSlot::new(
                    format!("{instance_id}-slot-1"),
                    0,
                    None,
                    duration_us,
                )
            }))
            .collect::<Vec<_>>();
        let instance = crate::editing_studio::image_sequencer::ImageSequencerInstance::new(
            &instance_id,
            &track_id,
            start_us,
            duration_us,
            slots,
        );
        let mut instance = instance;
        instance.layout = layout;
        instance.cadence_us = cadence_us;
        if let Err(error) = updated.add_image_sequencer(instance) {
            self.error = Some(error);
            return false;
        }

        self.snapshot_undo();
        self.active = Some(updated);
        self.selected_media_asset_ids.clear();
        self.selected_track_id = Some(track_id);
        self.select_clip(Some(instance_id));
        self.mark_changed();
        self.error = None;
        self.notice = Some("Séquenceur d’images créé sur la piste active.".into());
        true
    }

    pub fn is_clip_selected(&self, clip_id: &str) -> bool {
        self.selected_clip_ids.contains(clip_id)
            || self.selected_clip_id.as_deref() == Some(clip_id)
    }

    pub fn toggle_clip_selection(&mut self, clip_id: &str) {
        if self.selected_clip_ids.contains(clip_id) {
            self.selected_clip_ids.remove(clip_id);
            if self.selected_clip_id.as_deref() == Some(clip_id) {
                self.selected_clip_id = self.selected_clip_ids.iter().next().cloned();
            }
        } else {
            self.selected_clip_ids.insert(clip_id.to_owned());
            self.selected_clip_id = Some(clip_id.to_owned());
        }
    }

    #[allow(dead_code)]
    pub fn set_selected_clips(&mut self, ids: HashSet<String>) {
        self.selected_clip_ids = ids;
        if let Some(ref current) = self.selected_clip_id {
            if !self.selected_clip_ids.contains(current) {
                self.selected_clip_id = self.selected_clip_ids.iter().next().cloned();
            }
        } else {
            self.selected_clip_id = self.selected_clip_ids.iter().next().cloned();
        }
    }

    pub fn clear_clip_selection(&mut self) {
        self.selected_clip_id = None;
        self.selected_clip_ids.clear();
    }

    pub fn selected_clip_track_is_locked(&self) -> bool {
        let (Some(composition), Some(clip_id)) =
            (self.active.as_ref(), self.selected_clip_id.as_deref())
        else {
            return false;
        };
        timeline_clip_data(composition, clip_id)
            .is_some_and(|clip| composition.track_is_locked(timeline_clip_track_id(&clip)))
    }

    pub fn select_timeline_clip(&mut self, clip_id: &str) {
        let Some(source_id) = self.timeline_tools.pending_link_source().map(str::to_owned) else {
            self.select_clip(Some(clip_id.to_owned()));
            return;
        };
        if self.read_only() {
            self.timeline_tools.cancel_link();
            self.reject_read_only_edit();
            return;
        }
        self.timeline_tools.cancel_link();
        if !self.selected_clip_ids.contains(clip_id) {
            self.selected_clip_ids.clear();
            self.selected_clip_ids.insert(clip_id.to_owned());
        }
        self.selected_clip_id = Some(clip_id.to_owned());
        if source_id == clip_id {
            self.notice = Some("Liaison annulée : choisis un autre clip cible.".into());
            return;
        }
        if !self
            .active
            .as_ref()
            .is_some_and(|active| active.clip_exists(&source_id) && active.clip_exists(clip_id))
        {
            self.error = Some("Un des clips à lier n’existe plus dans ce montage.".into());
            return;
        }
        if let Some(active) = self.active.as_ref() {
            let source_locked = active
                .clip_timing_on_track(&source_id)
                .is_some_and(|(_, _, track_id)| active.track_is_locked(track_id));
            let target_locked = active
                .clip_timing_on_track(clip_id)
                .is_some_and(|(_, _, track_id)| active.track_is_locked(track_id));
            if source_locked || target_locked {
                self.error = Some("Une piste du groupe est verrouillée.".into());
                return;
            }
            if let Err(error) = active.can_link_clips(&source_id, clip_id) {
                self.error = Some(error);
                return;
            }
        }
        let Some(mut updated) = self.active.clone() else {
            self.error = Some("Aucun montage n’est actif.".into());
            return;
        };
        if let Err(error) = updated.link_clips(&source_id, clip_id) {
            self.error = Some(error);
            return;
        }
        if let Err(error) = updated.validate() {
            self.error = Some(error);
            return;
        }
        self.snapshot_undo();
        self.active = Some(updated);
        self.mark_changed();
        self.notice = Some("Clips liés : ils se déplaceront ensemble.".into());
    }

    pub fn toggle_snap(&mut self) -> bool {
        self.timeline_tools.toggle_snap()
    }

    pub fn set_snap_enabled(&mut self, enabled: bool) -> bool {
        self.timeline_tools.set_snap_enabled(enabled)
    }

    pub fn main_track_magnet_enabled(&self) -> bool {
        self.timeline_tools.main_track_magnet_enabled()
    }

    pub fn set_main_track_magnet_enabled(&mut self, enabled: bool) -> bool {
        self.timeline_tools.set_main_track_magnet_enabled(enabled)
    }

    pub fn selected_clip_is_on_main_track(&self) -> bool {
        let (Some(composition), Some(clip_id)) =
            (self.active.as_ref(), self.selected_clip_id.as_deref())
        else {
            return false;
        };
        let Some(main_track_id) = composition
            .tracks
            .first()
            .map(|track| track.track_id.as_str())
        else {
            return false;
        };
        composition
            .clip_timing_on_track(clip_id)
            .is_some_and(|(_, _, track_id)| track_id == main_track_id)
    }

    pub fn toggle_main_track_magnet(&mut self) -> bool {
        self.timeline_tools.toggle_main_track_magnet()
    }

    pub fn snap_enabled(&self) -> bool {
        self.timeline_tools.snap_enabled()
    }

    pub fn cancel_pending_link(&mut self) {
        let was_pending = self.timeline_tools.pending_link_source().is_some();
        self.timeline_tools.cancel_link();
        if was_pending {
            self.notice = Some("Liaison de clips en attente annulée.".into());
        }
    }

    pub fn link_pending(&self) -> bool {
        self.timeline_tools.pending_link_source().is_some()
    }

    pub fn pending_link_source(&self) -> Option<&str> {
        self.timeline_tools.pending_link_source()
    }

    pub fn can_toggle_link_selected(&self) -> bool {
        if self.link_pending() {
            return true;
        }
        !self.read_only()
            && !self.selected_clip_track_is_locked()
            && self
                .selected_clip_id
                .as_deref()
                .zip(self.active.as_ref())
                .is_some_and(|(clip_id, composition)| composition.clip_exists(clip_id))
    }

    pub fn selected_clip_is_linked(&self) -> bool {
        self.selected_clip_id.as_deref().is_some_and(|clip_id| {
            self.active
                .as_ref()
                .and_then(|composition| composition.linked_clip_group(clip_id))
                .is_some()
        })
    }

    pub fn toggle_link_selected(&mut self) {
        if self.timeline_tools.pending_link_source().is_some() {
            self.timeline_tools.cancel_link();
            self.notice = Some("Liaison annulée.".into());
            return;
        }
        if self.read_only() {
            self.reject_read_only_edit();
            return;
        }
        if self.selected_clip_track_is_locked() {
            self.error = Some("La piste du clip sélectionné est verrouillée.".into());
            return;
        }
        let Some(clip_id) = self.selected_clip_id.clone() else {
            self.error = Some("Sélectionne un clip avant de le lier.".into());
            return;
        };
        let is_linked = self.selected_clip_is_linked();
        if is_linked {
            self.snapshot_undo();
            if let Some(active) = &mut self.active {
                active.unlink_clip(&clip_id);
            }
            self.mark_changed();
            self.notice = Some("Clip détaché du groupe.".into());
        } else if self
            .active
            .as_ref()
            .is_some_and(|composition| composition.clip_exists(&clip_id))
        {
            self.timeline_tools.set_pending_link_source(Some(clip_id));
            self.notice = Some("Choisis le second clip à lier.".into());
        } else {
            self.error = Some("Le clip sélectionné n’existe plus dans ce montage.".into());
        }
    }

    pub fn recording_active(&self) -> bool {
        self.timeline_tools.recording_active()
    }

    pub fn recording_is_capturing(&self) -> bool {
        self.timeline_tools.recording_is_capturing()
    }

    pub fn can_toggle_voiceover_recording(&self) -> bool {
        if self.timeline_tools.recording_active() {
            return true;
        }
        if self.read_only() || self.loading || self.saving || self.media_import_pending() {
            return false;
        }
        self.active.as_ref().is_some_and(|composition| {
            let track_id = self
                .active_track_id()
                .unwrap_or_else(|| DEFAULT_TRACK_ID.to_owned());
            !composition.track_is_locked(&track_id)
        })
    }

    pub fn toggle_voiceover_recording(
        &mut self,
        ffmpeg: Result<PathBuf, String>,
        ctx: &egui::Context,
    ) {
        if self.timeline_tools.recording_active() {
            if let Err(error) = self.timeline_tools.stop_recording() {
                self.error = Some(error);
            } else {
                self.notice = Some("Finalisation de la voix off…".into());
            }
            return;
        }
        if self.read_only() {
            self.reject_read_only_edit();
            return;
        }
        if self.loading || self.saving || self.media_import_pending() {
            self.error = Some(
                "Attends la fin du chargement, de l’enregistrement ou de l’import en cours avant de démarrer une voix off."
                    .into(),
            );
            return;
        }
        let Some(composition) = &self.active else {
            self.error = Some("Ouvre un montage avant d’enregistrer une voix off.".into());
            return;
        };
        let track_id = self
            .active_track_id()
            .unwrap_or_else(|| DEFAULT_TRACK_ID.to_owned());
        if composition.track_is_locked(&track_id) {
            self.error = Some("La piste sélectionnée est verrouillée.".into());
            return;
        }
        let ffmpeg = match ffmpeg {
            Ok(ffmpeg) => ffmpeg,
            Err(error) => {
                self.error = Some(error);
                return;
            }
        };
        match self.timeline_tools.start_recording(
            ffmpeg,
            self.project_id.clone(),
            composition.composition_id.clone(),
            track_id,
            self.playhead_us,
            ctx,
        ) {
            Ok(()) => {
                self.error = None;
                self.notice = Some("Recherche d’un micro…".into());
            }
            Err(error) => self.error = Some(error),
        }
    }

    pub fn select_track(&mut self, track_id: &str) {
        if self
            .active
            .as_ref()
            .is_some_and(|composition| composition.track_index(track_id).is_some())
        {
            self.selected_track_id = Some(track_id.to_owned());
        }
    }

    pub fn begin_track_rename(&mut self, track_id: &str) -> bool {
        let Some(track) = self.active.as_ref().and_then(|composition| {
            composition
                .tracks
                .iter()
                .find(|track| track.track_id == track_id)
        }) else {
            return false;
        };
        self.track_rename_target = Some(track.track_id.clone());
        self.track_rename_draft = track.name.clone();
        true
    }

    pub fn finish_track_rename(&mut self) -> bool {
        let Some(track_id) = self.track_rename_target.clone() else {
            return false;
        };
        if !self.apply_edit(TimelineEdit::RenameTrack {
            track_id,
            name: self.track_rename_draft.trim().to_owned(),
        }) {
            return false;
        }
        self.cancel_track_rename();
        true
    }

    pub fn cancel_track_rename(&mut self) {
        self.track_rename_target = None;
        self.track_rename_draft.clear();
    }

    pub fn can_add_track(&self) -> bool {
        !self.read_only()
            && self.active.as_ref().is_some_and(|composition| {
                composition.tracks.len()
                    < crate::editing_studio::composition::MAX_COMPOSITION_TRACKS
            })
    }

    pub fn insert_track_relative(
        &mut self,
        reference_track_id: &str,
        above: bool,
    ) -> Option<String> {
        if self.read_only() {
            self.reject_read_only_edit();
            return None;
        }
        if !self.can_add_track() {
            return None;
        }
        let mut candidate = self.active.clone()?;
        let reference_index = candidate.track_index(reference_track_id)?;
        let track_id = candidate.add_track()?;
        let appended_index = candidate.track_index(&track_id)?;
        let new_track = candidate.tracks.remove(appended_index);
        let insertion_index = reference_index + usize::from(!above);
        candidate
            .tracks
            .insert(insertion_index.min(candidate.tracks.len()), new_track);
        if let Err(error) = candidate.validate() {
            self.error = Some(error);
            return None;
        }
        self.snapshot_undo();
        self.active = Some(candidate);
        self.selected_track_id = Some(track_id.clone());
        self.mark_changed();
        Some(track_id)
    }

    pub(crate) fn active_track_id(&self) -> Option<String> {
        let composition = self.active.as_ref()?;
        if let Some(track_id) = self.selected_track_id.as_deref()
            && composition.track_index(track_id).is_some()
        {
            return Some(track_id.to_owned());
        }
        composition
            .tracks
            .first()
            .map(|track| track.track_id.clone())
    }

    pub fn timeline_drag_active(&self) -> bool {
        self.timeline_drag.is_some()
    }

    pub fn timeline_drag_rejected(&self) -> bool {
        self.timeline_drag_rejected
    }

    pub fn timeline_drag_can_create_track(&self) -> bool {
        self.timeline_drag
            .as_ref()
            .is_some_and(|drag| matches!(drag.mode, TimelineDragMode::Move))
    }

    pub fn timeline_drag_requested_delta_us(&self) -> Option<i64> {
        self.timeline_drag
            .as_ref()
            .map(|drag| drag.last_requested_delta_us)
    }

    pub fn timeline_drag_clip_id(&self) -> Option<&str> {
        let drag = self.timeline_drag.as_ref()?;
        matches!(drag.mode, TimelineDragMode::Move).then_some(drag.clip_id.as_str())
    }

    pub fn preview_asset_drop(
        &self,
        asset_id: &str,
        target_track_id: Option<&str>,
        requested_start_us: i64,
    ) -> Option<(i64, i64)> {
        let composition = self.active.as_ref()?;
        let asset = composition.asset(asset_id)?;
        if self.asset_path_unavailable(asset_id, &asset.path).is_some() {
            return None;
        }
        if let Some(track_id) = target_track_id
            && (composition.track_index(track_id).is_none() || composition.track_is_locked(track_id))
            {
                return None;
            }
        let duration_us = if asset.kind == CompositionAssetKind::Image {
            DEFAULT_IMAGE_DURATION_US
        } else {
            asset.duration_us
        };
        if duration_us <= 0 {
            return None;
        }
        let (fps_num, fps_den) = asset_drop_frame_rate(composition, asset);
        let start_us = snap_to_frame(requested_start_us.max(0), fps_num, fps_den).min(
            crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US
                .saturating_sub(duration_us),
        );
        let start_us = if let Some(track_id) = target_track_id {
            if asset.kind == CompositionAssetKind::Video {
                video_insert_start_for_track(composition, track_id, start_us, duration_us)?
            } else {
                nearest_track_insert_start(composition, track_id, start_us, duration_us, false)?
            }
        } else {
            start_us
        };
        Some((
            start_us,
            duration_us.min(
                crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US
                    .saturating_sub(start_us),
            ),
        ))
    }

    pub fn drop_asset_on_track(
        &mut self,
        asset_id: &str,
        track_id: &str,
        requested_start_us: i64,
    ) -> bool {
        self.drop_asset(asset_id, Some(track_id), requested_start_us)
    }

    pub fn drop_asset_on_new_track(&mut self, asset_id: &str, requested_start_us: i64) -> bool {
        self.drop_asset(asset_id, None, requested_start_us)
    }

    fn drop_asset(
        &mut self,
        asset_id: &str,
        target_track_id: Option<&str>,
        requested_start_us: i64,
    ) -> bool {
        let Some(composition) = self.active.as_ref() else {
            return false;
        };
        let Some(asset) = composition.asset(asset_id).cloned() else {
            return false;
        };
        if let Some((_, reason)) = self.asset_path_unavailable(asset_id, &asset.path) {
            self.error = Some(format!(
                "Cette source est indisponible; répare-la avant de créer un clip. {reason}"
            ));
            return false;
        }
        let creates_track = target_track_id.is_none();
        if let Some(track_id) = target_track_id
            && composition.track_index(track_id).is_none()
        {
            return false;
        }
        if target_track_id.is_some_and(|track_id| composition.track_is_locked(track_id)) {
            self.error = Some("La piste de destination est verrouillée.".into());
            return false;
        }
        if creates_track
            && composition.tracks.len()
                >= crate::editing_studio::composition::MAX_COMPOSITION_TRACKS
        {
            self.error = Some(crate::editing_studio::track_limit_reached_message());
            return false;
        }
        let (fps_num, fps_den) = asset_drop_frame_rate(composition, &asset);
        let snapped_start_us = snap_to_frame(requested_start_us.max(0), fps_num, fps_den);
        let Some((start_us, clip_duration_us)) =
            self.preview_asset_drop(asset_id, target_track_id, requested_start_us)
        else {
            self.error = Some(
                "Aucun intervalle libre sur cette piste ne peut accueillir ce média dans les six heures autorisées.".into(),
            );
            return false;
        };
        let shifted_to_free_slot = target_track_id.is_some() && start_us != snapped_start_us;
        if clip_duration_us <= 0 {
            return false;
        }

        let clip_id = uuid::Uuid::new_v4().to_string();
        let mut candidate = composition.clone();
        let track_id = if let Some(track_id) = target_track_id {
            track_id.to_owned()
        } else if let Some(track_id) = candidate.add_track() {
            track_id
        } else {
            self.error = Some(crate::editing_studio::track_limit_reached_message());
            return false;
        };
        match asset.kind {
            CompositionAssetKind::Image => {
                if candidate.should_adopt_first_visual_media_canvas() {
                    (candidate.width, candidate.height) =
                        crate::editing_studio::composition_canvas_size(asset.width, asset.height);
                }
                candidate.image_clips.push(ImageClip {
                    clip_id: clip_id.clone(),
                    asset_id: asset.asset_id.clone(),
                    track_id: track_id.clone(),
                    start_us,
                    duration_us: clip_duration_us,
                    design_frame_id: None,
                    scene_id: None,
                    auto_timing: false,
                });
            }
            CompositionAssetKind::Video => {
                if candidate.should_adopt_first_visual_media_canvas() {
                    (candidate.width, candidate.height) =
                        crate::editing_studio::composition_canvas_size(asset.width, asset.height);
                    (candidate.fps_num, candidate.fps_den) =
                        crate::editing_studio::composition_frame_rate(asset.fps_num, asset.fps_den);
                }
                candidate.video_clips.push(VideoClip {
                    clip_id: clip_id.clone(),
                    asset_id: asset.asset_id.clone(),
                    track_id: track_id.clone(),
                    start_us,
                    source_in_us: 0,
                    duration_us: clip_duration_us,
                });
            }
            CompositionAssetKind::Audio => candidate.audio_clips.push(AudioClip {
                clip_id: clip_id.clone(),
                asset_id: asset.asset_id.clone(),
                track_id: track_id.clone(),
                kind: AudioClipKind::Voiceover,
                start_us,
                source_in_us: 0,
                duration_us: clip_duration_us,
                gain: 1.0,
                fade_in_us: 0,
                fade_out_us: 0,
                narration_text: String::new(),
                voiceover_generation: None,
            }),
        }
        if let Err(error) = candidate.validate() {
            self.error = Some(error);
            return false;
        }
        self.snapshot_undo();
        self.active = Some(candidate);
        self.selected_track_id = Some(track_id);
        self.selected_clip_id = Some(clip_id);
        self.mark_changed();
        self.notice = Some(if shifted_to_free_slot {
            "Le média a été placé dans le créneau libre le plus proche sur cette piste.".into()
        } else if creates_track {
            "Piste créée et média ajouté à la position du dépôt.".into()
        } else {
            "Clip ajouté à la piste".into()
        });
        true
    }

    pub fn set_playhead_us(&mut self, playhead_us: i64) {
        let duration_us = self.active.as_ref().map_or(0, Composition::duration_us);
        self.playhead_us = playhead_us.clamp(0, duration_us.max(0));
    }

    /// Changes a linked design frame's duration and ripples later V1 frames by
    /// the same amount so the composition remains the timeline authority.
    #[allow(dead_code)]
    pub fn trim_design_clip_with_ripple(
        &mut self,
        clip_id: &str,
        requested_duration_us: i64,
    ) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        let Some(mut updated) = self.active.clone() else {
            return false;
        };
        if let Err(error) = updated.trim_design_clip_ripple(clip_id, requested_duration_us) {
            self.error = Some(error);
            return false;
        }
        if self.active.as_ref() == Some(&updated) {
            return false;
        }

        self.snapshot_undo();
        self.active = Some(updated);
        self.mark_changed();
        true
    }

    /// Trims the left edge of a linked frame while keeping its end fixed. When
    /// V1 is contiguous, the preceding frame absorbs the opposite duration
    /// change so the cut remains gapless.
    #[allow(dead_code)]
    pub fn trim_design_clip_start_with_roll(
        &mut self,
        clip_id: &str,
        requested_start_us: i64,
    ) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        let Some(mut updated) = self.active.clone() else {
            return false;
        };
        if let Err(error) = updated.trim_design_clip_roll_start(clip_id, requested_start_us) {
            self.error = Some(error);
            return false;
        }
        if self.active.as_ref() == Some(&updated) {
            return false;
        }

        self.snapshot_undo();
        self.active = Some(updated);
        self.mark_changed();
        true
    }

    pub fn begin_timeline_drag(&mut self, clip_id: &str, mode: TimelineDragMode) {
        self.timeline_drag_rejected = false;
        if self.read_only() {
            self.reject_read_only_edit();
            return;
        }
        let Some(active) = &self.active else { return };
        let original = timeline_clip_data(active, clip_id);
        let Some(original) = original else { return };
        if active
            .sequences
            .iter()
            .any(|sequence| sequence.clip_ids.iter().any(|member| member == clip_id))
        {
            self.error = Some(
                "Un clip narratif se réordonne par sa séquence; utilise l’éditeur Montage ou glisse-le horizontalement dans Timeline.".into(),
            );
            return;
        }
        if active.track_is_locked(timeline_clip_track_id(&original)) {
            self.error = Some("La piste du clip sélectionné est verrouillée.".into());
            return;
        }
        let linked_originals = if matches!(mode, TimelineDragMode::Move) {
            let mut linked_ids: HashSet<String> = HashSet::new();
            if let Some(group) = active.linked_clip_group(clip_id) {
                linked_ids.extend(group.iter().cloned());
            }
            if self.selected_clip_ids.contains(clip_id) {
                linked_ids.extend(self.selected_clip_ids.iter().cloned());
            }
            linked_ids.remove(clip_id);
            linked_ids
                .iter()
                .filter_map(|member| timeline_clip_data(active, member))
                .collect()
        } else {
            Vec::new()
        };
        if linked_originals.iter().any(|linked| {
            active.sequences.iter().any(|sequence| {
                sequence
                    .clip_ids
                    .iter()
                    .any(|member| member == timeline_clip_id(linked))
            })
        }) {
            self.error = Some(
                "Un clip lié appartient à une séquence narrative; son déplacement doit rester synchronisé.".into(),
            );
            return;
        }
        if linked_originals
            .iter()
            .any(|linked| active.track_is_locked(timeline_clip_track_id(linked)))
        {
            self.error = Some("Un clip lié se trouve sur une piste verrouillée.".into());
            return;
        }
        let history = TimelineDragHistory {
            dirty_before: self.dirty,
            edit_revision_before: self.edit_revision,
            selected_clip_before: self.selected_clip_id.clone(),
            selected_track_before: self.selected_track_id.clone(),
            error_before: self.error.clone(),
            redo_before: std::mem::take(&mut self.redo),
        };
        self.snapshot_undo();
        self.timeline_drag_history = Some(history);
        if !self.selected_clip_ids.contains(clip_id) {
            self.selected_clip_ids.clear();
            self.selected_clip_ids.insert(clip_id.to_owned());
        }
        self.selected_clip_id = Some(clip_id.to_owned());
        self.timeline_drag = Some(TimelineDrag {
            clip_id: clip_id.to_owned(),
            mode,
            original,
            linked_originals,
            last_requested_delta_us: 0,
        });
    }

    #[cfg(test)]
    pub fn update_timeline_drag(&mut self, delta_us: i64, target_track_id: Option<&str>) {
        self.update_timeline_drag_with_snap(delta_us, target_track_id, false, 0, self.playhead_us);
    }

    pub fn update_timeline_drag_with_snap(
        &mut self,
        delta_us: i64,
        target_track_id: Option<&str>,
        snap_enabled: bool,
        snap_tolerance_us: i64,
        playhead_us: i64,
    ) {
        if let Some(drag) = self.timeline_drag.as_mut() {
            drag.last_requested_delta_us = delta_us;
            self.timeline_drag_rejected = false;
        }
        let delta_us = self.active.as_ref().map_or(delta_us, |c| {
            let frames = (delta_us as f64 * c.fps_num as f64
                / (1_000_000.0 * c.fps_den.max(1) as f64))
                .round();
            (frames * 1_000_000.0 * c.fps_den.max(1) as f64 / c.fps_num.max(1) as f64).round()
                as i64
        });
        let minimum_duration_us = self.active.as_ref().map_or(1, |composition| {
            frame_duration_us(composition.fps_num, composition.fps_den)
        });
        let Some(drag) = self.timeline_drag.as_ref().map(|drag| TimelineDrag {
            clip_id: drag.clip_id.clone(),
            mode: drag.mode,
            original: drag.original.clone(),
            linked_originals: drag.linked_originals.clone(),
            last_requested_delta_us: drag.last_requested_delta_us,
        }) else {
            return;
        };
        let Some(active) = &mut self.active else {
            return;
        };
        let target_track_id = target_track_id.filter(|track_id| {
            active.track_index(track_id).is_some() && !active.track_is_locked(track_id)
        });
        let delta_us = if snap_enabled {
            snap_timeline_drag_delta(
                active,
                &drag,
                delta_us,
                playhead_us,
                snap_tolerance_us,
                &HashSet::new(),
            )
        } else {
            delta_us
        };

        if timeline_drag_range_overlaps_sequence(
            active,
            &drag,
            delta_us,
            target_track_id,
            minimum_duration_us,
        ) {
            self.timeline_drag_rejected = true;
            self.notice = Some(
                "Ce déplacement chevaucherait une séquence narrative; place l’overlay dans un autre intervalle ou sur un autre calque.".into(),
            );
            return;
        }

        let mut move_applied = true;
        if matches!(drag.mode, TimelineDragMode::Move) && !drag.linked_originals.is_empty() {
            move_applied = move_linked_group(active, &drag, delta_us, target_track_id);
        } else {
            match &drag.original {
                TimelineClipData::Video(original) => {
                    let collision_track_id = if matches!(drag.mode, TimelineDragMode::Move) {
                        target_track_id.unwrap_or(&original.track_id)
                    } else {
                        &original.track_id
                    };
                    let other_clips = active
                        .video_clips
                        .iter()
                        .filter(|clip| {
                            clip.clip_id != drag.clip_id && clip.track_id == collision_track_id
                        })
                        .cloned()
                        .collect::<Vec<_>>();
                    let source_duration_us = active
                        .asset(&original.asset_id)
                        .map(|asset| asset.duration_us);
                    if let Some(clip) = active
                        .video_clips
                        .iter_mut()
                        .find(|clip| clip.clip_id == drag.clip_id)
                    {
                        move_applied = apply_video_timeline_change(
                            clip,
                            original,
                            &other_clips,
                            drag.mode,
                            delta_us,
                            source_duration_us,
                            minimum_duration_us,
                        );
                    }
                }
                TimelineClipData::Image(original) => {
                    if let Some(clip) = active
                        .image_clips
                        .iter_mut()
                        .find(|clip| clip.clip_id == drag.clip_id)
                    {
                        apply_timeline_change(
                            clip,
                            original.start_us,
                            0,
                            original.duration_us,
                            drag.mode,
                            delta_us,
                            None,
                            minimum_duration_us,
                        );
                    }
                }
                TimelineClipData::Text(original) => {
                    let other_clips = active
                        .text_clips
                        .iter()
                        .filter(|clip| {
                            clip.clip_id != drag.clip_id && clip.track_id == original.track_id
                        })
                        .cloned()
                        .collect::<Vec<_>>();
                    if let Some(clip) = active
                        .text_clips
                        .iter_mut()
                        .find(|clip| clip.clip_id == drag.clip_id)
                    {
                        apply_text_timeline_change(
                            clip,
                            original,
                            &other_clips,
                            drag.mode,
                            delta_us,
                            minimum_duration_us,
                        );
                    }
                }
                TimelineClipData::Quiz(original) => {
                    if let Some(clip) = active
                        .quiz_clips
                        .iter_mut()
                        .find(|clip| clip.clip_id == drag.clip_id)
                    {
                        apply_timeline_change(
                            clip,
                            original.start_us,
                            0,
                            original.duration_us,
                            drag.mode,
                            delta_us,
                            None,
                            minimum_duration_us,
                        );
                    }
                }
                TimelineClipData::Graphic(original) => {
                    if let Some(clip) = active
                        .graphic_clips
                        .iter_mut()
                        .find(|clip| clip.clip_id == drag.clip_id)
                    {
                        apply_timeline_change(
                            clip,
                            original.start_us,
                            0,
                            original.duration_us,
                            drag.mode,
                            delta_us,
                            None,
                            minimum_duration_us,
                        );
                    }
                }
                TimelineClipData::Audio(original) => {
                    let source_duration_us = active
                        .asset(&original.asset_id)
                        .map(|asset| asset.duration_us);
                    if let Some(clip) = active
                        .audio_clips
                        .iter_mut()
                        .find(|clip| clip.clip_id == drag.clip_id)
                    {
                        apply_timeline_change(
                            clip,
                            original.start_us,
                            original.source_in_us,
                            original.duration_us,
                            drag.mode,
                            delta_us,
                            source_duration_us,
                            minimum_duration_us,
                        );
                        clip.fade_in_us = clip.fade_in_us.min(clip.duration_us);
                        clip.fade_out_us = clip.fade_out_us.min(clip.duration_us);
                    }
                }
                TimelineClipData::Sequencer(original) => {
                    let (start_us, duration_us) = image_sequencer_drag_bounds(
                        original.start_us,
                        original.duration_us,
                        drag.mode,
                        delta_us,
                        minimum_duration_us,
                    );
                    let mut candidate = active.clone();
                    let edit = if matches!(drag.mode, TimelineDragMode::Move) {
                        TimelineEdit::Move {
                            clip_id: original.instance_id.clone(),
                            start_us,
                        }
                    } else {
                        TimelineEdit::SetBounds {
                            clip_id: original.instance_id.clone(),
                            start_us,
                            source_in_us: 0,
                            duration_us,
                        }
                    };
                    let result = candidate.apply_timeline_edit(&edit).and_then(|_| {
                        if matches!(drag.mode, TimelineDragMode::Move)
                            && let Some(track_id) = target_track_id
                            && track_id != original.track_id
                        {
                            candidate.apply_timeline_edit(&TimelineEdit::SetClipTrack {
                                clip_id: original.instance_id.clone(),
                                track_id: track_id.to_owned(),
                            })?;
                        }
                        Ok(())
                    });
                    match result {
                        Ok(()) => *active = candidate,
                        Err(error) => {
                            move_applied = false;
                            self.error = Some(error);
                        }
                    }
                }
            }
        }
        self.timeline_drag_rejected = !move_applied;
        if matches!(drag.mode, TimelineDragMode::Move)
            && move_applied
            && let Some(target_track_id) = target_track_id
            && active.track_index(target_track_id).is_some()
        {
            self.selected_track_id = Some(target_track_id.to_owned());
            if let Some(clip) = active
                .video_clips
                .iter_mut()
                .find(|clip| clip.clip_id == drag.clip_id)
            {
                clip.track_id = target_track_id.to_owned();
            } else if let Some(clip) = active
                .image_clips
                .iter_mut()
                .find(|clip| clip.clip_id == drag.clip_id)
            {
                clip.track_id = target_track_id.to_owned();
            } else if let Some(clip) = active
                .text_clips
                .iter_mut()
                .find(|clip| clip.clip_id == drag.clip_id)
            {
                clip.track_id = target_track_id.to_owned();
            } else if let Some(clip) = active
                .graphic_clips
                .iter_mut()
                .find(|clip| clip.clip_id == drag.clip_id)
            {
                clip.track_id = target_track_id.to_owned();
            } else if let Some(clip) = active
                .quiz_clips
                .iter_mut()
                .find(|clip| clip.clip_id == drag.clip_id)
            {
                clip.track_id = target_track_id.to_owned();
            } else if let Some(clip) = active
                .audio_clips
                .iter_mut()
                .find(|clip| clip.clip_id == drag.clip_id)
            {
                clip.track_id = target_track_id.to_owned();
            } else if let Some(clip) = active
                .image_sequencers
                .iter_mut()
                .find(|clip| clip.instance_id == drag.clip_id)
            {
                clip.track_id = target_track_id.to_owned();
            }
        }
        let changed_clip_ids = std::iter::once(&drag.original)
            .chain(drag.linked_originals.iter())
            .filter_map(|original| {
                let clip_id = timeline_clip_id(original);
                timeline_clip_data(active, clip_id)
                    .as_ref()
                    .is_some_and(|current| current != original)
                    .then(|| clip_id.to_owned())
            })
            .collect::<HashSet<_>>();
        if !changed_clip_ids.is_empty() {
            super::super::timeline_edit::mark_text_audio_passages_for_timeline_changes(
                active,
                &changed_clip_ids,
            );
            let share_notice = {
                let selection = self.timeline_tools.share_selection_mut();
                selection.invalidate_for_edit();
                selection.take_notice()
            };
            if share_notice.is_some() {
                self.notice = share_notice;
            }
            active.updated_at_ms = now_ms();
            self.dirty = true;
            self.error = None;
            self.edit_revision = self.edit_revision.wrapping_add(1);
        }
    }

    pub fn finish_timeline_drag(&mut self) {
        self.timeline_drag_rejected = false;
        let Some(drag) = self.timeline_drag.take() else {
            return;
        };
        if matches!(drag.mode, TimelineDragMode::Move)
            && let Some(active) = self.active.as_mut()
        {
            let moved_text_ids = std::iter::once(&drag.original)
                .chain(drag.linked_originals.iter())
                .filter_map(|original| match original {
                    TimelineClipData::Text(clip) => Some(clip.clip_id.clone()),
                    _ => None,
                })
                .collect::<Vec<_>>();
            let mut auto_moved_track = false;
            let mut auto_shifted_time = false;
            for text_clip_id in moved_text_ids {
                let Some((track_id, start_us, duration_us)) = active
                    .text_clips
                    .iter()
                    .find(|clip| clip.clip_id == text_clip_id)
                    .map(|clip| (clip.track_id.clone(), clip.start_us, clip.duration_us))
                else {
                    continue;
                };
                if super::super::timeline_edit::track_text_range_is_free(
                    active,
                    &track_id,
                    Some(&text_clip_id),
                    start_us,
                    duration_us,
                ) {
                    continue;
                }
                let (resolved_track_id, resolved_start_us) =
                    super::super::timeline_edit::resolve_text_clip_lane(
                        active,
                        Some(&text_clip_id),
                        &track_id,
                        start_us,
                        duration_us,
                    );
                if resolved_track_id != track_id {
                    auto_moved_track = true;
                }
                if resolved_start_us != start_us {
                    auto_shifted_time = true;
                }
                if let Some(clip) = active
                    .text_clips
                    .iter_mut()
                    .find(|clip| clip.clip_id == text_clip_id)
                {
                    clip.track_id = resolved_track_id.clone();
                    clip.start_us = resolved_start_us;
                }
                if text_clip_id == drag.clip_id {
                    self.selected_track_id = Some(resolved_track_id);
                }
            }
            if auto_moved_track {
                self.notice =
                    Some("Le clip texte a été placé automatiquement sur une piste libre.".into());
            } else if auto_shifted_time {
                self.notice =
                    Some("Le clip texte a été placé dans le créneau libre le plus proche.".into());
            }
        }
        let unchanged = self
            .active
            .as_ref()
            .zip(self.undo.last())
            .is_some_and(|(active, before)| active == before);
        if unchanged {
            self.undo.pop();
            if let Some(history) = self.timeline_drag_history.take() {
                self.redo = history.redo_before;
                self.dirty = history.dirty_before;
                self.edit_revision = history.edit_revision_before;
                self.error = history.error_before;
            }
            return;
        }
        self.timeline_drag_history = None;
        if self.dirty && !self.saving {
            self.start_save();
        }
    }

    pub fn finish_timeline_drag_on_new_track(
        &mut self,
        delta_us: i64,
        snap_enabled: bool,
        snap_tolerance_us: i64,
        playhead_us: i64,
    ) -> bool {
        let Some(drag) = self
            .timeline_drag
            .as_ref()
            .filter(|drag| matches!(drag.mode, TimelineDragMode::Move))
        else {
            return false;
        };
        let clip_id = drag.clip_id.clone();
        if self.read_only() {
            self.cancel_timeline_drag();
            self.reject_read_only_edit();
            return false;
        }
        let track_id = self
            .active
            .as_mut()
            .and_then(|composition| composition.add_track());
        let Some(track_id) = track_id else {
            self.cancel_timeline_drag();
            self.error = Some(crate::editing_studio::track_limit_reached_message());
            return false;
        };

        self.update_timeline_drag_with_snap(
            delta_us,
            Some(&track_id),
            snap_enabled,
            snap_tolerance_us,
            playhead_us,
        );
        let moved_to_new_track = self
            .active
            .as_ref()
            .and_then(|composition| composition.clip_timing_on_track(&clip_id))
            .is_some_and(|(_, _, current_track_id)| current_track_id == track_id.as_str());
        if !moved_to_new_track {
            self.cancel_timeline_drag();
            return false;
        }
        self.finish_timeline_drag();
        true
    }

    pub fn cancel_timeline_drag(&mut self) {
        self.timeline_drag_rejected = false;
        if self.timeline_drag.take().is_none() {
            return;
        }
        if let Some(before) = self.undo.pop() {
            self.active = Some(before);
        }
        if let Some(history) = self.timeline_drag_history.take() {
            self.redo = history.redo_before;
            self.dirty = history.dirty_before;
            self.edit_revision = history.edit_revision_before;
            self.selected_clip_id = history.selected_clip_before;
            self.selected_track_id = history.selected_track_before;
            self.error = history.error_before;
        }
    }

}

include!("editor_ops_part3.rs");
