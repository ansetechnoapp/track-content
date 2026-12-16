use super::*;

fn test_asset(asset_id: &str, kind: CompositionAssetKind, duration_us: i64) -> CompositionAsset {
    CompositionAsset {
        asset_id: asset_id.into(),
        kind,
        name: format!("{asset_id}.media"),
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
        source_path: None,
    }
}

fn test_text_clip(clip_id: &str) -> TextClip {
    TextClip {
        clip_id: clip_id.into(),
        track_id: "track-1".into(),
        start_us: 0,
        duration_us: 5_000_000,
        text: "Titre".into(),
        font_size_px: 48.0,
        color_hex: "#FFFFFF".into(),
        x_percent: 50.0,
        y_percent: 50.0,
        alignment: TextAlignment::Center,
        bold: false,
        box_style: None,
    }
}

#[test]
fn an_empty_successful_load_creates_a_clean_in_memory_montage() {
    let mut editor = CompositionEditorState::default();
    editor.project_id = "project".into();
    editor.loading = true;
    let (tx, rx) = mpsc::channel();
    editor.load_rx = Some(rx);
    tx.send(CompositionLoadMessage {
        project_id: "project".into(),
        result: Ok(Vec::new()),
    })
    .unwrap();

    editor.poll_workers(&crate::host_window::HostWakeup::noop());

    let active = editor.active.as_ref().unwrap();
    assert_eq!(active.name, "Montage 1");
    assert_eq!(
        active.aspect_ratio,
        Some(CompositionAspectRatio::Landscape16x9)
    );
    assert_eq!(active.fps_num, 30);
    assert_eq!(active.fps_den, 1);
    assert!(!editor.dirty);
    assert!(!editor.saving);
    assert!(editor.auto_blank_ephemeral);
}

#[test]
fn failed_initial_montage_save_keeps_it_active_before_creating_the_next_chronology() {
    let mut editor = CompositionEditorState::default();
    editor.project_id = "project".into();
    let first = Composition::blank("project", "Montage 1");
    let first_id = first.composition_id.clone();
    editor.compositions = vec![first.clone()];
    editor.active = Some(first);
    editor.auto_blank_ephemeral = true;
    editor.saving = true;
    let (tx, rx) = mpsc::channel();
    editor.save_rx = Some(rx);

    assert_eq!(editor.create_new_chronology(), None);
    assert_eq!(editor.compositions.len(), 1);
    assert_eq!(editor.active.as_ref().unwrap().composition_id, first_id);
    assert!(editor.pending_new_chronology_after_save);

    tx.send(CompositionSaveMessage {
        project_id: "project".into(),
        composition_id: first_id.clone(),
        edit_revision: editor.edit_revision,
        result: Err("temporary database error".into()),
    })
    .unwrap();
    editor.poll_workers(&crate::host_window::HostWakeup::noop());

    assert_eq!(editor.compositions.len(), 1);
    assert_eq!(editor.active.as_ref().unwrap().composition_id, first_id);
    assert_eq!(editor.active.as_ref().unwrap().name, "Chronologie 01");
    assert!(editor.dirty);
    assert!(editor.pending_new_chronology_after_save);
    assert!(editor.auto_blank_ephemeral);
    assert!(
        editor
            .error
            .as_deref()
            .is_some_and(|error| error.contains("temporary database error"))
    );
}

#[test]
fn clicking_new_chronology_creates_chronologie_02_shares_project_assets_and_switches_tabs() {
    let mut editor = CompositionEditorState::default();
    editor.project_id = "project".into();
    editor.saving = true;
    let mut first = Composition::blank("project", "Montage principal");
    first.assets.push(test_asset(
        "shared-video",
        CompositionAssetKind::Video,
        12_000_000,
    ));
    first.text_clips.push(test_text_clip("first-title"));
    let first_id = first.composition_id.clone();
    editor.set_active(first, false);

    let second_id = editor.create_new_chronology().unwrap();

    assert_eq!(editor.compositions.len(), 2);
    assert_eq!(editor.compositions[0].composition_id, first_id);
    assert_eq!(editor.compositions[0].name, "Chronologie 01");
    assert_eq!(editor.compositions[1].composition_id, second_id);
    assert!(editor.compositions[1].created_at_ms > editor.compositions[0].created_at_ms);
    assert_eq!(editor.chronology_display_name(&second_id), "Chronologie 02");
    assert_eq!(editor.compositions[1].assets.len(), 1);
    assert_eq!(editor.compositions[1].assets[0].asset_id, "shared-video");
    assert!(editor.compositions[1].video_clips.is_empty());
    assert!(editor.compositions[1].text_clips.is_empty());
    assert_eq!(
        editor
            .active
            .as_ref()
            .map(|active| active.composition_id.as_str()),
        Some(second_id.as_str())
    );

    assert!(editor.select_composition(&first_id));
    assert_eq!(
        editor
            .active
            .as_ref()
            .map(|active| active.composition_id.as_str()),
        Some(first_id.as_str())
    );
    assert!(editor.select_composition(&second_id));
    assert_eq!(
        editor
            .active
            .as_ref()
            .map(|active| active.composition_id.as_str()),
        Some(second_id.as_str())
    );
}

#[test]
fn chronology_rename_duplicate_pin_and_delete_preserve_invariants() {
    let mut editor = CompositionEditorState::default();
    editor.project_id = "project".into();
    editor.saving = true;
    let first = Composition::blank("project", "Chronologie 01");
    let first_id = first.composition_id.clone();
    editor.set_active(first, false);
    let mut second = Composition::blank("project", "Chronologie 02");
    second.text_clips.push(test_text_clip("second-title"));
    let second_id = second.composition_id.clone();
    let third = Composition::blank("project", "Chronologie 03");
    let third_id = third.composition_id.clone();
    let third_created_at_ms = third.created_at_ms;
    editor.compositions.push(second);
    editor.compositions.push(third);

    editor.begin_chronology_rename(&second_id);
    editor.chronology_rename_draft = "Version finale".into();
    assert!(editor.finish_chronology_rename());
    assert_eq!(editor.chronology_display_name(&second_id), "Version finale");

    let duplicate_id = editor.duplicate_chronology(&second_id).unwrap();
    let duplicate = editor
        .compositions
        .iter()
        .find(|composition| composition.composition_id == duplicate_id)
        .unwrap();
    assert_eq!(duplicate.text_clips.len(), 1);
    assert_eq!(duplicate.text_clips[0].clip_id, "second-title");
    assert_eq!(duplicate.revision, 0);
    assert!(duplicate.created_at_ms > third_created_at_ms);

    assert!(editor.set_primary_chronology(&duplicate_id));
    assert_eq!(editor.compositions[0].composition_id, duplicate_id);
    // Store ordering is covered by the SQLite persistence test; keep this
    // model test independent of the background settings worker.
    editor.pending_chronology_order_save = None;
    editor.saving = false;
    assert!(editor.delete_chronology(&duplicate_id));
    assert!(
        !editor
            .compositions
            .iter()
            .any(|composition| composition.composition_id == duplicate_id)
    );
    assert_eq!(
        editor
            .active
            .as_ref()
            .map(|active| active.composition_id.as_str()),
        Some(first_id.as_str())
    );

    assert!(editor.delete_chronology(&second_id));
    assert!(editor.delete_chronology(&third_id));
    assert_eq!(editor.compositions.len(), 1);
    assert!(!editor.delete_chronology(&first_id));
    assert_eq!(editor.compositions.len(), 1);
}

#[test]
fn switching_chronologies_during_a_save_keeps_newer_edits_on_the_previous_tab() {
    let mut editor = CompositionEditorState::default();
    editor.project_id = String::new();
    let mut first = Composition::blank("", "Chronologie 01");
    first.revision = 4;
    first.text_clips.push(test_text_clip("title"));
    let first_id = first.composition_id.clone();
    editor.set_active(first, false);
    let second = Composition::blank("", "Chronologie 02");
    let second_id = second.composition_id.clone();
    editor.compositions.push(second);

    let save_revision = editor.edit_revision;
    let mut saved_snapshot = editor.active.as_ref().unwrap().clone();
    saved_snapshot.revision = 5;
    editor.saving = true;
    editor.saving_revision = Some(save_revision);
    editor.active.as_mut().unwrap().text_clips[0].text = "Modifié pendant la sauvegarde".into();
    editor.mark_changed();
    assert!(editor.select_composition(&second_id));

    let (tx, rx) = mpsc::channel();
    tx.send(CompositionSaveMessage {
        project_id: String::new(),
        composition_id: first_id.clone(),
        edit_revision: save_revision,
        result: Ok(saved_snapshot),
    })
    .unwrap();
    editor.save_rx = Some(rx);
    editor.poll_workers(&crate::host_window::HostWakeup::noop());

    let previous = editor
        .compositions
        .iter()
        .find(|composition| composition.composition_id == first_id)
        .unwrap();
    assert_eq!(previous.revision, 5);
    assert_eq!(previous.text_clips[0].text, "Modifié pendant la sauvegarde");
    assert_eq!(
        editor
            .active
            .as_ref()
            .map(|active| active.composition_id.as_str()),
        Some(second_id.as_str())
    );
}

#[test]
fn blocked_chronology_switch_explains_the_pending_media_operation() {
    let mut editor = CompositionEditorState::default();
    editor.project_id = "project".into();
    let first = Composition::blank("project", "Chronologie 01");
    let first_id = first.composition_id.clone();
    editor.set_active(first, false);
    let second = Composition::blank("project", "Chronologie 02");
    let second_id = second.composition_id.clone();
    editor.compositions.push(second);
    let (_tx, rx) = mpsc::channel();
    editor.import_rx = Some(rx);

    assert!(!editor.select_composition(&second_id));
    assert_eq!(
        editor
            .active
            .as_ref()
            .map(|active| active.composition_id.as_str()),
        Some(first_id.as_str())
    );
    assert!(editor.error.as_deref().unwrap().contains("import"));
}

#[test]
fn chronology_deletes_are_serialized_and_explain_the_pending_operation() {
    let mut editor = CompositionEditorState::default();
    editor.project_id = "project".into();
    let first = Composition::blank("project", "Chronologie 01");
    let first_id = first.composition_id.clone();
    editor.set_active(first, false);
    let mut second = Composition::blank("project", "Chronologie 02");
    second.revision = 1;
    let second_id = second.composition_id.clone();
    editor.compositions.push(second.clone());
    let (_tx, rx) = mpsc::channel();
    editor.chronology_delete_rx.push((1, second, rx));

    assert!(!editor.delete_chronology(&first_id));
    assert!(
        editor
            .error
            .as_deref()
            .unwrap()
            .contains("suppression en cours")
    );
    assert_eq!(editor.compositions.len(), 2);

    assert!(!editor.set_primary_chronology(&second_id));
    assert!(editor.error.as_deref().unwrap().contains("suppression"));
    assert_eq!(editor.compositions[0].composition_id, first_id);
}

#[test]
fn completed_chronology_delete_clears_only_transient_wait_errors() {
    for (initial_error, should_clear) in [
        (CHRONOLOGY_DELETE_PENDING_MESSAGE, true),
        (CHRONOLOGY_REORDER_PENDING_MESSAGE, true),
        ("Une erreur de sauvegarde distincte.", false),
    ] {
        let mut editor = CompositionEditorState::default();
        editor.project_id = "project".into();
        editor.error = Some(initial_error.into());
        let removed = Composition::blank("project", "Chronologie supprimée");
        let (tx, rx) = mpsc::channel();
        tx.send(Ok(())).unwrap();
        editor.chronology_delete_rx.push((0, removed, rx));

        editor.poll_workers(&crate::host_window::HostWakeup::noop());

        assert_eq!(editor.error.is_none(), should_clear);
    }
}

#[test]
fn external_composition_sync_cannot_restore_a_pending_deletion() {
    let mut editor = CompositionEditorState::default();
    editor.project_id = "project".into();
    let first = Composition::blank("project", "Chronologie 01");
    editor.active = Some(first.clone());
    editor.compositions.push(first.clone());
    let removed = Composition::blank("project", "Chronologie 02");
    let (delete_tx, delete_rx) = mpsc::channel();
    editor
        .chronology_delete_rx
        .push((1, removed.clone(), delete_rx));
    let (sync_tx, sync_rx) = mpsc::channel();
    editor.sync_rx = Some(("project".into(), editor.edit_revision, sync_rx));
    sync_tx
        .send(CompositionLoadMessage {
            project_id: "project".into(),
            result: Ok(vec![first, removed.clone()]),
        })
        .unwrap();
    delete_tx.send(Ok(())).unwrap();

    editor.poll_workers(&crate::host_window::HostWakeup::noop());

    assert!(
        !editor
            .compositions
            .iter()
            .any(|item| item.composition_id == removed.composition_id)
    );
    assert!(editor.sync_rx.is_none());
}

#[test]
fn capcut_insertion_separates_video_text_and_audio_onto_dedicated_tracks_without_overlap() {
    let mut composition = Composition::blank("project", "Montage");
    composition.assets = vec![
        test_asset("video", CompositionAssetKind::Video, 2_000_000),
        test_asset("audio", CompositionAssetKind::Audio, 2_000_000),
    ];
    let mut editor = CompositionEditorState::default();
    editor.active = Some(composition);
    editor.playhead_us = 10_000_000;

    assert!(editor.insert_asset_at_playhead("video", None));
    let video_id = editor.selected_clip_id.clone().unwrap();
    let video_track = editor
        .active
        .as_ref()
        .unwrap()
        .clip_timing_on_track(&video_id)
        .unwrap()
        .2
        .to_owned();
    let text_id = editor
        .add_text_preset_clip(TextPresetKind::Default)
        .unwrap();
    let text_track = editor
        .active
        .as_ref()
        .unwrap()
        .text_clips
        .iter()
        .find(|clip| clip.clip_id == text_id)
        .unwrap()
        .track_id
        .clone();
    assert!(editor.insert_asset_at_playhead("audio", Some(AudioClipKind::Music)));
    let audio_id = editor.selected_clip_id.clone().unwrap();
    let composition = editor.active.as_ref().unwrap();
    let audio_track = composition
        .clip_timing_on_track(&audio_id)
        .unwrap()
        .2
        .to_owned();

    assert_ne!(video_track, text_track);
    assert_ne!(video_track, audio_track);
    assert_ne!(text_track, audio_track);
    assert_eq!(
        track_content_role(composition, &video_track),
        TrackContentRole::Visual
    );
    assert_eq!(
        track_content_role(composition, &text_track),
        TrackContentRole::Text
    );
    assert_eq!(
        track_content_role(composition, &audio_track),
        TrackContentRole::Audio
    );
    assert_eq!(composition.video_clips[0].start_us, 10_000_000);
    assert_eq!(
        composition
            .text_clips
            .iter()
            .find(|clip| clip.clip_id == text_id)
            .unwrap()
            .start_us,
        10_000_000
    );
    assert_eq!(composition.audio_clips[0].start_us, 10_000_000);
    for track in &composition.tracks {
        let mut blockers = track_all_clip_blockers(composition, &track.track_id);
        blockers.sort_unstable();
        assert!(blockers.windows(2).all(|pair| pair[0].1 <= pair[1].0));
    }
    composition.validate().unwrap();
}

#[test]
fn locked_selected_track_does_not_block_media_import_or_default_text_addition() {
    let mut composition = Composition::blank("project", "Montage");
    composition.tracks[0].locked = true;
    composition
        .assets
        .push(test_asset("video", CompositionAssetKind::Video, 2_000_000));
    let mut editor = CompositionEditorState::default();
    editor.active = Some(composition);
    editor.selected_track_id = Some("track-1".into());
    editor.playhead_us = 4_000_000;
    assert!(editor.can_add_text_clip());

    let text_id = editor
        .add_text_preset_clip(TextPresetKind::Default)
        .unwrap();
    let text_track = editor
        .active
        .as_ref()
        .unwrap()
        .text_clips
        .iter()
        .find(|clip| clip.clip_id == text_id)
        .unwrap()
        .track_id
        .clone();
    assert_ne!(text_track, "track-1");
    assert_eq!(
        track_content_role(editor.active.as_ref().unwrap(), &text_track),
        TrackContentRole::Text
    );

    assert!(editor.insert_asset_at_playhead("video", None));
    let video_id = editor.selected_clip_id.clone().unwrap();
    let video_track = editor
        .active
        .as_ref()
        .unwrap()
        .clip_timing_on_track(&video_id)
        .unwrap()
        .2
        .to_owned();
    assert_ne!(video_track, "track-1");
    assert_ne!(video_track, text_track);
    assert_eq!(
        track_content_role(editor.active.as_ref().unwrap(), &video_track),
        TrackContentRole::Visual
    );

    let dropped_text_id = editor
        .drop_text_preset_on_new_track(8_000_000, TextPresetKind::Default)
        .unwrap();
    let dropped_text = editor
        .active
        .as_ref()
        .unwrap()
        .text_clips
        .iter()
        .find(|clip| clip.clip_id == dropped_text_id)
        .unwrap();
    assert_eq!(dropped_text.start_us, 8_000_000);
    assert_ne!(dropped_text.track_id, "track-1");
    assert_eq!(
        editor.selected_clip_id.as_deref(),
        Some(dropped_text_id.as_str())
    );
    assert_eq!(
        editor.selected_track_id.as_deref(),
        Some(dropped_text.track_id.as_str())
    );
    editor.active.as_ref().unwrap().validate().unwrap();
}

#[test]
fn track_actions_insert_tracks_immediately_above_and_below_the_reference() {
    let mut editor = CompositionEditorState::default();
    editor.active = Some(Composition::blank("project", "Montage"));

    let above = editor.insert_track_relative("track-1", true).unwrap();
    let below = editor.insert_track_relative("track-1", false).unwrap();
    let tracks = &editor.active.as_ref().unwrap().tracks;
    let above_index = tracks
        .iter()
        .position(|track| track.track_id == above)
        .unwrap();
    let reference_index = tracks
        .iter()
        .position(|track| track.track_id == "track-1")
        .unwrap();
    let below_index = tracks
        .iter()
        .position(|track| track.track_id == below)
        .unwrap();
    assert_eq!(above_index + 1, reference_index);
    assert_eq!(below_index, reference_index + 1);
}
