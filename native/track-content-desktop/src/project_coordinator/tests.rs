use std::fs;
use std::path::{Path, PathBuf};

use super::index_md;
use super::native_create::run_native_at;
use crate::channel_plan::store::ChannelPlanStore;
use crate::project_root::test_env::ProjectRootEnvGuard;
use crate::storage::Database;

struct TempWorkspace {
    base: PathBuf,
    project_root: PathBuf,
    database: Database,
}

impl TempWorkspace {
    fn new(name: &str) -> Self {
        let base = std::env::temp_dir().join(format!(
            "track_content_project_coordinator_{name}_{}",
            uuid::Uuid::new_v4()
        ));
        let project_root = base.join("project");
        fs::create_dir_all(&project_root).expect("create temp project root");
        fs::write(base.join("AGENTS.md"), "# Test AGENTS\n").expect("write AGENTS.md");
        fs::write(project_root.join("AGENTS.md"), "# Test project AGENTS\n")
            .expect("write project AGENTS.md");
        fs::write(project_root.join("Index.md"), sample_index_md()).expect("write Index.md");
        create_existing_project(&project_root, "00000016", "Projet Existant", "projet-existing-16");

        let db_path = base.join("desktop.db");
        let database = Database::open_at(&db_path).expect("open temp database");
        Self {
            base,
            project_root,
            database,
        }
    }
}

impl Drop for TempWorkspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn create_existing_project(root: &Path, folder_id: &str, title: &str, project_id: &str) {
    let dir = root.join(folder_id);
    fs::create_dir_all(&dir).expect("create existing project dir");
    let info = format!(
        "# Informations du projet — dossier `{folder_id}`\n\n\
## Identité et liaison\n\n\
- Identifiant local du dossier : `{folder_id}`\n\
- Titre exact du projet : `{title}`\n\
- Identifiant Studio (`projectId`) : `{project_id}`\n\
- Identifiant CapCut (`draftId`) : \n\
- Statut du projet : actif\n\
- État de la liaison : Natif Desktop\n\
- Dernier contrôle : 2026-12-12\n"
    );
    fs::write(dir.join("Info.md"), info).expect("write existing Info.md");
}

fn sample_index_md() -> &'static str {
    "# Index des projets\n\n\
Paragraphe d'introduction conservé intact.\n\n\
## Règles de numérotation\n\n\
- Dernier identifiant attribué : `00000016`\n\
- Prochain identifiant : `00000017`\n\n\
## État du registre — 2026-12-12\n\n\
| Indicateur | Valeur |\n\
|---|---|\n\
| Dossiers-projets à la racine | 1 |\n\
| Dossiers dont la correspondance Studio est documentée | 1 |\n\n\
## Dossiers locaux\n\n\
| Dossier | Titre exact | Niche | `projectId` | `draftId` | Liaison |\n\
|---|---|---|---|---|---|\n\
| [00000016](./00000016/Info.md) | `Projet Existant` | Tech | `projet-existing-16` | `À renseigner` | Natif Desktop |\n\n\
## Notes éditoriales\n\n\
Ce paragraphe narratif doit rester intact.\n"
}

#[test]
fn title_validation_rejects_empty_untrimmed_multiline_and_overlong() {
    let ws = TempWorkspace::new("validation");
    for invalid in ["", " ", " leading", "trailing ", "line1\nline2", "line1\rline2"] {
        let err = run_native_at(&ws.project_root, &ws.database, invalid, true)
            .expect_err("expected validation error");
        assert_eq!(err, "Un titre exact de 1 à 120 caractères est requis.");
    }
    let overlong = "a".repeat(121);
    let err = run_native_at(&ws.project_root, &ws.database, &overlong, true)
        .expect_err("expected overlong error");
    assert_eq!(err, "Un titre exact de 1 à 120 caractères est requis.");
}

#[test]
fn preview_is_strictly_read_only_and_computes_next_folder_id() {
    let ws = TempWorkspace::new("preview");
    let index_before = fs::read_to_string(ws.project_root.join("Index.md")).unwrap();

    let receipt = run_native_at(&ws.project_root, &ws.database, "Nouveau Sujet", true)
        .expect("preview should succeed");

    assert_eq!(receipt["mode"], "native_rust");
    assert_eq!(receipt["preview"], true);
    assert_eq!(receipt["created"], false);
    assert_eq!(receipt["folderId"], "00000017");
    assert_eq!(receipt["title"], "Nouveau Sujet");
    assert!(receipt["draftId"].is_null());
    assert!(!ws.project_root.join("00000017").exists());
    assert_eq!(
        fs::read_to_string(ws.project_root.join("Index.md")).unwrap(),
        index_before
    );
    let rows = ws.database.list_project_registry(false).unwrap();
    assert!(rows.is_empty());
}

#[test]
fn create_writes_canonical_folder_four_docs_index_and_sqlite_row() {
    let ws = TempWorkspace::new("create");
    let receipt = run_native_at(&ws.project_root, &ws.database, "ASML Monopoly", false)
        .expect("create should succeed");

    assert_eq!(receipt["mode"], "native_rust");
    assert_eq!(receipt["preview"], false);
    assert_eq!(receipt["created"], true);
    assert_eq!(receipt["folderId"], "00000017");

    let dir = ws.project_root.join("00000017");
    assert!(dir.join("Info.md").is_file());
    assert!(dir.join("plan.md").is_file());
    assert!(dir.join("Prompts.md").is_file());
    assert!(dir.join("users.md").is_file());

    let index_after = fs::read_to_string(ws.project_root.join("Index.md")).unwrap();
    assert!(index_after.contains("| [00000017](./00000017/Info.md) | `ASML Monopoly` |"));
    assert!(index_after.contains("- Dernier identifiant attribué : `00000017`"));
    assert!(index_after.contains("- Prochain identifiant : `00000018`"));

    let rows = ws.database.list_project_registry(false).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].folder_id, "00000017");
    assert_eq!(rows[0].title, "ASML Monopoly");
    assert_eq!(rows[0].link_status, "missing");
    assert!(rows[0].draft_id.is_none());
}

#[test]
fn created_native_project_is_readable_by_project_registry_sync() {
    let ws = TempWorkspace::new("sync");
    run_native_at(&ws.project_root, &ws.database, "Sync Readable", false)
        .expect("create should succeed");

    let cached = ws.database.list_project_registry(false).unwrap();
    let projects = crate::project_registry_sync::read_canonical_projects_at(&ws.project_root, &cached)
        .expect("read_canonical_projects_at should succeed");

    let created = projects
        .iter()
        .find(|p| p.folder_id == "00000017")
        .expect("created project should be listed");
    assert_eq!(created.title, "Sync Readable");
    assert_eq!(created.draft_id, None);
    assert!(!created.archived);
}

#[test]
fn create_rejects_duplicate_title_case_insensitively() {
    let ws = TempWorkspace::new("duplicate");
    let err = run_native_at(&ws.project_root, &ws.database, "projet existant", false)
        .expect_err("duplicate title must fail");
    assert_eq!(
        err,
        "Un projet portant ce titre existe déjà dans le registre canonique."
    );
    assert!(!ws.project_root.join("00000017").exists());
}

#[test]
fn consecutive_creates_increment_folder_id_and_index_counters() {
    let ws = TempWorkspace::new("consecutive");
    let r1 = run_native_at(&ws.project_root, &ws.database, "Premier Sujet", false).unwrap();
    let r2 = run_native_at(&ws.project_root, &ws.database, "Second Sujet", false).unwrap();

    assert_eq!(r1["folderId"], "00000017");
    assert_eq!(r2["folderId"], "00000018");

    let index_after = fs::read_to_string(ws.project_root.join("Index.md")).unwrap();
    assert!(index_after.contains("- Dernier identifiant attribué : `00000018`"));
    assert!(index_after.contains("- Prochain identifiant : `00000019`"));
    assert!(index_after.contains("| Dossiers-projets à la racine | 3 |"));
    assert!(index_after.contains("| Dossiers dont la correspondance Studio est documentée | 3 |"));
}

#[test]
fn index_md_preserves_existing_rows_and_prose_paragraphs() {
    let updated = index_md::update_index_for_native_project(
        sample_index_md(),
        "00000017",
        "projet-17",
        "Titre | Spécial `test`",
        "2026-12-13",
    )
    .expect("update_index_for_native_project should succeed");

    assert!(updated.contains("Paragraphe d'introduction conservé intact."));
    assert!(updated.contains("Ce paragraphe narratif doit rester intact."));
    assert!(updated.contains("| [00000016](./00000016/Info.md) | `Projet Existant` |"));
    assert!(updated.contains("| [00000017](./00000017/Info.md) | `Titre \\| Spécial \\`test\\`` |"));
    assert!(updated.contains("## État du registre — 2026-12-13"));
}

#[test]
fn channel_plan_launch_creates_native_project_offline_without_pnpm_dev() {
    let ws = TempWorkspace::new("channel_launch");
    let _guard = ProjectRootEnvGuard::set(&ws.project_root);

    let created = run_native_at(&ws.project_root, &ws.database, "EP01 ASML Test", false)
        .expect("native create should succeed offline");
    let created_project_id = created["projectId"].as_str().expect("projectId").to_owned();

    let mut store =
        ChannelPlanStore::from_path(&ws.base.join("desktop.db")).expect("open ChannelPlanStore");
    let item = store
        .upsert_item(
            None,
            &serde_json::json!({
                "title": "EP01 ASML Test",
                "notes": "Test offline"
            }),
        )
        .expect("create channel plan item");
    store
        .set_item_status(None, &item.item_id, "approved", None)
        .expect("approve channel plan item");

    let launch = store
        .launch_item(
            None,
            &item.item_id,
            Some(&serde_json::json!({ "projectId": created_project_id })),
        )
        .expect("launch_item should succeed offline");

    assert_eq!(launch.project_id, created_project_id);
    assert_eq!(launch.item.status, "in_production");
    assert_eq!(
        launch.item.linked_project_id.as_deref(),
        Some(launch.project_id.as_str())
    );
    assert_eq!(launch.step_count, 18);
    assert!(ws.project_root.join("00000017").join("Info.md").is_file());
}

#[test]
fn native_create_initializes_revision_one_ready_for_media_save() {
    let ws = TempWorkspace::new("native-create-rev1");
    let created = super::native_create::run_native_at(
        &ws.project_root,
        &ws.database,
        "EP01 — Test Rev 1",
        false,
    )
    .expect("run_native_at should succeed");
    let project_id = created["projectId"].as_str().expect("projectId");
    let (revision, content) = ws.database.load_project_revision(project_id).unwrap();
    assert_eq!(revision, 1);
    assert_eq!(content["media"], serde_json::json!([]));
}

#[test]
fn native_create_rolls_back_folder_index_and_sqlite_when_revision_init_fails() {
    let ws = TempWorkspace::new("rollback_on_rev_error");
    let index_before = fs::read_to_string(ws.project_root.join("Index.md")).unwrap();

    ws.database
        .connection
        .execute_batch(
            "CREATE TRIGGER fail_project_revisions_insert
             BEFORE INSERT ON project_revisions
             BEGIN
                 SELECT RAISE(ABORT, 'simulated_revision_failure');
             END;",
        )
        .expect("create abort trigger");

    let err = run_native_at(&ws.project_root, &ws.database, "Rollback Test", false)
        .expect_err("revision failure must abort project creation");
    assert!(
        err.contains("simulated_revision_failure"),
        "unexpected error: {err}"
    );

    assert!(
        !ws.project_root.join("00000017").exists(),
        "project directory must be removed on rollback"
    );
    assert_eq!(
        fs::read_to_string(ws.project_root.join("Index.md")).unwrap(),
        index_before,
        "Index.md must remain untouched on SQLite failure"
    );
    assert!(
        ws.database.list_project_registry(false).unwrap().is_empty(),
        "project_registry row must be rolled back"
    );
    let projects_count: i64 = ws
        .database
        .connection
        .query_row("SELECT COUNT(*) FROM projects", [], |row| row.get(0))
        .unwrap();
    assert_eq!(projects_count, 0, "projects row must be rolled back");
}
