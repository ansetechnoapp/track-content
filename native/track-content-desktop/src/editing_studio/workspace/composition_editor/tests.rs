use super::*;

fn test_image_asset(asset_id: &str) -> CompositionAsset {
    CompositionAsset {
        asset_id: asset_id.into(),
        kind: CompositionAssetKind::Image,
        name: format!("{asset_id}.png"),
        path: format!("C:/fixture/{asset_id}.png"),
        sha256: "a".repeat(64),
        duration_us: 1_000_000,
        width: 1280,
        height: 720,
        fps_num: 0,
        fps_den: 1,
        waveform_path: None,
    }
}

#[test]
fn selected_images_create_one_undoable_sequencer_in_selection_order() {
    let mut composition = Composition::blank("project", "Images sélectionnées");
    composition.assets = vec![test_image_asset("image-a"), test_image_asset("image-b")];
    let before = composition.clone();
    let mut editor = CompositionEditorState::default();
    editor.active = Some(composition);
    editor.playhead_us = 2_000_000;
    let selected = vec!["image-b".to_owned(), "image-a".to_owned()];

    assert!(editor.create_image_sequencer(&selected));
    let sequence = &editor.active.as_ref().unwrap().image_sequencers[0];
    assert_eq!(sequence.start_us, 2_000_000);
    assert_eq!(
        sequence
            .slots
            .iter()
            .map(|slot| slot.asset_id.as_deref())
            .collect::<Vec<_>>(),
        [Some("image-b"), Some("image-a")]
    );
    assert!(editor.can_undo());

    editor.undo();
    let restored = editor.active.as_ref().unwrap();
    assert!(restored.image_sequencers.is_empty());
    assert_eq!(restored.assets, before.assets);
}

#[test]
fn dropping_an_image_replaces_one_sequencer_slot_and_is_undoable() {
    let mut composition = Composition::blank("project", "Remplacement de slot");
    composition.assets.push(test_image_asset("image-a"));
    composition
        .image_sequencers
        .push(ImageSequencerInstance::new(
            "sequence-a",
            "track-1",
            0,
            1_000_000,
            vec![crate::editing_studio::image_sequencer::SequencerSlot::new(
                "slot-a", 0, None, 1_000_000,
            )],
        ));
    let mut editor = CompositionEditorState::default();
    editor.active = Some(composition);

    assert!(editor.assign_image_sequencer_slot_asset("sequence-a", "slot-a", "image-a"));
    let assigned = &editor.active.as_ref().unwrap().image_sequencers[0].slots[0];
    assert_eq!(assigned.asset_id.as_deref(), Some("image-a"));
    assert_eq!(assigned.custom_label, "image-a.png");
    assert!(editor.can_undo());

    editor.undo();
    assert_eq!(
        editor.active.as_ref().unwrap().image_sequencers[0].slots[0].asset_id,
        None
    );
}

#[test]
fn sequencer_timeline_drag_moves_trims_both_edges_and_undoes_atomically() {
    let mut composition = Composition::blank("project", "Timeline séquenceur");
    let second_track_id = composition.add_track().unwrap();
    let slots = (0..2)
        .map(|index| {
            crate::editing_studio::image_sequencer::SequencerSlot::new(
                format!("slot-{index}"),
                index,
                None,
                500_000,
            )
        })
        .collect();
    composition
        .add_image_sequencer(ImageSequencerInstance::new(
            "sequence-a",
            "track-1",
            2_000_000,
            1_000_000,
            slots,
        ))
        .unwrap();
    let original = composition.clone();
    let mut editor = CompositionEditorState::default();
    editor.active = Some(composition);

    editor.begin_timeline_drag("sequence-a", TimelineDragMode::Move);
    editor.update_timeline_drag(1_500_000, Some(&second_track_id));
    editor.finish_timeline_drag();
    let moved = &editor.active.as_ref().unwrap().image_sequencers[0];
    assert_eq!(moved.start_us, 3_500_000);
    assert_eq!(moved.track_id, second_track_id);

    editor.undo();
    let restored = editor.active.as_ref().unwrap();
    assert_eq!(restored.image_sequencers, original.image_sequencers);

    editor.begin_timeline_drag("sequence-a", TimelineDragMode::TrimStart);
    editor.update_timeline_drag(200_000, None);
    editor.finish_timeline_drag();
    let left_trimmed = &editor.active.as_ref().unwrap().image_sequencers[0];
    assert_eq!(left_trimmed.start_us, 2_200_000);
    assert_eq!(left_trimmed.duration_us, 800_000);
    assert_eq!(left_trimmed.slots[0].duration_us, 300_000);
    assert_eq!(left_trimmed.slots[1].duration_us, 500_000);

    editor.begin_timeline_drag("sequence-a", TimelineDragMode::TrimEnd);
    editor.update_timeline_drag(300_000, None);
    editor.finish_timeline_drag();
    let right_trimmed = &editor.active.as_ref().unwrap().image_sequencers[0];
    assert_eq!(right_trimmed.duration_us, 1_100_000);
    assert_eq!(
        right_trimmed
            .slots
            .iter()
            .map(|slot| slot.duration_us)
            .sum::<i64>(),
        1_100_000
    );
}

#[test]
fn broll_assembly_commits_once_and_undo_restores_the_original_composition() {
    let mut composition = Composition::blank("broll-transaction-project", "B-roll transaction");
    let target_track_id = composition.add_track().unwrap();
    composition
        .tracks
        .iter_mut()
        .find(|track| track.track_id == target_track_id)
        .unwrap()
        .name = "Habillage".into();
    let asset = CompositionAsset {
        asset_id: "broll-transaction-asset".into(),
        kind: CompositionAssetKind::Video,
        name: "forest.mp4".into(),
        path: "C:/fixture/forest.mp4".into(),
        sha256: "a".repeat(64),
        duration_us: 10_000_000,
        width: 1920,
        height: 1080,
        fps_num: 30,
        fps_den: 1,
        waveform_path: None,
    };
    let source = crate::editing_studio::BrollSource {
        asset: asset.clone(),
        scene_change_times_us: Vec::new(),
        warning: None,
    };
    let plan = crate::editing_studio::build_broll_plan(
        &composition,
        &[source],
        &crate::editing_studio::BrollPlanOptions {
            target_track_id: target_track_id.clone(),
            start_us: 0,
            duration_us: 2_000_000,
            strategy: crate::editing_studio::BrollPacingStrategy::CadenceUs {
                cadence_us: 1_500_000,
            },
            under_supply: crate::editing_studio::BrollUnderSupply::Loop,
            fill_selection: None,
        },
        &[],
        &[],
    )
    .unwrap();
    let mut editor = CompositionEditorState::default();
    editor.active = Some(composition.clone());
    let prepared = PreparedBrollAssembly {
        project_id: composition.project_id.clone(),
        composition_id: composition.composition_id.clone(),
        edit_revision: editor.edit_revision(),
        assets: vec![asset],
        plan,
        copied_paths: Vec::new(),
    };

    let receipt = editor
        .apply_broll_assembly(prepared, VideoScalingMode::FitBlurBackdrop)
        .unwrap();

    assert_eq!(receipt.status, "applied");
    assert!(receipt.undo_available);
    let committed = editor.active.as_ref().unwrap();
    assert_eq!(committed.video_clips.len(), receipt.inserted_clip_count);
    assert!(committed.video_clips.iter().all(|clip| {
        clip.track_id == target_track_id
            && committed
                .source_audio_muted_clip_ids
                .contains(&clip.clip_id)
            && committed.media_fit_mode(&clip.clip_id) == MediaFitMode::Contain
            && committed.canvas_background_mode(&clip.clip_id) == CanvasBackgroundMode::Blur
    }));

    editor.undo();
    let restored = editor.active.as_ref().unwrap();
    assert!(restored.video_clips.is_empty());
    assert!(restored.assets.is_empty());
    assert_eq!(restored.tracks, composition.tracks);
    assert!(!editor.can_undo());
}

#[test]
fn broll_assembly_is_rejected_while_a_media_import_is_pending() {
    let composition = Composition::blank("broll-pending-project", "B-roll import en cours");
    let mut editor = CompositionEditorState::default();
    editor.active = Some(composition.clone());
    let (_sender, receiver) = mpsc::channel();
    editor.import_rx = Some(receiver);
    let prepared = PreparedBrollAssembly {
        project_id: composition.project_id.clone(),
        composition_id: composition.composition_id.clone(),
        edit_revision: editor.edit_revision(),
        assets: Vec::new(),
        plan: crate::editing_studio::BrollPlan {
            project_id: composition.project_id.clone(),
            composition_id: composition.composition_id.clone(),
            target_track_id: "track-1".into(),
            start_us: 0,
            requested_end_us: 1_000_000,
            coverage_end_us: 1_000_000,
            requested_duration_us: 1_000_000,
            coverage_us: 1_000_000,
            clips: Vec::new(),
            warnings: Vec::new(),
        },
        copied_paths: Vec::new(),
    };

    let error = editor
        .apply_broll_assembly(prepared, VideoScalingMode::CenterCrop)
        .unwrap_err();

    assert!(error.contains("import"), "{error}");
    assert_eq!(editor.active.as_ref(), Some(&composition));
    assert!(!editor.can_undo());
}

#[test]
fn multi_clip_selection_and_batch_deletion_in_single_undo_step() {
    let mut composition = Composition::blank("multi-select-proj", "Test");
    composition.text_clips = vec![
        TextClip {
            clip_id: "text-1".into(),
            track_id: "track-1".into(),
            start_us: 0,
            duration_us: 2_000_000,
            text: "Premier".into(),
            font_size_px: 36.0,
            color_hex: "#FFFFFF".into(),
            alignment: TextAlignment::Center,
            x_percent: 50.0,
            y_percent: 50.0,
            bold: false,
            box_style: None,
        },
        TextClip {
            clip_id: "text-2".into(),
            track_id: "track-1".into(),
            start_us: 2_500_000,
            duration_us: 2_000_000,
            text: "Deuxième".into(),
            font_size_px: 36.0,
            color_hex: "#FFFFFF".into(),
            alignment: TextAlignment::Center,
            x_percent: 50.0,
            y_percent: 50.0,
            bold: false,
            box_style: None,
        },
        TextClip {
            clip_id: "text-3".into(),
            track_id: "track-1".into(),
            start_us: 5_000_000,
            duration_us: 2_000_000,
            text: "Troisième".into(),
            font_size_px: 36.0,
            color_hex: "#FFFFFF".into(),
            alignment: TextAlignment::Center,
            x_percent: 50.0,
            y_percent: 50.0,
            bold: false,
            box_style: None,
        },
    ];
    let mut editor = CompositionEditorState::default();
    editor.active = Some(composition);

    // Select first clip
    editor.select_clip(Some("text-1".into()));
    assert!(editor.is_clip_selected("text-1"));
    assert_eq!(editor.selected_clip_ids.len(), 1);

    // Multi-select second clip with toggle
    editor.toggle_clip_selection("text-2");
    assert!(editor.is_clip_selected("text-1"));
    assert!(editor.is_clip_selected("text-2"));
    assert_eq!(editor.selected_clip_ids.len(), 2);

    // Remove both selected in one batch
    assert!(editor.remove_selected());
    assert_eq!(editor.active.as_ref().unwrap().text_clips.len(), 1);
    assert_eq!(
        editor.active.as_ref().unwrap().text_clips[0].clip_id,
        "text-3"
    );
    assert!(editor.selected_clip_ids.is_empty());
    assert!(editor.selected_clip_id.is_none());

    // Undo restores both clips
    editor.undo();
    assert_eq!(editor.active.as_ref().unwrap().text_clips.len(), 3);
}

#[test]
fn design_frame_ripple_trim_persists_the_clip_duration_and_shifts_following_v1_frames() {
    let mut composition = Composition::blank("frame-ripple-proj", "Timeline");
    composition
        .tracks
        .push(crate::editing_studio::CompositionTrack {
            track_id: "track-v1".into(),
            name: "V1 · Frames".into(),
            locked: false,
            visible: true,
            muted: false,
        });
    composition.assets.push(CompositionAsset {
        asset_id: "frame-image".into(),
        kind: CompositionAssetKind::Image,
        name: "frame.png".into(),
        path: std::env::current_exe()
            .unwrap()
            .to_string_lossy()
            .into_owned(),
        sha256: "a".repeat(64),
        duration_us: 8_000_000,
        width: 1920,
        height: 1080,
        fps_num: 0,
        fps_den: 1,
        waveform_path: None,
    });
    composition.image_clips = (0..4)
        .map(|index| ImageClip {
            clip_id: format!("frame-clip-{index}"),
            asset_id: "frame-image".into(),
            track_id: "track-v1".into(),
            start_us: index * 2_000_000,
            duration_us: 2_000_000,
            design_frame_id: Some(format!("design-frame-{index}")),
            scene_id: Some(if index < 3 { "scene-1" } else { "scene-2" }.into()),
            auto_timing: true,
        })
        .collect();

    let mut editor = CompositionEditorState::default();
    editor.active = Some(composition);

    assert!(editor.trim_design_clip_with_ripple("frame-clip-1", 2_500_000));
    let updated = editor.active.as_ref().unwrap();
    assert_eq!(updated.image_clips[1].duration_us, 2_500_000);
    assert_eq!(updated.image_clips[2].start_us, 4_500_000);
    assert_eq!(updated.image_clips[3].start_us, 6_500_000);
    assert!(!updated.image_clips[0].auto_timing);
    assert!(!updated.image_clips[1].auto_timing);
    assert!(!updated.image_clips[2].auto_timing);
    assert!(updated.image_clips[3].auto_timing);

    editor.undo();
    let restored = editor.active.as_ref().unwrap();
    assert_eq!(restored.image_clips[1].duration_us, 2_000_000);
    assert_eq!(restored.image_clips[2].start_us, 4_000_000);
    assert_eq!(restored.image_clips[3].start_us, 6_000_000);

    assert!(editor.can_redo());
    let before_noop = editor.active.clone();
    assert!(!editor.trim_design_clip_with_ripple("frame-clip-1", 2_000_000));
    assert_eq!(editor.active, before_noop);
    assert!(editor.can_redo());
    assert!(!editor.trim_design_clip_start_with_roll("frame-clip-1", 2_000_000));
    assert_eq!(editor.active, before_noop);
    assert!(editor.can_redo());

    assert!(editor.trim_design_clip_start_with_roll("frame-clip-1", 2_300_000));
    let updated = editor.active.as_ref().unwrap();
    assert_eq!(updated.image_clips[0].duration_us, 2_300_000);
    assert_eq!(updated.image_clips[1].start_us, 2_300_000);
    assert_eq!(updated.image_clips[1].duration_us, 1_700_000);
    assert!(!updated.image_clips[2].auto_timing);
    assert!(updated.image_clips[3].auto_timing);
}

#[test]
fn timeline_toolbar_capabilities_match_the_full_selection_and_edit_state() {
    let mut composition = Composition::blank("timeline-toolbar", "Test");
    let second_track_id = composition.add_track().unwrap();
    composition.text_clips = vec![
        TextClip {
            clip_id: "primary".into(),
            track_id: "track-1".into(),
            start_us: 0,
            duration_us: 2_000_000,
            text: "Premier".into(),
            font_size_px: 36.0,
            color_hex: "#FFFFFF".into(),
            alignment: TextAlignment::Center,
            x_percent: 50.0,
            y_percent: 50.0,
            bold: false,
            box_style: None,
        },
        TextClip {
            clip_id: "secondary".into(),
            track_id: second_track_id.clone(),
            start_us: 4_000_000,
            duration_us: 2_000_000,
            text: "Second".into(),
            font_size_px: 36.0,
            color_hex: "#FFFFFF".into(),
            alignment: TextAlignment::Center,
            x_percent: 50.0,
            y_percent: 50.0,
            bold: false,
            box_style: None,
        },
    ];

    let mut editor = CompositionEditorState::default();
    editor.active = Some(composition);
    editor.playhead_us = 1_000_000;
    editor.select_clip(Some("primary".into()));
    assert!(editor.can_split_selected());
    assert!(editor.can_delete_selected());
    assert!(editor.can_toggle_link_selected());
    assert!(editor.can_toggle_voiceover_recording());
    assert!(editor.can_add_track());

    editor.toggle_clip_selection("secondary");
    assert!(!editor.can_split_selected());
    assert!(editor.can_delete_selected());

    let composition = editor.active.as_mut().unwrap();
    composition
        .tracks
        .iter_mut()
        .find(|track| track.track_id == second_track_id)
        .unwrap()
        .locked = true;
    editor.playhead_us = 1_000_000;
    editor.active.as_mut().unwrap().text_clips[1].start_us = 500_000;
    assert!(!editor.can_split_selected());
    assert!(editor.can_delete_selected());

    editor.active.as_mut().unwrap().tracks[1].locked = false;
    assert!(editor.can_split_selected());
    editor.proposal_preview_read_only = true;
    assert!(!editor.can_split_selected());
    assert!(!editor.can_delete_selected());
    assert!(!editor.can_add_timeline_marker());
    assert!(!editor.can_add_track());
    assert!(!editor.can_toggle_link_selected());
    assert!(!editor.can_toggle_voiceover_recording());

    let before = editor.active.clone();
    editor.toggle_link_selected();
    assert_eq!(editor.active, before);
    assert!(!editor.link_pending());
}

#[test]
fn quiz_clip_is_atomic_until_it_is_unpacked() {
    let mut composition = Composition::blank("quiz-split", "Test Quiz");
    composition.set_aspect_ratio(crate::editing_studio::CompositionAspectRatio::Portrait9x16);
    composition.quiz_clips.push(QuizClip::from_draft(
        "quiz-clip".into(),
        "track-1".into(),
        0,
        crate::quiz_video::Draft::default(),
    ));
    let original = composition.clone();

    let mut editor = CompositionEditorState::default();
    editor.active = Some(composition);
    editor.select_clip(Some("quiz-clip".into()));
    editor.playhead_us = 4_000_000;

    assert!(!editor.can_split_selected());
    assert!(!editor.can_delete_selected_side());
    assert!(!editor.split_selected());
    assert!(editor.error.as_deref().unwrap().contains("éclate-le"));
    assert!(!editor.delete_left_of_playhead());
    assert!(!editor.delete_right_of_playhead());
    assert_eq!(editor.active.as_ref(), Some(&original));

    assert!(!editor.apply_edit(TimelineEdit::Split {
        clip_id: "quiz-clip".into(),
        at_us: 4_000_000,
    }));
    assert_eq!(editor.active.as_ref(), Some(&original));
    assert!(editor.error.as_deref().unwrap().contains("éclate-le"));
}

#[test]
fn selected_clip_on_locked_track_can_be_deleted_and_undone() {
    let mut composition = Composition::blank("locked-delete-proj", "Test");
    let second_track_id = composition.add_track().unwrap();
    composition.text_clips = vec![
        TextClip {
            clip_id: "main-text".into(),
            track_id: "track-1".into(),
            start_us: 0,
            duration_us: 2_000_000,
            text: "Piste principale".into(),
            font_size_px: 36.0,
            color_hex: "#FFFFFF".into(),
            alignment: TextAlignment::Center,
            x_percent: 50.0,
            y_percent: 50.0,
            bold: false,
            box_style: None,
        },
        TextClip {
            clip_id: "locked-text".into(),
            track_id: second_track_id,
            start_us: 4_000_000,
            duration_us: 2_000_000,
            text: "Clip verrouillé".into(),
            font_size_px: 36.0,
            color_hex: "#FFFFFF".into(),
            alignment: TextAlignment::Center,
            x_percent: 50.0,
            y_percent: 50.0,
            bold: false,
            box_style: None,
        },
    ];
    for track in &mut composition.tracks {
        track.locked = true;
    }

    for (clip_id, remaining_clip_id) in
        [("locked-text", "main-text"), ("main-text", "locked-text")]
    {
        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition.clone());
        editor.select_clip(Some(clip_id.into()));

        assert!(editor.selected_clip_track_is_locked());
        assert!(editor.can_delete_selected());
        assert!(editor.remove_selected());
        let after_delete = editor.active.as_ref().unwrap();
        assert_eq!(after_delete.text_clips.len(), 1);
        assert_eq!(after_delete.text_clips[0].clip_id, remaining_clip_id);

        editor.undo();
        let restored = editor.active.as_ref().unwrap();
        assert_eq!(restored.text_clips.len(), 2);
        assert!(restored.tracks.iter().all(|track| track.locked));
    }
}

#[test]
fn deleting_locked_non_sequence_clip_is_not_blocked_by_existing_text_overlap() {
    fn text_clip(clip_id: &str, track_id: &str, start_us: i64) -> TextClip {
        TextClip {
            clip_id: clip_id.into(),
            track_id: track_id.into(),
            start_us,
            duration_us: 2_000_000,
            text: clip_id.into(),
            font_size_px: 36.0,
            color_hex: "#FFFFFF".into(),
            alignment: TextAlignment::Center,
            x_percent: 50.0,
            y_percent: 50.0,
            bold: false,
            box_style: None,
        }
    }

    let mut composition = Composition::blank("locked-delete-overlap-proj", "Test");
    let second_track_id = composition.add_track().unwrap();
    composition.text_clips = vec![
        text_clip("overlap-a", "track-1", 0),
        text_clip("overlap-b", &second_track_id, 1_000_000),
        text_clip("selected", &second_track_id, 5_000_000),
    ];
    for track in &mut composition.tracks {
        track.locked = true;
    }

    let mut editor = CompositionEditorState::default();
    editor.active = Some(composition);
    editor.select_clip(Some("selected".into()));

    assert!(editor.selected_clip_track_is_locked());
    assert!(editor.can_delete_selected());
    assert!(editor.remove_selected());
    let after_delete = &editor.active.as_ref().unwrap().text_clips;
    assert_eq!(after_delete.len(), 2);
    assert!(after_delete.iter().all(|clip| clip.clip_id != "selected"));
    assert!(
        editor
            .active
            .as_ref()
            .unwrap()
            .tracks
            .iter()
            .all(|track| track.locked)
    );

    editor.undo();
    let restored = editor.active.as_ref().unwrap();
    assert_eq!(restored.text_clips.len(), 3);
    assert!(
        restored
            .text_clips
            .iter()
            .any(|clip| clip.clip_id == "selected")
    );
    assert!(restored.tracks.iter().all(|track| track.locked));
}

#[test]
fn video_ab_assembly_is_one_undoable_and_redoable_composition_edit() {
    let mut composition = Composition::blank("synthetic-ab-project", "A/B test");
    composition.assets = vec![
        CompositionAsset {
            asset_id: "asset-a".into(),
            kind: crate::editing_studio::CompositionAssetKind::Video,
            name: "a.mp4".into(),
            path: std::env::current_exe()
                .unwrap()
                .to_string_lossy()
                .into_owned(),
            sha256: "a".repeat(64),
            duration_us: 12_000_000,
            width: 1280,
            height: 720,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
        },
        CompositionAsset {
            asset_id: "asset-b".into(),
            kind: crate::editing_studio::CompositionAssetKind::Video,
            name: "b.mp4".into(),
            path: std::env::current_exe()
                .unwrap()
                .to_string_lossy()
                .into_owned(),
            sha256: "b".repeat(64),
            duration_us: 12_000_000,
            width: 1280,
            height: 720,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
        },
    ];
    composition.video_clips = vec![
        VideoClip {
            clip_id: "video-a".into(),
            asset_id: "asset-a".into(),
            track_id: "track-1".into(),
            start_us: 0,
            source_in_us: 0,
            duration_us: 6_000_000,
        },
        VideoClip {
            clip_id: "video-b".into(),
            asset_id: "asset-b".into(),
            track_id: "track-1".into(),
            start_us: 6_000_000,
            source_in_us: 0,
            duration_us: 6_000_000,
        },
    ];
    composition
        .sequences
        .push(crate::editing_studio::CompositionSequence {
            sequence_id: "sequence-ab".into(),
            name: "Séquence A/B".into(),
            clip_ids: vec!["video-a".into(), "video-b".into()],
        });
    composition.validate().unwrap();
    let before = composition.clone();

    // An empty editor project ID keeps this synthetic fixture in memory;
    // mark_changed() cannot open the canonical project store for it.
    let mut editor = CompositionEditorState::default();
    editor.active = Some(composition);
    assert!(editor.assemble_video_ab("video-a", "video-b"));
    let after = editor.active.as_ref().unwrap().clone();
    assert_eq!(editor.undo.len(), 1);
    assert_eq!(editor.selected_clip_id.as_deref(), Some("video-a"));
    assert_eq!(editor.playhead_us, 0);
    assert!(editor.dirty);
    assert!(editor.can_undo());

    editor.undo();
    let undone = editor.active.as_ref().unwrap();
    let mut restored_before = undone.clone();
    restored_before.updated_at_ms = before.updated_at_ms;
    assert_eq!(restored_before, before);
    assert_eq!(undone.video_clips, before.video_clips);
    assert_eq!(undone.sequences, before.sequences);
    assert!(undone.source_audio_muted_clip_ids.is_empty());
    assert!(!editor.can_undo());
    assert!(editor.can_redo());

    editor.redo();
    let redone = editor.active.as_ref().unwrap();
    let mut restored_after = redone.clone();
    restored_after.updated_at_ms = after.updated_at_ms;
    assert_eq!(restored_after, after);
    assert_eq!(redone.video_clips, after.video_clips);
    assert_eq!(redone.sequences, after.sequences);
    assert_eq!(
        redone.source_audio_muted_clip_ids,
        after.source_audio_muted_clip_ids
    );
    assert!(!editor.can_redo());
}

#[test]
fn video_variation_batch_is_one_undoable_edit_and_rejects_locked_tracks() {
    let mut composition = Composition::blank("variation-test-project", "Variations");
    let track_id = composition.tracks[0].track_id.clone();
    composition.assets = vec![
        CompositionAsset {
            asset_id: "asset-a".into(),
            kind: crate::editing_studio::CompositionAssetKind::Video,
            name: "a.mp4".into(),
            path: "C:/fixture/a.mp4".into(),
            sha256: "a".repeat(64),
            duration_us: 2_000_000,
            width: 1280,
            height: 720,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
        },
        CompositionAsset {
            asset_id: "asset-b".into(),
            kind: crate::editing_studio::CompositionAssetKind::Video,
            name: "b.mp4".into(),
            path: "C:/fixture/b.mp4".into(),
            sha256: "b".repeat(64),
            duration_us: 2_000_000,
            width: 1280,
            height: 720,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
        },
    ];
    composition.video_clips = vec![
        VideoClip {
            clip_id: "video-a".into(),
            asset_id: "asset-a".into(),
            track_id: track_id.clone(),
            start_us: 0,
            source_in_us: 0,
            duration_us: 1_000_000,
        },
        VideoClip {
            clip_id: "video-b".into(),
            asset_id: "asset-b".into(),
            track_id: track_id.clone(),
            start_us: 1_000_000,
            source_in_us: 0,
            duration_us: 1_000_000,
        },
    ];
    composition.validate().unwrap();

    let mut editor = CompositionEditorState::default();
    editor.active = Some(composition);
    editor.selected_clip_id = Some("video-b".into());
    editor
        .selected_clip_ids
        .extend(["video-a".into(), "video-b".into()]);
    let clip_ids = vec!["video-a".into(), "video-b".into()];
    assert!(editor.apply_edits(&[
        TimelineEdit::SetClipVariation {
            clip_ids: clip_ids.clone(),
            variation: crate::editing_studio::ClipVisualVariation::FlipHorizontal,
            enabled: true,
        },
        TimelineEdit::SetClipVariation {
            clip_ids: clip_ids.clone(),
            variation: crate::editing_studio::ClipVisualVariation::SubtleLook,
            enabled: true,
        },
        TimelineEdit::SetClipVariation {
            clip_ids: clip_ids.clone(),
            variation: crate::editing_studio::ClipVisualVariation::MuteSourceAudio,
            enabled: true,
        },
    ]));
    assert_eq!(editor.undo.len(), 1);
    assert_eq!(editor.selected_clip_id.as_deref(), Some("video-b"));
    assert_eq!(editor.selected_clip_ids.len(), 2);
    assert!(editor.selected_clip_ids.contains("video-a"));
    assert!(editor.selected_clip_ids.contains("video-b"));
    let after = editor.active.as_ref().unwrap().clone();
    assert!(after.clip_visual_variations("video-a").flip_horizontal);
    assert!(after.clip_visual_variations("video-b").subtle_look);
    assert!(after.source_audio_is_muted("video-a"));
    assert!(after.source_audio_is_muted("video-b"));

    editor.undo();
    let undone = editor.active.as_ref().unwrap();
    assert_eq!(
        undone.clip_visual_variations("video-a"),
        crate::editing_studio::ClipVisualVariations::default()
    );
    assert!(!undone.source_audio_is_muted("video-a"));
    assert!(editor.can_redo());
    editor.redo();
    let redone = editor.active.as_ref().unwrap();
    assert_eq!(redone.clip_visual_variations, after.clip_visual_variations);
    assert_eq!(
        redone.source_audio_muted_clip_ids,
        after.source_audio_muted_clip_ids
    );

    editor.active.as_mut().unwrap().tracks[0].locked = true;
    let locked_before = editor.active.as_ref().unwrap().clone();
    assert!(!editor.apply_edits(&[TimelineEdit::SetClipVariation {
        clip_ids,
        variation: crate::editing_studio::ClipVisualVariation::ReframeCrop,
        enabled: true,
    }]));
    assert_eq!(editor.active.as_ref().unwrap(), &locked_before);
}

#[test]
fn proposal_preview_locks_edits_and_project_switching() {
    let composition = Composition::blank("project-one", "Preview");
    let composition_id = composition.composition_id.clone();
    let mut editor = CompositionEditorState::default();
    editor.set_active(composition.clone(), false);
    editor.undo.push(composition.clone());
    editor.proposal_preview_read_only = true;

    let edit = TimelineEdit::AddTrack {
        track_id: "blocked-track".into(),
        name: "Modifiée pendant le preview".into(),
    };
    assert!(!editor.apply_edits(&[edit]));
    assert_eq!(editor.active.as_ref().unwrap(), &composition);
    assert!(!editor.dirty);
    assert!(!editor.can_undo());
    assert!(editor.prepare_project_change().is_err());
    assert!(!editor.select_composition(&composition_id));
    assert!(
        editor
            .error
            .as_deref()
            .is_some_and(|error| error.contains("preview"))
    );
}

#[test]
fn invalidating_preview_manifest_refreshes_the_player_without_marking_dirty() {
    let composition = Composition::blank("project", "Aperçu temporaire");
    let mut editor = CompositionEditorState::default();
    editor.set_active(composition.clone(), false);
    let revision_before = editor.edit_revision();

    editor.invalidate_preview_manifest();

    assert_eq!(editor.edit_revision(), revision_before.wrapping_add(1));
    assert_eq!(editor.active.as_ref(), Some(&composition));
    assert!(!editor.dirty);
    assert!(!editor.saving);
}

#[test]
fn empty_tracks_survive_activation_and_reload_for_explicit_management() {
    let mut composition = Composition::blank("project", "Timeline");
    let empty_track_id = composition.add_track().unwrap();
    composition
        .tracks
        .iter_mut()
        .find(|track| track.track_id == empty_track_id)
        .unwrap()
        .name = "Générique".into();

    let mut editor = CompositionEditorState::default();
    editor.set_active(composition.clone(), false);
    assert_eq!(editor.active.as_ref().unwrap().tracks.len(), 2);
    assert_eq!(editor.active.as_ref().unwrap().tracks[1].name, "Générique");

    editor.set_active_after_load(Some(composition));

    assert_eq!(editor.active.as_ref().unwrap().tracks.len(), 2);
    assert_eq!(editor.active.as_ref().unwrap().tracks[1].name, "Générique");
    assert!(!editor.dirty);
}

#[test]
fn link_tool_pairs_selected_clips_and_undo_restores_the_group() {
    let mut composition = Composition::blank("project", "Timeline");
    composition.assets.push(CompositionAsset {
        asset_id: "audio-asset".into(),
        kind: CompositionAssetKind::Audio,
        name: "voice.wav".into(),
        path: "C:/fixture/voice.wav".into(),
        sha256: "a".repeat(64),
        duration_us: 1_000_000,
        width: 0,
        height: 0,
        fps_num: 0,
        fps_den: 0,
        waveform_path: None,
    });
    composition.text_clips.push(TextClip {
        clip_id: "title".into(),
        track_id: "track-1".into(),
        start_us: 0,
        duration_us: 1_000_000,
        text: "Titre".into(),
        font_size_px: 48.0,
        color_hex: "#FFFFFF".into(),
        x_percent: 50.0,
        y_percent: 50.0,
        alignment: TextAlignment::Center,
        bold: false,
        box_style: None,
    });
    composition.audio_clips.push(AudioClip {
        clip_id: "voice".into(),
        asset_id: "audio-asset".into(),
        track_id: "track-1".into(),
        kind: AudioClipKind::Voiceover,
        start_us: 0,
        source_in_us: 0,
        duration_us: 1_000_000,
        gain: 1.0,
        fade_in_us: 0,
        fade_out_us: 0,
        narration_text: String::new(),
        voiceover_generation: None,
    });
    let mut editor = CompositionEditorState::default();
    editor.active = Some(composition);
    editor.selected_clip_id = Some("title".into());

    editor.toggle_link_selected();
    assert!(editor.link_pending());
    editor.select_timeline_clip("voice");
    assert!(!editor.link_pending());
    assert!(editor.selected_clip_is_linked());
    assert_eq!(
        editor
            .active
            .as_ref()
            .unwrap()
            .linked_clip_group("voice")
            .unwrap()
            .len(),
        2
    );

    editor.undo();
    assert!(!editor.selected_clip_is_linked());
    editor.redo();
    assert!(editor.selected_clip_is_linked());
    editor.toggle_link_selected();
    assert!(!editor.selected_clip_is_linked());
}

#[test]
fn selection_tool_cancels_an_unfinished_link_pairing() {
    let mut composition = Composition::blank("project", "Timeline");
    composition.text_clips.push(TextClip {
        clip_id: "title".into(),
        track_id: "track-1".into(),
        start_us: 0,
        duration_us: 1_000_000,
        text: "Titre".into(),
        font_size_px: 48.0,
        color_hex: "#FFFFFF".into(),
        x_percent: 50.0,
        y_percent: 50.0,
        alignment: TextAlignment::Center,
        bold: false,
        box_style: None,
    });
    let mut editor = CompositionEditorState::default();
    editor.active = Some(composition);
    editor.selected_clip_id = Some("title".into());
    editor.toggle_link_selected();
    assert!(editor.link_pending());

    editor.cancel_pending_link();

    assert!(!editor.link_pending());
    assert_eq!(
        editor.notice.as_deref(),
        Some("Liaison de clips en attente annulée.")
    );
}

#[test]
fn cancelling_no_pending_link_does_not_show_an_edit_selection_notice() {
    let mut editor = CompositionEditorState::default();

    editor.cancel_pending_link();

    assert!(editor.notice.is_none());
}

#[test]
fn dropping_video_on_another_track_preserves_cross_track_overlap() {
    let mut composition = Composition::blank("project", "Timeline mixte");
    let second_track_id = composition.add_track().unwrap();
    let video_asset = |asset_id: &str| CompositionAsset {
        asset_id: asset_id.into(),
        kind: CompositionAssetKind::Video,
        name: format!("{asset_id}.mp4"),
        path: format!("C:/fixture/{asset_id}.mp4"),
        sha256: "a".repeat(64),
        duration_us: 5_000_000,
        width: 1280,
        height: 720,
        fps_num: 30,
        fps_den: 1,
        waveform_path: None,
    };
    composition.assets.push(video_asset("existing"));
    composition.assets.push(video_asset("incoming"));
    composition.video_clips.push(VideoClip {
        clip_id: "existing-clip".into(),
        asset_id: "existing".into(),
        track_id: "track-1".into(),
        start_us: 0,
        source_in_us: 0,
        duration_us: 5_000_000,
    });
    let mut editor = CompositionEditorState::default();
    editor.active = Some(composition);

    assert!(editor.drop_asset_on_track("incoming", &second_track_id, 0));

    let composition = editor.active.as_ref().unwrap();
    let incoming = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id != "existing-clip")
        .unwrap();
    assert_eq!(incoming.track_id, second_track_id);
    assert_eq!(incoming.start_us, 0);
    assert!(composition.validate().is_ok());
}

#[test]
fn dropping_asset_on_new_track_preserves_other_empty_tracks_and_undo_restores_state() {
    let mut composition = Composition::blank("project", "Timeline vide");
    composition.add_track().unwrap();
    composition.add_track().unwrap();
    let original_track_ids = composition
        .tracks
        .iter()
        .map(|track| track.track_id.clone())
        .collect::<Vec<_>>();
    composition.assets.push(CompositionAsset {
        asset_id: "incoming".into(),
        kind: CompositionAssetKind::Video,
        name: "incoming.mp4".into(),
        path: "C:/fixture/incoming.mp4".into(),
        sha256: "a".repeat(64),
        duration_us: 5_000_000,
        width: 1280,
        height: 720,
        fps_num: 30,
        fps_den: 1,
        waveform_path: None,
    });
    let mut editor = CompositionEditorState::default();
    editor.active = Some(composition);

    assert!(editor.drop_asset_on_new_track("incoming", 1_000_000));

    let composition = editor.active.as_ref().unwrap();
    assert_eq!(composition.tracks.len(), original_track_ids.len() + 1);
    let inserted_clip = composition.video_clips.first().unwrap();
    assert!(
        composition
            .tracks
            .iter()
            .any(|track| track.track_id == inserted_clip.track_id)
    );
    assert!(original_track_ids.iter().all(|track_id| {
        composition
            .tracks
            .iter()
            .any(|track| &track.track_id == track_id)
    }));
    assert!(composition.validate().is_ok());

    editor.undo();

    let restored = editor.active.as_ref().unwrap();
    assert_eq!(restored.tracks.len(), original_track_ids.len());
    assert_eq!(
        restored
            .tracks
            .iter()
            .map(|track| track.track_id.clone())
            .collect::<Vec<_>>(),
        original_track_ids
    );
    assert!(restored.video_clips.is_empty());
    assert!(restored.validate().is_ok());
}

#[test]
fn timeline_external_refresh_preserves_selection_and_playhead() {
    let mut editor = CompositionEditorState::default();
    let mut original = Composition::blank("project", "Before");
    original.revision = 1;
    original.text_clips.push(TextClip {
        clip_id: "text".into(),
        track_id: "track-1".into(),
        start_us: 0,
        duration_us: 5_000_000,
        text: "Before".into(),
        font_size_px: 32.0,
        color_hex: "#ffffff".into(),
        x_percent: 50.0,
        y_percent: 50.0,
        alignment: TextAlignment::Center,
        bold: false,
        box_style: None,
    });
    editor.project_id = "project".into();
    editor.set_active_after_load(Some(original.clone()));
    editor.selected_clip_id = Some("text".into());
    let selected_track = original.tracks.first().unwrap().track_id.clone();
    editor.selected_track_id = Some(selected_track.clone());
    editor.work_area = Some(WorkAreaRange {
        in_us: Some(1_000_000),
        out_us: Some(4_000_000),
        track_ids: Some(vec![selected_track.clone()]),
    });
    editor.playhead_us = 2_000_000;
    let mut updated = original;
    updated.revision = 2;
    updated.name = "From agent".into();
    let (tx, rx) = mpsc::channel();
    tx.send(CompositionLoadMessage {
        project_id: "project".into(),
        result: Ok(vec![updated]),
    })
    .unwrap();
    editor.sync_rx = Some(("project".into(), editor.edit_revision, rx));
    editor.poll_external_compositions(&egui::Context::default());
    assert_eq!(editor.active.as_ref().unwrap().revision, 2);
    assert_eq!(editor.playhead_us, 2_000_000);
    assert_eq!(editor.selected_clip_id.as_deref(), Some("text"));
    assert_eq!(
        editor.selected_track_id.as_deref(),
        Some(selected_track.as_str())
    );
    assert_eq!(
        editor.work_area,
        Some(WorkAreaRange {
            in_us: Some(1_000_000),
            out_us: Some(4_000_000),
            track_ids: Some(vec![selected_track]),
        })
    );
}

#[test]
fn timeline_external_refresh_reports_failure_without_replacing_composition() {
    let mut editor = CompositionEditorState::default();
    let original = Composition::blank("project", "Current");
    editor.project_id = "project".into();
    editor.set_active_after_load(Some(original.clone()));
    let (tx, rx) = mpsc::channel();
    tx.send(CompositionLoadMessage {
        project_id: "project".into(),
        result: Err("sqlite unavailable".into()),
    })
    .unwrap();
    editor.sync_rx = Some(("project".into(), editor.edit_revision, rx));

    editor.poll_external_compositions(&egui::Context::default());

    assert_eq!(editor.active.as_ref().unwrap().name, "Current");
    assert!(
        editor
            .notice
            .as_deref()
            .unwrap()
            .contains("sqlite unavailable")
    );
    assert!(
        editor
            .error
            .as_deref()
            .unwrap()
            .contains("sqlite unavailable")
    );
    assert!(editor.sync_rx.is_none());
}

#[test]
fn timeline_external_refresh_preserves_existing_error_when_reporting_failure() {
    let mut editor = CompositionEditorState::default();
    editor.project_id = "project".into();
    editor.error = Some("Une erreur prioritaire existe déjà.".into());
    let (tx, rx) = mpsc::channel();
    tx.send(CompositionLoadMessage {
        project_id: "project".into(),
        result: Err("sqlite unavailable".into()),
    })
    .unwrap();
    editor.sync_rx = Some(("project".into(), editor.edit_revision, rx));

    editor.poll_external_compositions(&egui::Context::default());

    assert_eq!(
        editor.error.as_deref(),
        Some("Une erreur prioritaire existe déjà.")
    );
    assert!(
        editor
            .notice
            .as_deref()
            .unwrap()
            .contains("sqlite unavailable")
    );
}

#[test]
fn timeline_external_refresh_reports_disconnected_worker() {
    let mut editor = CompositionEditorState::default();
    editor.project_id = "project".into();
    let (_tx, rx) = mpsc::channel::<CompositionLoadMessage>();
    editor.sync_rx = Some(("project".into(), editor.edit_revision, rx));
    drop(_tx);

    editor.poll_external_compositions(&egui::Context::default());

    assert!(
        editor
            .notice
            .as_deref()
            .unwrap()
            .contains("worker s’est interrompu")
    );
    assert!(editor.sync_rx.is_none());
}

#[test]
fn timeline_external_refresh_ignores_disconnected_stale_worker() {
    let mut editor = CompositionEditorState::default();
    editor.project_id = "current-project".into();
    editor.notice = Some("Notice du projet actif".into());
    let (tx, rx) = mpsc::channel::<CompositionLoadMessage>();
    editor.sync_rx = Some(("previous-project".into(), editor.edit_revision, rx));
    drop(tx);

    editor.poll_external_compositions(&egui::Context::default());

    assert_eq!(editor.notice.as_deref(), Some("Notice du projet actif"));
    assert!(editor.error.is_none());
    assert!(editor.sync_rx.is_none());
}

#[test]
fn timeline_external_refresh_clears_its_error_after_success() {
    let mut editor = CompositionEditorState::default();
    let composition = Composition::blank("project", "Current");
    editor.project_id = "project".into();
    editor.set_active_after_load(Some(composition.clone()));
    let sync_error = format!("{EXTERNAL_SYNC_ERROR_PREFIX} sqlite unavailable");
    editor.error = Some(sync_error.clone());
    editor.notice = Some(sync_error);
    let (tx, rx) = mpsc::channel();
    tx.send(CompositionLoadMessage {
        project_id: "project".into(),
        result: Ok(vec![composition]),
    })
    .unwrap();
    editor.sync_rx = Some(("project".into(), editor.edit_revision, rx));

    editor.poll_external_compositions(&egui::Context::default());

    assert!(editor.error.is_none());
    assert!(editor.notice.is_none());
}

#[test]
fn timeline_external_refresh_clears_active_composition_removed_remotely() {
    let mut editor = CompositionEditorState::default();
    let composition = Composition::blank("project", "Removed remotely");
    editor.project_id = "project".into();
    editor.compositions = vec![composition.clone()];
    editor.set_active_after_load(Some(composition));
    let (tx, rx) = mpsc::channel();
    tx.send(CompositionLoadMessage {
        project_id: "project".into(),
        result: Ok(Vec::new()),
    })
    .unwrap();
    editor.sync_rx = Some(("project".into(), editor.edit_revision, rx));

    editor.poll_external_compositions(&egui::Context::default());

    assert!(editor.active.is_none());
    assert!(editor.compositions.is_empty());
    assert!(
        editor
            .notice
            .as_deref()
            .unwrap()
            .contains("supprimé depuis une autre session")
    );
}

#[test]
fn timeline_external_refresh_does_not_overwrite_unsaved_local_edits() {
    let mut editor = CompositionEditorState::default();
    let original = Composition::blank("project", "Local edit");
    editor.project_id = "project".into();
    editor.set_active_after_load(Some(original.clone()));
    editor.dirty = true;
    let mut remote = original;
    remote.name = "External".into();
    remote.revision = 2;
    let (tx, rx) = mpsc::channel();
    tx.send(CompositionLoadMessage {
        project_id: "project".into(),
        result: Ok(vec![remote]),
    })
    .unwrap();
    editor.sync_rx = Some(("project".into(), editor.edit_revision, rx));
    editor.poll_external_compositions(&egui::Context::default());
    assert_eq!(editor.active.as_ref().unwrap().name, "Local edit");
    assert!(editor.dirty);
}

#[test]
fn rapid_inspector_edits_are_one_undo_step() {
    let mut editor = CompositionEditorState::default();
    editor.active = Some(Composition::blank("project", "Before"));

    editor.snapshot_undo_coalesced("text:test");
    editor.active.as_mut().unwrap().name = "During drag 1".into();
    editor.snapshot_undo_coalesced("text:test");
    editor.active.as_mut().unwrap().name = "During drag 2".into();
    editor.snapshot_undo_coalesced("text:test");
    editor.active.as_mut().unwrap().name = "After drag".into();

    editor.undo();

    assert_eq!(
        editor.active.as_ref().map(|item| item.name.as_str()),
        Some("Before")
    );
    assert!(editor.can_redo());
    editor.redo();
    assert_eq!(
        editor.active.as_ref().map(|item| item.name.as_str()),
        Some("After drag")
    );
}

#[test]
fn text_audio_content_is_restored_by_composition_undo_and_redo() {
    let mut editor = CompositionEditorState::default();
    editor.active = Some(Composition::blank("project", "Texte"));
    editor.snapshot_undo_coalesced("text-audio-passage");
    let active = editor.active.as_mut().unwrap();
    active.text_audio.script = "Écoutez… ça change !".into();
    active
        .text_audio
        .passages
        .push(crate::editing_studio::TextPassage {
            passage_id: "passage-1".into(),
            text: "ça change !".into(),
            script_start_char: Some(9),
            script_end_char: Some(20),
            start_us: 1_000_000,
            end_us: 2_000_000,
            timing_source: crate::editing_studio::TimingSource::Estimated,
            intent: "Révéler le changement".into(),
            accents: vec![],
            placement_notes: "Haut gauche".into(),
            review_state: crate::editing_studio::PassageReviewState::InProgress,
            linked_clip_ids: vec!["title-1".into()],
            source_clip_ids: Vec::new(),
            tokens: vec![],
            source_outdated: false,
            timeline_outdated: false,
            timeline_changed_clip_ids: vec![],
        });

    editor.undo();
    assert!(editor.active.as_ref().unwrap().text_audio.script.is_empty());
    assert!(
        editor
            .active
            .as_ref()
            .unwrap()
            .text_audio
            .passages
            .is_empty()
    );
    assert!(editor.can_redo());

    editor.redo();
    let restored = editor.active.as_ref().unwrap();
    assert_eq!(restored.text_audio.script, "Écoutez… ça change !");
    assert_eq!(restored.text_audio.passages[0].passage_id, "passage-1");
    assert_eq!(
        restored.text_audio.passages[0].review_state.label(),
        "En travail"
    );
}

#[test]
fn undo_and_redo_keep_the_latest_persisted_revision() {
    let mut editor = CompositionEditorState::default();
    let mut previous = Composition::blank("project", "Before");
    previous.revision = 4;
    editor.undo.push(previous.clone());
    let mut current = previous;
    current.revision = 5;
    current.name = "Edited".into();
    editor.active = Some(current);

    editor.undo();

    let after_undo = editor.active.as_ref().unwrap();
    assert_eq!(after_undo.name, "Before");
    assert_eq!(after_undo.revision, 5);

    editor.redo();

    let after_redo = editor.active.as_ref().unwrap();
    assert_eq!(after_redo.name, "Edited");
    assert_eq!(after_redo.revision, 5);
}

#[test]
fn undo_clears_a_clip_selection_removed_by_history() {
    let mut editor = CompositionEditorState::default();
    let before = Composition::blank("project", "Montage");
    let mut edited = before.clone();
    edited.text_clips.push(TextClip {
        clip_id: "new-clip".into(),
        track_id: "track-1".into(),
        start_us: 0,
        duration_us: 1_000_000,
        text: "Titre".into(),
        font_size_px: 48.0,
        color_hex: "#FFFFFF".into(),
        x_percent: 50.0,
        y_percent: 50.0,
        alignment: crate::editing_studio::TextAlignment::Center,
        bold: false,
        box_style: None,
    });
    editor.undo.push(before);
    editor.active = Some(edited);
    editor.selected_clip_id = Some("new-clip".into());

    editor.undo();

    assert!(editor.selected_clip_id.is_none());
}

#[test]
fn an_open_file_dialog_or_media_import_blocks_rendering() {
    let mut editor = CompositionEditorState::default();
    assert!(!editor.media_import_pending());

    let (_sender, receiver) = mpsc::channel();
    editor.file_dialog_rx = Some(receiver);
    assert!(editor.media_import_pending());
    editor.file_dialog_rx = None;

    let (_sender, receiver) = mpsc::channel();
    editor.import_rx = Some(receiver);
    assert!(editor.media_import_pending());
}

fn gemini_voiceover_editor_fixture() -> (CompositionEditorState, String) {
    let mut composition = Composition::blank("gemini-project", "Voix générée");
    composition.tracks[0].name = "Voix".into();
    let composition_id = composition.composition_id.clone();
    let mut editor = CompositionEditorState::default();
    editor.project_id = composition.project_id.clone();
    editor.active = Some(composition);
    (editor, composition_id)
}

#[test]
fn generated_gemini_voiceover_rejects_replaced_wav_before_commit() {
    let (mut editor, composition_id) = gemini_voiceover_editor_fixture();
    let before = editor.active.clone();
    let path =
        std::env::temp_dir().join(format!("track-gemini-import-{}.wav", uuid::Uuid::new_v4()));
    std::fs::write(&path, b"synthetic audio").unwrap();
    let asset = CompositionAsset {
        asset_id: "changed-asset".into(),
        kind: CompositionAssetKind::Audio,
        name: "changed.wav".into(),
        path: path.to_string_lossy().into_owned(),
        sha256: "b".repeat(64),
        duration_us: 1_000_000,
        width: 0,
        height: 0,
        fps_num: 0,
        fps_den: 1,
        waveform_path: None,
    };
    let (sender, receiver) = mpsc::channel();
    editor.import_rx = Some(receiver);
    editor.gemini_import_expected_sha256 = Some("a".repeat(64));
    assert!(
        sender
            .send(AssetImportMessage {
                project_id: "gemini-project".into(),
                composition_id,
                intent: ImportIntent::Audio(AudioClipKind::Voiceover),
                insert_on_timeline: true,
                expected_source_sha256: None,
                insert_start_us: Some(0),
                target_track_id: None,
                source_cleanup_path: None,
                replacement_source: None,
                replacement_source_check: None,
                imported_asset_fingerprint: None,
                voiceover_generation: None,
                replace_candidate_clip_id: None,
                voiceover_track_to_create: None,
                replace_clip_id: None,
                result: Ok(asset),
            })
            .is_ok()
    );
    editor.poll_asset_import(&egui::Context::default());
    assert_eq!(editor.active, before);
    assert!(
        editor
            .error
            .as_deref()
            .is_some_and(|error| error.contains("diffère"))
    );
    let cleanup_deadline = std::time::Instant::now() + std::time::Duration::from_secs(1);
    while path.exists() && std::time::Instant::now() < cleanup_deadline {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(!path.exists());
}

#[test]
fn generated_gemini_voiceover_rejects_changed_project_or_composition() {
    let (mut changed_project, composition_id) = gemini_voiceover_editor_fixture();
    changed_project.project_id = "another-project".into();
    let error = changed_project
        .import_generated_gemini_voiceover(
            std::path::PathBuf::from("generated.wav"),
            "gemini-project",
            &composition_id,
            &egui::Context::default(),
        )
        .unwrap_err();
    assert!(error.contains("projet attendu"));
    assert!(changed_project.import_rx.is_none());

    let (mut changed_composition_project, composition_id) = gemini_voiceover_editor_fixture();
    changed_composition_project
        .active
        .as_mut()
        .unwrap()
        .project_id = "another-project".into();
    let error = changed_composition_project
        .import_generated_gemini_voiceover(
            std::path::PathBuf::from("generated.wav"),
            "gemini-project",
            &composition_id,
            &egui::Context::default(),
        )
        .unwrap_err();
    assert!(error.contains("projet ou la composition a changé"));
    assert!(changed_composition_project.import_rx.is_none());

    let (mut changed_composition, _) = gemini_voiceover_editor_fixture();
    let error = changed_composition
        .import_generated_gemini_voiceover(
            std::path::PathBuf::from("generated.wav"),
            "gemini-project",
            "composition-from-an-older-request",
            &egui::Context::default(),
        )
        .unwrap_err();
    assert!(error.contains("composition a changé"));
    assert!(changed_composition.import_rx.is_none());
}

#[test]
fn generated_gemini_voiceover_requires_one_unlocked_voice_track() {
    let (mut missing_track, composition_id) = gemini_voiceover_editor_fixture();
    missing_track.active.as_mut().unwrap().tracks[0].name = "Piste principale".into();
    let error = missing_track
        .import_generated_gemini_voiceover(
            std::path::PathBuf::from("generated.wav"),
            "gemini-project",
            &composition_id,
            &egui::Context::default(),
        )
        .unwrap_err();
    assert!(error.contains("aucune piste Voix"));
    assert!(missing_track.import_rx.is_none());

    let (mut ambiguous_tracks, composition_id) = gemini_voiceover_editor_fixture();
    let composition = ambiguous_tracks.active.as_mut().unwrap();
    let second_track_id = composition.add_track().unwrap();
    composition
        .tracks
        .iter_mut()
        .find(|track| track.track_id == second_track_id)
        .unwrap()
        .name = "Voiceover".into();
    let error = ambiguous_tracks
        .import_generated_gemini_voiceover(
            std::path::PathBuf::from("generated.wav"),
            "gemini-project",
            &composition_id,
            &egui::Context::default(),
        )
        .unwrap_err();
    assert!(error.contains("Plusieurs pistes Voix"));
    assert!(ambiguous_tracks.import_rx.is_none());

    let (mut locked_track, composition_id) = gemini_voiceover_editor_fixture();
    locked_track.active.as_mut().unwrap().tracks[0].locked = true;
    let error = locked_track
        .import_generated_gemini_voiceover(
            std::path::PathBuf::from("generated.wav"),
            "gemini-project",
            &composition_id,
            &egui::Context::default(),
        )
        .unwrap_err();
    assert!(error.contains("piste Voix est verrouillée"));
    assert!(locked_track.import_rx.is_none());
}

#[test]
fn generated_gemini_voiceover_rejects_busy_editor_states() {
    let (mut loading, composition_id) = gemini_voiceover_editor_fixture();
    loading.loading = true;
    let error = loading
        .import_generated_gemini_voiceover(
            std::path::PathBuf::from("generated.wav"),
            "gemini-project",
            &composition_id,
            &egui::Context::default(),
        )
        .unwrap_err();
    assert!(error.contains("Attends la fin"));
    assert!(loading.import_rx.is_none());

    let (mut saving, composition_id) = gemini_voiceover_editor_fixture();
    saving.saving = true;
    let error = saving
        .import_generated_gemini_voiceover(
            std::path::PathBuf::from("generated.wav"),
            "gemini-project",
            &composition_id,
            &egui::Context::default(),
        )
        .unwrap_err();
    assert!(error.contains("Attends la fin"));
    assert!(saving.import_rx.is_none());

    let (mut importing, composition_id) = gemini_voiceover_editor_fixture();
    let (_sender, receiver) = mpsc::channel::<AssetImportMessage>();
    importing.import_rx = Some(receiver);
    let error = importing
        .import_generated_gemini_voiceover(
            std::path::PathBuf::from("generated.wav"),
            "gemini-project",
            &composition_id,
            &egui::Context::default(),
        )
        .unwrap_err();
    assert!(error.contains("Attends la fin"));
    assert!(importing.import_rx.is_some());
}

#[test]
fn failed_composition_load_is_visible_and_does_not_mark_the_project_loaded() {
    let mut editor = CompositionEditorState::default();
    editor.project_id = "project".into();
    editor.loading = true;
    let (sender, receiver) = mpsc::channel();
    editor.load_rx = Some(receiver);
    assert!(
        sender
            .send(CompositionLoadMessage {
                project_id: "project".into(),
                result: Err("temporary database error".into()),
            })
            .is_ok()
    );

    editor.poll_workers(&egui::Context::default());

    assert!(editor.load_failed);
    assert!(!editor.loading);
    assert!(editor.loaded_project_id.is_empty());
    assert!(
        editor
            .error
            .as_deref()
            .is_some_and(|error| error.contains("temporary database error"))
    );
}

#[test]
fn trimming_audio_start_cannot_move_before_source_zero() {
    let mut clip = AudioClip {
        clip_id: "audio".into(),
        asset_id: "asset".into(),
        track_id: "track-1".into(),
        kind: AudioClipKind::Voiceover,
        start_us: 2_000_000,
        source_in_us: 500_000,
        duration_us: 2_000_000,
        gain: 1.0,
        fade_in_us: 0,
        fade_out_us: 0,
        narration_text: String::new(),
        voiceover_generation: None,
    };
    let (start_us, source_in_us, duration_us) =
        (clip.start_us, clip.source_in_us, clip.duration_us);

    apply_timeline_change(
        &mut clip,
        start_us,
        source_in_us,
        duration_us,
        TimelineDragMode::TrimStart,
        -1_000_000,
        Some(5_000_000),
        33_334,
    );

    assert_eq!(clip.start_us, 1_500_000);
    assert_eq!(clip.source_in_us, 0);
    assert_eq!(clip.duration_us, 2_500_000);
}

#[test]
fn trimming_audio_end_cannot_exceed_source_duration() {
    let mut clip = AudioClip {
        clip_id: "audio".into(),
        asset_id: "asset".into(),
        track_id: "track-1".into(),
        kind: AudioClipKind::Voiceover,
        start_us: 0,
        source_in_us: 2_000_000,
        duration_us: 2_000_000,
        gain: 1.0,
        fade_in_us: 0,
        fade_out_us: 0,
        narration_text: String::new(),
        voiceover_generation: None,
    };
    let (start_us, source_in_us, duration_us) =
        (clip.start_us, clip.source_in_us, clip.duration_us);

    apply_timeline_change(
        &mut clip,
        start_us,
        source_in_us,
        duration_us,
        TimelineDragMode::TrimEnd,
        5_000_000,
        Some(5_000_000),
        33_334,
    );

    assert_eq!(clip.duration_us, 3_000_000);
}

#[test]
fn moving_video_clip_snaps_to_the_nearest_non_overlapping_slot() {
    let original = VideoClip {
        clip_id: "video".into(),
        asset_id: "asset-a".into(),
        track_id: "track-1".into(),
        start_us: 0,
        source_in_us: 0,
        duration_us: 4_000_000,
    };
    let other = VideoClip {
        clip_id: "other".into(),
        asset_id: "asset-b".into(),
        track_id: "track-1".into(),
        start_us: 6_000_000,
        source_in_us: 0,
        duration_us: 3_000_000,
    };
    let mut moved = original.clone();

    assert!(apply_video_timeline_change(
        &mut moved,
        &original,
        &[other],
        TimelineDragMode::Move,
        4_000_000,
        Some(4_000_000),
        33_334,
    ));

    assert_eq!(moved.start_us, 2_000_000);
    assert!(moved.start_us + moved.duration_us <= 6_000_000);
}

#[test]
fn moving_video_clip_to_another_track_uses_that_tracks_free_slots() {
    let mut composition = Composition::blank("project", "Timeline mixte");
    let target_track_id = composition.add_track().unwrap();
    composition.video_clips.push(VideoClip {
        clip_id: "moving".into(),
        asset_id: "asset-a".into(),
        track_id: "track-1".into(),
        start_us: 0,
        source_in_us: 0,
        duration_us: 2_000_000,
    });
    composition.video_clips.push(VideoClip {
        clip_id: "target-obstacle".into(),
        asset_id: "asset-b".into(),
        track_id: target_track_id.clone(),
        start_us: 0,
        source_in_us: 0,
        duration_us: 2_000_000,
    });
    let mut editor = CompositionEditorState::default();
    editor.active = Some(composition);
    editor.begin_timeline_drag("moving", TimelineDragMode::Move);

    editor.update_timeline_drag(0, Some(&target_track_id));

    let composition = editor.active.as_ref().unwrap();
    let moving = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == "moving")
        .unwrap();
    assert_eq!(moving.track_id, target_track_id);
    assert_eq!(moving.start_us, 2_000_000);
}

#[test]
fn dragging_last_clip_off_track_keeps_empty_track_and_undo_restores_clip() {
    let mut composition = Composition::blank("project", "Timeline mixte");
    let target_track_id = composition.add_track().unwrap();
    composition.video_clips.push(VideoClip {
        clip_id: "moving".into(),
        asset_id: "asset-a".into(),
        track_id: "track-1".into(),
        start_us: 0,
        source_in_us: 0,
        duration_us: 2_000_000,
    });
    composition.video_clips.push(VideoClip {
        clip_id: "target-obstacle".into(),
        asset_id: "asset-b".into(),
        track_id: target_track_id.clone(),
        start_us: 0,
        source_in_us: 0,
        duration_us: 2_000_000,
    });
    let mut editor = CompositionEditorState::default();
    editor.active = Some(composition);
    editor.begin_timeline_drag("moving", TimelineDragMode::Move);

    editor.update_timeline_drag(0, Some(&target_track_id));
    editor.finish_timeline_drag();

    let composition = editor.active.as_ref().unwrap();
    assert_eq!(composition.tracks.len(), 2);
    assert!(
        composition
            .tracks
            .iter()
            .any(|track| track.track_id == "track-1")
    );
    assert_eq!(
        composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == "moving")
            .unwrap()
            .track_id,
        target_track_id
    );

    editor.undo();

    let composition = editor.active.as_ref().unwrap();
    assert_eq!(composition.tracks.len(), 2);
    assert!(
        composition
            .tracks
            .iter()
            .any(|track| track.track_id == "track-1")
    );
    assert_eq!(
        composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == "moving")
            .unwrap()
            .track_id,
        "track-1"
    );
}

#[test]
fn creating_a_track_from_a_timeline_drag_is_one_undoable_move() {
    let mut composition = Composition::blank("project", "Timeline mixte");
    composition.video_clips.push(VideoClip {
        clip_id: "moving".into(),
        asset_id: "asset-a".into(),
        track_id: "track-1".into(),
        start_us: 0,
        source_in_us: 0,
        duration_us: 2_000_000,
    });
    composition.text_clips.push(TextClip {
        clip_id: "linked-title".into(),
        track_id: "track-1".into(),
        start_us: 200_000,
        duration_us: 500_000,
        text: "Titre lié".into(),
        font_size_px: 48.0,
        color_hex: "#FFFFFF".into(),
        x_percent: 50.0,
        y_percent: 50.0,
        alignment: TextAlignment::Center,
        bold: false,
        box_style: None,
    });
    composition.link_clips("moving", "linked-title").unwrap();
    let before = composition.clone();
    let mut editor = CompositionEditorState::default();
    editor.active = Some(composition);
    editor.begin_timeline_drag("moving", TimelineDragMode::Move);

    assert!(editor.finish_timeline_drag_on_new_track(1_000_000, false, 0, 0));

    let moved = editor.active.as_ref().unwrap();
    assert_eq!(moved.tracks.len(), before.tracks.len() + 1);
    let new_track_id = moved.tracks.last().unwrap().track_id.clone();
    let moving = moved
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == "moving")
        .unwrap();
    let linked_title = moved
        .text_clips
        .iter()
        .find(|clip| clip.clip_id == "linked-title")
        .unwrap();
    assert_eq!(moving.track_id, new_track_id);
    assert_eq!(moving.start_us, 1_000_000);
    assert_eq!(linked_title.track_id, "track-1");
    assert_eq!(linked_title.start_us, 1_200_000);
    assert!(editor.can_undo());

    editor.undo();
    let restored = editor.active.as_ref().unwrap();
    assert_eq!(restored.tracks, before.tracks);
    assert_eq!(
        restored.clip_timing_on_track("moving"),
        before.clip_timing_on_track("moving")
    );
    assert_eq!(
        restored.clip_timing_on_track("linked-title"),
        before.clip_timing_on_track("linked-title")
    );
    editor.redo();
    let redone = editor.active.as_ref().unwrap();
    assert_eq!(redone.tracks.len(), before.tracks.len() + 1);
    assert_eq!(
        redone.clip_timing_on_track("moving").unwrap().2,
        new_track_id.as_str()
    );
}

#[test]
fn trim_gesture_cannot_create_a_track() {
    let mut composition = Composition::blank("project", "Timeline mixte");
    composition.video_clips.push(VideoClip {
        clip_id: "moving".into(),
        asset_id: "asset-a".into(),
        track_id: "track-1".into(),
        start_us: 1_000_000,
        source_in_us: 0,
        duration_us: 2_000_000,
    });
    let before = composition.clone();
    let mut editor = CompositionEditorState::default();
    editor.active = Some(composition);
    editor.begin_timeline_drag("moving", TimelineDragMode::TrimStart);

    assert!(!editor.timeline_drag_can_create_track());
    assert!(!editor.finish_timeline_drag_on_new_track(500_000, false, 0, 0));
    assert_eq!(editor.active.as_ref().unwrap(), &before);
    editor.cancel_timeline_drag();
    assert_eq!(editor.active.as_ref().unwrap(), &before);
}

#[test]
fn timeline_drop_does_not_exceed_the_track_limit() {
    let mut composition = Composition::blank("project", "Timeline mixte");
    composition.video_clips.push(VideoClip {
        clip_id: "moving".into(),
        asset_id: "asset-a".into(),
        track_id: "track-1".into(),
        start_us: 0,
        source_in_us: 0,
        duration_us: 2_000_000,
    });
    while composition.tracks.len() < crate::editing_studio::MAX_COMPOSITION_TRACKS {
        assert!(composition.add_track().is_some());
    }
    let before = composition.clone();
    let mut editor = CompositionEditorState::default();
    editor.active = Some(composition);
    editor.begin_timeline_drag("moving", TimelineDragMode::Move);

    assert!(!editor.finish_timeline_drag_on_new_track(1_000_000, false, 0, 0));

    assert_eq!(editor.active.as_ref().unwrap(), &before);
    assert!(!editor.timeline_drag_active());
    assert!(editor.error.as_deref().is_some_and(|error| {
        error.contains(&crate::editing_studio::MAX_COMPOSITION_TRACKS.to_string())
    }));
    assert!(!editor.can_undo());
}

#[test]
fn moving_video_to_a_full_track_keeps_its_original_track_and_position() {
    use crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US;

    let mut composition = Composition::blank("project", "Timeline mixte");
    let target_track_id = composition.add_track().unwrap();
    composition.video_clips.push(VideoClip {
        clip_id: "moving".into(),
        asset_id: "asset-a".into(),
        track_id: "track-1".into(),
        start_us: 1_000_000,
        source_in_us: 0,
        duration_us: 2_000_000,
    });
    composition.video_clips.push(VideoClip {
        clip_id: "target-obstacle".into(),
        asset_id: "asset-b".into(),
        track_id: target_track_id.clone(),
        start_us: 0,
        source_in_us: 0,
        duration_us: MAX_COMPOSITION_DURATION_US,
    });
    let mut editor = CompositionEditorState::default();
    editor.active = Some(composition);
    editor.begin_timeline_drag("moving", TimelineDragMode::Move);

    editor.update_timeline_drag(4_000_000, Some(&target_track_id));

    let composition = editor.active.as_ref().unwrap();
    let moving = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == "moving")
        .unwrap();
    assert_eq!(moving.track_id, "track-1");
    assert_eq!(moving.start_us, 1_000_000);
}

#[test]
fn stale_target_track_uses_source_track_collision_checks() {
    let mut composition = Composition::blank("project", "Timeline mixte");
    composition.video_clips.push(VideoClip {
        clip_id: "moving".into(),
        asset_id: "asset-a".into(),
        track_id: "track-1".into(),
        start_us: 0,
        source_in_us: 0,
        duration_us: 2_000_000,
    });
    composition.video_clips.push(VideoClip {
        clip_id: "obstacle".into(),
        asset_id: "asset-b".into(),
        track_id: "track-1".into(),
        start_us: 3_000_000,
        source_in_us: 0,
        duration_us: 2_000_000,
    });
    let mut editor = CompositionEditorState::default();
    editor.active = Some(composition);
    editor.begin_timeline_drag("moving", TimelineDragMode::Move);

    editor.update_timeline_drag(3_000_000, Some("deleted-track"));

    let composition = editor.active.as_ref().unwrap();
    let moving = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == "moving")
        .unwrap();
    let obstacle = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == "obstacle")
        .unwrap();
    assert_eq!(moving.track_id, "track-1");
    assert_eq!(moving.start_us, 1_000_000);
    assert!(moving.start_us + moving.duration_us <= obstacle.start_us);
}

#[test]
fn moving_linked_video_to_a_full_track_keeps_the_group_unchanged() {
    use crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US;

    let mut composition = Composition::blank("project", "Timeline mixte");
    let target_track_id = composition.add_track().unwrap();
    composition.video_clips.push(VideoClip {
        clip_id: "moving".into(),
        asset_id: "asset-a".into(),
        track_id: "track-1".into(),
        start_us: 1_000_000,
        source_in_us: 0,
        duration_us: 2_000_000,
    });
    composition.video_clips.push(VideoClip {
        clip_id: "target-obstacle".into(),
        asset_id: "asset-b".into(),
        track_id: target_track_id.clone(),
        start_us: 0,
        source_in_us: 0,
        duration_us: MAX_COMPOSITION_DURATION_US,
    });
    composition.text_clips.push(TextClip {
        clip_id: "linked-title".into(),
        track_id: "track-1".into(),
        start_us: 5_000_000,
        duration_us: 1_000_000,
        text: "Titre lié".into(),
        font_size_px: 48.0,
        color_hex: "#FFFFFF".into(),
        x_percent: 50.0,
        y_percent: 50.0,
        alignment: TextAlignment::Center,
        bold: false,
        box_style: None,
    });
    composition.link_clips("moving", "linked-title").unwrap();
    let mut editor = CompositionEditorState::default();
    editor.active = Some(composition);
    editor.begin_timeline_drag("moving", TimelineDragMode::Move);

    editor.update_timeline_drag(4_000_000, Some(&target_track_id));

    let composition = editor.active.as_ref().unwrap();
    let moving = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == "moving")
        .unwrap();
    let title = composition
        .text_clips
        .iter()
        .find(|clip| clip.clip_id == "linked-title")
        .unwrap();
    assert_eq!(moving.track_id, "track-1");
    assert_eq!(moving.start_us, 1_000_000);
    assert_eq!(title.start_us, 5_000_000);
}

#[test]
fn moving_linked_video_onto_an_overlapping_linked_video_is_rejected() {
    let mut composition = Composition::blank("project", "Timeline mixte");
    let target_track_id = composition.add_track().unwrap();
    composition.video_clips.push(VideoClip {
        clip_id: "moving".into(),
        asset_id: "asset-a".into(),
        track_id: "track-1".into(),
        start_us: 0,
        source_in_us: 0,
        duration_us: 2_000_000,
    });
    composition.video_clips.push(VideoClip {
        clip_id: "target-linked".into(),
        asset_id: "asset-b".into(),
        track_id: target_track_id.clone(),
        start_us: 1_000_000,
        source_in_us: 0,
        duration_us: 2_000_000,
    });
    composition.link_clips("moving", "target-linked").unwrap();
    let mut editor = CompositionEditorState::default();
    editor.active = Some(composition);
    editor.begin_timeline_drag("moving", TimelineDragMode::Move);

    editor.update_timeline_drag(0, Some(&target_track_id));

    let composition = editor.active.as_ref().unwrap();
    let moving = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == "moving")
        .unwrap();
    let linked = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == "target-linked")
        .unwrap();
    assert_eq!(moving.track_id, "track-1");
    assert_eq!(moving.start_us, 0);
    assert_eq!(linked.track_id, target_track_id);
    assert_eq!(linked.start_us, 1_000_000);
}

#[test]
fn audio_trims_keep_at_least_one_frame_of_the_clip() {
    let mut clip = AudioClip {
        clip_id: "audio".into(),
        asset_id: "asset".into(),
        track_id: "track-1".into(),
        kind: AudioClipKind::Voiceover,
        start_us: 0,
        source_in_us: 0,
        duration_us: 2_000_000,
        gain: 1.0,
        fade_in_us: 0,
        fade_out_us: 0,
        narration_text: String::new(),
        voiceover_generation: None,
    };

    apply_timeline_change(
        &mut clip,
        0,
        0,
        2_000_000,
        TimelineDragMode::TrimEnd,
        -1_999_999,
        Some(5_000_000),
        33_334,
    );

    assert_eq!(clip.duration_us, 33_334);
}

#[test]
fn video_trims_keep_at_least_one_frame_of_the_clip() {
    let original = VideoClip {
        clip_id: "video".into(),
        asset_id: "asset".into(),
        track_id: "track-1".into(),
        start_us: 1_000_000,
        source_in_us: 0,
        duration_us: 2_000_000,
    };
    let mut trimmed = original.clone();

    assert!(apply_video_timeline_change(
        &mut trimmed,
        &original,
        &[],
        TimelineDragMode::TrimStart,
        1_999_999,
        Some(5_000_000),
        33_334,
    ));

    assert_eq!(trimmed.duration_us, 33_334);
    assert_eq!(trimmed.start_us, 2_966_666);
}

#[test]
fn imported_video_is_placed_after_an_overlapping_clip() {
    let existing = VideoClip {
        clip_id: "video".into(),
        asset_id: "asset".into(),
        track_id: "track-1".into(),
        start_us: 0,
        source_in_us: 0,
        duration_us: 5_000_000,
    };

    assert_eq!(
        video_insert_start(&[existing], 2_000_000, 2_000_000),
        Some(5_000_000)
    );
}

#[test]
fn narrative_sequence_blocks_only_its_own_clip_ranges_and_track() {
    let mut composition = Composition::blank("project", "Timeline");
    let other_track_id = composition.add_track().unwrap();
    let empty_track_id = composition.add_track().unwrap();
    composition.text_clips.push(TextClip {
        clip_id: "sequence-title".into(),
        track_id: "track-1".into(),
        start_us: 10_000_000,
        duration_us: 10_000_000,
        text: "Séquence".into(),
        font_size_px: 48.0,
        color_hex: "#FFFFFF".into(),
        x_percent: 50.0,
        y_percent: 50.0,
        alignment: TextAlignment::Center,
        bold: false,
        box_style: None,
    });
    composition
        .sequences
        .push(crate::editing_studio::CompositionSequence {
            sequence_id: "narrative".into(),
            name: "Narration".into(),
            clip_ids: vec!["sequence-title".into()],
        });
    composition.video_clips.push(VideoClip {
        clip_id: "other-track-video".into(),
        asset_id: "unused-fixture-asset".into(),
        track_id: other_track_id.clone(),
        start_us: 0,
        source_in_us: 0,
        duration_us: 100_000_000,
    });

    assert_eq!(
        nearest_track_insert_start(&composition, "track-1", 0, 10_000_000, true),
        Some(0),
        "the empty interval before the sequence remains usable even when another track has video"
    );
    assert_eq!(
        nearest_track_insert_start(&composition, "track-1", 10_000_000, 5_000_000, false),
        Some(5_000_000),
        "a new clip is moved to the nearest free interval around a sequence member"
    );
    assert_eq!(
        nearest_track_insert_start(&composition, &empty_track_id, 0, 5_000_000, false),
        Some(0),
        "a sequence on one track does not reserve the same time on a different track"
    );
    assert_eq!(
        nearest_track_insert_start(&composition, &other_track_id, 0, 5_000_000, true),
        Some(100_000_000),
        "video placement still avoids overlapping video on its own destination track"
    );
}

#[test]
fn timeline_drag_rejection_tracks_narrative_sequence_collisions() {
    let mut composition = Composition::blank("project", "Timeline");
    composition.text_clips.push(TextClip {
        clip_id: "sequence-title".into(),
        track_id: "track-1".into(),
        start_us: 10_000_000,
        duration_us: 10_000_000,
        text: "Séquence".into(),
        font_size_px: 48.0,
        color_hex: "#FFFFFF".into(),
        x_percent: 50.0,
        y_percent: 50.0,
        alignment: TextAlignment::Center,
        bold: false,
        box_style: None,
    });
    composition
        .sequences
        .push(crate::editing_studio::CompositionSequence {
            sequence_id: "narrative".into(),
            name: "Narration".into(),
            clip_ids: vec!["sequence-title".into()],
        });
    composition.video_clips.push(VideoClip {
        clip_id: "moving".into(),
        asset_id: "unused-fixture-asset".into(),
        track_id: "track-1".into(),
        start_us: 0,
        source_in_us: 0,
        duration_us: 5_000_000,
    });

    let mut editor = CompositionEditorState::default();
    editor.active = Some(composition);
    editor.begin_timeline_drag("moving", TimelineDragMode::Move);

    editor.update_timeline_drag(10_000_000, None);

    assert!(editor.timeline_drag_rejected());
    assert_eq!(
        editor
            .active
            .as_ref()
            .unwrap()
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == "moving")
            .unwrap()
            .start_us,
        0
    );

    editor.update_timeline_drag(0, None);
    assert!(!editor.timeline_drag_rejected());
}

#[test]
fn media_and_text_insertions_can_reuse_gaps_beside_a_narrative_sequence() {
    let fixture_asset =
        |asset_id: &str, duration_us: i64, kind: CompositionAssetKind| -> CompositionAsset {
            CompositionAsset {
                asset_id: asset_id.into(),
                kind,
                name: format!("{asset_id}.mp4"),
                path: std::env::current_exe()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned(),
                sha256: "a".repeat(64),
                duration_us,
                width: 1280,
                height: 720,
                fps_num: 30,
                fps_den: 1,
                waveform_path: None,
            }
        };
    let sequence_asset =
        fixture_asset("sequence-asset", 30_000_000, CompositionAssetKind::Video);
    let free_asset = fixture_asset("free-asset", 10_000_000, CompositionAssetKind::Video);
    let mut composition = Composition::blank("project", "Sequence gap");
    composition.assets.push(sequence_asset);
    composition.video_clips.push(VideoClip {
        clip_id: "sequence-video".into(),
        asset_id: "sequence-asset".into(),
        track_id: "track-1".into(),
        start_us: 10_000_000,
        source_in_us: 0,
        duration_us: 10_000_000,
    });
    composition
        .sequences
        .push(crate::editing_studio::CompositionSequence {
            sequence_id: "narrative".into(),
            name: "Narration".into(),
            clip_ids: vec!["sequence-video".into()],
        });
    composition.validate().unwrap();

    let (imported, imported_clip_id, imported_start_us, shifted) =
        build_imported_asset_composition(
            &composition,
            &free_asset,
            ImportIntent::Video,
            "track-1",
            0,
        )
        .unwrap();
    assert_eq!(imported_start_us, 0);
    assert!(!shifted);
    assert_eq!(
        imported
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == imported_clip_id)
            .unwrap()
            .start_us,
        0
    );
    imported.validate().unwrap();

    let image_asset = fixture_asset("free-image", 1, CompositionAssetKind::Image);
    let (with_image, image_clip_id, image_start_us, image_shifted) =
        build_imported_asset_composition(
            &composition,
            &image_asset,
            ImportIntent::Image,
            "track-1",
            10_000_000,
        )
        .unwrap();
    assert_eq!(image_start_us, 5_000_000);
    assert!(image_shifted);
    assert!(
        with_image
            .image_clips
            .iter()
            .any(|clip| clip.clip_id == image_clip_id)
    );
    with_image.validate().unwrap();

    let audio_asset = fixture_asset("free-audio", 10_000_000, CompositionAssetKind::Audio);
    let (with_audio, audio_clip_id, audio_start_us, audio_shifted) =
        build_imported_asset_composition(
            &composition,
            &audio_asset,
            ImportIntent::Audio(AudioClipKind::Voiceover),
            "track-1",
            0,
        )
        .unwrap();
    assert_eq!(audio_start_us, 0);
    assert!(!audio_shifted);
    assert!(
        with_audio
            .audio_clips
            .iter()
            .any(|clip| clip.clip_id == audio_clip_id)
    );
    with_audio.validate().unwrap();

    let mut locked = composition.clone();
    locked.tracks[0].locked = true;
    let (locked_import, locked_clip_id, locked_start_us, _) = build_imported_asset_composition(
        &locked,
        &free_asset,
        ImportIntent::Video,
        "track-1",
        0,
    )
    .unwrap();
    let locked_destination = locked_import
        .clip_timing_on_track(&locked_clip_id)
        .map(|(_, _, track_id)| track_id.to_owned())
        .unwrap();
    assert_ne!(locked_destination, "track-1");
    assert_eq!(locked_start_us, 0);
    assert!(
        !locked_import
            .tracks
            .iter()
            .find(|track| track.track_id == locked_destination)
            .unwrap()
            .locked
    );
    locked_import.validate().unwrap();

    let mut shelf_composition = composition;
    shelf_composition.assets.push(free_asset);
    let mut editor = CompositionEditorState::default();
    editor.active = Some(shelf_composition);
    assert!(editor.drop_asset_on_track("free-asset", "track-1", 0));
    assert!(
        editor
            .active
            .as_ref()
            .unwrap()
            .video_clips
            .iter()
            .any(|clip| {
                clip.asset_id == "free-asset"
                    && clip.track_id == "track-1"
                    && clip.start_us == 0
            })
    );

    editor.set_playhead_us(10_000_000);
    let text_clip_id = editor
        .add_text_preset_clip(TextPresetKind::Default)
        .unwrap();
    let text_clip = editor
        .active
        .as_ref()
        .unwrap()
        .text_clips
        .iter()
        .find(|clip| clip.clip_id == text_clip_id)
        .unwrap();
    assert_ne!(text_clip.track_id, "track-1");
    assert_eq!(text_clip.start_us, 10_000_000);
    editor.active.as_ref().unwrap().validate().unwrap();
}

#[test]
fn snapping_moves_a_clip_edge_to_the_playhead_within_pixel_tolerance() {
    let mut composition = Composition::blank("project", "Timeline");
    composition.text_clips.push(TextClip {
        clip_id: "title".into(),
        track_id: "track-1".into(),
        start_us: 0,
        duration_us: 1_000_000,
        text: "Titre".into(),
        font_size_px: 48.0,
        color_hex: "#FFFFFF".into(),
        x_percent: 50.0,
        y_percent: 50.0,
        alignment: TextAlignment::Center,
        bold: false,
        box_style: None,
    });
    let mut editor = CompositionEditorState::default();
    editor.active = Some(composition);
    editor.begin_timeline_drag("title", TimelineDragMode::Move);

    editor.update_timeline_drag_with_snap(1_966_667, None, true, 50_000, 2_000_000);

    assert_eq!(
        editor.active.as_ref().unwrap().text_clips[0].start_us,
        2_000_000
    );
}

#[test]
fn moving_a_linked_mixed_group_preserves_offsets_and_avoids_video_overlap() {
    let mut composition = Composition::blank("project", "Timeline");
    composition.video_clips.push(VideoClip {
        clip_id: "video".into(),
        asset_id: "video-asset".into(),
        track_id: "track-1".into(),
        start_us: 0,
        source_in_us: 0,
        duration_us: 2_000_000,
    });
    composition.video_clips.push(VideoClip {
        clip_id: "obstacle".into(),
        asset_id: "obstacle-asset".into(),
        track_id: "track-1".into(),
        start_us: 3_000_000,
        source_in_us: 0,
        duration_us: 1_000_000,
    });
    composition.text_clips.push(TextClip {
        clip_id: "title".into(),
        track_id: "track-1".into(),
        start_us: 5_000_000,
        duration_us: 1_000_000,
        text: "Titre".into(),
        font_size_px: 48.0,
        color_hex: "#FFFFFF".into(),
        x_percent: 50.0,
        y_percent: 50.0,
        alignment: TextAlignment::Center,
        bold: false,
        box_style: None,
    });
    composition.link_clips("video", "title").unwrap();
    let mut editor = CompositionEditorState::default();
    editor.active = Some(composition);
    editor.begin_timeline_drag("video", TimelineDragMode::Move);

    editor.update_timeline_drag(2_000_000, None);

    let composition = editor.active.as_ref().unwrap();
    assert_eq!(composition.video_clips[0].start_us, 1_000_000);
    assert_eq!(composition.text_clips[0].start_us, 6_000_000);
    assert!(
        composition.video_clips[0].start_us + composition.video_clips[0].duration_us
            <= 3_000_000
    );
}

#[test]
fn known_unavailable_asset_cannot_be_dropped_into_timeline() {
    let mut composition = Composition::blank("project", "Média manquant");
    let asset = CompositionAsset {
        asset_id: "missing-video".into(),
        kind: CompositionAssetKind::Video,
        name: "source.mp4".into(),
        path: "C:/fixture/missing.mp4".into(),
        sha256: "a".repeat(64),
        duration_us: 5_000_000,
        width: 1280,
        height: 720,
        fps_num: 30,
        fps_den: 1,
        waveform_path: None,
    };
    composition.assets.push(asset.clone());
    let mut editor = CompositionEditorState::default();
    editor.active = Some(composition);
    editor.asset_path_statuses.insert(
        asset.asset_id.clone(),
        (asset.path.clone(), Some((true, "fichier absent".into()))),
    );

    assert!(
        editor
            .preview_asset_drop(&asset.asset_id, Some("track-1"), 0)
            .is_none()
    );
    assert!(!editor.drop_asset_on_track(&asset.asset_id, "track-1", 0));
    assert!(editor.active.as_ref().unwrap().video_clips.is_empty());
}

#[test]
fn media_path_status_tracks_same_path_metadata_changes_without_hashing() {
    let path = std::env::temp_dir().join(format!(
        "track-content-media-status-{}.bin",
        uuid::Uuid::new_v4()
    ));
    std::fs::write(&path, b"original bytes").unwrap();
    let expected_sha256 = crate::editing_studio::hash_file(&path).unwrap();
    let original = inspect_media_asset(path.to_string_lossy().as_ref(), &expected_sha256, None);
    assert!(original.unavailable.is_none());

    std::fs::write(&path, b"replacement bytes with a different length").unwrap();
    let replacement = inspect_media_asset(
        path.to_string_lossy().as_ref(),
        &expected_sha256,
        original.fingerprint.as_ref(),
    );
    assert!(replacement.unavailable.is_none());
    assert_ne!(replacement.fingerprint, original.fingerprint);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn media_operations_lock_undo_and_redo() {
    let composition = Composition::blank("project", "Undo");
    let mut editor = CompositionEditorState::default();
    editor.active = Some(composition.clone());
    editor.undo.push(composition.clone());
    editor.redo.push(composition.clone());
    assert!(editor.can_undo());
    assert!(editor.can_redo());

    let (_sender, receiver) = mpsc::channel();
    editor.import_rx = Some(receiver);
    assert!(!editor.can_undo());
    assert!(!editor.can_redo());
    editor.undo();
    editor.redo();
    assert_eq!(editor.active.as_ref(), Some(&composition));
}

#[test]
fn replacement_source_identity_includes_path_hash_and_kind() {
    let asset = CompositionAsset {
        asset_id: "asset".into(),
        kind: CompositionAssetKind::Video,
        name: "source.mp4".into(),
        path: "C:/fixture/source.mp4".into(),
        sha256: "a".repeat(64),
        duration_us: 5_000_000,
        width: 1280,
        height: 720,
        fps_num: 30,
        fps_den: 1,
        waveform_path: None,
    };
    let identity = replacement_source_identity(&asset);
    assert!(asset_matches_identity(&asset, &identity));

    let mut changed = asset.clone();
    changed.path = "C:/fixture/other.mp4".into();
    assert!(!asset_matches_identity(&changed, &identity));
    changed = asset.clone();
    changed.sha256 = "b".repeat(64);
    assert!(!asset_matches_identity(&changed, &identity));
    changed = asset;
    changed.kind = CompositionAssetKind::Audio;
    assert!(!asset_matches_identity(&changed, &identity));
}

#[test]
fn replacement_commit_is_rejected_if_source_is_available_again() {
    let original = CompositionAsset {
        asset_id: "asset".into(),
        kind: CompositionAssetKind::Video,
        name: "source.mp4".into(),
        path: "C:/fixture/source.mp4".into(),
        sha256: "a".repeat(64),
        duration_us: 5_000_000,
        width: 1280,
        height: 720,
        fps_num: 30,
        fps_den: 1,
        waveform_path: None,
    };
    let mut composition = Composition::blank("project", "Replacement");
    composition.assets.push(original.clone());
    let mut editor = CompositionEditorState::default();
    editor.active = Some(composition.clone());
    let replacement_path = std::env::temp_dir().join(format!(
        "track-content-rejected-replacement-{}.mp4",
        uuid::Uuid::new_v4()
    ));
    let replacement = CompositionAsset {
        asset_id: "temporary-import".into(),
        path: replacement_path.to_string_lossy().into_owned(),
        name: "replacement.mp4".into(),
        ..original.clone()
    };

    assert!(!editor.commit_missing_asset_replacement(
        &replacement_source_identity(&original),
        replacement,
        AssetPathCheck {
            unavailable: None,
            fingerprint: None,
            verified: true,
            retry_after_timeout: false,
        },
        None,
    ));
    assert_eq!(editor.active.as_ref(), Some(&composition));
}

#[test]
fn tts_asset_insertion_is_undoable_and_redoable() {
    let tts_asset = CompositionAsset {
        asset_id: "tts-undo-audition".into(),
        kind: crate::editing_studio::CompositionAssetKind::Audio,
        name: "audition.mp3".into(),
        path: "agent-output/tts-undo-audition.mp3".into(),
        sha256: "4".repeat(64),
        duration_us: 3_000_000,
        width: 0,
        height: 0,
        fps_num: 0,
        fps_den: 1,
        waveform_path: None,
    };
    let mut editor = CompositionEditorState::default();
    editor.active = Some(Composition::blank("project", "TTS undo"));

    editor.snapshot_undo_coalesced("tts-insert");
    let clip_id = editor
        .active
        .as_mut()
        .unwrap()
        .insert_asset_clip(
            tts_asset.clone(),
            DEFAULT_TRACK_ID,
            5_000_000,
            0,
            3_000_000,
            1.0,
            AudioClipKind::Voiceover,
            1.0,
        )
        .expect("insertion initiale doit réussir");
    assert_eq!(editor.active.as_ref().unwrap().audio_clips.len(), 1);

    editor.undo();
    assert!(
        editor
            .active
            .as_ref()
            .unwrap()
            .audio_clips
            .iter()
            .all(|c| c.clip_id != clip_id),
        "l'undo doit retirer le clip inséré"
    );
    assert!(
        editor
            .active
            .as_ref()
            .unwrap()
            .assets
            .iter()
            .all(|a| a.asset_id != "tts-undo-audition")
    );

    editor.redo();
    let after_redo = editor.active.as_ref().unwrap();
    assert!(
        after_redo
            .audio_clips
            .iter()
            .any(|clip| clip.clip_id == clip_id)
    );
    assert!(
        after_redo
            .assets
            .iter()
            .any(|asset| asset.asset_id == "tts-undo-audition")
    );
}

#[test]
fn tts_asset_insertion_failure_leaves_the_audio_asset_and_existing_clips_untouched() {
    let mut composition = Composition::blank("project", "TTS failure");
    composition
        .insert_asset_clip(
            CompositionAsset {
                asset_id: "tts-original".into(),
                kind: crate::editing_studio::CompositionAssetKind::Audio,
                name: "first.mp3".into(),
                path: "agent-output/first.mp3".into(),
                sha256: "5".repeat(64),
                duration_us: 4_000_000,
                width: 0,
                height: 0,
                fps_num: 0,
                fps_den: 1,
                waveform_path: None,
            },
            DEFAULT_TRACK_ID,
            0,
            0,
            4_000_000,
            1.0,
            AudioClipKind::Voiceover,
            1.0,
        )
        .unwrap();
    let before = composition.clone();

    let error = composition
        .insert_asset_clip(
            CompositionAsset {
                asset_id: "tts-original".into(),
                kind: crate::editing_studio::CompositionAssetKind::Audio,
                name: "duplicate.mp3".into(),
                path: "agent-output/duplicate.mp3".into(),
                sha256: "5".repeat(64),
                duration_us: 4_000_000,
                width: 0,
                height: 0,
                fps_num: 0,
                fps_den: 1,
                waveform_path: None,
            },
            DEFAULT_TRACK_ID,
            6_000_000,
            0,
            4_000_000,
            1.0,
            AudioClipKind::Voiceover,
            1.0,
        )
        .expect_err("duplicate media id must be rejected");
    assert!(error.contains("déjà importé"));
    assert_eq!(
        composition, before,
        "l'échec ne doit ni supprimer ni régénérer l'audio"
    );
}

#[test]
fn voiceover_candidate_validation_is_undoable_and_clears_its_solo() {
    let mut composition = Composition::blank("candidate-project", "Voix off");
    composition.assets.push(CompositionAsset {
        asset_id: "candidate-asset".into(),
        kind: CompositionAssetKind::Audio,
        name: "candidate.wav".into(),
        path: "C:/fixture/candidate.wav".into(),
        sha256: "a".repeat(64),
        duration_us: 2_000_000,
        width: 0,
        height: 0,
        fps_num: 0,
        fps_den: 1,
        waveform_path: None,
    });
    composition.audio_clips.push(AudioClip {
        clip_id: "candidate-clip".into(),
        asset_id: "candidate-asset".into(),
        track_id: DEFAULT_TRACK_ID.into(),
        kind: AudioClipKind::Voiceover,
        start_us: 0,
        source_in_us: 0,
        duration_us: 2_000_000,
        gain: 1.0,
        fade_in_us: 0,
        fade_out_us: 0,
        narration_text: "Texte de la prise".into(),
        voiceover_generation: Some(VoiceoverGenerationMetadata {
            status: VoiceoverCandidateStatus::Candidate,
            provider: crate::editing_studio::VoiceoverProvider::EdgeTts,
            source_text: "Texte de la prise".into(),
            voice: "fr-FR-DeniseNeural".into(),
            language: "fr".into(),
            take: 1,
            generation_id: "edge-take-1".into(),
            settings: serde_json::json!({}),
        }),
    });
    let mut other_candidate = composition.audio_clips[0].clone();
    other_candidate.clip_id = "candidate-clip-2".into();
    other_candidate.start_us = 2_000_000;
    composition.audio_clips.push(other_candidate);
    let mut editor = CompositionEditorState::default();
    editor.active = Some(composition);

    assert!(editor.toggle_temporary_voiceover_solo("candidate-clip"));
    assert_eq!(editor.temporary_solo_track_id(), Some(DEFAULT_TRACK_ID));
    assert!(editor.toggle_temporary_voiceover_solo("candidate-clip-2"));
    assert_eq!(editor.temporary_solo_track_id(), None);
    assert!(editor.toggle_temporary_voiceover_solo("candidate-clip"));
    assert!(editor.validate_voiceover_candidate("candidate-clip"));
    assert_eq!(editor.temporary_solo_track_id(), None);
    assert_eq!(
        editor.active.as_ref().unwrap().audio_clips[0]
            .voiceover_generation
            .as_ref()
            .unwrap()
            .status,
        VoiceoverCandidateStatus::Validated
    );

    editor.undo();
    assert_eq!(
        editor.active.as_ref().unwrap().audio_clips[0]
            .voiceover_generation
            .as_ref()
            .unwrap()
            .status,
        VoiceoverCandidateStatus::Candidate
    );

    assert!(editor.toggle_temporary_voiceover_solo("candidate-clip"));
    editor.select_clip(Some("candidate-clip".into()));
    assert!(editor.remove_selected());
    assert_eq!(editor.temporary_solo_track_id(), None);
    editor.undo();
    assert_eq!(editor.temporary_solo_track_id(), None);
    assert_eq!(
        editor.active.as_ref().unwrap().audio_clips[0]
            .voiceover_generation
            .as_ref()
            .unwrap()
            .status,
        VoiceoverCandidateStatus::Candidate
    );
}

#[test]
fn candidate_collision_search_uses_effective_anchored_audio_position() {
    let mut composition = Composition::blank("anchor-project", "Voix ancrée");
    composition.audio_clips.push(AudioClip {
        clip_id: "anchored-voice".into(),
        asset_id: "anchored-asset".into(),
        track_id: "voice-track".into(),
        kind: AudioClipKind::Voiceover,
        start_us: 0,
        source_in_us: 0,
        duration_us: 4_000_000,
        gain: 1.0,
        fade_in_us: 0,
        fade_out_us: 0,
        narration_text: "Voix déjà ancrée".into(),
        voiceover_generation: None,
    });
    composition
        .text_audio
        .audio
        .push(crate::editing_studio::AudioTreatment {
            clip_id: "anchored-voice".into(),
            envelope: Vec::new(),
            anchor: Some(crate::editing_studio::AudioAnchor {
                kind: crate::editing_studio::AudioAnchorKind::Time,
                passage_id: None,
                token_id: None,
                event: None,
                time_us: Some(5_000_000),
                offset_us: 0,
            }),
            ducking: None,
            muted: false,
            solo: false,
            locked: false,
        });

    let start_us = nearest_voiceover_candidate_start(
        &composition,
        "new-voice-track",
        6_000_000,
        2_000_000,
        None,
    )
    .expect("un intervalle doit rester disponible");

    assert!(start_us + 2_000_000 <= 5_000_000 || start_us >= 9_000_000);
}

#[test]
fn generated_candidate_moves_after_existing_voiceover_on_another_track() {
    let mut composition = Composition::blank("collision-project", "Marché");
    composition.audio_clips.push(AudioClip {
        clip_id: "existing-voice".into(),
        asset_id: "existing-voice-asset".into(),
        track_id: "existing-voice-track".into(),
        kind: AudioClipKind::Voiceover,
        start_us: 0,
        source_in_us: 0,
        duration_us: 6_000_000,
        gain: 1.0,
        fade_in_us: 0,
        fade_out_us: 0,
        narration_text: "Voix déjà présente".into(),
        voiceover_generation: None,
    });

    let start_us = nearest_voiceover_candidate_start(
        &composition,
        "new-voice-track",
        1_275_000,
        8_280_000,
        None,
    )
    .expect("la prise doit se décaler après la voix existante");

    assert_eq!(start_us, 6_000_000);
}

#[test]
fn regeneration_shifts_an_anchored_candidate_when_the_new_take_would_overlap() {
    let mut composition = Composition::blank("anchor-project", "Voix ancrée");
    for (asset_id, name, duration_us, checksum) in [
        ("candidate-audio", "candidate.wav", 2_000_000, 'b'),
        ("blocking-audio", "blocking.wav", 4_000_000, 'c'),
    ] {
        composition.assets.push(CompositionAsset {
            asset_id: asset_id.into(),
            kind: CompositionAssetKind::Audio,
            name: name.into(),
            path: format!("C:/fixture/{name}"),
            sha256: checksum.to_string().repeat(64),
            duration_us,
            width: 0,
            height: 0,
            fps_num: 0,
            fps_den: 1,
            waveform_path: None,
        });
    }
    let candidate_metadata = VoiceoverGenerationMetadata {
        status: VoiceoverCandidateStatus::Candidate,
        provider: crate::editing_studio::VoiceoverProvider::EdgeTts,
        source_text: "Prise actuelle".into(),
        voice: "fr-FR-DeniseNeural".into(),
        language: "fr".into(),
        take: 1,
        generation_id: "edge-take-1".into(),
        settings: serde_json::json!({}),
    };
    composition.audio_clips.extend([
        AudioClip {
            clip_id: "candidate".into(),
            asset_id: "candidate-audio".into(),
            track_id: DEFAULT_TRACK_ID.into(),
            kind: AudioClipKind::Voiceover,
            start_us: 0,
            source_in_us: 0,
            duration_us: 2_000_000,
            gain: 1.0,
            fade_in_us: 0,
            fade_out_us: 0,
            narration_text: "Prise actuelle".into(),
            voiceover_generation: Some(candidate_metadata),
        },
        AudioClip {
            clip_id: "blocker".into(),
            asset_id: "blocking-audio".into(),
            track_id: DEFAULT_TRACK_ID.into(),
            kind: AudioClipKind::Voiceover,
            start_us: 0,
            source_in_us: 0,
            duration_us: 4_000_000,
            gain: 1.0,
            fade_in_us: 0,
            fade_out_us: 0,
            narration_text: "Voix voisine".into(),
            voiceover_generation: None,
        },
    ]);
    for (clip_id, time_us) in [("candidate", 5_000_000), ("blocker", 8_000_000)] {
        composition
            .text_audio
            .audio
            .push(crate::editing_studio::AudioTreatment {
                clip_id: clip_id.into(),
                envelope: Vec::new(),
                anchor: Some(crate::editing_studio::AudioAnchor {
                    kind: crate::editing_studio::AudioAnchorKind::Time,
                    passage_id: None,
                    token_id: None,
                    event: None,
                    time_us: Some(time_us),
                    offset_us: 0,
                }),
                ducking: None,
                muted: false,
                solo: false,
                locked: false,
            });
    }
    let regenerated_asset = CompositionAsset {
        asset_id: "regenerated-audio".into(),
        kind: CompositionAssetKind::Audio,
        name: "regenerated.wav".into(),
        path: "C:/fixture/regenerated.wav".into(),
        sha256: "d".repeat(64),
        duration_us: 4_000_000,
        width: 0,
        height: 0,
        fps_num: 0,
        fps_den: 1,
        waveform_path: None,
    };
    let regenerated_metadata = VoiceoverGenerationMetadata {
        status: VoiceoverCandidateStatus::Candidate,
        provider: crate::editing_studio::VoiceoverProvider::EdgeTts,
        source_text: "Prise régénérée".into(),
        voice: "fr-FR-DeniseNeural".into(),
        language: "fr".into(),
        take: 2,
        generation_id: "edge-take-2".into(),
        settings: serde_json::json!({}),
    };

    let (regenerated, candidate_id, start_us, shifted) = build_replaced_voiceover_candidate(
        &composition,
        &regenerated_asset,
        "candidate",
        &regenerated_metadata,
    )
    .expect("la régénération doit trouver un placement libre");
    assert!(shifted);
    assert_eq!(start_us, 4_000_000);
    let regenerated_clip = regenerated
        .audio_clips
        .iter()
        .find(|clip| clip.clip_id == candidate_id)
        .unwrap();
    let effective_start_us = regenerated
        .effective_audio_clip_start_us(&regenerated_clip.clip_id, regenerated_clip.start_us);
    assert_eq!(effective_start_us, start_us);
    assert!(effective_start_us + regenerated_clip.duration_us <= 8_000_000);
}

#[test]
fn locked_selected_track_does_not_block_imported_asset_placement() {
    let mut composition = Composition::blank("project", "Locked track test");
    let locked_track_id = composition.tracks[0].track_id.clone();
    composition.tracks[0].locked = true;

    let image_asset = CompositionAsset {
        asset_id: "img-1".into(),
        kind: CompositionAssetKind::Image,
        name: "img.png".into(),
        path: "C:/fixture/img.png".into(),
        sha256: "a".repeat(64),
        duration_us: 1_000_000,
        width: 1280,
        height: 720,
        fps_num: 0,
        fps_den: 1,
        waveform_path: None,
    };
    let (after_image, image_clip_id, _, _) = build_imported_asset_composition(
        &composition,
        &image_asset,
        ImportIntent::Image,
        &locked_track_id,
        0,
    )
    .expect("une piste verrouillée ne doit pas bloquer l’ajout d’une image");
    let image_clip = after_image
        .image_clips
        .iter()
        .find(|clip| clip.clip_id == image_clip_id)
        .unwrap();
    assert_ne!(image_clip.track_id, locked_track_id);
    assert!(!after_image.track_is_locked(&image_clip.track_id));

    let audio_asset = CompositionAsset {
        asset_id: "aud-1".into(),
        kind: CompositionAssetKind::Audio,
        name: "aud.mp3".into(),
        path: "C:/fixture/aud.mp3".into(),
        sha256: "b".repeat(64),
        duration_us: 3_000_000,
        width: 0,
        height: 0,
        fps_num: 0,
        fps_den: 1,
        waveform_path: None,
    };
    let (after_audio, audio_clip_id, _, _) = build_imported_asset_composition(
        &composition,
        &audio_asset,
        ImportIntent::Audio(AudioClipKind::Music),
        &locked_track_id,
        0,
    )
    .expect("une piste verrouillée ne doit pas bloquer l’ajout d’un audio");
    let audio_clip = after_audio
        .audio_clips
        .iter()
        .find(|clip| clip.clip_id == audio_clip_id)
        .unwrap();
    assert_ne!(audio_clip.track_id, locked_track_id);
    assert!(!after_audio.track_is_locked(&audio_clip.track_id));
}

#[test]
fn poll_file_dialog_queues_multiple_selected_media_paths() {
    let ctx = egui::Context::default();
    let composition = Composition::blank("project-multi", "Multi import");
    let mut editor = CompositionEditorState::default();
    editor.project_id = "project-multi".into();
    editor.active = Some(composition);

    let (tx, rx) = mpsc::channel();
    tx.send(vec![
        PathBuf::from("C:/fixture/photo.png"),
        PathBuf::from("C:/fixture/music.mp3"),
    ])
    .unwrap();
    editor.file_dialog_rx = Some(rx);
    editor.file_dialog_intent = Some(ImportIntent::AnyMedia);

    editor.poll_file_dialog(&ctx);

    assert!(editor.file_dialog_rx.is_none());
    assert!(editor.import_rx.is_some());
    assert_eq!(editor.pending_library_media_imports.len(), 1);
    assert_eq!(
        editor.pending_library_media_imports[0].path,
        PathBuf::from("C:/fixture/music.mp3")
    );
}

fn editor_with_composition(name: &str) -> CompositionEditorState {
    let mut editor = CompositionEditorState::default();
    editor.active = Some(Composition::blank("project", name));
    editor
}

#[test]
fn every_text_preset_builds_a_validation_ready_clip() {
    for preset in [
        TextPresetKind::Default,
        TextPresetKind::MainTitle,
        TextPresetKind::Subtitle,
        TextPresetKind::AccentBadge,
        TextPresetKind::FramedCallout,
        TextPresetKind::HighlightYellow,
    ] {
        let (clip, treatment) = build_preset_clip_and_treatment(
            format!("clip-{preset:?}"),
            "track-1".into(),
            1_000_000,
            3_000_000,
            preset,
        );
        let mut composition = Composition::blank("project", "Presets");
        composition.text_clips.push(clip.clone());
        if let Some(treatment) = treatment {
            composition.text_audio.treatments.push(treatment);
        }
        composition
            .validate()
            .unwrap_or_else(|error| panic!("{preset:?} refusé par la validation : {error}"));
        assert_eq!(clip.track_id, "track-1");
        assert_eq!(clip.start_us, 1_000_000);
        assert_eq!(clip.duration_us, 3_000_000);
        let styled = composition
            .text_audio
            .treatments
            .iter()
            .any(|entry| entry.clip_id == clip.clip_id);
        assert_eq!(
            styled,
            preset != TextPresetKind::Default,
            "seul le texte par défaut doit rester sans traitement"
        );
    }
}

#[test]
fn a_preset_clip_and_its_treatment_undo_as_one_step() {
    let mut editor = editor_with_composition("Undo");
    editor.set_playhead_us(2_000_000);

    let clip_id = editor
        .add_text_preset_clip(TextPresetKind::MainTitle)
        .expect("le style doit être posable");
    {
        let composition = editor.active.as_ref().unwrap();
        assert!(
            composition
                .text_clips
                .iter()
                .any(|clip| clip.clip_id == clip_id)
        );
        assert!(
            composition
                .text_audio
                .treatments
                .iter()
                .any(|treatment| treatment.clip_id == clip_id)
        );
    }

    editor.undo();

    let composition = editor.active.as_ref().unwrap();
    assert!(composition.text_clips.is_empty());
    assert!(composition.text_audio.treatments.is_empty());
}

#[test]
fn dropping_a_preset_on_a_new_track_selects_the_inserted_clip() {
    let mut editor = editor_with_composition("New track");

    let clip_id = editor
        .drop_text_preset_on_new_track(4_000_000, TextPresetKind::AccentBadge)
        .expect("une piste texte doit pouvoir être créée");
    let composition = editor.active.as_ref().unwrap();
    assert_eq!(composition.tracks.len(), 2);
    assert_eq!(
        composition
            .text_clips
            .iter()
            .find(|clip| clip.clip_id == clip_id)
            .unwrap()
            .track_id,
        composition.tracks[0].track_id
    );
    assert_eq!(editor.selected_clip_id.as_deref(), Some(clip_id.as_str()));
    composition.validate().unwrap();
}

#[test]
fn text_cannot_be_added_beyond_the_maximum_composition_duration() {
    let mut editor = editor_with_composition("Max duration");

    let added = editor.add_text_preset_clip_at(
        None,
        crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US,
        TextPresetKind::MainTitle,
    );

    assert!(added.is_none());
    assert_eq!(
        editor.error.as_deref(),
        Some("La tête de lecture a atteint la durée maximale du montage.")
    );
    assert!(editor.active.as_ref().unwrap().text_clips.is_empty());
    assert!(
        editor.undo.is_empty(),
        "un rejet ne doit pas polluer l'historique"
    );
}

#[test]
fn read_only_compositions_refuse_text_presets() {
    let mut editor = editor_with_composition("Read only");
    editor.proposal_preview_read_only = true;

    assert!(
        editor
            .add_text_preset_clip(TextPresetKind::Subtitle)
            .is_none()
    );
    assert!(editor.error.is_some());
    assert!(editor.active.as_ref().unwrap().text_clips.is_empty());
}

#[test]
fn dropping_a_preset_on_a_free_text_track_reuses_that_track() {
    let mut editor = editor_with_composition("Existing track");
    let first_id = editor
        .drop_text_preset_on_new_track(1_000_000, TextPresetKind::Subtitle)
        .expect("une piste texte doit pouvoir être créée");
    let composition = editor.active.as_ref().unwrap();
    let track_id = composition
        .text_clips
        .iter()
        .find(|clip| clip.clip_id == first_id)
        .expect("le clip posé existe")
        .track_id
        .clone();
    let tracks_before = composition.tracks.len();

    let second_id = editor
        .drop_text_preset_on_track(&track_id, 20_000_000, TextPresetKind::HighlightYellow)
        .expect("un créneau libre doit rester sur la piste existante");

    let composition = editor.active.as_ref().unwrap();
    assert_eq!(
        composition.tracks.len(),
        tracks_before,
        "pas de piste parasite"
    );
    assert_eq!(
        composition
            .text_clips
            .iter()
            .filter(|clip| clip.track_id == track_id)
            .count(),
        2,
        "les deux calques doivent partager la piste visée"
    );
    assert_eq!(editor.selected_clip_id.as_deref(), Some(second_id.as_str()));
    composition.validate().unwrap();
}

#[test]
fn a_locked_track_never_receives_a_dropped_text_preset() {
    let mut editor = editor_with_composition("Locked track");
    let clip_id = editor
        .drop_text_preset_on_new_track(1_000_000, TextPresetKind::Subtitle)
        .expect("une piste texte doit pouvoir être créée");
    let locked_track_id = editor
        .active
        .as_ref()
        .unwrap()
        .text_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
        .expect("le clip posé existe")
        .track_id
        .clone();
    {
        let composition = editor.active.as_mut().unwrap();
        let track = composition
            .tracks
            .iter_mut()
            .find(|track| track.track_id == locked_track_id)
            .expect("la piste existe");
        track.locked = true;
    }

    let dropped = editor.drop_text_preset_on_track(
        &locked_track_id,
        2_000_000,
        TextPresetKind::AccentBadge,
    );

    let composition = editor.active.as_ref().unwrap();
    if let Some(clip_id) = dropped {
        let clip = composition
            .text_clips
            .iter()
            .find(|clip| clip.clip_id == clip_id)
            .expect("le clip rejeté existe");
        assert_ne!(
            clip.track_id, locked_track_id,
            "une piste verrouillée ne doit accepter aucun calque"
        );
    } else {
        assert!(
            editor.error.is_some(),
            "un refus doit être expliqué à l'utilisateur"
        );
    }
    assert_eq!(
        composition
            .text_clips
            .iter()
            .filter(|clip| clip.track_id == locked_track_id)
            .count(),
        1,
        "la piste verrouillée garde son seul calque d'origine"
    );
}

#[test]
fn rename_chronology_preserves_unsaved_active_edits() {
    let mut editor = CompositionEditorState::default();
    let initial = Composition::blank("project-a", "Montage 1");
    let composition_id = initial.composition_id.clone();
    editor.compositions = vec![initial.clone()];
    editor.active = Some(initial);

    let mut modified = editor.active.clone().unwrap();
    modified.text_clips.push(TextClip {
        clip_id: "unsaved-text".into(),
        track_id: "track-1".into(),
        start_us: 0,
        duration_us: 1_500_000,
        text: "Brouillon".into(),
        font_size_px: 32.0,
        color_hex: "#FFFFFF".into(),
        alignment: TextAlignment::Center,
        x_percent: 50.0,
        y_percent: 50.0,
        bold: false,
        box_style: None,
    });
    editor.active = Some(modified);

    let renamed = editor
        .rename_chronology(&composition_id, "Montage renommé")
        .unwrap();
    assert_eq!(renamed, "Montage renommé");
    let active = editor.active.as_ref().unwrap();
    assert_eq!(active.name, "Montage renommé");
    assert_eq!(active.text_clips.len(), 1);
    assert_eq!(active.text_clips[0].clip_id, "unsaved-text");
    assert_eq!(editor.compositions[0].name, "Montage renommé");
}

#[test]
fn dragging_text_clip_over_same_track_auto_stacks_on_drop_and_trim_clamps_to_neighbor() {
    let mut composition = Composition::blank("project-a", "Auto-stack texte");
    let text_track = composition.add_track().unwrap();
    composition.text_clips.push(TextClip {
        clip_id: "text-1".into(),
        track_id: text_track.clone(),
        start_us: 0,
        duration_us: 2_000_000,
        text: "Premier".into(),
        font_size_px: 36.0,
        color_hex: "#FFFFFF".into(),
        alignment: TextAlignment::Center,
        x_percent: 50.0,
        y_percent: 50.0,
        bold: false,
        box_style: None,
    });
    composition.text_clips.push(TextClip {
        clip_id: "text-2".into(),
        track_id: text_track.clone(),
        start_us: 4_000_000,
        duration_us: 2_000_000,
        text: "Second".into(),
        font_size_px: 36.0,
        color_hex: "#FFFFFF".into(),
        alignment: TextAlignment::Center,
        x_percent: 50.0,
        y_percent: 50.0,
        bold: false,
        box_style: None,
    });

    let mut editor = CompositionEditorState::default();
    editor.active = Some(composition);

    // TrimStart leftward toward text-1 clamps at text-1's end (2_000_000) without overlapping.
    editor.begin_timeline_drag("text-2", TimelineDragMode::TrimStart);
    editor.update_timeline_drag(-3_500_000, None);
    editor.finish_timeline_drag();
    assert!(editor.error.is_none());
    let trimmed = editor
        .active
        .as_ref()
        .unwrap()
        .text_clips
        .iter()
        .find(|clip| clip.clip_id == "text-2")
        .unwrap();
    assert_eq!(trimmed.start_us, 2_000_000);
    assert_eq!(trimmed.duration_us, 4_000_000);
    assert_eq!(trimmed.track_id, text_track);

    // Moving text-2 right onto text-1's interval automatically promotes text-2 to a free lane.
    editor.begin_timeline_drag("text-2", TimelineDragMode::Move);
    editor.update_timeline_drag(-1_500_000, Some(&text_track));
    editor.finish_timeline_drag();
    assert!(editor.error.is_none());
    let moved = editor
        .active
        .as_ref()
        .unwrap()
        .text_clips
        .iter()
        .find(|clip| clip.clip_id == "text-2")
        .unwrap();
    assert_eq!(moved.start_us, 500_000);
    assert_ne!(moved.track_id, text_track);
}
