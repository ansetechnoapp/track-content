//! Sous-commandes CLI `editing-studio audio voice *` (27 routes 1:1 avec `studio.audio.voice.*`).

use crate::agent_cli::print_json;
use crate::editing_studio::voice_studio::{
    VoicePlanRequest, VoiceProvider,
    estimate_generation_plan,
    pipeline::{self, VoiceGenerateRequest},
    queue::{self, VoiceBatchGenerateRequest},
    split_into_quota_safe_chunks,
};
use crate::ui_bridge::{
    cli_notify::{notify_composition_changed, notify_event},
    studio_voice,
};
use serde_json::{Value, json};

const BATCH_GENERATE_SCHEMA: &str =
    include_str!("../../../schemas/voice-studio-batch-generate-request.v1.schema.json");
const BATCH_INSERT_SCHEMA: &str =
    include_str!("../../../schemas/voice-studio-batch-insert-request.v1.schema.json");
const RETENTION_SCHEMA: &str =
    include_str!("../../../schemas/voice-studio-retention-policy.v1.schema.json");

fn read_json_file(path: &str) -> Result<Value, String> {
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("Impossible de lire {path} : {e}"))?;
    serde_json::from_str(&raw).map_err(|e| format!("JSON invalide dans {path} : {e}"))
}

fn matches_json_type(value: &Value, expected: &str) -> bool {
    match expected {
        "object" => value.is_object(),
        "array" => value.is_array(),
        "string" => value.is_string(),
        "boolean" => value.is_boolean(),
        "integer" => value.is_i64() || value.is_u64(),
        "number" => value.is_number(),
        "null" => value.is_null(),
        _ => false,
    }
}

fn validate_schema_node(schema: &Value, value: &Value, path: &str) -> Result<(), String> {
    if let Some(expected_type) = schema.get("type").and_then(Value::as_str)
        && !matches_json_type(value, expected_type)
    {
        return Err(format!("{path}: type '{expected_type}' attendu"));
    }

    if let Some(allowed) = schema.get("enum").and_then(Value::as_array)
        && !allowed.iter().any(|candidate| candidate == value)
    {
        return Err(format!("{path}: valeur non autorisée par l'énumération"));
    }

    if let Some(s) = value.as_str() {
        let len = s.chars().count();
        if schema
            .get("minLength")
            .and_then(Value::as_u64)
            .is_some_and(|min| len < min as usize)
        {
            return Err(format!("{path}: texte trop court"));
        }
        if schema
            .get("maxLength")
            .and_then(Value::as_u64)
            .is_some_and(|max| len > max as usize)
        {
            return Err(format!("{path}: texte trop long"));
        }
    }

    if let Some(items) = value.as_array() {
        if let Some(min) = schema.get("minItems").and_then(Value::as_u64)
            && items.len() < min as usize
        {
            return Err(format!("{path}: moins de {min} élément(s) requis"));
        }
        if let Some(max) = schema.get("maxItems").and_then(Value::as_u64)
            && items.len() > max as usize
        {
            return Err(format!("{path}: plus de {max} élément(s) autorisé(s)"));
        }
        if let Some(item_schema) = schema.get("items") {
            for (index, item) in items.iter().enumerate() {
                validate_schema_node(item_schema, item, &format!("{path}[{index}]"))?;
            }
        }
    }

    if let Some(n) = value.as_f64() {
        if schema
            .get("minimum")
            .and_then(Value::as_f64)
            .is_some_and(|min| n < min)
        {
            return Err(format!("{path}: valeur inférieure au minimum autorisé"));
        }
        if schema
            .get("maximum")
            .and_then(Value::as_f64)
            .is_some_and(|max| n > max)
        {
            return Err(format!("{path}: valeur supérieure au maximum autorisé"));
        }
    }

    if let Some(obj) = value.as_object() {
        if let Some(required) = schema.get("required").and_then(Value::as_array) {
            for field in required.iter().filter_map(Value::as_str) {
                if !obj.contains_key(field) {
                    return Err(format!("{path}.{field}: champ requis manquant"));
                }
            }
        }
        if let Some(props) = schema.get("properties").and_then(Value::as_object) {
            if schema.get("additionalProperties") == Some(&Value::Bool(false))
                && let Some(unknown) = obj.keys().find(|k| !props.contains_key(*k))
            {
                return Err(format!("{path}.{unknown}: propriété inconnue interdite"));
            }
            for (key, prop_schema) in props {
                if let Some(child) = obj.get(key) {
                    validate_schema_node(prop_schema, child, &format!("{path}.{key}"))?;
                }
            }
        }
    }

    Ok(())
}

fn validate_against_schema(schema_str: &str, payload: &Value) -> Result<(), String> {
    let schema: Value = serde_json::from_str(schema_str)
        .map_err(|e| format!("Schéma interne invalide : {e}"))?;
    validate_schema_node(&schema, payload, "$")
        .map_err(|err| format!("Validation schéma v1 échouée : {err}"))
}

pub fn handle_voice_cli(args: &[String]) -> Result<(), String> {
    match args {
        [sub] if sub == "status" => {
            let res = studio_voice::handle_status().map_err(|(c, m)| format!("[{c}] {m}"))?;
            print_json(&res)
        }
        [sub, flag, val] if sub == "api-key-save" && flag == "--key" => {
            let res = studio_voice::handle_api_key_save(&json!({ "apiKey": val }))
                .map_err(|(c, m)| format!("[{c}] {m}"))?;
            print_json(&res)
        }
        [sub, flag] if sub == "api-key-save" && flag == "--from-env" => {
            let key = std::env::var("GEMINI_API_KEY")
                .map_err(|_| "Variable d'environnement GEMINI_API_KEY absente.".to_owned())?;
            let res = studio_voice::handle_api_key_save(&json!({ "apiKey": key }))
                .map_err(|(c, m)| format!("[{c}] {m}"))?;
            print_json(&res)
        }
        [sub] if sub == "api-key-delete" => {
            let res = studio_voice::handle_api_key_delete().map_err(|(c, m)| format!("[{c}] {m}"))?;
            print_json(&res)
        }
        [sub, rest @ ..] if sub == "catalog" => {
            let mut provider = "all";
            let mut refresh = false;
            let mut i = 0;
            while i < rest.len() {
                match rest[i].as_str() {
                    "--provider" if i + 1 < rest.len() => {
                        provider = rest[i + 1].as_str();
                        i += 2;
                    }
                    "--refresh" => {
                        refresh = true;
                        i += 1;
                    }
                    other => return Err(format!("Option inconnue pour catalog : {other}")),
                }
            }
            let res = studio_voice::handle_catalog(&json!({
                "provider": provider,
                "refresh": refresh,
            }))
            .map_err(|(c, m)| format!("[{c}] {m}"))?;
            print_json(&res)
        }
        [sub, req_path] if sub == "design" => {
            let payload = read_json_file(req_path)?;
            validate_against_schema(
                include_str!("../../../schemas/voice-studio-design-request.v1.schema.json"),
                &payload,
            )?;
            let res = studio_voice::handle_design(&payload).map_err(|(c, m)| format!("[{c}] {m}"))?;
            print_json(&res)
        }
        [sub, profile_id] if sub == "set-default" => {
            let res = studio_voice::handle_profile_set_default(&json!({ "profileId": profile_id }))
                .map_err(|(c, m)| format!("[{c}] {m}"))?;
            print_json(&res)
        }
        [sub, profile_id] if sub == "profile-delete" => {
            let res = studio_voice::handle_profile_delete(&json!({ "profileId": profile_id }))
                .map_err(|(c, m)| format!("[{c}] {m}"))?;
            print_json(&res)
        }
        [sub, req_path, rest @ ..] if sub == "generate" => {
            let dry_run = rest.iter().any(|a| a == "--dry-run");
            let payload = read_json_file(req_path)?;
            validate_against_schema(
                include_str!("../../../schemas/voice-studio-generate-request.v1.schema.json"),
                &payload,
            )?;
            let req: VoiceGenerateRequest = serde_json::from_value(payload)
                .map_err(|e| format!("Requête génération invalide : {e}"))?;
            if req.provider == VoiceProvider::Gemini {
                let auth = req.user_authorization.as_deref().unwrap_or("");
                if auth != "demande-explicite" && auth != "permission-explicite" {
                    return Err(
                        "Garde-fou Free Tier : userAuthorization ('demande-explicite' ou 'permission-explicite') requis pour Gemini."
                            .to_owned(),
                    );
                }
            }
            if dry_run {
                let chunks = split_into_quota_safe_chunks(
                    &req.text,
                    req.chunk_target_chars.unwrap_or(1_800),
                );
                return print_json(&json!({
                    "dryRun": true,
                    "provider": req.provider.as_str(),
                    "chunkCount": chunks.len(),
                    "estimatedGeminiRequests": if req.provider == VoiceProvider::Gemini { chunks.len() } else { 0 },
                }));
            }
            let result = pipeline::run_generation(&req, |_, _, _| {})
                .map_err(|e| format!("[{}] {}", e.code, e.message))?;
            print_json(&json!({ "ok": true, "result": result }))
        }
        [sub, session_id] if sub == "resume" => {
            let result = pipeline::resume_session(session_id, |_, _, _| {})
                .map_err(|e| format!("[{}] {}", e.code, e.message))?;
            print_json(&json!({ "ok": true, "result": result }))
        }
        [sub, req_path] if sub == "insert-candidate" => {
            let payload = read_json_file(req_path)?;
            let project_id = payload
                .get("projectId")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let mut events = Vec::new();
            let res = studio_voice::handle_insert_candidate(&project_id, &payload, &mut events)
                .map_err(|(c, m)| format!("[{c}] {m}"))?;
            if !project_id.is_empty()
                && let Some(comp_id) = res.get("compositionId").and_then(Value::as_str)
            {
                notify_composition_changed(&project_id, comp_id, 0, false);
            }
            print_json(&res)
        }
        [sub, req_path] if sub == "plan" => {
            let payload = read_json_file(req_path)?;
            validate_against_schema(BATCH_GENERATE_SCHEMA, &payload)?;
            let res = studio_voice::handle_plan(&payload).map_err(|(c, m)| format!("[{c}] {m}"))?;
            print_json(&res)
        }
        [sub, req_path, rest @ ..] if sub == "generate-batch" => {
            let dry_run = rest.iter().any(|flag| flag == "--dry-run");
            let payload = read_json_file(req_path)?;
            validate_against_schema(BATCH_GENERATE_SCHEMA, &payload)?;
            let req: VoiceBatchGenerateRequest = serde_json::from_value(payload)
                .map_err(|e| format!("Requête lot invalide : {e}"))?;
            if req.provider == VoiceProvider::Gemini {
                let auth = req.user_authorization.as_deref().unwrap_or("");
                if auth != "demande-explicite" && auth != "permission-explicite" {
                    return Err(
                        "Garde-fou Free Tier : userAuthorization ('demande-explicite' ou 'permission-explicite') requis pour Gemini."
                            .to_owned(),
                    );
                }
            }
            if dry_run {
                let plan = estimate_generation_plan(&VoicePlanRequest {
                    provider: req.provider,
                    model: req.model.clone(),
                    mode: req.mode,
                    purpose: req.purpose,
                    text: req.text.clone(),
                    voice_ids: req.voice_ids.clone(),
                    style: req.style.clone(),
                    clean_markdown: req.clean_markdown,
                    chunk_target_chars: req.chunk_target_chars,
                    pacing_ms: req.pacing_ms,
                })
                .map_err(|e| format!("[{}] {}", e.code, e.message))?;
                return print_json(&json!({ "dryRun": true, "plan": plan }));
            }
            let prepared = queue::prepare_batch_generation(&req)
                .map_err(|e| format!("[{}] {}", e.code, e.message))?;
            queue::run_prepared_batch(&prepared.batch.batch_id, |_| {})
                .map_err(|e| format!("[{}] {}", e.code, e.message))?;
            print_json(&json!({
                "ok": true,
                "batchId": prepared.batch.batch_id,
                "queuedSessionIds": prepared.queued_session_ids,
                "plan": prepared.plan,
            }))
        }
        [sub, batch_id] if sub == "batch-resume" => {
            let prepared = queue::prepare_resume_batch(batch_id)
                .map_err(|e| format!("[{}] {}", e.code, e.message))?;
            queue::run_prepared_batch(&prepared.batch.batch_id, |_| {})
                .map_err(|e| format!("[{}] {}", e.code, e.message))?;
            print_json(&json!({
                "ok": true,
                "batchId": prepared.batch.batch_id,
                "queuedSessionIds": prepared.queued_session_ids,
            }))
        }
        [sub, target] if sub == "cancel" => {
            let mut events = Vec::new();
            let res = studio_voice::handle_cancel(&json!({ "targetId": target }), &mut events)
                .map_err(|(c, m)| format!("[{c}] {m}"))?;
            print_json(&res)
        }
        [sub, rest @ ..] if sub == "sessions" => {
            let mut payload = json!({ "limit": 100 });
            let mut index = 0;
            while index < rest.len() {
                match rest[index].as_str() {
                    "--project-id" if index + 1 < rest.len() => {
                        payload["projectId"] = json!(rest[index + 1]);
                        index += 2;
                    }
                    "--provider" if index + 1 < rest.len() => {
                        payload["provider"] = json!(rest[index + 1]);
                        index += 2;
                    }
                    "--batch-id" if index + 1 < rest.len() => {
                        payload["batchId"] = json!(rest[index + 1]);
                        index += 2;
                    }
                    "--search" if index + 1 < rest.len() => {
                        payload["search"] = json!(rest[index + 1]);
                        index += 2;
                    }
                    "--limit" if index + 1 < rest.len() => {
                        payload["limit"] = json!(rest[index + 1].parse::<u64>().unwrap_or(100));
                        index += 2;
                    }
                    "--review-status" if index + 1 < rest.len() => {
                        payload["reviewStatus"] = json!(rest[index + 1]);
                        index += 2;
                    }
                    "--pinned" => {
                        payload["pinned"] = json!(true);
                        index += 1;
                    }
                    "--uninserted" => {
                        payload["uninserted"] = json!(true);
                        index += 1;
                    }
                    other => return Err(format!("Option inconnue pour sessions : {other}")),
                }
            }
            let res = studio_voice::handle_sessions_list(&payload)
                .map_err(|(c, m)| format!("[{c}] {m}"))?;
            print_json(&res)
        }
        [sub, rest @ ..] if sub == "pin" => {
            let Some((session_id, flags)) = rest.split_first() else {
                return Err("Identifiant de prise requis pour pin.".to_owned());
            };
            let pinned = !flags.iter().any(|flag| flag == "--unpin");
            let mut events = Vec::new();
            let res =
                studio_voice::handle_sessions_pin(&json!({ "sessionId": session_id, "pinned": pinned }), &mut events)
                    .map_err(|(c, m)| format!("[{c}] {m}"))?;
            print_json(&res)
        }
        [sub, rest @ ..] if sub == "review" => {
            let payload = parse_review_args(rest)?;
            let mut events = Vec::new();
            let res = studio_voice::handle_sessions_review(&payload, &mut events)
                .map_err(|(c, m)| format!("[{c}] {m}"))?;
            for event in events {
                notify_event(&event.event, event.payload);
            }
            print_json(&res)
        }
        [sub, req_path] if sub == "delete" => {
            let payload = read_json_file(req_path)?;
            let mut events = Vec::new();
            let res = studio_voice::handle_sessions_delete(&payload, &mut events)
                .map_err(|(c, m)| format!("[{c}] {m}"))?;
            print_json(&res)
        }
        [sub, req_path] if sub == "insert-batch" => {
            let payload = read_json_file(req_path)?;
            validate_against_schema(BATCH_INSERT_SCHEMA, &payload)?;
            let project_id = payload
                .get("projectId")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let mut events = Vec::new();
            let res = studio_voice::handle_insert_candidates_batch(&project_id, &payload, &mut events)
                .map_err(|(c, m)| format!("[{c}] {m}"))?;
            if !project_id.is_empty()
                && let Some(comp_id) = res.get("compositionId").and_then(Value::as_str)
            {
                notify_composition_changed(&project_id, comp_id, 0, false);
            }
            print_json(&res)
        }
        [sub, provider, voice_id] if sub == "preview" => {
            let res = studio_voice::handle_preview_sample(
                &json!({ "provider": provider, "voiceId": voice_id }),
            )
            .map_err(|(c, m)| format!("[{c}] {m}"))?;
            print_json(&res)
        }
        [sub] if sub == "retention-get" => {
            let res = studio_voice::handle_retention_get().map_err(|(c, m)| format!("[{c}] {m}"))?;
            print_json(&res)
        }
        [sub, req_path] if sub == "retention-set" => {
            let payload = read_json_file(req_path)?;
            validate_against_schema(RETENTION_SCHEMA, &payload)?;
            let res = studio_voice::handle_retention_set(&payload)
                .map_err(|(c, m)| format!("[{c}] {m}"))?;
            print_json(&res)
        }
        [sub, rest @ ..] if sub == "retention-cleanup" => {
            let apply = rest.iter().any(|flag| flag == "--apply");
            let mut events = Vec::new();
            let res = studio_voice::handle_retention_cleanup(&json!({ "apply": apply }), &mut events)
                .map_err(|(c, m)| format!("[{c}] {m}"))?;
            print_json(&res)
        }
        [sub, action, rest @ ..] if sub == "niche-voices" => handle_niche_voices(action, rest),
        _ => Err(
            "Sous-commande voice inconnue. Attendu : niche-voices <list|save|rank|delete> | status | api-key-save | api-key-delete | catalog | design | set-default | profile-delete | generate | resume | insert-candidate | plan | generate-batch | batch-resume | cancel | sessions | pin | review | delete | insert-batch | preview | retention-get | retention-set | retention-cleanup"
                .to_owned(),
        ),
    }
}

fn handle_niche_voices(action: &str, rest: &[String]) -> Result<(), String> {
    let fail = |(code, message): (&'static str, String)| format!("[{code}] {message}");
    let mut events = Vec::new();
    let res = match (action, rest) {
        ("list", []) => studio_voice::handle_niche_voices_list(&json!({})),
        ("list", [flag, channel_id]) if flag == "--channel-id" => {
            studio_voice::handle_niche_voices_list(&json!({ "channelId": channel_id }))
        }
        ("save", [req_path]) => {
            studio_voice::handle_niche_voices_save(&read_json_file(req_path)?, &mut events)
        }
        ("rank", [preset_id, flag, rank]) if flag == "--rank" => {
            let rank: u32 = rank
                .parse()
                .map_err(|_| "--rank attend un entier de 1 à 5.".to_owned())?;
            studio_voice::handle_niche_voices_set_rank(
                &json!({ "presetId": preset_id, "rank": rank }),
                &mut events,
            )
        }
        ("delete", [preset_id]) => studio_voice::handle_niche_voices_delete(
            &json!({ "presetId": preset_id }),
            &mut events,
        ),
        _ => {
            return Err("Usage : niche-voices list [--channel-id ID] | save <request.json> | rank <preset-id> --rank <1..5> | delete <preset-id>".to_owned());
        }
    }
    .map_err(fail)?;
    // Prévient l'application ouverte : le processus CLI n'a pas de canal d'événements propre.
    for event in events {
        notify_event(&event.event, event.payload);
    }
    print_json(&res)
}

fn parse_review_args(args: &[String]) -> Result<Value, String> {
    let Some((session_id, flags)) = args.split_first() else {
        return Err("Identifiant de prise requis pour review.".to_owned());
    };
    let mut payload = json!({ "sessionId": session_id });
    let mut index = 0;
    while index < flags.len() {
        let key = match flags[index].as_str() {
            "--status" => "reviewStatus",
            "--note" => "reviewNote",
            other => return Err(format!("Option inconnue pour review : {other}")),
        };
        let value = flags
            .get(index + 1)
            .ok_or_else(|| format!("Valeur manquante après {}.", flags[index]))?;
        payload[key] = json!(value);
        index += 2;
    }
    if payload.get("reviewStatus").is_none() {
        return Err("--status <inbox|shortlist|approved|rejected> est requis.".to_owned());
    }
    Ok(payload)
}

#[cfg(test)]
mod tests {
    use super::{parse_review_args, validate_against_schema};
    use serde_json::json;

    const GENERATE_SCHEMA: &str =
        include_str!("../../../schemas/voice-studio-generate-request.v1.schema.json");
    const DESIGN_SCHEMA: &str =
        include_str!("../../../schemas/voice-studio-design-request.v1.schema.json");

    #[test]
    fn review_args_require_status_and_reject_unknown_flags() {
        let args = |values: &[&str]| values.iter().map(|v| (*v).to_owned()).collect::<Vec<_>>();
        let payload =
            parse_review_args(&args(&["vs_1", "--status", "approved", "--note", "ok"])).unwrap();
        assert_eq!(
            payload,
            json!({ "sessionId": "vs_1", "reviewStatus": "approved", "reviewNote": "ok" })
        );
        assert!(parse_review_args(&args(&["vs_1"])).is_err());
        assert!(parse_review_args(&args(&["vs_1", "--status"])).is_err());
        assert!(parse_review_args(&args(&["vs_1", "--state", "approved"])).is_err());
    }

    #[test]
    fn runtime_schema_validator_accepts_valid_and_rejects_invalid_voice_payloads() {
        let valid_gen = json!({
            "provider": "gemini",
            "model": "gemini-3.8-flash-tts",
            "mode": "solo",
            "purpose": "audition",
            "voiceId": "Kore",
            "text": "Bonjour.",
            "edgeRatePercent": 0,
            "userAuthorization": "demande-explicite"
        });
        assert!(validate_against_schema(GENERATE_SCHEMA, &valid_gen).is_ok());

        let unknown_field = json!({
            "provider": "gemini",
            "voiceId": "Kore",
            "text": "Bonjour.",
            "unexpected": true
        });
        assert!(validate_against_schema(GENERATE_SCHEMA, &unknown_field).is_err());

        let bad_rate = json!({
            "provider": "edge_tts",
            "voiceId": "fr-FR-RemyMultilingualNeural",
            "text": "Bonjour.",
            "edgeRatePercent": 99
        });
        assert!(validate_against_schema(GENERATE_SCHEMA, &bad_rate).is_err());

        let valid_design = json!({
            "mode": "prompted",
            "prompt": "Warm French narrator",
            "sampleText": "Bonjour."
        });
        assert!(validate_against_schema(DESIGN_SCHEMA, &valid_design).is_ok());

        let bad_design_mode = json!({
            "mode": "replicated",
            "prompt": "Warm French narrator",
            "sampleText": "Bonjour."
        });
        assert!(validate_against_schema(DESIGN_SCHEMA, &bad_design_mode).is_err());
    }
}
