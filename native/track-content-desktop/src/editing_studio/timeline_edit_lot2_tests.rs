//! Tests for the Lot 2 timeline edits: render engine, text, audio, duplicates
//! and clip groups.
//!
//! Kept in a sibling file so `timeline_edit.rs` stays readable; included from
//! its test module.

use super::*;
use crate::editing_studio::{
    AudioClipKind, ClipVisualVariations, CompositionAsset, CompositionAssetKind,
    CompositionClipEffect, CompositionClipEffectKind, CompositionKeyframe, KeyframeInterpolation,
    TextAudioStudio, TextRole, TextTreatment,
};

fn video_asset() -> CompositionAsset {
    CompositionAsset {
        asset_id: "video-asset".into(),
        kind: CompositionAssetKind::Video,
        name: "source.mp4".into(),
        path: "source.mp4".into(),
        sha256: "0".repeat(64),
        duration_us: 30_000_000,
        width: 1920,
        height: 1080,
        fps_num: 30,
        fps_den: 1,
        waveform_path: None,
        source_path: None,
    }
}

fn composition_with_video() -> Composition {
    let mut composition = Composition::blank("project-a", "Lot 2");
    composition.assets.push(video_asset());
    composition.video_clips.push(VideoClip {
        clip_id: "video-a".into(),
        asset_id: "video-asset".into(),
        track_id: "track-1".into(),
        start_us: 2_000_000,
        source_in_us: 0,
        duration_us: 4_000_000,
    });
    composition
}

#[test]
fn render_engine_edit_roundtrips_and_validates() {
    let mut composition = composition_with_video();
    let edit: TimelineEdit =
        serde_json::from_str(r#"{"action":"set_render_engine","render_engine":"hyperframes"}"#)
            .expect("set_render_engine decodes");
    composition.apply_timeline_edit(&edit).unwrap();
    assert_eq!(
        composition.render_engine,
        CompositionRenderEngine::NativeUnified
    );

    let edit: TimelineEdit =
        serde_json::from_str(r#"{"action":"set_render_engine","render_engine":"pixi_webcodecs"}"#)
            .expect("set_render_engine decodes");
    composition.apply_timeline_edit(&edit).unwrap();
    assert_eq!(
        composition.render_engine,
        CompositionRenderEngine::NativeUnified
    );

    assert!(
        serde_json::from_str::<TimelineEdit>(
            r#"{"action":"set_render_engine","render_engine":"remotion"}"#
        )
        .is_err()
    );
}

#[test]
fn add_text_clip_uses_the_preset_defaults_then_applies_overrides() {
    let mut composition = composition_with_video();
    let edit: TimelineEdit = serde_json::from_str(
        r##"{"action":"add_text_clip","track_id":"track-1","start_us":1000000,"duration_us":2000000,
            "text":"Nouveau titre","preset":"main_title","font_size_px":104.0,"color_hex":"#00FF88",
            "x_percent":40.0,"y_percent":30.0,"alignment":"left","bold":false,
            "box_style":{"background_color_hex":"#000000","padding_x_px":8.0,"padding_y_px":4.0,"corner_radius_px":6.0}}"##,
    )
    .expect("add_text_clip decodes");
    let clip_id = composition
        .apply_timeline_edit(&edit)
        .unwrap()
        .expect("add_text_clip returns the new id");
    let clip = composition
        .text_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
        .expect("text clip added");
    assert_eq!(clip.text, "Nouveau titre");
    assert_eq!(clip.font_size_px, 104.0);
    assert_eq!(clip.color_hex, "#00FF88");
    assert_eq!(clip.x_percent, 40.0);
    assert_eq!(clip.y_percent, 30.0);
    assert_eq!(clip.alignment, TextAlignment::Left);
    assert!(!clip.bold);
    assert!(clip.box_style.is_some());

    let treatment = composition
        .text_audio
        .treatments
        .iter()
        .find(|treatment| treatment.clip_id == clip_id)
        .expect("main_title keeps its treatment");
    assert_eq!(treatment.font_weight, 800);
    assert!(treatment.outline.is_some());
}

#[test]
fn add_text_clip_rejects_unknown_track_locked_track_and_reused_id() {
    let mut composition = composition_with_video();
    let unknown = TimelineEdit::AddTextClip {
        clip_id: None,
        track_id: "track-missing".into(),
        start_us: 0,
        duration_us: 1_000_000,
        text: "Texte".into(),
        preset: None,
        font_size_px: None,
        color_hex: None,
        x_percent: None,
        y_percent: None,
        alignment: None,
        bold: None,
        box_style: None,
    };
    assert!(composition.apply_timeline_edit(&unknown).is_err());

    let reused = TimelineEdit::AddTextClip {
        clip_id: Some("video-a".into()),
        track_id: "track-1".into(),
        start_us: 0,
        duration_us: 1_000_000,
        text: "Texte".into(),
        preset: None,
        font_size_px: None,
        color_hex: None,
        x_percent: None,
        y_percent: None,
        alignment: None,
        bold: None,
        box_style: None,
    };
    assert!(composition.apply_timeline_edit(&reused).is_err());

    composition.tracks[0].locked = true;
    let locked = TimelineEdit::AddTextClip {
        clip_id: None,
        track_id: "track-1".into(),
        start_us: 0,
        duration_us: 1_000_000,
        text: "Texte".into(),
        preset: None,
        font_size_px: None,
        color_hex: None,
        x_percent: None,
        y_percent: None,
        alignment: None,
        bold: None,
        box_style: None,
    };
    assert!(composition.apply_timeline_edit(&locked).is_err());
    assert!(composition.text_clips.is_empty());
}

#[test]
fn update_text_clip_requires_a_field_and_can_clear_the_card() {
    let mut composition = composition_with_video();
    let added = composition
        .apply_timeline_edit(&TimelineEdit::AddTextClip {
            clip_id: Some("text-a".into()),
            track_id: "track-1".into(),
            start_us: 1_000_000,
            duration_us: 2_000_000,
            text: "Titre".into(),
            preset: None,
            font_size_px: None,
            color_hex: None,
            x_percent: None,
            y_percent: None,
            alignment: None,
            bold: None,
            box_style: Some(TextClipBoxStyle {
                width_percent: Some(40.0),
                height_percent: None,
                background_color_hex: Some("#000000".into()),
                border_color_hex: None,
                border_width_px: None,
                corner_radius_px: Some(6.0),
                padding_x_px: Some(8.0),
                padding_y_px: Some(4.0),
                procedural_flag_pattern: None,
                procedural_pattern: None,
                ..TextClipBoxStyle::default()
            }),
        })
        .unwrap()
        .expect("text added");
    assert_eq!(added, "text-a");

    let empty = TimelineEdit::UpdateTextClip {
        clip_id: "text-a".into(),
        text: None,
        font_size_px: None,
        color_hex: None,
        x_percent: None,
        y_percent: None,
        alignment: None,
        bold: None,
        box_style: None,
    };
    assert!(composition.apply_timeline_edit(&empty).is_err());

    composition
        .apply_timeline_edit(&TimelineEdit::UpdateTextClip {
            clip_id: "text-a".into(),
            text: Some("Après".into()),
            font_size_px: Some(64.0),
            color_hex: None,
            x_percent: None,
            y_percent: None,
            alignment: None,
            bold: None,
            box_style: Some(None),
        })
        .unwrap();
    let clip = composition
        .text_clips
        .iter()
        .find(|clip| clip.clip_id == "text-a")
        .unwrap();
    assert_eq!(clip.text, "Après");
    assert_eq!(clip.font_size_px, 64.0);
    assert!(clip.box_style.is_none());

    for font_size_px in [4.0, 1000.0] {
        assert!(
            composition
                .apply_timeline_edit(&TimelineEdit::UpdateTextClip {
                    clip_id: "text-a".into(),
                    text: None,
                    font_size_px: Some(font_size_px),
                    color_hex: None,
                    x_percent: None,
                    y_percent: None,
                    alignment: None,
                    bold: None,
                    box_style: None,
                })
                .is_err()
        );
    }
    assert!(
        composition
            .apply_timeline_edit(&TimelineEdit::UpdateTextClip {
                clip_id: "text-missing".into(),
                text: Some("Absent".into()),
                font_size_px: None,
                color_hex: None,
                x_percent: None,
                y_percent: None,
                alignment: None,
                bold: None,
                box_style: None,
            })
            .is_err()
    );
}

#[test]
fn set_audio_clip_updates_fields_and_keeps_fades_inside_the_clip() {
    let mut composition = composition_with_video();
    composition.assets.push(CompositionAsset {
        asset_id: "audio-asset".into(),
        kind: CompositionAssetKind::Audio,
        name: "voice.wav".into(),
        path: "voice.wav".into(),
        sha256: "1".repeat(64),
        duration_us: 10_000_000,
        width: 0,
        height: 0,
        fps_num: 0,
        fps_den: 1,
        waveform_path: None,
        source_path: None,
    });
    composition.audio_clips.push(AudioClip {
        clip_id: "audio-a".into(),
        asset_id: "audio-asset".into(),
        track_id: "track-1".into(),
        kind: AudioClipKind::Music,
        start_us: 7_000_000,
        source_in_us: 0,
        duration_us: 2_000_000,
        gain: 1.0,
        fade_in_us: 0,
        fade_out_us: 0,
        narration_text: String::new(),
        voiceover_generation: None,
    });

    composition
        .apply_timeline_edit(&TimelineEdit::SetAudioClip {
            clip_id: "audio-a".into(),
            kind: Some(AudioClipKind::Effect),
            gain: Some(2.5),
            fade_in_us: Some(500_000),
            fade_out_us: Some(1_000_000),
            narration_text: Some("Ambiance".into()),
        })
        .unwrap();
    let clip = &composition.audio_clips[0];
    assert_eq!(clip.kind, AudioClipKind::Effect);
    assert_eq!(clip.gain, 2.5);
    assert_eq!(clip.fade_in_us, 500_000);
    assert_eq!(clip.fade_out_us, 1_000_000);
    assert_eq!(clip.narration_text, "Ambiance");

    for (gain, fade_in_us, fade_out_us) in [
        (Some(5.0), None, None),
        (None, Some(2_500_000), None),
        (None, None, Some(2_500_000)),
    ] {
        assert!(
            composition
                .apply_timeline_edit(&TimelineEdit::SetAudioClip {
                    clip_id: "audio-a".into(),
                    kind: None,
                    gain,
                    fade_in_us,
                    fade_out_us,
                    narration_text: None,
                })
                .is_err()
        );
    }
    assert!(
        composition
            .apply_timeline_edit(&TimelineEdit::SetAudioClip {
                clip_id: "audio-a".into(),
                kind: None,
                gain: None,
                fade_in_us: None,
                fade_out_us: None,
                narration_text: None,
            })
            .is_err()
    );
    assert!(
        composition
            .apply_timeline_edit(&TimelineEdit::SetAudioClip {
                clip_id: "audio-missing".into(),
                kind: None,
                gain: Some(1.0),
                fade_in_us: None,
                fade_out_us: None,
                narration_text: None,
            })
            .is_err()
    );
}

#[test]
fn duplicate_clip_copies_presentation_settings_and_regenerates_keyframes() {
    let mut composition = composition_with_video();
    composition
        .video_playback_rates
        .insert("video-a".into(), 1.5);
    composition
        .visual_fit_modes
        .insert("video-a".into(), MediaFitMode::Contain);
    composition.clip_visual_variations.insert(
        "video-a".into(),
        ClipVisualVariations {
            flip_horizontal: false,
            reframe_crop: false,
            slow_zoom: true,
            subtle_look: false,
        },
    );
    composition.clip_effects.insert(
        "video-a".into(),
        vec![CompositionClipEffect {
            effect_id: "effect-a".into(),
            kind: CompositionClipEffectKind::Sepia,
            intensity: 0.4,
            enabled: true,
        }],
    );
    composition.disabled_clip_ids.insert("video-a".into());
    composition.keyframes.push(CompositionKeyframe {
        keyframe_id: "keyframe-a".into(),
        clip_id: "video-a".into(),
        property: AnimationProperty::Opacity,
        frame: 3,
        value: 0.5,
        interpolation: KeyframeInterpolation::Linear,
    });

    let new_id = composition
        .apply_timeline_edit(&TimelineEdit::DuplicateClip {
            clip_id: "video-a".into(),
            new_clip_id: Some("video-b".into()),
            start_us: Some(7_000_000),
            track_id: None,
        })
        .unwrap()
        .expect("duplicate returns the new id");
    assert_eq!(new_id, "video-b");
    let duplicate = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == "video-b")
        .expect("duplicate added");
    assert_eq!(duplicate.start_us, 7_000_000);
    assert_eq!(duplicate.duration_us, 4_000_000);
    assert_eq!(duplicate.source_in_us, 0);
    assert_eq!(composition.video_playback_rates.get("video-b"), Some(&1.5));
    assert_eq!(
        composition.visual_fit_modes.get("video-b"),
        Some(&MediaFitMode::Contain)
    );
    assert!(composition.disabled_clip_ids.contains("video-b"));
    assert_eq!(
        composition
            .clip_effects
            .get("video-b")
            .map(|effects| effects.len()),
        Some(1)
    );
    assert!(
        composition
            .clip_visual_variations
            .get("video-b")
            .is_some_and(|variations| variations.slow_zoom)
    );
    let duplicate_keyframes = composition
        .keyframes
        .iter()
        .filter(|keyframe| keyframe.clip_id == "video-b")
        .collect::<Vec<_>>();
    assert_eq!(duplicate_keyframes.len(), 1);
    assert_eq!(duplicate_keyframes[0].property, AnimationProperty::Opacity);
    assert_ne!(duplicate_keyframes[0].keyframe_id, "keyframe-a");
}

#[test]
fn duplicate_clip_defaults_to_source_end_and_refuses_video_overlap() {
    let mut composition = composition_with_video();
    let new_id = composition
        .apply_timeline_edit(&TimelineEdit::DuplicateClip {
            clip_id: "video-a".into(),
            new_clip_id: None,
            start_us: None,
            track_id: None,
        })
        .unwrap()
        .expect("duplicate returns the new id");
    let duplicate = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == new_id)
        .expect("duplicate added");
    assert_eq!(duplicate.start_us, 6_000_000);

    assert!(
        composition
            .apply_timeline_edit(&TimelineEdit::DuplicateClip {
                clip_id: "video-a".into(),
                new_clip_id: None,
                start_us: Some(3_000_000),
                track_id: None,
            })
            .is_err()
    );
    assert!(
        composition
            .apply_timeline_edit(&TimelineEdit::DuplicateClip {
                clip_id: "video-a".into(),
                new_clip_id: Some("video-a".into()),
                start_us: Some(10_000_000),
                track_id: None,
            })
            .is_err()
    );
    assert!(
        composition
            .apply_timeline_edit(&TimelineEdit::DuplicateClip {
                clip_id: "video-a".into(),
                new_clip_id: None,
                start_us: Some(10_000_000),
                track_id: Some("track-missing".into()),
            })
            .is_err()
    );
}

#[test]
fn duplicate_text_clip_copies_the_treatment_and_duplicate_image_drops_the_frame_link() {
    let mut composition = composition_with_video();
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
        alignment: TextAlignment::Center,
        bold: true,
        box_style: None,
    });
    let mut text_audio = TextAudioStudio::default();
    let mut treatment = TextTreatment::neutral_for_clip("text-a");
    treatment.role = TextRole::Subtitle;
    treatment.font_weight = 700;
    text_audio.treatments.push(treatment);
    composition.text_audio = text_audio;

    let new_id = composition
        .apply_timeline_edit(&TimelineEdit::DuplicateClip {
            clip_id: "text-a".into(),
            new_clip_id: Some("text-b".into()),
            start_us: Some(10_000_000),
            track_id: None,
        })
        .unwrap()
        .expect("duplicate returns the new id");
    assert_eq!(new_id, "text-b");
    let treatment = composition
        .text_audio
        .treatments
        .iter()
        .find(|treatment| treatment.clip_id == "text-b")
        .expect("duplicate keeps the treatment");
    assert_eq!(treatment.role, TextRole::Subtitle);
    assert_eq!(treatment.font_weight, 700);

    composition.assets.push(CompositionAsset {
        asset_id: "image-asset".into(),
        kind: CompositionAssetKind::Image,
        name: "photo.png".into(),
        path: "photo.png".into(),
        sha256: "2".repeat(64),
        duration_us: 10_000_000,
        width: 1920,
        height: 1080,
        fps_num: 0,
        fps_den: 1,
        waveform_path: None,
        source_path: None,
    });
    composition.image_clips.push(ImageClip {
        clip_id: "image-a".into(),
        asset_id: "image-asset".into(),
        track_id: "track-1".into(),
        start_us: 12_000_000,
        duration_us: 2_000_000,
        design_frame_id: Some("frame-a".into()),
        scene_id: Some("scene-a".into()),
        auto_timing: false,
    });
    let image_duplicate = composition
        .apply_timeline_edit(&TimelineEdit::DuplicateClip {
            clip_id: "image-a".into(),
            new_clip_id: Some("image-b".into()),
            start_us: Some(14_000_000),
            track_id: None,
        })
        .unwrap()
        .expect("duplicate returns the new id");
    let image = composition
        .image_clips
        .iter()
        .find(|clip| clip.clip_id == image_duplicate)
        .expect("image duplicate added");
    assert_eq!(image.design_frame_id, None);
    assert_eq!(image.scene_id.as_deref(), Some("scene-a"));
}

#[test]
fn link_and_unlink_clip_groups_follow_the_studio_rules() {
    let mut composition = composition_with_video();
    composition.text_clips.push(TextClip {
        clip_id: "text-a".into(),
        track_id: "track-1".into(),
        start_us: 0,
        duration_us: 1_000_000,
        text: "Titre".into(),
        font_size_px: 48.0,
        color_hex: "#FFFFFF".into(),
        x_percent: 50.0,
        y_percent: 50.0,
        alignment: TextAlignment::Center,
        bold: true,
        box_style: None,
    });

    composition
        .apply_timeline_edit(&TimelineEdit::LinkClipGroup {
            clip_ids: vec!["video-a".into(), "text-a".into()],
        })
        .unwrap();
    assert_eq!(composition.linked_clip_groups.len(), 1);
    assert!(
        composition
            .apply_timeline_edit(&TimelineEdit::LinkClipGroup {
                clip_ids: vec!["video-a".into()],
            })
            .is_err()
    );
    assert!(
        composition
            .apply_timeline_edit(&TimelineEdit::LinkClipGroup {
                clip_ids: vec!["video-a".into(), "video-a".into()],
            })
            .is_err()
    );

    composition
        .apply_timeline_edit(&TimelineEdit::UnlinkClipGroup {
            clip_ids: vec!["text-a".into()],
        })
        .unwrap();
    assert!(
        composition
            .linked_clip_groups
            .iter()
            .all(|group| !group.iter().any(|clip_id| clip_id == "text-a"))
    );
    assert!(
        composition
            .apply_timeline_edit(&TimelineEdit::UnlinkClipGroup {
                clip_ids: vec!["text-a".into()],
            })
            .is_err()
    );
    assert!(
        composition
            .apply_timeline_edit(&TimelineEdit::UnlinkClipGroup { clip_ids: vec![] })
            .is_err()
    );
}

#[test]
fn lot2_variants_decode_from_the_documented_json() {
    for sample in [
        r#"{"action":"set_render_engine","render_engine":"pixi_webcodecs"}"#,
        r#"{"action":"add_text_clip","track_id":"track-1","start_us":0,"duration_us":1000000,"text":"Titre"}"#,
        r#"{"action":"update_text_clip","clip_id":"c1","box_style":null}"#,
        r#"{"action":"set_audio_clip","clip_id":"c1","gain":0.5,"narration_text":"Voix"}"#,
        r#"{"action":"duplicate_clip","clip_id":"c1","start_us":0,"track_id":"track-1"}"#,
        r#"{"action":"link_clip_group","clip_ids":["c1","c2"]}"#,
        r#"{"action":"unlink_clip_group","clip_ids":["c1"]}"#,
    ] {
        serde_json::from_str::<TimelineEdit>(sample).unwrap_or_else(|error| {
            panic!("{sample} should decode, got {error}");
        });
    }
    let update: TimelineEdit =
        serde_json::from_str(r#"{"action":"update_text_clip","clip_id":"c1","box_style":null}"#)
            .unwrap();
    assert!(matches!(
        update,
        TimelineEdit::UpdateTextClip {
            box_style: Some(None),
            ..
        }
    ));
}

#[test]
fn ae_compositing_edits_apply_to_text_and_manage_transform_groups() {
    use crate::editing_studio::{
        ClipMaskShape, CompositionBlendMode, CompositionClipEffectKind, CompositionClipMask,
    };

    let mut composition = composition_with_video();
    composition
        .apply_timeline_edit(&TimelineEdit::AddTextClip {
            clip_id: Some("text-1".into()),
            track_id: "track-1".into(),
            start_us: 0,
            duration_us: 2_000_000,
            text: "Hero".into(),
            preset: None,
            font_size_px: Some(54.0),
            color_hex: Some("#FFFFFF".into()),
            x_percent: Some(50.0),
            y_percent: Some(50.0),
            alignment: Some(TextAlignment::Center),
            bold: Some(true),
            box_style: None,
        })
        .unwrap();

    composition
        .apply_timeline_edit(&TimelineEdit::AddClipEffect {
            clip_id: "text-1".into(),
            effect_id: "eff-glow".into(),
            kind: CompositionClipEffectKind::Glow,
            intensity: 0.75,
        })
        .unwrap();
    composition
        .apply_timeline_edit(&TimelineEdit::SetClipBlendMode {
            clip_id: "text-1".into(),
            blend_mode: CompositionBlendMode::Add,
        })
        .unwrap();
    composition
        .apply_timeline_edit(&TimelineEdit::SetClipMask {
            clip_id: "text-1".into(),
            mask: Some(CompositionClipMask {
                shape: ClipMaskShape::RoundedRect,
                x_percent: 50.0,
                y_percent: 50.0,
                width_percent: 70.0,
                height_percent: 50.0,
                corner_radius_px: 16.0,
                feather_px: 4.0,
                invert: false,
            }),
        })
        .unwrap();
    composition
        .apply_timeline_edit(&TimelineEdit::CreateTransformGroup {
            group_id: "grp-hero".into(),
            name: "Groupe Hero".into(),
            member_clip_ids: vec!["video-a".into(), "text-1".into()],
        })
        .unwrap();
    composition
        .apply_timeline_edit(&TimelineEdit::SetKeyframe {
            clip_id: "grp-hero".into(),
            property: AnimationProperty::PositionX,
            frame: 0,
            value: 0.0,
            interpolation: KeyframeInterpolation::Linear,
        })
        .unwrap();
    assert_eq!(
        composition
            .clip_effects
            .get("text-1")
            .map(|effects| effects.len()),
        Some(1),
        "clip_effects keys: {:?}, blend_modes: {:?}",
        composition.clip_effects.keys().collect::<Vec<_>>(),
        composition.clip_blend_modes
    );
    assert_eq!(
        composition.clip_blend_modes.get("text-1"),
        Some(&CompositionBlendMode::Add)
    );
    assert!(composition.clip_masks.contains_key("text-1"));
    assert_eq!(composition.transform_groups.len(), 1);

    for sample in [
        r#"{"action":"set_clip_blend_mode","clip_id":"text-1","blend_mode":"screen"}"#,
        r#"{"action":"set_clip_mask","clip_id":"text-1","mask":{"shape":"ellipse"}}"#,
        r#"{"action":"create_transform_group","group_id":"grp-2","name":"Rig","member_clip_ids":["text-1"]}"#,
        r#"{"action":"delete_transform_group","group_id":"grp-2"}"#,
    ] {
        serde_json::from_str::<TimelineEdit>(sample).unwrap_or_else(|error| {
            panic!("{sample} should decode, got {error}");
        });
    }

    composition
        .apply_timeline_edit(&TimelineEdit::DeleteTransformGroup {
            group_id: "grp-hero".into(),
        })
        .unwrap();
    assert!(composition.transform_groups.is_empty());
    assert!(composition.keyframes.iter().all(|k| k.clip_id != "grp-hero"));
}
