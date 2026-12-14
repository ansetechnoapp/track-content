use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::index_md;
use crate::storage::Database;

pub(super) fn validate_title(title: &str) -> Result<(), String> {
    if title.is_empty()
        || title.trim() != title
        || title.chars().count() > 120
        || title.contains(['\r', '\n'])
    {
        return Err("Un titre exact de 1 à 120 caractères est requis.".to_owned());
    }
    Ok(())
}

pub(super) fn run_native(title: &str, preview: bool) -> Result<Value, String> {
    validate_title(title)?;
    let root = crate::project_root::discover_canonical_project_root()?;
    if preview {
        return run_native_at_preview(&root, title);
    }
    let database = Database::open()?;
    run_native_at(&root, &database, title, false)
}

fn run_native_at_preview(root: &Path, title: &str) -> Result<Value, String> {
    validate_title(title)?;
    let folder_id = compute_next_folder_id_and_check_duplicate(root, title)?;
    let project_id = format!("projet-{}", uuid::Uuid::new_v4());
    let project_dir = root.join(&folder_id);
    Ok(json!({
        "mode": "native_rust",
        "preview": true,
        "created": false,
        "folderId": folder_id,
        "projectId": project_id,
        "title": title,
        "draftId": Value::Null,
        "projectDir": project_dir.display().to_string(),
        "canonicalRoot": root.display().to_string(),
    }))
}

pub(super) fn run_native_at(
    root: &Path,
    database: &Database,
    title: &str,
    preview: bool,
) -> Result<Value, String> {
    validate_title(title)?;
    if preview {
        return run_native_at_preview(root, title);
    }

    let folder_id = compute_next_folder_id_and_check_duplicate(root, title)?;
    let project_id = format!("projet-{}", uuid::Uuid::new_v4());
    let project_dir = root.join(&folder_id);
    if project_dir.exists() {
        return Err(format!(
            "Le dossier projet '{}' existe déjà.",
            project_dir.display()
        ));
    }

    let iso_date = current_iso_date();
    let index_path = root.join("Index.md");
    let index_text = fs::read_to_string(&index_path).map_err(|error| {
        format!("Lecture de {} impossible : {error}", index_path.display())
    })?;
    let updated_index = index_md::update_index_for_native_project(
        &index_text,
        &folder_id,
        &project_id,
        title,
        &iso_date,
    )?;

    fs::create_dir(&project_dir).map_err(|error| {
        format!(
            "Création du dossier projet impossible ({}) : {error}",
            project_dir.display()
        )
    })?;

    let mut registry_written = false;
    let mut index_written = false;

    let write_docs_result = (|| -> Result<(), String> {
        let info_md = render_info_md(&folder_id, &project_id, title, &iso_date);
        let plan_md = render_plan_md(title, &iso_date);
        let prompts_md = render_prompts_md(title);
        let users_md = format!("# Retours utilisateur — dossier `{folder_id}`\n\n");

        index_md::write_atomic(&project_dir.join("Info.md"), &info_md)?;
        index_md::write_atomic(&project_dir.join("plan.md"), &plan_md)?;
        index_md::write_atomic(&project_dir.join("Prompts.md"), &prompts_md)?;
        index_md::write_atomic(&project_dir.join("users.md"), &users_md)?;

        let fingerprint = compute_fingerprint(&folder_id, &project_id, title);
        let updated_at_ms = current_unix_ms();
        database
            .connection
            .execute(
                "INSERT OR REPLACE INTO project_registry (
                    folder_id, project_id, title, draft_id, archived, link_status,
                    observed_capcut_title, link_issue, source_fingerprint, updated_at_ms
                ) VALUES (?1, ?2, ?3, NULL, 0, ?4, NULL, NULL, ?5, ?6)",
                rusqlite::params![
                    folder_id,
                    project_id,
                    title,
                    "missing",
                    fingerprint,
                    updated_at_ms,
                ],
            )
            .map_err(|error| format!("Enregistrement SQLite project_registry impossible : {error}"))?;
        registry_written = true;

        database.ensure_native_initial_revision(&project_id, title)?;

        index_md::write_atomic(&index_path, &updated_index)?;
        index_written = true;

        Ok(())
    })();

    if let Err(error) = write_docs_result {
        if index_written {
            let _ = index_md::write_atomic(&index_path, &index_text);
        }
        if registry_written {
            let _ = database.connection.execute(
                "DELETE FROM project_revisions WHERE project_id = ?1",
                rusqlite::params![&project_id],
            );
            let _ = database.connection.execute(
                "DELETE FROM projects WHERE project_id = ?1",
                rusqlite::params![&project_id],
            );
            let _ = database.connection.execute(
                "DELETE FROM project_registry WHERE project_id = ?1",
                rusqlite::params![&project_id],
            );
        }
        let _ = fs::remove_dir_all(&project_dir);
        return Err(error);
    }

    Ok(json!({
        "mode": "native_rust",
        "preview": false,
        "created": true,
        "folderId": folder_id,
        "projectId": project_id,
        "title": title,
        "draftId": Value::Null,
        "projectDir": project_dir.display().to_string(),
        "canonicalRoot": root.display().to_string(),
    }))
}

fn compute_next_folder_id_and_check_duplicate(root: &Path, title: &str) -> Result<String, String> {
    let index_path = root.join("Index.md");
    let index_text = fs::read_to_string(&index_path)
        .map_err(|error| format!("Lecture de {} impossible : {error}", index_path.display()))?;
    let last_assigned = index_md::read_last_assigned(&index_text);

    let mut max_dir_num: u64 = 0;
    let entries = fs::read_dir(root)
        .map_err(|error| format!("Lecture de {} impossible : {error}", root.display()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|value| value.to_str()) else {
            continue;
        };
        if name.len() >= 8
            && name.chars().all(|ch| ch.is_ascii_digit())
            && let Ok(num) = name.parse::<u64>()
        {
            max_dir_num = max_dir_num.max(num);
        }
    }

    let (existing, _) =
        crate::project_registry_sync::read_canonical_projects_for_display_at(root, &[])?;
    let normalized_target = title.trim().to_lowercase();
    if existing
        .iter()
        .any(|project| project.title.trim().to_lowercase() == normalized_target)
    {
        return Err("Un projet portant ce titre existe déjà dans le registre canonique.".to_owned());
    }

    let max_folder = max_dir_num.max(last_assigned);
    Ok(format!("{:08}", max_folder + 1))
}

fn render_info_md(folder_id: &str, project_id: &str, title: &str, iso_date: &str) -> String {
    format!(
        "# Informations du projet — dossier `{folder_id}`\n\
\n\
## Identité et liaison\n\
\n\
- Identifiant local du dossier : `{folder_id}`\n\
- Titre exact du projet : `{title}`\n\
- Identifiant Studio (`projectId`) : `{project_id}`\n\
- Identifiant CapCut (`draftId`) : \n\
- Statut du projet : actif\n\
- État de la liaison : Natif Desktop (création locale Rust, sans CapCut)\n\
- Dernier contrôle : {iso_date}\n\
\n\
## Production\n\
\n\
- Catégorie : À classer\n\
- Sujet : À préciser\n\
- Type de contenu : À renseigner\n\
- Niche : À préciser\n\
- Ligne éditoriale : À préciser\n\
- Format : Vidéo longue 16:9\n\
- Durée cible : À définir\n\
- Éditeur final : Track Content Desktop\n\
- Destination / canal : YouTube\n\
\n\
## Direction et précisions\n\
\n\
- Style : À préciser\n\
- Public : À préciser\n\
- Promesse : À préciser\n\
- Prompt pack : [Prompts.md](./Prompts.md)\n\
- Progression : [plan.md](./plan.md)\n\
- Avis de l’utilisateur : [users.md](./users.md)\n"
    )
}

fn render_plan_md(title: &str, iso_date: &str) -> String {
    format!(
        "# Plan de production — {title}\n\n\
Date de création : {iso_date}\n\n\
## Étapes\n\n\
- [ ] Cadrage éditorial et promesse\n\
- [ ] Script et découpage en beats\n\
- [ ] Sourçage médias et voix off\n\
- [ ] Montage et validation finale\n"
    )
}

fn render_prompts_md(title: &str) -> String {
    format!(
        "# Prompt pack — {title}\n\n\
## Notes de génération\n\n\
- Enregistrer ici les prompts validés et les variantes visuelles.\n"
    )
}

fn compute_fingerprint(folder_id: &str, project_id: &str, title: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(format!("{folder_id}|{project_id}|{title}").as_bytes());
    let digest = hasher.finalize();
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn current_iso_date() -> String {
    let now = time::OffsetDateTime::now_local()
        .unwrap_or_else(|_| time::OffsetDateTime::now_utc());
    format!(
        "{:04}-{:02}-{:02}",
        now.year(),
        u8::from(now.month()),
        now.day()
    )
}

fn current_unix_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}
