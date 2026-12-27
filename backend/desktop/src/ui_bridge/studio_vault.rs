//! Handlers RPC `studio.vault.*` : coffre d'actifs, cache local, sauvegarde B2, Index Edge.

use serde_json::Value;

use crate::editing_studio::asset_vault::{
    VaultConfigRequest, vault_apply_config, vault_backup_sqlite, vault_prefetch_asset,
    vault_prune_cache, vault_push_manifest, vault_status, vault_sync_manifest,
};
use crate::ui_bridge::protocol::PushEvent;

fn opt_str(params: &Value, camel: &str, snake: &str) -> Option<String> {
    params
        .get(camel)
        .or_else(|| params.get(snake))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn opt_bool(params: &Value, camel: &str, snake: &str) -> bool {
    params
        .get(camel)
        .or_else(|| params.get(snake))
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

fn opt_cache_mb(params: &Value) -> Result<Option<u64>, String> {
    match params
        .get("maxCacheMb")
        .or_else(|| params.get("max_cache_mb"))
    {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value
            .as_u64()
            .map(Some)
            .ok_or_else(|| "maxCacheMb attend un nombre entier de Mo.".to_string()),
    }
}

fn to_rpc_err(message: String) -> (&'static str, String) {
    if message.starts_with("BILLING_REQUIRED_BLOCKED") {
        ("billing_required_blocked", message)
    } else {
        ("studio_vault_error", message)
    }
}

pub(super) fn dispatch(
    method: &str,
    pid: &str,
    params: &Value,
    _events: &mut Vec<PushEvent>,
) -> Option<Result<Value, (&'static str, String)>> {
    let project_id = opt_str(params, "projectId", "project_id")
        .or_else(|| Some(pid.trim().to_string()).filter(|id| !id.is_empty()));
    let res = match method {
        "studio.vault.status" => vault_status(project_id.as_deref()),
        "studio.vault.config" => handle_config(params),
        "studio.vault.sync" => vault_sync_manifest(
            opt_str(params, "manifestUrl", "manifest_url").as_deref(),
            opt_str(params, "manifestPath", "manifest_path").as_deref(),
        ),
        "studio.vault.prefetch" => opt_str(params, "itemId", "item_id")
            .or_else(|| opt_str(params, "slug", "slug"))
            .ok_or_else(|| "Paramètre itemId requis".to_string())
            .and_then(|id| vault_prefetch_asset(&id, project_id.as_deref())),
        "studio.vault.prune" => opt_cache_mb(params).and_then(|max_cache_mb| {
            vault_prune_cache(
                max_cache_mb,
                opt_bool(params, "includePinned", "include_pinned"),
                opt_bool(params, "dryRun", "dry_run"),
            )
        }),
        "studio.vault.backup" => vault_backup_sqlite(opt_bool(params, "dryRun", "dry_run")),
        "studio.vault.push_manifest" => vault_push_manifest(
            opt_str(params, "edgeUrl", "edge_url").as_deref(),
            opt_str(params, "manifestPath", "manifest_path").as_deref(),
            opt_bool(params, "dryRun", "dry_run"),
        ),
        _ => return None,
    };
    Some(res.map_err(to_rpc_err))
}

/// Les clés brutes ne sont jamais renvoyées : la réponse est l'état masqué.
fn handle_config(params: &Value) -> Result<Value, String> {
    vault_apply_config(&VaultConfigRequest {
        provider: opt_str(params, "provider", "provider"),
        token: opt_str(params, "token", "token"),
        key_id: opt_str(params, "keyId", "key_id"),
        app_key: opt_str(params, "appKey", "app_key"),
        bucket_id: opt_str(params, "bucketId", "bucket_id"),
        manifest_url: opt_str(params, "manifestUrl", "manifest_url"),
        max_cache_mb: opt_cache_mb(params)?,
        edge_url: opt_str(params, "edgeUrl", "edge_url"),
        delete: opt_bool(params, "delete", "delete"),
    })
}
