//! Chat multi-abonnements intégré (Claude Code, Codex CLI, Antigravity `agy.exe`).
//!
//! Couche fine au-dessus des harnais CLI locaux authentifiés sur les abonnements existants
//! (0 € d'API payante au token), avec mémoire de fil SQLite WAL autonome (`local_chat.db`),
//! sélection unifiée des modèles, protection Win32 Job Object (`KILL_ON_JOB_CLOSE`) et
//! coupe-circuit fail-closed en mode `Conseil`.

pub mod guard;
pub mod process_group;
pub mod providers;
pub mod runner;
pub mod store;

use providers::{ALL_PROVIDER_IDS, LocalProviderProbe, probe_all_fast, refresh_provider_metadata_blocking};
use serde_json::{Value, json};
use store::LocalChatStore;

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

/// Rafraîchit les métadonnées (versions + `agy.exe models`) et met à jour le cache SQLite.
pub fn refresh_all_providers_blocking() -> Result<Value, String> {
    let mut store = LocalChatStore::open()?;
    for pid in ALL_PROVIDER_IDS {
        let (ver, models) = refresh_provider_metadata_blocking(pid);
        let _ = store.save_provider_cache(pid, ver.as_deref(), &models);
    }
    Ok(status_snapshot_fast())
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
        PROVIDER_ANTIGRAVITY, PROVIDER_CLAUDE, PROVIDER_CODEX, parse_agy_models_output,
    };
    use super::runner::{compose_turn_prompt, merge_stream_replace_text, parse_stream_json_line};
    use super::store::LocalChatStore;
    use serde_json::json;
    use uuid::Uuid;

    #[test]
    fn store_persists_threads_messages_drafts_and_favorites_in_isolated_wal_db() {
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

        store
            .save_draft(&thread.thread_id, "Brouillon en cours", &[json!({"id": "p1"})])
            .expect("save draft");
        let detail = store
            .get_thread_detail(&thread.thread_id)
            .expect("get detail")
            .expect("thread exists");
        assert_eq!(detail.thread.draft_text, "Brouillon en cours");
        assert_eq!(detail.messages.len(), 1);

        let favs = store
            .set_favorite(PROVIDER_ANTIGRAVITY, "gemini-4-neon", true)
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
        assert!(!is_rpc_readonly_allowed("studio.composition.delete_clip"));
        assert!(!is_rpc_readonly_allowed("artifacts.purge"));

        let ro_cmd = vec![
            "editing-studio".to_owned(),
            "timeline".to_owned(),
            "show".to_owned(),
            "p1".to_owned(),
        ];
        assert!(is_cli_readonly_allowed(&ro_cmd));

        let rw_cmd = vec![
            "editing-studio".to_owned(),
            "timeline".to_owned(),
            "edit".to_owned(),
            "req.json".to_owned(),
        ];
        assert!(!is_cli_readonly_allowed(&rw_cmd));

        // Fail-closed sur les commandes inconnues ou mutantes sous artifacts/chat/RPC sensibles.
        let artifacts_purge = vec![
            "artifacts".to_owned(),
            "purge".to_owned(),
            "p1".to_owned(),
        ];
        assert!(!is_cli_readonly_allowed(&artifacts_purge));
        let artifacts_export = vec![
            "artifacts".to_owned(),
            "export".to_owned(),
            "p1".to_owned(),
        ];
        assert!(!is_cli_readonly_allowed(&artifacts_export));
        let chat_refresh = vec![
            "chat".to_owned(),
            "models".to_owned(),
            "--refresh".to_owned(),
        ];
        assert!(!is_cli_readonly_allowed(&chat_refresh));
        let chat_send = vec!["chat".to_owned(), "send".to_owned()];
        assert!(!is_cli_readonly_allowed(&chat_send));
        assert!(!is_rpc_readonly_allowed("studio.frame_studio.inspect"));
        assert!(!is_rpc_readonly_allowed("studio.audio.voice.catalog"));
        assert!(!is_rpc_readonly_allowed("home.sites.search"));
    }

    #[test]
    fn merge_stream_replace_text_preserves_multiturn_blocks_across_tools() {
        let mut acc = String::from("Je vérifie le clip.");
        let mut pending = String::new();
        let mut block_start = 0usize;
        let mut after_tool = false;

        // Bloc assistant 1 identique au stream delta -> no-op.
        assert!(
            merge_stream_replace_text(
                &mut acc,
                &mut pending,
                &mut block_start,
                &mut after_tool,
                "Je vérifie le clip.",
                false,
            )
            .is_none()
        );
        assert_eq!(acc, "Je vérifie le clip.");

        // Outil exécuté, puis bloc 2 diffusé en delta.
        acc.push_str("\n\n");
        block_start = acc.len();
        acc.push_str("Le titre est prêt.");

        // Bloc assistant 2 ne contient que le bloc 2 -> ne doit PAS effacer le bloc 1.
        assert!(
            merge_stream_replace_text(
                &mut acc,
                &mut pending,
                &mut block_start,
                &mut after_tool,
                "Le titre est prêt.",
                false,
            )
            .is_none()
        );
        // Événement final `result` ne contenant que le dernier bloc -> ne doit PAS effacer le bloc 1.
        assert!(
            merge_stream_replace_text(
                &mut acc,
                &mut pending,
                &mut block_start,
                &mut after_tool,
                "Le titre est prêt.",
                true,
            )
            .is_none()
        );
        assert_eq!(acc, "Je vérifie le clip.\n\nLe titre est prêt.");

        // Deux items Codex complets consécutifs -> préservés avec saut de paragraphe.
        let mut codex_acc = String::new();
        let mut codex_pending = String::new();
        let mut codex_start = 0usize;
        let mut codex_boundary = false;
        assert!(
            merge_stream_replace_text(
                &mut codex_acc,
                &mut codex_pending,
                &mut codex_start,
                &mut codex_boundary,
                "Étape 1.",
                false,
            )
            .is_none()
        );
        codex_boundary = true;
        assert!(
            merge_stream_replace_text(
                &mut codex_acc,
                &mut codex_pending,
                &mut codex_start,
                &mut codex_boundary,
                "Étape 2.",
                false,
            )
            .is_none()
        );
        assert_eq!(codex_acc, "Étape 1.\n\nÉtape 2.");
    }

    #[test]
    fn stream_parsers_handle_claude_codex_and_agy_formats() {
        let claude = parse_stream_json_line(
            PROVIDER_CLAUDE,
            r#"{"type":"stream_event","session_id":"s-1","event":{"delta":{"text":"Bonjour"}}}"#,
        );
        assert_eq!(claude.delta_text.as_deref(), Some("Bonjour"));
        assert_eq!(claude.session_id.as_deref(), Some("s-1"));

        let codex = parse_stream_json_line(
            PROVIDER_CODEX,
            r#"{"type":"item.completed","thread_id":"t-9","item":{"type":"agent_message","text":"Fait."}}"#,
        );
        assert_eq!(codex.replace_text.as_deref(), Some("Fait."));
        assert_eq!(codex.session_id.as_deref(), Some("t-9"));

        let agy_models = parse_agy_models_output("gemini-4-neon  Fast multimodal\ncarbon  Deep reasoning\n");
        assert_eq!(agy_models.len(), 2);
        assert_eq!(agy_models[0].model_id, "gemini-4-neon");
    }

    #[test]
    fn prompt_builder_includes_studio_context_entities_and_handoff() {
        let prompt = compose_turn_prompt(
            "Rends le titre plus lisible",
            "conseil",
            "00000020",
            Some(&json!({"compositionName": "Chronologie 02", "playheadSec": 19.34})),
            &[json!({"kind": "clip", "id": "s003", "label": "Graphique"})],
            &[],
        );
        assert!(prompt.contains("lecture seule stricte"));
        assert!(prompt.contains("Chronologie 02"));
        assert!(prompt.contains("s003"));
    }
}
