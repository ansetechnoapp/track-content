//! Tests 100 % hors-ligne : aucune requête réseau, aucun accès au Keyring réel.

use serde_json::json;

use super::chunker::*;
use super::keyring::*;
use super::providers::*;
use super::quota::*;
use super::*;

use CloudSttProviderKind::{CloudflareWhisperTurbo, GeminiTranscribe1, GroqWhisperTurbo};

/// 24 décembre 2026, 10:00 UTC.
const NOW: i64 = 1_798_106_400;
const DAY: i64 = 86_400;

fn segment(start_ms: i64, end_ms: i64, text: &str) -> CaptionSegment {
    CaptionSegment {
        start_us: start_ms * 1_000,
        end_us: end_ms * 1_000,
        text: text.to_owned(),
    }
}

fn texts(segments: &[CaptionSegment]) -> Vec<&str> {
    segments.iter().map(|seg| seg.text.as_str()).collect()
}

fn chunk_request<'a>(language: &'a str, diarize: bool, vocabulary: &'a [String]) -> ChunkRequest<'a> {
    ChunkRequest {
        audio: b"OggS",
        file_name: "speech.ogg",
        mime_type: "audio/ogg",
        duration_ms: 60_000,
        language,
        max_chars: 36,
        diarize,
        vocabulary,
    }
}

#[test]
fn cascade_order_standard_starts_with_gemini_then_groq_then_cf() {
    assert_eq!(utc_day(NOW), "2026-12-24");
    let standard = SttPrivacyMode::Standard;
    assert_eq!(
        resolve_cascade_order(SttEnginePreference::Auto, standard),
        [GeminiTranscribe1, GroqWhisperTurbo, CloudflareWhisperTurbo]
    );
    assert_eq!(
        resolve_cascade_order(SttEnginePreference::Groq, standard),
        [GroqWhisperTurbo]
    );
    assert!(resolve_cascade_order(SttEnginePreference::Local, standard).is_empty());
}

#[test]
fn cascade_order_private_zdr_excludes_gemini() {
    assert_eq!(
        resolve_cascade_order(SttEnginePreference::Auto, SttPrivacyMode::PrivateZdr),
        [GroqWhisperTurbo, CloudflareWhisperTurbo]
    );
}

#[test]
fn explicit_gemini_rejects_private_zdr() {
    let error = validate_engine_privacy(SttEnginePreference::Gemini, SttPrivacyMode::PrivateZdr)
        .expect_err("combinaison interdite");
    assert!(error.contains("incompatible avec Gemini Free Tier"));
    assert!(resolve_cascade_order(SttEnginePreference::Gemini, SttPrivacyMode::PrivateZdr).is_empty());
    assert!(validate_engine_privacy(SttEnginePreference::Auto, SttPrivacyMode::PrivateZdr).is_ok());
    assert!(SttEnginePreference::parse(Some("whisper-pro")).is_err());
    assert!(SttPrivacyMode::parse(Some("zdr?")).is_err());
}

#[test]
fn billing_guard_blocks_paid_models_with_standard_prefix() {
    for provider in CloudSttProviderKind::ALL {
        assert!(assert_free_stt_model(provider, provider.free_model()).is_ok());
        for paid in ["kimi-k2.6", "deepseek-v4", "chirp_3"] {
            let error = assert_free_stt_model(provider, paid).expect_err("modèle payant");
            assert!(error.starts_with("BILLING_REQUIRED_BLOCKED: "), "{error}");
        }
    }
    assert!(assert_free_stt_model(GroqWhisperTurbo, FREE_GEMINI_STT_MODEL).is_err());

    let billing = classify_http_error(GeminiTranscribe1, 403, "Enable billing first", &[]);
    assert_eq!(billing.kind, CloudSttErrorKind::BillingRequired);
    assert!(billing.message.starts_with("BILLING_REQUIRED_BLOCKED"));
    // Un quota gratuit épuisé cite aussi l'offre payante : ce n'est pas un blocage de facturation.
    let quota = classify_http_error(GroqWhisperTurbo, 429, "Upgrade at /settings/billing", &[]);
    assert_eq!(quota.kind, CloudSttErrorKind::Unavailable);
}

#[test]
fn cascade_falls_back_in_auto_but_never_when_the_engine_is_forced() {
    let order = CloudSttProviderKind::ALL;
    let mut tried = Vec::new();
    let transcript = run_cascade(SttEnginePreference::Auto, &order, |provider| {
        tried.push(provider);
        if provider == CloudflareWhisperTurbo {
            Ok(vec![segment(0, 900, "ok")])
        } else {
            Err(CloudSttError::new(CloudSttErrorKind::Unavailable, "quota"))
        }
    })
    .expect("repli");
    assert_eq!(tried, order);
    assert_eq!(transcript.provider, CloudflareWhisperTurbo);
    assert_eq!(
        transcript.fallback_trace,
        ["gemini : quota", "groq : quota", "cloudflare : réussi"]
    );

    let forced = run_cascade(SttEnginePreference::Groq, &[GroqWhisperTurbo], |_| {
        Err(CloudSttError::new(CloudSttErrorKind::Unavailable, "quota"))
    })
    .expect_err("pas de bascule");
    assert!(forced.message.contains("ce moteur est imposé"));

    let blocked = run_cascade(SttEnginePreference::Gemini, &[GeminiTranscribe1], |_| {
        Err(classify_http_error(GeminiTranscribe1, 402, "", &[]))
    })
    .expect_err("facturation");
    assert!(blocked.message.starts_with("BILLING_REQUIRED_BLOCKED"));
}

#[test]
fn quota_store_persists_resets_on_new_utc_day_and_honors_cooldown() {
    let dir = TempDirCleanup::create("tc_stt_quota_test").expect("dossier");
    let path = dir.path().join("editing-studio").join("cloud-stt-quotas.json");
    let ok = RateLimitInfo::from_header_values(200, None, None);

    let mut store = CloudSttQuotaStore::load_from(&path);
    for _ in 0..295 {
        store.record_response(GeminiTranscribe1, 1.0, &ok, NOW).expect("écriture");
    }
    let reloaded = CloudSttQuotaStore::load_from(&path);
    assert!(reloaded.check_available(GeminiTranscribe1, 1, 1.0, NOW).is_err());
    assert!(reloaded.remaining_hint(GeminiTranscribe1, NOW).starts_with("5/300"));
    assert!(reloaded.check_available(GeminiTranscribe1, 1, 1.0, NOW + DAY).is_ok());
    assert!(reloaded.remaining_hint(GeminiTranscribe1, NOW + DAY).starts_with("300/300"));

    // Cloudflare : 9 500 Neurons correspondent à environ 203,7 minutes.
    store.record_response(CloudflareWhisperTurbo, 200.0 * 60.0, &ok, NOW).expect("écriture");
    assert!(store.check_available(CloudflareWhisperTurbo, 1, 180.0, NOW).is_ok());
    assert!(store.check_available(CloudflareWhisperTurbo, 1, 300.0, NOW).is_err());

    let limited = RateLimitInfo::from_header_values(429, None, Some("120"));
    store.record_response(CloudflareWhisperTurbo, 0.0, &limited, NOW).expect("écriture");
    let reloaded = CloudSttQuotaStore::load_from(&path);
    assert!(reloaded.in_cooldown(CloudflareWhisperTurbo, NOW + 119));
    assert!(!reloaded.in_cooldown(CloudflareWhisperTurbo, NOW + 120));

    std::fs::write(&path, "{ illisible").expect("corruption");
    assert!(CloudSttQuotaStore::load_from(&path).check_available(GeminiTranscribe1, 1, 1.0, NOW).is_ok());
}

#[test]
fn groq_rate_limit_headers_trigger_proactive_cooldown() {
    let dir = TempDirCleanup::create("tc_stt_groq_test").expect("dossier");
    let mut store = CloudSttQuotaStore::load_from(dir.path().join("quotas.json"));

    let healthy = RateLimitInfo::from_header_values(200, Some("42"), None);
    store.record_response(GroqWhisperTurbo, 600.0, &healthy, NOW).expect("écriture");
    assert!(store.remaining_hint(GroqWhisperTurbo, NOW).starts_with("42/100"));
    // 10 min déjà prises : 20 min passent encore, pas 21 ; une heure plus tard, si.
    assert!(store.check_available(GroqWhisperTurbo, 2, 1_200.0, NOW).is_ok());
    assert!(store.check_available(GroqWhisperTurbo, 2, 1_260.0, NOW).is_err());
    assert!(store.check_available(GroqWhisperTurbo, 2, 1_260.0, NOW + 3_600).is_ok());

    let last = RateLimitInfo::from_header_values(200, Some("0"), None);
    store.record_response(GroqWhisperTurbo, 10.0, &last, NOW).expect("écriture");
    assert!(store.in_cooldown(GroqWhisperTurbo, NOW + 1));

    let retry = RateLimitInfo::from_header_values(429, Some("0"), Some("1799.2"));
    assert_eq!(retry.retry_after_sec, Some(1_800));
    store.record_response(GroqWhisperTurbo, 0.0, &retry, NOW).expect("écriture");
    assert!(store.check_available(GroqWhisperTurbo, 1, 10.0, NOW + 1_799).is_err());
    assert!(store.check_available(GroqWhisperTurbo, 1, 10.0, NOW + 1_800).is_ok());
    assert_eq!(billed_seconds(GroqWhisperTurbo, 2.0), 10.0);
}

#[test]
fn chunk_planner_single_chunk_under_12_min() {
    for total in [1, 60_000, LONG_CHUNK_MS] {
        let chunks = plan_audio_chunks(total, &[30_000], LONG_CHUNK_MS, FALLBACK_OVERLAP_MS);
        assert_eq!(chunks, [AudioChunkPlan { start_ms: 0, end_ms: total }]);
    }
}

#[test]
fn chunk_planner_splits_at_silence_and_falls_back_to_2s_overlap() {
    // 100 s est trop tôt ; 700 s est le dernier silence admissible ; rien dans la tranche suivante.
    let silences = [100_000, 500_000, 700_000, 730_000];
    let chunks = plan_audio_chunks(1_800_000, &silences, LONG_CHUNK_MS, FALLBACK_OVERLAP_MS);
    let ranges: Vec<_> = chunks.iter().map(|c| (c.start_ms, c.end_ms)).collect();
    assert_eq!(
        ranges,
        [(0, 700_000), (700_000, 1_420_000), (1_418_000, 1_800_000)]
    );
    assert!(chunks.iter().all(|chunk| chunk.duration_ms() <= LONG_CHUNK_MS));

    let short = plan_audio_chunks(700_000, &[], CLOUDFLARE_CHUNK_MS, FALLBACK_OVERLAP_MS);
    assert_eq!(short.len(), 3);
    assert_eq!(short[1].start_ms, 298_000);

    let log = "[silencedetect @ 1] silence_start: 10.5\n[silencedetect @ 1] silence_end: 11.5 | silence_duration: 1.0\n[silencedetect @ 1] silence_start: 20";
    assert_eq!(parse_silence_midpoints_ms(log), [11_000]);

    let args = split_args(Path::new("in.ogg"), chunks[2], Path::new("out.ogg"));
    let position = |flag: &str| args.iter().position(|arg| arg == flag).expect("option");
    assert!(position("-i") < position("-ss"), "recherche après l'entrée");
    assert_eq!(args[position("-ss") + 1], "1418.000");
    assert_eq!(args[position("-t") + 1], "382.000");
}

#[test]
fn chunk_merger_applies_offsets_and_deduplicates_boundary() {
    let merged = merge_chunk_segments(&[
        (0, vec![segment(0, 2_000, "Bonjour à tous."), segment(8_000, 10_000, "et nous allons voir")]),
        (
            8_000_000,
            vec![
                segment(0, 1_500, "et nous allons"),
                segment(1_000, 4_000, "Allons voir la suite"),
                segment(4_000, 5_000, "allons voir ailleurs"),
            ],
        ),
    ]);
    assert_eq!(
        texts(&merged),
        ["Bonjour à tous.", "et nous allons voir", "la suite", "allons voir ailleurs"]
    );
    assert_eq!((merged[2].start_us, merged[2].end_us), (10_000_000, 12_000_000));
    assert_eq!(merged[3].start_us, 12_000_000);

    // Coupe sur un silence : aucun recouvrement, rien n'est retiré.
    let clean = merge_chunk_segments(&[
        (0, vec![segment(0, 1_000, "voir")]),
        (5_000_000, vec![segment(0, 1_000, "voir")]),
    ]);
    assert_eq!(clean.len(), 2);
    assert_eq!(clean[1].start_us, 5_000_000);
}

#[test]
fn groq_multipart_builder_produces_valid_rfc7578_payload() {
    let audio = [0u8, 159, 146, 150, b'\r', b'\n'];
    let body = build_groq_multipart_body(
        "BOUND",
        "speech.ogg",
        "audio/ogg",
        &audio,
        FREE_GROQ_STT_MODEL,
        "fr-FR",
        Some("n8n, Zapier"),
    );
    let text = String::from_utf8_lossy(&body);
    for (name, value) in [
        ("model", FREE_GROQ_STT_MODEL),
        ("response_format", "verbose_json"),
        ("timestamp_granularities[]", "word"),
        ("timestamp_granularities[]", "segment"),
        ("temperature", "0"),
        ("language", "fr"),
        ("prompt", "n8n, Zapier"),
    ] {
        let part =
            format!("--BOUND\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n");
        assert!(text.contains(&part), "champ {name} absent");
    }
    let mut file_part = b"name=\"file\"; filename=\"speech.ogg\"\r\nContent-Type: audio/ogg\r\n\r\n".to_vec();
    file_part.extend_from_slice(&audio);
    file_part.extend_from_slice(b"\r\n--BOUND--\r\n");
    assert!(body.ends_with(&file_part), "octets audio altérés");

    let auto = build_groq_multipart_body("B", "a", "b", &[], "m", "auto", None);
    let auto = String::from_utf8_lossy(&auto);
    assert!(!auto.contains("\"language\"") && !auto.contains("\"prompt\""));
}

#[test]
fn gemini_parser_extracts_word_info_and_enforces_verbatim_word_config() {
    let vocabulary = ["Zapier".to_owned()];
    let payload = build_gemini_payload(&chunk_request("fr", true, &vocabulary));
    assert_eq!(payload["model"], FREE_GEMINI_STT_MODEL);
    assert_eq!(payload["input"][0]["data"], "T2dnUw==");
    let config = &payload["generation_config"]["transcription_config"];
    assert_eq!(config["mode"]["type"], "verbatim");
    assert_eq!(config["mode"]["timestamp_granularities"], json!(["word"]));
    assert_eq!(config["mode"]["diarization_mode"], "speaker");
    assert_eq!(config["language_codes"], json!(["fr-FR"]));
    assert_eq!(config["custom_vocabulary"], json!(["Zapier"]));

    let mut long = chunk_request("auto", true, &[]);
    long.duration_ms = LONG_CHUNK_MS + 1;
    let payload = build_gemini_payload(&long);
    let config = &payload["generation_config"]["transcription_config"];
    assert_eq!(config["mode"]["timestamp_granularities"], json!(["word"]));
    assert!(config["mode"].get("diarization_mode").is_none());
    assert!(config.get("language_codes").is_none());

    let word = |text: &str, start: &str, end: &str, speaker: &str| {
        json!({ "type": "word_info", "text": text, "start_offset": start, "end_offset": end, "speaker": speaker })
    };
    let response = json!({
        "status": "completed",
        "steps": [{ "type": "model_output", "content": [{
            "type": "text", "text": "Bonjour à tous Merci",
            "annotations": [
                word("Bonjour", "0.100s", "0.400s", "spk:0"),
                word("à", "0.400s", "0.500s", "spk:0"),
                word("tous", "0.500s", "0.900s", "spk:0"),
                word("Merci", "1.000s", "1.300s", "spk:1"),
            ]
        }]}]
    });
    let segments = parse_gemini_transcribe_response(&response, 36).expect("lecture");
    assert_eq!(texts(&segments), ["Bonjour à tous", "Merci"]);
    assert_eq!((segments[0].start_us, segments[0].end_us), (100_000, 900_000));

    let alternative = json!({ "segments": [{ "start": 1.0, "end": 2.5, "text": "Repli" }] });
    let segments = parse_gemini_transcribe_response(&alternative, 36).expect("repli");
    assert_eq!(segments[0].end_us, 2_500_000);

    let untimed = json!({ "steps": [{ "content": [{ "type": "text", "text": "Sans temps" }] }] });
    assert!(parse_gemini_transcribe_response(&untimed, 36).is_err());
    let silent = json!({ "status": "completed", "steps": [{ "content": [{ "type": "text", "text": "" }] }] });
    assert!(parse_gemini_transcribe_response(&silent, 36).expect("silence").is_empty());
    assert!(parse_gemini_transcribe_response(&json!({ "status": "failed" }), 36).is_err());
    assert!(parse_gemini_transcribe_response(&json!({}), 36).is_err());
}

#[test]
fn groq_and_cloudflare_parsers_split_segments_cleanly() {
    let groq = json!({
        "text": " Bonjour à tous. On teste Zapier aujourd'hui !",
        "words": [
            { "word": "Bonjour", "start": 0.0, "end": 0.4 },
            { "word": "à", "start": 0.4, "end": 0.5 },
            { "word": "tous", "start": 0.5, "end": 0.9 },
            { "word": "On", "start": 2.5, "end": 2.6 },
            { "word": "teste", "start": 2.6, "end": 2.9 },
            { "word": "Zapier", "start": 2.9, "end": 3.3 },
            { "word": "aujourd'hui", "start": 3.3, "end": 3.8 }
        ],
        "segments": [
            { "start": 0.0, "end": 0.9, "text": " Bonjour à tous." },
            { "start": 2.5, "end": 3.8, "text": " On teste Zapier aujourd'hui !" }
        ]
    });
    let segments = parse_groq_verbose_json(&groq, 36).expect("groq");
    assert_eq!(texts(&segments), ["Bonjour à tous.", "On teste Zapier aujourd'hui !"]);
    assert_eq!((segments[1].start_us, segments[1].end_us), (2_500_000, 3_800_000));

    let segments_only = json!({ "text": "Oui", "segments": [{ "start": 0, "end": 1, "text": "Oui" }] });
    assert_eq!(texts(&parse_groq_verbose_json(&segments_only, 36).expect("segments")), ["Oui"]);
    assert!(parse_groq_verbose_json(&json!({ "text": "Oui" }), 36).is_err());

    let long = "Voici une phrase beaucoup trop longue pour tenir sur une seule ligne de sous titre";
    let cloudflare = json!({ "success": true, "result": {
        "text": long, "segments": [{ "start": 1.0, "end": 6.0, "text": long }]
    }});
    let segments = parse_cloudflare_whisper_json(&cloudflare, 20).expect("cloudflare");
    assert!(segments.len() >= 2);
    assert!(segments.iter().all(|seg| seg.text.chars().count() <= 40));
    assert_eq!(segments[0].start_us, 1_000_000);
    assert_eq!(texts(&segments).join(" "), long);

    let vtt = json!({ "result": { "text": "Salut", "vtt": "WEBVTT\n\n00:01.000 --> 00:02.500\nSalut\n" } });
    let segments = parse_cloudflare_whisper_json(&vtt, 36).expect("vtt");
    assert_eq!((segments[0].start_us, segments[0].end_us), (1_000_000, 2_500_000));
    assert!(parse_cloudflare_whisper_json(&json!({ "success": false }), 36).is_err());
    assert!(parse_cloudflare_whisper_json(&json!({ "result": { "text": "Sans temps" } }), 36).is_err());
}

#[test]
fn codec_selection_prefers_opus_then_aac_then_mp3() {
    let list = " A....D aac    AAC\n A....D libmp3lame MP3\n A....D libopus libopus Opus";
    assert_eq!(select_speech_codec(list), Some(SpeechCodec::Opus));
    assert_eq!(select_speech_codec(" A....D libmp3lame MP3\n A....D aac AAC"), Some(SpeechCodec::Aac));
    assert_eq!(select_speech_codec(" A....D pcm_s16le PCM"), None);
    assert_eq!(
        SpeechCodec::Opus.encode_args("in.mp4", "out.ogg"),
        [
            "-y", "-i", "in.mp4", "-vn", "-ar", "16000", "-ac", "1", "-c:a", "libopus", "-b:a",
            "32k", "-application", "voip", "out.ogg"
        ]
    );
}

#[test]
fn credentials_are_validated_and_never_exposed() {
    let secret = "gsk_0123456789abcdefghijWXYZ";
    assert!(validate_groq_api_key(secret).is_ok());
    assert!(validate_groq_api_key("trop court").is_err());
    assert!(validate_groq_api_key("gsk_0123456789 abcdefghij").is_err());
    assert!(validate_cf_api_token("clé-accentuée-0123456789").is_err());
    assert!(validate_cf_account_id("0123456789abcdef0123456789abcdef").is_ok());
    assert!(validate_cf_account_id("0123456789abcdef/../../ai").is_err());

    let credentials = CloudSttCredentials::Groq { api_key: secret.to_owned() };
    let probe = build_provider_probe(GroqWhisperTurbo, Some((&credentials, "keyring")), None, NOW);
    let public = serde_json::to_string(&probe).expect("sérialisation");
    assert_eq!(probe.masked_hint.as_deref(), Some("gsk_…WXYZ"));
    assert!(!public.contains(secret) && public.contains("\"zdrCompatible\":true"));
    assert!(!build_provider_probe(GeminiTranscribe1, None, None, NOW).zdr_compatible);

    let leaked = classify_http_error(GroqWhisperTurbo, 500, &format!("bad {secret}"), &[secret]);
    assert!(!leaked.message.contains(secret));

    let mut probes = vec![probe];
    assert_eq!(recommend_engine(&probes, true), "groq");
    probes[0].in_cooldown = true;
    assert_eq!(recommend_engine(&probes, true), "local");
    assert_eq!(recommend_engine(&probes, false), "none");
}

#[test]
fn vocabulary_keeps_brands_and_skips_ordinary_words() {
    let terms = extract_vocabulary_terms(&[
        "Comparer Zapier et n8n pour les équipes SaaS. Nous testons ASML, zapier et Make.",
    ]);
    assert_eq!(terms, ["Zapier", "n8n", "SaaS", "ASML", "Make"]);
    let many: String = (0..150).map(|index| format!("Marque{index} ")).collect();
    assert_eq!(extract_vocabulary_terms(&[&many]).len(), 100);
}
