//! Tests for Lot 3 sequencer operations exposed through TimelineEdit.

use super::*;

fn image_asset(asset_id: &str) -> CompositionAsset {
    CompositionAsset {
        asset_id: asset_id.into(),
        kind: CompositionAssetKind::Image,
        name: format!("{asset_id}.png"),
        path: format!("{asset_id}.png"),
        sha256: "a".repeat(64),
        duration_us: 1_000_000,
        width: 1280,
        height: 720,
        fps_num: 0,
        fps_den: 1,
        waveform_path: None,
        source_path: None,
    }
}

fn composition_with_images() -> Composition {
    let mut composition = Composition::blank("project-a", "Lot 3");
    composition.assets.extend([
        image_asset("image-1"),
        image_asset("image-2"),
        image_asset("image-3"),
    ]);
    composition
}

#[test]
fn image_sequencer_add_update_and_slot_operations_are_atomic() {
    let mut composition = composition_with_images();
    let add: TimelineEdit = serde_json::from_str(
        r#"{"action":"add_image_sequencer","instance_id":"sequencer-a","track_id":"track-1","start_us":1000000,"asset_ids":["image-1","image-2"],"layout":"full_bleed","pacing_mode":"fixed_cadence","cadence_us":500000}"#,
    )
    .unwrap();
    assert_eq!(
        composition.apply_timeline_edit(&add).unwrap().as_deref(),
        Some("sequencer-a")
    );
    let instance = &composition.image_sequencers[0];
    assert_eq!(instance.duration_us, 1_000_000);
    assert_eq!(instance.slots.len(), 2);
    let first_slot_id = instance.slots[0].slot_id.clone();

    let update: TimelineEdit = serde_json::from_str(
        r#"{"action":"update_image_sequencer","instance_id":"sequencer-a","cadence_us":750000}"#,
    )
    .unwrap();
    composition.apply_timeline_edit(&update).unwrap();
    assert_eq!(composition.image_sequencers[0].duration_us, 1_500_000);
    assert!(
        composition.image_sequencers[0]
            .slots
            .iter()
            .all(|slot| slot.duration_us == 750_000)
    );

    let add_slot: TimelineEdit = serde_json::from_str(
        r#"{"action":"edit_image_sequencer_slots","instance_id":"sequencer-a","operation":{"action":"add_slot","asset_id":"image-3","index":1,"duration_us":250000,"label":"Détail"}}"#,
    )
    .unwrap();
    composition.apply_timeline_edit(&add_slot).unwrap();
    let added_slot_id = composition.image_sequencers[0].slots[1].slot_id.clone();
    assert_eq!(composition.image_sequencers[0].duration_us, 1_750_000);

    let reorder: TimelineEdit = serde_json::from_str(&format!(
        r#"{{"action":"edit_image_sequencer_slots","instance_id":"sequencer-a","operation":{{"action":"reorder_slot","slot_id":"{added_slot_id}","index":2}}}}"#
    ))
    .unwrap();
    composition.apply_timeline_edit(&reorder).unwrap();
    assert_eq!(
        composition.image_sequencers[0].slots[2].slot_id,
        added_slot_id
    );

    let set: TimelineEdit = serde_json::from_str(&format!(
        r#"{{"action":"edit_image_sequencer_slots","instance_id":"sequencer-a","operation":{{"action":"set_slot","slot_id":"{added_slot_id}","asset_id":"image-2","duration_us":500000,"label":"Preuve","crop_mode":"contain"}}}}"#
    ))
    .unwrap();
    composition.apply_timeline_edit(&set).unwrap();
    let slot = &composition.image_sequencers[0].slots[2];
    assert_eq!(slot.asset_id.as_deref(), Some("image-2"));
    assert_eq!(slot.duration_us, 500_000);
    assert_eq!(slot.custom_label, "Preuve");
    assert_eq!(slot.crop_mode, SequencerCropMode::Contain);

    let remove: TimelineEdit = serde_json::from_str(&format!(
        r#"{{"action":"edit_image_sequencer_slots","instance_id":"sequencer-a","operation":{{"action":"remove_slot","slot_id":"{first_slot_id}"}}}}"#
    ))
    .unwrap();
    composition.apply_timeline_edit(&remove).unwrap();
    assert_eq!(composition.image_sequencers[0].slots.len(), 2);
    assert_eq!(composition.image_sequencers[0].slots[0].index, 0);
    assert_eq!(composition.image_sequencers[0].slots[1].index, 1);
    composition.validate().unwrap();

    let last_slot_id = composition.image_sequencers[0].slots[0].slot_id.clone();
    let remove_to_one: TimelineEdit = serde_json::from_str(&format!(
        r#"{{"action":"edit_image_sequencer_slots","instance_id":"sequencer-a","operation":{{"action":"remove_slot","slot_id":"{last_slot_id}"}}}}"#
    ))
    .unwrap();
    composition.apply_timeline_edit(&remove_to_one).unwrap();
    assert_eq!(composition.image_sequencers[0].slots.len(), 1);

    let final_slot_id = composition.image_sequencers[0].slots[0].slot_id.clone();
    let remove_last: TimelineEdit = serde_json::from_str(&format!(
        r#"{{"action":"edit_image_sequencer_slots","instance_id":"sequencer-a","operation":{{"action":"remove_slot","slot_id":"{final_slot_id}"}}}}"#
    ))
    .unwrap();
    let before = composition.clone();
    assert!(composition.apply_timeline_edit(&remove_last).is_err());
    assert_eq!(composition, before);
}

#[test]
fn image_sequencer_add_rejects_non_images_and_locked_tracks_without_mutation() {
    let mut composition = composition_with_images();
    composition.tracks[0].locked = true;
    let edit = TimelineEdit::AddImageSequencer {
        instance_id: None,
        track_id: "track-1".into(),
        start_us: 0,
        asset_ids: vec!["image-1".into()],
        layout: None,
        pacing_mode: None,
        cadence_us: None,
        motion_style: None,
        transition_style: None,
        effect_style: None,
        accent_color: None,
    };
    let before = composition.clone();
    assert!(composition.apply_timeline_edit(&edit).is_err());
    assert_eq!(composition, before);

    composition.tracks[0].locked = false;
    composition.assets.push(CompositionAsset {
        asset_id: "video-asset".into(),
        kind: CompositionAssetKind::Video,
        name: "video.mp4".into(),
        path: "video.mp4".into(),
        sha256: "b".repeat(64),
        duration_us: 1_000_000,
        width: 1280,
        height: 720,
        fps_num: 30,
        fps_den: 1,
        waveform_path: None,
        source_path: None,
    });
    let mut invalid_asset_edit = edit;
    if let TimelineEdit::AddImageSequencer { asset_ids, .. } = &mut invalid_asset_edit {
        *asset_ids = vec!["video-asset".into()];
    }
    let before = composition.clone();
    assert!(
        composition
            .apply_timeline_edit(&invalid_asset_edit)
            .is_err()
    );
    assert_eq!(composition, before);
}

#[test]
fn assemble_video_ab_uses_snake_case_options_and_the_existing_assembler() {
    let edit: TimelineEdit = serde_json::from_str(
        r#"{"action":"assemble_video_ab","clip_a_id":"clip-a","clip_b_id":"clip-b","pattern":"crescendo","duration_a_us":1500000,"duration_b_us":1000000,"audio_mode":"keep_audio_a"}"#,
    )
    .unwrap();
    assert!(matches!(
        edit,
        TimelineEdit::AssembleVideoAb {
            pattern: Some(VideoAbPattern::Crescendo),
            audio_mode: Some(VideoAbAudioMode::KeepAudioA),
            ..
        }
    ));
    let serialized = serde_json::to_value(edit).unwrap();
    assert_eq!(serialized["pattern"], "crescendo");
    assert_eq!(serialized["audio_mode"], "keep_audio_a");
}
