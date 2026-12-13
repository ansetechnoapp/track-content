//! Tests unitaires hors-ligne pour Voice Studio 0 € (>= 14 tests).

use super::edge_runner::{resolve_edge_profile, validate_edge_voice_id};
use super::gemini_client::{
    GeminiSynthesisPart, GeminiSynthesisRequest, build_generate_content_payload,
    check_billing_or_quota_error, decode_audio_inline_data, wrap_pcm_l16_24khz_mono_to_wav,
};
use super::keyring_store::{mask_api_key, validate_api_key};
use super::pipeline::session_work_dir;
use super::store::{
    VoiceProfileRecord, VoiceSessionRecord, VoiceStudioStore, now_ms, voice_studio_media_root,
};
use super::{
    GEMINI_MODEL_FLASH, GEMINI_MODEL_FLASH_LITE, GEMINI_STUDIO_VOICES, VoiceErrorKind, VoiceMode,
    VoiceProvider, clean_script_for_tts, detect_expressive_markers, split_into_quota_safe_chunks,
    validate_gemini_model,
};
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};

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
            },
            GeminiSynthesisPart {
                text: "Révélation tendue.".to_owned(),
                style: Some("Tense whisper".to_owned()),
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
