//! Tests unitaires hors-ligne pour Voice Studio 0 € (>= 24 tests, 0 réseau).

use super::edge_runner::{resolve_edge_profile, validate_edge_voice_id};
use super::gemini_client::{
    GeminiSynthesisPart, GeminiSynthesisRequest, GeminiVoiceDesignRequest,
    build_generate_content_payload, build_voice_design_payload, check_billing_or_quota_error,
    decode_audio_inline_data, parse_voice_design_response, split_duo_text_into_parts,
    wrap_pcm_l16_24khz_mono_to_wav,
};
use super::keyring_store::{mask_api_key, validate_api_key};
use super::pipeline::{
    VoiceSessionOptions, build_mastering_filter_chain, session_work_dir,
};
use super::store::{
    ChannelVoicePresetInput, VoiceProfileRecord, VoiceSessionRecord, VoiceStudioStore, now_ms,
    voice_studio_media_root,
};
use super::{
    AUDITION_RECOMMENDED_MAX_CHARS, GEMINI_MODEL_FLASH, GEMINI_MODEL_FLASH_LITE, GEMINI_STUDIO_VOICES,
    GenerationPurpose, VoiceErrorKind, VoiceMasteringProfile, VoiceMode, VoicePlanRequest,
    VoiceProvider, STYLE_PRESETS, clean_script_for_tts, compute_generation_fingerprint,
    detect_expressive_markers, estimate_generation_plan, split_for_generation,
    split_into_quota_safe_chunks, validate_gemini_model,
};
use super::oralizer::{
    GEMINI_OFFICIAL_INLINE_TAGS, audit_text_for_voice, prepare_text_for_provider,
};
use super::queue::{self, VoiceBatchGenerateRequest};
use super::retention::{self, VoiceRetentionPolicy};
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use std::time::Instant;

#[test]
fn studio_voices_catalog_has_30_presets() {
    assert_eq!(GEMINI_STUDIO_VOICES.len(), 30);
    assert!(GEMINI_STUDIO_VOICES.iter().any(|v| v.id == "Kore"));
    assert!(GEMINI_STUDIO_VOICES.iter().any(|v| v.id == "Charon"));
}

#[test]
fn validate_gemini_model_allows_38_and_rejects_retired() {
    assert_eq!(validate_gemini_model(None).unwrap(), GEMINI_MODEL_FLASH);
    assert_eq!(
        validate_gemini_model(Some(GEMINI_MODEL_FLASH_LITE)).unwrap(),
        GEMINI_MODEL_FLASH_LITE
    );
    assert!(validate_gemini_model(Some("gemini-2.5-flash-tts")).is_err());
    assert!(validate_gemini_model(Some("gemini-3.1-pro-tts")).is_err());
}

#[test]
fn split_chunks_preserves_sentences_tags_and_ipa() {
    let mut text = String::new();
    for i in 0..12 {
        text.push_str(&format!(
            "Phrase numéro {i} avec une respiration <short pause> et le mot /a.ɛs.ɛm.ɛl/ bien prononcé. "
        ));
    }
    let chunks = split_into_quota_safe_chunks(&text, 420);
    assert!(chunks.len() >= 2);
    for chunk in &chunks {
        let lt_count = chunk.matches('<').count();
        let gt_count = chunk.matches('>').count();
        assert_eq!(lt_count, gt_count, "Balise coupée dans: {chunk}");
        let slash_count = chunk.matches('/').count();
        assert_eq!(slash_count % 2, 0, "IPA coupé dans: {chunk}");
    }
}

#[test]
fn detect_expressive_markers_finds_tags_and_ipa() {
    let sample = "Bonjour <breath> voici ASML /a.ɛs.ɛm.ɛl/ <long pause> incroyable.";
    let markers = detect_expressive_markers(sample);
    assert!(markers.contains(&"<breath>".to_owned()));
    assert!(markers.contains(&"/a.ɛs.ɛm.ɛl/".to_owned()));
    assert!(markers.contains(&"<long pause>".to_owned()));
}

#[test]
fn clean_script_for_tts_strips_markdown_and_maps_pause() {
    let raw = "# Acte 1\n**Important** [pause]\n---\nSuite.";
    let gemini = clean_script_for_tts(raw, VoiceProvider::Gemini);
    assert!(!gemini.contains('#'));
    assert!(!gemini.contains("**"));
    assert!(gemini.contains("<short pause>"));

    let edge = clean_script_for_tts(raw, VoiceProvider::EdgeTts);
    assert!(!edge.contains("<short pause>"));
}

#[test]
fn edge_runner_blocks_forbidden_voices() {
    assert!(validate_edge_voice_id("fr-FR-RemyMultilingualNeural").is_ok());
    for forbidden in [
        "fr-FR-HenriNeural",
        "fr-FR-EloiseNeural",
        "fr-CH-FabriceNeural",
        "fr-BE-GerardNeural",
    ] {
        let err = validate_edge_voice_id(forbidden).unwrap_err();
        assert_eq!(err.kind, VoiceErrorKind::ForbiddenVoice);
    }
}

#[test]
fn edge_profiles_resolve_expected_prosody() {
    let narr = resolve_edge_profile(Some("narratif"), None);
    assert_eq!(narr.rate_percent, -4);
    assert_eq!(narr.pitch_hz, -1);

    let custom = resolve_edge_profile(Some("standard"), Some(45));
    assert_eq!(custom.rate_percent, 30);
}

#[test]
fn gemini_payload_serializes_solo_duo_and_multipart_styles() {
    let solo = GeminiSynthesisRequest {
        model: GEMINI_MODEL_FLASH.to_owned(),
        mode: VoiceMode::Solo,
        voice_id: "Kore".to_owned(),
        secondary_voice_id: None,
        parts: vec![
            GeminiSynthesisPart {
                text: "Ouverture calme.".to_owned(),
                style: Some("Documentary calm".to_owned()),
                speaker: None,
            },
            GeminiSynthesisPart {
                text: "Révélation tendue.".to_owned(),
                style: Some("Tense whisper".to_owned()),
                speaker: None,
            },
        ],
    };
    let payload = build_generate_content_payload(&solo).unwrap();
    assert_eq!(
        payload.pointer("/generationConfig/responseModalities/0").unwrap(),
        "AUDIO"
    );
    assert_eq!(
        payload
            .pointer("/generationConfig/speechConfig/voiceConfig/prebuiltVoiceConfig/voiceName")
            .unwrap(),
        "Kore"
    );
    assert_eq!(
        payload
            .pointer("/contents/0/parts/1/speechMetadata/style")
            .unwrap(),
        "Tense whisper"
    );

    let duo = GeminiSynthesisRequest {
        model: GEMINI_MODEL_FLASH_LITE.to_owned(),
        mode: VoiceMode::Duo,
        voice_id: "voice_custom_1".to_owned(),
        secondary_voice_id: Some("Charon".to_owned()),
        parts: vec![GeminiSynthesisPart {
            text: "Locuteur 1: Salut.\nLocuteur 2: Bonjour.".to_owned(),
            style: None,
            speaker: None,
        }],
    };
    let duo_payload = build_generate_content_payload(&duo).unwrap();
    assert_eq!(
        duo_payload
            .pointer("/generationConfig/speechConfig/multiSpeakerVoiceConfig/speakerVoiceConfigs/0/voiceConfig/voiceId")
            .unwrap(),
        "voice_custom_1"
    );
}

#[test]
fn billing_and_rate_limit_guards_trigger_strictly() {
    let billing =
        check_billing_or_quota_error(403, "This feature requires a paid tier with billing enabled.")
            .unwrap();
    assert_eq!(billing.kind, VoiceErrorKind::BillingRequiredBlocked);

    let rate = check_billing_or_quota_error(429, "RESOURCE_EXHAUSTED").unwrap();
    assert!(matches!(rate.kind, VoiceErrorKind::RateLimited { .. }));
}

#[test]
fn pcm_l16_24khz_wraps_to_valid_riff_wave() {
    let pcm = vec![0u8; 480];
    let wav = wrap_pcm_l16_24khz_mono_to_wav(&pcm);
    assert_eq!(&wav[..4], b"RIFF");
    assert_eq!(&wav[8..12], b"WAVE");
    assert_eq!(wav.len(), 44 + 480);

    let b64 = BASE64.encode(&pcm);
    let decoded = decode_audio_inline_data("audio/L16;codec=pcm;rate=24000", &b64).unwrap();
    assert_eq!(decoded, wav);
}

#[test]
fn keyring_validation_and_masking() {
    assert!(validate_api_key("short").is_err());
    assert!(validate_api_key("AIzaSyDummyKeyWith Spaces123456").is_err());
    let valid = validate_api_key("AIzaSyDummyValidKey1234567890").unwrap();
    assert_eq!(mask_api_key(&valid), "AIza…7890");
}

#[test]
fn sqlite_store_persists_profiles_sessions_and_quota() {
    let store = VoiceStudioStore::open_in_memory().unwrap();
    let now = now_ms();
    let profile = VoiceProfileRecord {
        profile_id: "prof_1".to_owned(),
        account_id: "acc_1".to_owned(),
        channel_id: "chan_1".to_owned(),
        provider: "gemini".to_owned(),
        voice_id: "voice_abc".to_owned(),
        display_name: "Voix Docu".to_owned(),
        mode: "prompted".to_owned(),
        base_voice: None,
        design_prompt: Some("Deep French documentary".to_owned()),
        default_style: Some("Documentary calm".to_owned()),
        sample_path: None,
        is_channel_default: true,
        created_at_ms: now,
        updated_at_ms: now,
    };
    store.upsert_profile(&profile).unwrap();
    let default_prof = store.default_profile_for_account("acc_1").unwrap().unwrap();
    assert_eq!(default_prof.voice_id, "voice_abc");

    let session = VoiceSessionRecord {
        session_id: "vs_test".to_owned(),
        project_id: "proj_1".to_owned(),
        composition_id: "comp_1".to_owned(),
        provider: "gemini".to_owned(),
        model: GEMINI_MODEL_FLASH.to_owned(),
        voice_id: "Kore".to_owned(),
        style: Some("Documentary calm".to_owned()),
        status: "paused_quota".to_owned(),
        total_chunks: 4,
        completed_chunks: 2,
        chunks_json: "[]".to_owned(),
        options_json: "{}".to_owned(),
        output_wav_path: None,
        duration_sec: Some(12.5),
        measured_lufs: Some(-14.1),
        true_peak_db: Some(-1.6),
        last_error: Some("HTTP 429".to_owned()),
        created_at_ms: now,
        updated_at_ms: now,
        batch_id: None,
        purpose: "audition".to_owned(),
        pinned: false,
        inserted_count: 0,
        fingerprint: None,
        display_label: None,
        review_status: "inbox".to_owned(),
        review_note: String::new(),
    };
    store.upsert_session(&session).unwrap();
    let loaded = store.get_session("vs_test").unwrap().unwrap();
    assert_eq!(loaded.completed_chunks, 2);
    assert_eq!(loaded.status, "paused_quota");
    assert_eq!(loaded.duration_sec, Some(12.5));
    assert_eq!(loaded.measured_lufs, Some(-14.1));
    assert_eq!(loaded.true_peak_db, Some(-1.6));

    store
        .record_quota_usage("gemini", GEMINI_MODEL_FLASH, 3, 4500)
        .unwrap();
    assert_eq!(store.today_gemini_request_count().unwrap(), 3);
}

#[test]
fn voice_studio_v1_schemas_validate_valid_payloads() {
    let gen_schema: serde_json::Value = serde_json::from_str(include_str!(
        "../../../schemas/voice-studio-generate-request.v1.schema.json"
    ))
    .unwrap();
    let gen_validator = jsonschema::validator_for(&gen_schema).unwrap();
    let valid_gen = serde_json::json!({
        "provider": "gemini",
        "model": "gemini-3.8-flash-tts",
        "mode": "solo",
        "purpose": "audition",
        "voiceId": "Kore",
        "text": "Bonjour le monde.",
        "userAuthorization": "demande-explicite"
    });
    assert!(gen_validator.is_valid(&valid_gen));

    let design_schema: serde_json::Value = serde_json::from_str(include_str!(
        "../../../schemas/voice-studio-design-request.v1.schema.json"
    ))
    .unwrap();
    let design_validator = jsonschema::validator_for(&design_schema).unwrap();
    let valid_design = serde_json::json!({
        "mode": "prompted",
        "prompt": "Warm French documentary narrator",
        "sampleText": "Ceci est un test.",
        "displayName": "Narrateur FR"
    });
    assert!(design_validator.is_valid(&valid_design));
}

#[test]
fn library_cache_stores_and_retrieves_within_ttl() {
    let store = VoiceStudioStore::open_in_memory().unwrap();
    store
        .set_library_cache("gemini_voices", r#"{"voices":[{"name":"Kore"}]}"#)
        .unwrap();
    let cached = store.get_library_cache("gemini_voices").unwrap().unwrap();
    assert!(cached.contains("Kore"));
}

fn sample_session(id: &str, status: &str, age_ms: i64) -> VoiceSessionRecord {
    let created = now_ms() - age_ms;
    VoiceSessionRecord {
        session_id: id.to_owned(),
        project_id: "proj_v2".to_owned(),
        composition_id: "comp_v2".to_owned(),
        provider: "edge_tts".to_owned(),
        model: "edge-tts-local".to_owned(),
        voice_id: "fr-FR-RemyMultilingualNeural".to_owned(),
        style: None,
        status: status.to_owned(),
        total_chunks: 1,
        completed_chunks: 1,
        chunks_json: "[]".to_owned(),
        options_json: "{}".to_owned(),
        output_wav_path: None,
        duration_sec: Some(1.0),
        measured_lufs: Some(-14.0),
        true_peak_db: Some(-1.5),
        last_error: None,
        created_at_ms: created,
        updated_at_ms: created,
        batch_id: None,
        purpose: "audition".to_owned(),
        pinned: false,
        inserted_count: 0,
        fingerprint: None,
        display_label: Some("Remy".to_owned()),
        review_status: "inbox".to_owned(),
        review_note: String::new(),
    }
}

#[test]
fn plan_adapts_chunks_and_warns_on_long_audition() {
    let long_text = "Phrase de test très longue. ".repeat(40);
    let gemini = estimate_generation_plan(&VoicePlanRequest {
        provider: VoiceProvider::Gemini,
        model: None,
        mode: None,
        purpose: Some(GenerationPurpose::Audition),
        text: long_text.clone(),
        voice_ids: vec!["Kore".to_owned()],
        style: None,
        clean_markdown: None,
        chunk_target_chars: None,
        pacing_ms: None,
    })
    .unwrap();
    assert!(gemini.char_count > AUDITION_RECOMMENDED_MAX_CHARS);
    assert!(gemini.audition_text_too_long);
    assert_eq!(gemini.concurrency, 1);
    assert!(!gemini.warnings.is_empty());
    assert_eq!(gemini.pacing_ms, 4_000);
    assert_eq!(gemini.voice_count, 1);

    let edge = estimate_generation_plan(&VoicePlanRequest {
        provider: VoiceProvider::EdgeTts,
        model: None,
        mode: None,
        purpose: Some(GenerationPurpose::Segment),
        text: "Bonjour.".to_owned(),
        voice_ids: vec!["fr-FR-RemyMultilingualNeural".to_owned()],
        style: None,
        clean_markdown: None,
        chunk_target_chars: None,
        pacing_ms: None,
    })
    .unwrap();
    assert_eq!(edge.concurrency, 2);
    assert!(!edge.audition_text_too_long);
}

#[test]
fn split_duo_preserves_speaker_turns() {
    let mut text = String::new();
    for index in 0..6 {
        text.push_str(&format!(
            "Locuteur {}: Réplique numéro {index} avec assez de contenu pour occuper de la place.\n",
            if index % 2 == 0 { 1 } else { 2 }
        ));
    }
    let chunks = split_for_generation(
        &text,
        VoiceProvider::Gemini,
        GenerationPurpose::Segment,
        VoiceMode::Duo,
        Some(400),
    );
    assert!(chunks.len() >= 2, "chunks={chunks:?}");
    for chunk in &chunks {
        for line in chunk.lines() {
            assert!(
                line.to_lowercase().starts_with("locuteur 1:")
                    || line.to_lowercase().starts_with("locuteur 2:"),
                "tour de parole coupé : {chunk}"
            );
        }
    }
}

#[test]
fn fingerprint_is_stable_and_detects_changes() {
    let base = compute_generation_fingerprint(
        VoiceProvider::Gemini,
        GEMINI_MODEL_FLASH,
        VoiceMode::Solo,
        "Kore",
        None,
        Some("Documentary calm"),
        "Bonjour le monde.",
        None,
        None,
        400,
        true,
        VoiceMasteringProfile::default(),
    );
    let again = compute_generation_fingerprint(
        VoiceProvider::Gemini,
        GEMINI_MODEL_FLASH,
        VoiceMode::Solo,
        "Kore",
        None,
        Some("Documentary calm"),
        "Bonjour le monde.",
        None,
        None,
        400,
        true,
        VoiceMasteringProfile::default(),
    );
    assert_eq!(base, again);
    assert_eq!(base.len(), 64);

    let other_voice = compute_generation_fingerprint(
        VoiceProvider::Gemini,
        GEMINI_MODEL_FLASH,
        VoiceMode::Solo,
        "Charon",
        None,
        Some("Documentary calm"),
        "Bonjour le monde.",
        None,
        None,
        400,
        true,
        VoiceMasteringProfile::default(),
    );
    assert_ne!(base, other_voice);
    let other_style = compute_generation_fingerprint(
        VoiceProvider::Gemini,
        GEMINI_MODEL_FLASH,
        VoiceMode::Solo,
        "Kore",
        None,
        Some("Tense whisper"),
        "Bonjour le monde.",
        None,
        None,
        400,
        true,
        VoiceMasteringProfile::default(),
    );
    assert_ne!(base, other_style);
}

#[test]
fn store_migrates_v1_sessions_and_persists_pin_and_inserted_count() {
    let store = VoiceStudioStore::open_in_memory().unwrap();
    let session = sample_session("vs_pin", "completed", 0);
    store.upsert_session(&session).unwrap();

    let loaded = store.get_session("vs_pin").unwrap().unwrap();
    assert_eq!(loaded.purpose, "audition");
    assert!(!loaded.pinned);
    assert_eq!(loaded.inserted_count, 0);
    assert!(loaded.batch_id.is_none());

    let pinned = store.set_session_pinned("vs_pin", true).unwrap();
    assert!(pinned.pinned);
    store.increment_session_inserted("vs_pin").unwrap();
    store.increment_session_inserted("vs_pin").unwrap();

    let filter = super::store::SessionListFilter {
        pinned_only: true,
        limit: 10,
        ..Default::default()
    };
    let pinned_sessions = store.list_sessions_filtered(&filter).unwrap();
    assert_eq!(pinned_sessions.len(), 1);
    assert_eq!(pinned_sessions[0].inserted_count, 2);

    let uninserted = store
        .list_sessions_filtered(&super::store::SessionListFilter {
            uninserted_only: true,
            limit: 10,
            ..Default::default()
        })
        .unwrap();
    assert!(uninserted.is_empty());
}

#[test]
fn orphan_running_sessions_marked_interrupted_on_recovery() {
    let store = VoiceStudioStore::open_in_memory().unwrap();
    store
        .upsert_session(&sample_session("vs_running", "running", 0))
        .unwrap();
    store
        .upsert_session(&sample_session("vs_queued", "queued", 0))
        .unwrap();
    store
        .upsert_session(&sample_session("vs_done", "completed", 0))
        .unwrap();

    let changed = store.mark_orphaned_running_sessions_interrupted().unwrap();
    assert_eq!(changed, 2);
    assert_eq!(
        store.get_session("vs_running").unwrap().unwrap().status,
        "interrupted"
    );
    assert_eq!(
        store.get_session("vs_queued").unwrap().unwrap().status,
        "interrupted"
    );
    assert_eq!(
        store.get_session("vs_done").unwrap().unwrap().status,
        "completed"
    );
}

#[test]
fn cancel_token_interrupts_sleep_quickly() {
    let token_id = "vs_cancel_probe";
    queue::register_cancel_token(token_id);
    assert!(!queue::is_cancelled(token_id));
    let started = Instant::now();
    queue::request_cancel(token_id);
    assert!(queue::interruptible_sleep_ms(5_000, &[token_id]));
    assert!(started.elapsed().as_millis() < 500);
    queue::unregister_cancel_token(token_id);
    assert!(!queue::request_cancel(token_id));
}

#[test]
fn batch_preparation_deduplicates_voices_and_respects_max_limit() {
    let store = VoiceStudioStore::open_in_memory().unwrap();
    let request = |voices: Vec<&str>, skip: Option<bool>| VoiceBatchGenerateRequest {
        project_id: Some("proj_v2".to_owned()),
        composition_id: None,
        provider: VoiceProvider::EdgeTts,
        model: None,
        mode: None,
        purpose: Some(GenerationPurpose::Audition),
        voice_ids: voices.into_iter().map(str::to_owned).collect(),
        secondary_voice_id: None,
        text: "Bonjour, ceci est un test de lot.".to_owned(),
        style: None,
        edge_profile: None,
        edge_rate_percent: None,
        clean_markdown: None,
        chunk_target_chars: None,
        pacing_ms: None,
        trim_silences_ms: None,
        normalize_lufs: None,
        mastering_profile: None,
        skip_duplicates: skip,
        user_authorization: None,
    };

    let dedup = queue::prepare_batch_generation_with_store(
        &store,
        &request(
            vec![
                "fr-FR-RemyMultilingualNeural",
                "fr-FR-RemyMultilingualNeural",
                "fr-FR-VivienneMultilingualNeural",
            ],
            None,
        ),
    )
    .unwrap();
    assert_eq!(dedup.batch.total_items, 2);
    assert_eq!(dedup.queued_session_ids.len(), 2);
    assert!(dedup.reused_sessions.is_empty());

    let too_many: Vec<String> = (0..11).map(|index| format!("voix_{index}")).collect();
    let mut oversized = request(vec!["fr-FR-RemyMultilingualNeural"], None);
    oversized.voice_ids = too_many;
    let error = queue::prepare_batch_generation_with_store(&store, &oversized).unwrap_err();
    assert_eq!(error.kind, VoiceErrorKind::InvalidInput);

    let wav_path = std::env::temp_dir().join(format!("vs_dedupe_{}.wav", std::process::id()));
    std::fs::write(&wav_path, b"RIFF-demo").unwrap();
    let mut completed = store
        .get_session(&dedup.queued_session_ids[0])
        .unwrap()
        .unwrap();
    completed.status = "completed".to_owned();
    completed.output_wav_path = Some(wav_path.to_string_lossy().to_string());
    store.upsert_session(&completed).unwrap();

    let reused = queue::prepare_batch_generation_with_store(
        &store,
        &request(
            vec![
                "fr-FR-RemyMultilingualNeural",
                "fr-FR-VivienneMultilingualNeural",
            ],
            Some(true),
        ),
    )
    .unwrap();
    assert_eq!(reused.reused_sessions.len(), 1);
    assert_eq!(reused.queued_session_ids.len(), 1);
    let _ = std::fs::remove_file(&wav_path);
}

#[test]
fn retention_policy_defaults_to_manual_and_never_auto_deletes() {
    let store = VoiceStudioStore::open_in_memory().unwrap();
    store
        .upsert_session(&sample_session("vs_old_unprotected", "completed", 40 * 86_400_000))
        .unwrap();

    let policy = store.get_retention_policy("acc_test").unwrap();
    assert_eq!(policy.mode, "manual");
    assert_eq!(policy.retention_days, 30);
    assert_eq!(policy.max_takes_per_project, 0);
    assert!(policy.protect_pinned);
    assert!(policy.protect_inserted);
    assert_eq!(policy.last_auto_cleanup_ms, 0);

    assert!(retention::maybe_run_auto_cleanup(&store, "acc_test").unwrap().is_none());
    assert!(store.get_session("vs_old_unprotected").unwrap().is_some());
}

#[test]
fn retention_cleanup_dry_run_and_apply_respect_pins_inserted_and_active() {
    let store = VoiceStudioStore::open_in_memory().unwrap();
    let old = 40 * 86_400_000;
    store
        .upsert_session(&sample_session("vs_eligible", "completed", old))
        .unwrap();
    let mut pinned = sample_session("vs_pinned", "completed", old);
    pinned.pinned = true;
    store.upsert_session(&pinned).unwrap();
    let mut inserted = sample_session("vs_inserted", "completed", old);
    inserted.inserted_count = 2;
    store.upsert_session(&inserted).unwrap();
    store
        .upsert_session(&sample_session("vs_active", "running", old))
        .unwrap();

    let temp_root =
        std::env::temp_dir().join(format!("tc_voice_ret_{}", uuid::Uuid::new_v4().simple()));
    let work_root = temp_root.join("voice-studio-work");
    let preview_root = temp_root.join("voice-previews");
    std::fs::create_dir_all(work_root.join("vs_eligible")).unwrap();
    std::fs::create_dir_all(work_root.join("vs_pinned")).unwrap();
    std::fs::create_dir_all(&preview_root).unwrap();
    std::fs::write(work_root.join("vs_eligible/final_voice.wav"), b"RIFF1234").unwrap();
    std::fs::write(work_root.join("vs_pinned/final_voice.wav"), b"RIFF5678").unwrap();
    let sentinel = temp_root.join("sentinel.txt");
    std::fs::write(&sentinel, b"keep").unwrap();

    let policy = VoiceRetentionPolicy::default_for("acc_test");
    let dry =
        retention::run_cleanup_in_roots(&store, &policy, true, &work_root, &preview_root)
            .unwrap();
    assert!(dry.dry_run);
    assert_eq!(dry.eligible_session_ids, vec!["vs_eligible".to_owned()]);
    assert!(dry.deleted_session_ids.is_empty());
    assert!(dry.estimated_reclaim_bytes > 0);
    assert_eq!(dry.reclaimed_bytes, 0);
    assert_eq!(dry.skipped_active_ids, vec!["vs_active".to_owned()]);
    assert!(store.get_session("vs_eligible").unwrap().is_some());
    assert!(work_root.join("vs_eligible").exists());

    let applied =
        retention::run_cleanup_in_roots(&store, &policy, false, &work_root, &preview_root)
            .unwrap();
    assert_eq!(applied.deleted_session_ids, vec!["vs_eligible".to_owned()]);
    assert!(applied.reclaimed_bytes > 0);
    assert!(!work_root.join("vs_eligible").exists());
    assert!(work_root.join("vs_pinned").exists());
    assert!(sentinel.exists());
    assert!(store.get_session("vs_eligible").unwrap().is_none());
    assert!(store.get_session("vs_pinned").unwrap().is_some());
    assert!(store.get_session("vs_inserted").unwrap().is_some());
    assert!(store.get_session("vs_active").unwrap().is_some());

    let _ = std::fs::remove_dir_all(&temp_root);
}

#[test]
fn delete_sessions_skips_active_and_removes_completed_work_dir() {
    let store = VoiceStudioStore::open_in_memory().unwrap();
    store
        .upsert_session(&sample_session("vs_busy", "running", 0))
        .unwrap();
    store
        .upsert_session(&sample_session("vs_keepable", "completed", 0))
        .unwrap();

    let temp_root =
        std::env::temp_dir().join(format!("tc_voice_ret_{}", uuid::Uuid::new_v4().simple()));
    let work_root = temp_root.join("voice-studio-work");
    std::fs::create_dir_all(work_root.join("vs_busy")).unwrap();
    std::fs::create_dir_all(work_root.join("vs_keepable")).unwrap();
    std::fs::write(work_root.join("vs_keepable/final_voice.wav"), b"RIFF9999").unwrap();

    let result = retention::delete_sessions_now_in_root(
        &store,
        &["vs_busy".to_owned(), "vs_keepable".to_owned()],
        &work_root,
    )
    .unwrap();
    assert_eq!(result["skippedActiveIds"][0], "vs_busy");
    assert_eq!(result["deletedSessionIds"][0], "vs_keepable");
    assert!(store.get_session("vs_busy").unwrap().is_some());
    assert!(store.get_session("vs_keepable").unwrap().is_none());
    assert!(work_root.join("vs_busy").exists());
    assert!(!work_root.join("vs_keepable").exists());

    let _ = std::fs::remove_dir_all(&temp_root);
}

#[test]
fn voice_studio_media_paths_stay_inside_editing_studio_root() {
    let root = voice_studio_media_root();
    assert_eq!(
        root.file_name().and_then(|s| s.to_str()),
        Some("editing-studio")
    );
    let work = session_work_dir("vs_demo");
    assert!(work.starts_with(&root));
}

#[test]
fn solo_and_batch_fingerprints_match_for_identical_params() {
    let solo = compute_generation_fingerprint(
        VoiceProvider::Gemini,
        GEMINI_MODEL_FLASH_LITE,
        VoiceMode::Solo,
        "Kore",
        None,
        Some("Documentary calm"),
        "Bonjour le monde.",
        None,
        None,
        400,
        true,
        VoiceMasteringProfile::default(),
    );
    let batch = compute_generation_fingerprint(
        VoiceProvider::Gemini,
        GEMINI_MODEL_FLASH_LITE,
        VoiceMode::Solo,
        "Kore",
        None,
        Some("Documentary calm"),
        "Bonjour le monde.",
        None,
        None,
        400,
        true,
        VoiceMasteringProfile::default(),
    );
    assert_eq!(solo, batch);
}

#[test]
fn oralizer_strips_markdown_brackets_ipa_and_keeps_official_gemini_tags() {
    let text = prepare_text_for_provider(
        "## Titre\n- **que ASML** [pause] [rires] [Doc](https://example.test/a) /aɛsɛmɛl/ <BREATH> <applause> 12/2026 24/7\n---",
        VoiceProvider::Gemini,
    );
    assert_eq!(
        text,
        "Titre\nqu'ASML <short pause> Doc <breath> 12/2026 24/7"
    );
    assert_eq!(GEMINI_OFFICIAL_INLINE_TAGS.len(), 12);
}

#[test]
fn oralizer_preserves_slashes_in_units_and_compound_nouns() {
    let text = prepare_text_for_provider(
        "50 machines/an. Puis 90 puces/an. La vitesse est de 80 km/h.",
        VoiceProvider::Gemini,
    );
    assert_eq!(
        text,
        "50 machines/an. Puis 90 puces/an. La vitesse est de 80 km/h."
    );
}

#[test]
fn oralizer_converts_pauses_and_strips_all_angle_tags_for_edge_tts() {
    let text = prepare_text_for_provider(
        "Début [pause] Milieu [pause longue] Fin <breath> <break time=\"1s\">",
        VoiceProvider::EdgeTts,
    );
    assert_eq!(text, "Début\nMilieu\n\nFin");
    assert!(!text.contains('<'));
}

#[test]
fn oral_audit_flags_long_sentences_and_style_drift_risk() {
    let text = format!("{}.", "mot ".repeat(33));
    let audit = audit_text_for_voice(
        &text,
        Some(&format!("quiet {}", "calm ".repeat(30))),
        VoiceProvider::Gemini,
    );
    assert_eq!(audit.long_sentence_count, 1);
    assert!(audit.style_drift_risk);
    assert_eq!(audit.score, 67);
    assert!(
        audit
            .warnings
            .iter()
            .any(|warning| warning.contains("dépassent 32 mots"))
    );
    assert!(
        audit
            .warnings
            .iter()
            .any(|warning| warning.contains("trop longue"))
    );
}

#[test]
fn oral_audit_ignores_markdown_links_and_normalized_pause_markers() {
    let audit = audit_text_for_voice(
        "[Documentation](https://example.test) [pause] [pause courte] [pause longue]",
        None,
        VoiceProvider::Gemini,
    );
    assert_eq!(audit.stripped_incompatible_tags, 0);
    assert!(
        !audit
            .warnings
            .iter()
            .any(|warning| warning.contains("seront nettoyées automatiquement"))
    );

    let audit = audit_text_for_voice("[rires]", None, VoiceProvider::Gemini);
    assert_eq!(audit.stripped_incompatible_tags, 1);
}

fn duo_warnings(text: &str) -> Vec<String> {
    audit_text_for_voice(text, None, VoiceProvider::Gemini)
        .warnings
        .into_iter()
        .filter(|warning| warning.starts_with("Duo :"))
        .collect()
}

#[test]
fn oral_audit_duo_clean_script_and_solo_text_raise_no_duo_warning() {
    let clean = "Locuteur 1: Dix mille tâches : n8n coûte combien ?\n\
Locuteur 2: n8n affiche vingt-quatre euros par mois pour deux mille cinq cents exécutions, et le plan communautaire reste gratuit si vous hébergez le serveur vous-même.\n\
Locuteur 1: Le serveur coûte quelques euros par mois chez un hébergeur, mais il ajoute surtout du temps de maintenance que la page de tarifs ne chiffre pas du tout.\n\
Locuteur 2: Donc le vrai prix, c'est quoi ?\n\
Locuteur 1: Le vrai prix, c'est le serveur plus vos heures de maintenance : comptez deux heures par mois, et la facture change de nature.\n\
Locuteur 2: Sauf si vous comptez vos heures.";
    assert!(duo_warnings(clean).is_empty(), "{:?}", duo_warnings(clean));

    // Un texte solo n'est jamais audité comme un Duo, même avec un tic listé.
    assert!(duo_warnings("Absolument. Tout à fait. C'est fascinant.").is_empty());
    // Un seul des deux locuteurs ne constitue pas un Duo.
    assert!(duo_warnings("Locuteur 1: Absolument.\nLocuteur 1: Tout à fait.").is_empty());
}

#[test]
fn oral_audit_duo_robotic_script_raises_four_non_blocking_warnings() {
    let long_turn = vec!["mot"; 100].join(" ");
    let robotic = format!(
        "Locuteur 1: {long_turn}\nLocuteur 2: Tout à fait.\nLocuteur 1: Absolument.\nLocuteur 2: Excellente question !\nLocuteur 1: C'est fascinant.\nLocuteur 2: Oui."
    );
    let audit = audit_text_for_voice(&robotic, None, VoiceProvider::Gemini);
    let duo = duo_warnings(&robotic);
    assert_eq!(duo.len(), 4, "{duo:?}");
    assert!(duo.iter().any(|w| w.contains("75 mots")));
    assert!(duo.iter().any(|w| w.contains("« tout à fait »")
        && w.contains("« absolument »")
        && w.contains("« excellente question »")
        && w.contains("« c'est fascinant »")));
    assert!(duo.iter().any(|w| w.contains("ping-pong monotone")));
    assert!(duo.iter().any(|w| w.contains("déséquilibre")));
    // Non bloquant : le score et le décompte des phrases longues restent ceux du texte brut.
    assert!(audit.score > 0);
    assert!(!audit.style_drift_risk);
}

#[test]
fn gemini_design_payload_matches_v1beta_voices_nested_schema_for_prompted_and_remixed() {
    let prompted = GeminiVoiceDesignRequest {
        mode: "prompted".to_owned(),
        prompt: "  Voix documentaire chaleureuse  ".to_owned(),
        base_voice: Some(" Base ".to_owned()),
        sample_text: "Bonjour".to_owned(),
        store: true,
        display_name: Some(" Voix test ".to_owned()),
        language_code: None,
    };
    let payload = build_voice_design_payload(&prompted).unwrap();
    assert_eq!(payload["store"], true);
    assert_eq!(payload["voice"]["type"], "prompted");
    assert_eq!(payload["voice"]["display_name"], "Voix test");
    assert_eq!(payload["voice"]["language_code"], "fr-FR");
    assert_eq!(payload["voice"]["prompted"]["input"], "Voix documentaire chaleureuse");
    assert!(payload["voice"]["prompted"].get("base_voice").is_none());

    let remixed = GeminiVoiceDesignRequest {
        mode: "remixed".to_owned(),
        prompt: "Voix remixée".to_owned(),
        base_voice: Some(" Kore ".to_owned()),
        sample_text: "Bonjour".to_owned(),
        store: false,
        display_name: None,
        language_code: Some(" fr-CA ".to_owned()),
    };
    let payload = build_voice_design_payload(&remixed).unwrap();
    assert_eq!(payload["voice"]["prompted"]["base_voice"], "Kore");
    assert_eq!(payload["voice"]["language_code"], "fr-CA");
}

#[test]
fn gemini_design_response_parses_snake_case_and_camel_case_without_network() {
    let response = parse_voice_design_response(&serde_json::json!({
        "id": "voice_snake",
        "sample_audio": { "mime_type": "audio/wav", "data": BASE64.encode([1_u8, 2, 3]) }
    }))
    .unwrap();
    assert_eq!(response.voice_id, "voice_snake");
    assert_eq!(response.wav_bytes, vec![1, 2, 3]);

    let compatible = parse_voice_design_response(&serde_json::json!({
        "voice": { "id": "voice_nested" },
        "sampleAudio": {
            "mimeType": "audio/L16;codec=pcm;rate=24000",
            "data": BASE64.encode([0_u8, 0])
        }
    }))
    .unwrap();
    assert_eq!(compatible.voice_id, "voice_nested");
    assert_eq!(&compatible.wav_bytes[..4], b"RIFF");
}

#[test]
fn gemini_duo_payload_splits_turns_into_parts_with_speech_metadata_speaker() {
    let parts = split_duo_text_into_parts(
        "Locuteur 1: Salut.\nSpeaker 1: Comment vas-tu?\nSpeaker 2: Très bien.",
        Some("Warm, sincere"),
    );
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[0].text, "Salut.\nComment vas-tu?");
    assert_eq!(parts[0].speaker.as_deref(), Some("Locuteur 1"));
    assert_eq!(parts[1].speaker.as_deref(), Some("Locuteur 2"));

    let payload = build_generate_content_payload(&GeminiSynthesisRequest {
        model: GEMINI_MODEL_FLASH.to_owned(),
        mode: VoiceMode::Duo,
        voice_id: "Kore".to_owned(),
        secondary_voice_id: Some("Charon".to_owned()),
        parts: vec![GeminiSynthesisPart {
            text: "Locuteur 1: Salut.\nLocuteur 2: Bonjour.".to_owned(),
            style: Some("Warm, sincere".to_owned()),
            speaker: None,
        }],
    })
    .unwrap();
    let emitted = payload.pointer("/contents/0/parts").unwrap().as_array().unwrap();
    assert_eq!(emitted.len(), 2);
    assert_eq!(emitted[0]["text"], "Salut.");
    assert_eq!(emitted[0]["speechMetadata"]["speaker"], "Locuteur 1");
    assert_eq!(emitted[0]["speechMetadata"]["style"], "Warm, sincere");
    assert_eq!(emitted[1]["speechMetadata"]["speaker"], "Locuteur 2");
    assert!(!emitted[0]["text"].as_str().unwrap().contains("Locuteur"));
}

#[test]
fn style_presets_start_with_empty_natural_default() {
    assert_eq!(STYLE_PRESETS[0], ("Naturel pur (recommandé)", ""));
    assert_eq!(STYLE_PRESETS.len(), 6);
}

#[test]
fn mastering_filter_chain_builds_documentary_warm_podcast_close_clean_and_raw() {
    let documentary = build_mastering_filter_chain(
        VoiceMasteringProfile::DocumentaryWarm,
        400,
        true,
    );
    assert!(documentary[0].contains("stop_silence=0.260"));
    assert!(documentary.contains(&"equalizer=f=3000:t=q:w=1.6:g=-1.6".to_owned()));
    assert!(documentary.contains(
        &"acompressor=threshold=-18dB:ratio=2.2:attack=15:release=180:makeup=1".to_owned()
    ));

    let podcast =
        build_mastering_filter_chain(VoiceMasteringProfile::PodcastClose, 0, true);
    assert!(podcast.contains(&"highpass=f=80".to_owned()));
    assert!(podcast.contains(&"equalizer=f=2200:t=q:w=1.5:g=1.0".to_owned()));

    let clean =
        build_mastering_filter_chain(VoiceMasteringProfile::CleanBroadcast, 0, true);
    assert_eq!(clean.len(), 2);
    assert!(clean.contains(&"highpass=f=75".to_owned()));

    let raw = build_mastering_filter_chain(VoiceMasteringProfile::Raw, 400, true);
    assert_eq!(raw.len(), 1);
    assert!(raw[0].starts_with("silenceremove="));
    assert!(build_mastering_filter_chain(VoiceMasteringProfile::DocumentaryWarm, 0, false).is_empty());
}

#[test]
fn fingerprint_changes_when_mastering_profile_changes() {
    let fingerprint = |profile| {
        compute_generation_fingerprint(
            VoiceProvider::Gemini,
            GEMINI_MODEL_FLASH,
            VoiceMode::Solo,
            "Kore",
            None,
            None,
            "Bonjour.",
            None,
            None,
            0,
            true,
            profile,
        )
    };
    assert_ne!(
        fingerprint(VoiceMasteringProfile::DocumentaryWarm),
        fingerprint(VoiceMasteringProfile::PodcastClose)
    );
}

#[test]
fn audio_skills_catalog_includes_human_voice_direction() {
    let skills = crate::editing_studio::audio_skills_catalog();
    assert_eq!(skills.len(), 6);
    let skill = skills
        .iter()
        .find(|skill| skill.id == "human_voice_direction")
        .expect("human voice skill");
    assert!(skill.markdown_guide.contains("Hook"));
    assert!(skill.markdown_guide.contains("documentary_warm"));
}

#[test]
fn voice_session_options_defaults_mastering_for_legacy_json() {
    let options: VoiceSessionOptions =
        serde_json::from_str(r#"{"mode":"solo","pacingMs":4000,"trimSilencesMs":0,"normalizeLufs":false}"#)
            .unwrap();
    assert_eq!(
        options.mastering_profile,
        VoiceMasteringProfile::DocumentaryWarm
    );
}

#[test]
fn review_status_keeps_one_full_narration_master_and_protects_from_cleanup() {
    let store = VoiceStudioStore::open_in_memory().unwrap();
    let day = 86_400_000;
    for (id, purpose) in [
        ("vs_full_a", "full_narration"),
        ("vs_full_b", "full_narration"),
        ("vs_aud_a", "audition"),
        ("vs_aud_b", "audition"),
        ("vs_old", "audition"),
    ] {
        let mut session = sample_session(id, "completed", 90 * day);
        session.purpose = purpose.to_owned();
        store.upsert_session(&session).unwrap();
    }

    let review = |id: &str, status: &str| store.set_session_review(id, status, None).unwrap();
    let status_of = |id: &str| store.get_session(id).unwrap().unwrap().review_status;

    assert_eq!(status_of("vs_old"), "inbox");
    store
        .set_session_review("vs_full_a", "approved", Some(" bon débit "))
        .unwrap();
    review("vs_aud_a", "approved");
    review("vs_aud_b", "approved");
    review("vs_full_b", "approved");
    assert_eq!(status_of("vs_full_a"), "shortlist");
    assert_eq!(status_of("vs_full_b"), "approved");
    assert_eq!(status_of("vs_aud_a"), "approved");
    assert_eq!(status_of("vs_aud_b"), "approved");
    let demoted = store.get_session("vs_full_a").unwrap().unwrap();
    assert!(demoted.pinned);
    assert_eq!(demoted.review_note, "bon débit");

    assert!(!review("vs_aud_b", "rejected").pinned);
    assert!(store.set_session_review("vs_aud_b", "maybe", None).is_err());
    let approved = store
        .list_sessions_filtered(&super::store::SessionListFilter {
            review_status: Some("approved".to_owned()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(approved.len(), 2);

    // Désépingler à la main ne retire pas la protection d'une prise curée.
    store.set_session_pinned("vs_full_b", false).unwrap();
    let root = std::env::temp_dir().join(format!("tc_voice_review_{}", uuid::Uuid::new_v4()));
    let mut policy = super::retention::VoiceRetentionPolicy::default_for("acc_review");
    policy.mode = "auto".to_owned();
    policy.retention_days = 30;
    let report = super::retention::run_cleanup_in_roots(
        &store,
        &policy,
        true,
        &root.join("work"),
        &root.join("previews"),
    )
    .unwrap();
    let mut eligible = report.eligible_session_ids;
    eligible.sort();
    assert_eq!(eligible, vec!["vs_aud_b".to_owned(), "vs_old".to_owned()]);
}

fn write_silent_wav(path: &std::path::Path) {
    let rate = 8_000_u32;
    let data_len = rate * 2;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16_u32.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&rate.to_le_bytes());
    bytes.extend_from_slice(&(rate * 2).to_le_bytes());
    bytes.extend_from_slice(&2_u16.to_le_bytes());
    bytes.extend_from_slice(&16_u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_len.to_le_bytes());
    bytes.resize(bytes.len() + data_len as usize, 0);
    std::fs::write(path, bytes).unwrap();
}

#[test]
fn insert_candidate_clip_creates_default_composition_and_refuses_rejected_take() {
    use crate::editing_studio::{StudioStore, VoiceoverCandidateStatus};

    let dir = std::env::temp_dir().join(format!("tc_voice_insert_{}", uuid::Uuid::new_v4()));
    let desktop_root = dir.join("app").join("desktop");
    std::fs::create_dir_all(&desktop_root).unwrap();
    let mut studio = StudioStore::from_root(&desktop_root).unwrap();
    let project = crate::storage::ProjectRegistryProjection {
        folder_id: "00000001".to_owned(),
        project_id: format!("projet-{}", uuid::Uuid::new_v4()),
        title: "Test insertion voix".to_owned(),
        draft_id: None,
        archived: false,
        link_status: Default::default(),
        observed_capcut_title: None,
        link_issue: None,
    };
    studio
        .database
        .ensure_local_quiz_test_project_registry(&project, &"0".repeat(64))
        .unwrap();

    let wav = dir.join("take.wav");
    write_silent_wav(&wav);
    let voice_store = VoiceStudioStore::open_in_memory().unwrap();
    for id in ["vs_ok", "vs_no"] {
        let mut session = sample_session(id, "completed", 0);
        session.project_id = project.project_id.clone();
        session.output_wav_path = Some(wav.to_string_lossy().into_owned());
        voice_store.upsert_session(&session).unwrap();
    }
    voice_store.set_session_review("vs_ok", "approved", None).unwrap();
    voice_store.set_session_review("vs_no", "rejected", None).unwrap();

    let refused = super::pipeline::insert_candidate_clip_in(
        &voice_store,
        &mut studio,
        &project.project_id,
        None,
        "vs_no",
        0,
    );
    assert!(refused.is_err());
    assert!(studio.list_compositions(&project.project_id).unwrap().is_empty());

    let result = super::pipeline::insert_candidate_clip_in(
        &voice_store,
        &mut studio,
        &project.project_id,
        None,
        "vs_ok",
        0,
    )
    .unwrap();
    assert_eq!(result["status"], serde_json::json!("validated"));
    let compositions = studio.list_compositions(&project.project_id).unwrap();
    assert_eq!(compositions.len(), 1);
    let composition = &compositions[0];
    assert_eq!(composition.name, "Montage principal");
    assert_eq!((composition.width, composition.height), (1920, 1080));
    let clip = &composition.audio_clips[0];
    assert_eq!(clip.track_id, "voiceover");
    assert_eq!(
        clip.voiceover_generation.as_ref().unwrap().status,
        VoiceoverCandidateStatus::Validated
    );
    let _ = std::fs::remove_dir_all(&dir);
}

fn gemini_recipe(channel: &str, voice: &str) -> ChannelVoicePresetInput {
    ChannelVoicePresetInput {
        account_id: "acc_test".to_owned(),
        channel_id: channel.to_owned(),
        role: Some("primary".to_owned()),
        provider: "gemini".to_owned(),
        voice_id: voice.to_owned(),
        ..Default::default()
    }
}

fn primary_voices(store: &VoiceStudioStore, channel: &str) -> Vec<(u32, String)> {
    store
        .list_channel_presets("acc_test", channel)
        .unwrap()
        .into_iter()
        .filter(|p| p.role == "primary")
        .map(|p| (p.rank, p.voice_id))
        .collect()
}

#[test]
fn channel_voices_are_isolated_per_niche_and_capped_at_five() {
    let store = VoiceStudioStore::open_in_memory().unwrap();
    for voice in ["Kore", "Leda", "Puck", "Charon", "Fenrir"] {
        store.save_channel_preset(&gemini_recipe("ch_a", voice)).unwrap();
    }
    store.save_channel_preset(&gemini_recipe("ch_b", "Zephyr")).unwrap();
    assert_eq!(primary_voices(&store, "ch_b"), vec![(1, "Zephyr".to_owned())]);

    let full = store
        .save_channel_preset(&gemini_recipe("ch_a", "Aoede"))
        .unwrap_err();
    assert_eq!(full.code, "channel_voice_limit_reached");
    assert_eq!(primary_voices(&store, "ch_a").len(), 5);

    let third = store.list_channel_presets("acc_test", "ch_a").unwrap()[2].clone();
    let mut replacement = gemini_recipe("ch_a", "Aoede");
    replacement.replace_preset_id = Some(third.preset_id.clone());
    assert_eq!(store.save_channel_preset(&replacement).unwrap().rank, 3);
    let voices: Vec<String> = primary_voices(&store, "ch_a").into_iter().map(|v| v.1).collect();
    assert_eq!(voices, ["Kore", "Leda", "Aoede", "Charon", "Fenrir"]);

    // Une entrée d'une autre niche ne peut pas servir de cible de remplacement.
    let mut cross = gemini_recipe("ch_b", "Orus");
    cross.replace_preset_id = Some(store.list_channel_presets("acc_test", "ch_a").unwrap()[0].preset_id.clone());
    assert_eq!(
        store.save_channel_preset(&cross).unwrap_err().code,
        "channel_voice_preset_not_found"
    );
    assert_eq!(primary_voices(&store, "ch_a").len(), 5);
}

#[test]
fn channel_voices_dedupe_and_reindex_after_promotion_and_delete() {
    let store = VoiceStudioStore::open_in_memory().unwrap();
    let kore = store.save_channel_preset(&gemini_recipe("ch_a", "Kore")).unwrap();
    store.save_channel_preset(&gemini_recipe("ch_a", "Leda")).unwrap();
    let puck = store.save_channel_preset(&gemini_recipe("ch_a", "Puck")).unwrap();
    let again = store.save_channel_preset(&gemini_recipe("ch_a", "Kore")).unwrap();
    assert_eq!(again.preset_id, kore.preset_id);
    assert_eq!(primary_voices(&store, "ch_a").len(), 3);

    store.set_preset_rank("acc_test", &puck.preset_id, 1).unwrap();
    let ranked = |voices: [&str; 3]| {
        voices
            .iter()
            .enumerate()
            .map(|(i, v)| (i as u32 + 1, (*v).to_owned()))
            .collect::<Vec<_>>()
    };
    assert_eq!(primary_voices(&store, "ch_a"), ranked(["Puck", "Kore", "Leda"]));

    store.delete_channel_preset("acc_test", &puck.preset_id).unwrap();
    assert_eq!(
        primary_voices(&store, "ch_a"),
        vec![(1, "Kore".to_owned()), (2, "Leda".to_owned())]
    );

    // La recette d'une prise est recopiée telle quelle et promue en #1.
    let mut session = sample_session("vs_duo", "completed", 0);
    session.provider = "gemini".to_owned();
    session.model = GEMINI_MODEL_FLASH.to_owned();
    session.voice_id = "Kore".to_owned();
    session.options_json = r#"{"mode":"duo","secondaryVoiceId":"Fenrir","pacingMs":4000,"trimSilencesMs":0,"normalizeLufs":true,"masteringProfile":"podcast_close"}"#.to_owned();
    store.upsert_session(&session).unwrap();
    let promoted = store
        .save_channel_preset_from_session("acc_test", "ch_a", "vs_duo", true, None, None, None)
        .unwrap();
    assert_eq!(promoted.rank, 1);
    assert_eq!(promoted.secondary_voice_id.as_deref(), Some("Fenrir"));
    assert_eq!(promoted.mastering_profile, "podcast_close");
    assert_eq!(promoted.source_session_id.as_deref(), Some("vs_duo"));
    assert_eq!(primary_voices(&store, "ch_a").len(), 3);
}

#[test]
fn edge_fallback_is_outside_the_cap_and_rejects_forbidden_voices() {
    let store = VoiceStudioStore::open_in_memory().unwrap();
    for voice in ["Kore", "Leda", "Puck", "Charon", "Fenrir"] {
        store.save_channel_preset(&gemini_recipe("ch_a", voice)).unwrap();
    }
    let edge = |voice: &str, second: &str| ChannelVoicePresetInput {
        account_id: "acc_test".to_owned(),
        channel_id: "ch_a".to_owned(),
        role: Some("fallback".to_owned()),
        provider: "edge_tts".to_owned(),
        mode: Some("duo".to_owned()),
        voice_id: voice.to_owned(),
        secondary_voice_id: Some(second.to_owned()),
        ..Default::default()
    };
    let vivienne = "fr-FR-VivienneMultilingualNeural";
    let remy = "fr-FR-RemyMultilingualNeural";
    store.save_channel_preset(&edge(vivienne, remy)).unwrap();
    store.save_channel_preset(&edge(remy, vivienne)).unwrap();
    let casting = store.list_channel_presets("acc_test", "ch_a").unwrap();
    assert_eq!(casting.len(), 6);
    let fallbacks: Vec<_> = casting.iter().filter(|p| p.role == "fallback").collect();
    assert_eq!(fallbacks.len(), 1);
    assert_eq!(fallbacks[0].voice_id, remy);

    for banned in [
        "fr-FR-HenriNeural",
        "fr-FR-EloiseNeural",
        "fr-CH-FabriceNeural",
        "fr-BE-GerardNeural",
    ] {
        for input in [edge(banned, remy), edge(vivienne, banned)] {
            assert_eq!(
                store.save_channel_preset(&input).unwrap_err().code,
                "forbidden_edge_voice"
            );
        }
    }
    let mut wrong_engine = gemini_recipe("ch_a", "Kore");
    wrong_engine.role = Some("fallback".to_owned());
    assert!(store.save_channel_preset(&wrong_engine).is_err());
}
