use std::path::{Component, Path};
#[cfg(test)]
use std::{fs, path::PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{MAX_REQUEST_BYTES, print_json, read_json};
use crate::agent_runtime::contract::validate_id;
use crate::editing_studio::{
    ArtifactCreativeRole, Composition, ProjectArtifactRoots, ProjectCodeArtifactsSnapshot,
    RenderLockState, StudioStore, classify_project_artifact_at, delete_artifact_direct_at,
    discover_render_locks, project_title_from_info, scan_project_code_artifacts_at,
    verify_live_project_quiet,
};
#[cfg(test)]
use crate::editing_studio::{ArtifactLifecycleAction, read_lifecycle_index};

const OPERATOR: &str = "agent_cli";
#[cfg(test)]
const PREVIEW_PATH: &str = "production/pixi-preview/renders/scene-240p.mp4";

pub const COMMANDS: &[&str] = &[
    "editing-studio code-artefacts scan <project-id>",
    "editing-studio code-artefacts classify <request.json>",
    "editing-studio code-artefacts purge <request.json> --confirm",
];

pub fn capabilities() -> Value {
    json!({
        "schema_version": 1,
        "commands": COMMANDS,
        "operator": OPERATOR,
        "scan": {
            "command": "editing-studio code-artefacts scan <project-id>",
            "read_only": true,
            "requires_active_project": true,
            "includes": ["artifacts", "creative_role", "lifecycle_status", "purgeable", "sha256", "size_bytes", "render_locks", "warnings"]
        },
        "classify": {
            "command": "editing-studio code-artefacts classify <request.json>",
            "read_only": false,
            "request_fields": ["project_id", "relative_path", "creative_role"],
            "creative_role_values": ["a_roll", "b_roll", "typography", "audio_narration", "tooling_utility", "template_reusable", "discarded_draft"],
            "requires_verified_timeline": true,
            "journals_role": true
        },
        "purge": {
            "command": "editing-studio code-artefacts purge <request.json> --confirm",
            "read_only": false,
            "requires_literal_confirmation_flag": "--confirm",
            "request_fields": ["project_id", "relative_path", "creative_role"],
            "optional_fingerprint_fields": ["expected_sha256", "expected_size_bytes"],
            "relative_path": "project-relative with / separators; absolute paths, backslashes and . or .. components are rejected",
            "expected_sha256": "64 lowercase hexadecimal characters when supplied",
            "requires_verified_timeline": true,
            "requires_verified_empty_render_locks": true,
            "requires_fresh_live_desktop_state": true,
            "refuses_active_timeline_artifacts": true,
            "refuses_live_dirty_saving_loading_failed_or_importing_timeline": true,
            "refuses_live_render": true,
            "fails_closed_on_unverifiable_state": true,
            "rechecks_fingerprint_immediately_before_delete": true,
            "journals_intent_success_failure_and_role": true,
            "protected": ["medias/<folderId>/01_sources", "validated medias/<folderId>/02_generations", "recognized source recipe files"]
        }
    })
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ClassifyRequest {
    project_id: String,
    relative_path: String,
    creative_role: ArtifactCreativeRole,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct PurgeRequest {
    project_id: String,
    relative_path: String,
    creative_role: ArtifactCreativeRole,
    #[serde(default)]
    expected_sha256: Option<String>,
    #[serde(default)]
    expected_size_bytes: Option<u64>,
}

pub fn scan(project_id: &str) -> Result<(), String> {
    validate_request(project_id, None, None)?;
    let roots = ProjectArtifactRoots::for_project_id(project_id)?;
    let store = StudioStore::open()?;
    store.active_project(&roots.project_id)?;
    let project_title = project_title_from_info(&roots);
    let (compositions, timeline_verified, warning) = load_compositions(&store, &roots.project_id);
    let mut snapshot = scan_project_code_artifacts_at(
        &roots,
        &project_title,
        &compositions,
        timeline_verified,
        false,
        discover_render_locks(&roots)?,
    )?;
    if let Some(warning) = warning {
        snapshot.warnings.push(warning);
    }
    print_json(&scan_response(snapshot)?)
}

pub fn classify(request_path: &str) -> Result<(), String> {
    let request: ClassifyRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    validate_request(&request.project_id, Some(&request.relative_path), None)?;
    let roots = ProjectArtifactRoots::for_project_id(&request.project_id)?;
    let store = StudioStore::open()?;
    store.active_project(&roots.project_id)?;
    let compositions = store.list_compositions(&roots.project_id)?;
    let project_title = project_title_from_info(&roots);
    print_json(&classify_at(
        &roots,
        &project_title,
        &compositions,
        true,
        &request,
    )?)
}

pub fn purge(request_path: &str, confirm: bool) -> Result<(), String> {
    if !confirm {
        return Err("Ajoutez --confirm après le fichier de requête pour autoriser la suppression.".to_owned());
    }
    let request: PurgeRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    validate_request(
        &request.project_id,
        Some(&request.relative_path),
        request.expected_sha256.as_deref(),
    )?;
    let roots = ProjectArtifactRoots::for_project_id(&request.project_id)?;
    let store = StudioStore::open()?;
    store.active_project(&roots.project_id)?;
    let compositions = store.list_compositions(&roots.project_id)?;
    let project_title = project_title_from_info(&roots);
    verify_live_project_quiet(&roots.project_id)?;
    print_json(&purge_at(
        &roots,
        &project_title,
        &compositions,
        true,
        false,
        discover_render_locks(&roots)?,
        &request,
        true,
        || store.list_compositions(&roots.project_id),
        || verify_live_project_quiet(&roots.project_id),
        |artifact| verify_expected_fingerprint(artifact, &request),
    )?)
}

fn load_compositions(
    store: &StudioStore,
    project_id: &str,
) -> (Vec<Composition>, bool, Option<String>) {
    match store.list_compositions(project_id) {
        Ok(compositions) => (compositions, true, None),
        Err(error) => (
            Vec::new(),
            false,
            Some(format!("Chronologies Desktop non vérifiées : {error}")),
        ),
    }
}

fn scan_response(snapshot: ProjectCodeArtifactsSnapshot) -> Result<Value, String> {
    let mut response = serde_json::to_value(snapshot).map_err(|error| error.to_string())?;
    response["read_only"] = Value::Bool(true);
    Ok(response)
}

fn classify_at(
    roots: &ProjectArtifactRoots,
    project_title: &str,
    compositions: &[Composition],
    timeline_verified: bool,
    request: &ClassifyRequest,
) -> Result<Value, String> {
    classify_project_artifact_at(
        roots,
        &request.relative_path,
        request.creative_role,
        OPERATOR,
        compositions,
        timeline_verified,
        project_title,
    )?;
    let snapshot = scan_project_code_artifacts_at(
        roots,
        project_title,
        compositions,
        timeline_verified,
        false,
        discover_render_locks(roots)?,
    )?;
    let artifact = snapshot
        .artifacts
        .iter()
        .find(|artifact| artifact.relative_project_path == request.relative_path)
        .ok_or("Artefact absent du scan après classification.")?;
    Ok(json!({
        "read_only": false,
        "project_id": roots.project_id,
        "relative_path": artifact.relative_project_path,
        "creative_role": artifact.creative_role,
        "lifecycle_status": artifact.status,
        "operator": OPERATOR,
    }))
}

#[allow(clippy::too_many_arguments)]
fn purge_at<F, G, H>(
    roots: &ProjectArtifactRoots,
    project_title: &str,
    compositions: &[Composition],
    timeline_verified: bool,
    local_render_active: bool,
    render_state: RenderLockState,
    request: &PurgeRequest,
    confirm: bool,
    reload_compositions: F,
    verify_live_state: G,
    verify_expected_fingerprint_check: H,
) -> Result<Value, String>
where
    F: FnOnce() -> Result<Vec<Composition>, String>,
    G: Fn() -> Result<(), String>,
    H: Fn(&crate::editing_studio::ScannedProjectArtifact) -> Result<(), String>,
{
    if !confirm {
        return Err("--confirm est obligatoire pour la purge.".to_owned());
    }
    if !timeline_verified {
        return Err("Les chronologies ne sont pas vérifiées; purge bloquée.".to_owned());
    }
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
        .find(|artifact| artifact.relative_project_path == request.relative_path)
        .ok_or_else(|| format!("Artefact absent du scan courant : {}", request.relative_path))?;
    verify_expected_fingerprint(artifact, request)?;
    let outcome = delete_artifact_direct_at(
        roots,
        &request.relative_path,
        project_title,
        compositions,
        timeline_verified,
        local_render_active,
        OPERATOR,
        Some(request.creative_role),
        false,
        render_state,
        reload_compositions,
        verify_live_state,
        verify_expected_fingerprint_check,
    )?;
    Ok(json!({
        "read_only": false,
        "confirmed": true,
        "project_id": roots.project_id,
        "outcome": outcome,
        "creative_role": request.creative_role,
        "operator": OPERATOR,
    }))
}

fn verify_expected_fingerprint(
    artifact: &crate::editing_studio::ScannedProjectArtifact,
    request: &PurgeRequest,
) -> Result<(), String> {
    if let Some(expected) = &request.expected_sha256
        && artifact.sha256.as_deref() != Some(expected.as_str()) {
            return Err("L’empreinte SHA-256 attendue ne correspond plus à l’artefact.".to_owned());
        }
    if request.expected_size_bytes.is_some_and(|expected| expected != artifact.size_bytes) {
        return Err("La taille attendue ne correspond plus à l’artefact.".to_owned());
    }
    Ok(())
}

fn validate_request(
    project_id: &str,
    relative_path: Option<&str>,
    expected_sha256: Option<&str>,
) -> Result<(), String> {
    validate_id(project_id, "project_id")?;
    if let Some(relative_path) = relative_path {
        validate_relative_path(relative_path)?;
    }
    if expected_sha256.is_some_and(|hash| {
        hash.len() != 64 || !hash.bytes().all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
    }) {
        return Err("expected_sha256 doit contenir 64 caractères hexadécimaux minuscules.".to_owned());
    }
    Ok(())
}

fn validate_relative_path(relative_path: &str) -> Result<(), String> {
    if relative_path.is_empty()
        || relative_path.len() > 1024
        || relative_path.contains('\\')
        || relative_path.contains('\0')
        || relative_path.ends_with('/')
    {
        return Err("relative_path doit être un chemin relatif court avec des séparateurs /.".to_owned());
    }
    let path = Path::new(relative_path);
    if path.is_absolute()
        || path.components().any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err("relative_path ne peut pas être absolu ni contenir . ou ..".to_owned());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_TEMP: AtomicU64 = AtomicU64::new(1);

    struct TempRoot(PathBuf);

    impl TempRoot {
        fn new() -> Self {
            let id = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "track-code-artefacts-cli-{}-{id}",
                std::process::id()
            ));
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
            project_directory,
            production_directory: Some(production_directory.clone()),
            media_directory: Some(media_directory),
            work_directory: Some(work_directory),
            motion_cache_directory: Some(motion_cache_directory),
            compositions_directory: None,
            lifecycle_index_path: production_directory.join("lifecycle-index.json"),
        }
    }

    fn preview(roots: &ProjectArtifactRoots) -> PathBuf {
        let target = roots
            .production_directory
            .as_ref()
            .unwrap()
            .join(PREVIEW_PATH.strip_prefix("production/").unwrap());
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(&target, b"preview").unwrap();
        target
    }

    fn purge_request() -> PurgeRequest {
        PurgeRequest {
            project_id: "projet-test".to_owned(),
            relative_path: PREVIEW_PATH.to_owned(),
            creative_role: ArtifactCreativeRole::DiscardedDraft,
            expected_sha256: None,
            expected_size_bytes: None,
        }
    }

    fn verified_render_state() -> RenderLockState {
        RenderLockState {
            verified: true,
            ..Default::default()
        }
    }

    #[test]
    fn requests_are_strict_and_paths_are_project_relative() {
        let valid = json!({
            "project_id": "projet-test",
            "relative_path": PREVIEW_PATH,
            "creative_role": "discarded_draft"
        });
        let request: PurgeRequest = serde_json::from_value(valid.clone()).unwrap();
        validate_request(
            &request.project_id,
            Some(&request.relative_path),
            request.expected_sha256.as_deref(),
        )
        .unwrap();
        let mut unknown = valid.clone();
        unknown["confirm"] = json!(true);
        assert!(serde_json::from_value::<PurgeRequest>(unknown).is_err());
        assert!(serde_json::from_value::<PurgeRequest>(json!({
            "project_id": "projet-test",
            "relative_path": PREVIEW_PATH
        }))
        .is_err());
        for path in ["/tmp/file", "../file", "production/../file", "production\\file", "production/"] {
            assert!(validate_relative_path(path).is_err(), "{path}");
        }
    }

    #[test]
    fn scan_exposes_artifacts_without_mutating_the_project() {
        let temp = TempRoot::new();
        let roots = roots(&temp.0);
        preview(&roots);
        let snapshot = scan_project_code_artifacts_at(
            &roots,
            "Projet test",
            &[],
            true,
            false,
            verified_render_state(),
        )
        .unwrap();
        let response = scan_response(snapshot).unwrap();
        assert_eq!(response["read_only"], true);
        assert_eq!(response["timeline_verified"], true);
        assert!(response["artifacts"].as_array().unwrap().iter().any(|artifact| {
            artifact["relative_project_path"] == PREVIEW_PATH
        }));
    }

    #[test]
    fn classify_records_and_reloads_the_creative_role() {
        let temp = TempRoot::new();
        let roots = roots(&temp.0);
        preview(&roots);
        let response = classify_at(
            &roots,
            "Projet test",
            &[],
            true,
            &ClassifyRequest {
                project_id: roots.project_id.clone(),
                relative_path: PREVIEW_PATH.to_owned(),
                creative_role: ArtifactCreativeRole::BRoll,
            },
        )
        .unwrap();
        assert_eq!(response["creative_role"], "b_roll");
        assert_eq!(response["operator"], OPERATOR);
        let index = read_lifecycle_index(&roots).unwrap();
        assert!(index.events.iter().any(|event| {
            event.action == ArtifactLifecycleAction::RoleClassified
                && event.creative_role == Some(ArtifactCreativeRole::BRoll)
        }));
    }

    #[test]
    fn purge_requires_confirmation_and_fails_closed_on_unverified_state() {
        let temp = TempRoot::new();
        let roots = roots(&temp.0);
        let target = preview(&roots);
        let request = purge_request();
        let error = purge_at(
            &roots,
            "Projet test",
            &[],
            true,
            false,
            verified_render_state(),
            &request,
            false,
            || Ok(Vec::new()),
            || Ok(()),
            |artifact| verify_expected_fingerprint(artifact, &request),
        )
        .unwrap_err();
        assert!(error.contains("--confirm"));

        for (timeline_verified, render_state, live_error) in [
            (false, verified_render_state(), None),
            (
                true,
                RenderLockState {
                    verified: false,
                    ..Default::default()
                },
                None,
            ),
            (
                true,
                RenderLockState {
                    verified: true,
                    lock_files: vec![target.with_extension("lock")],
                    ..Default::default()
                },
                None,
            ),
            (true, verified_render_state(), Some("timeline sale")),
        ] {
            let error = purge_at(
                &roots,
                "Projet test",
                &[],
                timeline_verified,
                false,
                render_state,
                &request,
                true,
                || Ok(Vec::new()),
                || live_error.map_or(Ok(()), |error| Err(error.to_owned())),
                |artifact| verify_expected_fingerprint(artifact, &request),
            )
            .unwrap_err();
            assert!(!error.is_empty());
            assert!(target.exists());
        }
    }

    #[test]
    fn purge_deletes_only_the_confirmed_fingerprint_and_journals_its_role() {
        let temp = TempRoot::new();
        let roots = roots(&temp.0);
        let target = preview(&roots);
        let snapshot = scan_project_code_artifacts_at(
            &roots,
            "Projet test",
            &[],
            true,
            false,
            verified_render_state(),
        )
        .unwrap();
        let artifact = snapshot
            .artifacts
            .iter()
            .find(|artifact| artifact.relative_project_path == PREVIEW_PATH)
            .unwrap();
        assert!(artifact.purgeable);
        let mut request = purge_request();
        request.expected_sha256 = artifact.sha256.clone();
        request.expected_size_bytes = Some(artifact.size_bytes);
        let response = purge_at(
            &roots,
            "Projet test",
            &[],
            true,
            false,
            verified_render_state(),
            &request,
            true,
            || Ok(Vec::new()),
            || Ok(()),
            |artifact| verify_expected_fingerprint(artifact, &request),
        )
        .unwrap();
        assert_eq!(response["confirmed"], true);
        assert_eq!(response["outcome"]["bytes_freed"], 7);
        assert!(!target.exists());
        let index = read_lifecycle_index(&roots).unwrap();
        assert!(index.events.iter().filter(|event| {
            matches!(
                event.action,
                ArtifactLifecycleAction::PurgeStarted | ArtifactLifecycleAction::DirectPurge
            )
        }).all(|event| {
            event.creative_role == Some(ArtifactCreativeRole::DiscardedDraft)
                && event.operator == OPERATOR
        }));
    }

    #[test]
    fn purge_rechecks_the_expected_fingerprint_before_deleting() {
        let temp = TempRoot::new();
        let roots = roots(&temp.0);
        let target = preview(&roots);
        let snapshot = scan_project_code_artifacts_at(
            &roots,
            "Projet test",
            &[],
            true,
            false,
            verified_render_state(),
        )
        .unwrap();
        let artifact = snapshot
            .artifacts
            .iter()
            .find(|artifact| artifact.relative_project_path == PREVIEW_PATH)
            .unwrap();
        let mut request = purge_request();
        request.expected_sha256 = artifact.sha256.clone();
        request.expected_size_bytes = Some(artifact.size_bytes);

        let error = purge_at(
            &roots,
            "Projet test",
            &[],
            true,
            false,
            verified_render_state(),
            &request,
            true,
            || {
                fs::write(&target, b"changed").unwrap();
                Ok(Vec::new())
            },
            || Ok(()),
            |artifact| verify_expected_fingerprint(artifact, &request),
        )
        .unwrap_err();

        assert!(error.contains("empreinte SHA-256 attendue"));
        assert_eq!(fs::read(&target).unwrap(), b"changed");
        let index = read_lifecycle_index(&roots).unwrap();
        assert!(
            !index
                .events
                .iter()
                .any(|event| event.action == ArtifactLifecycleAction::PurgeStarted)
        );
    }
}
