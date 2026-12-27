//! Lecture en lecture seule et import explicite des projets depuis la base D1 locale.

use super::{
    D1ImportPreview, D1ImportReport, D1ProjectPreview, current_time_ms, parse_iso_timestamp_ms,
    sha256,
};
use crate::storage::Database;
use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior, params};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum D1LinkDisposition {
    None,
    Safe,
    Blocked,
}

#[derive(Clone)]
pub(super) struct D1Project {
    pub(super) project_id: String,
    pub(super) title: String,
    pub(super) archived_at_ms: Option<i64>,
    pub(super) project_json: String,
    pub(super) fingerprint: String,
    pub(super) draft_id: Option<String>,
    pub(super) capcut_title: Option<String>,
    pub(super) link_issue: Option<String>,
    pub(super) history: Vec<D1HistoryRevision>,
}

#[derive(Clone)]
pub(super) struct D1HistoryRevision {
    pub(super) source_revision: i64,
    pub(super) title: String,
    pub(super) document_json: String,
    pub(super) created_at: String,
    pub(super) fingerprint: String,
    pub(super) created_at_ms: i64,
}

pub(super) struct D1Snapshot {
    pub(super) source: PathBuf,
    pub(super) fingerprint: String,
    pub(super) projects: Vec<D1Project>,
}

pub(super) fn read_snapshot(path: &Path) -> Result<D1Snapshot, String> {
    let source_path = path.canonicalize().map_err(|error| {
        format!(
            "Impossible de résoudre la base D1 {} : {error}",
            path.display()
        )
    })?;
    if !source_path.is_file() {
        return Err(format!(
            "La source D1 n'est pas un fichier : {}.",
            source_path.display()
        ));
    }
    let connection = Connection::open_with_flags(
        &source_path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|error| format!("Impossible d'ouvrir la base D1 en lecture seule : {error}"))?;
    // Keep project rows and their historical checkpoints on one SQLite read
    // snapshot so a concurrent D1 update cannot produce a mixed fingerprint.
    let transaction = connection
        .unchecked_transaction()
        .map_err(|error| format!("Impossible d'ouvrir l'instantané de lecture D1 : {error}"))?;
    let table_exists: bool = transaction
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='content_production_projects')",
            [],
            |row| row.get(0),
        )
        .map_err(|error| format!("Impossible de vérifier le schéma D1 : {error}"))?;
    if !table_exists {
        return Err("La source ne contient pas la table content_production_projects.".to_owned());
    }

    let mut statement = transaction
        .prepare(
            "SELECT owner_user_id, project_id, title, project_json FROM content_production_projects ORDER BY project_id",
        )
        .map_err(|error| format!("Impossible de préparer la lecture des projets D1 : {error}"))?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        })
        .map_err(|error| format!("Impossible de lire les projets D1 : {error}"))?;
    let mut owners = HashSet::new();
    let mut projects = Vec::new();
    for row in rows {
        let (owner, project_id, column_title, project_json) =
            row.map_err(|error| format!("Une ligne projet D1 est illisible : {error}"))?;
        owners.insert(owner);
        if project_id.trim().is_empty() {
            return Err(
                "Un projet D1 ne possède pas de project_id; l'import est arrêté sans écriture."
                    .to_owned(),
            );
        }
        let content: Value = serde_json::from_str(&project_json).map_err(|error| {
            format!("Le projet D1 {project_id} contient un JSON invalide : {error}")
        })?;
        let content_id = content
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let content_title = content
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if content_id != project_id || content_title != column_title {
            return Err(format!(
                "L'identité du projet D1 {project_id} diffère entre ses colonnes et son JSON; l'import est arrêté."
            ));
        }
        let archived_at_ms = match content.get("archivedAt") {
            None | Some(Value::Null) => None,
            Some(Value::String(value)) if value.trim().is_empty() => None,
            Some(Value::String(value)) => Some(parse_iso_timestamp_ms(value).ok_or_else(|| {
                format!(
                    "Le projet D1 {project_id} contient une date d’archivage invalide; l’import est arrêté."
                )
            })?),
            Some(_) => {
                return Err(format!(
                    "Le projet D1 {project_id} contient un champ archivedAt invalide; l’import est arrêté."
                ));
            }
        };

        let links = content
            .get("capcutDrafts")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let (draft_id, capcut_title, link_issue) = match links.as_slice() {
            [] => (None, None, None),
            [link] => {
                let draft = link
                    .get("draftId")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .trim()
                    .to_owned();
                let capcut_title = link
                    .get("label")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
                if draft.is_empty() {
                    (
                        None,
                        Some(capcut_title),
                        Some("draftId manquant".to_owned()),
                    )
                } else if capcut_title != column_title {
                    (
                        Some(draft),
                        Some(capcut_title),
                        Some("titre CapCut différent du titre Studio exact".to_owned()),
                    )
                } else {
                    (Some(draft), Some(capcut_title), None)
                }
            }
            _ => (
                None,
                None,
                Some("plusieurs liaisons CapCut déclarées pour un projet".to_owned()),
            ),
        };
        projects.push(D1Project {
            project_id,
            title: column_title,
            archived_at_ms,
            fingerprint: sha256(project_json.as_bytes()),
            project_json,
            draft_id,
            capcut_title,
            link_issue,
            history: Vec::new(),
        });
    }
    drop(statement);
    if owners.len() > 1 {
        return Err(format!(
            "La base D1 contient {} propriétaires. Importer plusieurs espaces utilisateur ensemble est refusé.",
            owners.len()
        ));
    }
    if projects.is_empty() {
        return Err("La source D1 ne contient aucun projet de production à importer.".to_owned());
    }
    let owner_user_id = owners
        .iter()
        .next()
        .expect("un projet D1 possède un propriétaire");
    let history_table_exists: bool = transaction
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='production_document_history')",
            [],
            |row| row.get(0),
        )
        .map_err(|error| format!("Impossible de vérifier l'historique D1 : {error}"))?;
    if history_table_exists {
        let mut history_statement = transaction
            .prepare(
                "SELECT revision, document_json, created_at FROM production_document_history WHERE owner_user_id=?1 AND kind='project' AND document_id=?2 ORDER BY revision ASC",
            )
            .map_err(|error| {
                format!("Impossible de préparer la lecture de l'historique D1 : {error}")
            })?;
        for project in &mut projects {
            let rows = history_statement
                .query_map(params![owner_user_id, project.project_id], |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                    ))
                })
                .map_err(|error| {
                    format!(
                        "Impossible de lire l'historique D1 du projet {} : {error}",
                        project.project_id
                    )
                })?;
            for row in rows {
                let (source_revision, document_json, created_at) = row.map_err(|error| {
                    format!(
                        "Une version historique du projet D1 {} est illisible : {error}",
                        project.project_id
                    )
                })?;
                let content: Value = serde_json::from_str(&document_json).map_err(|error| {
                    format!(
                        "Une version historique du projet D1 {} contient un JSON invalide : {error}",
                        project.project_id
                    )
                })?;
                let content_id = content
                    .get("projectId")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let title = content
                    .get("title")
                    .and_then(Value::as_str)
                    .filter(|title| !title.trim().is_empty())
                    .ok_or_else(|| {
                        format!(
                            "Une version historique du projet D1 {} ne possède pas de titre.",
                            project.project_id
                        )
                    })?;
                if content_id != project.project_id {
                    return Err(format!(
                        "L'identité de la version historique D1 {} diffère de son document_id; l'import est arrêté.",
                        project.project_id
                    ));
                }
                let created_at_ms = parse_iso_timestamp_ms(&created_at).ok_or_else(|| {
                    format!(
                        "La date de la version historique D1 {} est invalide; l'import est arrêté sans écriture.",
                        project.project_id
                    )
                })?;
                let row_fingerprint = serde_json::to_vec(&serde_json::json!({
                    "owner_user_id": owner_user_id,
                    "kind": "project",
                    "document_id": project.project_id,
                    "revision": source_revision,
                    "document_json": document_json,
                    "created_at": created_at,
                }))
                .map_err(|error| {
                    format!("Impossible d'empreindre une version historique D1 : {error}")
                })?;
                project.history.push(D1HistoryRevision {
                    source_revision,
                    title: title.to_owned(),
                    document_json,
                    created_at,
                    fingerprint: sha256(&row_fingerprint),
                    created_at_ms,
                });
            }
        }
    }
    let fingerprint_rows = projects
        .iter()
        .map(|project| {
            serde_json::json!({
                "owner_user_id": owner_user_id,
                "project_id": project.project_id,
                "title": project.title,
                "project_json": project.project_json,
                "history": project.history.iter().map(|history| serde_json::json!({
                    "owner_user_id": owner_user_id,
                    "kind": "project",
                    "document_id": project.project_id,
                    "revision": history.source_revision,
                    "document_json": history.document_json,
                    "created_at": history.created_at,
                })).collect::<Vec<_>>(),
            })
        })
        .collect::<Vec<_>>();
    let fingerprint_source = serde_json::to_vec(
        &serde_json::json!({ "schema_version": 1, "projects": fingerprint_rows }),
    )
    .map_err(|error| format!("Impossible de calculer l'empreinte de la source D1 : {error}"))?;
    transaction
        .commit()
        .map_err(|error| format!("Impossible de terminer l'instantané de lecture D1 : {error}"))?;
    Ok(D1Snapshot {
        source: source_path,
        fingerprint: sha256(&fingerprint_source),
        projects,
    })
}

fn preview_d1_link(
    connection: &Connection,
    project: &D1Project,
    duplicate_drafts: &HashSet<String>,
) -> Result<(String, D1LinkDisposition), String> {
    let existing_project_link: Option<(String, String, String)> = connection
        .query_row(
            "SELECT draft_id,studio_title,capcut_title FROM capcut_links WHERE project_id=?1",
            [&project.project_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()
        .map_err(|error| {
            format!(
                "Impossible de vérifier la liaison CapCut du projet {} : {error}",
                project.project_id
            )
        })?;

    if let Some(issue) = &project.link_issue {
        return Ok((format!("bloquée : {issue}"), D1LinkDisposition::Blocked));
    }

    let Some(draft_id) = project.draft_id.as_deref() else {
        if let Some((_, studio_title, capcut_title)) = existing_project_link {
            if studio_title != project.title || capcut_title != project.title {
                return Ok((
                    "bloquée : le titre D1 invaliderait la liaison CapCut locale existante"
                        .to_owned(),
                    D1LinkDisposition::Blocked,
                ));
            }
            return Ok((
                "aucune liaison D1 déclarée; liaison locale conservée".to_owned(),
                D1LinkDisposition::None,
            ));
        }
        return Ok((
            "aucune liaison déclarée".to_owned(),
            D1LinkDisposition::None,
        ));
    };

    if duplicate_drafts.contains(draft_id) {
        return Ok((
            "bloquée : draftId partagé dans la source".to_owned(),
            D1LinkDisposition::Blocked,
        ));
    }

    if let Some((linked_draft, studio_title, capcut_title)) = existing_project_link {
        if linked_draft != draft_id {
            return Ok((
                "bloquée : le projet est déjà lié à un autre draftId CapCut".to_owned(),
                D1LinkDisposition::Blocked,
            ));
        }
        if studio_title != project.title || capcut_title != project.title {
            return Ok((
                "bloquée : les titres de la liaison locale diffèrent du titre D1".to_owned(),
                D1LinkDisposition::Blocked,
            ));
        }
        return Ok((
            "déjà liée au même brouillon avec le titre exact".to_owned(),
            D1LinkDisposition::Safe,
        ));
    }

    let draft_owner: Option<String> = connection
        .query_row(
            "SELECT project_id FROM capcut_links WHERE draft_id=?1",
            [draft_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| {
            format!("Impossible de vérifier l'unicité du brouillon CapCut {draft_id} : {error}")
        })?;
    if let Some(owner) = draft_owner {
        return Ok((
            format!("bloquée : draftId déjà lié au projet {owner}"),
            D1LinkDisposition::Blocked,
        ));
    }

    Ok((
        "titre exact et unicité validés".to_owned(),
        D1LinkDisposition::Safe,
    ))
}

fn preview_d1_import_snapshot(
    connection: &Connection,
    snapshot: &D1Snapshot,
) -> Result<D1ImportPreview, String> {
    let mut d1_drafts: HashMap<&str, &str> = HashMap::new();
    let mut duplicate_drafts = HashSet::new();
    for project in &snapshot.projects {
        if let Some(draft_id) = project.draft_id.as_deref()
            && d1_drafts
                .insert(draft_id, project.project_id.as_str())
                .is_some()
        {
            duplicate_drafts.insert(draft_id.to_owned());
        }
    }

    let mut preview_projects = Vec::with_capacity(snapshot.projects.len());
    let mut new_projects = 0;
    let mut unchanged_projects = 0;
    let mut new_d1_revisions = 0;
    let mut local_conflicts = 0;
    let mut safe_links = 0;
    let mut blocked_links = 0;
    let mut active_projects = 0;
    let mut archived_projects = 0;
    for project in &snapshot.projects {
        if project.archived_at_ms.is_some() {
            archived_projects += 1;
        } else {
            active_projects += 1;
        }
        let current: Option<(i64, String, String)> = connection
            .query_row(
                "SELECT current_revision, title, source FROM projects WHERE project_id=?1",
                [&project.project_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(|error| {
                format!(
                    "Impossible de comparer le projet local {} : {error}",
                    project.project_id
                )
            })?;
        let (import_action, issue) = match current {
            None => {
                new_projects += 1;
                ("nouveau", None)
            }
            Some((revision, local_title, source)) => {
                let local_fingerprint: Option<String> = connection
                    .query_row(
                        "SELECT source_fingerprint FROM project_revisions WHERE project_id=?1 AND revision=?2",
                        params![project.project_id, revision],
                        |row| row.get(0),
                    )
                    .optional()
                    .map_err(|error| {
                        format!(
                            "Impossible de comparer la révision locale {} : {error}",
                            project.project_id
                        )
                    })?
                    .flatten();
                if local_fingerprint.as_deref() == Some(project.fingerprint.as_str()) {
                    unchanged_projects += 1;
                    ("identique", None)
                } else {
                    new_d1_revisions += 1;
                    if source == "d1" && local_title == project.title {
                        ("nouvelle révision D1", None)
                    } else {
                        local_conflicts += 1;
                        (
                            "conflit conservé comme révision",
                            Some(
                                "une version locale divergente sera conservée pour comparaison"
                                    .to_owned(),
                            ),
                        )
                    }
                }
            }
        };

        let (link_status, link_disposition) =
            preview_d1_link(connection, project, &duplicate_drafts)?;
        match link_disposition {
            D1LinkDisposition::None => {}
            D1LinkDisposition::Safe => safe_links += 1,
            D1LinkDisposition::Blocked => blocked_links += 1,
        }
        preview_projects.push(D1ProjectPreview {
            project_id: project.project_id.clone(),
            title: project.title.clone(),
            archived: project.archived_at_ms.is_some(),
            draft_id: project.draft_id.clone(),
            link_status,
            import_action: import_action.to_owned(),
            issue,
        });
    }
    Ok(D1ImportPreview {
        schema_version: 1,
        source: snapshot.source.display().to_string(),
        source_fingerprint: snapshot.fingerprint.clone(),
        project_count: snapshot.projects.len(),
        active_projects,
        archived_projects,
        history_revisions_found: snapshot
            .projects
            .iter()
            .map(|project| project.history.len())
            .sum(),
        new_projects,
        unchanged_projects,
        new_d1_revisions,
        local_conflicts,
        safe_links,
        blocked_links,
        projects: preview_projects,
    })
}

impl Database {
    pub fn preview_d1_import(&self, path: &Path) -> Result<D1ImportPreview, String> {
        let snapshot = read_snapshot(path)?;
        preview_d1_import_snapshot(&self.connection, &snapshot)
    }

    pub fn apply_d1_import(
        &mut self,
        path: &Path,
        expected_fingerprint: &str,
    ) -> Result<D1ImportReport, String> {
        let snapshot = read_snapshot(path)?;
        if snapshot.fingerprint != expected_fingerprint {
            return Err("La base D1 a changé depuis l'aperçu. Actualise le rapport avant de confirmer l'import.".to_owned());
        }
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| format!("Impossible de réserver l'import D1 : {error}"))?;
        let previous_report: Option<String> = transaction
            .query_row(
                "SELECT report_json FROM import_receipts WHERE source_kind='d1' AND source_fingerprint=?1",
                [&snapshot.fingerprint],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| {
                format!("Impossible de vérifier le reçu d'import précédent : {error}")
            })?;
        if previous_report.is_some() {
            let mut archive_states_updated = 0;
            for project in &snapshot.projects {
                let current: Option<(i64, Option<i64>, Option<String>, String)> = transaction
                    .query_row(
                        "SELECT p.current_revision,p.archived_at_ms,r.source_fingerprint,p.source
                         FROM projects p JOIN project_revisions r
                         ON r.project_id=p.project_id AND r.revision=p.current_revision
                         WHERE p.project_id=?1",
                        [&project.project_id],
                        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
                    )
                    .optional()
                    .map_err(|error| {
                        format!(
                            "Impossible de vérifier l’état archivé du projet {} : {error}",
                            project.project_id
                        )
                    })?;
                if let Some((_revision, current_archive, current_fingerprint, _source)) = current
                    && current_fingerprint.as_deref() == Some(project.fingerprint.as_str())
                    && current_archive != project.archived_at_ms
                {
                    transaction
                        .execute(
                            "UPDATE projects SET archived_at_ms=?2 WHERE project_id=?1",
                            params![project.project_id, project.archived_at_ms],
                        )
                        .map_err(|error| {
                            format!(
                                "Impossible de synchroniser l’archive du projet {} : {error}",
                                project.project_id
                            )
                        })?;
                    archive_states_updated += 1;
                }
            }
            transaction.commit().map_err(|error| {
                format!("Impossible de valider la reprise idempotente D1 : {error}")
            })?;
            return Ok(D1ImportReport {
                schema_version: 1,
                source_fingerprint: snapshot.fingerprint,
                projects_imported: 0,
                revisions_added: 0,
                history_revisions_added: 0,
                links_added: 0,
                conflicts_preserved: 0,
                blocked_links: 0,
                archive_states_updated,
                idempotent_replay: true,
            });
        }

        let preview = preview_d1_import_snapshot(&transaction, &snapshot)?;
        let mut report = D1ImportReport {
            schema_version: 1,
            source_fingerprint: snapshot.fingerprint.clone(),
            projects_imported: 0,
            revisions_added: 0,
            history_revisions_added: 0,
            links_added: 0,
            conflicts_preserved: preview.local_conflicts,
            blocked_links: preview.blocked_links,
            archive_states_updated: 0,
            idempotent_replay: false,
        };
        let now = current_time_ms();
        let mut seen_source_drafts = HashSet::new();
        let mut duplicate_source_drafts = HashSet::new();
        for project in &snapshot.projects {
            if let Some(draft_id) = project.draft_id.as_deref()
                && !seen_source_drafts.insert(draft_id.to_owned())
            {
                duplicate_source_drafts.insert(draft_id.to_owned());
            }
        }
        let mut used_drafts: HashSet<String> = HashSet::new();
        for project in &snapshot.projects {
            let current: Option<(i64, String, String, Option<i64>)> = transaction
                .query_row(
                    "SELECT current_revision, title, source, archived_at_ms FROM projects WHERE project_id=?1",
                    [&project.project_id],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
                )
                .optional()
                .map_err(|error| {
                    format!(
                        "Impossible de relire le projet local {} : {error}",
                        project.project_id
                    )
                })?;
            let revision = match current {
                None => {
                    transaction
                        .execute(
                            "INSERT INTO projects(project_id,title,current_revision,source,created_at_ms,updated_at_ms,archived_at_ms) VALUES(?1,?2,1,'d1',?3,?3,?4)",
                            params![project.project_id, project.title, now, project.archived_at_ms],
                        )
                        .map_err(|error| {
                            format!("Impossible d'importer le projet {} : {error}", project.project_id)
                        })?;
                    transaction
                        .execute(
                            "INSERT INTO project_revisions(project_id,revision,title,content_json,source,source_fingerprint,created_at_ms) VALUES(?1,1,?2,?3,'d1',?4,?5)",
                            params![
                                project.project_id,
                                project.title,
                                project.project_json,
                                project.fingerprint,
                                now
                            ],
                        )
                        .map_err(|error| {
                            format!(
                                "Impossible d'enregistrer la révision D1 {} : {error}",
                                project.project_id
                            )
                        })?;
                    report.projects_imported += 1;
                    1
                }
                Some((current_revision, current_title, current_source, current_archive)) => {
                    let current_fingerprint: Option<String> = transaction
                        .query_row(
                            "SELECT source_fingerprint FROM project_revisions WHERE project_id=?1 AND revision=?2",
                            params![project.project_id, current_revision],
                            |row| row.get(0),
                        )
                        .optional()
                        .map_err(|error| {
                            format!(
                                "Impossible de lire la révision du projet {} : {error}",
                                project.project_id
                            )
                        })?
                        .flatten();
                    if current_fingerprint.as_deref() == Some(project.fingerprint.as_str()) {
                        if current_archive != project.archived_at_ms {
                            transaction
                                .execute(
                                    "UPDATE projects SET archived_at_ms=?2 WHERE project_id=?1",
                                    params![project.project_id, project.archived_at_ms],
                                )
                                .map_err(|error| {
                                    format!(
                                        "Impossible de synchroniser l’archive du projet {} : {error}",
                                        project.project_id
                                    )
                                })?;
                            report.archive_states_updated += 1;
                        }
                        current_revision
                    } else {
                        let next_revision: i64 = transaction
                            .query_row(
                                "SELECT COALESCE(MAX(revision),0)+1 FROM project_revisions WHERE project_id=?1",
                                [&project.project_id],
                                |row| row.get(0),
                            )
                            .map_err(|error| {
                                format!("Impossible de numéroter une révision D1 : {error}")
                            })?;
                        transaction
                            .execute(
                                "INSERT INTO project_revisions(project_id,revision,title,content_json,source,source_fingerprint,created_at_ms) VALUES(?1,?2,?3,?4,'d1',?5,?6)",
                                params![
                                    project.project_id,
                                    next_revision,
                                    project.title,
                                    project.project_json,
                                    project.fingerprint,
                                    now
                                ],
                            )
                            .map_err(|error| {
                                format!(
                                    "Impossible de conserver la version D1 de {} : {error}",
                                    project.project_id
                                )
                            })?;
                        // D1 remains the current version whenever it changes. Local or
                        // browser versions stay beside it for comparison.
                        let _keep_conflicting_local_revision =
                            current_source != "d1" || current_title != project.title;
                        transaction
                            .execute(
                                "UPDATE projects SET current_revision=?2,title=?3,source='d1',updated_at_ms=?4,archived_at_ms=?5 WHERE project_id=?1",
                                params![
                                    project.project_id,
                                    next_revision,
                                    project.title,
                                    now,
                                    project.archived_at_ms
                                ],
                            )
                            .map_err(|error| {
                                format!(
                                    "Impossible d'activer la nouvelle révision D1 de {} : {error}",
                                    project.project_id
                                )
                            })?;
                        if current_archive != project.archived_at_ms {
                            report.archive_states_updated += 1;
                        }
                        report.revisions_added += 1;
                        next_revision
                    }
                }
            };
            let _ = revision;

            for history in &project.history {
                let already_imported: bool = transaction
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM project_revisions WHERE project_id=?1 AND source='d1-history' AND source_fingerprint=?2)",
                        params![project.project_id, history.fingerprint],
                        |row| row.get(0),
                    )
                    .map_err(|error| {
                        format!(
                            "Impossible de vérifier la version historique D1 {} : {error}",
                            project.project_id
                        )
                    })?;
                if already_imported {
                    continue;
                }
                let next_revision: i64 = transaction
                    .query_row(
                        "SELECT COALESCE(MAX(revision),0)+1 FROM project_revisions WHERE project_id=?1",
                        [&project.project_id],
                        |row| row.get(0),
                    )
                    .map_err(|error| {
                        format!(
                            "Impossible de numéroter une version historique D1 {} : {error}",
                            project.project_id
                        )
                    })?;
                transaction
                    .execute(
                        "INSERT INTO project_revisions(project_id,revision,title,content_json,source,source_fingerprint,created_at_ms) VALUES(?1,?2,?3,?4,'d1-history',?5,?6)",
                        params![
                            project.project_id,
                            next_revision,
                            history.title,
                            history.document_json,
                            history.fingerprint,
                            history.created_at_ms
                        ],
                    )
                    .map_err(|error| {
                        format!(
                            "Impossible de conserver la version historique D1 {} : {error}",
                            project.project_id
                        )
                    })?;
                report.revisions_added += 1;
                report.history_revisions_added += 1;
            }

            if project.link_issue.is_some() {
                continue;
            }
            let (Some(draft_id), Some(capcut_title)) =
                (project.draft_id.as_deref(), project.capcut_title.as_deref())
            else {
                continue;
            };
            if capcut_title != project.title
                || duplicate_source_drafts.contains(draft_id)
                || !used_drafts.insert(draft_id.to_owned())
            {
                continue;
            }
            let project_link: Option<String> = transaction
                .query_row(
                    "SELECT draft_id FROM capcut_links WHERE project_id=?1",
                    [&project.project_id],
                    |row| row.get(0),
                )
                .optional()
                .map_err(|error| {
                    format!("Impossible de vérifier la liaison actuelle du projet : {error}")
                })?;
            let draft_owner: Option<String> = transaction
                .query_row(
                    "SELECT project_id FROM capcut_links WHERE draft_id=?1",
                    [draft_id],
                    |row| row.get(0),
                )
                .optional()
                .map_err(|error| {
                    format!("Impossible de vérifier l'unicité du brouillon : {error}")
                })?;
            if project_link.as_deref() == Some(draft_id) {
                continue;
            }
            if project_link.is_some() || draft_owner.is_some() {
                continue;
            }
            transaction
                .execute(
                    "INSERT INTO capcut_links(project_id,draft_id,studio_title,capcut_title,linked_at_ms) VALUES(?1,?2,?3,?3,?4)",
                    params![project.project_id, draft_id, project.title, now],
                )
                .map_err(|error| {
                    format!(
                        "Impossible d'enregistrer la liaison CapCut exacte de {} : {error}",
                        project.project_id
                    )
                })?;
            report.links_added += 1;
        }

        let report_json = serde_json::to_string_pretty(&report)
            .map_err(|error| format!("Impossible de sérialiser le rapport d'import : {error}"))?;
        transaction
            .execute(
                "INSERT INTO import_receipts(import_id,source_kind,source_fingerprint,source_ref,report_json,imported_at_ms) VALUES(?1,'d1',?2,?3,?4,?5)",
                params![
                    format!("d1-{}", snapshot.fingerprint),
                    snapshot.fingerprint,
                    snapshot.source.display().to_string(),
                    report_json,
                    now
                ],
            )
            .map_err(|error| format!("Impossible d'enregistrer le reçu d'import D1 : {error}"))?;
        transaction
            .commit()
            .map_err(|error| format!("Impossible de valider l'import D1 : {error}"))?;
        Ok(report)
    }
}
