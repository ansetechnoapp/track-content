//! Transactional insertion of a rendered teaser on the timeline.
//!
//! The bake already happened in a detached composition; this step imports the MP4, writes
//! one `VideoClip` on a dedicated teaser track and remembers the recipe that produced it.
//! Everything is validated on a clone before the editor adopts it, so a rejected teaser
//! never reaches the user's montage. The playhead and the selected rushes stay where they
//! were, which keeps `Ctrl+Z` exact for free.

use super::*;
use crate::editing_studio::composition::import_composition_asset_with_id;
use crate::editing_studio::timeline_edit::{TimelineEdit, validate_video_sequence};
use crate::editing_studio::{
    BakedRecap, MediaFitMode, RecapPlacement, RecapRecipe, RecapStyle, TimelineRecapConfig,
};

/// Name of the track the Studio reserves for its own teasers.
pub const RECAP_TRACK_NAME: &str = "Teaser";

/// A baked teaser, imported as a composition asset and ready to be inserted.
#[derive(Clone, Debug)]
pub struct PreparedRecapClip {
    pub project_id: String,
    pub composition_id: String,
    /// Revision the teaser was rendered against; a newer montage rejects the insertion.
    #[cfg(test)]
    pub edit_revision: u64,
    pub config: TimelineRecapConfig,
    pub teaser_composition_id: String,
    pub render_key: String,
    pub shot_count: usize,
    pub asset: CompositionAsset,
    /// Teaser file copied into the composition folder, removed when insertion fails.
    #[cfg(test)]
    pub copied_path: PathBuf,
    /// Teaser clip this one replaces, when the user re-runs its recipe.
    pub replaces_clip_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecapClipReceipt {
    pub clip_id: String,
    pub asset_id: String,
    pub track_id: String,
    pub start_us: i64,
    pub duration_us: i64,
    pub style: RecapStyle,
    pub replaced_clip_id: Option<String>,
    pub undo_available: bool,
}

/// Copies the baked teaser into the composition media folder and describes it as an asset.
pub fn import_recap_media(
    project_id: &str,
    composition_id: &str,
    baked: &BakedRecap,
) -> Result<(CompositionAsset, PathBuf), String> {
    let asset = import_composition_asset_with_id(
        project_id,
        composition_id,
        &baked.path,
        CompositionAssetKind::Video,
        &uuid::Uuid::new_v4().to_string(),
    )?;
    let copied_path = PathBuf::from(&asset.path);
    Ok((asset, copied_path))
}

impl PreparedRecapClip {
    /// Drops the teaser copy when the transaction never reached the montage, so a render the
    /// user abandoned or that arrived too late does not linger in the composition media folder.
    #[cfg(test)]
    pub fn discard_uncommitted_copies(&self) {
        let _ = std::fs::remove_file(&self.copied_path);
    }

    /// Applies the rendered teaser to a candidate composition without persisting it.
    ///
    /// The caller owns the revision check and commit. This shared mutation keeps the UI and
    /// CLI insertion rules identical while letting each caller commit through its own store.
    pub fn apply_to_composition(
        &self,
        composition: &mut Composition,
        playhead_us: i64,
    ) -> Result<RecapClipReceipt, String> {
        self.config.validate()?;
        if composition.project_id != self.project_id
            || composition.composition_id != self.composition_id
        {
            return Err(
                "Le projet ou la composition ne correspond pas au teaser préparé.".to_owned(),
            );
        }

        let mut candidate = composition.clone();
        let replaced = match self.replaces_clip_id.as_deref() {
            Some(clip_id) => Some((
                clip_id.to_owned(),
                candidate
                    .clip_timing_on_track(clip_id)
                    .ok_or_else(|| "Le teaser à remplacer n’est plus dans le montage.".to_owned())?
                    .0,
            )),
            None => None,
        };
        let start_us = match replaced.as_ref() {
            Some((_, start_us)) => *start_us,
            None => match self.config.placement {
                RecapPlacement::Playhead => playhead_us,
                RecapPlacement::CompositionStart => 0,
            },
        }
        .max(0);
        let track_id = {
            let existing = candidate
                .tracks
                .iter()
                .find(|track| track.name == RECAP_TRACK_NAME)
                .map(|track| (track.track_id.clone(), track.locked, track.visible));
            match existing {
                Some((_, true, _)) => {
                    return Err(
                        "La piste Teaser est verrouillée ; déverrouille-la pour y insérer un teaser."
                            .to_owned(),
                    );
                }
                Some((_, false, false)) => {
                    return Err(
                        "La piste Teaser est masquée ; rends-la visible pour y insérer un teaser."
                            .to_owned(),
                    );
                }
                Some((track_id, false, true)) => track_id,
                None => {
                    // The teaser covers the montage it summarises, so it joins the top of the stack.
                    let track_id = uuid::Uuid::new_v4().to_string();
                    candidate.apply_timeline_edit(&TimelineEdit::AddTrack {
                        track_id: track_id.clone(),
                        name: RECAP_TRACK_NAME.to_owned(),
                    })?;
                    track_id
                }
            }
        };

        if let Some((clip_id, _)) = replaced.as_ref() {
            candidate.apply_timeline_edit(&TimelineEdit::Delete {
                clip_id: clip_id.clone(),
                ripple: false,
            })?;
        }

        candidate.assets.push(self.asset.clone());
        let clip_id = uuid::Uuid::new_v4().to_string();
        let duration_us = self.asset.duration_us;
        candidate.video_clips.push(VideoClip {
            clip_id: clip_id.clone(),
            asset_id: self.asset.asset_id.clone(),
            track_id: track_id.clone(),
            start_us,
            source_in_us: 0,
            duration_us,
        });
        candidate.set_media_fit_mode(&clip_id, MediaFitMode::Cover)?;
        candidate.teaser_recipes.insert(
            clip_id.clone(),
            RecapRecipe {
                config: self.config.clone(),
                teaser_composition_id: self.teaser_composition_id.clone(),
                render_key: self.render_key.clone(),
                shot_count: self.shot_count,
            },
        );

        let track_clips = candidate
            .video_clips
            .iter()
            .filter(|clip| clip.track_id == track_id)
            .cloned()
            .collect::<Vec<_>>();
        validate_video_sequence(&track_clips).map_err(|error| {
            format!("La piste du teaser ne peut pas recevoir ce clip : {error}")
        })?;
        candidate
            .validate()
            .map_err(|error| format!("La transaction du teaser a été annulée : {error}"))?;

        *composition = candidate;
        Ok(RecapClipReceipt {
            clip_id,
            asset_id: self.asset.asset_id.clone(),
            track_id,
            start_us,
            duration_us,
            style: self.config.style,
            replaced_clip_id: replaced.map(|(clip_id, _)| clip_id),
            undo_available: false,
        })
    }
}

#[cfg(test)]
impl CompositionEditorState {
    /// Inserts a rendered teaser as one undoable transaction.
    pub fn apply_recap_clip(
        &mut self,
        prepared: PreparedRecapClip,
    ) -> Result<RecapClipReceipt, String> {
        let reject = |error: String| {
            prepared.discard_uncommitted_copies();
            error
        };
        prepared.config.validate().map_err(reject)?;
        if self.read_only() {
            self.reject_read_only_edit();
            return Err(reject(self.error.clone().unwrap_or_else(|| {
                "Le montage est temporairement en lecture seule.".into()
            })));
        }
        if self.edit_revision != prepared.edit_revision {
            return Err(reject(
                "Le montage a changé pendant la préparation; le teaser n’a pas été inséré.".into(),
            ));
        }
        let Some(mut candidate) = self.active.clone() else {
            return Err(reject(
                "Aucune composition active ne peut recevoir le teaser.".into(),
            ));
        };
        let receipt = prepared
            .apply_to_composition(&mut candidate, self.playhead_us)
            .map_err(reject)?;

        self.snapshot_undo();
        self.active = Some(candidate);
        self.selected_clip_id = Some(receipt.clip_id.clone());
        self.selected_clip_ids.insert(receipt.clip_id.clone());
        self.error = None;
        self.mark_changed();
        self.notice = Some(format!(
            "Teaser « {} » inséré sur la piste {RECAP_TRACK_NAME} · annulation disponible avec Ctrl+Z.",
            prepared.config.style.label()
        ));
        Ok(RecapClipReceipt {
            undo_available: !self.undo.is_empty(),
            ..receipt
        })
    }

    /// The recipe of an inserted teaser, when the clip carries one.
    pub fn recap_recipe_for_clip(&self, clip_id: &str) -> Option<RecapRecipe> {
        self.active
            .as_ref()
            .and_then(|composition| composition.teaser_recipes.get(clip_id))
            .cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::{
        Composition, CompositionAspectRatio, MAX_COMPOSITION_DURATION_US, RecapScope,
    };

    fn teaser_asset() -> CompositionAsset {
        CompositionAsset {
            asset_id: uuid::Uuid::new_v4().to_string(),
            kind: CompositionAssetKind::Video,
            name: "teaser.mp4".to_owned(),
            path: "C:/track-content/teaser.mp4".to_owned(),
            sha256: "a".repeat(64),
            duration_us: 3_000_000,
            width: 1920,
            height: 1080,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
            source_path: None,
        }
    }

    fn editor_with(playhead_us: i64) -> CompositionEditorState {
        let mut editor = CompositionEditorState::default();
        editor.project_id = "teaser-insert-test".to_owned();
        let mut composition = Composition::blank("teaser-insert-test", "Montage source");
        composition.width = 1920;
        composition.height = 1080;
        composition.aspect_ratio = Some(CompositionAspectRatio::Landscape16x9);
        editor.active = Some(composition);
        editor.playhead_us = playhead_us;
        editor
    }

    fn prepared(editor: &CompositionEditorState, style: RecapStyle) -> PreparedRecapClip {
        PreparedRecapClip {
            project_id: "teaser-insert-test".to_owned(),
            composition_id: editor.active.as_ref().unwrap().composition_id.clone(),
            edit_revision: editor.edit_revision(),
            config: TimelineRecapConfig {
                scope: RecapScope::AllVisibleTracks,
                style,
                duration_us: 3_000_000,
                include_sfx: true,
                placement: RecapPlacement::Playhead,
            },
            teaser_composition_id: "2f1c6a1e-9c4a-4b47-a3c1-6d0f1c0f9a11".to_owned(),
            render_key: "b".repeat(64),
            shot_count: 4,
            copied_path: PathBuf::from("C:/track-content/no-such-teaser-file.mp4"),
            replaces_clip_id: None,
            asset: teaser_asset(),
        }
    }

    /// The document minus the bookkeeping every edit rewrites (`mark_changed` bumps the
    /// revision and `undo` carries the newer revision onto the restored document).
    fn comparable(composition: &Composition) -> Composition {
        let mut copy = composition.clone();
        copy.revision = 0;
        copy.updated_at_ms = 0;
        copy
    }

    /// Two real rushes on the first track, so the undo below has clips to restore and a
    /// selection that exists: `clear_stale_selection` drops ids the document does not carry.
    fn with_rushes(mut editor: CompositionEditorState) -> CompositionEditorState {
        let track_id = editor
            .active
            .as_ref()
            .unwrap()
            .tracks
            .first()
            .unwrap()
            .track_id
            .clone();
        let composition = editor.active.as_mut().unwrap();
        for (index, start_us) in [0_i64, 2_000_000].into_iter().enumerate() {
            let asset_id = format!("rush-asset-{}", index + 1);
            composition.assets.push(CompositionAsset {
                asset_id: asset_id.clone(),
                kind: CompositionAssetKind::Image,
                name: format!("rush-{}.png", index + 1),
                path: format!("C:/track-content/rush-{}.png", index + 1),
                sha256: "c".repeat(64),
                duration_us: 2_000_000,
                width: 1920,
                height: 1080,
                fps_num: 30,
                fps_den: 1,
                waveform_path: None,
                source_path: None,
            });
            composition.image_clips.push(ImageClip {
                clip_id: format!("rush-{}", index + 1),
                asset_id,
                track_id: track_id.clone(),
                start_us,
                duration_us: 2_000_000,
                design_frame_id: None,
                scene_id: None,
                auto_timing: false,
            });
        }
        composition
            .validate()
            .expect("the fixture document is valid");
        editor
    }

    #[test]
    fn a_baked_teaser_lands_on_its_own_track_at_the_playhead() {
        let mut editor = editor_with(7_500_000);
        editor
            .selected_clip_ids
            .extend(["rush-1".to_owned(), "rush-2".to_owned()]);
        let before = editor.active.clone().unwrap();
        let receipt = editor
            .apply_recap_clip(prepared(&editor, RecapStyle::FlashZapping))
            .unwrap();

        assert_eq!(receipt.start_us, 7_500_000);
        assert_eq!(receipt.duration_us, 3_000_000);
        let after = editor.active.as_ref().unwrap();
        assert_eq!(after.video_clips.len(), before.video_clips.len() + 1);
        assert_eq!(after.tracks.len(), before.tracks.len() + 1);
        let track = after
            .tracks
            .iter()
            .find(|track| track.track_id == receipt.track_id)
            .unwrap();
        assert_eq!(track.name, RECAP_TRACK_NAME);
        assert!(!track.locked && track.visible);
        assert_eq!(
            after.track_index(&receipt.track_id),
            Some(after.tracks.len() - 1),
            "the teaser paints above the rushes it summarises"
        );
        assert_eq!(
            editor.selected_clip_id.as_deref(),
            Some(receipt.clip_id.as_str())
        );
        assert!(after.validate().is_ok());
        // The teaser brings its own mixed sound design, so its audio stays unmuted.
        assert!(!after.source_audio_muted_clip_ids.contains(&receipt.clip_id));
    }

    #[test]
    fn the_insertion_never_moves_the_playhead_the_user_parked() {
        let mut editor = editor_with(41_000_000);
        let mut teaser = prepared(&editor, RecapStyle::GridMosaic);
        teaser.config.placement = RecapPlacement::CompositionStart;
        let receipt = editor.apply_recap_clip(teaser).unwrap();

        assert_eq!(receipt.start_us, 0);
        assert_eq!(editor.playhead_us, 41_000_000);
    }

    #[test]
    fn the_inserted_clip_carries_the_recipe_that_produced_it() {
        let mut editor = editor_with(0);
        let receipt = editor
            .apply_recap_clip(prepared(&editor, RecapStyle::GridMosaic))
            .unwrap();
        let recipe = editor
            .recap_recipe_for_clip(&receipt.clip_id)
            .expect("the recipe survives the insert");

        assert_eq!(recipe.config.style, RecapStyle::GridMosaic);
        assert_eq!(recipe.config.duration_us, 3_000_000);
        assert!(recipe.config.include_sfx);
        assert_eq!(recipe.render_key, "b".repeat(64));
        assert_eq!(
            recipe.teaser_composition_id,
            "2f1c6a1e-9c4a-4b47-a3c1-6d0f1c0f9a11"
        );
        assert_eq!(recipe.shot_count, 4);
        assert!(editor.recap_recipe_for_clip("unknown-clip").is_none());
    }

    #[test]
    fn undo_restores_the_document_and_keeps_the_source_rushes_selected() {
        let mut editor = with_rushes(editor_with(4_000_000));
        editor
            .selected_clip_ids
            .extend(["rush-1".to_owned(), "rush-2".to_owned()]);
        let before = editor.active.clone().unwrap();
        assert_eq!(
            before.image_clips.len(),
            2,
            "the fixture carries real rushes"
        );
        let receipt = editor
            .apply_recap_clip(prepared(&editor, RecapStyle::FilmstripSlide))
            .unwrap();
        assert_ne!(editor.active.as_ref().unwrap(), &before);

        editor.undo();
        assert_eq!(
            comparable(editor.active.as_ref().unwrap()),
            comparable(&before)
        );
        assert_eq!(editor.playhead_us, 4_000_000);
        assert_eq!(
            editor.selected_clip_ids,
            ["rush-1".to_owned(), "rush-2".to_owned()]
                .into_iter()
                .collect::<std::collections::HashSet<_>>(),
            "undo keeps the source rushes selected and drops the teaser clip it removed"
        );
        assert!(!editor.selected_clip_ids.contains(&receipt.clip_id));
        assert_ne!(
            editor.selected_clip_id.as_deref(),
            Some(receipt.clip_id.as_str())
        );

        editor.redo();
        let restored = editor.active.as_ref().unwrap();
        assert_eq!(restored.video_clips.len(), before.video_clips.len() + 1);
        assert!(restored.teaser_recipes.contains_key(&receipt.clip_id));
    }

    #[test]
    fn deleting_the_teaser_clip_forgets_the_recipe_that_made_it() {
        let mut editor = editor_with(4_000_000);
        let receipt = editor
            .apply_recap_clip(prepared(&editor, RecapStyle::FlashZapping))
            .unwrap();
        assert!(
            editor
                .active
                .as_ref()
                .unwrap()
                .teaser_recipes
                .contains_key(&receipt.clip_id)
        );

        editor
            .active
            .as_mut()
            .unwrap()
            .apply_timeline_edit(&TimelineEdit::Delete {
                clip_id: receipt.clip_id.clone(),
                ripple: false,
            })
            .unwrap();

        let composition = editor.active.as_ref().unwrap();
        assert!(
            composition
                .video_clips
                .iter()
                .all(|clip| clip.clip_id != receipt.clip_id)
        );
        assert!(
            !composition.teaser_recipes.contains_key(&receipt.clip_id),
            "a recipe whose clip is gone has nothing left to re-run"
        );
    }

    #[test]
    fn deleting_the_teaser_track_forgets_every_recipe_it_carried() {
        let mut editor = editor_with(4_000_000);
        let receipt = editor
            .apply_recap_clip(prepared(&editor, RecapStyle::GridMosaic))
            .unwrap();

        editor
            .active
            .as_mut()
            .unwrap()
            .apply_timeline_edit(&TimelineEdit::DeleteTrack {
                track_id: receipt.track_id.clone(),
            })
            .unwrap();

        assert!(
            editor.active.as_ref().unwrap().teaser_recipes.is_empty(),
            "removing the Teaser track removes the teasers it carried"
        );
    }

    #[test]
    fn a_locked_teaser_track_is_refused_and_leaves_the_montage_untouched() {
        let mut editor = editor_with(0);
        editor
            .active
            .as_mut()
            .unwrap()
            .tracks
            .iter_mut()
            .for_each(|track| track.locked = true);
        // The reserved track exists but is locked, so the teaser cannot be placed anywhere.
        editor.active.as_mut().unwrap().tracks[0].name = RECAP_TRACK_NAME.to_owned();
        let before = editor.active.clone().unwrap();

        let error = editor
            .apply_recap_clip(prepared(&editor, RecapStyle::InvestigationCards))
            .unwrap_err();
        assert!(error.contains("verrouillée"), "{error}");
        assert_eq!(editor.active.as_ref().unwrap(), &before);
    }

    #[test]
    fn a_hidden_teaser_track_is_refused_too() {
        let mut editor = editor_with(0);
        editor.active.as_mut().unwrap().tracks[0].name = RECAP_TRACK_NAME.to_owned();
        editor.active.as_mut().unwrap().tracks[0].visible = false;
        let before = editor.active.clone().unwrap();

        let error = editor
            .apply_recap_clip(prepared(&editor, RecapStyle::FlashZapping))
            .unwrap_err();
        assert!(error.contains("masquée"), "{error}");
        assert_eq!(editor.active.as_ref().unwrap(), &before);
    }

    #[test]
    fn a_stale_revision_rejects_the_teaser_without_touching_the_montage() {
        let mut editor = editor_with(0);
        let before = editor.active.clone().unwrap();
        let mut teaser = prepared(&editor, RecapStyle::FlashZapping);
        teaser.edit_revision += 1;

        let error = editor.apply_recap_clip(teaser).unwrap_err();
        assert!(error.contains("a changé pendant la préparation"), "{error}");
        assert_eq!(editor.active.as_ref().unwrap(), &before);
    }

    #[test]
    fn a_second_teaser_reuses_the_track_and_a_replacement_keeps_the_position() {
        let mut editor = editor_with(2_000_000);
        let first = editor
            .apply_recap_clip(prepared(&editor, RecapStyle::FlashZapping))
            .unwrap();
        let tracks = editor.active.as_ref().unwrap().tracks.len();

        let later = prepared(&editor, RecapStyle::GridMosaic);
        editor.playhead_us = 5_000_000;
        let later = editor.apply_recap_clip(later).unwrap();
        assert_eq!(later.track_id, first.track_id, "one teaser track is enough");
        assert_eq!(later.start_us, 5_000_000);

        let mut replacement = prepared(&editor, RecapStyle::InvestigationCards);
        replacement.replaces_clip_id = Some(first.clip_id.clone());
        replacement.config.placement = RecapPlacement::CompositionStart;
        let replacement = editor.apply_recap_clip(replacement).unwrap();

        let composition = editor.active.as_ref().unwrap();
        assert_eq!(composition.tracks.len(), tracks);
        assert_eq!(
            replacement.start_us, first.start_us,
            "the replacement stays where the old teaser played"
        );
        assert_eq!(
            replacement.replaced_clip_id.as_deref(),
            Some(first.clip_id.as_str())
        );
        assert!(
            composition
                .teaser_recipes
                .contains_key(&replacement.clip_id)
        );
        assert!(!composition.teaser_recipes.contains_key(&first.clip_id));
        assert_eq!(composition.validate(), Ok(()));
    }

    #[test]
    fn two_teasers_cannot_overlap_on_the_teaser_track() {
        let mut editor = editor_with(0);
        editor
            .apply_recap_clip(prepared(&editor, RecapStyle::FlashZapping))
            .unwrap();
        let overlapping = prepared(&editor, RecapStyle::GridMosaic);

        let error = editor.apply_recap_clip(overlapping).unwrap_err();
        assert!(error.contains("piste du teaser"), "{error}");
        assert_eq!(editor.active.as_ref().unwrap().video_clips.len(), 1);
    }

    #[test]
    fn a_teaser_beyond_the_document_horizon_is_rejected() {
        let mut editor = editor_with(MAX_COMPOSITION_DURATION_US);
        let error = editor
            .apply_recap_clip(prepared(&editor, RecapStyle::FlashZapping))
            .unwrap_err();
        assert!(error.contains("annulée"), "{error}");
        assert!(editor.active.as_ref().unwrap().video_clips.is_empty());
        assert!(editor.active.as_ref().unwrap().teaser_recipes.is_empty());
    }

    /// Le fichier déjà copié dans le dossier du montage ne doit pas y rester quand
    /// l’insertion est refusée : sinon le teaser fantôme occupe le stockage de l’utilisateur.
    #[test]
    fn a_rejected_teaser_deletes_the_file_it_had_copied_into_the_montage() {
        let mut editor = with_rushes(editor_with(1_000_000));
        let copied = std::env::temp_dir().join(format!(
            "track-content-recap-rejected-{}.mp4",
            uuid::Uuid::new_v4()
        ));
        std::fs::write(&copied, b"teaser cuit").unwrap();
        let mut prepared = prepared(&editor, RecapStyle::GridMosaic);
        prepared.copied_path.clone_from(&copied);
        prepared.edit_revision += 1;

        let error = editor.apply_recap_clip(prepared).unwrap_err();
        assert!(error.contains("pendant la préparation"), "{error}");
        assert!(
            !copied.exists(),
            "la copie d’un teaser refusé est supprimée"
        );
    }

    #[test]
    fn an_abandoned_render_drops_the_copy_it_had_made() {
        let editor = editor_with(0);
        let copied = std::env::temp_dir().join(format!(
            "track-content-recap-abandoned-{}.mp4",
            uuid::Uuid::new_v4()
        ));
        std::fs::write(&copied, b"teaser cuit").unwrap();
        let mut prepared = prepared(&editor, RecapStyle::FlashZapping);
        prepared.copied_path.clone_from(&copied);

        prepared.discard_uncommitted_copies();
        assert!(
            !copied.exists(),
            "un rendu abandonné ne laisse pas sa copie"
        );
    }
}
