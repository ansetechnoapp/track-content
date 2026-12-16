use super::*;

fn recipe_clip() -> TextClip {
    TextClip {
        clip_id: "text-1".into(),
        track_id: "track-text".into(),
        start_us: 0,
        duration_us: 4_000_000,
        text: "Un titre".into(),
        font_size_px: 64.0,
        color_hex: "#FFFFFF".into(),
        x_percent: 50.0,
        y_percent: 50.0,
        alignment: TextAlignment::Center,
        bold: true,
        box_style: None,
    }
}

#[test]
fn build_recipe_animations_produces_expected_keys_for_all_recipes() {
    for recipe in TextRecipe::all() {
        let animations = build_recipe_animations(
            "text-1",
            4_000_000,
            30.0,
            18,
            vec![(TextAnimationTarget::Block, None)],
            recipe,
        );
        assert_eq!(animations.len(), 1, "{recipe:?}");
        let animation = &animations[0];
        assert_eq!(animation.clip_id, "text-1");
        assert_eq!(animation.recipe, Some(recipe));
        assert!(!animation.keys.is_empty(), "{recipe:?}");
        assert!(!animation.animation_id.is_empty());
        validate_animation(animation).expect("les clés générées sont valides");
        match recipe {
            TextRecipe::Fade => assert!(
                animation
                    .keys
                    .iter()
                    .all(|key| key.property == TextAnimationProperty::Opacity)
            ),
            TextRecipe::Slide => assert!(
                animation
                    .keys
                    .iter()
                    .all(|key| key.property == TextAnimationProperty::PositionY)
            ),
            TextRecipe::WordEmphasis => assert!(animation.keys.iter().all(|key| matches!(
                key.property,
                TextAnimationProperty::ScaleX | TextAnimationProperty::ScaleY
            ))),
            _ => assert!(
                animation
                    .keys
                    .iter()
                    .all(|key| key.property == TextAnimationProperty::RevealProgress)
            ),
        }
    }
}

#[test]
fn build_recipe_edits_frame_reveal_adds_frame_treatment() {
    let mut composition = Composition::blank("project", "Recette cadre");
    composition.text_clips.push(recipe_clip());

    let operations = build_recipe_edits(
        &composition,
        "text-1",
        4_000_000,
        18,
        vec![(TextAnimationTarget::Block, None)],
        TextRecipe::FrameReveal,
    );
    assert_eq!(operations.len(), 2);
    assert!(matches!(operations[0], TextAudioEdit::SetTreatment { .. }));
    assert!(matches!(operations[1], TextAudioEdit::SetAnimations { .. }));
    if let TextAudioEdit::SetTreatment { treatment } = &operations[0] {
        assert!(treatment.frame.is_some());
    }

    let plain = build_recipe_edits(
        &composition,
        "text-1",
        4_000_000,
        18,
        vec![(TextAnimationTarget::Block, None)],
        TextRecipe::Fade,
    );
    assert!(matches!(
        plain.as_slice(),
        [TextAudioEdit::SetAnimations { .. }]
    ));
}

#[test]
fn french_multiline_script_round_trips_and_preserves_unchanged_passages() {
    let mut composition = Composition::blank("project", "Texte français");
    composition.text_audio.script = "Écoutez…\nça change !".into();
    let passage = TextPassage {
        passage_id: "p1".into(),
        text: "Écoutez…
ça change !"
            .into(),
        script_start_char: Some(0),
        script_end_char: Some(20),
        start_us: 0,
        end_us: 1_000_000,
        timing_source: TimingSource::Imported,
        intent: "Créer une attente".into(),
        accents: vec![],
        placement_notes: String::new(),
        review_state: PassageReviewState::Reviewed,
        linked_clip_ids: vec![],
        source_clip_ids: Vec::new(),
        tokens: vec![],
        source_outdated: false,
        timeline_outdated: false,
        timeline_changed_clip_ids: vec![],
    };
    composition.text_audio.passages.push(passage);
    composition
        .apply_text_audio_edit(&TextAudioEdit::SetScript {
            text: "Écoutez…\nça change ! Vraiment.".into(),
        })
        .unwrap();
    assert!(!composition.text_audio.passages[0].source_outdated);
    assert_eq!(
        composition.text_audio.passages[0].review_state,
        PassageReviewState::Reviewed
    );
    let encoded = serde_json::to_string(&composition).unwrap();
    let decoded: Composition = serde_json::from_str(&encoded).unwrap();
    assert_eq!(decoded.text_audio.passages[0].text, "Écoutez…\nça change !");
}

#[test]
fn older_passage_documents_default_timeline_review_fields() {
    let composition = Composition::blank("project", "Migration de passage");
    let mut json = serde_json::to_value(composition).unwrap();
    let passage = serde_json::json!({
        "passage_id": "old-passage",
        "text": "Un passage existant",
        "start_us": 0,
        "end_us": 1000000,
        "timing_source": "imported",
        "intent": "",
        "accents": [],
        "placement_notes": "",
        "review_state": "reviewed",
        "linked_clip_ids": [],
        "tokens": [],
        "source_outdated": false
    });
    json["text_audio"]["passages"] = serde_json::json!([passage]);

    let decoded: Composition = serde_json::from_value(json).unwrap();
    let passage = &decoded.text_audio.passages[0];
    assert!(!passage.timeline_outdated);
    assert!(passage.timeline_changed_clip_ids.is_empty());
}

#[test]
fn audio_envelope_points_outside_the_audible_clip_range_are_reported() {
    let mut composition = Composition::blank("project", "Enveloppe hors clip");
    composition
        .audio_clips
        .push(crate::editing_studio::AudioClip {
            clip_id: "sfx".into(),
            asset_id: "asset-sfx".into(),
            track_id: "track-1".into(),
            kind: crate::editing_studio::AudioClipKind::Effect,
            start_us: 1_000_000,
            source_in_us: 0,
            duration_us: 1_000_000,
            gain: 1.0,
            fade_in_us: 0,
            fade_out_us: 0,
            narration_text: String::new(),
            voiceover_generation: None,
        });
    composition.text_audio.audio.push(AudioTreatment {
        clip_id: "sfx".into(),
        envelope: vec![GainPoint {
            time_us: 2_000_000,
            gain: 1.0,
        }],
        anchor: None,
        ducking: None,
        muted: false,
        solo: false,
        locked: false,
    });

    let diagnostics = composition.text_audio_diagnostics();

    assert!(diagnostics.iter().any(|item| {
        item["code"] == "audio_envelope_outside_clip" && item["item_id"] == "sfx"
    }));
}

#[test]
fn a_bus_gain_edit_persists_and_stays_inside_the_console_limits() {
    let mut composition = Composition::blank("project", "Console de mixage");
    assert_eq!(
        composition.text_audio.buses,
        AudioBusGains::default(),
        "une composition écrite avant la console reste au niveau normal"
    );

    composition
        .apply_text_audio_edit(&TextAudioEdit::SetAudioBusGain {
            bus: AudioBus::Music,
            gain: 0.5,
        })
        .unwrap();
    assert!((composition.text_audio.buses.music - 0.5).abs() < 0.0001);
    assert_eq!(
        composition.text_audio.buses.voice, 1.0,
        "un seul bus bouge à la fois"
    );

    for gain in [-0.1, 2.5, f32::NAN] {
        assert!(
            composition
                .apply_text_audio_edit(&TextAudioEdit::SetAudioBusGain {
                    bus: AudioBus::Voice,
                    gain,
                })
                .is_err(),
            "le gain {gain} devrait être refusé"
        );
    }

    let mut json = serde_json::to_value(&composition).unwrap();
    json["text_audio"].as_object_mut().unwrap().remove("buses");
    let decoded: Composition = serde_json::from_value(json).unwrap();
    assert_eq!(
        decoded.text_audio.buses,
        AudioBusGains::default(),
        "le fichier d'un autre atelier se relit sans la console"
    );
}

#[test]
fn changed_passage_source_requires_review() {
    let mut composition = Composition::blank("project", "Source change");
    composition.text_audio.script = "Le message est clair.".into();
    composition.text_audio.passages.push(TextPassage {
        passage_id: "p1".into(),
        text: "Le message est clair.".into(),
        script_start_char: Some(0),
        script_end_char: Some(21),
        start_us: 0,
        end_us: 1_000_000,
        timing_source: TimingSource::Imported,
        intent: String::new(),
        accents: vec![],
        placement_notes: String::new(),
        review_state: PassageReviewState::Reviewed,
        linked_clip_ids: vec![],
        source_clip_ids: Vec::new(),
        tokens: vec![],
        source_outdated: false,
        timeline_outdated: false,
        timeline_changed_clip_ids: vec![],
    });
    composition
        .apply_text_audio_edit(&TextAudioEdit::SetScript {
            text: "Le message est très clair.".into(),
        })
        .unwrap();
    assert!(composition.text_audio.passages[0].source_outdated);
    assert_eq!(
        composition.text_audio.passages[0].review_state,
        PassageReviewState::NeedsReview
    );
}

#[test]
fn passage_upsert_keeps_pending_timeline_dependencies_until_explicit_review() {
    let mut composition = Composition::blank("project", "Dépendance timeline");
    let mut passage = TextPassage {
        passage_id: "p1".into(),
        text: "Le titre reste lié".into(),
        script_start_char: None,
        script_end_char: None,
        start_us: 0,
        end_us: 1_000_000,
        timing_source: TimingSource::Imported,
        intent: String::new(),
        accents: vec![],
        placement_notes: String::new(),
        review_state: PassageReviewState::NeedsReview,
        linked_clip_ids: vec!["text-a".into()],
        source_clip_ids: Vec::new(),
        tokens: vec![],
        source_outdated: false,
        timeline_outdated: true,
        timeline_changed_clip_ids: vec!["text-a".into()],
    };
    composition.text_audio.passages.push(passage.clone());
    passage.text = "Le titre a été retouché".into();
    passage.timeline_outdated = false;
    passage.timeline_changed_clip_ids.clear();

    composition
        .apply_text_audio_edit(&TextAudioEdit::UpsertPassage { passage })
        .unwrap();

    let updated = &composition.text_audio.passages[0];
    assert!(updated.timeline_outdated);
    assert_eq!(updated.review_state, PassageReviewState::NeedsReview);
    assert_eq!(updated.timeline_changed_clip_ids, ["text-a"]);
}

#[test]
fn diagnostics_report_estimated_and_dangling_references() {
    let mut composition = Composition::blank("project", "Diagnostique");
    composition.text_audio.passages.push(TextPassage {
        passage_id: "p1".into(),
        text: "Mot".into(),
        script_start_char: None,
        script_end_char: None,
        start_us: 0,
        end_us: 1_000_000,
        timing_source: TimingSource::Estimated,
        intent: String::new(),
        accents: vec![],
        placement_notes: String::new(),
        review_state: PassageReviewState::ToPrepare,
        linked_clip_ids: vec!["deleted-clip".into()],
        source_clip_ids: Vec::new(),
        tokens: vec![],
        source_outdated: false,
        timeline_outdated: false,
        timeline_changed_clip_ids: vec![],
    });
    let diagnostics = composition.text_audio_diagnostics();
    assert!(
        diagnostics
            .iter()
            .any(|item| item["code"] == "estimated_timing")
    );
    assert!(
        diagnostics
            .iter()
            .any(|item| item["code"] == "linked_clip_missing")
    );
}

#[test]
fn animation_batch_is_atomic_when_one_animation_is_invalid() {
    let mut composition = Composition::blank("project", "Atomicité");
    let valid = TextAnimation {
        animation_id: "valid".into(),
        clip_id: "title".into(),
        target: TextAnimationTarget::Block,
        target_id: None,
        recipe: Some(TextRecipe::Fade),
        keys: vec![TextAnimationKey {
            property: TextAnimationProperty::Opacity,
            frame: 0,
            value: 0.0,
            interpolation: "linear".into(),
        }],
    };
    let mut invalid = valid.clone();
    invalid.animation_id = "invalid".into();
    invalid.keys[0].value = f32::NAN;
    assert!(
        composition
            .apply_text_audio_edit(&TextAudioEdit::SetAnimations {
                animations: vec![valid, invalid],
            })
            .is_err()
    );
    assert!(composition.text_audio.animations.is_empty());
}

#[test]
fn operation_batches_roll_back_prior_script_changes_when_a_later_edit_fails() {
    let mut composition = Composition::blank("project", "Atomicité du script");
    let invalid = TextAudioEdit::SetAnimation {
        animation: TextAnimation {
            animation_id: "bad".into(),
            clip_id: "title".into(),
            target: TextAnimationTarget::Block,
            target_id: None,
            recipe: Some(TextRecipe::Fade),
            keys: vec![],
        },
    };
    let result = composition.apply_text_audio_edits(&[
        TextAudioEdit::SetScript {
            text: "Écoutez… le détail.".into(),
        },
        invalid,
    ]);
    assert!(result.is_err());
    assert!(composition.text_audio.script.is_empty());
    assert!(composition.text_audio.animations.is_empty());
}

#[test]
fn review_records_require_the_examined_saved_revision_and_reopen_reviewed_passages() {
    let mut composition = Composition::blank("project", "Revue");
    composition.revision = 7;
    let passage_text = "Écoutez le détail.";
    composition.text_audio.script = passage_text.into();
    composition.text_audio.passages.push(TextPassage {
        passage_id: "passage-1".into(),
        text: passage_text.into(),
        script_start_char: Some(0),
        script_end_char: Some(passage_text.chars().count() as u32),
        start_us: 0,
        end_us: 1_000_000,
        timing_source: TimingSource::Imported,
        intent: "Faire attendre la révélation".into(),
        accents: Vec::new(),
        placement_notes: String::new(),
        review_state: PassageReviewState::Reviewed,
        linked_clip_ids: Vec::new(),
        source_clip_ids: Vec::new(),
        tokens: Vec::new(),
        source_outdated: false,
        timeline_outdated: false,
        timeline_changed_clip_ids: Vec::new(),
    });
    let record = ReviewRecord {
        review_id: "review-1".into(),
        revision: 6,
        passage_id: Some("passage-1".into()),
        author: "agent".into(),
        observation: "La transition semble trop brusque.".into(),
        issues: Vec::new(),
    };
    assert!(
        composition
            .apply_text_audio_edits(&[TextAudioEdit::AddReview { record }])
            .is_err()
    );
    assert!(composition.text_audio.reviews.is_empty());
    assert_eq!(
        composition.text_audio.passages[0].review_state,
        PassageReviewState::Reviewed
    );

    let record = ReviewRecord {
        review_id: "review-2".into(),
        revision: 7,
        passage_id: Some("passage-1".into()),
        author: "agent".into(),
        observation: "La transition semble trop brusque.".into(),
        issues: Vec::new(),
    };
    composition
        .apply_text_audio_edits(&[TextAudioEdit::AddReview { record }])
        .unwrap();
    assert_eq!(
        composition.text_audio.passages[0].review_state,
        PassageReviewState::NeedsReview
    );
}

fn sample_text_clip(clip_id: &str, start_us: i64) -> TextClip {
    TextClip {
        clip_id: clip_id.into(),
        track_id: "track-1".into(),
        start_us,
        duration_us: 1_000_000,
        text: "Titre".into(),
        font_size_px: 64.0,
        color_hex: "#FFFFFF".into(),
        x_percent: 50.0,
        y_percent: 20.0,
        alignment: TextAlignment::Center,
        bold: true,
        box_style: None,
    }
}

fn add_voiceover_source(
    composition: &mut Composition,
    clip_id: &str,
    narration_text: &str,
    start_us: i64,
    duration_us: i64,
) {
    let asset_id = format!("asset-{clip_id}");
    composition
        .assets
        .push(crate::editing_studio::CompositionAsset {
            asset_id: asset_id.clone(),
            kind: crate::editing_studio::CompositionAssetKind::Audio,
            name: format!("{clip_id}.wav"),
            path: format!("media/{clip_id}.wav"),
            sha256: "0".repeat(64),
            duration_us,
            width: 0,
            height: 0,
            fps_num: 0,
            fps_den: 1,
            waveform_path: None,
            source_path: None,
        });
    composition
        .audio_clips
        .push(crate::editing_studio::AudioClip {
            clip_id: clip_id.into(),
            asset_id,
            track_id: "track-1".into(),
            kind: AudioClipKind::Voiceover,
            start_us,
            source_in_us: 0,
            duration_us,
            gain: 1.0,
            fade_in_us: 0,
            fade_out_us: 0,
            narration_text: narration_text.into(),
            voiceover_generation: None,
        });
}

#[test]
fn script_autoclip_materializes_manual_script_chronologically() {
    let mut composition = Composition::blank("project-script", "Script manuel");

    let results = composition
        .apply_text_audio_edits(&[TextAudioEdit::SetScript {
            text: "Première ligne\nDeuxième ligne".into(),
        }])
        .unwrap();

    assert_eq!(
        results[0]["generated_text_clips"].as_array().unwrap().len(),
        2
    );
    assert_eq!(composition.text_clips.len(), 2);
    assert!(composition.text_audio.script_timeline_sync);
    assert!(composition.text_audio.passages.is_empty());
    let projection = composition.script_timeline_projection();
    assert_eq!(projection.text, "Première ligne\nDeuxième ligne");
    assert_eq!(projection.segments[0].start_us, 0);
    assert_eq!(projection.segments[1].start_us, 1_500_000);
    assert!(
        composition
            .tracks
            .iter()
            .any(|track| track.name == "Script" && !track.locked)
    );
    assert!(composition.validate().is_ok());
}

#[test]
fn script_autoclip_appends_after_voiceover_narration() {
    let mut composition = Composition::blank("project-script", "Ajout après narration");
    add_voiceover_source(
        &mut composition,
        "voiceover-last",
        "Narration existante.",
        2_000_000,
        3_000_000,
    );
    let original_audio = composition.audio_clips[0].clone();
    let original_projection = composition.script_timeline_projection().text;

    composition
        .apply_text_audio_edits(&[TextAudioEdit::SetScript {
            text: format!("{original_projection} Texte ajouté."),
        }])
        .unwrap();

    assert_eq!(composition.audio_clips[0], original_audio);
    assert_eq!(composition.text_clips.len(), 1);
    assert_eq!(composition.text_audio.passages.len(), 0);
    let generated = &composition.text_clips[0];
    assert_eq!(generated.text, "Texte ajouté.");
    assert_eq!(generated.start_us, 5_000_000);
    assert_eq!(generated.duration_us, 1_500_000);
    assert!(
        composition
            .tracks
            .iter()
            .any(|track| track.track_id == generated.track_id && !track.locked)
    );
    let projection = composition.script_timeline_projection();
    assert_eq!(projection.text, "Narration existante.\nTexte ajouté.");
    assert!(projection.segments[0].start_us < projection.segments[1].start_us);
    assert!(composition.validate().is_ok());
}

#[test]
fn script_autoclip_preserves_newline_until_text_is_entered() {
    let mut composition = Composition::blank("project-script", "Nouvelle ligne");
    add_voiceover_source(
        &mut composition,
        "voiceover-first",
        "Narration existante",
        0,
        3_000_000,
    );
    let original_projection = composition.script_timeline_projection().text;

    composition
        .apply_text_audio_edits(&[TextAudioEdit::SetScript {
            text: format!("{original_projection}\n"),
        }])
        .unwrap();
    assert!(composition.text_clips.is_empty());
    assert_eq!(
        composition.text_audio.script,
        format!("{original_projection}\n")
    );

    composition
        .apply_text_audio_edits(&[TextAudioEdit::SetScript {
            text: format!("{original_projection}\nNouvelle ligne"),
        }])
        .unwrap();

    assert_eq!(composition.text_clips.len(), 1);
    assert_eq!(composition.text_clips[0].text, "Nouvelle ligne");
    assert_eq!(composition.text_clips[0].start_us, 3_000_000);
    assert_eq!(
        composition.script_timeline_projection().text,
        "Narration existante\nNouvelle ligne"
    );
    assert!(composition.validate().is_ok());
}

#[test]
fn script_autoclip_reestimates_duration_while_text_grows() {
    let mut composition = Composition::blank("project-script", "Durée du script");
    composition
        .apply_text_audio_edits(&[TextAudioEdit::SetScript { text: "A".into() }])
        .unwrap();
    let generated_clip_id = composition.text_clips[0].clip_id.clone();
    assert_eq!(composition.text_clips[0].duration_us, 1_500_000);

    let longer_text = "A phrase qui grandit progressivement pour recevoir une durée adaptée";
    composition
        .apply_text_audio_edits(&[TextAudioEdit::SetScript {
            text: longer_text.into(),
        }])
        .unwrap();

    assert_eq!(composition.text_clips.len(), 1);
    assert_eq!(composition.text_clips[0].clip_id, generated_clip_id);
    assert_eq!(composition.text_clips[0].text, longer_text);
    assert_eq!(
        composition.text_clips[0].duration_us,
        estimated_script_clip_duration_us(longer_text)
    );
    assert!(composition.text_clips[0].duration_us > 1_500_000);
    assert!(composition.validate().is_ok());
}

#[test]
fn script_autoclip_resizes_and_ripples_following_generated_lines() {
    let mut composition = Composition::blank("project-script", "Durées chronologiques");
    composition
        .apply_text_audio_edits(&[TextAudioEdit::SetScript {
            text: "Une ligne\nDeuxième ligne".into(),
        }])
        .unwrap();
    let first_clip_id = composition.text_clips[0].clip_id.clone();
    let second_clip_id = composition.text_clips[1].clip_id.clone();
    let old_second_start_us = composition.text_clips[1].start_us;
    let longer_first_line = "Une première ligne beaucoup plus longue pour le minutage";

    composition
        .apply_text_audio_edits(&[TextAudioEdit::SetScript {
            text: format!("{longer_first_line}\nDeuxième ligne"),
        }])
        .unwrap();

    let first_clip = composition
        .text_clips
        .iter()
        .find(|clip| clip.clip_id == first_clip_id)
        .unwrap();
    let second_clip = composition
        .text_clips
        .iter()
        .find(|clip| clip.clip_id == second_clip_id)
        .unwrap();
    assert_eq!(
        first_clip.duration_us,
        estimated_script_clip_duration_us(longer_first_line)
    );
    assert_eq!(
        second_clip.start_us,
        old_second_start_us + first_clip.duration_us - 1_500_000
    );
    assert!(second_clip.start_us >= first_clip.start_us + first_clip.duration_us);
    assert!(composition.validate().is_ok());
}

#[test]
fn script_autoclip_respects_locked_sources_and_rejects_locked_edits_atomically() {
    let mut locked_source = Composition::blank("project-script", "Source verrouillée");
    let mut source_clip = sample_text_clip("locked-source", 0);
    source_clip.text = "Phrase d’origine.".into();
    locked_source.text_clips.push(source_clip);
    locked_source
        .tracks
        .iter_mut()
        .find(|track| track.track_id == "track-1")
        .unwrap()
        .locked = true;
    let original_source = locked_source.text_clips[0].clone();

    locked_source
        .apply_text_audio_edits(&[TextAudioEdit::SetScript {
            text: "Phrase d’origine. Texte ajouté.".into(),
        }])
        .unwrap();

    assert_eq!(locked_source.text_clips[0], original_source);
    let generated = locked_source
        .text_clips
        .iter()
        .find(|clip| clip.clip_id.starts_with("script-text-"))
        .unwrap();
    assert_ne!(generated.track_id, "track-1");
    assert!(!locked_source.track_is_locked(&generated.track_id));
    assert_eq!(
        locked_source.script_timeline_projection().text,
        "Phrase d’origine.\nTexte ajouté."
    );

    let mut attempted_edit = Composition::blank("project-script", "Modification verrouillée");
    let mut locked_clip = sample_text_clip("locked-edit", 0);
    locked_clip.text = "Texte initial".into();
    attempted_edit.text_clips.push(locked_clip);
    attempted_edit
        .tracks
        .iter_mut()
        .find(|track| track.track_id == "track-1")
        .unwrap()
        .locked = true;
    let before = attempted_edit.clone();

    let result = attempted_edit.apply_text_audio_edits(&[TextAudioEdit::SetScript {
        text: "Texte modifié".into(),
    }]);

    assert!(result.is_err());
    assert!(attempted_edit.text_clips == before.text_clips);
    assert!(attempted_edit.tracks == before.tracks);
    assert_eq!(attempted_edit.text_audio, before.text_audio);
}

#[test]
fn script_autoclip_does_not_ripple_generated_clips_on_locked_tracks() {
    let mut composition = Composition::blank("project-script", "Ripple verrouillé");
    composition
        .apply_text_audio_edits(&[TextAudioEdit::SetScript {
            text: "Une ligne\nDeuxième ligne".into(),
        }])
        .unwrap();
    let second_clip = composition.text_clips.get_mut(1).unwrap();
    second_clip.track_id = "locked-following-track".into();
    composition
        .tracks
        .push(crate::editing_studio::CompositionTrack {
            track_id: "locked-following-track".into(),
            name: "Script verrouillé".into(),
            locked: true,
            visible: true,
            muted: false,
        });
    let before = composition.clone();

    let result = composition.apply_text_audio_edits(&[TextAudioEdit::SetScript {
        text: "Une première ligne beaucoup plus longue pour le minutage\nDeuxième ligne".into(),
    }]);

    assert!(result.is_err());
    assert_eq!(composition.text_clips, before.text_clips);
    assert_eq!(composition.tracks, before.tracks);
    assert_eq!(composition.text_audio, before.text_audio);
}

#[test]
fn add_text_clip_creates_clip_and_treatment_atomically() {
    let mut composition = Composition::blank("project", "Création texte");
    composition
        .apply_text_audio_edits(&[TextAudioEdit::AddTextClip {
            clip: sample_text_clip("title-1", 0),
            treatment: Some(TextTreatment::neutral_for_clip("title-1")),
        }])
        .unwrap();
    assert!(
        composition
            .text_clips
            .iter()
            .any(|clip| clip.clip_id == "title-1")
    );
    assert!(
        composition
            .text_audio
            .treatments
            .iter()
            .any(|treatment| treatment.clip_id == "title-1")
    );
    assert!(composition.validate().is_ok());

    let before = composition.text_clips.len();
    assert!(
        composition
            .apply_text_audio_edits(&[TextAudioEdit::AddTextClip {
                clip: sample_text_clip("title-2", 2_000_000),
                treatment: Some(TextTreatment::neutral_for_clip("autre-clip")),
            }])
            .is_err()
    );
    assert_eq!(composition.text_clips.len(), before);
    assert!(
        !composition
            .text_audio
            .treatments
            .iter()
            .any(|treatment| treatment.clip_id == "title-2")
    );
}

#[test]
fn add_text_clip_refuses_same_id_without_overwriting() {
    let mut composition = Composition::blank("project", "Ajout texte sans écrasement");
    composition
        .apply_text_audio_edit(&TextAudioEdit::AddTextClip {
            clip: sample_text_clip("title-1", 0),
            treatment: None,
        })
        .unwrap();

    let mut duplicate = sample_text_clip("title-1", 0);
    duplicate.text = "Texte de remplacement".into();
    let error = composition
        .apply_text_audio_edit(&TextAudioEdit::AddTextClip {
            clip: duplicate,
            treatment: None,
        })
        .unwrap_err();

    assert!(error.contains("update_text_clip"));
    assert_eq!(composition.text_clips.len(), 1);
    assert_eq!(composition.text_clips[0].text, "Titre");
}

#[test]
fn add_text_clip_with_mismatched_treatment_is_atomic_for_single_edits() {
    let mut composition = Composition::blank("project", "Ajout texte atomique");
    let before = composition.clone();

    let error = composition
        .apply_text_audio_edit(&TextAudioEdit::AddTextClip {
            clip: sample_text_clip("title-1", 0),
            treatment: Some(TextTreatment::neutral_for_clip("other-clip")),
        })
        .unwrap_err();

    assert!(error.contains("doit viser le clip"));
    assert_eq!(composition, before);
}

#[test]
fn update_text_clip_requires_an_existing_clip() {
    let mut composition = Composition::blank("project", "Mise à jour texte");
    assert!(
        composition
            .apply_text_audio_edits(&[TextAudioEdit::UpdateTextClip {
                clip: sample_text_clip("absent", 0),
            }])
            .is_err()
    );
    composition
        .apply_text_audio_edits(&[TextAudioEdit::AddTextClip {
            clip: sample_text_clip("title-1", 0),
            treatment: None,
        }])
        .unwrap();
    let mut updated = sample_text_clip("title-1", 0);
    updated.text = "Nouveau titre".into();
    composition
        .apply_text_audio_edits(&[TextAudioEdit::UpdateTextClip { clip: updated }])
        .unwrap();
    assert_eq!(composition.text_clips[0].text, "Nouveau titre");
}

#[test]
fn set_creative_direction_is_validated_and_saved_atomically() {
    let mut composition = Composition::blank("project", "Direction créative");
    let direction = CreativeDirection {
        intention: "Faire ressortir une seule idée.".into(),
        pack_id: Some("epuree-lecture".into()),
        constraints: vec!["Laisser respirer le sujet.".into()],
        ..CreativeDirection::default()
    };
    composition
        .apply_text_audio_edits(&[TextAudioEdit::SetCreativeDirection {
            direction: direction.clone(),
        }])
        .unwrap();
    assert_eq!(composition.text_audio.creative, direction);

    let invalid = CreativeDirection {
        constraints: vec!["contrainte".into(); 11],
        ..CreativeDirection::default()
    };
    assert!(
        composition
            .apply_text_audio_edits(&[TextAudioEdit::SetCreativeDirection {
                direction: invalid,
            }])
            .is_err()
    );
    assert_eq!(composition.text_audio.creative, direction);
}

#[test]
fn remove_text_clip_cleans_dependents_and_flags_linked_passages() {
    use super::super::creative_system::{MotionAnchor, MotionElementStyle};
    use super::super::{AnimationProperty, CompositionKeyframe, KeyframeInterpolation};
    let mut composition = Composition::blank("project", "Suppression texte");
    composition
        .apply_text_audio_edits(&[TextAudioEdit::AddTextClip {
            clip: sample_text_clip("title-1", 0),
            treatment: Some(TextTreatment::neutral_for_clip("title-1")),
        }])
        .unwrap();
    composition.text_audio.animations.push(TextAnimation {
        animation_id: "anim-1".into(),
        clip_id: "title-1".into(),
        target: TextAnimationTarget::Block,
        target_id: None,
        recipe: Some(TextRecipe::Fade),
        keys: vec![TextAnimationKey {
            property: TextAnimationProperty::Opacity,
            frame: 0,
            value: 0.0,
            interpolation: "linear".into(),
        }],
    });
    composition.text_audio.decorations.push(TextDecoration {
        decoration_id: "deco-1".into(),
        clip_id: "title-1".into(),
        kind: TextDecorationKind::Underline,
        token_ids: vec!["token-1".into()],
        color_hex: "#FFFFFF".into(),
        thickness_px: 2.0,
        offset_px: 0.0,
    });
    composition.text_audio.passages.push(TextPassage {
        passage_id: "p1".into(),
        text: "Passage".into(),
        script_start_char: None,
        script_end_char: None,
        start_us: 0,
        end_us: 1_000_000,
        timing_source: TimingSource::Imported,
        intent: String::new(),
        accents: Vec::new(),
        placement_notes: String::new(),
        review_state: PassageReviewState::Reviewed,
        linked_clip_ids: vec!["title-1".into()],
        source_clip_ids: Vec::new(),
        tokens: Vec::new(),
        source_outdated: false,
        timeline_outdated: false,
        timeline_changed_clip_ids: Vec::new(),
    });
    composition.text_audio.motion_elements.push(MotionElement {
        element_id: "element-1".into(),
        label: "Cadre".into(),
        anchor: MotionAnchor {
            kind: MotionAnchorKind::Clip,
            clip_id: Some("title-1".into()),
            passage_id: None,
            token_id: None,
            start_us: None,
            end_us: None,
            offset_us: 0,
        },
        style: MotionElementStyle::Frame {
            color_hex: "#101014".into(),
            width_px: 4.0,
            padding_px: 24.0,
            radius_px: 12.0,
            fill_color_hex: None,
        },
        x_percent: 50.0,
        y_percent: 50.0,
        keys: Vec::new(),
        note: String::new(),
    });
    composition.keyframes.push(CompositionKeyframe {
        keyframe_id: "key-1".into(),
        clip_id: "title-1".into(),
        property: AnimationProperty::Opacity,
        frame: 0,
        value: 1.0,
        interpolation: KeyframeInterpolation::Linear,
    });

    composition
        .apply_text_audio_edit(&TextAudioEdit::RemoveTextClip {
            clip_id: "title-1".into(),
        })
        .unwrap();

    assert!(composition.text_clips.is_empty());
    assert!(composition.text_audio.treatments.is_empty());
    assert!(composition.text_audio.animations.is_empty());
    assert!(composition.text_audio.decorations.is_empty());
    assert!(composition.text_audio.motion_elements.is_empty());
    assert!(composition.keyframes.is_empty());
    let passage = &composition.text_audio.passages[0];
    assert!(passage.linked_clip_ids.is_empty());
    assert!(passage.timeline_outdated);
    assert_eq!(passage.review_state, PassageReviewState::NeedsReview);
    assert_eq!(passage.timeline_changed_clip_ids, ["title-1"]);
    assert!(composition.validate().is_ok());
}

#[test]
fn remove_text_clip_refuses_sequence_members() {
    let mut composition = Composition::blank("project", "Séquence texte");
    composition
        .apply_text_audio_edits(&[TextAudioEdit::AddTextClip {
            clip: sample_text_clip("title-1", 0),
            treatment: None,
        }])
        .unwrap();
    composition
        .sequences
        .push(super::super::CompositionSequence {
            sequence_id: "sequence-1".into(),
            name: "Séquence".into(),
            clip_ids: vec!["title-1".into()],
        });
    assert!(
        composition
            .apply_text_audio_edit(&TextAudioEdit::RemoveTextClip {
                clip_id: "title-1".into(),
            })
            .is_err()
    );
    assert_eq!(composition.text_clips.len(), 1);
}

#[test]
fn text_audio_v2_defaults_creative_and_motion_fields_for_older_documents() {
    let mut composition = Composition::blank("project", "Migration atelier");
    composition
        .apply_text_audio_edits(&[TextAudioEdit::AddTextClip {
            clip: sample_text_clip("title-1", 0),
            treatment: None,
        }])
        .unwrap();
    let mut value = serde_json::to_value(&composition).unwrap();
    value["text_audio"]
        .as_object_mut()
        .unwrap()
        .remove("creative");
    value["text_audio"]
        .as_object_mut()
        .unwrap()
        .remove("motion_elements");
    let decoded: Composition = serde_json::from_value(value).unwrap();
    assert_eq!(
        decoded.text_audio.creative,
        super::super::creative_system::CreativeDirection::default()
    );
    assert!(decoded.text_audio.motion_elements.is_empty());
    assert!(decoded.validate().is_ok());
}

#[test]
fn composition_deserialization_rejects_aggregate_motion_overages_early() {
    let element = |element_id: String, keys: Vec<Value>| {
        json!({
            "element_id": element_id,
            "label": "Accent",
            "anchor": { "kind": "time", "start_us": 0, "end_us": 1_000_000, "offset_us": 0 },
            "style": { "kind": "accent", "shape": "line", "color_hex": "#FFFFFF", "thickness_px": 2.0, "length_percent": 20.0 },
            "x_percent": 50.0,
            "y_percent": 50.0,
            "keys": keys,
            "note": ""
        })
    };
    let key =
        json!({ "property": "opacity", "frame": 0, "value": 1.0, "interpolation": "linear" });
    let mut with_too_many_keys =
        serde_json::to_value(Composition::blank("project", "Trop de clés")).unwrap();
    with_too_many_keys["text_audio"]["motion_elements"] = Value::Array(vec![
        element(
            "key-heavy-a".into(),
            vec![key.clone(); super::super::creative_system::MAX_TOTAL_MOTION_KEYS / 2 + 1],
        ),
        element(
            "key-heavy-b".into(),
            vec![key; super::super::creative_system::MAX_TOTAL_MOTION_KEYS / 2],
        ),
    ]);
    let error = serde_json::from_value::<Composition>(with_too_many_keys).unwrap_err();
    assert!(error.to_string().contains("images clés au total"));

    let mut with_too_many_elements =
        serde_json::to_value(Composition::blank("project", "Trop d’éléments")).unwrap();
    with_too_many_elements["text_audio"]["motion_elements"] = Value::Array(
        (0..=super::super::creative_system::MAX_MOTION_ELEMENTS)
            .map(|index| element(format!("accent-{index}"), Vec::new()))
            .collect(),
    );
    let error = serde_json::from_value::<Composition>(with_too_many_elements).unwrap_err();
    assert!(error.to_string().contains("éléments motion"));

    let mut with_too_many_checklist_items =
        serde_json::to_value(Composition::blank("project", "Trop de lignes")).unwrap();
    let mut checklist = element("list-heavy".into(), Vec::new());
    checklist["style"] = json!({
        "kind": "checklist",
        "items": (0..=super::super::creative_system::MAX_CHECKLIST_ITEMS)
            .map(|index| json!({ "text": format!("Ligne {index}"), "done": false }))
            .collect::<Vec<_>>(),
        "marker": "check",
        "text_color_hex": "#FFFFFF",
        "font_size_px": 24.0,
        "row_gap_px": 4.0
    });
    with_too_many_checklist_items["text_audio"]["motion_elements"] =
        Value::Array(vec![checklist]);
    let error =
        serde_json::from_value::<Composition>(with_too_many_checklist_items).unwrap_err();
    assert!(error.to_string().contains("dépasse 24 lignes"));
}

#[test]
fn motion_elements_and_creative_direction_round_trip_and_validate() {
    use super::super::creative_system::{MotionAnchor, MotionElementStyle};
    let mut composition = Composition::blank("project", "Système créatif");
    composition
        .apply_text_audio_edits(&[TextAudioEdit::AddTextClip {
            clip: sample_text_clip("title-1", 0),
            treatment: None,
        }])
        .unwrap();
    composition.text_audio.creative = CreativeDirection {
        intention: "Accroche dynamique".into(),
        pack_id: Some("dynamique-titres-listes".into()),
        constraints: vec!["Rester lisible à 540p".into()],
        ..CreativeDirection::default()
    };
    composition.text_audio.motion_elements.push(MotionElement {
        element_id: "element-1".into(),
        label: "Badge".into(),
        anchor: MotionAnchor {
            kind: MotionAnchorKind::Clip,
            clip_id: Some("title-1".into()),
            passage_id: None,
            token_id: None,
            start_us: None,
            end_us: None,
            offset_us: 0,
        },
        style: MotionElementStyle::Badge {
            text: "Nouveau".into(),
            color_hex: "#FF6B6B".into(),
            text_color_hex: "#101014".into(),
            font_size_px: 48.0,
            padding_px: 12.0,
            radius_px: 8.0,
            corner: super::super::creative_system::BadgeCorner::TopRight,
        },
        x_percent: 50.0,
        y_percent: 50.0,
        keys: Vec::new(),
        note: "Apparaît avec le mot accentué".into(),
    });
    assert!(composition.validate().is_ok());
    let encoded = serde_json::to_string(&composition).unwrap();
    let decoded: Composition = serde_json::from_str(&encoded).unwrap();
    assert_eq!(decoded.text_audio, composition.text_audio);

    composition.text_audio.motion_elements[0].anchor.clip_id = Some("absent".into());
    assert!(composition.validate().is_err());
}

#[test]
fn sync_text_audio_from_all_tracks_orders_clips_across_multiple_tracks() {
    let mut composition = Composition::blank("project-1", "Test");
    composition
        .tracks
        .push(crate::editing_studio::composition::CompositionTrack {
            track_id: "track-2".into(),
            name: "Piste 2".into(),
            muted: false,
            locked: false,
            visible: true,
        });
    composition.text_clips.push(TextClip {
        clip_id: "clip-intro".into(),
        track_id: "track-2".into(),
        text: "Votre texte pour voir comment sa se présente".into(),
        start_us: 0,
        duration_us: 3_000_000,
        font_size_px: 72.0,
        color_hex: "#FFFFFF".into(),
        x_percent: 50.0,
        y_percent: 50.0,
        alignment: TextAlignment::Center,
        bold: false,
        box_style: None,
    });
    composition.text_clips.push(TextClip {
        clip_id: "clip-hook".into(),
        track_id: "track-1".into(),
        text: "UN MOT".into(),
        start_us: 3_000_000,
        duration_us: 8_000_000,
        font_size_px: 170.0,
        color_hex: "#FF654F".into(),
        x_percent: 50.0,
        y_percent: 50.0,
        alignment: TextAlignment::Center,
        bold: true,
        box_style: None,
    });
    composition.text_audio.passage_source_track_id = Some(ALL_TEXT_TRACKS_SOURCE.into());
    let synced = composition.sync_text_audio_from_source_track().unwrap();
    assert!(synced);
    assert_eq!(
        composition.text_audio.script,
        "Votre texte pour voir comment sa se présente\nUN MOT"
    );
    assert_eq!(composition.text_audio.passages.len(), 2);
    assert_eq!(
        composition.text_audio.passages[0].text,
        "Votre texte pour voir comment sa se présente"
    );
    assert_eq!(composition.text_audio.passages[0].start_us, 0);
    assert_eq!(composition.text_audio.passages[0].end_us, 3_000_000);
    assert_eq!(
        composition.text_audio.passages[0].source_clip_ids,
        vec!["clip-intro".to_string()]
    );
    assert_eq!(composition.text_audio.passages[1].text, "UN MOT");
    assert_eq!(composition.text_audio.passages[1].start_us, 3_000_000);
    assert_eq!(composition.text_audio.passages[1].end_us, 11_000_000);
    assert_eq!(
        composition.text_audio.passages[1].source_clip_ids,
        vec!["clip-hook".to_string()]
    );
}

#[test]
fn generate_clips_from_manual_script_creates_text_clips_and_synchronized_passages() {
    let mut composition = Composition::blank("project-1", "Test Script to Clips");
    composition.text_audio.script = "UN MOT\ndeux mots\nLE RYTHME LUI DONNE UNE FORME".into();
    let result = composition
        .apply_text_audio_edit(&TextAudioEdit::GenerateClipsFromManualScript {
            track_id: None,
            start_us: Some(0),
            replace_existing: None,
        })
        .unwrap();

    assert_eq!(result["generated_clips_count"], 3);
    assert_eq!(result["replaced_existing"], true);
    assert_eq!(composition.text_clips.len(), 3);
    assert_eq!(composition.text_audio.passages.len(), 3);

    // Clips checks
    assert_eq!(composition.text_clips[0].text, "UN MOT");
    assert_eq!(composition.text_clips[1].text, "deux mots");
    assert_eq!(
        composition.text_clips[2].text,
        "LE RYTHME LUI DONNE UNE FORME"
    );

    // Passages checks
    assert_eq!(composition.text_audio.passages[0].text, "UN MOT");
    assert_eq!(
        composition.text_audio.passages[0].source_clip_ids,
        vec![composition.text_clips[0].clip_id.clone()]
    );
    assert_eq!(composition.text_audio.passages[0].tokens.len(), 2);
    assert_eq!(composition.text_audio.passages[0].tokens[0].text, "UN");
    assert_eq!(composition.text_audio.passages[0].tokens[1].text, "MOT");

    // Source track check
    assert!(composition.text_audio.passage_source_track_id.is_some());

    // Re-generating with replacement must NOT create duplicates
    composition.text_audio.script = "PREMIER MOT MODIFIE\nSECOND MOT".into();
    let result2 = composition
        .apply_text_audio_edit(&TextAudioEdit::GenerateClipsFromManualScript {
            track_id: None,
            start_us: Some(0),
            replace_existing: Some(true),
        })
        .unwrap();

    assert_eq!(result2["generated_clips_count"], 2);
    assert_eq!(composition.text_clips.len(), 2);
    assert_eq!(composition.text_audio.passages.len(), 2);
    assert_eq!(composition.text_clips[0].text, "PREMIER MOT MODIFIE");
    assert_eq!(composition.text_clips[1].text, "SECOND MOT");

    // Testing ClearTextTrack
    let clear_result = composition
        .apply_text_audio_edit(&TextAudioEdit::ClearTextTrack { track_id: None })
        .unwrap();
    assert_eq!(clear_result["removed_clips_count"], 2);
    assert_eq!(composition.text_clips.len(), 0);
    assert_eq!(composition.text_audio.passages.len(), 0);
}

#[test]
fn reconcile_script_live_updates_in_place_inserts_deletes_and_ripples() {
    let mut composition = Composition::blank("project-live", "Test Live Sync");

    // 1. Initial live reconcile with 3 lines
    let res1 = composition
        .apply_text_audio_edit(&TextAudioEdit::ReconcileScriptLive {
            text: "Ligne une\nLigne deux originale\nLigne trois".into(),
            auto_ripple: Some(true),
        })
        .unwrap();
    assert_eq!(res1["reconciled"], true);
    assert_eq!(composition.text_clips.len(), 3);
    assert_eq!(composition.text_audio.passages.len(), 3);
    let clip_id_0 = composition.text_clips[0].clip_id.clone();
    let clip_id_1 = composition.text_clips[1].clip_id.clone();
    let clip_id_2 = composition.text_clips[2].clip_id.clone();

    // 2. In-place typo fix on line 2 (must preserve clip IDs and not duplicate)
    composition
        .apply_text_audio_edit(&TextAudioEdit::ReconcileScriptLive {
            text: "Ligne une\nLigne deux corrigée\nLigne trois".into(),
            auto_ripple: Some(true),
        })
        .unwrap();
    assert_eq!(composition.text_clips.len(), 3);
    assert_eq!(composition.text_audio.passages.len(), 3);
    assert_eq!(composition.text_clips[0].clip_id, clip_id_0);
    assert_eq!(composition.text_clips[1].clip_id, clip_id_1);
    assert_eq!(composition.text_clips[2].clip_id, clip_id_2);
    assert_eq!(composition.text_clips[1].text, "Ligne deux corrigée");

    // 3. Inserting a new line between line 1 and 2
    composition
        .apply_text_audio_edit(&TextAudioEdit::ReconcileScriptLive {
            text: "Ligne une\nLigne intermédiaire insérée\nLigne deux corrigée\nLigne trois"
                .into(),
            auto_ripple: Some(true),
        })
        .unwrap();
    assert_eq!(composition.text_clips.len(), 4);
    assert_eq!(composition.text_audio.passages.len(), 4);
    assert_eq!(composition.text_clips[0].text, "Ligne une");
    assert_eq!(
        composition.text_clips[1].text,
        "Ligne intermédiaire insérée"
    );
    assert_eq!(composition.text_clips[2].text, "Ligne deux corrigée");
    assert_eq!(composition.text_clips[3].text, "Ligne trois");
    assert_eq!(composition.text_clips[2].clip_id, clip_id_1); // Still the same clip!

    // 4. Deleting line
    composition
        .apply_text_audio_edit(&TextAudioEdit::ReconcileScriptLive {
            text: "Ligne une\nLigne deux corrigée\nLigne trois".into(),
            auto_ripple: Some(true),
        })
        .unwrap();
    assert_eq!(composition.text_clips.len(), 3);
    assert_eq!(composition.text_clips[1].text, "Ligne deux corrigée");

    // 5. User calibrates timing on passage 1 (TimingSource::Imported)
    composition.text_audio.passages[1].timing_source = TimingSource::Imported;
    composition.text_audio.passages[1].start_us = 10_000_000;
    composition.text_audio.passages[1].end_us = 14_000_000;
    composition.text_clips[1].start_us = 10_000_000;
    composition.text_clips[1].duration_us = 4_000_000;

    // Editing line 1 and line 2 must preserve the 10s-14s timing of line 2
    composition
        .apply_text_audio_edit(&TextAudioEdit::ReconcileScriptLive {
            text: "Ligne une modifiée\nLigne deux nouvelle version\nLigne trois".into(),
            auto_ripple: Some(true),
        })
        .unwrap();
    assert_eq!(composition.text_clips[1].start_us, 10_000_000);
    assert_eq!(composition.text_clips[1].duration_us, 4_000_000);
    assert_eq!(
        composition.text_clips[1].text,
        "Ligne deux nouvelle version"
    );
    // Line 3 chained automatically from line 2 end (14s)
    assert_eq!(composition.text_clips[2].start_us, 14_000_000);
}
