use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::index_md;
use crate::storage::Database;

const DOSSIERS_LOCK_TIMEOUT: Duration = Duration::from_secs(10);
const DOSSIERS_LOCK_RETRY_SLEEP: Duration = Duration::from_millis(40);
const DOSSIERS_LOCK_STALE_MS: i64 = 120_000;

struct DossiersLockGuard {
    path: PathBuf,
}

impl DossiersLockGuard {
    fn acquire(root: &Path) -> Result<Self, String> {
        let lock_dir = resolve_dossiers_lock_dir(root);
        fs::create_dir_all(&lock_dir).map_err(|error| {
            format!(
                "Création du dossier verrou dossiers impossible ({}) : {error}",
                lock_dir.display()
            )
        })?;
        let lock_path = lock_dir.join("dossiers.lock");
        let deadline = Instant::now() + DOSSIERS_LOCK_TIMEOUT;
        let my_pid = std::process::id();

        loop {
            match OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&lock_path)
            {
                Ok(mut file) => {
                    let payload = format!("{{\"pid\":{my_pid},\"createdAtMs\":{}}}\n", current_unix_ms());
                    let _ = file.write_all(payload.as_bytes());
                    let _ = file.sync_all();
                    return Ok(Self { path: lock_path });
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                    if is_stale_lock(&lock_path) {
                        let _ = fs::remove_file(&lock_path);
                        continue;
                    }
                    if Instant::now() >= deadline {
                        return Err(format!(
                            "Verrou locks/dossiers occupé après {} s ({}).",
                            DOSSIERS_LOCK_TIMEOUT.as_secs(),
                            lock_path.display()
                        ));
                    }
                    std::thread::sleep(DOSSIERS_LOCK_RETRY_SLEEP);
                }
                Err(error) => {
                    return Err(format!(
                        "Acquisition verrou locks/dossiers impossible ({}) : {error}",
                        lock_path.display()
                    ));
                }
            }
        }
    }
}

impl Drop for DossiersLockGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn resolve_dossiers_lock_dir(root: &Path) -> PathBuf {
    if let Some(parent) = root.parent() {
        let work_dir = parent.join("work");
        if work_dir.is_dir() {
            return work_dir.join("locks");
        }
    }
    root.join(".locks")
}

fn is_stale_lock(path: &Path) -> bool {
    let Ok(raw) = fs::read_to_string(path) else {
        return false;
    };
    let Ok(parsed) = serde_json::from_str::<Value>(&raw) else {
        // Fichier corrompu ou tronqué au-delà de 3 s -> considéré périmé.
        return fs::metadata(path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age > Duration::from_secs(3));
    };
    if let Some(pid) = parsed.get("pid").and_then(Value::as_u64)
        && let Ok(pid32) = u32::try_from(pid)
        && !crate::process_control::is_pid_alive(pid32)
    {
        return true;
    }
    parsed
        .get("createdAtMs")
        .and_then(Value::as_i64)
        .is_some_and(|ts| current_unix_ms().saturating_sub(ts) > DOSSIERS_LOCK_STALE_MS)
}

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

    let _lock = DossiersLockGuard::acquire(root)?;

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

#[cfg(test)]
mod lock_tests {
    use super::*;

    #[test]
    fn dossiers_lock_recovers_dead_pid_and_cleans_on_drop() {
        let tmp = std::env::temp_dir().join(format!(
            "tc-dossiers-lock-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let root = tmp.join("project");
        fs::create_dir_all(&root).expect("mkdir");
        let lock_dir = resolve_dossiers_lock_dir(&root);
        fs::create_dir_all(&lock_dir).expect("mkdir locks");
        let lock_path = lock_dir.join("dossiers.lock");
        fs::write(&lock_path, r#"{"pid":0,"createdAtMs":1}"#).expect("seed stale lock");

        {
            let _guard = DossiersLockGuard::acquire(&root).expect("recover stale lock");
            assert!(lock_path.is_file());
        }
        assert!(!lock_path.exists());
        let _ = fs::remove_dir_all(&tmp);
    }
}
