//! Apply a verified identity-only projection prepared by the shared project
//! manager. This module never imports D1 business documents or changes links.

use crate::storage::{Database, ProjectRegistryProjection, ProjectRegistrySyncReceipt};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectionRequest {
    pub schema_version: u32,
    pub canonical_project_root: String,
    pub source_fingerprint: String,
    pub fingerprint_material: String,
    pub projects: Vec<ProjectRegistryProjection>,
}

#[derive(Debug, Deserialize)]
struct LeaseResources {
    locks: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct LeaseRecord {
    id: String,
    resources: LeaseResources,
    #[serde(default)]
    pids: Vec<u32>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FingerprintMaterial {
    schema_version: u32,
    canonical_project_root: String,
    canonical_projects: Vec<serde_json::Value>,
    studio_projects: Vec<serde_json::Value>,
    capcut_projects: Vec<serde_json::Value>,
    projection: Vec<ProjectRegistryProjection>,
}

fn canonical_root() -> Result<PathBuf, String> {
    crate::project_root::discover_canonical_project_root()
}

/// Read identities without a web service or a database mutation.
pub fn read_canonical_projects(
    cached: &[ProjectRegistryProjection],
) -> Result<Vec<ProjectRegistryProjection>, String> {
    let root = canonical_root()?;
    read_canonical_projects_at(&root, cached)
}

pub fn read_canonical_projects_at(
    root: &Path,
    cached: &[ProjectRegistryProjection],
) -> Result<Vec<ProjectRegistryProjection>, String> {
    let (projects, warning) = read_canonical_projects_for_display_at(root, cached)?;
    if let Some(warning) = warning {
        return Err(warning);
    }
    Ok(projects)
}

/// Recover valid rows for the project picker without weakening the registry
/// sync preflight. A malformed folder is omitted and reported while other
/// readable canonical folders remain available to the UI.
pub fn read_canonical_projects_for_display(
    cached: &[ProjectRegistryProjection],
) -> Result<(Vec<ProjectRegistryProjection>, Option<String>), String> {
    let root = canonical_root()?;
    read_canonical_projects_for_display_at(&root, cached)
}

pub fn read_canonical_projects_for_display_at(
    root: &Path,
    cached: &[ProjectRegistryProjection],
) -> Result<(Vec<ProjectRegistryProjection>, Option<String>), String> {
    let mut candidates = Vec::new();
    let mut issues = Vec::new();
    for entry in fs::read_dir(root).map_err(|error| error.to_string())? {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                issues.push(format!("Lecture du registre project/ impossible : {error}"));
                continue;
            }
        };
        let folder_id = entry.file_name().to_string_lossy().into_owned();
        if folder_id.len() < 8 || !folder_id.bytes().all(|byte| byte.is_ascii_digit()) {
            continue;
        }
        let is_directory = match entry.file_type() {
            Ok(file_type) => file_type.is_dir(),
            Err(error) => {
                issues.push(format!("Impossible de vérifier {folder_id} : {error}"));
                continue;
            }
        };
        if !is_directory {
            issues.push(format!("{folder_id} n’est pas un dossier régulier."));
            continue;
        }
        let contents = match fs::read_to_string(entry.path().join("Info.md")) {
            Ok(contents) => contents,
            Err(error) => {
                issues.push(if error.kind() == std::io::ErrorKind::NotFound {
                    format!("{folder_id}/Info.md est absent; initialise ce dossier avec le gestionnaire canonique de projets.")
                } else {
                    format!("{folder_id}/Info.md illisible : {error}")
                });
                continue;
            }
        };
        let project_id = info_value(&contents, "- Identifiant Studio (`projectId`)");
        let title = info_value(&contents, "- Titre exact du projet");
        let draft = info_value(&contents, "- Identifiant CapCut (`draftId`)");
        let draft_id = (!draft.is_empty()).then_some(draft);
        let explicit_status = info_value(&contents, "- Statut du projet").to_lowercase();
        let archived = if explicit_status == "actif" {
            false
        } else if explicit_status == "archivé" {
            true
        } else {
            info_value(&contents, "- État de la liaison")
                .to_lowercase()
                .starts_with("studio archivé")
        };
        candidates.push(ProjectRegistryProjection {
            folder_id,
            project_id,
            title,
            draft_id,
            archived,
            link_status: String::new(),
            observed_capcut_title: None,
            link_issue: None,
        });
    }

    let mut id_counts = std::collections::HashMap::<String, usize>::new();
    let mut draft_counts = std::collections::HashMap::<String, usize>::new();
    for project in &candidates {
        if !project.project_id.is_empty() {
            *id_counts.entry(project.project_id.clone()).or_default() += 1;
        }
        if let Some(draft) = &project.draft_id {
            *draft_counts.entry(draft.clone()).or_default() += 1;
        }
    }

    let mut projects = Vec::new();
    for mut project in candidates {
        let duplicate_id = id_counts.get(&project.project_id).copied().unwrap_or(0) > 1;
        let duplicate_draft = project
            .draft_id
            .as_ref()
            .and_then(|draft| draft_counts.get(draft).copied())
            .is_some_and(|count| count > 1);
        if project.project_id.is_empty()
            || project.title.is_empty()
            || duplicate_id
            || duplicate_draft
        {
            issues.push(format!(
                "Identité canonique absente ou dupliquée dans {}.",
                project.folder_id
            ));
            continue;
        }
        let observed = cached.iter().find(|row| {
            row.folder_id == project.folder_id
                && row.project_id == project.project_id
                && row.title == project.title
                && row.draft_id == project.draft_id
                && row.archived == project.archived
        });
        project.link_status = observed
            .map(|row| row.link_status.clone())
            .unwrap_or_else(|| "unverified".to_owned());
        project.observed_capcut_title = observed.and_then(|row| row.observed_capcut_title.clone());
        project.link_issue = observed.and_then(|row| row.link_issue.clone());
        projects.push(project);
    }
    projects.sort_by(|left, right| {
        left.folder_id
            .len()
            .cmp(&right.folder_id.len())
            .then(left.folder_id.cmp(&right.folder_id))
    });
    Ok((projects, (!issues.is_empty()).then(|| issues.join(" "))))
}

fn info_value(contents: &str, prefix: &str) -> String {
    contents
        .lines()
        .find(|line| line.starts_with(prefix))
        .and_then(|line| line.split_once(" : ").map(|(_, value)| value.trim()))
        .map(|value| value.trim_matches('`').to_owned())
        .unwrap_or_default()
}

fn verify_canonical_projects(
    root: &Path,
    projects: &[ProjectRegistryProjection],
) -> Result<(), String> {
    let supplied = projects
        .iter()
        .map(|project| (project.folder_id.as_str(), project))
        .collect::<std::collections::HashMap<_, _>>();
    let mut found = HashSet::new();
    let entries = fs::read_dir(root)
        .map_err(|error| format!("Impossible de relire project/ avant projection : {error}"))?;
    for entry in entries {
        let entry =
            entry.map_err(|error| format!("Lecture du registre project/ impossible : {error}"))?;
        let folder_id = entry.file_name().to_string_lossy().into_owned();
        if folder_id.len() < 8 || !folder_id.bytes().all(|byte| byte.is_ascii_digit()) {
            continue;
        }
        if !entry
            .file_type()
            .map_err(|error| format!("Impossible de vérifier {folder_id} : {error}"))?
            .is_dir()
        {
            return Err(format!(
                "{folder_id} n’est pas un dossier de projet régulier."
            ));
        }
        let contents = fs::read_to_string(entry.path().join("Info.md"))
            .map_err(|error| format!("{folder_id}/Info.md est absent ou illisible : {error}"))?;
        let project_id = info_value(&contents, "- Identifiant Studio (`projectId`)");
        let title = info_value(&contents, "- Titre exact du projet");
        let draft_id = match info_value(&contents, "- Identifiant CapCut (`draftId`)") {
            value if value.is_empty() => None,
            value => Some(value),
        };
        let Some(project) = supplied.get(folder_id.as_str()) else {
            return Err(format!(
                "Le reçu n’inclut pas le dossier canonique {folder_id}."
            ));
        };
        if project.project_id != project_id
            || project.title != title
            || project.draft_id != draft_id
        {
            return Err(format!(
                "L’identité canonique du dossier {folder_id} a changé depuis le précontrôle."
            ));
        }
        found.insert(folder_id);
    }
    if found.len() != projects.len() {
        return Err(
            "Le reçu du registre contient un dossier absent de la source canonique.".to_owned(),
        );
    }
    Ok(())
}

fn text_field<'a>(value: &'a serde_json::Value, key: &str) -> Result<&'a str, String> {
    value
        .get(key)
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| format!("Le snapshot source ne contient pas le champ texte {key}."))
}

fn archived_absence_is_documented(root: &Path, folder_id: &str) -> Result<bool, String> {
    let info = fs::read_to_string(root.join(folder_id).join("Info.md"))
        .map_err(|error| format!("{folder_id}/Info.md n’est pas vérifiable : {error}"))?;
    let index = fs::read_to_string(root.join("Index.md"))
        .map_err(|error| format!("project/Index.md n’est pas vérifiable : {error}"))?;
    let index_row = index
        .lines()
        .find(|line| line.starts_with(&format!("| [{folder_id}]")))
        .unwrap_or("");
    let normalized = format!("{info}\n{index_row}").to_lowercase();
    let archived = normalized.contains("studio archiv");
    let missing = normalized.contains("brouillon capcut absent")
        || normalized.contains("brouillon capcut est absent")
        || normalized.contains("aucun brouillon capcut");
    let replacement_pending = normalized.contains("remplacement en attente")
        || normalized.contains("remplacement explicite en attente");
    Ok(archived && missing && replacement_pending)
}

fn verify_projection_matches_material(
    root: &Path,
    material: &FingerprintMaterial,
    projects: &[ProjectRegistryProjection],
) -> Result<(), String> {
    if material.canonical_projects.len() != projects.len()
        || material.studio_projects.len() != projects.len()
    {
        return Err(
            "Le snapshot du reçu n’a pas un nombre identique de dossiers et projets Studio."
                .to_owned(),
        );
    }
    let canonical = material
        .canonical_projects
        .iter()
        .map(|value| Ok((text_field(value, "folderId")?.to_owned(), value)))
        .collect::<Result<std::collections::HashMap<_, _>, String>>()?;
    let studio = material
        .studio_projects
        .iter()
        .map(|value| Ok((text_field(value, "projectId")?.to_owned(), value)))
        .collect::<Result<std::collections::HashMap<_, _>, String>>()?;
    if canonical.len() != projects.len() || studio.len() != projects.len() {
        return Err("Le snapshot du reçu contient des folderId ou projectId en double.".to_owned());
    }
    let mut capcut = std::collections::HashMap::new();
    for draft in &material.capcut_projects {
        let draft_id = text_field(draft, "draftId")?.to_owned();
        let name = text_field(draft, "name")?.to_owned();
        if capcut.insert(draft_id.clone(), name).is_some() {
            return Err(format!("L’inventaire CapCut répète le draftId {draft_id}."));
        }
    }
    for project in projects {
        let source = canonical.get(&project.folder_id).ok_or_else(|| {
            format!(
                "Le dossier {} est absent du snapshot canonique du reçu.",
                project.folder_id
            )
        })?;
        let studio_project = studio.get(&project.project_id).ok_or_else(|| {
            format!(
                "Le projet {} est absent du snapshot Studio du reçu.",
                project.project_id
            )
        })?;
        let source_project_id = text_field(source, "projectId")?;
        let source_title = text_field(source, "title")?;
        let source_draft_id = text_field(source, "draftId")?;
        let studio_title = text_field(studio_project, "title")?;
        let studio_draft_id = text_field(studio_project, "draftId")?;
        let archived = studio_project
            .get("archived")
            .and_then(serde_json::Value::as_bool)
            .ok_or_else(|| "Le snapshot Studio ne contient pas l’état d’archive.".to_owned())?;
        if source_project_id != project.project_id
            || source_title != project.title
            || source_draft_id != project.draft_id.as_deref().unwrap_or("")
            || studio_title != project.title
            || studio_draft_id != project.draft_id.as_deref().unwrap_or("")
            || archived != project.archived
        {
            return Err(format!(
                "L’identité du projet {} ne correspond pas aux sources du matériau d’empreinte.",
                project.folder_id
            ));
        }
        let live_title = project
            .draft_id
            .as_ref()
            .and_then(|draft_id| capcut.get(draft_id))
            .map(String::as_str);
        let expected_status = match (project.draft_id.as_deref(), live_title) {
            (Some(_), Some(title)) if title == project.title => "verified",
            (Some(_), Some(_)) => "blocked",
            (Some(_), None) if archived => {
                if project.link_status == "archived_unavailable"
                    && !archived_absence_is_documented(root, &project.folder_id)?
                {
                    return Err(format!(
                        "L’exception CapCut absente du projet archivé {} n’est pas documentée dans Info.md et Index.md.",
                        project.folder_id
                    ));
                }
                if !matches!(
                    project.link_status.as_str(),
                    "archived_unavailable" | "blocked"
                ) {
                    return Err(format!(
                        "Le brouillon archivé absent de {} doit être bloqué ou documenté comme indisponible.",
                        project.folder_id
                    ));
                }
                project.link_status.as_str()
            }
            (Some(_), None) => "missing",
            (None, None) if archived => {
                if project.link_status == "archived_unavailable"
                    && !archived_absence_is_documented(root, &project.folder_id)?
                {
                    return Err(format!(
                        "L’exception CapCut absente du projet archivé {} n’est pas documentée dans Info.md et Index.md.",
                        project.folder_id
                    ));
                }
                if !matches!(
                    project.link_status.as_str(),
                    "archived_unavailable" | "blocked"
                ) {
                    return Err(format!(
                        "Le projet archivé {} sans draftId doit être bloqué ou documenté comme indisponible.",
                        project.folder_id
                    ));
                }
                project.link_status.as_str()
            }
            _ => {
                return Err(format!(
                    "Le projet actif {} n’a pas de draftId CapCut.",
                    project.folder_id
                ));
            }
        };
        if project.link_status != expected_status {
            return Err(format!(
                "Le statut de liaison {} ne correspond pas à l’inventaire CapCut observé.",
                project.folder_id
            ));
        }
        if project.link_status != "verified"
            && project.link_issue.as_deref().is_none_or(str::is_empty)
        {
            return Err(format!(
                "Le projet {} est bloqué sans motif explicite.",
                project.folder_id
            ));
        }
        if project.observed_capcut_title.as_deref() != live_title {
            return Err(format!(
                "Le titre CapCut observé ne correspond pas au snapshot pour {}.",
                project.folder_id
            ));
        }
    }
    Ok(())
}

fn verify_scheduler_lease() -> Result<(), String> {
    let lease_json = std::env::var("TRACK_CONTENT_RESOURCE_LEASE")
        .map_err(|_| "La projection exige le bail du scheduler partagé.".to_owned())?;
    let scheduler_dir = crate::worktree_runtime::resource_scheduler_dir()?;
    let inherited: LeaseRecord = serde_json::from_str(&lease_json)
        .map_err(|error| format!("Le bail scheduler hérité est invalide : {error}"))?;
    if !inherited
        .resources
        .locks
        .iter()
        .any(|lock| lock == "project-registry-write")
    {
        return Err("Le bail scheduler ne détient pas project-registry-write.".to_owned());
    }
    let lease_path = scheduler_dir
        .join("leases")
        .join(format!("{}.json", inherited.id));
    let mut persisted = None;
    for _ in 0..40 {
        let candidate: LeaseRecord =
            serde_json::from_slice(&fs::read(&lease_path).map_err(|error| {
                format!("Le bail scheduler a expiré avant la projection : {error}")
            })?)
            .map_err(|error| format!("Le bail scheduler enregistré est illisible : {error}"))?;
        if candidate.pids.contains(&std::process::id()) {
            persisted = Some(candidate);
            break;
        }
        thread::sleep(Duration::from_millis(50));
    }
    let Some(persisted) = persisted else {
        return Err(
            "Le PID courant n’est pas enregistré dans le bail scheduler partagé.".to_owned(),
        );
    };
    if persisted.id != inherited.id
        || !persisted
            .resources
            .locks
            .iter()
            .any(|lock| lock == "project-registry-write")
    {
        return Err("Le bail scheduler partagé n’est pas actif pour la projection.".to_owned());
    }
    Ok(())
}

pub fn apply_request(request: ProjectionRequest) -> Result<ProjectRegistrySyncReceipt, String> {
    if request.schema_version != 1 {
        return Err("La version du reçu de projection n’est pas prise en charge.".to_owned());
    }
    verify_scheduler_lease()?;
    let root = canonical_root()?;
    let request_root = PathBuf::from(&request.canonical_project_root)
        .canonicalize()
        .map_err(|error| format!("La racine project/ du reçu est inaccessible : {error}"))?;
    if root != request_root {
        return Err("La racine project/ du reçu ne correspond pas à la source canonique de cette installation.".to_owned());
    }
    let computed_fingerprint = format!(
        "{:x}",
        Sha256::digest(request.fingerprint_material.as_bytes())
    );
    if computed_fingerprint != request.source_fingerprint {
        return Err("L’empreinte du reçu de synchronisation est invalide.".to_owned());
    }
    let material: FingerprintMaterial = serde_json::from_str(&request.fingerprint_material)
        .map_err(|error| format!("Le matériau d’empreinte est invalide : {error}"))?;
    if material.schema_version != 1
        || PathBuf::from(&material.canonical_project_root)
            .canonicalize()
            .ok()
            .as_deref()
            != Some(root.as_path())
        || material.projection != request.projects
        || material.canonical_projects.is_empty()
        || material.studio_projects.is_empty()
    {
        return Err(
            "Le reçu ne correspond pas au snapshot complet des sources vérifiées.".to_owned(),
        );
    }
    verify_projection_matches_material(&root, &material, &request.projects)?;
    verify_canonical_projects(&root, &request.projects)?;

    let mut database = Database::open()?;
    database.apply_project_registry_projection(
        &root.display().to_string(),
        &request.source_fingerprint,
        &request.projects,
    )
}

#[cfg(test)]
mod tests {
    use super::read_canonical_projects_for_display_at;

    #[test]
    fn explicit_active_status_overrides_historical_archived_link_state() {
        let tmp_root = std::env::temp_dir().join(format!(
            "track_content_s1_unarchive_{}",
            std::process::id()
        ));
        let proj_dir = tmp_root.join("20261209");
        std::fs::create_dir_all(&proj_dir).expect("create temp project dir");
        std::fs::write(
            proj_dir.join("Info.md"),
            "# Demo\n- Identifiant Studio (`projectId`) : proj-1\n- Titre exact du projet : Demo\n- État de la liaison : Studio archivé (ancien)\n- Statut du projet : actif\n",
        )
        .expect("write Info.md");

        let (rows, _) = read_canonical_projects_for_display_at(&tmp_root, &[]).expect("read");
        assert_eq!(rows.len(), 1);
        assert!(!rows[0].archived);
        let _ = std::fs::remove_dir_all(&tmp_root);
    }
}
