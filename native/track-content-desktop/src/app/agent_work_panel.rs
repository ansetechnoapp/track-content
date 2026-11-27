//! Targeted control of the shared work panel from the agent runtime.
//!
//! The dock owns several read-mostly views. These commands only close a view,
//! drive the canonical Dossier tab, or open/close one media file that belongs
//! to the active project; they never write a dossier document, a media binary
//! or a composition.

use super::{ArtifactAction, Path, PathBuf, RightPanelTab, TrackContentApp, egui};
use crate::agent_runtime::contract::WorkPanelOperation;
use crate::storage::ArtifactRecord;

fn panel_tab(key: &str) -> Result<RightPanelTab, String> {
    Ok(match key {
        "terminal" => RightPanelTab::Terminal,
        "journal" => RightPanelTab::Journal,
        "ports" => RightPanelTab::Ports,
        "browser" => RightPanelTab::Browser,
        "artifact-preview" => RightPanelTab::ArtifactPreview,
        "media-viewer" => RightPanelTab::MediaViewer,
        "dossier" => RightPanelTab::Dossier,
        _ => return Err("Vue du panneau inconnue.".into()),
    })
}

fn active_project_folder_id(app: &TrackContentApp) -> Result<String, String> {
    let project = app
        .project_catalog
        .registry_projects
        .iter()
        .find(|project| project.project_id == app.shell.project_id && !project.archived)
        .ok_or_else(|| "Aucun projet actif non archivé n’est disponible.".to_owned())?;
    Ok(project.folder_id.clone())
}

fn select_document(app: &mut TrackContentApp, document: &str) -> Result<(), String> {
    let folder_id = active_project_folder_id(app)?;
    let Some(view) = app.dossier.view.as_ref() else {
        let error =
            "Ouvre d’abord le dossier du projet actif avant de sélectionner un document.".to_owned();
        app.dossier.error = Some(error.clone());
        return Err(error);
    };
    if view.summary.folder_id != folder_id {
        let error = "Le dossier ouvert n’appartient pas au projet actif.".to_owned();
        app.dossier.error = Some(error.clone());
        return Err(error);
    }
    if !view.has_document(document) {
        let error = format!("Le document {document} n’existe pas dans ce dossier.");
        app.dossier.error = Some(error.clone());
        return Err(error);
    }
    app.dossier.active_document = document.to_owned();
    app.dossier.error = None;
    app.dossier.conflict = None;
    app.dossier.reload_confirmation = false;
    Ok(())
}

/// True when `path` lives inside one of the project's canonical roots.
fn path_is_inside(path: &Path, roots: &[PathBuf]) -> bool {
    roots.iter().any(|root| path.starts_with(root))
}

fn canonical_media_candidate(raw: &str) -> Result<PathBuf, String> {
    let candidate = PathBuf::from(raw);
    if !candidate.is_absolute() {
        return Err("Le chemin média doit être absolu.".into());
    }
    candidate.canonicalize().map_err(|_| {
        "Le fichier média demandé est introuvable ou son chemin n’est pas résolvable.".to_owned()
    })
}

/// Canonical roots the active project owns: the media hub folder and the
/// canonical `project/<folderId>/` dossier.
fn project_media_roots(project_id: &str, folder_id: &str) -> Result<Vec<PathBuf>, String> {
    let paths = crate::project_media_paths::ProjectMediaPaths::for_project_id(project_id)?;
    if paths.folder_id != folder_id {
        return Err("Le dossier média enregistré ne correspond pas au projet actif.".into());
    }
    let mut roots = Vec::with_capacity(2);
    if let Some(directory) = paths.existing_project_directory()? {
        roots.push(directory);
    }
    let project_root = crate::project_root::discover_canonical_project_root()?;
    let directory = project_root
        .join(&paths.folder_id)
        .canonicalize()
        .map_err(|error| format!("Dossier canonique du projet illisible : {error}"))?;
    if !directory.starts_with(&project_root) || !directory.is_dir() {
        return Err("Le dossier canonique du projet sort du registre project/.".into());
    }
    roots.push(directory);
    Ok(roots)
}

fn same_file_path(left: &Path, right: &Path) -> bool {
    left == right
}

fn database_owns_media_path(project_id: &str, candidate: &Path) -> Result<bool, String> {
    let database = crate::storage::Database::open()?;
    let desktop_root = crate::desktop_data::local_root_os()
        .map(PathBuf::from)
        .map(|path| path.join("TrackContent").join("Desktop"));
    database_owns_media_path_in(&database, desktop_root.as_deref(), project_id, candidate)
}

fn database_owns_media_path_in(
    database: &crate::storage::Database,
    desktop_root: Option<&Path>,
    project_id: &str,
    candidate: &Path,
) -> Result<bool, String> {
    let Some(root) = desktop_root else {
        return Ok(false);
    };
    let owned_path = |storage_ref: &str| {
        crate::artifact_access::validate_path(root, storage_ref)
            .ok()
            .is_some_and(|path| same_file_path(&path, candidate))
    };
    for artifact in database.list_artifacts(project_id)? {
        if artifact.project_id == project_id && owned_path(&artifact.storage_ref) {
            return Ok(true);
        }
    }
    for (_, _, _, storage_ref) in database.list_project_media_assets(project_id)? {
        if owned_path(&storage_ref) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Resolves one media path and refuses anything outside the active project.
pub(super) fn project_media_path(
    project_id: &str,
    folder_id: &str,
    raw: &str,
) -> Result<PathBuf, String> {
    let canonical = canonical_media_candidate(raw)?;
    if !canonical.is_file() {
        return Err("Le chemin média ne désigne pas un fichier régulier.".into());
    }
    if !super::media_viewer_ui::media_viewer_supports_path(&canonical) {
        return Err("La visionneuse ne prend pas en charge ce type de média.".into());
    }
    let roots = project_media_roots(project_id, folder_id)?;
    if roots.is_empty() {
        return Err(
            "Le projet actif n’a ni dossier média ni dossier canonique vérifiable.".into(),
        );
    }
    if path_is_inside(&canonical, &roots) {
        return Ok(canonical);
    }
    if database_owns_media_path(project_id, &canonical)? {
        Ok(canonical)
    } else {
        Err(
            "Le média doit appartenir au projet actif : medias/<folderId>/, project/<folderId>/ ou un fichier Desktop enregistré pour ce projectId."
                .into(),
        )
    }
}

fn active_project_id(app: &TrackContentApp) -> Result<String, String> {
    app.project_catalog
        .registry_projects
        .iter()
        .find(|project| project.project_id == app.shell.project_id && !project.archived)
        .map(|project| project.project_id.clone())
        .ok_or_else(|| "Aucun projet actif non archivé n’est disponible.".to_owned())
}

fn artifact_preview_failure(app: &TrackContentApp) -> String {
    app.artifacts
        .job_status
        .as_ref()
        .and_then(|status| status.as_ref().err().cloned())
        .unwrap_or_else(|| "L’aperçu de l’artefact n’a pas pu démarrer.".to_owned())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ArtifactPreviewKind {
    Video,
    Image,
    Audio,
    Text,
}

fn artifact_extension(artifact: &ArtifactRecord) -> String {
    std::path::Path::new(&artifact.storage_ref)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}

fn artifact_preview_kind(artifact: &ArtifactRecord) -> Result<ArtifactPreviewKind, String> {
    let kind = artifact.kind.to_ascii_lowercase();
    let mime = artifact.mime_type.to_ascii_lowercase();
    let extension = artifact_extension(artifact);
    if kind == "video"
        || mime.starts_with("video/")
        || matches!(extension.as_str(), "mp4" | "webm" | "mov" | "mkv" | "avi")
    {
        return Ok(ArtifactPreviewKind::Video);
    }
    if kind == "image"
        || mime.starts_with("image/")
        || matches!(
            extension.as_str(),
            "png" | "jpg" | "jpeg" | "webp" | "bmp" | "gif" | "svg"
        )
    {
        return Ok(ArtifactPreviewKind::Image);
    }
    if kind == "audio"
        || mime.starts_with("audio/")
        || matches!(
            extension.as_str(),
            "wav" | "mp3" | "m4a" | "aac" | "flac" | "ogg" | "opus" | "wma"
        )
    {
        return Ok(ArtifactPreviewKind::Audio);
    }
    if mime.starts_with("text/")
        || mime == "application/json"
        || matches!(
            extension.as_str(),
            "json" | "txt" | "md" | "srt" | "vtt" | "csv"
        )
    {
        return Ok(ArtifactPreviewKind::Text);
    }
    Err(
        "Cet artefact n’a pas d’aperçu intégré en lecture seule : utilise `artifacts text` ou `artifacts export`."
            .into(),
    )
}

fn project_artifact(
    database: &crate::storage::Database,
    project_id: &str,
    artifact_id: &str,
) -> Result<ArtifactRecord, String> {
    database
        .get_artifact(project_id, artifact_id)?
        .filter(|artifact| artifact.project_id == project_id)
        .ok_or_else(|| format!("L’artefact {artifact_id} n’appartient pas au projet actif."))
}

fn open_artifact_preview(
    app: &mut TrackContentApp,
    artifact_id: &str,
) -> Result<&'static str, String> {
    let project_id = active_project_id(app)?;
    let artifact = project_artifact(&crate::storage::Database::open()?, &project_id, artifact_id)?;
    match artifact_preview_kind(&artifact)? {
        ArtifactPreviewKind::Video => {
            if !app.start_artifact_job(&artifact, ArtifactAction::Video) {
                return Err(artifact_preview_failure(app));
            }
            if app.shell.screen == super::Screen::Browser {
                app.open_or_focus_tab(super::WorkspaceTab::for_screen(super::Screen::Home));
            }
            app.shell.notice = Some(format!("Aperçu vidéo en préparation : {}", artifact.name));
        }
        ArtifactPreviewKind::Image => {
            if !app.start_artifact_job(&artifact, ArtifactAction::Image) {
                return Err(artifact_preview_failure(app));
            }
            app.open_or_focus_tab(super::WorkspaceTab::for_screen(super::Screen::Home));
            app.shell.notice = Some(format!("Aperçu image en préparation : {}", artifact.name));
        }
        ArtifactPreviewKind::Audio => {
            app.start_artifact_audio_preview(
                artifact.name.clone(),
                artifact.storage_ref.clone(),
                artifact.sha256.clone(),
            );
            if let Some(error) = app.artifacts.audio_preview_error.clone() {
                return Err(error);
            }
            app.open_or_focus_tab(super::WorkspaceTab::for_screen(super::Screen::Home));
            app.shell.notice = Some(format!("Écoute intégrée en préparation : {}", artifact.name));
        }
        ArtifactPreviewKind::Text => {
            if !app.start_artifact_job(&artifact, ArtifactAction::Text { copy: false }) {
                return Err(artifact_preview_failure(app));
            }
            app.open_or_focus_tab(super::WorkspaceTab::for_screen(super::Screen::Home));
            app.shell.notice = Some(format!("Aperçu texte en préparation : {}", artifact.name));
        }
    }
    Ok("applied")
}

pub(super) fn navigate_to_project_media(
    app: &mut TrackContentApp,
    ctx: &egui::Context,
) -> Result<&'static str, String> {
    let project_id = active_project_id(app)?;
    app.open_project_media_gallery(&project_id, None);
    app.open_or_focus_tab(super::WorkspaceTab::for_screen(super::Screen::Projects));
    app.shell.notice = Some("Galerie médias du projet actif ouverte.".to_owned());
    ctx.request_repaint();
    Ok("applied")
}

pub(super) fn navigate_to_dossier(
    app: &mut TrackContentApp,
    ctx: &egui::Context,
) -> Result<&'static str, String> {
    apply(
        app,
        ctx,
        &WorkPanelOperation::OpenDossier {
            folder_id: active_project_folder_id(app)?,
            active_document: None,
        },
    )
}

pub(super) fn apply(
    app: &mut TrackContentApp,
    ctx: &egui::Context,
    operation: &WorkPanelOperation,
) -> Result<&'static str, String> {
    match operation {
        WorkPanelOperation::CloseTab { tab } => {
            let tab = panel_tab(tab)?;
            if tab == RightPanelTab::MediaViewer {
                if !app.workspaces.panel.is_tab_open(RightPanelTab::MediaViewer)
                    && !app.media_viewer.open
                {
                    return Err(format!("L’onglet {} n’est pas ouvert.", tab.label()));
                }
                app.close_media_viewer(ctx);
                app.shell.notice = Some("Visionneuse média fermée.".to_owned());
                return Ok("applied");
            }
            if !app.workspaces.panel.close_tab(tab) {
                return Err(format!("L’onglet {} n’est pas ouvert.", tab.label()));
            }
            app.shell.notice = Some(format!(
                "Onglet {} fermé; le travail en arrière-plan de cette vue continue.",
                tab.label()
            ));
            ctx.request_repaint();
            Ok("applied")
        }
        WorkPanelOperation::OpenDossier {
            folder_id,
            active_document,
        } => {
            if active_project_folder_id(app)? != *folder_id {
                return Err("Le dossier demandé n’appartient pas au projet actif.".into());
            }
            app.dossier.error = None;
            app.initialize_work_panel_dossiers();
            if let Some(error) = app.dossier.error.clone() {
                return Err(error);
            }
            app.work_panel_open_dossier(folder_id, false, active_document.as_deref())?;
            app.choose_right_panel_tab(RightPanelTab::Dossier, ctx);
            // The dock resynchronises its dossier on a project change; record the
            // context so the explicit selection is not replaced by the linked one.
            app.mark_work_panel_dossier_project_context(ctx);
            app.shell.notice = Some(format!(
                "Dossier {folder_id} ouvert dans Dossier & Prompts ({}).",
                app.dossier.active_document
            ));
            Ok("applied")
        }
        WorkPanelOperation::SelectDocument { active_document } => {
            select_document(app, active_document)?;
            app.choose_right_panel_tab(RightPanelTab::Dossier, ctx);
            app.mark_work_panel_dossier_project_context(ctx);
            app.shell.notice = Some(format!("Document actif : {active_document}."));
            Ok("applied")
        }
        WorkPanelOperation::OpenMedia { path } => {
            let folder_id = active_project_folder_id(app)?;
            let path = project_media_path(&app.shell.project_id, &folder_id, path)?;
            app.show_project_media_in_viewer(path.clone(), ctx);
            app.shell.notice = Some(format!("Média du projet ouvert : {}", path.display()));
            Ok("applied")
        }
        WorkPanelOperation::OpenArtifactPreview { artifact_id } => {
            open_artifact_preview(app, artifact_id)
        }
        WorkPanelOperation::CloseMedia {} => {
            app.close_media_viewer(ctx);
            app.shell.notice = Some("Visionneuse média fermée.".to_owned());
            Ok("applied")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ArtifactPreviewKind, artifact_preview_kind, database_owns_media_path_in, path_is_inside,
        project_artifact, same_file_path,
    };
    use crate::dossiers::{DossierPromptFile, DossierSummary, DossierView};
    use crate::storage::{ArtifactRecord, Database};
    use std::collections::BTreeMap;
    use std::fs;
    use std::path::PathBuf;

    fn artifact(project_id: &str, kind: &str, mime_type: &str, name: &str) -> ArtifactRecord {
        ArtifactRecord {
            artifact_id: format!("artifact-{project_id}"),
            project_id: project_id.into(),
            tool_id: "fixture".into(),
            kind: kind.into(),
            name: name.into(),
            mime_type: mime_type.into(),
            storage_ref: name.into(),
            sha256: "0".repeat(64),
            prompt: None,
            metadata: serde_json::json!({}),
            created_at_ms: 1,
            updated_at_ms: 1,
        }
    }

    #[test]
    fn artifact_preview_kind_uses_metadata_and_safe_extensions() {
        for (kind, mime, name, expected) in [
            ("video", "application/octet-stream", "result.mp4", ArtifactPreviewKind::Video),
            ("image", "application/octet-stream", "result.png", ArtifactPreviewKind::Image),
            ("other", "application/octet-stream", "result.png", ArtifactPreviewKind::Image),
            ("other", "application/octet-stream", "diagram.svg", ArtifactPreviewKind::Image),
            ("audio", "application/octet-stream", "result.mp3", ArtifactPreviewKind::Audio),
            ("other", "text/plain", "result.unknown", ArtifactPreviewKind::Text),
            ("other", "application/json", "result.data", ArtifactPreviewKind::Text),
            ("other", "application/octet-stream", "result.srt", ArtifactPreviewKind::Text),
        ] {
            assert_eq!(
                artifact_preview_kind(&artifact("project-a", kind, mime, name)).unwrap(),
                expected,
                "{mime} {name}"
            );
        }
        assert!(
            artifact_preview_kind(&artifact(
                "project-a",
                "other",
                "application/octet-stream",
                "result.bin"
            ))
            .is_err()
        );
    }

    #[test]
    fn artifact_preview_lookup_is_scoped_to_the_active_project() {
        let root = std::env::temp_dir().join(format!(
            "track-artifact-project-{}",
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir_all(&root).unwrap();
        let mut database = Database::open_at(&root).unwrap();
        for project_id in ["project-a", "project-b"] {
            database
                .connection
                .execute(
                    "INSERT INTO projects(project_id,title,current_revision,source,created_at_ms,updated_at_ms)
                     VALUES(?1,'Fixture',1,'native',1,1)",
                    [project_id],
                )
                .unwrap();
        }
        database
            .save_artifact(&artifact("project-b", "text", "text/plain", "result.txt"))
            .unwrap();
        assert!(
            project_artifact(&database, "project-a", "artifact-project-b").is_err()
        );
        assert!(
            project_artifact(&database, "project-b", "artifact-project-b").is_ok()
        );
        drop(database);
        fs::remove_dir_all(root).unwrap();
    }

    fn view() -> DossierView {
        DossierView {
            summary: DossierSummary {
                folder_id: "00000016".into(),
                title: "Fixture".into(),
                content_type: "documentaire".into(),
            },
            documents: [
                ("Info.md".to_owned(), "# Info".to_owned()),
                ("users.md".to_owned(), String::new()),
            ]
            .into_iter()
            .collect::<BTreeMap<_, _>>(),
            prompt_files: vec![
                DossierPromptFile {
                    file_name: "scene-01.md".into(),
                    title: "Scène 1".into(),
                    content: String::new(),
                    is_scene: true,
                },
                DossierPromptFile {
                    file_name: "Scenes/scene-02.md".into(),
                    title: "Scène 2".into(),
                    content: String::new(),
                    is_scene: true,
                },
            ],
            revisions: Vec::new(),
            users_sha256: String::new(),
        }
    }

    #[test]
    fn only_documents_present_in_the_loaded_dossier_can_be_selected() {
        let view = view();
        assert!(view.has_document("Info.md"));
        assert!(view.has_document("users.md"));
        assert!(view.has_document("prompt:scene-01.md"));
        assert!(view.has_document("prompt:Scenes/scene-02.md"));
        assert!(!view.has_document("plan.md"));
        assert!(!view.has_document("prompt:missing.md"));
        assert!(!view.has_document("prompt:../Info.md"));
    }

    #[test]
    fn canonical_path_comparison_matches_only_the_same_file() {
        let root = std::env::temp_dir().join(format!(
            "track-work-panel-compare-{}",
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir_all(&root).unwrap();
        let owned = root.join("owned.png");
        let foreign = root.join("foreign.png");
        fs::write(&owned, b"png").unwrap();
        fs::write(&foreign, b"png").unwrap();
        let owned = owned.canonicalize().unwrap();
        let foreign = foreign.canonicalize().unwrap();
        assert!(same_file_path(&owned, &owned));
        assert!(!same_file_path(&owned, &foreign));
        let upper = PathBuf::from("C:/Fixture/FOO.png");
        let lower = PathBuf::from("C:/Fixture/foo.png");
        assert!(!same_file_path(&upper, &lower));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn desktop_media_requires_exact_registry_ownership_by_project() {
        let root = std::env::temp_dir().join(format!(
            "track-work-panel-db-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let database_root = root.join("db");
        let desktop_root = root.join("Desktop");
        fs::create_dir_all(&database_root).unwrap();
        fs::create_dir_all(&desktop_root).unwrap();
        // Registry ownership compares verbatim canonical paths.
        let desktop_root = desktop_root.canonicalize().unwrap();
        let mut database = Database::open_at(&database_root).unwrap();
        database
            .connection
            .execute(
                "INSERT INTO projects(project_id,title,current_revision,source,created_at_ms,updated_at_ms)
                 VALUES('project-a','Fixture',1,'native',1,1)",
                [],
            )
            .unwrap();
        let owned = desktop_root.join("owned.png");
        let sibling = desktop_root.join("sibling.png");
        fs::write(&owned, b"png").unwrap();
        fs::write(&sibling, b"png").unwrap();
        let owned = owned.canonicalize().unwrap();
        let sibling = sibling.canonicalize().unwrap();
        assert!(
            !database_owns_media_path_in(
                &database,
                Some(&desktop_root),
                "project-a",
                &owned
            )
            .unwrap()
        );
        database
            .save_artifact(&ArtifactRecord {
                artifact_id: "artifact-a".into(),
                project_id: "project-a".into(),
                tool_id: "fixture".into(),
                kind: "image".into(),
                name: "owned.png".into(),
                mime_type: "image/png".into(),
                storage_ref: owned.to_string_lossy().into_owned(),
                sha256: "fixture".into(),
                prompt: None,
                metadata: serde_json::json!({}),
                created_at_ms: 1,
                updated_at_ms: 1,
            })
            .unwrap();
        assert!(
            database_owns_media_path_in(
                &database,
                Some(&desktop_root),
                "project-a",
                &owned
            )
            .unwrap()
        );
        assert!(
            !database_owns_media_path_in(
                &database,
                Some(&desktop_root),
                "project-a",
                &sibling
            )
            .unwrap()
        );
        assert!(
            !database_owns_media_path_in(
                &database,
                Some(&desktop_root),
                "project-b",
                &owned
            )
            .unwrap()
        );
        database
            .connection
            .execute(
                "INSERT INTO media_assets(asset_id,project_id,name,kind,fingerprint,storage_ref,metadata_json,derived_asset_ids_json,created_at_ms,updated_at_ms)
                 VALUES('asset-a','project-a','sibling.png','image','fixture-asset',?1,'{}','[]',1,1)",
                [sibling.to_string_lossy().as_ref()],
            )
            .unwrap();
        assert!(
            database_owns_media_path_in(
                &database,
                Some(&desktop_root),
                "project-a",
                &sibling
            )
            .unwrap()
        );
        assert!(
            !database_owns_media_path_in(
                &database,
                Some(&desktop_root),
                "project-b",
                &sibling
            )
            .unwrap()
        );
        drop(database);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn media_paths_must_stay_inside_a_project_root() {
        let root = std::env::temp_dir().join(format!(
            "track-work-panel-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let project = root.join("medias").join("00000016");
        let outside = root.join("medias").join("00000017");
        fs::create_dir_all(project.join("01_sources/images")).unwrap();
        fs::create_dir_all(&outside).unwrap();
        let inside = project.join("01_sources/images/source.png");
        fs::write(&inside, b"png").unwrap();
        let foreign = outside.join("source.png");
        fs::write(&foreign, b"png").unwrap();

        let roots = vec![project.canonicalize().unwrap()];
        assert!(path_is_inside(&inside.canonicalize().unwrap(), &roots));
        assert!(!path_is_inside(&foreign.canonicalize().unwrap(), &roots));
        assert!(!path_is_inside(PathBuf::from("C:/elsewhere.png").as_path(), &[]));
        let _ = fs::remove_dir_all(root);
    }
}
