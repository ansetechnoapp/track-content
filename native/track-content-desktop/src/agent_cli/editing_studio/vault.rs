//! CLI Lots FREE-2 et FREE-3 : coffre d'actifs cloud 0 €, cache local, sauvegarde B2, Index Edge.

use crate::agent_cli::print_json;
use crate::editing_studio::asset_vault::{
    VaultConfigRequest, vault_apply_config, vault_backup_sqlite, vault_prefetch_asset,
    vault_prune_cache, vault_push_manifest, vault_status, vault_sync_manifest,
};

const USAGE: &str =
    "Usage: editing-studio vault <status|config|sync|prefetch|prune|backup|push-manifest> ...";

/// Valeur d'une option. Une option présente sans valeur est une erreur, pas une absence.
fn take_flag(args: &[String], name: &str) -> Result<Option<String>, String> {
    let Some(position) = args.iter().position(|arg| arg == name) else {
        return Ok(None);
    };
    args.get(position + 1)
        .filter(|value| !value.trim().is_empty() && !value.starts_with("--"))
        .map(|value| Some(value.trim().to_owned()))
        .ok_or_else(|| format!("Valeur manquante pour {name}."))
}

fn has_flag(args: &[String], name: &str) -> bool {
    args.iter().any(|arg| arg == name)
}

fn take_cache_mb(args: &[String]) -> Result<Option<u64>, String> {
    take_flag(args, "--max-cache-mb")?
        .map(|raw| {
            raw.parse()
                .map_err(|_| "--max-cache-mb attend un nombre entier de Mo.".to_owned())
        })
        .transpose()
}

pub fn handle_vault_cli(args: &[String]) -> Result<(), String> {
    let (command, rest) = args.split_first().ok_or_else(|| USAGE.to_owned())?;
    let value = match command.as_str() {
        "status" => vault_status(take_flag(rest, "--project")?.as_deref()),
        "config" => vault_apply_config(&VaultConfigRequest {
            provider: take_flag(rest, "--provider")?,
            token: take_flag(rest, "--token")?,
            key_id: take_flag(rest, "--key-id")?,
            app_key: take_flag(rest, "--app-key")?,
            bucket_id: take_flag(rest, "--bucket-id")?,
            manifest_url: take_flag(rest, "--manifest-url")?,
            max_cache_mb: take_cache_mb(rest)?,
            edge_url: take_flag(rest, "--edge-url")?,
            delete: has_flag(rest, "--delete"),
        }),
        "sync" => vault_sync_manifest(
            take_flag(rest, "--manifest-url")?.as_deref(),
            take_flag(rest, "--manifest-path")?.as_deref(),
        ),
        "prefetch" => vault_prefetch_asset(
            &take_flag(rest, "--id")?.ok_or_else(|| "Paramètre --id requis.".to_owned())?,
            take_flag(rest, "--project")?.as_deref(),
        ),
        "prune" => vault_prune_cache(
            take_cache_mb(rest)?,
            has_flag(rest, "--include-pinned"),
            has_flag(rest, "--dry-run"),
        ),
        "backup" => vault_backup_sqlite(has_flag(rest, "--dry-run")),
        "push-manifest" => vault_push_manifest(
            take_flag(rest, "--edge-url")?.as_deref(),
            take_flag(rest, "--manifest-path")?.as_deref(),
            has_flag(rest, "--dry-run"),
        ),
        other => Err(format!("Sous-commande vault inconnue : {other}. {USAGE}")),
    }?;
    print_json(&value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(raw: &[&str]) -> Vec<String> {
        raw.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn vault_flags_reject_missing_values_instead_of_ignoring_them() {
        let parsed = args(&["--id", "vault:boom", "--dry-run"]);
        assert_eq!(
            take_flag(&parsed, "--id").unwrap().as_deref(),
            Some("vault:boom")
        );
        assert!(has_flag(&parsed, "--dry-run"));
        assert!(take_flag(&parsed, "--project").unwrap().is_none());
        assert!(take_flag(&args(&["--token", "--delete"]), "--token").is_err());
        assert!(take_flag(&args(&["--token"]), "--token").is_err());
        assert!(take_cache_mb(&args(&["--max-cache-mb", "abc"])).is_err());
    }

    #[test]
    fn vault_cli_rejects_unknown_or_missing_subcommands() {
        assert!(handle_vault_cli(&[]).is_err());
        assert!(handle_vault_cli(&args(&["explode"])).is_err());
        assert!(handle_vault_cli(&args(&["prefetch"])).is_err());
    }
}
