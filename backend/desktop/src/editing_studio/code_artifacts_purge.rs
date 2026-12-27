//! Fail-closed classification and direct-purge operations for project artifacts.

use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Component, Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use super::{
    ArtifactCreativeRole, ArtifactLifecycleAction, ArtifactLifecycleEvent, ArtifactLifecycleIndex,
    ArtifactPurgeOutcome, Composition, ProjectCodeArtifactsSnapshot, ScannedProjectArtifact,
    StudioStore,
    code_artifacts_scanner::{
        ProjectArtifactRoots, RenderLockState, scan_project_code_artifacts_at,
    },
};

pub fn read_lifecycle_index(
    roots: &ProjectArtifactRoots,
) -> Result<ArtifactLifecycleIndex, String> {
    read_lifecycle_index_at(&roots.lifecycle_index_path)
}

fn read_lifecycle_index_at(path: &Path) -> Result<ArtifactLifecycleIndex, String> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(ArtifactLifecycleIndex {
                version: 1,
                events: Vec::new(),
            });
        }
        Err(error) => return Err(format!("Journal du cycle de vie illisible : {error}")),
    };
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err("lifecycle-index.json doit être un fichier ordinaire.".to_owned());
    }
    let contents =
        fs::read(path).map_err(|error| format!("Impossible de lire le journal : {error}"))?;
    let index: ArtifactLifecycleIndex = serde_json::from_slice(&contents)
        .map_err(|error| format!("lifecycle-index.json est invalide : {error}"))?;
    if index.version != 1 {
        return Err(format!(
            "Version lifecycle-index.json non prise en charge : {}",
            index.version
        ));
    }
    Ok(index)
}

pub fn classify_project_artifact(
    project_id: &str,
    relative_path: &str,
    role: ArtifactCreativeRole,
    operator: &str,
    compositions: &[Composition],
    timeline_verified: bool,
    project_title: &str,
) -> Result<(), String> {
    let roots = ProjectArtifactRoots::for_project_id(project_id)?;
    classify_project_artifact_at(
        &roots,
        relative_path,
        role,
        operator,
        compositions,
        timeline_verified,
        project_title,
    )
}

pub fn classify_project_artifact_at(
    roots: &ProjectArtifactRoots,
    relative_path: &str,
    role: ArtifactCreativeRole,
    operator: &str,
    compositions: &[Composition],
    timeline_verified: bool,
    project_title: &str,
) -> Result<(), String> {
    let render_state = super::code_artifacts_scanner::discover_render_locks(roots)?;
    let snapshot = scan_project_code_artifacts_at(
        roots,
        project_title,
        compositions,
        timeline_verified,
        false,
        render_state,
    )?;
    let path = normalize_relative_path(relative_path)?;
    if !snapshot
        .artifacts
        .iter()
        .any(|artifact| artifact.relative_project_path == path)
    {
        return Err(format!("Artefact absent du scan du projet : {path}"));
    }
    append_lifecycle_event(
        roots,
        ArtifactLifecycleEvent {
            event_id: event_id("role"),
            timestamp_ms: now_ms(),
            action: ArtifactLifecycleAction::RoleClassified,
            relative_path: path,
            bytes_freed: 0,
            sha256: None,
            reason: "classification_creative_role".to_owned(),
            operator: normalize_operator(operator),
            creative_role: Some(role),
        },
    )
}

pub fn verify_live_project_quiet(project_id: &str) -> Result<(), String> {
    let status = tc_core::agent_runtime_status::current_status()
        .map_err(|error| format!("État Desktop non vérifiable avant purge : {error}"))?;
    validate_live_purge_state(project_id, &status)
}

fn validate_live_purge_state(project_id: &str, status: &serde_json::Value) -> Result<(), String> {
    let sessions = status
        .get("sessions")
        .and_then(serde_json::Value::as_array)
        .ok_or("État Desktop sans liste de sessions vérifiable.")?;
    let mut matching_session = false;
    for session in sessions {
        let state = session
            .get("state")
            .ok_or("Session Desktop sans état vérifiable.")?;
        let render_status = state
            .pointer("/studio/render_status")
            .ok_or("État de rendu Desktop incomplet; purge annulée.")?;
        let render_running = match render_status {
            serde_json::Value::Null => false,
            serde_json::Value::Object(map) => map
                .get("running")
                .and_then(serde_json::Value::as_bool)
                .ok_or("État de rendu Desktop incomplet; purge annulée.")?,
            _ => return Err("État de rendu Desktop incomplet; purge annulée.".to_owned()),
        };
        if render_running {
            return Err("Un rendu Desktop est actif; purge annulée.".to_owned());
        }
        let session_project_id = state
            .pointer("/studio/project_id")
            .and_then(serde_json::Value::as_str)
            .ok_or("Projet Desktop de la session non vérifiable; purge annulée.")?;
        if session_project_id != project_id {
            continue;
        }
        matching_session = true;
        for key in [
            "loaded",
            "loading",
            "load_failed",
            "dirty",
            "saving",
            "media_import_pending",
        ] {
            let value = state
                .pointer(&format!("/timeline/{key}"))
                .and_then(serde_json::Value::as_bool)
                .ok_or("État de timeline Desktop incomplet; purge annulée.")?;
            let blocked = match key {
                "loaded" => !value,
                _ => value,
            };
            if blocked {
                return Err(format!(
                    "La timeline Desktop n’est pas vérifiée et enregistrée ({key}); purge annulée."
                ));
            }
        }
    }
    if !matching_session {
        return Err("Aucune session Desktop fraîche du projet; purge annulée.".to_owned());
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn delete_artifact_direct(
    project_id: &str,
    relative_path: &str,
    project_title: &str,
    current_compositions: &[Composition],
    timeline_verified: bool,
    local_render_active: bool,
    operator: &str,
    creative_role: Option<ArtifactCreativeRole>,
    dry_run: bool,
) -> Result<ArtifactPurgeOutcome, String> {
    verify_live_project_quiet(project_id)?;
    let roots = ProjectArtifactRoots::for_project_id(project_id)?;
    let mut compositions = current_compositions.to_vec();
    let fresh = super::StudioStore::open()
        .and_then(|store| store.list_compositions(project_id))
        .map_err(|error| format!("Impossible de relire les chronologies avant purge : {error}"))?;
    merge_compositions(&mut compositions, fresh);
    let render_state = super::code_artifacts_scanner::discover_render_locks(&roots)?;
    delete_artifact_direct_at(
        &roots,
        relative_path,
        project_title,
        &compositions,
        timeline_verified,
        local_render_active,
        operator,
        creative_role,
        dry_run,
        render_state,
        || {
            StudioStore::open()
                .and_then(|store| store.list_compositions(project_id))
                .map_err(|error| {
                    format!("Impossible de revérifier les chronologies avant purge : {error}")
                })
        },
        || verify_live_project_quiet(project_id),
        |_| Ok(()),
    )
}

#[allow(clippy::too_many_arguments)]
pub fn delete_artifact_direct_at<F, G, H>(
    roots: &ProjectArtifactRoots,
    relative_path: &str,
    project_title: &str,
    compositions: &[Composition],
    timeline_verified: bool,
    local_render_active: bool,
    operator: &str,
    creative_role: Option<ArtifactCreativeRole>,
    dry_run: bool,
    render_state: RenderLockState,
    reload_compositions: F,
    verify_live_state: G,
    verify_expected_fingerprint: H,
) -> Result<ArtifactPurgeOutcome, String>
where
    F: FnOnce() -> Result<Vec<Composition>, String>,
    G: Fn() -> Result<(), String>,
    H: Fn(&ScannedProjectArtifact) -> Result<(), String>,
{
    let normalized = normalize_relative_path(relative_path)?;
    let snapshot = scan_project_code_artifacts_at(
        roots,
        project_title,
        compositions,
        timeline_verified,
        local_render_active,
        render_state.clone(),
    )?;
    let artifact = snapshot
        .artifacts
        .iter()
        .find(|artifact| artifact.relative_project_path == normalized)
        .ok_or_else(|| format!("Artefact absent du scan courant : {normalized}"))?;
    validate_purge_snapshot(&snapshot, artifact)?;
    let target = resolve_allowed_target(roots, artifact)?;
    verify_target_fingerprint(artifact, &target)?;
    verify_live_state()?;

    if dry_run {
        return Ok(ArtifactPurgeOutcome {
            relative_path: normalized,
            bytes_freed: artifact.size_bytes,
            sha256: artifact.sha256.clone(),
            dry_run: true,
        });
    }

    // Re-read both authorities immediately before recording and deleting. This
    // narrows the race window with another timeline writer or render launcher.
    let mut latest_compositions = compositions.to_vec();
    merge_compositions(&mut latest_compositions, reload_compositions()?);
    let latest_render_state = super::code_artifacts_scanner::discover_render_locks(roots)?;
    if !latest_render_state.verified {
        return Err("Les baux de rendu ne peuvent plus être vérifiés; purge annulée.".to_owned());
    }
    if local_render_active || !latest_render_state.lock_files.is_empty() {
        return Err("Un calcul ou un bail de rendu est actif; purge annulée.".to_owned());
    }
    verify_live_state()?;

    let latest_snapshot = scan_project_code_artifacts_at(
        roots,
        project_title,
        &latest_compositions,
        timeline_verified,
        local_render_active,
        latest_render_state,
    )?;
    let artifact = latest_snapshot
        .artifacts
        .iter()
        .find(|artifact| artifact.relative_project_path == normalized)
        .ok_or_else(|| format!("Artefact absent du scan final : {normalized}"))?;
    validate_purge_snapshot(&latest_snapshot, artifact)?;
    let target = resolve_allowed_target(roots, artifact)?;
    verify_target_fingerprint(artifact, &target)?;
    verify_expected_fingerprint(artifact)?;
    if artifact.is_directory
        && super::code_artifacts_scanner::directory_contains_source_recipe(&target)?
    {
        return Err(
            "Le dossier contient des recettes de sources protégées; purge annulée.".to_owned(),
        );
    }

    let bytes = artifact.size_bytes;
    let sha256 = artifact.sha256.clone();
    let relative_path = artifact.relative_project_path.clone();
    let reason = if relative_path.contains("preview") || relative_path.contains("pixi-preview") {
        "superseded_intermediate_preview"
    } else {
        "orphan_or_staging_cleanup"
    };
    append_lifecycle_event(
        roots,
        ArtifactLifecycleEvent {
            event_id: event_id("purge"),
            timestamp_ms: now_ms(),
            action: ArtifactLifecycleAction::PurgeStarted,
            relative_path: relative_path.clone(),
            bytes_freed: 0,
            sha256: sha256.clone(),
            reason: reason.to_owned(),
            operator: normalize_operator(operator),
            creative_role,
        },
    )?;

    let target = match (|| -> Result<PathBuf, String> {
        let target = resolve_allowed_target(roots, artifact)?;
        verify_target_fingerprint(artifact, &target)?;
        verify_expected_fingerprint(artifact)?;
        verify_live_state()?;
        if artifact.is_directory
            && super::code_artifacts_scanner::directory_contains_source_recipe(&target)?
        {
            return Err(
                "Le dossier contient des recettes de sources protégées; purge annulée.".to_owned(),
            );
        }
        Ok(target)
    })() {
        Ok(target) => target,
        Err(error) => {
            let _ = append_lifecycle_event(
                roots,
                ArtifactLifecycleEvent {
                    event_id: event_id("purge-failed"),
                    timestamp_ms: now_ms(),
                    action: ArtifactLifecycleAction::PurgeFailed,
                    relative_path: relative_path.clone(),
                    bytes_freed: 0,
                    sha256: sha256.clone(),
                    reason: error.clone(),
                    operator: normalize_operator(operator),
                    creative_role,
                },
            );
            return Err(error);
        }
    };

    let removal = if artifact.is_directory {
        fs::remove_dir_all(&target)
    } else {
        fs::remove_file(&target)
    };
    if let Err(error) = removal {
        let _ = append_lifecycle_event(
            roots,
            ArtifactLifecycleEvent {
                event_id: event_id("purge-failed"),
                timestamp_ms: now_ms(),
                action: ArtifactLifecycleAction::PurgeFailed,
                relative_path: relative_path.clone(),
                bytes_freed: 0,
                sha256: sha256.clone(),
                reason: error.to_string(),
                operator: normalize_operator(operator),
                creative_role,
            },
        );
        return Err(format!(
            "Suppression impossible pour {relative_path} : {error}"
        ));
    }

    if let Err(error) = append_lifecycle_event(
        roots,
        ArtifactLifecycleEvent {
            event_id: event_id("purged"),
            timestamp_ms: now_ms(),
            action: ArtifactLifecycleAction::DirectPurge,
            relative_path: relative_path.clone(),
            bytes_freed: bytes,
            sha256: sha256.clone(),
            reason: reason.to_owned(),
            operator: normalize_operator(operator),
            creative_role,
        },
    ) {
        return Err(format!(
            "Le fichier {relative_path} a été supprimé, mais l’événement de fin n’a pas été écrit : {error}. L’événement PurgeStarted reste à rapprocher dans lifecycle-index.json."
        ));
    }
    Ok(ArtifactPurgeOutcome {
        relative_path,
        bytes_freed: bytes,
        sha256,
        dry_run: false,
    })
}

fn validate_purge_snapshot(
    snapshot: &ProjectCodeArtifactsSnapshot,
    artifact: &ScannedProjectArtifact,
) -> Result<(), String> {
    if !snapshot.timeline_verified {
        return Err("Les chronologies ne sont pas vérifiées; suppression bloquée.".to_owned());
    }
    if !snapshot.render_state_verified {
        return Err("Les baux de rendu ne sont pas vérifiés; suppression bloquée.".to_owned());
    }
    if !snapshot.render_lock_files.is_empty() {
        return Err("Un bail de rendu actif bloque la suppression.".to_owned());
    }
    if !artifact.timeline_usages.is_empty() {
        let first = &artifact.timeline_usages[0];
        return Err(format!(
            "Fichier utilisé sur {} à {} dans « {} ».",
            first.track_name,
            format_timecode(first.time_us),
            first.chronology_name
        ));
    }
    if !artifact.purgeable {
        return Err(artifact
            .purge_block_reason
            .clone()
            .unwrap_or_else(|| "Cet artefact ne peut pas être purgé.".to_owned()));
    }
    Ok(())
}

fn resolve_allowed_target(
    roots: &ProjectArtifactRoots,
    artifact: &ScannedProjectArtifact,
) -> Result<PathBuf, String> {
    let relative = normalize_relative_path(&artifact.relative_project_path)?;
    let (base, suffix) = if let Some(suffix) = relative.strip_prefix("production/") {
        (
            roots
                .production_directory
                .as_ref()
                .ok_or("Dossier production absent.")?,
            suffix,
        )
    } else if let Some(suffix) = relative.strip_prefix(&format!("medias/{}/", roots.folder_id)) {
        if !suffix.split('/').any(|part| part == ".staging") {
            return Err(
                "Seuls les dossiers .staging du hub Médias peuvent être purgés.".to_owned(),
            );
        }
        (
            roots
                .media_directory
                .as_ref()
                .ok_or("Dossier média absent.")?,
            suffix,
        )
    } else if let Some(suffix) = relative.strip_prefix("work/") {
        let path = Path::new(suffix);
        if path.components().count() != 1 {
            return Err("La purge de work/ est limitée aux dossiers racine du projet.".to_owned());
        }
        (
            roots
                .work_directory
                .as_ref()
                .ok_or("Dossier work/ absent.")?,
            suffix,
        )
    } else if let Some(suffix) = relative.strip_prefix(".cache/motion/") {
        (
            roots
                .motion_cache_directory
                .as_ref()
                .ok_or("Cache motion absent.")?,
            suffix,
        )
    } else if let Some(suffix) = relative.strip_prefix("compositions/") {
        if !suffix.contains("/.cache/spans/") {
            return Err("Seuls les segments d’export d’un montage peuvent être purgés.".to_owned());
        }
        (
            roots
                .compositions_directory
                .as_ref()
                .ok_or("Dossier des montages absent.")?,
            suffix,
        )
    } else {
        return Err("La purge est hors des emplacements projet autorisés.".to_owned());
    };
    let target = base.join(suffix);
    verify_regular_path_under(base, &target, artifact.is_directory)?;
    Ok(target)
}

fn verify_regular_path_under(root: &Path, target: &Path, is_directory: bool) -> Result<(), String> {
    let canonical_root = root
        .canonicalize()
        .map_err(|error| format!("Racine de purge illisible : {error}"))?;
    let target_metadata = fs::symlink_metadata(target)
        .map_err(|error| format!("Artefact absent ou illisible : {error}"))?;
    if target_metadata.file_type().is_symlink()
        || (is_directory && !target_metadata.is_dir())
        || (!is_directory && !target_metadata.is_file())
    {
        return Err("La cible de purge n’est plus un fichier ou dossier ordinaire.".to_owned());
    }
    let canonical_target = target
        .canonicalize()
        .map_err(|error| format!("Cible de purge illisible : {error}"))?;
    if !canonical_target.starts_with(&canonical_root) {
        return Err("La cible de purge sort de sa racine autorisée.".to_owned());
    }
    let mut current = target.parent();
    while let Some(path) = current {
        if path == root {
            break;
        }
        let metadata = fs::symlink_metadata(path)
            .map_err(|error| format!("Chemin de purge illisible : {error}"))?;
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err(
                "Un lien symbolique ou un composant non-dossier bloque la purge.".to_owned(),
            );
        }
        current = path.parent();
    }
    Ok(())
}

fn verify_target_fingerprint(
    artifact: &ScannedProjectArtifact,
    target: &Path,
) -> Result<(), String> {
    let (bytes, modified_ms, sha256) =
        super::code_artifacts_scanner::file_fingerprint(target, artifact.is_directory)?;
    if bytes != artifact.size_bytes || modified_ms != artifact.modified_ms {
        return Err(
            "L’artefact a changé depuis le scan; actualisez la liste avant la purge.".to_owned(),
        );
    }
    if artifact
        .sha256
        .as_ref()
        .is_some_and(|expected| sha256.as_ref() != Some(expected))
    {
        return Err("L’empreinte de l’artefact a changé; purge annulée.".to_owned());
    }
    Ok(())
}

fn append_lifecycle_event(
    roots: &ProjectArtifactRoots,
    event: ArtifactLifecycleEvent,
) -> Result<(), String> {
    let production = ensure_lifecycle_directory(roots)?;
    let index_path = production.join("lifecycle-index.json");
    let lock_path = production.join(".lifecycle-index.lock");
    let _lock = LifecycleLock::acquire(lock_path)?;
    let mut index = read_lifecycle_index_at(&index_path)?;
    index.version = 1;
    index.events.push(event);
    let bytes = serde_json::to_vec_pretty(&index)
        .map_err(|error| format!("Impossible d’encoder lifecycle-index.json : {error}"))?;
    atomic_replace(&index_path, &bytes)
}

fn ensure_lifecycle_directory(roots: &ProjectArtifactRoots) -> Result<PathBuf, String> {
    let project_metadata = fs::symlink_metadata(&roots.project_directory)
        .map_err(|error| format!("Dossier projet illisible avant journalisation : {error}"))?;
    if project_metadata.file_type().is_symlink() || !project_metadata.is_dir() {
        return Err("Le dossier projet n’est pas un dossier ordinaire.".to_owned());
    }
    let production = roots.project_directory.join("production");
    match fs::symlink_metadata(&production) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
            return Err("Le dossier production doit être un dossier ordinaire.".to_owned());
        }
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            fs::create_dir(&production).map_err(|error| {
                format!("Impossible de créer production/ pour le journal : {error}")
            })?;
        }
        Err(error) => return Err(format!("Dossier production illisible : {error}")),
    }
    let canonical_project = roots
        .project_directory
        .canonicalize()
        .map_err(|error| format!("Dossier projet illisible : {error}"))?;
    let canonical_production = production
        .canonicalize()
        .map_err(|error| format!("Dossier production illisible : {error}"))?;
    if !canonical_production.starts_with(canonical_project) {
        return Err("Le journal de cycle de vie sort du projet.".to_owned());
    }
    Ok(canonical_production)
}

struct LifecycleLock(PathBuf);

impl LifecycleLock {
    fn acquire(path: PathBuf) -> Result<Self, String> {
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|error| {
                if error.kind() == std::io::ErrorKind::AlreadyExists {
                    "Une autre opération met à jour lifecycle-index.json; réessayez après son achèvement.".to_owned()
                } else {
                    format!("Impossible de verrouiller lifecycle-index.json : {error}")
                }
            })?;
        Ok(Self(path))
    }
}

impl Drop for LifecycleLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn atomic_replace(path: &Path, contents: &[u8]) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or("Le journal n’a pas de dossier parent.")?;
    let mut temporary = None;
    for attempt in 0..8 {
        let candidate = parent.join(format!(
            "lifecycle-index.{}.{}.{}.tmp",
            std::process::id(),
            now_ms(),
            attempt
        ));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(mut file) => {
                file.write_all(contents)
                    .and_then(|()| file.sync_all())
                    .map_err(|error| {
                        format!("Écriture temporaire du journal impossible : {error}")
                    })?;
                temporary = Some(candidate);
                break;
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => {
                return Err(format!(
                    "Création temporaire du journal impossible : {error}"
                ));
            }
        }
    }
    let temporary = temporary.ok_or("Impossible de réserver un fichier temporaire de journal.")?;
    if let Err(error) = fs::rename(&temporary, path) {
        let _ = fs::remove_file(&temporary);
        return Err(format!(
            "Remplacement atomique du journal impossible : {error}"
        ));
    }
    Ok(())
}

fn normalize_relative_path(value: &str) -> Result<String, String> {
    let value = value.trim().replace('\\', "/");
    if value.is_empty() || value.contains('\0') || value.starts_with('/') {
        return Err("Chemin d’artefact vide ou absolu interdit.".to_owned());
    }
    let path = Path::new(&value);
    if path.components().any(|component| {
        matches!(
            component,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        )
    }) {
        return Err("Le chemin d’artefact ne peut pas sortir de sa racine.".to_owned());
    }
    Ok(path
        .components()
        .filter_map(|component| match component {
            Component::Normal(part) => Some(part.to_string_lossy().into_owned()),
            Component::CurDir => None,
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/"))
}

fn merge_compositions(target: &mut Vec<Composition>, fresh: Vec<Composition>) {
    for composition in fresh {
        if let Some(existing) = target
            .iter_mut()
            .find(|existing| existing.composition_id == composition.composition_id)
        {
            *existing = composition;
        } else {
            target.push(composition);
        }
    }
}

fn normalize_operator(operator: &str) -> String {
    if operator == "agent_cli" {
        "agent_cli"
    } else {
        "user_ui"
    }
    .to_owned()
}

fn event_id(prefix: &str) -> String {
    format!("{prefix}-{}-{}", std::process::id(), now_ms())
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or_default()
}

fn format_timecode(time_us: i64) -> String {
    let milliseconds = time_us.max(0) / 1_000;
    let hours = milliseconds / 3_600_000;
    let minutes = (milliseconds / 60_000) % 60;
    let seconds = (milliseconds / 1_000) % 60;
    let fraction = milliseconds % 1_000;
    format!("{hours:02}:{minutes:02}:{seconds:02}.{fraction:03}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::{
        ArtifactLifecycleStatus, CompositionAsset, CompositionAssetKind,
        code_artifacts_scanner::{ProjectArtifactRoots, RenderLockState},
    };
    use serde_json::json;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_TEMP: AtomicU64 = AtomicU64::new(1);

    struct TempRoot(PathBuf);

    impl TempRoot {
        fn new() -> Self {
            let id = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir()
                .join(format!("track-artifacts-purge-{}-{id}", std::process::id()));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TempRoot {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn roots(root: &Path) -> ProjectArtifactRoots {
        let project_root = root.join("project");
        let project_directory = project_root.join("00000016");
        let production_directory = project_directory.join("production");
        let media_directory = root.join("medias/00000016");
        let work_directory = root.join("work");
        let motion_cache_directory = root.join(".cache/motion");
        for directory in [
            &project_root,
            &project_directory,
            &production_directory,
            &media_directory,
            &work_directory,
            &motion_cache_directory,
        ] {
            fs::create_dir_all(directory).unwrap();
        }
        ProjectArtifactRoots {
            project_id: "projet-test".to_owned(),
            folder_id: "00000016".to_owned(),
            repository_root: root.to_path_buf(),
            project_directory: project_directory.clone(),
            production_directory: Some(production_directory.clone()),
            media_directory: Some(media_directory),
            work_directory: Some(work_directory),
            motion_cache_directory: Some(motion_cache_directory),
            compositions_directory: None,
            lifecycle_index_path: production_directory.join("lifecycle-index.json"),
        }
    }

    #[test]
    fn live_purge_guard_rejects_dirty_saving_and_render_states() {
        let quiet = serde_json::json!({
            "sessions": [{"state": {
                "studio": {
                    "project_id": "projet-test",
                    "render_status": {"running": false}
                },
                "timeline": {
                    "loaded": true,
                    "loading": false,
                    "load_failed": false,
                    "dirty": false,
                    "saving": false,
                    "media_import_pending": false
                }
            }}]
        });
        validate_live_purge_state("projet-test", &quiet).unwrap();
        let mut null_render_status = quiet.clone();
        null_render_status["sessions"][0]["state"]["studio"]["render_status"] =
            serde_json::Value::Null;
        validate_live_purge_state("projet-test", &null_render_status).unwrap();
        assert!(validate_live_purge_state("projet-test", &json!({"sessions": []})).is_err());
        let mut other_project = quiet.clone();
        other_project["sessions"][0]["state"]["studio"]["project_id"] = json!("autre-projet");
        assert!(validate_live_purge_state("projet-test", &other_project).is_err());
        let mut missing_render_state = quiet.clone();
        missing_render_state["sessions"][0]["state"]["studio"]
            .as_object_mut()
            .unwrap()
            .remove("render_status");
        assert!(validate_live_purge_state("projet-test", &missing_render_state).is_err());
        let mut malformed_render_state = quiet.clone();
        malformed_render_state["sessions"][0]["state"]["studio"]["render_status"]["running"] =
            serde_json::Value::Null;
        assert!(validate_live_purge_state("projet-test", &malformed_render_state).is_err());
        let mut missing_project = quiet.clone();
        missing_project["sessions"][0]["state"]
            .as_object_mut()
            .unwrap()
            .remove("studio");
        assert!(validate_live_purge_state("projet-test", &missing_project).is_err());
        for pointer in [
            "/sessions/0/state/timeline/dirty",
            "/sessions/0/state/timeline/saving",
            "/sessions/0/state/timeline/loading",
            "/sessions/0/state/timeline/media_import_pending",
            "/sessions/0/state/studio/render_status/running",
        ] {
            let mut blocked = quiet.clone();
            *blocked.pointer_mut(pointer).unwrap() = serde_json::Value::Bool(true);
            assert!(
                validate_live_purge_state("projet-test", &blocked).is_err(),
                "{pointer}"
            );
        }
        let mut incomplete = quiet.clone();
        incomplete["sessions"][0]["state"]["timeline"]
            .as_object_mut()
            .unwrap()
            .remove("saving");
        assert!(validate_live_purge_state("projet-test", &incomplete).is_err());
    }

    #[test]
    fn purge_rechecks_live_state_before_deleting() {
        let temp = TempRoot::new();
        let roots = roots(&temp.0);
        let target = roots
            .production_directory
            .as_ref()
            .unwrap()
            .join("pixi-preview/renders/scene-240p.mp4");
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(&target, b"preview").unwrap();
        let result = delete_artifact_direct_at(
            &roots,
            "production/pixi-preview/renders/scene-240p.mp4",
            "Projet test",
            &[],
            true,
            false,
            "agent_cli",
            Some(ArtifactCreativeRole::DiscardedDraft),
            false,
            RenderLockState {
                verified: true,
                ..Default::default()
            },
            || Ok(Vec::new()),
            || Err("La timeline vient de devenir sale.".to_owned()),
            |_| Ok(()),
        );
        assert!(result.unwrap_err().contains("timeline"));
        assert!(target.exists());
    }

    #[test]
    fn purge_rechecks_expected_fingerprint_after_journaling() {
        use std::cell::Cell;

        let temp = TempRoot::new();
        let roots = roots(&temp.0);
        let target = roots
            .production_directory
            .as_ref()
            .unwrap()
            .join("pixi-preview/renders/scene-240p.mp4");
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(&target, b"preview").unwrap();
        let checks = Cell::new(0usize);
        let error = delete_artifact_direct_at(
            &roots,
            "production/pixi-preview/renders/scene-240p.mp4",
            "Projet test",
            &[],
            true,
            false,
            "agent_cli",
            Some(ArtifactCreativeRole::DiscardedDraft),
            false,
            RenderLockState {
                verified: true,
                ..Default::default()
            },
            || Ok(Vec::new()),
            || Ok(()),
            |_| {
                checks.set(checks.get() + 1);
                if checks.get() == 2 {
                    Err("L’empreinte attendue a changé après le journal.".to_owned())
                } else {
                    Ok(())
                }
            },
        )
        .unwrap_err();

        assert_eq!(checks.get(), 2);
        assert!(error.contains("empreinte attendue"));
        assert!(target.exists());
        let index = read_lifecycle_index(&roots).unwrap();
        assert!(
            index
                .events
                .iter()
                .any(|event| { matches!(event.action, ArtifactLifecycleAction::PurgeStarted) })
        );
        assert!(index.events.iter().any(|event| {
            matches!(event.action, ArtifactLifecycleAction::PurgeFailed)
                && event.reason.contains("empreinte attendue")
        }));
    }

    #[test]
    fn active_timeline_blocks_direct_delete_and_leaves_the_file_intact() {
        let temp = TempRoot::new();
        let roots = roots(&temp.0);
        let target = roots
            .production_directory
            .as_ref()
            .unwrap()
            .join("pixi-preview/renders/scene-240p.mp4");
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(&target, b"preview").unwrap();
        let mut composition = Composition::blank("projet-test", "Chronologie 01");
        composition.assets.push(CompositionAsset {
            asset_id: "asset-preview".to_owned(),
            kind: CompositionAssetKind::Video,
            name: "scene-240p.mp4".to_owned(),
            path: target.to_string_lossy().into_owned(),
            sha256: String::new(),
            duration_us: 1_000_000,
            width: 426,
            height: 240,
            fps_num: 25,
            fps_den: 1,
            waveform_path: None,
            source_path: None,
        });
        composition
            .video_clips
            .push(crate::editing_studio::VideoClip {
                clip_id: "clip-preview".to_owned(),
                asset_id: "asset-preview".to_owned(),
                track_id: "track-v2".to_owned(),
                start_us: 74_200_000,
                source_in_us: 0,
                duration_us: 1_000_000,
            });
        let result = delete_artifact_direct_at(
            &roots,
            "production/pixi-preview/renders/scene-240p.mp4",
            "Projet test",
            &[],
            true,
            false,
            "user_ui",
            None,
            false,
            RenderLockState {
                verified: true,
                ..Default::default()
            },
            || Ok(vec![composition]),
            || Ok(()),
            |_| Ok(()),
        );
        let error = result.unwrap_err();
        assert!(
            error.contains("Chronologie 01"),
            "Unexpected purge error: {error}"
        );
        assert!(target.exists());
    }

    #[test]
    fn successful_purge_records_intent_and_completion() {
        let temp = TempRoot::new();
        let roots = roots(&temp.0);
        let target = roots
            .production_directory
            .as_ref()
            .unwrap()
            .join("pixi-preview/renders/scene-240p.mp4");
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(&target, b"preview").unwrap();
        let snapshot = super::super::code_artifacts_scanner::scan_project_code_artifacts_at(
            &roots,
            "Projet test",
            &[],
            true,
            false,
            RenderLockState {
                verified: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(
            snapshot
                .artifacts
                .iter()
                .any(|artifact| artifact.relative_project_path
                    == "production/pixi-preview/renders/scene-240p.mp4"),
            "Scanned paths: {:?}",
            snapshot
                .artifacts
                .iter()
                .map(|artifact| artifact.relative_project_path.as_str())
                .collect::<Vec<_>>()
        );
        let result = delete_artifact_direct_at(
            &roots,
            "production/pixi-preview/renders/scene-240p.mp4",
            "Projet test",
            &[],
            true,
            false,
            "agent_cli",
            Some(ArtifactCreativeRole::DiscardedDraft),
            false,
            RenderLockState {
                verified: true,
                ..Default::default()
            },
            || Ok(Vec::new()),
            || Ok(()),
            |_| Ok(()),
        )
        .unwrap();
        assert!(!target.exists());
        assert_eq!(result.bytes_freed, 7);
        let index = read_lifecycle_index(&roots).unwrap();
        assert!(
            index
                .events
                .iter()
                .any(|event| event.action == ArtifactLifecycleAction::PurgeStarted)
        );
        assert!(
            index
                .events
                .iter()
                .any(|event| event.action == ArtifactLifecycleAction::DirectPurge)
        );
        assert!(
            index
                .events
                .iter()
                .filter(|event| {
                    matches!(
                        event.action,
                        ArtifactLifecycleAction::PurgeStarted
                            | ArtifactLifecycleAction::DirectPurge
                    )
                })
                .all(|event| event.creative_role == Some(ArtifactCreativeRole::DiscardedDraft))
        );
    }

    #[test]
    fn directory_purge_refuses_nested_source_recipes() {
        let temp = TempRoot::new();
        let roots = roots(&temp.0);
        for (target, relative_path) in [
            (
                roots
                    .production_directory
                    .as_ref()
                    .unwrap()
                    .join("design-frames"),
                "production/design-frames",
            ),
            (
                roots
                    .work_directory
                    .as_ref()
                    .unwrap()
                    .join("projet-test-render"),
                "work/projet-test-render",
            ),
        ] {
            let recipe = target.join("nested/recipe.mjs");
            fs::create_dir_all(recipe.parent().unwrap()).unwrap();
            fs::write(&recipe, b"export const fixture = true;").unwrap();
            let snapshot = super::super::code_artifacts_scanner::scan_project_code_artifacts_at(
                &roots,
                "Projet test",
                &[],
                true,
                false,
                RenderLockState {
                    verified: true,
                    ..Default::default()
                },
            )
            .unwrap();
            let artifact = snapshot
                .artifacts
                .iter()
                .find(|artifact| artifact.relative_project_path == relative_path)
                .unwrap();
            assert!(!artifact.purgeable);
            assert!(
                artifact
                    .purge_block_reason
                    .as_deref()
                    .unwrap()
                    .contains("recettes")
            );

            let error = delete_artifact_direct_at(
                &roots,
                relative_path,
                "Projet test",
                &[],
                true,
                false,
                "agent_cli",
                Some(ArtifactCreativeRole::DiscardedDraft),
                false,
                RenderLockState {
                    verified: true,
                    ..Default::default()
                },
                || Ok(Vec::new()),
                || Ok(()),
                |_| Ok(()),
            )
            .unwrap_err();
            assert!(error.contains("recettes de sources"));
            assert!(recipe.exists());
        }
    }

    #[test]
    fn verified_staging_directory_without_source_recipes_can_be_purged() {
        let temp = TempRoot::new();
        let roots = roots(&temp.0);
        let target = roots
            .production_directory
            .as_ref()
            .unwrap()
            .join("source-frames/frame.png");
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(&target, b"frame").unwrap();
        let result = delete_artifact_direct_at(
            &roots,
            "production/source-frames",
            "Projet test",
            &[],
            true,
            false,
            "agent_cli",
            Some(ArtifactCreativeRole::DiscardedDraft),
            false,
            RenderLockState {
                verified: true,
                ..Default::default()
            },
            || Ok(Vec::new()),
            || Ok(()),
            |_| Ok(()),
        )
        .unwrap();
        assert_eq!(result.bytes_freed, 5);
        assert!(!target.parent().unwrap().exists());
    }

    #[test]
    fn generated_media_and_code_sources_are_not_purgeable() {
        assert!(
            !ArtifactLifecycleStatus::ProtectedProjectFile {
                reason: "protected".to_owned(),
            }
            .is_purge_candidate()
        );
        assert!(
            !ArtifactLifecycleStatus::SourceRecipe {
                engine: "pixijs".to_owned(),
            }
            .is_purge_candidate()
        );
    }
}
