use super::*;
use crate::editing_studio::image_sequencer::{
    ImageSequencerInstance, SequencerPacingMode, SequencerSlot,
};
use crate::editing_studio::{
    AnimationProperty, AudioAnchor, AudioAnchorKind, AudioClipKind, AudioTreatment,
    CompositionAsset, CompositionAssetKind, CompositionKeyframe, CompositionTrack,
    KeyframeInterpolation, PassageReviewState, TextAlignment, TextAudioEdit, TextPassage,
    TimingSource, frame_to_us,
};

fn sample_composition() -> Composition {
    let mut composition = Composition::blank("project-a", "Timeline de test");
    composition.assets = vec![
        CompositionAsset {
            asset_id: "video-asset".into(),
            kind: CompositionAssetKind::Video,
            name: "source.mp4".into(),
            path: "source.mp4".into(),
            sha256: "0".repeat(64),
            duration_us: 20_000_000,
            width: 1920,
            height: 1080,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
            source_path: None,
        },
        CompositionAsset {
            asset_id: "audio-asset".into(),
            kind: CompositionAssetKind::Audio,
            name: "voice.wav".into(),
            path: "voice.wav".into(),
            sha256: "1".repeat(64),
            duration_us: 20_000_000,
            width: 0,
            height: 0,
            fps_num: 0,
            fps_den: 1,
            waveform_path: None,
            source_path: None,
        },
    ];
    composition.video_clips.push(VideoClip {
        clip_id: "video-a".into(),
        asset_id: "video-asset".into(),
        track_id: "track-1".into(),
        start_us: 2_000_000,
        source_in_us: 5_000_000,
        duration_us: 4_000_000,
    });
    composition.audio_clips.push(AudioClip {
        clip_id: "audio-a".into(),
        asset_id: "audio-asset".into(),
        track_id: "track-1".into(),
        kind: AudioClipKind::Voiceover,
        start_us: 7_000_000,
        source_in_us: 1_000_000,
        duration_us: 2_000_000,
        gain: 1.0,
        fade_in_us: 250_000,
        fade_out_us: 250_000,
        narration_text: String::new(),
        voiceover_generation: None,
    });
    composition.text_clips.push(TextClip {
        clip_id: "text-a".into(),
        track_id: "track-1".into(),
        start_us: 9_000_000,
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
    composition
}

fn video_ab_composition(duration_a_us: i64, duration_b_us: i64) -> Composition {
    let mut composition = sample_composition();
    // These tests exercise path availability only; the assembly never decodes media.
    let fixture_media_path = std::env::current_exe()
        .expect("le binaire de test est accessible")
        .to_string_lossy()
        .into_owned();
    let source_in_a_us = composition.video_clips[0].source_in_us;
    let source_duration_a_us =
        source_in_a_us.saturating_add(scale_video_time_us(duration_a_us, 1.5));
    composition
        .assets
        .iter_mut()
        .find(|asset| asset.asset_id == "video-asset")
        .unwrap()
        .path = fixture_media_path.clone();
    composition
        .assets
        .iter_mut()
        .find(|asset| asset.asset_id == "video-asset")
        .unwrap()
        .duration_us = source_duration_a_us.max(20_000_000);
    composition.tracks.extend([
        CompositionTrack {
            track_id: "track-audio".into(),
            name: "Audio indépendant".into(),
            locked: false,
            visible: true,
            muted: false,
        },
        CompositionTrack {
            track_id: "track-text".into(),
            name: "Texte indépendant".into(),
            locked: false,
            visible: true,
            muted: false,
        },
    ]);
    composition.audio_clips[0].track_id = "track-audio".into();
    composition.text_clips[0].track_id = "track-text".into();
    composition.video_clips[0].duration_us = duration_a_us;
    composition.assets.push(CompositionAsset {
        asset_id: "video-asset-b".into(),
        kind: CompositionAssetKind::Video,
        name: "source-b.mp4".into(),
        path: fixture_media_path,
        sha256: "2".repeat(64),
        duration_us: 1_000_000_i64
            .saturating_add(scale_video_time_us(duration_b_us, 0.5))
            .max(20_000_000),
        width: 1920,
        height: 1080,
        fps_num: 30,
        fps_den: 1,
        waveform_path: None,
        source_path: None,
    });
    let clip_b_start_us = composition.video_clips[0]
        .start_us
        .saturating_add(duration_a_us);
    composition.video_clips.push(VideoClip {
        clip_id: "video-b".into(),
        asset_id: "video-asset-b".into(),
        track_id: "track-1".into(),
        start_us: clip_b_start_us,
        source_in_us: 1_000_000,
        duration_us: duration_b_us,
    });
    composition
        .video_playback_rates
        .insert("video-a".into(), 1.5);
    composition
        .video_playback_rates
        .insert("video-b".into(), 0.5);
    composition
        .create_sequence("sequence-ab", "Séquence A/B")
        .unwrap();
    composition
        .add_clip_to_sequence("sequence-ab", "video-a")
        .unwrap();
    composition
        .add_clip_to_sequence("sequence-ab", "video-b")
        .unwrap();
    composition.validate().unwrap();
    composition
}

fn add_test_sequencer(
    composition: &mut Composition,
    instance_id: &str,
    mode: SequencerPacingMode,
    start_us: i64,
    durations: &[i64],
    asset_id: Option<&str>,
) {
    let slots = durations
        .iter()
        .enumerate()
        .map(|(index, duration_us)| {
            SequencerSlot::new(
                format!("{instance_id}-slot-{index}"),
                index,
                asset_id.map(str::to_owned),
                *duration_us,
            )
        })
        .collect::<Vec<_>>();
    let duration_us = durations.iter().sum();
    let mut instance =
        ImageSequencerInstance::new(instance_id, "track-1", start_us, duration_us, slots);
    instance.pacing_mode = mode;
    composition.add_image_sequencer(instance).unwrap();
}

fn add_test_image_asset(composition: &mut Composition) {
    composition.assets.push(CompositionAsset {
        asset_id: "sequencer-image".into(),
        kind: CompositionAssetKind::Image,
        name: "still.png".into(),
        path: "still.png".into(),
        sha256: "3".repeat(64),
        duration_us: 1_000_000,
        width: 1280,
        height: 720,
        fps_num: 0,
        fps_den: 1,
        waveform_path: None,
        source_path: None,
    });
}

#[test]
fn ripple_edit_with_sequencer_is_rejected_atomically() {
    let mut composition = sample_composition();
    add_test_sequencer(
        &mut composition,
        "sequencer-a",
        SequencerPacingMode::FixedCadence,
        12_000_000,
        &[500_000, 500_000],
        None,
    );
    let before = composition.clone();
    let result = composition.apply_timeline_edit(&TimelineEdit::Delete {
        clip_id: "video-a".into(),
        ripple: true,
    });
    assert!(result.unwrap_err().contains("ripple"));
    assert_eq!(composition, before);
}

#[test]
fn image_sequencer_boundary_moves_only_between_adjacent_slots() {
    let mut composition = sample_composition();
    add_test_image_asset(&mut composition);
    add_test_sequencer(
        &mut composition,
        "sequencer-a",
        SequencerPacingMode::FixedCadence,
        12_000_000,
        &[500_000, 500_000, 500_000],
        Some("sequencer-image"),
    );
    let assets_before = composition.assets.clone();

    composition
        .apply_timeline_edit(&TimelineEdit::MoveImageSequencerBoundary {
            instance_id: "sequencer-a".into(),
            left_slot_id: "sequencer-a-slot-0".into(),
            right_slot_id: "sequencer-a-slot-1".into(),
            boundary_us: 12_700_000,
        })
        .unwrap();

    let instance = &composition.image_sequencers[0];
    assert_eq!(instance.slots[0].duration_us, 700_000);
    assert_eq!(instance.slots[1].duration_us, 300_000);
    assert_eq!(instance.slots[2].duration_us, 500_000);
    assert!(instance.slots[0].manual_timing && instance.slots[1].manual_timing);
    assert_eq!(
        instance
            .slots
            .iter()
            .map(|slot| slot.duration_us)
            .sum::<i64>(),
        1_500_000
    );
    assert_eq!(
        instance
            .slots
            .iter()
            .map(|slot| slot.asset_id.as_deref())
            .collect::<Vec<_>>(),
        [Some("sequencer-image"); 3]
    );
    assert_eq!(composition.assets, assets_before);

    let before_invalid_edit = composition.clone();
    let error = composition
        .apply_timeline_edit(&TimelineEdit::MoveImageSequencerBoundary {
            instance_id: "sequencer-a".into(),
            left_slot_id: "sequencer-a-slot-0".into(),
            right_slot_id: "sequencer-a-slot-2".into(),
            boundary_us: 12_800_000,
        })
        .unwrap_err();
    assert!(error.contains("adjacents"));
    assert_eq!(composition, before_invalid_edit);
}

#[test]
fn image_sequencer_move_transfer_and_delete_preserve_assets() {
    let mut composition = sample_composition();
    add_test_image_asset(&mut composition);
    composition.tracks.push(CompositionTrack {
        track_id: "track-2".into(),
        name: "Images".into(),
        locked: false,
        visible: true,
        muted: false,
    });
    add_test_sequencer(
        &mut composition,
        "sequencer-a",
        SequencerPacingMode::EqualDuration,
        12_000_000,
        &[500_000, 500_000],
        Some("sequencer-image"),
    );
    let assets_before = composition.assets.clone();
    let slots_before = composition.image_sequencers[0].slots.clone();

    composition
        .apply_timeline_edit(&TimelineEdit::Move {
            clip_id: "sequencer-a".into(),
            start_us: 14_000_000,
        })
        .unwrap();
    composition
        .apply_timeline_edit(&TimelineEdit::SetClipTrack {
            clip_id: "sequencer-a".into(),
            track_id: "track-2".into(),
        })
        .unwrap();
    assert_eq!(composition.image_sequencers[0].start_us, 14_000_000);
    assert_eq!(composition.image_sequencers[0].track_id, "track-2");
    assert_eq!(composition.image_sequencers[0].slots, slots_before);

    let before_ripple = composition.clone();
    assert!(
        composition
            .apply_timeline_edit(&TimelineEdit::Delete {
                clip_id: "sequencer-a".into(),
                ripple: true,
            })
            .unwrap_err()
            .contains("ripple")
    );
    assert_eq!(composition, before_ripple);

    composition
        .apply_timeline_edit(&TimelineEdit::Delete {
            clip_id: "sequencer-a".into(),
            ripple: false,
        })
        .unwrap();
    assert!(composition.image_sequencers.is_empty());
    assert_eq!(composition.assets, assets_before);
}

#[test]
fn image_sequencer_trim_respects_equal_marker_and_voice_sync() {
    let mut composition = sample_composition();
    add_test_sequencer(
        &mut composition,
        "equal-sequencer",
        SequencerPacingMode::EqualDuration,
        12_000_000,
        &[500_000, 500_000, 500_000],
        None,
    );
    composition.image_sequencers[0].slots[0].manual_timing = true;
    composition
        .apply_timeline_edit(&TimelineEdit::Trim {
            clip_id: "equal-sequencer".into(),
            source_in_us: 0,
            duration_us: 1_200_000,
        })
        .unwrap();
    let equal = &composition.image_sequencers[0];
    assert_eq!(equal.slots[0].duration_us, 500_000);
    assert_eq!(
        equal.slots.iter().map(|slot| slot.duration_us).sum::<i64>(),
        1_200_000
    );
    let before_impossible_trim = composition.clone();
    assert!(
        composition
            .apply_timeline_edit(&TimelineEdit::Trim {
                clip_id: "equal-sequencer".into(),
                source_in_us: 0,
                duration_us: 400_000,
            })
            .is_err()
    );
    assert_eq!(composition, before_impossible_trim);

    add_test_sequencer(
        &mut composition,
        "marker-sequencer",
        SequencerPacingMode::MarkerSync,
        20_000_000,
        &[500_000, 500_000, 500_000],
        None,
    );
    composition
        .timeline_markers
        .push(super::super::composition::TimelineMarker {
            marker_id: "sync-marker".into(),
            time_us: 20_600_000,
            label: "Repère".into(),
        });
    composition
        .apply_timeline_edit(&TimelineEdit::Trim {
            clip_id: "marker-sequencer".into(),
            source_in_us: 0,
            duration_us: 1_600_000,
        })
        .unwrap();
    assert_eq!(
        composition.image_sequencers[1].slots[0].duration_us,
        600_000
    );
    assert_eq!(
        composition.image_sequencers[1].slots[1..]
            .iter()
            .map(|slot| slot.duration_us)
            .sum::<i64>(),
        1_000_000
    );

    add_test_sequencer(
        &mut composition,
        "voice-sequencer",
        SequencerPacingMode::VoiceSync,
        30_000_000,
        &[500_000, 500_000, 500_000],
        None,
    );
    composition
        .apply_timeline_edit(&TimelineEdit::Trim {
            clip_id: "voice-sequencer".into(),
            source_in_us: 0,
            duration_us: 1_400_000,
        })
        .unwrap();
    assert_eq!(composition.image_sequencers[2].duration_us, 1_400_000);
    assert_eq!(
        composition.image_sequencers[2].slots[2].duration_us,
        400_000
    );
    assert!(composition.image_sequencers[2].slots[2].manual_timing);

    add_test_sequencer(
        &mut composition,
        "manual-voice-sequencer",
        SequencerPacingMode::VoiceSync,
        32_000_000,
        &[500_000, 500_000],
        None,
    );
    for slot in &mut composition.image_sequencers[3].slots {
        slot.manual_timing = true;
    }
    composition
        .apply_timeline_edit(&TimelineEdit::Trim {
            clip_id: "manual-voice-sequencer".into(),
            source_in_us: 0,
            duration_us: 900_000,
        })
        .unwrap();
    assert_eq!(composition.image_sequencers[3].duration_us, 900_000);
    assert_eq!(
        composition.image_sequencers[3].slots[1].duration_us,
        400_000
    );
    assert!(composition.image_sequencers[3].slots[1].manual_timing);
}

#[test]
fn image_sequencer_left_trim_preserves_the_exit_and_inner_slot_boundaries() {
    let mut composition = sample_composition();
    add_test_sequencer(
        &mut composition,
        "left-trim-sequencer",
        SequencerPacingMode::VoiceSync,
        12_000_000,
        &[500_000, 500_000, 500_000],
        None,
    );

    composition
        .apply_timeline_edit(&TimelineEdit::SetBounds {
            clip_id: "left-trim-sequencer".into(),
            start_us: 12_200_000,
            source_in_us: 0,
            duration_us: 1_300_000,
        })
        .unwrap();

    let instance = &composition.image_sequencers[0];
    assert_eq!(instance.start_us, 12_200_000);
    assert_eq!(instance.duration_us, 1_300_000);
    assert_eq!(
        instance
            .slots
            .iter()
            .map(|slot| slot.duration_us)
            .collect::<Vec<_>>(),
        [300_000, 500_000, 500_000]
    );
    assert!(instance.slots[0].manual_timing);

    let before_invalid_trim = composition.clone();
    assert!(
        composition
            .apply_timeline_edit(&TimelineEdit::SetBounds {
                clip_id: "left-trim-sequencer".into(),
                start_us: 12_400_000,
                source_in_us: 0,
                duration_us: 1_300_000,
            })
            .unwrap_err()
            .contains("point de sortie")
    );
    assert_eq!(composition, before_invalid_trim);
}

#[test]
fn fixed_cadence_trim_preserves_manual_slots() {
    let mut composition = sample_composition();
    add_test_sequencer(
        &mut composition,
        "fixed-sequencer",
        SequencerPacingMode::FixedCadence,
        12_000_000,
        &[500_000, 500_000, 500_000],
        None,
    );
    composition.image_sequencers[0].slots[0].manual_timing = true;
    composition.image_sequencers[0].slots[2].manual_timing = true;
    composition
        .apply_timeline_edit(&TimelineEdit::Trim {
            clip_id: "fixed-sequencer".into(),
            source_in_us: 0,
            duration_us: 1_700_000,
        })
        .unwrap();
    let slots = &composition.image_sequencers[0].slots;
    assert_eq!(slots[0].duration_us, 500_000);
    assert_eq!(slots[1].duration_us, 700_000);
    assert_eq!(slots[2].duration_us, 500_000);

    let before = composition.clone();
    assert!(
        composition
            .apply_timeline_edit(&TimelineEdit::Trim {
                clip_id: "fixed-sequencer".into(),
                source_in_us: 0,
                duration_us: 1_200_000,
            })
            .is_err()
    );
    assert_eq!(composition, before);
}

#[test]
fn fixed_cadence_trim_changes_suffix_without_dropping_slots_or_assets() {
    let mut composition = sample_composition();
    add_test_image_asset(&mut composition);
    add_test_sequencer(
        &mut composition,
        "fixed-sequencer",
        SequencerPacingMode::FixedCadence,
        12_000_000,
        &[500_000, 500_000, 500_000],
        Some("sequencer-image"),
    );

    composition
        .apply_timeline_edit(&TimelineEdit::Trim {
            clip_id: "fixed-sequencer".into(),
            source_in_us: 0,
            duration_us: 1_700_000,
        })
        .unwrap();
    assert_eq!(
        composition.image_sequencers[0].slots[2].duration_us,
        700_000
    );
    assert!(composition.image_sequencers[0].slots[2].manual_timing);

    composition
        .apply_timeline_edit(&TimelineEdit::Trim {
            clip_id: "fixed-sequencer".into(),
            source_in_us: 0,
            duration_us: 800_000,
        })
        .unwrap();
    let slots = &composition.image_sequencers[0].slots;
    assert_eq!(slots.len(), 3);
    assert_eq!(
        slots.iter().map(|slot| slot.duration_us).sum::<i64>(),
        800_000
    );
    assert!(slots.iter().all(|slot| slot.duration_us > 0));
    assert_eq!(slots[2].duration_us, 700_000);
    assert!(slots[2].manual_timing);
    assert_eq!(slots[0].duration_us + slots[1].duration_us, 100_000);
    assert!(
        slots
            .iter()
            .all(|slot| slot.asset_id.as_deref() == Some("sequencer-image"))
    );

    let before_insufficient_auto_trim = composition.clone();
    let error = composition
        .apply_timeline_edit(&TimelineEdit::Trim {
            clip_id: "fixed-sequencer".into(),
            source_in_us: 0,
            duration_us: 700_001,
        })
        .unwrap_err();
    assert!(error.contains("slots manuels"));
    assert_eq!(composition, before_insufficient_auto_trim);
}

#[test]
fn sequence_add_appends_and_reorder_reflows_without_changing_source_or_keys() {
    let mut composition = sample_composition();
    composition.tracks.extend([
        CompositionTrack {
            track_id: "track-audio".into(),
            name: "Audio overlay".into(),
            locked: false,
            visible: true,
            muted: false,
        },
        CompositionTrack {
            track_id: "track-graphics".into(),
            name: "Graphics overlay".into(),
            locked: false,
            visible: true,
            muted: false,
        },
    ]);
    composition.audio_clips[0].track_id = "track-audio".into();
    composition.text_clips[0].track_id = "track-graphics".into();
    composition.video_clips.push(VideoClip {
        clip_id: "video-b".into(),
        asset_id: "video-asset".into(),
        track_id: "track-1".into(),
        start_us: 12_000_000,
        source_in_us: 10_000_000,
        duration_us: 3_000_000,
    });
    composition.keyframes.push(CompositionKeyframe {
        keyframe_id: "key-a".into(),
        clip_id: "video-a".into(),
        property: AnimationProperty::Opacity,
        frame: 3,
        value: 0.5,
        interpolation: KeyframeInterpolation::CubicBezier {
            x1: 0.2,
            y1: 0.0,
            x2: 0.8,
            y2: 1.0,
        },
    });
    composition.text_audio.passages.push(TextPassage {
        passage_id: "passage-a".into(),
        text: "Titre lié".into(),
        script_start_char: None,
        script_end_char: None,
        start_us: 2_100_000,
        end_us: 2_500_000,
        timing_source: TimingSource::Imported,
        intent: "Rester lié au plan".into(),
        accents: vec![],
        placement_notes: String::new(),
        review_state: PassageReviewState::Reviewed,
        linked_clip_ids: vec!["video-a".into()],
        source_clip_ids: Vec::new(),
        tokens: vec![],
        source_outdated: false,
        timeline_outdated: false,
        timeline_changed_clip_ids: vec![],
    });
    let source_clips = composition.video_clips.clone();
    let source_keyframes = composition.keyframes.clone();
    let audio_overlay = composition.audio_clips[0].clone();
    let text_overlay = composition.text_clips[0].clone();
    let passage_before = composition.text_audio.passages[0].clone();

    composition
        .create_sequence("sequence-a", "Séquence principale")
        .unwrap();
    composition
        .add_clip_to_sequence("sequence-a", "video-a")
        .unwrap();
    composition
        .add_clip_to_sequence("sequence-a", "video-b")
        .unwrap();
    composition
        .reorder_sequence_clip("sequence-a", "video-b", 0)
        .unwrap();

    assert_eq!(composition.sequences[0].clip_ids, ["video-b", "video-a"]);
    let video_b = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == "video-b")
        .unwrap();
    let video_a = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == "video-a")
        .unwrap();
    assert_eq!(video_b.start_us, 2_000_000);
    assert_eq!(video_a.start_us, 5_000_000);
    assert_eq!(
        composition
            .video_clips
            .iter()
            .map(|clip| (
                clip.clip_id.as_str(),
                clip.source_in_us,
                clip.duration_us,
                clip.track_id.as_str(),
            ))
            .collect::<Vec<_>>(),
        source_clips
            .iter()
            .map(|clip| (
                clip.clip_id.as_str(),
                clip.source_in_us,
                clip.duration_us,
                clip.track_id.as_str(),
            ))
            .collect::<Vec<_>>()
    );
    assert_eq!(composition.keyframes, source_keyframes);
    assert_eq!(composition.audio_clips[0], audio_overlay);
    assert_eq!(composition.text_clips[0], text_overlay);
    let passage = &composition.text_audio.passages[0];
    assert_eq!(passage.linked_clip_ids, passage_before.linked_clip_ids);
    assert!(passage.timeline_outdated);
    assert_eq!(passage.review_state, PassageReviewState::NeedsReview);
    assert_eq!(passage.timeline_changed_clip_ids, ["video-a"]);
}

#[test]
fn sequence_add_rejects_collisions_and_reorder_moves_a_linked_overlay() {
    let mut composition = sample_composition();
    composition.tracks.push(CompositionTrack {
        track_id: "track-2".into(),
        name: "Habillage".into(),
        locked: false,
        visible: true,
        muted: false,
    });
    composition.text_clips[0].track_id = "track-2".into();
    composition.text_clips[0].start_us = 2_000_000;
    composition.video_clips.push(VideoClip {
        clip_id: "video-b".into(),
        asset_id: "video-asset".into(),
        track_id: "track-1".into(),
        start_us: 12_000_000,
        source_in_us: 10_000_000,
        duration_us: 2_000_000,
    });
    composition
        .create_sequence("sequence-a", "Séquence principale")
        .unwrap();
    let before_duplicate_sequence = composition.clone();
    assert!(
        composition
            .create_sequence("sequence-a", "Doublon")
            .is_err()
    );
    assert_eq!(composition, before_duplicate_sequence);
    composition
        .add_clip_to_sequence("sequence-a", "video-a")
        .unwrap();

    let before_duplicate_member = composition.clone();
    assert!(
        composition
            .add_clip_to_sequence("sequence-a", "video-a")
            .is_err()
    );
    assert_eq!(composition, before_duplicate_member);

    let before_nonmember_reorder = composition.clone();
    assert!(
        composition
            .reorder_sequence_clip("sequence-a", "audio-a", 0)
            .is_err()
    );
    assert_eq!(composition, before_nonmember_reorder);

    let before_collision = composition.clone();
    assert!(
        composition
            .add_clip_to_sequence("sequence-a", "video-b")
            .is_err()
    );
    assert_eq!(composition, before_collision);

    composition.video_clips[1].duration_us = 1_000_000;
    composition.link_clips("video-a", "text-a").unwrap();
    composition
        .add_clip_to_sequence("sequence-a", "video-b")
        .unwrap();
    composition
        .reorder_sequence_clip("sequence-a", "video-b", 0)
        .unwrap();
    assert_eq!(composition.video_clips[0].start_us, 3_000_000);
    assert_eq!(composition.text_clips[0].track_id, "track-2");
    assert_eq!(composition.text_clips[0].start_us, 3_000_000);
    assert_eq!(composition.audio_clips[0].start_us, 7_000_000);

    let before_direct_move = composition.clone();
    assert!(
        composition
            .apply_timeline_edit(&TimelineEdit::Move {
                clip_id: "text-a".into(),
                start_us: 5_000_000,
            })
            .is_err()
    );
    assert_eq!(composition, before_direct_move);

    composition
        .apply_timeline_edit(&TimelineEdit::Delete {
            clip_id: "video-a".into(),
            ripple: true,
        })
        .unwrap();
    assert_eq!(composition.sequences[0].clip_ids, ["video-b"]);
    assert_eq!(composition.text_clips[0].start_us, 3_000_000);
    assert!(composition.linked_clip_group("text-a").is_none());
}

#[test]
fn moving_a_sequence_member_changes_track_and_preserves_linked_offsets() {
    let mut composition = sample_composition();
    composition.tracks.extend([
        CompositionTrack {
            track_id: "track-video-2".into(),
            name: "Vidéo 2".into(),
            locked: false,
            visible: true,
            muted: false,
        },
        CompositionTrack {
            track_id: "track-audio".into(),
            name: "Audio".into(),
            locked: false,
            visible: true,
            muted: false,
        },
        CompositionTrack {
            track_id: "track-text".into(),
            name: "Texte".into(),
            locked: false,
            visible: true,
            muted: false,
        },
    ]);
    composition.audio_clips[0].track_id = "track-audio".into();
    composition.text_clips[0].track_id = "track-text".into();
    composition.video_clips.push(VideoClip {
        clip_id: "video-b".into(),
        asset_id: "video-asset".into(),
        track_id: "track-1".into(),
        start_us: 12_000_000,
        source_in_us: 10_000_000,
        duration_us: 3_000_000,
    });
    composition
        .create_sequence("sequence-a", "Séquence principale")
        .unwrap();
    composition
        .add_clip_to_sequence("sequence-a", "video-a")
        .unwrap();
    composition
        .add_clip_to_sequence("sequence-a", "video-b")
        .unwrap();
    composition.link_clips("video-a", "text-a").unwrap();

    composition
        .move_sequence_clip_to("sequence-a", "video-b", 1, "track-video-2", 13_000_000)
        .unwrap();

    let video_a = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == "video-a")
        .unwrap();
    let video_b = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == "video-b")
        .unwrap();
    assert_eq!(video_a.start_us, 9_000_000);
    assert_eq!(video_b.start_us, 13_000_000);
    assert_eq!(video_b.track_id, "track-video-2");
    assert_eq!(composition.text_clips[0].start_us, 16_000_000);
    assert_eq!(composition.text_clips[0].track_id, "track-text");
    assert_eq!(composition.audio_clips[0].start_us, 7_000_000);
    composition.validate().unwrap();
}

#[test]
fn a_single_member_sequence_can_move_on_the_timeline() {
    let mut composition = Composition::blank("project", "Séquence seule");
    composition.tracks.push(CompositionTrack {
        track_id: "track-2".into(),
        name: "Piste 2".into(),
        locked: false,
        visible: true,
        muted: false,
    });
    composition.text_clips.push(TextClip {
        clip_id: "title".into(),
        track_id: "track-1".into(),
        start_us: 2_000_000,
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
    composition
        .create_sequence("sequence", "Séquence seule")
        .unwrap();
    composition
        .add_clip_to_sequence("sequence", "title")
        .unwrap();

    composition
        .move_sequence_clip_to("sequence", "title", 0, "track-2", 5_000_000)
        .unwrap();

    assert_eq!(composition.text_clips[0].start_us, 5_000_000);
    assert_eq!(composition.text_clips[0].track_id, "track-2");
    composition.validate().unwrap();
}

#[test]
fn failed_sequence_moves_leave_the_composition_unchanged() {
    let mut composition = sample_composition();
    composition.tracks.extend([
        CompositionTrack {
            track_id: "track-video-2".into(),
            name: "Vidéo 2".into(),
            locked: false,
            visible: true,
            muted: false,
        },
        CompositionTrack {
            track_id: "track-locked".into(),
            name: "Verrouillée".into(),
            locked: true,
            visible: true,
            muted: false,
        },
        CompositionTrack {
            track_id: "track-audio".into(),
            name: "Audio".into(),
            locked: false,
            visible: true,
            muted: false,
        },
        CompositionTrack {
            track_id: "track-text".into(),
            name: "Texte".into(),
            locked: false,
            visible: true,
            muted: false,
        },
    ]);
    composition.audio_clips[0].track_id = "track-audio".into();
    composition.text_clips[0].track_id = "track-text".into();
    composition.video_clips.push(VideoClip {
        clip_id: "video-b".into(),
        asset_id: "video-asset".into(),
        track_id: "track-1".into(),
        start_us: 12_000_000,
        source_in_us: 10_000_000,
        duration_us: 3_000_000,
    });
    composition.video_clips.push(VideoClip {
        clip_id: "video-collision".into(),
        asset_id: "video-asset".into(),
        track_id: "track-video-2".into(),
        start_us: 13_000_000,
        source_in_us: 0,
        duration_us: 1_000_000,
    });
    composition
        .create_sequence("sequence-a", "Séquence principale")
        .unwrap();
    composition
        .add_clip_to_sequence("sequence-a", "video-a")
        .unwrap();
    composition
        .add_clip_to_sequence("sequence-a", "video-b")
        .unwrap();

    let before_locked_target = composition.clone();
    assert!(
        composition
            .move_sequence_clip("sequence-a", "video-b", 1, "track-locked")
            .is_err()
    );
    assert_eq!(composition, before_locked_target);

    let before_collision = composition.clone();
    assert!(
        composition
            .move_sequence_clip_to("sequence-a", "video-b", 1, "track-video-2", 13_000_000)
            .is_err()
    );
    assert_eq!(composition, before_collision);

    let before_out_of_bounds = composition.clone();
    assert!(
        composition
            .move_sequence_clip_to("sequence-a", "video-a", 0, "track-1", -1)
            .is_err()
    );
    assert_eq!(composition, before_out_of_bounds);

    composition
        .tracks
        .iter_mut()
        .find(|track| track.track_id == "track-1")
        .unwrap()
        .locked = true;
    let before_locked_source = composition.clone();
    assert!(
        composition
            .move_sequence_clip("sequence-a", "video-b", 1, "track-video-2")
            .is_err()
    );
    assert_eq!(composition, before_locked_source);
}

#[test]
fn sequence_reorder_keeps_unchanged_locked_members_and_links_in_place() {
    let mut composition = sample_composition();
    composition.tracks.extend([
        CompositionTrack {
            track_id: "track-a".into(),
            name: "Piste A".into(),
            locked: false,
            visible: true,
            muted: false,
        },
        CompositionTrack {
            track_id: "track-b".into(),
            name: "Piste B".into(),
            locked: false,
            visible: true,
            muted: false,
        },
        CompositionTrack {
            track_id: "track-overlay".into(),
            name: "Habillage".into(),
            locked: false,
            visible: true,
            muted: false,
        },
        CompositionTrack {
            track_id: "track-audio".into(),
            name: "Audio".into(),
            locked: false,
            visible: true,
            muted: false,
        },
    ]);
    composition.video_clips[0].track_id = "track-a".into();
    composition.audio_clips[0].track_id = "track-audio".into();
    composition.text_clips[0].track_id = "track-overlay".into();
    composition.text_clips[0].start_us = 2_000_000;
    composition.link_clips("video-a", "text-a").unwrap();
    composition.video_clips.extend([
        VideoClip {
            clip_id: "video-b".into(),
            asset_id: "video-asset".into(),
            track_id: "track-b".into(),
            start_us: 6_000_000,
            source_in_us: 9_000_000,
            duration_us: 2_000_000,
        },
        VideoClip {
            clip_id: "video-c".into(),
            asset_id: "video-asset".into(),
            track_id: "track-b".into(),
            start_us: 8_000_000,
            source_in_us: 11_000_000,
            duration_us: 2_000_000,
        },
    ]);
    composition
        .create_sequence("sequence-a", "Séquence principale")
        .unwrap();
    for clip_id in ["video-a", "video-b", "video-c"] {
        composition
            .add_clip_to_sequence("sequence-a", clip_id)
            .unwrap();
    }
    for track_id in ["track-a", "track-overlay"] {
        composition
            .tracks
            .iter_mut()
            .find(|track| track.track_id == track_id)
            .unwrap()
            .locked = true;
    }
    composition.validate().unwrap();

    composition
        .move_sequence_clip("sequence-a", "video-c", 1, "track-b")
        .unwrap();
    assert_eq!(
        composition.sequences[0].clip_ids,
        ["video-a", "video-c", "video-b"]
    );
    assert_eq!(
        composition.clip_timing_on_track("video-a").unwrap().0,
        2_000_000
    );
    assert_eq!(
        composition.clip_timing_on_track("text-a").unwrap().0,
        2_000_000
    );

    let before_locked_member_move = composition.clone();
    assert!(
        composition
            .move_sequence_clip_to("sequence-a", "video-b", 2, "track-b", 10_000_000)
            .is_err()
    );
    assert_eq!(composition, before_locked_member_move);

    composition
        .tracks
        .iter_mut()
        .find(|track| track.track_id == "track-a")
        .unwrap()
        .locked = false;
    let before_locked_link_move = composition.clone();
    assert!(
        composition
            .move_sequence_clip_to("sequence-a", "video-b", 2, "track-b", 10_000_000)
            .is_err()
    );
    assert_eq!(composition, before_locked_link_move);
}

#[test]
fn anchored_text_audio_clip_cannot_be_retimed_as_a_sequence_member() {
    let mut composition = sample_composition();
    composition.text_audio.audio.push(AudioTreatment {
        clip_id: "audio-a".into(),
        envelope: Vec::new(),
        anchor: Some(AudioAnchor {
            kind: AudioAnchorKind::Time,
            passage_id: None,
            token_id: None,
            event: None,
            time_us: Some(7_000_000),
            offset_us: 0,
        }),
        ducking: None,
        muted: false,
        solo: false,
        locked: false,
    });
    composition
        .create_sequence("sequence-a", "Séquence principale")
        .unwrap();
    composition
        .add_clip_to_sequence("sequence-a", "video-a")
        .unwrap();

    let before = composition.clone();
    assert!(
        composition
            .add_clip_to_sequence("sequence-a", "audio-a")
            .is_err()
    );
    assert_eq!(composition, before);
}

#[test]
fn sequence_members_keep_their_layers_and_existing_edits_cannot_break_the_order() {
    let mut composition = sample_composition();
    composition.tracks.push(CompositionTrack {
        track_id: "track-2".into(),
        name: "Deuxième calque".into(),
        locked: false,
        visible: true,
        muted: false,
    });
    composition.video_clips.push(VideoClip {
        clip_id: "video-b".into(),
        asset_id: "video-asset".into(),
        track_id: "track-2".into(),
        start_us: 8_000_000,
        source_in_us: 10_000_000,
        duration_us: 1_000_000,
    });
    composition
        .create_sequence("sequence-a", "Séquence principale")
        .unwrap();
    composition
        .add_clip_to_sequence("sequence-a", "video-a")
        .unwrap();
    composition
        .add_clip_to_sequence("sequence-a", "video-b")
        .unwrap();
    assert_eq!(composition.video_clips[1].track_id, "track-2");
    assert_eq!(composition.video_clips[1].start_us, 6_000_000);

    for edit in [
        TimelineEdit::Move {
            clip_id: "video-a".into(),
            start_us: 3_000_000,
        },
        TimelineEdit::SetClipTrack {
            clip_id: "video-a".into(),
            track_id: "track-2".into(),
        },
    ] {
        let before = composition.clone();
        assert!(composition.apply_timeline_edit(&edit).is_err());
        assert_eq!(composition, before);
    }
}

#[test]
fn trim_set_bounds_and_delete_reflow_only_the_sequence_members() {
    let mut composition = sample_composition();
    composition.video_clips.push(VideoClip {
        clip_id: "video-b".into(),
        asset_id: "video-asset".into(),
        track_id: "track-1".into(),
        start_us: 12_000_000,
        source_in_us: 10_000_000,
        duration_us: 1_000_000,
    });
    composition
        .create_sequence("sequence-a", "Séquence principale")
        .unwrap();
    composition
        .add_clip_to_sequence("sequence-a", "video-a")
        .unwrap();
    composition
        .add_clip_to_sequence("sequence-a", "video-b")
        .unwrap();

    composition
        .apply_timeline_edit(&TimelineEdit::Trim {
            clip_id: "video-a".into(),
            source_in_us: 5_500_000,
            duration_us: 2_000_000,
        })
        .unwrap();
    assert_eq!(composition.video_clips[1].start_us, 4_000_000);

    composition
        .apply_timeline_edit(&TimelineEdit::SetBounds {
            clip_id: "video-a".into(),
            start_us: 3_000_000,
            source_in_us: 6_000_000,
            duration_us: 1_500_000,
        })
        .unwrap();
    assert_eq!(composition.video_clips[0].start_us, 3_000_000);
    assert_eq!(composition.video_clips[1].start_us, 4_500_000);

    let audio_before = composition.audio_clips[0].clone();
    composition
        .apply_timeline_edit(&TimelineEdit::Delete {
            clip_id: "video-a".into(),
            ripple: true,
        })
        .unwrap();
    assert_eq!(composition.sequences[0].clip_ids, ["video-b"]);
    assert_eq!(composition.video_clips[0].clip_id, "video-b");
    assert_eq!(composition.video_clips[0].start_us, 3_000_000);
    assert_eq!(composition.audio_clips[0], audio_before);
}

#[test]
fn splitting_a_sequence_member_inserts_its_suffix_into_the_same_order() {
    let mut composition = sample_composition();
    composition.video_clips.push(VideoClip {
        clip_id: "video-b".into(),
        asset_id: "video-asset".into(),
        track_id: "track-1".into(),
        start_us: 12_000_000,
        source_in_us: 10_000_000,
        duration_us: 1_000_000,
    });
    composition
        .create_sequence("sequence-a", "Séquence principale")
        .unwrap();
    composition
        .add_clip_to_sequence("sequence-a", "video-a")
        .unwrap();
    composition
        .add_clip_to_sequence("sequence-a", "video-b")
        .unwrap();

    let suffix_id = composition
        .apply_timeline_edit(&TimelineEdit::Split {
            clip_id: "video-a".into(),
            at_us: 4_000_000,
        })
        .unwrap()
        .unwrap();

    assert_eq!(
        composition.sequences[0].clip_ids,
        ["video-a", suffix_id.as_str(), "video-b"]
    );
    let suffix = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == suffix_id)
        .unwrap();
    assert_eq!(
        (suffix.start_us, suffix.source_in_us, suffix.duration_us),
        (4_000_000, 7_000_000, 2_000_000)
    );
    assert_eq!(
        composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == "video-b")
            .unwrap()
            .start_us,
        6_000_000
    );
}

#[test]
fn splitting_quiz_clip_returns_atomic_error_without_mutating_composition() {
    let mut composition = Composition::blank("quiz-split", "Quiz test");
    composition.set_aspect_ratio(CompositionAspectRatio::Portrait9x16);
    composition
        .quiz_clips
        .push(crate::editing_studio::QuizClip::from_draft(
            "quiz-ghana".to_owned(),
            "track-1".to_owned(),
            0,
            crate::quiz_video::Draft::default(),
        ));
    let before = composition.clone();

    let error = composition
        .apply_timeline_edit(&TimelineEdit::Split {
            clip_id: "quiz-ghana".to_owned(),
            at_us: 4_000_000,
        })
        .unwrap_err();

    assert!(error.contains("Quiz est atomique"));
    assert_eq!(composition, before);
}

#[test]
fn quiz_clip_can_move_without_unpacking() {
    let mut composition = Composition::blank("quiz-move", "Quiz test");
    composition.set_aspect_ratio(CompositionAspectRatio::Portrait9x16);
    composition
        .quiz_clips
        .push(crate::editing_studio::QuizClip::from_draft(
            "quiz-senegal".to_owned(),
            "track-1".to_owned(),
            15_100_000,
            crate::quiz_video::Draft::for_country("senegal"),
        ));

    let result = composition
        .apply_timeline_edit(&TimelineEdit::Move {
            clip_id: "quiz-senegal".to_owned(),
            start_us: 17_000_000,
        })
        .unwrap();

    assert_eq!(result.as_deref(), Some("quiz-senegal"));
    assert_eq!(composition.quiz_clips[0].start_us, 17_000_000);
    assert_eq!(composition.quiz_clips[0].duration_us, 9_000_000);
    assert_eq!(composition.quiz_clips[0].draft.country_id, "senegal");
    assert!(composition.validate().is_ok());
}

#[test]
fn split_preserves_source_mapping_and_creates_second_clip() {
    let mut composition = sample_composition();
    let second_id = composition
        .apply_timeline_edit(&TimelineEdit::Split {
            clip_id: "video-a".into(),
            at_us: 3_500_000,
        })
        .unwrap()
        .unwrap();

    let first = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == "video-a")
        .unwrap();
    let second = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == second_id)
        .unwrap();
    assert_eq!(
        (first.start_us, first.source_in_us, first.duration_us),
        (2_000_000, 5_000_000, 1_500_000)
    );
    assert_eq!(
        (second.start_us, second.source_in_us, second.duration_us),
        (3_500_000, 6_500_000, 2_500_000)
    );
}

#[test]
fn splitting_a_linked_clip_keeps_both_segments_in_the_group() {
    let mut composition = sample_composition();
    composition.link_clips("video-a", "audio-a").unwrap();

    let second_id = composition
        .apply_timeline_edit(&TimelineEdit::Split {
            clip_id: "video-a".into(),
            at_us: 4_000_000,
        })
        .unwrap()
        .unwrap();

    let group = composition.linked_clip_group("video-a").unwrap();
    assert!(group.iter().any(|member| member == "audio-a"));
    assert!(group.iter().any(|member| member == &second_id));
}

#[test]
fn trim_and_move_keep_source_offset_and_timeline_position_separate() {
    let mut composition = sample_composition();
    assert_eq!(
        composition
            .apply_timeline_edit(&TimelineEdit::Trim {
                clip_id: "video-a".into(),
                source_in_us: 8_000_000,
                duration_us: 2_000_000,
            })
            .unwrap(),
        Some("video-a".into())
    );
    composition
        .apply_timeline_edit(&TimelineEdit::Move {
            clip_id: "video-a".into(),
            start_us: 4_000_000,
        })
        .unwrap();
    let clip = &composition.video_clips[0];
    assert_eq!(
        (clip.start_us, clip.source_in_us, clip.duration_us),
        (4_000_000, 8_000_000, 2_000_000)
    );
}

#[test]
fn moving_a_linked_clip_marks_its_passage_for_review_even_if_times_still_overlap() {
    let mut composition = sample_composition();
    composition.text_audio.passages.push(TextPassage {
        passage_id: "passage-a".into(),
        text: "Un titre".into(),
        script_start_char: None,
        script_end_char: None,
        start_us: 2_100_000,
        end_us: 2_500_000,
        timing_source: TimingSource::Imported,
        intent: "Maintenir le lien entre la phrase et son titre".into(),
        accents: vec![],
        placement_notes: String::new(),
        review_state: PassageReviewState::Reviewed,
        linked_clip_ids: vec!["video-a".into()],
        source_clip_ids: Vec::new(),
        tokens: vec![],
        source_outdated: false,
        timeline_outdated: false,
        timeline_changed_clip_ids: vec![],
    });

    composition
        .apply_timeline_edit(&TimelineEdit::Move {
            clip_id: "video-a".into(),
            start_us: 1_900_000,
        })
        .unwrap();

    let passage = &composition.text_audio.passages[0];
    assert!(passage.timeline_outdated);
    assert_eq!(passage.review_state, PassageReviewState::NeedsReview);
    assert_eq!(passage.timeline_changed_clip_ids, ["video-a"]);
    assert!(
        composition
            .text_audio_diagnostics()
            .iter()
            .any(|item| item["code"] == "linked_clip_timeline_changed")
    );
    assert!(
        !composition
            .text_audio_diagnostics()
            .iter()
            .any(|item| item["code"] == "linked_clip_timing_drift")
    );

    composition
        .apply_text_audio_edit(&TextAudioEdit::SetReviewState {
            passage_id: "passage-a".into(),
            state: PassageReviewState::Reviewed,
        })
        .unwrap();
    assert!(!composition.text_audio.passages[0].timeline_outdated);
    assert!(
        composition.text_audio.passages[0]
            .timeline_changed_clip_ids
            .is_empty()
    );
}

#[test]
fn trimming_a_linked_audio_source_marks_its_passage_for_review() {
    let mut composition = sample_composition();
    composition.text_audio.passages.push(TextPassage {
        passage_id: "voice-passage".into(),
        text: "Une phrase parlée".into(),
        script_start_char: None,
        script_end_char: None,
        start_us: 7_100_000,
        end_us: 8_500_000,
        timing_source: TimingSource::Imported,
        intent: "Synchroniser le sous-titre à la voix".into(),
        accents: vec![],
        placement_notes: String::new(),
        review_state: PassageReviewState::Reviewed,
        linked_clip_ids: vec!["audio-a".into()],
        source_clip_ids: Vec::new(),
        tokens: vec![],
        source_outdated: false,
        timeline_outdated: false,
        timeline_changed_clip_ids: vec![],
    });

    composition
        .apply_timeline_edit(&TimelineEdit::Trim {
            clip_id: "audio-a".into(),
            source_in_us: 2_000_000,
            duration_us: 2_000_000,
        })
        .unwrap();

    let passage = &composition.text_audio.passages[0];
    assert!(passage.timeline_outdated);
    assert_eq!(passage.review_state, PassageReviewState::NeedsReview);
    assert_eq!(passage.timeline_changed_clip_ids, ["audio-a"]);
}

#[test]
fn set_bounds_validates_the_complete_final_range_atomically() {
    let mut composition = sample_composition();
    let max_duration = crate::editing_studio::MAX_COMPOSITION_DURATION_US;
    composition.video_clips[0].start_us = max_duration - 3_000_000;
    composition.video_clips[0].source_in_us = 0;
    composition.video_clips[0].duration_us = 3_000_000;
    composition.assets[0].duration_us = 20_000_000;

    composition
        .apply_timeline_edit(&TimelineEdit::SetBounds {
            clip_id: "video-a".into(),
            start_us: max_duration - 4_000_000,
            source_in_us: 10_000_000,
            duration_us: 4_000_000,
        })
        .unwrap();

    let clip = &composition.video_clips[0];
    assert_eq!(
        (clip.start_us, clip.source_in_us, clip.duration_us),
        (max_duration - 4_000_000, 10_000_000, 4_000_000)
    );
}

#[test]
fn invalid_trim_and_video_overlap_leave_composition_unchanged() {
    let mut composition = sample_composition();
    let original = composition.clone();
    assert!(
        composition
            .apply_timeline_edit(&TimelineEdit::Trim {
                clip_id: "video-a".into(),
                source_in_us: 19_000_000,
                duration_us: 2_000_000,
            })
            .is_err()
    );
    assert_eq!(composition, original);

    composition.video_clips.push(VideoClip {
        clip_id: "video-b".into(),
        asset_id: "video-asset".into(),
        track_id: "track-1".into(),
        start_us: 7_000_000,
        source_in_us: 0,
        duration_us: 2_000_000,
    });
    let before_move = composition.clone();
    assert!(
        composition
            .apply_timeline_edit(&TimelineEdit::Move {
                clip_id: "video-b".into(),
                start_us: 5_000_000,
            })
            .is_err()
    );
    assert_eq!(composition, before_move);
}

#[test]
fn text_overlap_on_same_track_auto_stacks_onto_a_free_lane_without_error() {
    let mut composition = sample_composition();
    composition.text_clips.clear();
    let track_id = composition.add_track().unwrap();

    composition.text_clips.push(TextClip {
        clip_id: "text-1".into(),
        track_id: track_id.clone(),
        start_us: 0,
        duration_us: 7_000_000,
        text: "First".into(),
        font_size_px: 48.0,
        color_hex: "#ffffff".into(),
        x_percent: 50.0,
        y_percent: 50.0,
        alignment: TextAlignment::Center,
        bold: false,
        box_style: None,
    });

    composition.text_clips.push(TextClip {
        clip_id: "text-2".into(),
        track_id: track_id.clone(),
        start_us: 10_000_000,
        duration_us: 8_000_000,
        text: "Second".into(),
        font_size_px: 48.0,
        color_hex: "#ffffff".into(),
        x_percent: 50.0,
        y_percent: 50.0,
        alignment: TextAlignment::Center,
        bold: false,
        box_style: None,
    });

    // Moving text-2 to 650_000 collides with text-1 (0 to 7_000_000): it must
    // automatically stack onto a free/new track at 650_000 instead of failing.
    composition
        .apply_timeline_edit(&TimelineEdit::Move {
            clip_id: "text-2".into(),
            start_us: 650_000,
        })
        .expect("moving a text clip over another must auto-stack onto a free track");
    let moved = composition
        .text_clips
        .iter()
        .find(|clip| clip.clip_id == "text-2")
        .unwrap();
    assert_eq!(moved.start_us, 650_000);
    assert_ne!(moved.track_id, track_id);

    // SetClipTrack onto the occupied track also keeps text-2 on a free lane.
    composition
        .apply_timeline_edit(&TimelineEdit::SetClipTrack {
            clip_id: "text-2".into(),
            track_id: track_id.clone(),
        })
        .unwrap();
    let moved_again = composition
        .text_clips
        .iter()
        .find(|clip| clip.clip_id == "text-2")
        .unwrap();
    assert_ne!(moved_again.track_id, track_id);

    // Moving text-2 to 7_000_000 (edge-to-edge) allows placing it back on track_id.
    composition
        .apply_timeline_edit(&TimelineEdit::Move {
            clip_id: "text-2".into(),
            start_us: 7_000_000,
        })
        .unwrap();
    composition
        .apply_timeline_edit(&TimelineEdit::SetClipTrack {
            clip_id: "text-2".into(),
            track_id: track_id.clone(),
        })
        .unwrap();
    let edge_to_edge = composition
        .text_clips
        .iter()
        .find(|clip| clip.clip_id == "text-2")
        .unwrap();
    assert_eq!(edge_to_edge.start_us, 7_000_000);
    assert_eq!(edge_to_edge.track_id, track_id);
}

#[test]
fn simultaneous_text_clips_with_same_role_across_tracks_never_block_timeline_edits() {
    let mut composition = sample_composition();
    let lane_a = composition.add_track().unwrap();
    let lane_b = composition.add_track().unwrap();
    composition.text_clips.push(TextClip {
        clip_id: "graphic-a".into(),
        track_id: lane_a.clone(),
        start_us: 1_000_000,
        duration_us: 4_000_000,
        text: "Noeud 1".into(),
        font_size_px: 28.0,
        color_hex: "#FFFFFF".into(),
        x_percent: 50.0,
        y_percent: 30.0,
        alignment: TextAlignment::Center,
        bold: true,
        box_style: None,
    });
    composition.text_clips.push(TextClip {
        clip_id: "graphic-b".into(),
        track_id: lane_b.clone(),
        start_us: 1_000_000,
        duration_us: 4_000_000,
        text: "Noeud 2".into(),
        font_size_px: 28.0,
        color_hex: "#FFFFFF".into(),
        x_percent: 50.0,
        y_percent: 60.0,
        alignment: TextAlignment::Center,
        bold: true,
        box_style: None,
    });

    // Adding a 3rd text clip on an occupied lane auto-stacks onto a free lane.
    let added_id = composition
        .apply_timeline_edit(&TimelineEdit::AddTextClip {
            clip_id: None,
            track_id: lane_a.clone(),
            start_us: 2_000_000,
            duration_us: 2_000_000,
            text: "Noeud 3".into(),
            preset: None,
            font_size_px: None,
            color_hex: None,
            x_percent: None,
            y_percent: None,
            alignment: None,
            bold: None,
            box_style: None,
        })
        .unwrap()
        .unwrap();
    let added = composition
        .text_clips
        .iter()
        .find(|clip| clip.clip_id == added_id)
        .unwrap();
    assert_eq!(added.start_us, 2_000_000);
    assert_ne!(added.track_id, lane_a);
    assert_ne!(added.track_id, lane_b);

    // Duplicating onto an occupied slot also auto-stacks cleanly.
    let dup_id = composition
        .apply_timeline_edit(&TimelineEdit::DuplicateClip {
            clip_id: "graphic-a".into(),
            new_clip_id: None,
            start_us: Some(2_000_000),
            track_id: Some(lane_a.clone()),
        })
        .unwrap()
        .unwrap();
    let dup = composition
        .text_clips
        .iter()
        .find(|clip| clip.clip_id == dup_id)
        .unwrap();
    assert_eq!(dup.start_us, 2_000_000);
    assert_ne!(dup.track_id, lane_a);

    // Splitting and deleting with track ripple also succeed with overlapping multi-track text.
    composition
        .apply_timeline_edit(&TimelineEdit::Split {
            clip_id: "graphic-a".into(),
            at_us: 3_000_000,
        })
        .unwrap();
    composition
        .apply_timeline_edit(&TimelineEdit::DeleteWithTrackRipple {
            clip_id: "video-a".into(),
            track_id: "track-1".into(),
        })
        .unwrap();
}

#[test]
fn deleting_the_last_clip_keeps_its_track_until_explicit_deletion() {
    let mut composition = sample_composition();
    let audio_track_id = composition.add_track().unwrap();
    let text_track_id = composition.add_track().unwrap();
    let deleted_track_id = composition.add_track().unwrap();
    composition.audio_clips[0].track_id = audio_track_id.clone();
    composition.text_clips[0].track_id = text_track_id.clone();
    composition.video_clips[0].track_id = deleted_track_id.clone();

    let mut base_video = composition.video_clips[0].clone();
    base_video.clip_id = "video-base".into();
    base_video.track_id = "track-1".into();
    base_video.start_us = 0;
    base_video.source_in_us = 0;
    composition.video_clips.push(base_video);
    assert_eq!(composition.tracks.len(), 4);

    composition
        .apply_timeline_edit(&TimelineEdit::Delete {
            clip_id: "video-a".into(),
            ripple: false,
        })
        .unwrap();

    assert_eq!(composition.tracks.len(), 4);
    assert_eq!(
        composition
            .tracks
            .iter()
            .map(|track| track.track_id.as_str())
            .collect::<Vec<_>>(),
        [
            "track-1",
            audio_track_id.as_str(),
            text_track_id.as_str(),
            deleted_track_id.as_str()
        ]
    );

    composition
        .apply_timeline_edit(&TimelineEdit::DeleteTrack {
            track_id: deleted_track_id.clone(),
        })
        .unwrap();
    assert_eq!(composition.tracks.len(), 3);
    assert!(
        !composition
            .tracks
            .iter()
            .any(|track| track.track_id == deleted_track_id)
    );
}

#[test]
fn delete_track_with_clips_removes_track_and_all_associated_clips() {
    let mut composition = sample_composition();
    assert!(!composition.video_clips.is_empty());
    let video_track_id = composition.video_clips[0].track_id.clone();
    let clip_id = composition.video_clips[0].clip_id.clone();

    // Add a second track so we can delete the first
    let _new_track_id = composition.add_track().unwrap();
    assert!(composition.tracks.len() > 1);

    // Delete track with clips
    composition
        .apply_timeline_edit(&TimelineEdit::DeleteTrack {
            track_id: video_track_id.clone(),
        })
        .unwrap();

    assert!(
        !composition
            .tracks
            .iter()
            .any(|t| t.track_id == video_track_id)
    );
    assert!(!composition.video_clips.iter().any(|c| c.clip_id == clip_id));
}

#[test]
fn delete_track_with_text_passages_exceeding_remaining_duration_prunes_passages_and_validates()
{
    let mut composition = Composition::blank("proj-text-test", "Track Delete Test");
    // Track 1 will have a long text clip
    let track_1 = "track-1".to_string();
    // Track 2 will have a shorter clip
    let track_2 = composition.add_track().unwrap();

    let long_clip_id = "text-motion-card-01-01".to_string();
    composition.text_clips.push(TextClip {
        clip_id: long_clip_id.clone(),
        track_id: track_1.clone(),
        start_us: 12_000_000,
        duration_us: 13_000_000, // ends at 25s
        text: "LE RYTHME LUI DONNE UNE FORME.".into(),
        font_size_px: 54.0,
        color_hex: "#FFFFFF".into(),
        alignment: TextAlignment::Center,
        x_percent: 50.0,
        y_percent: 50.0,
        bold: true,
        box_style: None,
    });

    let short_clip_id = "text-short".to_string();
    composition.text_clips.push(TextClip {
        clip_id: short_clip_id.clone(),
        track_id: track_2.clone(),
        start_us: 0,
        duration_us: 5_000_000, // ends at 5s
        text: "Court texte".into(),
        font_size_px: 54.0,
        color_hex: "#FFFFFF".into(),
        alignment: TextAlignment::Center,
        x_percent: 50.0,
        y_percent: 50.0,
        bold: false,
        box_style: None,
    });

    composition.text_audio.passage_source_track_id = Some(track_1.clone());
    composition.text_audio.passages.push(TextPassage {
        passage_id: "passage-text-motion-card-01-01".into(),
        text: "LE RYTHME LUI DONNE UNE FORME.".into(),
        script_start_char: Some(0),
        script_end_char: Some(30),
        start_us: 12_000_000,
        end_us: 25_000_000,
        timing_source: TimingSource::Imported,
        intent: String::new(),
        accents: Vec::new(),
        placement_notes: String::new(),
        review_state: PassageReviewState::InProgress,
        linked_clip_ids: Vec::new(),
        source_clip_ids: vec![long_clip_id.clone()],
        tokens: Vec::new(),
        source_outdated: false,
        timeline_outdated: false,
        timeline_changed_clip_ids: Vec::new(),
    });

    assert_eq!(composition.duration_us(), 25_000_000);
    assert!(composition.validate().is_ok());

    // Now delete track_1 (which has the long clip and passage ending at 25s)
    composition
        .apply_timeline_edit(&TimelineEdit::DeleteTrack {
            track_id: track_1.clone(),
        })
        .expect("Supprimer la piste avec des passages doit réussir");

    // Remaining track has clips only up to 5s
    assert_eq!(composition.duration_us(), 5_000_000);
    assert!(!composition.tracks.iter().any(|t| t.track_id == track_1));
    assert!(
        !composition
            .text_clips
            .iter()
            .any(|c| c.clip_id == long_clip_id)
    );
    // The passage whose source clips were on track_1 must have been pruned
    assert!(
        !composition
            .text_audio
            .passages
            .iter()
            .any(|p| p.passage_id == "passage-text-motion-card-01-01")
    );
    // Final composition must be strictly valid
    assert!(composition.validate().is_ok());
}

#[test]
fn ripple_delete_removes_interval_from_continuous_music_and_maps_source_suffix() {
    let mut composition = sample_composition();
    composition.video_clips[0].start_us = 4_000_000;
    composition.video_clips[0].source_in_us = 0;
    composition.video_clips[0].duration_us = 2_000_000;
    composition.audio_clips[0].start_us = 0;
    composition.audio_clips[0].source_in_us = 5_000_000;
    composition.audio_clips[0].duration_us = 10_000_000;
    composition.audio_clips[0].fade_in_us = 2_000_000;
    composition.audio_clips[0].fade_out_us = 3_000_000;
    composition.video_clips.push(VideoClip {
        clip_id: "video-after".into(),
        asset_id: "video-asset".into(),
        track_id: "track-1".into(),
        start_us: 6_000_000,
        source_in_us: 10_000_000,
        duration_us: 2_000_000,
    });

    composition
        .apply_timeline_edit(&TimelineEdit::Delete {
            clip_id: "video-a".into(),
            ripple: true,
        })
        .unwrap();
    assert_eq!(composition.video_clips.len(), 1);
    assert_eq!(composition.video_clips[0].clip_id, "video-after");
    assert_eq!(composition.video_clips[0].start_us, 4_000_000);
    assert_eq!(composition.audio_clips.len(), 2);
    let prefix = composition
        .audio_clips
        .iter()
        .find(|clip| clip.clip_id == "audio-a")
        .unwrap();
    let suffix = composition
        .audio_clips
        .iter()
        .find(|clip| clip.clip_id != "audio-a")
        .unwrap();
    assert_eq!(
        (prefix.start_us, prefix.source_in_us, prefix.duration_us),
        (0, 5_000_000, 4_000_000)
    );
    assert_eq!(
        (suffix.start_us, suffix.source_in_us, suffix.duration_us),
        (4_000_000, 11_000_000, 4_000_000)
    );
    assert_eq!(prefix.fade_out_us, 0);
    assert_eq!(suffix.fade_in_us, 0);
    assert_eq!(suffix.fade_out_us, 3_000_000);
    assert_eq!(composition.text_clips[0].start_us, 7_000_000);
}

#[test]
fn ripple_delete_trims_audio_clips_on_each_interval_edge_and_clamps_fades() {
    let mut composition = sample_composition();
    composition.video_clips[0].start_us = 4_000_000;
    composition.video_clips[0].source_in_us = 0;
    composition.video_clips[0].duration_us = 2_000_000;
    composition.audio_clips[0].start_us = 0;
    composition.audio_clips[0].source_in_us = 1_000_000;
    composition.audio_clips[0].duration_us = 5_000_000;
    composition.audio_clips[0].fade_in_us = 500_000;
    composition.audio_clips[0].fade_out_us = 1_000_000;
    let mut right = composition.audio_clips[0].clone();
    right.clip_id = "audio-right".into();
    right.start_us = 5_000_000;
    right.source_in_us = 4_000_000;
    right.duration_us = 3_000_000;
    right.fade_in_us = 500_000;
    right.fade_out_us = 1_000_000;
    composition.audio_clips.push(right);

    composition
        .apply_timeline_edit(&TimelineEdit::Delete {
            clip_id: "video-a".into(),
            ripple: true,
        })
        .unwrap();

    let left = composition
        .audio_clips
        .iter()
        .find(|clip| clip.clip_id == "audio-a")
        .unwrap();
    let right = composition
        .audio_clips
        .iter()
        .find(|clip| clip.clip_id == "audio-right")
        .unwrap();
    assert_eq!(
        (left.start_us, left.source_in_us, left.duration_us),
        (0, 1_000_000, 4_000_000)
    );
    assert_eq!(
        (right.start_us, right.source_in_us, right.duration_us),
        (4_000_000, 5_000_000, 2_000_000)
    );
    assert_eq!((left.fade_in_us, left.fade_out_us), (500_000, 0));
    assert_eq!((right.fade_in_us, right.fade_out_us), (0, 1_000_000));
}

#[test]
fn ripple_delete_removes_contained_text_and_splits_crossing_text() {
    let mut composition = sample_composition();
    composition.video_clips[0].start_us = 4_000_000;
    composition.video_clips[0].source_in_us = 0;
    composition.video_clips[0].duration_us = 2_000_000;
    let mut contained = composition.text_clips[0].clone();
    contained.clip_id = "text-contained".into();
    contained.start_us = 4_000_000;
    contained.duration_us = 2_000_000;
    let mut crossing = contained.clone();
    crossing.clip_id = "text-crossing".into();
    crossing.start_us = 1_000_000;
    crossing.duration_us = 8_000_000;
    crossing.text = "Titre traversant".into();
    composition.text_clips = vec![contained, crossing];

    composition
        .apply_timeline_edit(&TimelineEdit::Delete {
            clip_id: "video-a".into(),
            ripple: true,
        })
        .unwrap();

    assert!(
        !composition
            .text_clips
            .iter()
            .any(|clip| clip.clip_id == "text-contained")
    );
    let crossing = composition
        .text_clips
        .iter()
        .filter(|clip| clip.text == "Titre traversant")
        .collect::<Vec<_>>();
    assert_eq!(crossing.len(), 2);
    assert_eq!(
        (crossing[0].start_us, crossing[0].duration_us),
        (1_000_000, 3_000_000)
    );
    assert_eq!(
        (crossing[1].start_us, crossing[1].duration_us),
        (4_000_000, 3_000_000)
    );
    assert_eq!(crossing[0].text, crossing[1].text);
}

#[test]
fn locked_tracks_reject_clip_edits_and_locked_destinations_reject_transfers() {
    let mut composition = sample_composition();
    composition
        .apply_timeline_edit(&TimelineEdit::SetTrackState {
            track_id: "track-1".into(),
            locked: true,
            visible: false,
            muted: true,
        })
        .unwrap();
    assert!(composition.track_is_locked("track-1"));
    assert!(!composition.track_is_visible("track-1"));
    assert!(composition.track_is_muted("track-1"));

    let original_video = composition.video_clips[0].clone();
    let edit_error = composition
        .apply_timeline_edit(&TimelineEdit::Move {
            clip_id: "video-a".into(),
            start_us: 5_000_000,
        })
        .unwrap_err();
    assert!(edit_error.contains("verrouillée"));
    assert_eq!(composition.video_clips[0], original_video);

    composition
        .apply_timeline_edit(&TimelineEdit::SetTrackState {
            track_id: "track-1".into(),
            locked: false,
            visible: true,
            muted: false,
        })
        .unwrap();
    let destination = composition.add_track().unwrap();
    composition
        .apply_timeline_edit(&TimelineEdit::SetTrackState {
            track_id: destination.clone(),
            locked: true,
            visible: true,
            muted: false,
        })
        .unwrap();
    let transfer_error = composition
        .apply_timeline_edit(&TimelineEdit::SetClipTrack {
            clip_id: "video-a".into(),
            track_id: destination,
        })
        .unwrap_err();
    assert!(transfer_error.contains("destination"));
    assert_eq!(composition.video_clips[0], original_video);
}

#[test]
fn editing_a_linked_clip_is_rejected_when_another_group_track_is_locked() {
    let mut composition = sample_composition();
    let locked_track = composition.add_track().unwrap();
    composition.audio_clips[0].track_id = locked_track.clone();
    composition.link_clips("video-a", "audio-a").unwrap();
    composition
        .apply_timeline_edit(&TimelineEdit::SetTrackState {
            track_id: locked_track,
            locked: true,
            visible: true,
            muted: false,
        })
        .unwrap();

    let original_video = composition.video_clips[0].clone();
    let error = composition
        .apply_timeline_edit(&TimelineEdit::Move {
            clip_id: "video-a".into(),
            start_us: 5_000_000,
        })
        .unwrap_err();
    assert!(error.contains("verrouillée"));
    assert_eq!(composition.video_clips[0], original_video);
}

#[test]
fn track_state_and_metadata_edits_succeed_even_when_text_clips_overlap() {
    let mut composition = sample_composition();
    composition.text_clips.push(TextClip {
        clip_id: "text-1".into(),
        track_id: "track-1".into(),
        start_us: 1_000_000,
        duration_us: 5_000_000,
        text: "Titre 1".into(),
        font_size_px: 48.0,
        color_hex: "#FFFFFF".into(),
        x_percent: 50.0,
        y_percent: 50.0,
        alignment: TextAlignment::Center,
        bold: false,
        box_style: None,
    });
    composition.text_clips.push(TextClip {
        clip_id: "text-2".into(),
        track_id: "track-1".into(),
        start_us: 3_000_000,
        duration_us: 5_000_000,
        text: "Titre 2".into(),
        font_size_px: 48.0,
        color_hex: "#FFFFFF".into(),
        x_percent: 50.0,
        y_percent: 50.0,
        alignment: TextAlignment::Center,
        bold: false,
        box_style: None,
    });

    // Moving a clip over an overlapping neighbor auto-resolves onto a free lane
    composition
        .apply_timeline_edit(&TimelineEdit::Move {
            clip_id: "text-1".into(),
            start_us: 2_000_000,
        })
        .expect("moving a text clip over another should auto-resolve onto a free lane");
    let moved_text = composition
        .text_clips
        .iter()
        .find(|clip| clip.clip_id == "text-1")
        .unwrap();
    assert_eq!(moved_text.start_us, 2_000_000);
    assert_ne!(moved_text.track_id, "track-1");

    // And track state mutations (lock, visibility, mute) also succeed despite pre-existing overlaps
    composition
        .apply_timeline_edit(&TimelineEdit::SetTrackState {
            track_id: "track-1".into(),
            locked: true,
            visible: false,
            muted: true,
        })
        .expect("SetTrackState should succeed even with overlapping text clips");
    assert!(composition.track_is_locked("track-1"));
    assert!(!composition.track_is_visible("track-1"));
    assert!(composition.track_is_muted("track-1"));

    // Rename track should also succeed
    composition
        .apply_timeline_edit(&TimelineEdit::RenameTrack {
            track_id: "track-1".into(),
            name: "Piste Renommée".into(),
        })
        .expect("RenameTrack should succeed even with overlapping text clips");
    assert_eq!(
        composition
            .tracks
            .iter()
            .find(|track| track.track_id == "track-1")
            .unwrap()
            .name,
        "Piste Renommée"
    );
}

#[test]
fn direct_asset_insertion_rejects_a_locked_track_without_mutating_composition() {
    let mut composition = sample_composition();
    composition
        .apply_timeline_edit(&TimelineEdit::SetTrackState {
            track_id: "track-1".into(),
            locked: true,
            visible: true,
            muted: false,
        })
        .unwrap();
    let before = composition.clone();
    let asset = CompositionAsset {
        asset_id: "imported-image".into(),
        kind: CompositionAssetKind::Image,
        name: "image.png".into(),
        path: "image.png".into(),
        sha256: "2".repeat(64),
        duration_us: 3_000_000,
        width: 1280,
        height: 720,
        fps_num: 0,
        fps_den: 1,
        waveform_path: None,
        source_path: None,
    };

    let error = composition
        .insert_asset_clip(
            asset,
            "track-1",
            0,
            0,
            1_000_000,
            1.0,
            AudioClipKind::Voiceover,
            1.0,
        )
        .unwrap_err();

    assert!(error.contains("verrouillée"));
    assert_eq!(composition, before);
}

fn tts_asset(asset_id: &str) -> CompositionAsset {
    CompositionAsset {
        asset_id: asset_id.into(),
        kind: CompositionAssetKind::Audio,
        name: format!("{asset_id}.mp3"),
        path: format!("agent-output/{asset_id}.mp3"),
        sha256: "3".repeat(64),
        duration_us: 3_000_000,
        width: 0,
        height: 0,
        fps_num: 0,
        fps_den: 1,
        waveform_path: None,
        source_path: None,
    }
}

#[test]
fn direct_asset_insertion_places_voiceover_at_the_playhead_on_an_unlocked_track() {
    let mut composition = sample_composition();
    let clip_id = composition
        .insert_asset_clip(
            tts_asset("tts-audition-1"),
            "track-1",
            12_000_000,
            0,
            3_000_000,
            1.0,
            AudioClipKind::Voiceover,
            1.0,
        )
        .unwrap();
    let clip = composition
        .audio_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
        .expect("clip inséré introuvable");
    assert_eq!(clip.start_us, 12_000_000);
    assert_eq!(clip.duration_us, 3_000_000);
    assert_eq!(clip.kind, AudioClipKind::Voiceover);
    assert_eq!(clip.gain, 1.0);
}

#[test]
fn direct_asset_insertion_keeps_existing_audio_and_reports_actual_playhead_start() {
    let mut composition = sample_composition();
    let clip_id = composition
        .insert_asset_clip(
            tts_asset("tts-audition-adjacent"),
            "track-1",
            8_000_000,
            0,
            2_000_000,
            1.0,
            AudioClipKind::Voiceover,
            1.0,
        )
        .expect("insertion avec audio voisin doit réussir");
    let clip = composition
        .audio_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
        .expect("clip inséré introuvable");
    assert_eq!(clip.start_us, 8_000_000);
    assert!(
        composition
            .audio_clips
            .iter()
            .any(|clip| clip.clip_id == "audio-a")
    );
}

#[test]
fn direct_asset_insertion_rejects_a_missing_track() {
    let mut composition = sample_composition();
    let before = composition.clone();
    let error = composition
        .insert_asset_clip(
            tts_asset("tts-audition-missing-track"),
            "track-does-not-exist",
            1_000_000,
            0,
            2_000_000,
            1.0,
            AudioClipKind::Voiceover,
            1.0,
        )
        .unwrap_err();
    assert!(error.contains("piste"));
    assert_eq!(composition, before);
}

#[test]
fn direct_asset_insertion_rejects_a_duplicate_media_id() {
    let mut composition = sample_composition();
    composition
        .insert_asset_clip(
            tts_asset("tts-audition-once"),
            "track-1",
            12_000_000,
            0,
            3_000_000,
            1.0,
            AudioClipKind::Voiceover,
            1.0,
        )
        .unwrap();
    let before = composition.clone();
    let error = composition
        .insert_asset_clip(
            tts_asset("tts-audition-once"),
            "track-1",
            16_000_000,
            0,
            3_000_000,
            1.0,
            AudioClipKind::Voiceover,
            1.0,
        )
        .unwrap_err();
    assert!(error.contains("déjà importé"));
    assert_eq!(composition, before);
}

#[test]
fn direct_asset_insertion_rejects_nonpositive_duration_without_mutation() {
    let mut composition = sample_composition();
    let before = composition.clone();
    let error = composition
        .insert_asset_clip(
            tts_asset("tts-audition-zero"),
            "track-1",
            12_000_000,
            0,
            0,
            1.0,
            AudioClipKind::Voiceover,
            1.0,
        )
        .unwrap_err();
    assert!(error.contains("bornes temporelles"));
    assert_eq!(composition, before);
}

#[test]
fn insert_tts_clip_places_voiceover_and_preserves_narration_text() {
    let mut composition = sample_composition();
    let narration = "Bienvenue dans ce nouvel épisode de Track Content.";
    let (clip_id, actual_start, adjusted) = composition
        .insert_tts_clip(
            tts_asset("tts-voice-clip-1"),
            "track-1",
            12_000_000,
            narration,
        )
        .expect("insertion TTS doit réussir");
    assert_eq!(actual_start, 12_000_000);
    assert!(!adjusted);
    let clip = composition
        .audio_clips
        .iter()
        .find(|c| c.clip_id == clip_id)
        .expect("clip inséré introuvable");
    assert_eq!(clip.start_us, 12_000_000);
    assert_eq!(clip.duration_us, 3_000_000);
    assert_eq!(clip.kind, AudioClipKind::Voiceover);
    assert_eq!(clip.narration_text, narration);
}

#[test]
fn insert_tts_clip_adjusts_start_time_when_overlapping_existing_voiceover() {
    let mut composition = sample_composition();
    // In sample_composition, audio-a is on track-1 from 7_000_000 to 9_000_000 us.
    // Request playhead at 7_500_000 us with duration 3_000_000 us.
    let narration = "Texte décalé pour éviter le chevauchement";
    let (clip_id, actual_start, adjusted) = composition
        .insert_tts_clip(
            tts_asset("tts-voice-clip-overlap"),
            "track-1",
            7_500_000,
            narration,
        )
        .expect("insertion TTS avec décalage doit réussir");
    assert!(adjusted);
    assert_ne!(actual_start, 7_500_000);
    let clip = composition
        .audio_clips
        .iter()
        .find(|c| c.clip_id == clip_id)
        .expect("clip inséré introuvable");
    assert_eq!(clip.start_us, actual_start);
    assert_eq!(clip.narration_text, narration);
    // Ensure no collision with audio-a (7_000_000..9_000_000)
    let clip_end = actual_start + clip.duration_us;
    assert!(clip_end <= 7_000_000 || actual_start >= 9_000_000);
}

#[test]
fn insert_tts_clip_rejects_locked_track_without_modifying_composition() {
    let mut composition = sample_composition();
    composition.tracks[0].locked = true;
    let before = composition.clone();
    let error = composition
        .insert_tts_clip(tts_asset("tts-locked"), "track-1", 12_000_000, "Narration")
        .unwrap_err();
    assert!(error.contains("verrouillée"));
    assert_eq!(composition, before);
}

#[test]
fn insert_tts_clip_rejects_nonexistent_track_without_modifying_composition() {
    let mut composition = sample_composition();
    let before = composition.clone();
    let error = composition
        .insert_tts_clip(
            tts_asset("tts-missing-track"),
            "track-inexistante",
            12_000_000,
            "Narration",
        )
        .unwrap_err();
    assert!(error.contains("n’existe pas"));
    assert_eq!(composition, before);
}

#[test]
fn delete_ripple_defaults_to_false_in_agent_json() {
    let edit: TimelineEdit = serde_json::from_value(serde_json::json!({
        "action": "delete",
        "clip_id": "video-a"
    }))
    .unwrap();
    assert_eq!(
        edit,
        TimelineEdit::Delete {
            clip_id: "video-a".into(),
            ripple: false,
        }
    );
}

#[test]
fn video_ab_six_second_sources_alternate_without_changing_duration_or_audio() {
    let mut composition = video_ab_composition(6_000_000, 6_000_000);
    let original_duration_us = composition.duration_us();
    let original_audio = composition.audio_clips[0].clone();

    let result = composition.assemble_video_ab("video-a", "video-b").unwrap();

    assert_eq!(result.duration_us, 12_000_000);
    assert_eq!(result.start_us, 2_000_000);
    assert_eq!(result.first_clip_id, result.clip_ids[0]);
    assert_eq!(result.clip_ids.len(), 4);
    assert_eq!(composition.sequences[0].clip_ids, result.clip_ids);
    let segments = result
        .clip_ids
        .iter()
        .map(|clip_id| {
            composition
                .video_clips
                .iter()
                .find(|clip| clip.clip_id == *clip_id)
                .unwrap()
        })
        .collect::<Vec<_>>();
    assert_eq!(
        segments
            .iter()
            .map(|clip| (clip.start_us, clip.duration_us))
            .collect::<Vec<_>>(),
        [
            (2_000_000, 3_000_000),
            (5_000_000, 3_000_000),
            (8_000_000, 3_000_000),
            (11_000_000, 3_000_000),
        ]
    );
    assert_eq!(segments[0].asset_id, "video-asset");
    assert_eq!(segments[1].asset_id, "video-asset-b");
    assert_eq!(segments[2].asset_id, "video-asset");
    assert_eq!(segments[3].asset_id, "video-asset-b");
    assert_eq!(segments[0].source_in_us, 5_000_000);
    assert_eq!(segments[2].source_in_us, 9_500_000);
    assert_eq!(segments[1].source_in_us, 1_000_000);
    assert_eq!(segments[3].source_in_us, 2_500_000);
    assert!(
        result
            .clip_ids
            .iter()
            .all(|clip_id| composition.source_audio_is_muted(clip_id))
    );
    assert_eq!(composition.audio_clips[0], original_audio);
    assert_eq!(composition.duration_us(), original_duration_us);
    assert!(composition.validate().is_ok());
}

#[test]
fn video_ab_asymmetric_pattern_alternates_with_custom_durations() {
    let mut composition = video_ab_composition(6_000_000, 3_000_000);
    let options = VideoAbOptions {
        pattern: VideoAbPattern::Asymmetric,
        duration_a_us: 4_000_000,
        duration_b_us: 1_500_000,
        audio_mode: VideoAbAudioMode::Mute,
    };
    let preview = composition
        .preview_video_ab_assembly_with_options("video-a", "video-b", options)
        .unwrap();
    assert_eq!(preview.duration_us, 9_000_000);
    assert_eq!(preview.segment_count, 4);

    let result = composition
        .assemble_video_ab_with_options("video-a", "video-b", options)
        .unwrap();
    assert_eq!(result.duration_us, 9_000_000);
    assert_eq!(result.clip_ids.len(), 4);

    let segments = result
        .clip_ids
        .iter()
        .map(|clip_id| {
            composition
                .video_clips
                .iter()
                .find(|clip| clip.clip_id == *clip_id)
                .unwrap()
        })
        .collect::<Vec<_>>();
    assert_eq!(
        segments
            .iter()
            .map(|clip| (clip.asset_id.as_str(), clip.duration_us))
            .collect::<Vec<_>>(),
        [
            ("video-asset", 4_000_000),
            ("video-asset-b", 1_500_000),
            ("video-asset", 2_000_000),
            ("video-asset-b", 1_500_000),
        ]
    );
    assert!(composition.validate().is_ok());
}

#[test]
fn video_ab_keep_audio_a_preserves_audio_on_a_and_mutes_b() {
    let mut composition = video_ab_composition(6_000_000, 6_000_000);
    let options = VideoAbOptions {
        pattern: VideoAbPattern::Regular,
        duration_a_us: 3_000_000,
        duration_b_us: 3_000_000,
        audio_mode: VideoAbAudioMode::KeepAudioA,
    };

    let result = composition
        .assemble_video_ab_with_options("video-a", "video-b", options)
        .unwrap();

    for (i, clip_id) in result.clip_ids.iter().enumerate() {
        let clip = composition
            .video_clips
            .iter()
            .find(|c| &c.clip_id == clip_id)
            .unwrap();
        if clip.asset_id == "video-asset" {
            assert!(
                !composition.source_audio_is_muted(clip_id),
                "Segment A at index {i} should keep audio"
            );
        } else {
            assert!(
                composition.source_audio_is_muted(clip_id),
                "Segment B at index {i} should be muted"
            );
        }
    }
    assert!(composition.validate().is_ok());
}

#[test]
fn video_ab_crescendo_pattern_decreases_block_durations() {
    let mut composition = video_ab_composition(8_000_000, 8_000_000);
    let options = VideoAbOptions {
        pattern: VideoAbPattern::Crescendo,
        duration_a_us: 4_000_000,
        duration_b_us: 4_000_000,
        audio_mode: VideoAbAudioMode::Alternate,
    };

    let result = composition
        .assemble_video_ab_with_options("video-a", "video-b", options)
        .unwrap();
    assert_eq!(result.duration_us, 16_000_000);
    let segments = result
        .clip_ids
        .iter()
        .map(|clip_id| {
            composition
                .video_clips
                .iter()
                .find(|clip| clip.clip_id == *clip_id)
                .unwrap()
        })
        .collect::<Vec<_>>();

    let a_segments = segments
        .iter()
        .filter(|c| c.asset_id == "video-asset")
        .collect::<Vec<_>>();
    assert!(a_segments.len() >= 2);
    assert!(a_segments[0].duration_us > a_segments[a_segments.len() - 1].duration_us);
    assert!(composition.validate().is_ok());
}

#[test]
fn source_audio_mute_survives_split_and_is_removed_with_a_deleted_segment() {
    let mut composition = video_ab_composition(6_000_000, 6_000_000);
    composition
        .source_audio_muted_clip_ids
        .insert("video-a".into());

    let split_id = composition
        .apply_timeline_edit(&TimelineEdit::Split {
            clip_id: "video-a".into(),
            at_us: 5_000_000,
        })
        .unwrap()
        .unwrap();
    assert!(composition.source_audio_is_muted("video-a"));
    assert!(composition.source_audio_is_muted(&split_id));

    composition
        .apply_timeline_edit(&TimelineEdit::Delete {
            clip_id: split_id.clone(),
            ripple: false,
        })
        .unwrap();
    assert!(!composition.source_audio_is_muted(&split_id));
    assert!(composition.validate().is_ok());
}

#[test]
fn ripple_delete_propagates_source_audio_mute_to_new_video_suffixes() {
    let mut clips = vec![VideoClip {
        clip_id: "muted-video".into(),
        asset_id: "video-asset".into(),
        track_id: "track-1".into(),
        start_us: 0,
        source_in_us: 0,
        duration_us: 12_000_000,
    }];
    let mut playback_rates = BTreeMap::new();
    let mut fit_modes = BTreeMap::new();
    let mut muted_clip_ids = std::collections::BTreeSet::from(["muted-video".into()]);
    let mut keyframe_plan = KeyframeRipplePlan::default();

    ripple_delete_video(
        &mut clips,
        &mut playback_rates,
        &mut fit_modes,
        &mut muted_clip_ids,
        "delete-me",
        3_000_000,
        6_000_000,
        &mut keyframe_plan,
        None,
    );

    assert_eq!(clips.len(), 2);
    assert!(muted_clip_ids.contains("muted-video"));
    assert!(
        clips
            .iter()
            .all(|clip| muted_clip_ids.contains(&clip.clip_id))
    );
}

#[test]
fn ripple_delete_preserves_video_fit_mode_on_new_video_suffixes() {
    let mut composition = sample_composition();
    composition.video_clips[0].start_us = 0;
    composition.video_clips[0].source_in_us = 0;
    composition.video_clips[0].duration_us = 12_000_000;
    composition.audio_clips[0].start_us = 3_000_000;
    composition.audio_clips[0].source_in_us = 0;
    composition.audio_clips[0].duration_us = 3_000_000;
    composition
        .apply_timeline_edit(&TimelineEdit::SetFramingMode {
            clip_id: "video-a".into(),
            fit_mode: MediaFitMode::Cover,
            background_mode: CanvasBackgroundMode::Blur,
        })
        .unwrap();

    composition
        .apply_timeline_edit(&TimelineEdit::Delete {
            clip_id: "audio-a".into(),
            ripple: true,
        })
        .unwrap();

    assert_eq!(composition.video_clips.len(), 2);
    assert_eq!(composition.video_fit_mode("video-a"), MediaFitMode::Cover);
    assert_eq!(
        composition.canvas_background_mode("video-a"),
        CanvasBackgroundMode::Blur
    );
    let suffix = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id != "video-a")
        .unwrap();
    assert_eq!(
        composition.video_fit_mode(&suffix.clip_id),
        MediaFitMode::Cover
    );
    assert_eq!(
        composition.canvas_background_mode(&suffix.clip_id),
        CanvasBackgroundMode::Blur
    );
    assert!(composition.validate().is_ok());
}

#[test]
fn video_ab_keeps_partial_tail_blocks_source_in_and_playback_rates() {
    let mut composition = video_ab_composition(8_000_000, 5_000_000);
    let original_audio = composition.audio_clips[0].clone();

    let result = composition.assemble_video_ab("video-a", "video-b").unwrap();

    assert_eq!(result.duration_us, 13_000_000);
    assert_eq!(result.clip_ids.len(), 5);
    let segments = result
        .clip_ids
        .iter()
        .map(|clip_id| {
            composition
                .video_clips
                .iter()
                .find(|clip| clip.clip_id == *clip_id)
                .unwrap()
        })
        .collect::<Vec<_>>();
    assert_eq!(
        segments
            .iter()
            .map(|clip| (clip.start_us, clip.duration_us))
            .collect::<Vec<_>>(),
        [
            (2_000_000, 3_000_000),
            (5_000_000, 3_000_000),
            (8_000_000, 3_000_000),
            (11_000_000, 2_000_000),
            (13_000_000, 2_000_000),
        ]
    );
    assert_eq!(
        segments
            .iter()
            .map(|clip| clip.source_in_us)
            .collect::<Vec<_>>(),
        [5_000_000, 1_000_000, 9_500_000, 2_500_000, 14_000_000]
    );
    assert_eq!(composition.video_playback_rate(&result.clip_ids[0]), 1.5);
    assert_eq!(composition.video_playback_rate(&result.clip_ids[2]), 1.5);
    assert_eq!(composition.video_playback_rate(&result.clip_ids[4]), 1.5);
    assert_eq!(composition.video_playback_rate(&result.clip_ids[1]), 0.5);
    assert_eq!(composition.video_playback_rate(&result.clip_ids[3]), 0.5);
    assert_eq!(composition.audio_clips[0], original_audio);
    assert!(composition.validate().is_ok());
}

#[test]
fn video_ab_keeps_long_tail_in_three_second_blocks_after_one_source_ends() {
    let composition = sample_composition();
    for (duration_a_us, duration_b_us, expected) in [
        (
            3_000_000,
            10_000_000,
            vec![
                (VideoAbSource::A, 3_000_000),
                (VideoAbSource::B, 3_000_000),
                (VideoAbSource::B, 3_000_000),
                (VideoAbSource::B, 3_000_000),
                (VideoAbSource::B, 1_000_000),
            ],
        ),
        (
            10_000_000,
            3_000_000,
            vec![
                (VideoAbSource::A, 3_000_000),
                (VideoAbSource::B, 3_000_000),
                (VideoAbSource::A, 3_000_000),
                (VideoAbSource::A, 3_000_000),
                (VideoAbSource::A, 1_000_000),
            ],
        ),
    ] {
        let plan = plan_video_ab_segments(
            &composition,
            duration_a_us,
            duration_b_us,
            VIDEO_AB_BLOCK_DURATION_US,
        )
        .unwrap();
        assert_eq!(
            plan.iter()
                .map(|segment| (segment.source, segment.duration_us))
                .collect::<Vec<_>>(),
            expected
        );
    }
}

#[test]
fn video_ab_preserves_exact_pair_bounds_with_fractional_composition_cadence() {
    let mut composition = video_ab_composition(20_000_000, 20_000_000);
    composition.fps_num = 47;
    composition.fps_den = 2;
    let start_a_frame = 17;
    let end_a_frame = start_a_frame + 240;
    let end_b_frame = end_a_frame + 150;
    let start_a_us = frame_to_us(&composition, start_a_frame) + 1;
    let start_b_us = start_a_us + frame_to_us(&composition, end_a_frame)
        - frame_to_us(&composition, start_a_frame);
    let end_b_us = start_b_us + frame_to_us(&composition, end_b_frame)
        - frame_to_us(&composition, end_a_frame);
    let clip_a = composition
        .video_clips
        .iter_mut()
        .find(|clip| clip.clip_id == "video-a")
        .unwrap();
    clip_a.start_us = start_a_us;
    clip_a.duration_us = start_b_us - start_a_us;
    let clip_b = composition
        .video_clips
        .iter_mut()
        .find(|clip| clip.clip_id == "video-b")
        .unwrap();
    clip_b.start_us = start_b_us;
    clip_b.duration_us = end_b_us - start_b_us;
    composition.validate().unwrap();

    let result = composition.assemble_video_ab("video-a", "video-b").unwrap();
    assert_eq!(result.start_us, start_a_us);
    assert_eq!(result.duration_us, end_b_us - start_a_us);
    let segments = result
        .clip_ids
        .iter()
        .map(|clip_id| {
            composition
                .video_clips
                .iter()
                .find(|clip| clip.clip_id == *clip_id)
                .unwrap()
        })
        .collect::<Vec<_>>();
    let mut cursor_us = start_a_us;
    for segment in &segments {
        assert_eq!(segment.start_us, cursor_us);
        cursor_us += segment.duration_us;
    }
    assert_eq!(cursor_us, end_b_us);
    let second_a = segments
        .iter()
        .filter(|clip| clip.asset_id == "video-asset")
        .nth(1)
        .unwrap();
    assert_eq!(
        second_a.source_in_us,
        5_000_000 + scale_video_time_us(frame_to_us(&composition, 71), 1.5)
    );
}

#[test]
fn video_ab_preserves_cubic_keyframes_across_frame_aligned_splits() {
    let mut composition = video_ab_composition(8_000_000, 6_000_000);
    composition.fps_num = 47;
    composition.fps_den = 2;
    composition.keyframes = vec![
        CompositionKeyframe {
            keyframe_id: "opacity-start".into(),
            clip_id: "video-a".into(),
            property: AnimationProperty::Opacity,
            frame: 0,
            value: 0.0,
            interpolation: KeyframeInterpolation::CubicBezier {
                x1: 0.2,
                y1: 0.1,
                x2: 0.8,
                y2: 0.9,
            },
        },
        CompositionKeyframe {
            keyframe_id: "opacity-end".into(),
            clip_id: "video-a".into(),
            property: AnimationProperty::Opacity,
            frame: 94,
            value: 1.0,
            interpolation: KeyframeInterpolation::Linear,
        },
    ];
    composition.validate().unwrap();
    let sample_times = [23, 47, 70].map(|frame| frame_to_us(&composition, frame));
    let expected_values = sample_times.map(|time_us| {
        crate::editing_studio::animation::evaluate_property(
            &composition,
            "video-a",
            AnimationProperty::Opacity,
            time_us,
        )
    });
    let source_split_time_us = frame_to_us(&composition, 71);
    let suffix_sample_frames = [1, 7, 15, 22];
    let suffix_sample_times =
        suffix_sample_frames.map(|frame| frame_to_us(&composition, frame));
    let expected_suffix_values = suffix_sample_times.map(|local_time_us| {
        crate::editing_studio::animation::evaluate_property(
            &composition,
            "video-a",
            AnimationProperty::Opacity,
            source_split_time_us + local_time_us,
        )
    });

    let result = composition.assemble_video_ab("video-a", "video-b").unwrap();
    let first_a = &result.clip_ids[0];
    let first_a_keys = composition
        .keyframes
        .iter()
        .filter(|key| key.clip_id == *first_a)
        .collect::<Vec<_>>();
    for (time_us, expected) in sample_times.into_iter().zip(expected_values) {
        let actual = crate::editing_studio::animation::evaluate_property(
            &composition,
            first_a,
            AnimationProperty::Opacity,
            time_us,
        );
        assert!(
            (actual - expected).abs() < 1e-9,
            "l’animation dérive à {time_us} µs : attendu {expected:.12}, obtenu {actual:.12}; clés={first_a_keys:?}"
        );
    }

    let second_a = result
        .clip_ids
        .iter()
        .filter(|clip_id| {
            composition
                .video_clips
                .iter()
                .find(|clip| &clip.clip_id == *clip_id)
                .is_some_and(|clip| clip.asset_id == "video-asset")
        })
        .nth(1)
        .unwrap();
    let local_key_time_us = frame_to_us(&composition, 94 - 71);
    let end_keyframe = composition
        .keyframes
        .iter()
        .find(|key| &key.clip_id == second_a && key.frame == 94 - 71)
        .expect("l’image clé de fin doit rester à son image locale exacte");
    assert_eq!(end_keyframe.value, 1.0);
    assert_eq!(
        crate::editing_studio::animation::evaluate_property(
            &composition,
            second_a,
            AnimationProperty::Opacity,
            local_key_time_us + 1,
        ),
        1.0
    );
    for (local_time_us, expected) in suffix_sample_times.into_iter().zip(expected_suffix_values)
    {
        let actual = crate::editing_studio::animation::evaluate_property(
            &composition,
            second_a,
            AnimationProperty::Opacity,
            local_time_us,
        );
        assert!(
            (actual - expected).abs() < 1e-6,
            "l’animation dérive dans le suffixe à {local_time_us} µs : attendu {expected:.12}, obtenu {actual:.12}"
        );
    }
}

#[test]
fn video_ab_keeps_partial_source_segments_within_the_original_asset_bounds() {
    let mut composition = video_ab_composition(6_000_000, 6_000_000);
    composition.fps_num = 47;
    composition.fps_den = 2;
    let source_frames = 142;
    let source_start_us = frame_to_us(&composition, 0);
    let source_end_us = frame_to_us(&composition, source_frames);
    let pair_end_us = frame_to_us(&composition, source_frames * 2);
    let playback_rate = 0.3333335;
    let clip_a = composition
        .video_clips
        .iter_mut()
        .find(|clip| clip.clip_id == "video-a")
        .unwrap();
    clip_a.start_us = source_start_us;
    clip_a.source_in_us = 0;
    clip_a.duration_us = source_end_us - source_start_us;
    let source_asset_duration_us = scale_video_time_us(clip_a.duration_us, playback_rate);
    let clip_b = composition
        .video_clips
        .iter_mut()
        .find(|clip| clip.clip_id == "video-b")
        .unwrap();
    clip_b.start_us = source_end_us;
    clip_b.duration_us = pair_end_us - source_end_us;
    composition
        .video_playback_rates
        .insert("video-a".into(), playback_rate);
    composition
        .assets
        .iter_mut()
        .find(|asset| asset.asset_id == "video-asset")
        .unwrap()
        .duration_us = source_asset_duration_us;
    composition.validate().unwrap();

    let result = composition.assemble_video_ab("video-a", "video-b").unwrap();

    let a_segments = result
        .clip_ids
        .iter()
        .filter_map(|clip_id| {
            composition
                .video_clips
                .iter()
                .find(|clip| clip.clip_id == *clip_id && clip.asset_id == "video-asset")
        })
        .collect::<Vec<_>>();
    assert_eq!(a_segments.len(), 2);
    assert_eq!(source_asset_duration_us, 2_014_185);
    for segment in &a_segments {
        let source_out_us =
            segment.source_in_us + scale_video_time_us(segment.duration_us, playback_rate);
        assert!(source_out_us <= source_asset_duration_us);
    }
    assert_eq!(
        a_segments
            .iter()
            .map(|segment| {
                segment.source_in_us + scale_video_time_us(segment.duration_us, playback_rate)
            })
            .max(),
        Some(source_asset_duration_us)
    );
    assert!(composition.validate().is_ok());
}

#[test]
fn video_ab_accepts_unaligned_timeline_bounds_and_preserves_source_offsets() {
    for unalign_start in [true, false] {
        let mut composition = video_ab_composition(6_000_000, 6_000_000);
        for clip_id in ["video-a", "video-b"] {
            composition
                .video_clips
                .iter_mut()
                .find(|clip| clip.clip_id == clip_id)
                .unwrap()
                .source_in_us += 1;
        }
        let pair_start_us = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == "video-a")
            .unwrap()
            .start_us;
        if unalign_start {
            composition
                .video_clips
                .iter_mut()
                .find(|clip| clip.clip_id == "video-a")
                .unwrap()
                .start_us += 1;
            composition
                .video_clips
                .iter_mut()
                .find(|clip| clip.clip_id == "video-b")
                .unwrap()
                .start_us += 1;
        } else {
            composition
                .video_clips
                .iter_mut()
                .find(|clip| clip.clip_id == "video-b")
                .unwrap()
                .duration_us += 1;
        }
        let following_start_us = {
            let clip_b = composition
                .video_clips
                .iter()
                .find(|clip| clip.clip_id == "video-b")
                .unwrap();
            clip_b.start_us + clip_b.duration_us
        };
        composition.video_clips.push(VideoClip {
            clip_id: "video-after".into(),
            asset_id: "video-asset-b".into(),
            track_id: "track-1".into(),
            start_us: following_start_us,
            source_in_us: 0,
            duration_us: 1_000_000,
        });
        composition.sequences[0].clip_ids.push("video-after".into());
        composition.validate().unwrap();
        let expected_start_us = pair_start_us + i64::from(unalign_start);
        let expected_duration_us = if unalign_start {
            12_000_000
        } else {
            12_000_001
        };
        let preview = composition
            .preview_video_ab_assembly("video-a", "video-b")
            .unwrap();
        assert_eq!(preview.start_us, expected_start_us);
        assert_eq!(preview.duration_us, expected_duration_us);

        let result = composition.assemble_video_ab("video-a", "video-b").unwrap();
        assert_eq!(result.start_us, expected_start_us);
        assert_eq!(result.duration_us, expected_duration_us);
        let first = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == result.clip_ids[0])
            .unwrap();
        let last = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == *result.clip_ids.last().unwrap())
            .unwrap();
        assert_eq!(first.start_us, expected_start_us);
        assert_eq!(
            last.start_us + last.duration_us,
            expected_start_us + expected_duration_us
        );
        let source_in_by_id = result
            .clip_ids
            .iter()
            .map(|clip_id| {
                let clip = composition
                    .video_clips
                    .iter()
                    .find(|clip| clip.clip_id == *clip_id)
                    .unwrap();
                (clip.asset_id.as_str(), clip.source_in_us)
            })
            .collect::<Vec<_>>();
        let expected_source_in_by_id = vec![
            ("video-asset", 5_000_001),
            ("video-asset-b", 1_000_001),
            ("video-asset", 9_500_001),
            ("video-asset-b", 2_500_001),
        ];
        assert_eq!(source_in_by_id, expected_source_in_by_id);
        assert_eq!(
            composition
                .video_clips
                .iter()
                .find(|clip| clip.clip_id == "video-after")
                .unwrap()
                .start_us,
            following_start_us
        );
        assert!(composition.validate().is_ok());
    }
}

#[test]
fn video_ab_allows_two_occurrences_of_the_same_media_and_keeps_pair_position() {
    let mut composition = video_ab_composition(6_000_000, 6_000_000);
    composition
        .video_clips
        .iter_mut()
        .find(|clip| clip.clip_id == "video-b")
        .unwrap()
        .asset_id = "video-asset".into();
    composition
        .sequences
        .iter_mut()
        .find(|sequence| sequence.sequence_id == "sequence-ab")
        .unwrap()
        .clip_ids = vec!["video-a".into(), "video-b".into()];
    composition
        .video_clips
        .iter_mut()
        .find(|clip| clip.clip_id == "video-a")
        .unwrap()
        .start_us = 2_000_000;
    composition
        .video_clips
        .iter_mut()
        .find(|clip| clip.clip_id == "video-b")
        .unwrap()
        .start_us = 8_000_000;
    composition.validate().unwrap();

    let result = composition.assemble_video_ab("video-a", "video-b").unwrap();

    assert_eq!(result.start_us, 2_000_000);
    assert_eq!(composition.sequences[0].clip_ids, result.clip_ids);
    assert_eq!(
        composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == result.first_clip_id)
            .unwrap()
            .asset_id,
        "video-asset"
    );
    assert!(composition.validate().is_ok());
}

#[test]
fn video_ab_allows_reversed_roles_and_keeps_the_earlier_pair_position() {
    let mut composition = video_ab_composition(6_000_000, 6_000_000);
    composition
        .sequences
        .iter_mut()
        .find(|sequence| sequence.sequence_id == "sequence-ab")
        .unwrap()
        .clip_ids = vec!["video-b".into(), "video-a".into()];
    composition
        .video_clips
        .iter_mut()
        .find(|clip| clip.clip_id == "video-a")
        .unwrap()
        .start_us = 8_000_000;
    composition
        .video_clips
        .iter_mut()
        .find(|clip| clip.clip_id == "video-b")
        .unwrap()
        .start_us = 2_000_000;
    composition.validate().unwrap();

    let result = composition.assemble_video_ab("video-a", "video-b").unwrap();

    assert_eq!(result.start_us, 2_000_000);
    assert_eq!(composition.sequences[0].clip_ids, result.clip_ids);
    assert_eq!(
        composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == result.clip_ids[0])
            .unwrap()
            .asset_id,
        "video-asset"
    );
    assert_eq!(
        composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == result.clip_ids[1])
            .unwrap()
            .asset_id,
        "video-asset-b"
    );
    assert!(composition.validate().is_ok());
}

#[test]
fn video_ab_rejects_missing_media_without_mutating_the_composition() {
    let mut composition = video_ab_composition(6_000_000, 6_000_000);
    composition
        .assets
        .iter_mut()
        .find(|asset| asset.asset_id == "video-asset-b")
        .unwrap()
        .path = std::env::temp_dir()
        .join(format!("missing-video-ab-{}.mp4", uuid::Uuid::new_v4()))
        .to_string_lossy()
        .into_owned();
    let before = composition.clone();

    let preview_error = composition
        .preview_video_ab_assembly("video-a", "video-b")
        .unwrap_err();
    assert_eq!(
        preview_error,
        "Le fichier média vidéo de A ou B est manquant ou inaccessible."
    );
    let assembly_error = composition
        .assemble_video_ab("video-a", "video-b")
        .unwrap_err();
    assert_eq!(
        assembly_error,
        "Le fichier média vidéo de A ou B est manquant ou inaccessible."
    );
    assert_eq!(composition, before);
}

#[test]
fn video_ab_rejects_ineligible_pairs_without_partial_mutation() {
    let mut identical = video_ab_composition(6_000_000, 6_000_000);
    let before = identical.clone();
    assert_eq!(
        identical
            .assemble_video_ab("video-a", "video-a")
            .unwrap_err(),
        "Choisis deux occurrences vidéo différentes pour A et B."
    );
    assert_eq!(identical, before);

    let mut non_adjacent = video_ab_composition(6_000_000, 6_000_000);
    let middle_start_us = 8_000_000;
    non_adjacent
        .video_clips
        .iter_mut()
        .find(|clip| clip.clip_id == "video-b")
        .unwrap()
        .start_us += 1_000_000;
    non_adjacent.video_clips.push(VideoClip {
        clip_id: "video-middle".into(),
        asset_id: "video-asset-b".into(),
        track_id: "track-1".into(),
        start_us: middle_start_us,
        source_in_us: 0,
        duration_us: 1_000_000,
    });
    non_adjacent.sequences[0].clip_ids =
        vec!["video-a".into(), "video-middle".into(), "video-b".into()];
    non_adjacent.validate().unwrap();
    let before = non_adjacent.clone();
    let error = non_adjacent
        .assemble_video_ab("video-a", "video-b")
        .unwrap_err();
    assert_eq!(
        error,
        "A et B doivent être deux clips voisins dans la séquence."
    );
    assert_eq!(non_adjacent, before);

    let mut locked = video_ab_composition(6_000_000, 6_000_000);
    locked.tracks[0].locked = true;
    let before = locked.clone();
    assert_eq!(
        locked.assemble_video_ab("video-a", "video-b").unwrap_err(),
        "Déverrouille la piste vidéo de A et B pour créer l’alternance."
    );
    assert_eq!(locked, before);

    let mut no_sequence = video_ab_composition(6_000_000, 6_000_000);
    no_sequence.sequences.clear();
    let before = no_sequence.clone();
    assert_eq!(
        no_sequence
            .assemble_video_ab("video-a", "video-b")
            .unwrap_err(),
        "Place A et B dans la même séquence narrative depuis l’onglet Séquences, puis sélectionne-les à nouveau."
    );
    assert_eq!(no_sequence, before);

    let mut different_sequences = video_ab_composition(6_000_000, 6_000_000);
    different_sequences.sequences = vec![
        CompositionSequence {
            sequence_id: "sequence-a".into(),
            name: "A".into(),
            clip_ids: vec!["video-a".into()],
        },
        CompositionSequence {
            sequence_id: "sequence-b".into(),
            name: "B".into(),
            clip_ids: vec!["video-b".into()],
        },
    ];
    different_sequences.validate().unwrap();
    let before = different_sequences.clone();
    assert_eq!(
        different_sequences
            .assemble_video_ab("video-a", "video-b")
            .unwrap_err(),
        "Place A et B dans la même séquence narrative depuis l’onglet Séquences, puis sélectionne-les à nouveau."
    );
    assert_eq!(different_sequences, before);

    let mut wrong_kind = video_ab_composition(6_000_000, 6_000_000);
    let before = wrong_kind.clone();
    assert_eq!(
        wrong_kind
            .assemble_video_ab("text-a", "video-b")
            .unwrap_err(),
        "Le clip A n’est plus une vidéo de cette composition."
    );
    assert_eq!(wrong_kind, before);

    let mut linked = video_ab_composition(6_000_000, 6_000_000);
    linked.link_clips("video-a", "text-a").unwrap();
    let before = linked.clone();
    assert_eq!(
        linked.assemble_video_ab("video-a", "video-b").unwrap_err(),
        "A ou B appartient à un groupe lié que l’alternance ne peut pas conserver sans modifier les autres clips."
    );
    assert_eq!(linked, before);

    let mut linked_pair = video_ab_composition(6_000_000, 6_000_000);
    linked_pair.link_clips("video-a", "video-b").unwrap();
    let before = linked_pair.clone();
    assert_eq!(
        linked_pair
            .assemble_video_ab("video-a", "video-b")
            .unwrap_err(),
        "A ou B appartient à un groupe lié que l’alternance ne peut pas conserver sans modifier les autres clips."
    );
    assert_eq!(linked_pair, before);
}

#[test]
fn video_ab_checks_clip_limit_before_splitting() {
    let mut composition = video_ab_composition(6_000_000, 6_000_000);
    let existing_clip_count = composition.video_clips.len()
        + composition.image_clips.len()
        + composition.text_clips.len()
        + composition.audio_clips.len();
    let filler_count = MAX_CLIPS - existing_clip_count;
    for index in 0..filler_count {
        composition.text_clips.push(TextClip {
            clip_id: format!("filler-{index}"),
            track_id: "track-text".into(),
            start_us: 20_000_000 + index as i64,
            duration_us: 1,
            text: "x".into(),
            font_size_px: 8.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: crate::editing_studio::TextAlignment::Center,
            bold: false,
            box_style: None,
        });
    }
    composition.validate().unwrap();
    let before = composition.clone();

    let error = composition
        .assemble_video_ab("video-a", "video-b")
        .unwrap_err();

    assert_eq!(
        error,
        format!(
            "L’alternance demanderait 2 segments supplémentaires et dépasserait la limite de {MAX_CLIPS} clips."
        )
    );
    assert_eq!(composition, before);
}

#[test]
fn clip_disable_toggle_roundtrips_and_follows_split_and_delete() {
    let mut composition = sample_composition();
    assert!(!composition.clip_is_disabled("video-a"));

    composition
        .apply_timeline_edit(&TimelineEdit::SetClipsEnabled {
            clip_ids: vec!["video-a".into(), "audio-a".into()],
            enabled: false,
        })
        .unwrap();
    assert!(composition.clip_is_disabled("video-a"));
    assert!(composition.clip_is_disabled("audio-a"));

    let second_id = composition
        .apply_timeline_edit(&TimelineEdit::Split {
            clip_id: "video-a".into(),
            at_us: 4_000_000,
        })
        .unwrap()
        .expect("une scission renvoie l’identifiant du second segment");
    assert!(composition.clip_is_disabled(&second_id));

    composition
        .apply_timeline_edit(&TimelineEdit::Delete {
            clip_id: "video-a".into(),
            ripple: false,
        })
        .unwrap();
    assert!(
        !composition.disabled_clip_ids.contains("video-a"),
        "un clip supprimé ne doit pas laisser d’état orphelin"
    );
    assert!(composition.clip_is_disabled(&second_id));

    composition
        .apply_timeline_edit(&TimelineEdit::SetClipsEnabled {
            clip_ids: vec!["audio-a".into()],
            enabled: true,
        })
        .unwrap();
    assert!(!composition.clip_is_disabled("audio-a"));
}

#[test]
fn clip_disable_rejects_empty_and_unknown_selection() {
    let mut composition = sample_composition();
    let error = composition
        .apply_timeline_edit(&TimelineEdit::SetClipsEnabled {
            clip_ids: Vec::new(),
            enabled: false,
        })
        .unwrap_err();
    assert_eq!(
        error,
        "Sélectionne au moins un clip pour l’activer ou le désactiver."
    );

    let before = composition.clone();
    let error = composition
        .apply_timeline_edit(&TimelineEdit::SetClipsEnabled {
            clip_ids: vec!["missing-clip".into()],
            enabled: false,
        })
        .unwrap_err();
    assert_eq!(
        error,
        "Un des clips sélectionnés n’existe plus dans ce montage."
    );
    assert_eq!(composition, before);
}

#[test]
fn extract_video_audio_adds_synced_clip_and_silences_source() {
    let mut composition = sample_composition();
    let asset_count = composition.assets.len();

    composition
        .apply_timeline_edit(&TimelineEdit::ExtractVideoAudio {
            video_clip_id: "video-a".into(),
            audio_clip_id: "extracted-a".into(),
            target_track_id: "track-1".into(),
        })
        .unwrap();

    let extracted = composition
        .audio_clips
        .iter()
        .find(|clip| clip.clip_id == "extracted-a")
        .expect("le clip audio extrait existe sur la timeline");
    assert_eq!(extracted.start_us, 2_000_000);
    assert_eq!(extracted.source_in_us, 5_000_000);
    assert_eq!(extracted.duration_us, 4_000_000);
    assert_eq!(composition.assets.len(), asset_count + 1);
    let extracted_asset = composition
        .asset(&extracted.asset_id)
        .expect("le média audio extrait est enregistré");
    assert_eq!(extracted_asset.kind, CompositionAssetKind::Audio);
    assert_eq!(extracted_asset.path, "source.mp4");
    assert!(composition.source_audio_is_muted("video-a"));
}

#[test]
fn extract_video_audio_keeps_the_timeline_slot_of_a_sped_up_clip() {
    let mut composition = sample_composition();
    composition
        .apply_timeline_edit(&TimelineEdit::SetPlaybackRate {
            clip_id: "video-a".into(),
            playback_rate: 2.0,
        })
        .unwrap();
    let video_a = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == "video-a")
        .expect("video-a est toujours présent");
    // Speeding up keeps the consumed source span and halves the timeline duration.
    assert_eq!(video_a.duration_us, 2_000_000);
    let slot_us = (video_a.start_us, video_a.duration_us);

    composition
        .apply_timeline_edit(&TimelineEdit::ExtractVideoAudio {
            video_clip_id: "video-a".into(),
            audio_clip_id: "extracted-a".into(),
            target_track_id: "track-1".into(),
        })
        .unwrap();

    let extracted = composition
        .audio_clips
        .iter()
        .find(|clip| clip.clip_id == "extracted-a")
        .expect("le clip audio extrait existe sur la timeline");
    assert_eq!(extracted.start_us, slot_us.0);
    assert_eq!(extracted.duration_us, slot_us.1);
}

#[test]
fn extract_video_audio_rejects_non_video_and_duplicate_ids() {
    let mut composition = sample_composition();
    let error = composition
        .apply_timeline_edit(&TimelineEdit::ExtractVideoAudio {
            video_clip_id: "audio-a".into(),
            audio_clip_id: "extracted-a".into(),
            target_track_id: "track-1".into(),
        })
        .unwrap_err();
    assert_eq!(error, "Seul un clip vidéo permet d’extraire le son.");

    let error = composition
        .apply_timeline_edit(&TimelineEdit::ExtractVideoAudio {
            video_clip_id: "video-a".into(),
            audio_clip_id: "audio-a".into(),
            target_track_id: "track-1".into(),
        })
        .unwrap_err();
    assert_eq!(
        error,
        "L’identifiant du clip audio extrait est déjà utilisé."
    );
}

#[test]
fn replace_clip_asset_rebinds_only_the_target_clip() {
    let mut composition = sample_composition();
    composition.video_clips.push(VideoClip {
        clip_id: "video-b".into(),
        asset_id: "video-asset".into(),
        track_id: "track-1".into(),
        start_us: 6_000_000,
        source_in_us: 0,
        duration_us: 3_000_000,
    });
    composition.assets.push(CompositionAsset {
        asset_id: "video-short".into(),
        kind: CompositionAssetKind::Video,
        name: "replacement.mp4".into(),
        path: "replacement.mp4".into(),
        sha256: "2".repeat(64),
        duration_us: 10_000_000,
        width: 1920,
        height: 1080,
        fps_num: 30,
        fps_den: 1,
        waveform_path: None,
        source_path: None,
    });
    composition.validate().unwrap();

    composition
        .apply_timeline_edit(&TimelineEdit::ReplaceClipAsset {
            clip_id: "video-a".into(),
            new_asset_id: "video-short".into(),
        })
        .unwrap();

    let video_a = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == "video-a")
        .expect("video-a est toujours présent");
    assert_eq!(video_a.asset_id, "video-short");
    assert_eq!(video_a.start_us, 2_000_000);
    assert_eq!(video_a.track_id, "track-1");
    assert_eq!(video_a.duration_us, 4_000_000);
    let video_b = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == "video-b")
        .expect("video-b est toujours présent");
    assert_eq!(
        video_b.asset_id, "video-asset",
        "un clip frère doit garder l’ancien média"
    );
    assert!(composition.asset("video-asset").is_some());
}

#[test]
fn replace_clip_asset_enforces_kind_and_media_bounds() {
    let mut composition = sample_composition();
    composition.assets.push(CompositionAsset {
        asset_id: "video-tiny".into(),
        kind: CompositionAssetKind::Video,
        name: "tiny.mp4".into(),
        path: "tiny.mp4".into(),
        sha256: "3".repeat(64),
        duration_us: 6_000_000,
        width: 1920,
        height: 1080,
        fps_num: 30,
        fps_den: 1,
        waveform_path: None,
        source_path: None,
    });

    let error = composition
        .apply_timeline_edit(&TimelineEdit::ReplaceClipAsset {
            clip_id: "text-a".into(),
            new_asset_id: "video-tiny".into(),
        })
        .unwrap_err();
    assert_eq!(
        error,
        "Ce type de clip ne possède pas de fichier média remplaçable."
    );

    let error = composition
        .apply_timeline_edit(&TimelineEdit::ReplaceClipAsset {
            clip_id: "audio-a".into(),
            new_asset_id: "video-tiny".into(),
        })
        .unwrap_err();
    assert_eq!(
        error,
        "Un clip audio doit être remplacé par un fichier audio."
    );

    composition
        .apply_timeline_edit(&TimelineEdit::ReplaceClipAsset {
            clip_id: "video-a".into(),
            new_asset_id: "video-tiny".into(),
        })
        .unwrap();
    let video_a = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == "video-a")
        .expect("video-a est toujours présent");
    // The source offset 5 s plus the original 4 s would overshoot a 6 s file.
    assert_eq!(video_a.source_in_us, 5_000_000);
    assert_eq!(video_a.duration_us, 1_000_000);
}

#[test]
fn replace_clip_asset_scales_the_slot_with_the_playback_rate() {
    fn with_short_rush() -> Composition {
        let mut composition = sample_composition();
        composition.assets.push(CompositionAsset {
            asset_id: "video-short".into(),
            kind: CompositionAssetKind::Video,
            name: "short.mp4".into(),
            path: "short.mp4".into(),
            sha256: "4".repeat(64),
            duration_us: 6_000_000,
            width: 1920,
            height: 1080,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
            source_path: None,
        });
        composition
    }
    let replace = TimelineEdit::ReplaceClipAsset {
        clip_id: "video-a".into(),
        new_asset_id: "video-short".into(),
    };

    // Half speed: the 4 s of consumed source now occupy 8 s, and the single remaining
    // second of the replacement file only covers 2 s of slow-motion picture.
    let mut slowed = with_short_rush();
    slowed
        .apply_timeline_edit(&TimelineEdit::SetPlaybackRate {
            clip_id: "video-a".into(),
            playback_rate: 0.5,
        })
        .unwrap();
    assert_eq!(
        slowed
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == "video-a")
            .expect("video-a est toujours présent")
            .duration_us,
        8_000_000
    );
    slowed.apply_timeline_edit(&replace).unwrap();
    assert_eq!(
        slowed
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == "video-a")
            .expect("video-a est toujours présent")
            .duration_us,
        2_000_000
    );

    // Double speed: the same remaining second only covers half a second of timeline.
    let mut sped = with_short_rush();
    sped.apply_timeline_edit(&TimelineEdit::SetPlaybackRate {
        clip_id: "video-a".into(),
        playback_rate: 2.0,
    })
    .unwrap();
    sped.apply_timeline_edit(&replace).unwrap();
    assert_eq!(
        sped.video_clips
            .iter()
            .find(|clip| clip.clip_id == "video-a")
            .expect("video-a est toujours présent")
            .duration_us,
        500_000
    );
}

#[test]
fn assemble_video_ab_timeline_edit_applies_and_validates_atomically() {
    let mut composition = video_ab_composition(6_000_000, 6_000_000);
    let edit: TimelineEdit = serde_json::from_value(serde_json::json!({
        "action": "assemble_video_ab",
        "clip_a_id": "video-a",
        "clip_b_id": "video-b",
        "pattern": "regular",
        "duration_a_us": 3_000_000_i64,
        "duration_b_us": 3_000_000_i64,
        "audio_mode": "keep_audio_a"
    }))
    .unwrap();

    let first_id = composition.apply_timeline_edit(&edit).unwrap();
    assert!(first_id.is_some());
    assert_eq!(composition.video_clips.len(), 4);
    assert!(composition.validate().is_ok());

    let snapshot_before_fail = composition.clone();
    let bad_edit: TimelineEdit = serde_json::from_value(serde_json::json!({
        "action": "assemble_video_ab",
        "clip_a_id": "video-a",
        "clip_b_id": "video-a"
    }))
    .unwrap();
    assert!(composition.apply_timeline_edit(&bad_edit).is_err());
    assert_eq!(composition, snapshot_before_fail);
}
