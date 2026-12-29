//! Chat multi-abonnements intégré (Claude Code, Codex CLI, Antigravity `agy.exe`).
//!
//! Couche fine au-dessus des harnais CLI locaux authentifiés sur les abonnements existants
//! (0 € d'API payante au token), avec mémoire de fil SQLite WAL autonome (`local_chat.db`),
//! suivi précis des quotas & Context Window (`usage.rs`, `usage_probes.rs`), relais de secours sûr,
//! protection Win32 Job Object (`KILL_ON_JOB_CLOSE`) et coupe-circuit fail-closed en mode `Conseil`.

pub mod guard;
pub mod process_group;
pub mod providers;
pub mod runner;
pub mod store;
pub mod usage;
pub mod usage_probes;

use crate::events::EventHub;
use providers::{ALL_PROVIDER_IDS, LocalProviderProbe, probe_all_fast, refresh_provider_metadata_blocking};
use serde_json::{Value, json};
use std::sync::Arc;
use store::LocalChatStore;
use usage::FallbackPolicy;

/// Sonde rapide `< 2 ms` pour `connections.status` et l'ouverture du panneau Chat.
pub fn status_snapshot_fast() -> Value {
    let (cache, favorites) = match LocalChatStore::open() {
        Ok(store) => (
            store.load_provider_cache().unwrap_or_default(),
            store.list_favorites().unwrap_or_default(),
        ),
        Err(_) => (std::collections::HashMap::new(), Vec::new()),
    };
    let providers = probe_all_fast(&cache);
    let ready_count = providers.iter().filter(|p| p.ready).count();
    let unified_models = build_unified_model_list(&providers, &favorites);
    json!({
        "providers": providers,
        "readyCount": ready_count,
        "totalProviders": providers.len(),
        "favorites": favorites
            .into_iter()
            .map(|(provider_id, model_id)| json!({ "providerId": provider_id, "modelId": model_id }))
            .collect::<Vec<_>>(),
        "models": unified_models,
    })
}

/// Rafraîchit les métadonnées (versions + `binary_path`/`mtime` + `agy.exe models`) dans SQLite.
pub fn refresh_all_providers_blocking() -> Result<Value, String> {
    let mut store = LocalChatStore::open()?;
    for pid in ALL_PROVIDER_IDS {
        let (ver, bin_path, bin_mtime, models) = refresh_provider_metadata_blocking(pid);
        let _ = store.save_provider_cache(
            pid,
            ver.as_deref(),
            bin_path.as_deref(),
            bin_mtime,
            &models,
        );
    }
    Ok(status_snapshot_fast())
}

/// État rapide (`< 5 ms`, 0 réseau, 0 sous-processus) des quotas + Context Window + médias 0 €.
pub fn usage_status_fast(thread_id: Option<&str>) -> Result<Value, String> {
    let store = LocalChatStore::open()?;
    Ok(usage::compute_usage_status_fast(&store, thread_id))
}

/// Rafraîchissement à la demande des quotas (CLI sans hub WebSocket).
pub fn refresh_usage_blocking(thread_id: Option<&str>) -> Result<Value, String> {
    refresh_usage_with_hub(thread_id, None)
}

/// Rafraîchissement à la demande avec diffusion WebSocket `chat.usage.updated` pour la sonde async `agy`.
pub fn refresh_usage_with_hub(
    thread_id: Option<&str>,
    hub: Option<Arc<EventHub>>,
) -> Result<Value, String> {
    let mut store = LocalChatStore::open()?;
    usage::refresh_usage_with_hub(&mut store, thread_id, hub)
}

pub fn get_fallback_policy() -> Result<FallbackPolicy, String> {
    let store = LocalChatStore::open()?;
    store.get_fallback_policy()
}

pub fn set_fallback_policy(policy: &FallbackPolicy) -> Result<FallbackPolicy, String> {
    let mut store = LocalChatStore::open()?;
    store.save_fallback_policy(policy)
}

fn build_unified_model_list(
    providers: &[LocalProviderProbe],
    favorites: &[(String, String)],
) -> Vec<Value> {
    let mut out = Vec::new();
    for prov in providers {
        for m in &prov.models {
            let is_fav = favorites
                .iter()
                .any(|(fp, fm)| fp == &m.provider_id && fm == &m.model_id);
            out.push(json!({
                "providerId": m.provider_id,
                "providerLabel": m.provider_label,
                "providerReady": prov.ready,
                "providerStatus": prov.status_label,
                "modelId": m.model_id,
                "displayName": m.display_name,
                "description": m.description,
                "contextLabel": m.context_label,
                "supportsEffort": m.supports_effort,
                "defaultEffort": m.default_effort,
                "discovered": m.discovered,
                "favorite": is_fav,
            }));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::guard::{is_cli_readonly_allowed, is_rpc_readonly_allowed};
    use super::providers::{
        PROVIDER_ANTIGRAVITY, PROVIDER_CLAUDE, PROVIDER_CODEX, extract_semver_token,
        parse_agy_models_output,
    };
    use super::runner::{compose_turn_prompt, merge_stream_replace_text, parse_stream_json_line};
    use super::store::LocalChatStore;
    use super::usage::{
        FallbackPolicy, QuotaWindowSnapshot, classify_quota_error, collect_media_quotas_snapshot,
        compute_active_context, compute_pace_percent, extract_claude_usage_from_jsonl_line,
        parse_usage_from_stream_value,
    };
    use super::usage_probes::{
        parse_agy_usage_json, parse_claude_oauth_usage_body, parse_percent_window_0_100,
        retain_unexpired_window,
    };
    use crate::editing_studio::cloud_stt::quota::CloudSttQuotaStore;
    use serde_json::json;
    use uuid::Uuid;

    #[test]
    fn store_persists_threads_usage_quotas_policy_and_fork_summary_in_isolated_wal_db() {
        let dir = std::env::temp_dir().join(format!("tc_local_chat_{}", Uuid::new_v4().simple()));
        let db_path = dir.join("local_chat.db");
        let mut store = LocalChatStore::open_at(&db_path).expect("open local_chat.db");

        let thread = store
            .create_thread(
                "proj-20",
                Some("Retouche Hook"),
                PROVIDER_CLAUDE,
                "sonnet",
                "medium",
                "conseil",
            )
            .expect("create thread");
        assert_eq!(thread.project_id, "proj-20");

        let msg = store
            .insert_message(
                &thread.thread_id,
                "user",
                "Analyse [@clip:s003]",
                PROVIDER_CLAUDE,
                "sonnet",
                "medium",
                "conseil",
                &[json!({"kind": "clip", "id": "s003"})],
                "complete",
            )
            .expect("insert user msg");
        assert_eq!(msg.entities.len(), 1);

        let ctx = store
            .record_thread_usage(&thread.thread_id, PROVIDER_CLAUDE, "sonnet", 68_000, 200_000, 51_000, 70_000)
            .expect("record thread usage");
        assert!((ctx.used_percent - 34.0).abs() < 0.2);
        assert_eq!(ctx.cache_hit_percent, Some(75.0));

        let saved_pol = store
            .save_fallback_policy(&FallbackPolicy {
                mode: "auto".to_owned(),
                order: vec![PROVIDER_CODEX.to_owned(), PROVIDER_CLAUDE.to_owned()],
                allow_claude_oauth_probe: false,
            })
            .expect("save policy");
        assert_eq!(saved_pol.mode, "auto");
        assert_eq!(saved_pol.order.len(), 3);

        let w5 = QuotaWindowSnapshot {
            label: "5h".to_owned(),
            window_minutes: 300,
            used_percent: Some(31.0),
            resets_at_ms: None,
            pace_percent: None,
            source: "server".to_owned(),
            note: None,
        };
        store
            .save_quota_cache(PROVIDER_CODEX, "default", "server", Some(&w5), None, None, None)
            .expect("save quota cache");
        assert_eq!(
            store.load_quota_cache().expect("load cache")[PROVIDER_CODEX]
                .primary
                .as_ref()
                .and_then(|w| w.used_percent),
            Some(31.0)
        );

        let forked = store
            .fork_thread_with_summary(&thread.thread_id)
            .expect("fork summary");
        assert!(forked.thread.title.starts_with("Suite ·"));
        assert_eq!(forked.messages.len(), 1);
        assert!(forked.messages[0].content.contains("Analyse"));

        store
            .save_draft(&thread.thread_id, "Brouillon en cours", &[json!({"id": "p1"})])
            .expect("save draft");
        let detail = store
            .get_thread_detail(&thread.thread_id)
            .expect("get detail")
            .expect("thread exists");
        assert_eq!(detail.thread.draft_text, "Brouillon en cours");

        let favs = store
            .set_favorite(PROVIDER_ANTIGRAVITY, "gemini-4-neon-medium", true)
            .expect("pin favorite");
        assert_eq!(favs.len(), 1);

        assert!(store.delete_thread(&thread.thread_id).expect("delete thread"));
        drop(store);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn guard_blocks_mutations_and_allows_reads_in_readonly_mode() {
        assert!(is_rpc_readonly_allowed("studio.storyboard.state"));
        assert!(is_rpc_readonly_allowed("chat.threads.list"));
        assert!(is_rpc_readonly_allowed("chat.usage.status"));
        assert!(is_rpc_readonly_allowed("chat.fallback.get"));
        assert!(!is_rpc_readonly_allowed("chat.usage.refresh"));
        assert!(!is_rpc_readonly_allowed("chat.fallback.set"));
        assert!(!is_rpc_readonly_allowed("chat.threads.fork_summary"));
        assert!(!is_rpc_readonly_allowed("studio.composition.delete_clip"));
        assert!(!is_rpc_readonly_allowed("artifacts.purge"));

        assert!(is_cli_readonly_allowed(&["chat".into(), "usage".into()]));
        assert!(is_cli_readonly_allowed(&["chat".into(), "fallback".into(), "show".into()]));
        assert!(!is_cli_readonly_allowed(&["chat".into(), "usage".into(), "--refresh".into()]));
        assert!(!is_cli_readonly_allowed(&["chat".into(), "fallback".into(), "set".into()]));
        assert!(!is_cli_readonly_allowed(&["artifacts".into(), "purge".into(), "p1".into()]));
        assert!(!is_rpc_readonly_allowed("studio.frame_studio.inspect"));
    }

    #[test]
    fn claude_percent_parser_never_multiplies_small_percents_by_100() {
        let now = 1_798_500_000_000i64;
        for (raw, expected) in [(0.0, 0.0), (0.4, 0.4), (0.8, 0.8), (1.0, 1.0), (82.0, 82.0)] {
            let obj = json!({ "utilization": raw, "resets_at": null });
            let win = parse_percent_window_0_100(&obj, "5h", 300, now).expect("parsed");
            assert_eq!(
                win.used_percent,
                Some(expected),
                "utilization {raw} must stay {expected}%"
            );
        }

        let body = json!({
            "five_hour": { "utilization": 0.8, "utilization_precise": 0.8, "resets_at": null },
            "seven_day": { "utilization": 82.0, "utilization_precise": 82.0, "resets_at": "2026-12-31T02:00:00+00:00" },
            "seven_day_breakdown": {
                "rows": [
                    { "key": "claude_code", "display_name": "Claude Code", "percent": 98 },
                    { "key": "chat", "display_name": "Chats", "percent": 2 }
                ]
            }
        });
        let parsed = parse_claude_oauth_usage_body(&body, now);
        assert_eq!(parsed.primary.and_then(|w| w.used_percent), Some(0.8));
        assert_eq!(parsed.secondary.and_then(|w| w.used_percent), Some(82.0));
        assert!(parsed.note.contains("Claude Code 98%"));
    }

    #[test]
    fn agy_165_usage_json_parser_handles_snake_case_groups_and_omitted_reset_time() {
        let now = 1_798_500_000_000i64;
        let raw = r#"{
            "status": "SUCCESS",
            "command": {
                "name": "usage",
                "data": {
                    "groups": [
                        {
                            "name": "Gemini Models",
                            "description": "Gemini Neon, Carbon, Helium, Hydrogen",
                            "buckets": [
                                { "id": "gemini-weekly", "window": "weekly", "remaining_fraction": 0.8243, "reset_time": "2027-01-02T23:02:22Z" },
                                { "id": "gemini-5h", "window": "5h", "remaining_fraction": 0.8954, "reset_time": "2026-12-30T01:08:30Z" }
                            ]
                        },
                        {
                            "name": "Claude and GPT models",
                            "description": "Claude Opus 5.5, Claude Sonnet 5.5",
                            "buckets": [
                                { "id": "3p-weekly", "window": "weekly", "remaining_fraction": 0.5, "reset_time": "2027-01-02T18:14:11Z" },
                                { "id": "3p-5h", "window": "5h", "remaining_fraction": 1 }
                            ]
                        }
                    ]
                }
            }
        }"#;
        let parsed = parse_agy_usage_json(raw, now).expect("agy 1.6.5 parsed");
        assert_eq!(parsed.model_groups.len(), 2);
        assert_eq!(parsed.primary.as_ref().and_then(|w| w.used_percent), Some(10.5));
        assert_eq!(parsed.secondary.as_ref().and_then(|w| w.used_percent), Some(17.6));
        assert_eq!(
            parsed.model_groups[1].secondary.as_ref().and_then(|w| w.used_percent),
            Some(50.0)
        );
        assert_eq!(
            parsed.model_groups[1].primary.as_ref().and_then(|w| w.used_percent),
            Some(0.0)
        );
        assert_eq!(parsed.model_groups[1].primary.as_ref().and_then(|w| w.resets_at_ms), None);
        assert_eq!(extract_semver_token("2.1.358 (Claude Code)"), Some("2.1.358".to_owned()));
    }

    #[test]
    fn retain_unexpired_window_drops_elapsed_resets_and_media_snapshot_includes_ai_video() {
        let now = 1_798_500_000_000i64;
        let expired = QuotaWindowSnapshot {
            label: "5h".to_owned(),
            window_minutes: 300,
            used_percent: Some(99.0),
            resets_at_ms: Some(now - 5_000),
            pace_percent: Some(100.0),
            source: "server".to_owned(),
            note: None,
        };
        assert!(retain_unexpired_window(Some(expired), now).is_none());

        let active = QuotaWindowSnapshot {
            label: "5h".to_owned(),
            window_minutes: 300,
            used_percent: Some(42.0),
            resets_at_ms: Some(now + 600_000),
            pace_percent: None,
            source: "server".to_owned(),
            note: None,
        };
        assert!(retain_unexpired_window(Some(active), now).is_some());

        let media = collect_media_quotas_snapshot();
        let providers = media
            .pointer("/aiVideo/providers")
            .and_then(|v| v.as_array())
            .expect("aiVideo providers array");
        assert!(providers.iter().any(|p| p["id"] == "google_flow"));
        assert!(providers.iter().any(|p| p["id"] == "taaft"));
        assert!(providers.iter().any(|p| p["id"] == "upsampler"));
    }

    #[test]
    fn context_window_avoids_codex_double_counting_and_scales_claude_1m() {
        let codex_line = json!({
            "type": "event_msg",
            "payload": {
                "type": "token_count",
                "info": {
                    "model_context_window": 258400,
                    "last_token_usage": {
                        "input_tokens": 187119,
                        "cached_input_tokens": 185344,
                        "output_tokens": 858,
                        "reasoning_output_tokens": 516
                    }
                },
                "rate_limits": {
                    "primary": { "used_percent": 31.0, "window_minutes": 300, "resets_at": 1798500000 },
                    "secondary": { "used_percent": 5.0, "window_minutes": 10080, "resets_at": 1799000000 }
                }
            }
        });
        let delta = parse_usage_from_stream_value(PROVIDER_CODEX, &codex_line).expect("codex usage");
        let (active, max_w, cache_hit) = compute_active_context(PROVIDER_CODEX, "gpt-6-luna", &delta);
        assert_eq!(active, 187_119, "ne doit JAMAIS double-compter cached_input_tokens");
        assert_eq!(max_w, 258_400);
        assert!(cache_hit.unwrap_or(0.0) > 98.0);
        assert_eq!(delta.primary_limit.as_ref().and_then(|w| w.used_percent), Some(31.0));
        assert_eq!(delta.secondary_limit.as_ref().and_then(|w| w.used_percent), Some(5.0));

        let claude_line = json!({
            "type": "assistant",
            "message": {
                "usage": {
                    "input_tokens": 2,
                    "cache_read_input_tokens": 326099,
                    "cache_creation_input_tokens": 40679,
                    "output_tokens": 9243
                }
            }
        });
        let c_delta = parse_usage_from_stream_value(PROVIDER_CLAUDE, &claude_line).expect("claude usage");
        let (c_active, c_max, _) = compute_active_context(PROVIDER_CLAUDE, "opus", &c_delta);
        assert_eq!(c_active, 366_780);
        assert_eq!(c_max, 1_000_000);
    }

    #[test]
    fn quota_error_classifier_handles_codex_curly_apostrophe_and_structured_info() {
        let val = json!({
            "codexErrorInfo": "usageLimitExceeded",
            "message": "You\u{2019}ve hit your usage limit. Upgrade or try again at Dec 27th, 2026 3:55 AM."
        });
        let cls = classify_quota_error(val["message"].as_str().unwrap(), Some(&val))
            .expect("usageLimitExceeded classified");
        assert_eq!(cls.kind, "quota_exhausted");
        assert_eq!(cls.resets_at_text.as_deref(), Some("Dec 27th, 2026 3:55 AM"));

        let text_only = classify_quota_error("You\u{2019}ve hit your usage limit.", None)
            .expect("curly apostrophe normalized");
        assert_eq!(text_only.kind, "quota_exhausted");

        let transient = classify_quota_error("HTTP 429 Too Many Requests", None)
            .expect("429 classified");
        assert_eq!(transient.kind, "rate_limit_transient");
    }

    #[test]
    fn agy_models_parser_filters_fetching_banner_and_pace_math_is_bounded() {
        let raw = "Fetching available models...\ngemini-4-neon-medium\tFast multimodal\nclaude-opus-5-5-high\tClaude via AGY\n";
        let models = parse_agy_models_output(raw);
        assert_eq!(models.len(), 2);
        assert!(!models.iter().any(|m| m.model_id.eq_ignore_ascii_case("fetching")));

        let now = 1_700_000_000_000i64;
        let pace = compute_pace_percent(300, Some(now + 150 * 60_000), now);
        assert_eq!(pace, Some(50.0));

        let stt_dir = std::env::temp_dir().join(format!("tc_stt_snap_{}", Uuid::new_v4().simple()));
        let snap = CloudSttQuotaStore::load_from(stt_dir.join("q.json")).snapshot(1_700_000_000);
        assert_eq!(snap.providers.len(), 3);
    }

    #[test]
    fn merge_stream_replace_text_preserves_multiturn_blocks_across_tools() {
        let mut acc = String::from("Je vérifie le clip.");
        let mut pending = String::new();
        let mut block_start = 0usize;
        let mut after_tool = false;

        assert!(
            merge_stream_replace_text(&mut acc, &mut pending, &mut block_start, &mut after_tool, "Je vérifie le clip.", false)
                .is_none()
        );
        acc.push_str("\n\n");
        block_start = acc.len();
        acc.push_str("Le titre est prêt.");

        assert!(
            merge_stream_replace_text(&mut acc, &mut pending, &mut block_start, &mut after_tool, "Le titre est prêt.", true)
                .is_none()
        );
        assert_eq!(acc, "Je vérifie le clip.\n\nLe titre est prêt.");
    }

    #[test]
    fn stream_parsers_handle_claude_codex_and_event_msg_without_leaking_json() {
        let claude = parse_stream_json_line(
            PROVIDER_CLAUDE,
            r#"{"type":"stream_event","session_id":"s-1","event":{"delta":{"text":"Bonjour"}}}"#,
        );
        assert_eq!(claude.delta_text.as_deref(), Some("Bonjour"));
        assert_eq!(claude.session_id.as_deref(), Some("s-1"));

        let codex_evt = parse_stream_json_line(
            PROVIDER_CODEX,
            r#"{"type":"event_msg","payload":{"type":"token_count","info":{"last_token_usage":{"input_tokens":1000,"cached_input_tokens":500,"output_tokens":50}}}}"#,
        );
        assert!(codex_evt.delta_text.is_none());
        assert!(codex_evt.usage.is_some());

        let prompt = compose_turn_prompt(
            "Rends le titre plus lisible",
            "conseil",
            "00000020",
            Some(&json!({"compositionName": "Chronologie 02", "playheadSec": 19.34})),
            &[json!({"kind": "clip", "id": "s003", "label": "Graphique"})],
            &[],
        );
        assert!(prompt.contains("lecture seule stricte"));
    }

    #[test]
    fn claude_usage_fast_extractor_handles_giant_lines_without_full_dom_parse() {
        let padding = "x".repeat(160_000);
        let line = format!(
            r#"{{"timestamp":"2026-12-28T22:15:00Z","tool_blob":"{padding}","message":{{"usage":{{"input_tokens":12,"cache_read_input_tokens":45000,"cache_creation_input_tokens":3200,"output_tokens":910}}}}}}"#
        );
        let (ts, inp, cr, cc, outp) =
            extract_claude_usage_from_jsonl_line(&line).expect("fast usage extracted");
        assert_eq!(ts, Some("2026-12-28T22:15:00Z"));
        assert_eq!((inp, cr, cc, outp), (12, 45_000, 3_200, 910));
    }
}
