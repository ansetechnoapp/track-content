//! Deterministic 3-way sync planner and executor (Local <-> Remote <-> Baseline).

use super::backend::DriveSyncBackend;
use super::desktop_folder::sanitize_drive_folder_name;
use super::editing_bridge::{EDITING_CONTEXT_SUBDIR, EDITING_PROPOSALS_SUBDIR, PROPOSAL_FORMAT};
use super::scope::{
    GEMINI_INDEX_FILE, ProjectLocalRoots, build_conflict_copy_path, is_protected_identity_path,
    is_remote_file_eligible_for_scope, sha256_bytes,
};
use super::types::{
    ConflictPolicy, DriveProjectSyncState, FileSnapshot, GOOGLE_DRIVE_PLAN_SCHEMA_VERSION,
    GOOGLE_DRIVE_REPORT_SCHEMA_VERSION, GoogleDriveConfig, SkippedFile, SyncAction, SyncActionKind,
    SyncApplyReport, SyncBaselineEntry, SyncDirection, SyncPlan,
};
use std::collections::{BTreeMap, BTreeSet};
use std::time::{SystemTime, UNIX_EPOCH};

pub fn build_sync_plan(
    roots: &ProjectLocalRoots,
    backend: &dyn DriveSyncBackend,
    config: &GoogleDriveConfig,
    state: Option<&DriveProjectSyncState>,
    direction: SyncDirection,
) -> Result<SyncPlan, String> {
    let remote_folder_name = state
        .map(|s| s.remote_folder_name.as_str())
        .filter(|name| !name.trim().is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| sanitize_drive_folder_name(&roots.folder_id, &roots.project_title));

    let local_inventory = roots.collect_local_inventory(&config.scope)?;
    let remote_listing =
        backend.list_project_files(&remote_folder_name, config.scope.max_media_bytes())?;

    let mut skipped_remote = remote_listing.skipped_remote;
    let mut eligible_remote: BTreeMap<String, FileSnapshot> = BTreeMap::new();
    for (rel_path, snapshot) in remote_listing.files {
        match is_remote_file_eligible_for_scope(&rel_path, snapshot.size_bytes, &config.scope) {
            Ok(()) => {
                eligible_remote.insert(rel_path, snapshot);
            }
            Err(reason) => {
                skipped_remote.push(SkippedFile {
                    relative_path: rel_path,
                    reason,
                    size_bytes: snapshot.size_bytes,
                });
            }
        }
    }

    let baseline_map: &BTreeMap<String, SyncBaselineEntry> = state
        .map(|s| &s.entries)
        .unwrap_or_else(|| empty_baseline_map());

    let mut all_paths: BTreeSet<String> = BTreeSet::new();
    all_paths.extend(local_inventory.files.keys().cloned());
    all_paths.extend(eligible_remote.keys().cloned());
    all_paths.extend(baseline_map.keys().cloned());

    let mut actions = Vec::new();
    let mut unchanged_count = 0usize;

    for rel_path in all_paths {
        let local = local_inventory.files.get(&rel_path);
        let remote = eligible_remote.get(&rel_path);
        let baseline = baseline_map
            .get(&rel_path)
            .map(|entry| entry.sha256.as_str());

        match (local, remote, baseline) {
            (Some(l), Some(r), _) if l.sha256 == r.sha256 => {
                unchanged_count += 1;
            }
            // Local exists, remote missing
            (Some(l), None, None) => {
                if direction != SyncDirection::PullOnly {
                    actions.push(SyncAction {
                        relative_path: rel_path,
                        kind: SyncActionKind::PushToDrive,
                        local_sha256: Some(l.sha256.clone()),
                        remote_sha256: None,
                        baseline_sha256: None,
                        size_bytes: l.size_bytes,
                        reason: "Nouveau fichier local à publier sur Drive.".to_owned(),
                    });
                }
            }
            (Some(l), None, Some(base)) => {
                if l.sha256 == base {
                    actions.push(SyncAction {
                        relative_path: rel_path,
                        kind: SyncActionKind::RemoteDeletedKeepLocal,
                        local_sha256: Some(l.sha256.clone()),
                        remote_sha256: None,
                        baseline_sha256: Some(base.to_owned()),
                        size_bytes: l.size_bytes,
                        reason: "Supprimé sur Drive ; conservé en local par sécurité (non supprimé automatiquement).".to_owned(),
                    });
                } else if direction != SyncDirection::PullOnly {
                    actions.push(SyncAction {
                        relative_path: rel_path,
                        kind: SyncActionKind::PushToDrive,
                        local_sha256: Some(l.sha256.clone()),
                        remote_sha256: None,
                        baseline_sha256: Some(base.to_owned()),
                        size_bytes: l.size_bytes,
                        reason:
                            "Modifié en local après suppression distante : ré-export vers Drive."
                                .to_owned(),
                    });
                }
            }
            // Remote exists, local missing
            (None, Some(r), None) => {
                if direction != SyncDirection::PushOnly {
                    let kind = if is_protected_identity_path(&rel_path) {
                        SyncActionKind::ProtectedIdentityConflict
                    } else {
                        SyncActionKind::PullToLocal
                    };
                    actions.push(SyncAction {
                        relative_path: rel_path,
                        kind,
                        local_sha256: None,
                        remote_sha256: Some(r.sha256.clone()),
                        baseline_sha256: None,
                        size_bytes: r.size_bytes,
                        reason: if kind == SyncActionKind::ProtectedIdentityConflict {
                            "Info.md porte l’identité canonique du projet et ne peut pas être remplacé automatiquement depuis Drive.".to_owned()
                        } else {
                            "Nouveau fichier sur Drive (ex. proposition Gemini) à importer en local.".to_owned()
                        },
                    });
                }
            }
            (None, Some(r), Some(base)) => {
                if r.sha256 == base {
                    actions.push(SyncAction {
                        relative_path: rel_path,
                        kind: SyncActionKind::LocalDeletedKeepRemote,
                        local_sha256: None,
                        remote_sha256: Some(r.sha256.clone()),
                        baseline_sha256: Some(base.to_owned()),
                        size_bytes: r.size_bytes,
                        reason: "Supprimé en local ; conservé sur Drive par sécurité.".to_owned(),
                    });
                } else if direction != SyncDirection::PushOnly {
                    let kind = if is_protected_identity_path(&rel_path) {
                        SyncActionKind::ProtectedIdentityConflict
                    } else {
                        SyncActionKind::PullToLocal
                    };
                    actions.push(SyncAction {
                        relative_path: rel_path,
                        kind,
                        local_sha256: None,
                        remote_sha256: Some(r.sha256.clone()),
                        baseline_sha256: Some(base.to_owned()),
                        size_bytes: r.size_bytes,
                        reason: "Modifié sur Drive après suppression locale : import disponible."
                            .to_owned(),
                    });
                }
            }
            // Both exist with different hashes
            (Some(l), Some(r), base_opt) => {
                let local_changed = base_opt.map(|b| l.sha256 != b).unwrap_or(true);
                let remote_changed = base_opt.map(|b| r.sha256 != b).unwrap_or(true);

                match (local_changed, remote_changed) {
                    (true, false) => {
                        if direction != SyncDirection::PullOnly {
                            actions.push(SyncAction {
                                relative_path: rel_path,
                                kind: SyncActionKind::PushToDrive,
                                local_sha256: Some(l.sha256.clone()),
                                remote_sha256: Some(r.sha256.clone()),
                                baseline_sha256: base_opt.map(str::to_owned),
                                size_bytes: l.size_bytes,
                                reason: "Modifié uniquement en local depuis la dernière synchro."
                                    .to_owned(),
                            });
                        }
                    }
                    (false, true) => {
                        if direction != SyncDirection::PushOnly {
                            let is_identity = is_protected_identity_path(&rel_path);
                            actions.push(SyncAction {
                                relative_path: rel_path,
                                kind: if is_identity {
                                    SyncActionKind::ProtectedIdentityConflict
                                } else {
                                    SyncActionKind::PullToLocal
                                },
                                local_sha256: Some(l.sha256.clone()),
                                remote_sha256: Some(r.sha256.clone()),
                                baseline_sha256: base_opt.map(str::to_owned),
                                size_bytes: r.size_bytes,
                                reason: if is_identity {
                                    "Info.md modifié sur Drive : protégé contre l’écrasement automatique (identité projectId/draftId)."
                                        .to_owned()
                                } else {
                                    "Modifié uniquement sur Drive depuis la dernière synchro."
                                        .to_owned()
                                },
                            });
                        }
                    }
                    (true, true) => {
                        let is_identity = is_protected_identity_path(&rel_path);
                        let kind = if is_identity {
                            SyncActionKind::ProtectedIdentityConflict
                        } else {
                            SyncActionKind::Conflict
                        };
                        actions.push(SyncAction {
                            relative_path: rel_path,
                            kind,
                            local_sha256: Some(l.sha256.clone()),
                            remote_sha256: Some(r.sha256.clone()),
                            baseline_sha256: base_opt.map(str::to_owned),
                            size_bytes: l.size_bytes.max(r.size_bytes),
                            reason: if is_identity {
                                "Info.md diffère entre local et Drive : l’identité canonique locale reste prioritaire."
                                    .to_owned()
                            } else if base_opt.is_none() {
                                "Fichier présent des deux côtés avec un contenu différent sans historique de synchro."
                                    .to_owned()
                            } else {
                                "Modifié en local ET sur Drive depuis la dernière synchronisation."
                                    .to_owned()
                            },
                        });
                    }
                    (false, false) => {
                        unchanged_count += 1;
                    }
                }
            }
            (None, None, Some(_)) | (None, None, None) => {}
        }
    }

    let push_count = actions
        .iter()
        .filter(|a| a.kind == SyncActionKind::PushToDrive)
        .count();
    let pull_count = actions
        .iter()
        .filter(|a| a.kind == SyncActionKind::PullToLocal)
        .count();
    let conflict_count = actions
        .iter()
        .filter(|a| {
            matches!(
                a.kind,
                SyncActionKind::Conflict | SyncActionKind::ProtectedIdentityConflict
            )
        })
        .count();
    let total_transfer_bytes: u64 = actions
        .iter()
        .filter(|a| {
            matches!(
                a.kind,
                SyncActionKind::PushToDrive | SyncActionKind::PullToLocal
            )
        })
        .map(|a| a.size_bytes)
        .sum();

    let plan_digest = compute_plan_digest(
        &roots.folder_id,
        backend.kind().cli_value(),
        direction,
        &remote_folder_name,
        &actions,
    );

    Ok(SyncPlan {
        schema_version: GOOGLE_DRIVE_PLAN_SCHEMA_VERSION,
        folder_id: roots.folder_id.clone(),
        project_id: roots.project_id.clone(),
        project_title: roots.project_title.clone(),
        backend: backend.kind(),
        direction,
        remote_folder_name,
        remote_folder_display: remote_listing.remote_folder_display,
        plan_digest,
        actions,
        skipped_local: local_inventory.skipped,
        skipped_remote,
        gdoc_shortcuts_detected: remote_listing.gdoc_shortcuts,
        unchanged_count,
        push_count,
        pull_count,
        conflict_count,
        total_transfer_bytes,
    })
}

pub fn apply_sync_plan(
    roots: &ProjectLocalRoots,
    backend: &dyn DriveSyncBackend,
    config: &GoogleDriveConfig,
    previous_state: Option<&DriveProjectSyncState>,
    expected_plan_digest: Option<&str>,
    direction: SyncDirection,
    conflict_policy: ConflictPolicy,
) -> Result<(SyncApplyReport, DriveProjectSyncState), String> {
    let plan = build_sync_plan(roots, backend, config, previous_state, direction)?;
    if let Some(expected) = expected_plan_digest
        && expected.trim() != plan.plan_digest
    {
        return Err(format!(
            "L’état des fichiers a changé depuis l’aperçu (empreinte attendue {}, actuelle {}). Relance l’analyse avant d’appliquer.",
            expected.trim(),
            plan.plan_digest
        ));
    }

    let remote_folder_display = backend.ensure_project_folder(&plan.remote_folder_name)?;
    let now_ms = current_unix_ms();

    let mut next_state = previous_state.cloned().unwrap_or_else(|| {
        DriveProjectSyncState::for_project(
            &roots.folder_id,
            &roots.project_id,
            &roots.project_title,
            plan.remote_folder_name.clone(),
        )
    });
    next_state.project_id = roots.project_id.clone();
    next_state.project_title = roots.project_title.clone();
    next_state.remote_folder_name = plan.remote_folder_name.clone();
    if let Some(drive_id) = remote_folder_display
        .strip_prefix("https://drive.google.com/drive/folders/")
        .map(str::trim)
        .filter(|id| !id.is_empty())
    {
        next_state.remote_folder_id = Some(drive_id.to_owned());
    }

    let mut pushed_files = Vec::new();
    let mut pulled_files = Vec::new();
    let mut conflict_copies_created = Vec::new();
    let mut skipped_conflicts = Vec::new();

    for action in &plan.actions {
        match action.kind {
            SyncActionKind::PushToDrive => {
                let bytes = roots.read_local_file(&action.relative_path, &config.scope)?;
                let sha = sha256_bytes(&bytes);
                backend.write_file(&plan.remote_folder_name, &action.relative_path, &bytes)?;
                next_state.entries.insert(
                    action.relative_path.clone(),
                    SyncBaselineEntry {
                        sha256: sha,
                        size_bytes: bytes.len() as u64,
                        synced_at_ms: now_ms,
                    },
                );
                pushed_files.push(action.relative_path.clone());
            }
            SyncActionKind::PullToLocal => {
                let bytes = backend.read_file(&plan.remote_folder_name, &action.relative_path)?;
                let sha = sha256_bytes(&bytes);
                roots.write_local_file_atomic(&action.relative_path, &bytes, &config.scope)?;
                next_state.entries.insert(
                    action.relative_path.clone(),
                    SyncBaselineEntry {
                        sha256: sha,
                        size_bytes: bytes.len() as u64,
                        synced_at_ms: now_ms,
                    },
                );
                pulled_files.push(action.relative_path.clone());
            }
            SyncActionKind::Conflict => match conflict_policy {
                ConflictPolicy::Skip => {
                    skipped_conflicts.push(action.relative_path.clone());
                }
                ConflictPolicy::KeepLocal => {
                    let bytes = roots.read_local_file(&action.relative_path, &config.scope)?;
                    let sha = sha256_bytes(&bytes);
                    backend.write_file(&plan.remote_folder_name, &action.relative_path, &bytes)?;
                    next_state.entries.insert(
                        action.relative_path.clone(),
                        SyncBaselineEntry {
                            sha256: sha,
                            size_bytes: bytes.len() as u64,
                            synced_at_ms: now_ms,
                        },
                    );
                    pushed_files.push(action.relative_path.clone());
                }
                ConflictPolicy::KeepRemote => {
                    let bytes =
                        backend.read_file(&plan.remote_folder_name, &action.relative_path)?;
                    let sha = sha256_bytes(&bytes);
                    roots.write_local_file_atomic(&action.relative_path, &bytes, &config.scope)?;
                    next_state.entries.insert(
                        action.relative_path.clone(),
                        SyncBaselineEntry {
                            sha256: sha,
                            size_bytes: bytes.len() as u64,
                            synced_at_ms: now_ms,
                        },
                    );
                    pulled_files.push(action.relative_path.clone());
                }
                ConflictPolicy::CopyConflict => {
                    let bytes =
                        backend.read_file(&plan.remote_folder_name, &action.relative_path)?;
                    let conflict_path = build_conflict_copy_path(&action.relative_path, now_ms);
                    roots.write_local_file_atomic(&conflict_path, &bytes, &config.scope)?;
                    conflict_copies_created.push(conflict_path);
                }
            },
            SyncActionKind::ProtectedIdentityConflict => match conflict_policy {
                ConflictPolicy::KeepLocal => {
                    let bytes = roots.read_local_file(&action.relative_path, &config.scope)?;
                    let sha = sha256_bytes(&bytes);
                    backend.write_file(&plan.remote_folder_name, &action.relative_path, &bytes)?;
                    next_state.entries.insert(
                        action.relative_path.clone(),
                        SyncBaselineEntry {
                            sha256: sha,
                            size_bytes: bytes.len() as u64,
                            synced_at_ms: now_ms,
                        },
                    );
                    pushed_files.push(action.relative_path.clone());
                }
                ConflictPolicy::CopyConflict => {
                    let bytes =
                        backend.read_file(&plan.remote_folder_name, &action.relative_path)?;
                    let conflict_path = build_conflict_copy_path(&action.relative_path, now_ms);
                    roots.write_local_file_atomic(&conflict_path, &bytes, &config.scope)?;
                    conflict_copies_created.push(conflict_path);
                }
                ConflictPolicy::Skip | ConflictPolicy::KeepRemote => {
                    skipped_conflicts.push(action.relative_path.clone());
                }
            },
            SyncActionKind::RemoteDeletedKeepLocal | SyncActionKind::LocalDeletedKeepRemote => {}
        }
    }

    let refreshed_local = roots.collect_local_inventory(&config.scope)?;
    let refreshed_remote =
        backend.list_project_files(&plan.remote_folder_name, config.scope.max_media_bytes())?;
    for (rel_path, local_snap) in &refreshed_local.files {
        if let Some(remote_snap) = refreshed_remote.files.get(rel_path)
            && local_snap.sha256 == remote_snap.sha256
        {
            next_state
                .entries
                .entry(rel_path.clone())
                .or_insert_with(|| SyncBaselineEntry {
                    sha256: local_snap.sha256.clone(),
                    size_bytes: local_snap.size_bytes,
                    synced_at_ms: now_ms,
                });
        }
    }
    next_state.entries.retain(|rel_path, _| {
        refreshed_local.files.contains_key(rel_path)
            || refreshed_remote.files.contains_key(rel_path)
    });
    next_state.last_synced_at_ms = Some(now_ms);
    next_state.last_direction = Some(direction);

    let mut gemini_index_written = false;
    if config.scope.generate_gemini_index && direction != SyncDirection::PullOnly {
        let index_md = render_gemini_index_markdown(roots, &refreshed_local.files, now_ms);
        backend.write_file(
            &plan.remote_folder_name,
            GEMINI_INDEX_FILE,
            index_md.as_bytes(),
        )?;
        gemini_index_written = true;
    }

    let mut report = SyncApplyReport {
        schema_version: GOOGLE_DRIVE_REPORT_SCHEMA_VERSION,
        folder_id: roots.folder_id.clone(),
        project_id: roots.project_id.clone(),
        project_title: roots.project_title.clone(),
        backend: backend.kind(),
        direction,
        conflict_policy,
        remote_folder_display,
        pushed_files,
        pulled_files,
        conflict_copies_created,
        skipped_conflicts,
        gemini_index_written,
        receipt_path: None,
        synced_at_ms: now_ms,
    };

    if let Ok(receipt_json) = serde_json::to_vec_pretty(&report)
        && let Ok(path) = roots.write_sync_receipt(&receipt_json)
    {
        report.receipt_path = Some(path.display().to_string());
    }

    Ok((report, next_state))
}

fn render_gemini_index_markdown(
    roots: &ProjectLocalRoots,
    files: &BTreeMap<String, FileSnapshot>,
    synced_at_ms: i64,
) -> String {
    let mut bridge_lines = Vec::new();
    let mut doc_lines = Vec::new();
    let mut media_lines = Vec::new();
    for (rel_path, snap) in files {
        let kb = snap.size_bytes.div_ceil(1024);
        let line = format!("- `{rel_path}` ({kb} Ko)");
        if rel_path.starts_with("docs/gemini_bridge/") {
            bridge_lines.push(line);
        } else if rel_path.starts_with("docs/") {
            doc_lines.push(line);
        } else {
            media_lines.push(line);
        }
    }
    let bridge_block = if bridge_lines.is_empty() {
        "- (aucun fichier de contexte montage généré pour le moment)".to_owned()
    } else {
        bridge_lines.join("\n")
    };
    let docs_block = if doc_lines.is_empty() {
        "- (aucun document synchronisé)".to_owned()
    } else {
        doc_lines.join("\n")
    };
    let media_block = if media_lines.is_empty() {
        "- (aucun média brut synchronisé — pont léger actif)".to_owned()
    } else {
        media_lines.join("\n")
    };

    format!(
        "# Pont de montage Gemini — {title}\n\n\
- **Dossier canonique** : `project/{folder_id}/`\n\
- **Identifiant Studio (`projectId`)** : `{project_id}`\n\
- **Dernière actualisation (epoch ms)** : `{synced_at_ms}`\n\n\
## 1. Lire l’état réel du montage (Local -> Drive)\n\n\
- `docs/{ctx}/timeline-summary.md` : vue d’ensemble lisible (durée, pistes, scripts, passages horodatés, audit de rythme et repères `#01`, `#02`… du chutier).\n\
- `docs/{ctx}/timeline-snapshot.json` : snapshot complet structuré des chronologies, clips et marqueurs.\n\
- `docs/{ctx}/media-catalog.json` : inventaire des médias du projet (utilisés / inutilisés).\n\
- `docs/{ctx}/contact-sheet.jpg` : planche-contact visuelle numérotée (`#01`, `#02`…) des images du chutier.\n\
- `docs/Info.md`, `docs/plan.md`, `docs/Prompts.md`, `docs/users.md` : brief et notes projet (**ne jamais modifier `docs/Info.md`**).\n\n\
## 2. Livrer une proposition de montage à Track Content (Drive -> Local)\n\n\
Pour proposer des titres, marqueurs ou placements B-roll importables en 1 clic dans une **nouvelle chronologie non destructive**, enregistre un fichier JSON dans `docs/{props}/<nom>.json` :\n\n\
```json\n\
{{\n\
  \"format\": \"{proposal_format}\",\n\
  \"schema_version\": 1,\n\
  \"title\": \"Titres & B-roll Acte 1\",\n\
  \"summary\": \"+12 titres, +8 plans B-roll, 4 marqueurs\",\n\
  \"markers\": [{{\"time_seconds\": 12.5, \"label\": \"Entrée Acte 1\"}}],\n\
  \"text_clips\": [{{\"track_name\": \"Titres Gemini\", \"start_seconds\": 2.0, \"duration_seconds\": 4.0, \"text\": \"5 SEPTEMBRE 2012\", \"font_size_px\": 52, \"color_hex\": \"#FFFFFF\", \"background_color_hex\": \"#12151C\", \"bold\": true}}],\n\
  \"image_placements\": [{{\"track_name\": \"B-roll Gemini\", \"asset_ref\": \"#01\", \"start_seconds\": 0.0, \"duration_seconds\": 6.0}}],\n\
  \"video_placements\": []\n\
}}\n\
```\n\n\
## Fichiers du pont de montage\n\n\
{bridge_block}\n\n\
## Documents projet\n\n\
{docs_block}\n\n\
## Médias optionnels\n\n\
{media_block}\n",
        title = roots.project_title,
        folder_id = roots.folder_id,
        project_id = roots.project_id,
        ctx = EDITING_CONTEXT_SUBDIR,
        props = EDITING_PROPOSALS_SUBDIR,
        proposal_format = PROPOSAL_FORMAT,
    )
}

fn compute_plan_digest(
    folder_id: &str,
    backend: &str,
    direction: SyncDirection,
    remote_folder_name: &str,
    actions: &[SyncAction],
) -> String {
    let payload = serde_json::json!({
        "folder_id": folder_id,
        "backend": backend,
        "direction": direction,
        "remote_folder_name": remote_folder_name,
        "actions": actions,
    });
    let bytes = serde_json::to_vec(&payload).unwrap_or_default();
    sha256_bytes(&bytes)
}

fn empty_baseline_map() -> &'static BTreeMap<String, SyncBaselineEntry> {
    static EMPTY: std::sync::OnceLock<BTreeMap<String, SyncBaselineEntry>> =
        std::sync::OnceLock::new();
    EMPTY.get_or_init(BTreeMap::new)
}

fn current_unix_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::{apply_sync_plan, build_sync_plan};
    use crate::google_drive::desktop_folder::DesktopFolderBackend;
    use crate::google_drive::scope::{GEMINI_INDEX_FILE, ProjectLocalRoots};
    use crate::google_drive::types::{
        ConflictPolicy, GoogleDriveConfig, SyncActionKind, SyncDirection,
    };
    use std::fs;
    use std::path::PathBuf;

    struct TestFixture {
        root: PathBuf,
        roots: ProjectLocalRoots,
        drive_root: PathBuf,
        config: GoogleDriveConfig,
    }

    impl TestFixture {
        fn new(label: &str) -> Self {
            let root = std::env::temp_dir().join(format!(
                "track-gdrive-{label}-{}",
                uuid::Uuid::new_v4().simple()
            ));
            let project_dir = root.join("project").join("00000016");
            let media_dir = root.join("medias").join("00000016");
            let drive_root = root.join("GoogleDrive").join("TrackContent");
            fs::create_dir_all(project_dir.join("gemini_bridge").join("context")).unwrap();
            fs::create_dir_all(media_dir.join("01_sources").join("images")).unwrap();
            fs::create_dir_all(media_dir.join("01_sources").join("b-roll")).unwrap();
            fs::create_dir_all(&drive_root).unwrap();

            fs::write(
                project_dir.join("Info.md"),
                "- Identifiant Studio (`projectId`) : `projet-test-16`\n- Titre de production : `Test Drive`\n",
            )
            .unwrap();
            fs::write(project_dir.join("plan.md"), "# Plan v1\n").unwrap();
            fs::write(project_dir.join("users.md"), "Notes initiales\n").unwrap();
            fs::write(
                project_dir
                    .join("gemini_bridge")
                    .join("context")
                    .join("contact-sheet.jpg"),
                b"jpeg-contact-sheet-bytes",
            )
            .unwrap();
            fs::write(
                media_dir.join("01_sources").join("images").join("ref.png"),
                b"png-bytes-v1",
            )
            .unwrap();
            fs::write(
                media_dir
                    .join("01_sources")
                    .join("b-roll")
                    .join("heavy.mp4"),
                b"mp4-broll-bytes",
            )
            .unwrap();

            let config = GoogleDriveConfig {
                desktop_root_path: drive_root.display().to_string(),
                ..GoogleDriveConfig::default()
            };

            Self {
                root,
                roots: ProjectLocalRoots {
                    folder_id: "00000016".to_owned(),
                    project_id: "projet-test-16".to_owned(),
                    project_title: "Test Drive".to_owned(),
                    project_dir,
                    media_dir: Some(media_dir),
                },
                drive_root,
                config,
            }
        }

        fn backend(&self) -> DesktopFolderBackend {
            DesktopFolderBackend::new(&self.config.desktop_root_path).unwrap()
        }
    }

    impl Drop for TestFixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn default_bridge_syncs_docs_and_contact_sheet_without_pushing_raw_media() {
        let fx = TestFixture::new("first-push");
        let backend = fx.backend();

        let plan = build_sync_plan(
            &fx.roots,
            &backend,
            &fx.config,
            None,
            SyncDirection::Bidirectional,
        )
        .unwrap();
        // Info.md, plan.md, users.md, gemini_bridge/context/contact-sheet.jpg (NO raw medias!)
        assert_eq!(plan.push_count, 4);
        assert_eq!(plan.pull_count, 0);
        assert_eq!(plan.conflict_count, 0);
        assert!(
            !plan
                .actions
                .iter()
                .any(|action| action.relative_path.starts_with("medias/"))
        );

        let (report, state) = apply_sync_plan(
            &fx.roots,
            &backend,
            &fx.config,
            None,
            Some(&plan.plan_digest),
            SyncDirection::Bidirectional,
            ConflictPolicy::Skip,
        )
        .unwrap();
        assert_eq!(report.pushed_files.len(), 4);
        assert!(report.gemini_index_written);
        assert!(report.receipt_path.is_some());
        assert_eq!(state.entries.len(), 4);

        let mirror_dir = fx.drive_root.join(&state.remote_folder_name);
        assert!(mirror_dir.join(GEMINI_INDEX_FILE).is_file());
        assert_eq!(
            fs::read_to_string(mirror_dir.join("docs").join("plan.md")).unwrap(),
            "# Plan v1\n"
        );
        assert!(
            mirror_dir
                .join("docs")
                .join("gemini_bridge")
                .join("context")
                .join("contact-sheet.jpg")
                .is_file()
        );
        assert!(
            !mirror_dir
                .join("medias")
                .join("01_sources")
                .join("images")
                .join("ref.png")
                .exists()
        );

        let follow_up = build_sync_plan(
            &fx.roots,
            &backend,
            &fx.config,
            Some(&state),
            SyncDirection::Bidirectional,
        )
        .unwrap();
        assert!(follow_up.actions.is_empty());
        assert_eq!(follow_up.unchanged_count, 4);
    }

    #[test]
    fn pull_imports_gemini_edits_and_new_markdown_files() {
        let fx = TestFixture::new("pull-gemini");
        let backend = fx.backend();

        let (_, state) = apply_sync_plan(
            &fx.roots,
            &backend,
            &fx.config,
            None,
            None,
            SyncDirection::Bidirectional,
            ConflictPolicy::Skip,
        )
        .unwrap();

        let mirror_dir = fx.drive_root.join(&state.remote_folder_name);
        fs::write(
            mirror_dir.join("docs").join("plan.md"),
            "# Plan enrichi par Gemini\n",
        )
        .unwrap();
        fs::create_dir_all(mirror_dir.join("docs").join("gemini")).unwrap();
        fs::write(
            mirror_dir.join("docs").join("gemini").join("script-v2.md"),
            "Scène 1 : Ouverture\n",
        )
        .unwrap();

        let plan = build_sync_plan(
            &fx.roots,
            &backend,
            &fx.config,
            Some(&state),
            SyncDirection::Bidirectional,
        )
        .unwrap();
        assert_eq!(plan.pull_count, 2);
        assert_eq!(plan.conflict_count, 0);

        let (report, _) = apply_sync_plan(
            &fx.roots,
            &backend,
            &fx.config,
            Some(&state),
            Some(&plan.plan_digest),
            SyncDirection::Bidirectional,
            ConflictPolicy::Skip,
        )
        .unwrap();
        assert_eq!(report.pulled_files.len(), 2);
        assert_eq!(
            fs::read_to_string(fx.roots.project_dir.join("plan.md")).unwrap(),
            "# Plan enrichi par Gemini\n"
        );
        assert_eq!(
            fs::read_to_string(fx.roots.project_dir.join("gemini").join("script-v2.md")).unwrap(),
            "Scène 1 : Ouverture\n"
        );
    }

    #[test]
    fn three_way_conflict_is_detected_and_copy_conflict_preserves_local() {
        let fx = TestFixture::new("conflict");
        let backend = fx.backend();

        let (_, state) = apply_sync_plan(
            &fx.roots,
            &backend,
            &fx.config,
            None,
            None,
            SyncDirection::Bidirectional,
            ConflictPolicy::Skip,
        )
        .unwrap();

        let mirror_dir = fx.drive_root.join(&state.remote_folder_name);
        fs::write(fx.roots.project_dir.join("plan.md"), "# Version locale\n").unwrap();
        fs::write(mirror_dir.join("docs").join("plan.md"), "# Version Drive\n").unwrap();

        let plan = build_sync_plan(
            &fx.roots,
            &backend,
            &fx.config,
            Some(&state),
            SyncDirection::Bidirectional,
        )
        .unwrap();
        assert_eq!(plan.conflict_count, 1);
        assert_eq!(plan.actions[0].kind, SyncActionKind::Conflict);

        let (skip_report, _) = apply_sync_plan(
            &fx.roots,
            &backend,
            &fx.config,
            Some(&state),
            Some(&plan.plan_digest),
            SyncDirection::Bidirectional,
            ConflictPolicy::Skip,
        )
        .unwrap();
        assert_eq!(skip_report.skipped_conflicts, vec!["docs/plan.md"]);
        assert_eq!(
            fs::read_to_string(fx.roots.project_dir.join("plan.md")).unwrap(),
            "# Version locale\n"
        );

        let (copy_report, _) = apply_sync_plan(
            &fx.roots,
            &backend,
            &fx.config,
            Some(&state),
            Some(&plan.plan_digest),
            SyncDirection::Bidirectional,
            ConflictPolicy::CopyConflict,
        )
        .unwrap();
        assert_eq!(copy_report.conflict_copies_created.len(), 1);
        assert_eq!(
            fs::read_to_string(fx.roots.project_dir.join("plan.md")).unwrap(),
            "# Version locale\n"
        );
        let conflict_rel = copy_report.conflict_copies_created[0]
            .strip_prefix("docs/")
            .unwrap();
        assert_eq!(
            fs::read_to_string(fx.roots.project_dir.join(conflict_rel)).unwrap(),
            "# Version Drive\n"
        );
    }

    #[test]
    fn info_md_is_protected_against_remote_overwrite_even_with_keep_remote() {
        let fx = TestFixture::new("protected-info");
        let backend = fx.backend();

        let (_, state) = apply_sync_plan(
            &fx.roots,
            &backend,
            &fx.config,
            None,
            None,
            SyncDirection::Bidirectional,
            ConflictPolicy::Skip,
        )
        .unwrap();

        let mirror_dir = fx.drive_root.join(&state.remote_folder_name);
        fs::write(
            mirror_dir.join("docs").join("Info.md"),
            "- Identifiant Studio (`projectId`) : `projet-corrompu`\n",
        )
        .unwrap();

        let plan = build_sync_plan(
            &fx.roots,
            &backend,
            &fx.config,
            Some(&state),
            SyncDirection::Bidirectional,
        )
        .unwrap();
        assert_eq!(plan.conflict_count, 1);
        assert_eq!(
            plan.actions[0].kind,
            SyncActionKind::ProtectedIdentityConflict
        );

        let (report, _) = apply_sync_plan(
            &fx.roots,
            &backend,
            &fx.config,
            Some(&state),
            Some(&plan.plan_digest),
            SyncDirection::Bidirectional,
            ConflictPolicy::KeepRemote,
        )
        .unwrap();
        assert_eq!(report.skipped_conflicts, vec!["docs/Info.md"]);
        assert!(
            fs::read_to_string(fx.roots.project_dir.join("Info.md"))
                .unwrap()
                .contains("projet-test-16")
        );
    }

    #[test]
    fn gdoc_shortcuts_and_unsafe_remote_extensions_are_reported_not_pulled() {
        let fx = TestFixture::new("gdoc-and-security");
        let backend = fx.backend();

        let (_, state) = apply_sync_plan(
            &fx.roots,
            &backend,
            &fx.config,
            None,
            None,
            SyncDirection::Bidirectional,
            ConflictPolicy::Skip,
        )
        .unwrap();

        let mirror_dir = fx.drive_root.join(&state.remote_folder_name);
        fs::write(
            mirror_dir.join("docs").join("script_gemini.gdoc"),
            r#"{"url":"https://docs.google.com/document/d/abc"}"#,
        )
        .unwrap();
        fs::write(mirror_dir.join("docs").join("payload.exe"), b"MZ...").unwrap();

        let plan = build_sync_plan(
            &fx.roots,
            &backend,
            &fx.config,
            Some(&state),
            SyncDirection::Bidirectional,
        )
        .unwrap();
        assert_eq!(plan.pull_count, 0);
        assert_eq!(
            plan.gdoc_shortcuts_detected,
            vec!["docs/script_gemini.gdoc"]
        );
        assert!(
            plan.skipped_remote
                .iter()
                .any(|item| item.relative_path == "docs/payload.exe")
        );
    }

    #[test]
    fn stale_plan_digest_blocks_apply() {
        let fx = TestFixture::new("stale-digest");
        let backend = fx.backend();
        let plan = build_sync_plan(
            &fx.roots,
            &backend,
            &fx.config,
            None,
            SyncDirection::Bidirectional,
        )
        .unwrap();

        fs::write(
            fx.roots.project_dir.join("plan.md"),
            "# Modifié après aperçu\n",
        )
        .unwrap();

        let err = apply_sync_plan(
            &fx.roots,
            &backend,
            &fx.config,
            None,
            Some(&plan.plan_digest),
            SyncDirection::Bidirectional,
            ConflictPolicy::Skip,
        )
        .unwrap_err();
        assert!(err.contains("empreinte attendue"));
    }
}
