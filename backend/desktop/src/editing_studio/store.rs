use rusqlite::{OptionalExtension, Transaction, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{fs, path::PathBuf};

use crate::{
    desktop_data,
    storage::{Database, ProjectRegistryProjection},
};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Render {
    pub render_id: String,
    pub project_id: String,
    pub name: String,
    pub created_at_ms: i64,
    pub latest_version: Option<Version>,
    pub open_comment_count: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Version {
    pub version_id: String,
    pub render_id: String,
    pub version_number: i64,
    pub previous_version_id: Option<String>,
    pub storage_path: String,
    pub sha256: String,
    pub duration_us: i64,
    pub width: u32,
    pub height: u32,
    pub frame_count: u64,
    pub fps_num: u32,
    pub fps_den: u32,
    pub time_base_num: u32,
    pub time_base_den: u32,
    pub codec: String,
    pub origin: String,
    pub artifact_id: Option<String>,
    pub correction_batch_id: Option<String>,
    pub created_at_ms: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Comment {
    pub comment_id: String,
    pub version_id: String,
    pub frame_index: u64,
    pub pts: i64,
    pub time_base_num: u32,
    pub time_base_den: u32,
    pub timestamp_us: i64,
    pub proof_path: String,
    pub proof_sha256: String,
    pub body: String,
    pub status: String,
    pub revision: u64,
    pub selected_for_batch: bool,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
    pub correction: Option<CorrectionItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meta: Option<super::review_live::CommentReviewMeta>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CommentDraft {
    pub project_id: String,
    pub version_id: String,
    pub frame_index: u64,
    pub pts: i64,
    pub time_base_num: u32,
    pub time_base_den: u32,
    pub timestamp_us: i64,
    pub proof_path: String,
    pub proof_sha256: String,
    pub body: String,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CorrectionBatch {
    pub batch_id: String,
    pub request_id: String,
    pub project_id: String,
    pub base_version_id: String,
    pub general_instruction: String,
    pub status: String,
    pub agent_id: Option<String>,
    pub lease_expires_at_ms: Option<i64>,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
    pub items: Vec<BatchItem>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BatchItem {
    pub comment_id: String,
    pub comment_revision: u64,
    pub frozen_comment_json: Value,
    pub result_status: Option<String>,
    pub explanation: Option<String>,
    pub verification_frame_index: Option<u64>,
    pub verification_pts: Option<i64>,
    pub verification_time_us: Option<i64>,
    pub blocked_reason: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CorrectionResult {
    pub comment_id: String,
    pub comment_revision: u64,
    pub outcome: String,
    #[serde(default)]
    pub explanation: Option<String>,
    #[serde(default)]
    pub verification_frame_index: Option<u64>,
    #[serde(default)]
    pub verification_pts: Option<i64>,
    #[serde(default)]
    pub verification_time_us: Option<i64>,
    #[serde(default)]
    pub blocked_reason: Option<String>,
}

struct SelectedCommentRow {
    comment_id: String,
    revision: u64,
    frozen_json: Value,
}

pub struct StudioStore {
    pub(crate) database: Database,
    pub(crate) desktop_root: PathBuf,
    pub(crate) canonical_project_root: Option<PathBuf>,
}

impl StudioStore {
    pub fn open() -> Result<Self, String> {
        let database = Database::open()?;
        let desktop_root = desktop_data::root()?;
        let canonical_project_root = Some(crate::project_root::discover_canonical_project_root()?);
        let studio_root = desktop_root.join("editing-studio");
        fs::create_dir_all(&studio_root).map_err(|error| {
            format!("Impossible de préparer le dossier Desktop du Studio : {error}")
        })?;
        Ok(Self {
            database,
            desktop_root,
            canonical_project_root,
        })
    }

    /// Test-only: Studio isolé sur un profil temporaire (`temp_dir`).
    pub fn from_root(root: &std::path::Path) -> Result<Self, String> {
        let database = Database::open_at(root)?;
        let studio_root = root.join("editing-studio");
        fs::create_dir_all(&studio_root).map_err(|error| {
            format!("Impossible de préparer le dossier Desktop du Studio : {error}")
        })?;
        Ok(Self {
            database,
            desktop_root: root.to_path_buf(),
            canonical_project_root: None,
        })
    }

    pub(crate) fn database_path(&self) -> Option<&std::path::Path> {
        self.database
            .connection
            .path()
            .filter(|path| !path.is_empty())
            .map(std::path::Path::new)
    }

    pub fn active_project(&self, project_id: &str) -> Result<ProjectRegistryProjection, String> {
        let cached = self.database.list_project_registry(false)?;
        let projects = match &self.canonical_project_root {
            Some(root) => crate::project_registry_sync::read_canonical_projects_at(root, &cached)?,
            None => cached,
        };
        projects
            .into_iter()
            .find(|project| project.project_id == project_id && !project.archived)
            .ok_or_else(|| {
                format!("Le projet {project_id} n’existe pas dans le registre canonique actif.")
            })
    }

    pub fn list_renders(
        &self,
        project_id: &str,
        offset: u32,
        limit: u32,
    ) -> Result<Vec<Render>, String> {
        self.active_project(project_id)?;
        let limit = limit.clamp(1, 100);
        let mut statement = self
            .database
            .connection
            .prepare(
                "SELECT render_id,project_id,name,created_at_ms FROM studio_renders
                 WHERE project_id=?1 AND render_id NOT LIKE 'live_render_%' ORDER BY created_at_ms DESC,render_id LIMIT ?2 OFFSET ?3",
            )
            .map_err(|error| format!("Impossible de lire les rendus du Studio : {error}"))?;
        let rows = statement
            .query_map(params![project_id, limit, offset], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, i64>(3)?,
                ))
            })
            .map_err(|error| format!("Impossible de parcourir les rendus du Studio : {error}"))?;
        let mut renders = Vec::new();
        for row in rows {
            let (render_id, project_id, name, created_at_ms) =
                row.map_err(|error| error.to_string())?;
            let latest_version = self.versions(&render_id, 0, 1)?.into_iter().next();
            let open_comment_count: i64 = self
                .database
                .connection
                .query_row(
                    "SELECT count(*) FROM studio_comments c
                     JOIN studio_versions v USING(version_id)
                     WHERE v.render_id=?1 AND c.status NOT IN ('resolved','withdrawn')",
                    [&render_id],
                    |row| row.get(0),
                )
                .map_err(|error| {
                    format!("Impossible de compter les remarques ouvertes : {error}")
                })?;
            renders.push(Render {
                render_id,
                project_id,
                name,
                created_at_ms,
                latest_version,
                open_comment_count: open_comment_count as usize,
            });
        }
        Ok(renders)
    }

    pub fn versions(
        &self,
        render_id: &str,
        offset: u32,
        limit: u32,
    ) -> Result<Vec<Version>, String> {
        let limit = limit.clamp(1, 100);
        let mut statement = self.database.connection.prepare(
            "SELECT version_id,render_id,version_number,previous_version_id,storage_path,sha256,
             duration_us,width,height,frame_count,fps_num,fps_den,time_base_num,time_base_den,codec,origin,artifact_id,
             correction_batch_id,created_at_ms
             FROM studio_versions WHERE render_id=?1 ORDER BY version_number DESC LIMIT ?2 OFFSET ?3",
        ).map_err(|error| format!("Impossible de lire les versions du rendu : {error}"))?;
        let rows = statement
            .query_map(params![render_id, limit, offset], version_from_row)
            .map_err(|error| format!("Impossible de parcourir les versions du rendu : {error}"))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|error| format!("Une version de rendu est illisible : {error}"))
    }

    pub fn versions_for_project(
        &self,
        project_id: &str,
        render_id: &str,
        offset: u32,
        limit: u32,
    ) -> Result<Vec<Version>, String> {
        self.active_project(project_id)?;
        let owner: Option<String> = self
            .database
            .connection
            .query_row(
                "SELECT project_id FROM studio_renders WHERE render_id=?1",
                [render_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        if owner.as_deref() != Some(project_id) {
            return Err("Ce rendu n’existe pas dans le projet déclaré.".into());
        }
        self.versions(render_id, offset, limit)
    }

    pub fn version(&self, version_id: &str) -> Result<Version, String> {
        self.database.connection.query_row(
            "SELECT version_id,render_id,version_number,previous_version_id,storage_path,sha256,
             duration_us,width,height,frame_count,fps_num,fps_den,time_base_num,time_base_den,codec,origin,artifact_id,
             correction_batch_id,created_at_ms
             FROM studio_versions WHERE version_id=?1", [version_id], version_from_row,
        ).optional().map_err(|error| format!("Impossible de lire la version du rendu : {error}"))?
        .ok_or_else(|| format!("Version Studio inconnue : {version_id}"))
    }

    pub fn comments(
        &self,
        project_id: &str,
        version_id: &str,
        offset: u32,
        limit: u32,
    ) -> Result<Vec<Comment>, String> {
        self.active_project(project_id)?;
        let owner:Option<String>=self.database.connection.query_row("SELECT r.project_id FROM studio_versions v JOIN studio_renders r USING(render_id) WHERE v.version_id=?1",[version_id],|row|row.get(0)).optional().map_err(|e|e.to_string())?;
        if owner.as_deref() != Some(project_id) {
            return Err("Cette version n’existe pas dans le projet déclaré.".into());
        }
        let limit = limit.clamp(1, 250);
        let mut statement = self.database.connection.prepare(
            "SELECT comment_id,version_id,frame_index,pts,time_base_num,time_base_den,timestamp_us,
             proof_path,proof_sha256,body,status,revision,selected_for_batch,created_at_ms,updated_at_ms
             FROM studio_comments WHERE version_id=?1 ORDER BY timestamp_us,created_at_ms,comment_id LIMIT ?2 OFFSET ?3",
        ).map_err(|error| format!("Impossible de lire les commentaires du Studio : {error}"))?;
        let rows = statement
            .query_map(params![version_id, limit, offset], comment_from_row)
            .map_err(|error| {
                format!("Impossible de parcourir les commentaires du Studio : {error}")
            })?;
        let mut comments = rows
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|error| format!("Un commentaire du Studio est illisible : {error}"))?;
        for comment in &mut comments {
            comment.correction = self.latest_correction(&comment.comment_id)?;
            comment.meta = super::review_live::load_comment_meta(
                &self.database.connection,
                &comment.comment_id,
            )?;
        }
        Ok(comments)
    }

    pub fn comments_for_comment(
        &self,
        project_id: &str,
        comment_id: &str,
    ) -> Result<Comment, String> {
        self.active_project(project_id)?;
        let mut comment = self
            .database
            .connection
            .query_row(
                "SELECT c.comment_id,c.version_id,c.frame_index,c.pts,c.time_base_num,c.time_base_den,
                 c.timestamp_us,c.proof_path,c.proof_sha256,c.body,c.status,c.revision,
                 c.selected_for_batch,c.created_at_ms,c.updated_at_ms
                 FROM studio_comments c
                 JOIN studio_versions v USING(version_id)
                 JOIN studio_renders r USING(render_id)
                 WHERE c.comment_id=?1 AND r.project_id=?2",
                params![comment_id, project_id],
                comment_from_row,
            )
            .optional()
            .map_err(|error| {
                format!("Impossible de vérifier le projet du commentaire : {error}")
            })?
            .ok_or_else(|| "Le commentaire n’existe pas dans ce projet.".to_owned())?;
        comment.correction = self.latest_correction(comment_id)?;
        comment.meta = super::review_live::load_comment_meta(
            &self.database.connection,
            &comment.comment_id,
        )?;
        Ok(comment)
    }

    pub fn comment_revisions(
        &self,
        project_id: &str,
        comment_id: &str,
    ) -> Result<Vec<(u64, String, i64)>, String> {
        let current = self.comments_for_comment(project_id, comment_id)?;
        let mut statement = self.database.connection.prepare(
            "SELECT revision,body,created_at_ms FROM studio_comment_revisions WHERE comment_id=?1 ORDER BY revision",
        ).map_err(|error| format!("Impossible de lire l’historique du commentaire : {error}"))?;
        let rows = statement
            .query_map([comment_id], |row| {
                Ok((row.get::<_, i64>(0)? as u64, row.get(1)?, row.get(2)?))
            })
            .map_err(|error| error.to_string())?;
        let mut revisions = rows
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|error| error.to_string())?;
        if revisions.is_empty() {
            revisions.push((current.revision, current.body, current.updated_at_ms));
        }
        Ok(revisions)
    }

    fn latest_correction(&self, comment_id: &str) -> Result<Option<CorrectionItem>, String> {
        self.database.connection.query_row(
            "SELECT i.batch_id,i.comment_id,i.comment_revision,i.result_status,i.explanation,
             i.verification_frame_index,i.verification_pts,i.verification_time_us,i.blocked_reason,
             b.status,b.agent_id,b.lease_expires_at_ms
             FROM studio_correction_items i JOIN studio_correction_batches b USING(batch_id)
             WHERE i.comment_id=?1 ORDER BY b.created_at_ms DESC LIMIT 1", [comment_id], |row| {
                Ok(CorrectionItem {
                    batch_id: row.get(0)?, comment_id: row.get(1)?, comment_revision: row.get::<_, i64>(2)? as u64,
                    result_status: row.get(3)?, explanation: row.get(4)?,
                    verification_frame_index: row.get::<_, Option<i64>>(5)?.map(|value| value as u64), verification_pts: row.get(6)?,
                    verification_time_us: row.get(7)?, blocked_reason: row.get(8)?,
                    batch_status: row.get(9)?, agent_id: row.get(10)?, lease_expires_at_ms: row.get(11)?,
                })
            },
        ).optional().map_err(|error| format!("Impossible de lire le résultat de correction : {error}"))
    }

    pub fn save_draft(&self, draft: &CommentDraft) -> Result<(), String> {
        self.active_project(&draft.project_id)?;
        self.ensure_version_project(&draft.project_id, &draft.version_id)?;
        if draft.proof_path.is_empty() && draft.proof_sha256.is_empty() {
            self.ensure_frame_target(&draft.version_id, draft.frame_index, draft.timestamp_us)?;
        } else if draft.proof_path.is_empty() || draft.proof_sha256.is_empty() {
            return Err("Un brouillon doit contenir soit les deux preuves, soit aucune.".into());
        } else {
            self.ensure_anchor(
                &draft.version_id,
                draft.frame_index,
                draft.timestamp_us,
                &draft.proof_path,
                &draft.proof_sha256,
            )?;
        }
        let time = now_ms();
        self.database.connection.execute(
            "INSERT INTO studio_drafts(project_id,version_id,frame_index,pts,time_base_num,time_base_den,
             timestamp_us,proof_path,proof_sha256,body,updated_at_ms)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)
             ON CONFLICT(project_id,version_id) DO UPDATE SET frame_index=excluded.frame_index,
             pts=excluded.pts,time_base_num=excluded.time_base_num,time_base_den=excluded.time_base_den,
             timestamp_us=excluded.timestamp_us,proof_path=excluded.proof_path,
             proof_sha256=excluded.proof_sha256,body=excluded.body,updated_at_ms=excluded.updated_at_ms",
            params![draft.project_id,draft.version_id,draft.frame_index as i64,draft.pts,
                draft.time_base_num,draft.time_base_den,draft.timestamp_us,draft.proof_path,
                draft.proof_sha256,draft.body,time],
        ).map_err(|error| format!("Impossible de sauvegarder le brouillon du commentaire : {error}"))?;
        Ok(())
    }

    pub fn draft(
        &self,
        project_id: &str,
        version_id: &str,
    ) -> Result<Option<CommentDraft>, String> {
        self.active_project(project_id)?;
        self.ensure_version_project(project_id, version_id)?;
        self.database.connection.query_row(
            "SELECT project_id,version_id,frame_index,pts,time_base_num,time_base_den,timestamp_us,
             proof_path,proof_sha256,body,updated_at_ms FROM studio_drafts
             WHERE project_id=?1 AND version_id=?2", params![project_id,version_id], |row| {
                Ok(CommentDraft { project_id:row.get(0)?, version_id:row.get(1)?, frame_index:row.get::<_,i64>(2)? as u64,
                    pts:row.get(3)?,time_base_num:row.get::<_,i64>(4)? as u32,time_base_den:row.get::<_,i64>(5)? as u32,
                    timestamp_us:row.get(6)?,proof_path:row.get(7)?,proof_sha256:row.get(8)?,body:row.get(9)?,updated_at_ms:row.get(10)? })
            }
        ).optional().map_err(|error| format!("Impossible de reprendre le brouillon du commentaire : {error}"))
    }

    pub fn create_comment(&mut self, draft: &CommentDraft) -> Result<Comment, String> {
        if draft.body.trim().is_empty() {
            return Err("Le commentaire doit contenir du texte.".into());
        }
        self.active_project(&draft.project_id)?;
        self.ensure_version_project(&draft.project_id, &draft.version_id)?;
        self.ensure_anchor(
            &draft.version_id,
            draft.frame_index,
            draft.timestamp_us,
            &draft.proof_path,
            &draft.proof_sha256,
        )?;
        let version = self.version(&draft.version_id)?;
        if draft.frame_index >= version.frame_count {
            return Err("L’index d’image dépasse la version de référence.".into());
        }
        let time = now_ms();
        let comment_id = uuid::Uuid::new_v4().to_string();
        let transaction = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| {
                format!("Impossible de démarrer l’enregistrement du commentaire : {error}")
            })?;
        transaction.execute(
            "INSERT INTO studio_comments(comment_id,version_id,frame_index,pts,time_base_num,time_base_den,
             timestamp_us,proof_path,proof_sha256,body,status,revision,selected_for_batch,created_at_ms,updated_at_ms)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,'needs_correction',1,0,?11,?11)",
            params![comment_id,draft.version_id,draft.frame_index as i64,draft.pts,draft.time_base_num,
                draft.time_base_den,draft.timestamp_us,draft.proof_path,draft.proof_sha256,draft.body,time],
        ).map_err(|error| format!("Impossible de créer le commentaire : {error}"))?;
        transaction.execute("INSERT INTO studio_comment_revisions(comment_id,revision,body,actor,created_at_ms) VALUES(?1,1,?2,'user',?3)", params![comment_id,draft.body,time])
            .map_err(|error| format!("Impossible d’archiver le texte initial du commentaire : {error}"))?;
        insert_event(
            &transaction,
            &draft.project_id,
            "comment",
            &comment_id,
            "user",
            "created",
            serde_json::json!({"version_id":draft.version_id,"revision":1}),
            time,
        )?;
        transaction
            .execute(
                "DELETE FROM studio_drafts WHERE project_id=?1 AND version_id=?2",
                params![draft.project_id, draft.version_id],
            )
            .map_err(|error| {
                format!("Impossible de supprimer le brouillon après enregistrement : {error}")
            })?;
        transaction
            .commit()
            .map_err(|error| format!("Impossible de valider le commentaire : {error}"))?;
        self.comments(&draft.project_id, &draft.version_id, 0, 250)?
            .into_iter()
            .find(|comment| comment.comment_id == comment_id)
            .ok_or_else(|| "Le commentaire enregistré n’a pas pu être relu.".into())
    }

    pub fn edit_comment(
        &mut self,
        project_id: &str,
        comment_id: &str,
        expected_revision: u64,
        body: &str,
    ) -> Result<(), String> {
        if body.trim().is_empty() {
            return Err("Le commentaire doit contenir du texte.".into());
        }
        self.active_project(project_id)?;
        let time = now_ms();
        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        let (version_id,revision):(String,i64)=tx.query_row("SELECT c.version_id,c.revision FROM studio_comments c JOIN studio_versions v USING(version_id) JOIN studio_renders r USING(render_id) WHERE c.comment_id=?1 AND r.project_id=?2 AND c.status!='withdrawn'",params![comment_id,project_id],|row|Ok((row.get(0)?,row.get(1)?))).optional().map_err(|e|e.to_string())?.ok_or("Commentaire introuvable ou retiré.")?;
        if revision as u64 != expected_revision {
            return Err("Le commentaire a changé depuis sa lecture; relisez sa révision avant de la modifier.".into());
        }
        let next = revision + 1;
        tx.execute("INSERT INTO studio_comment_revisions(comment_id,revision,body,actor,created_at_ms) VALUES(?1,?2,?3,'user',?4)",params![comment_id,next,body,time]).map_err(|e|e.to_string())?;
        tx.execute("UPDATE studio_comments SET body=?1,revision=?2,status='needs_correction',selected_for_batch=0,updated_at_ms=?3 WHERE comment_id=?4 AND revision=?5",params![body,next,time,comment_id,revision]).map_err(|e|e.to_string())?;
        insert_event(
            &tx,
            project_id,
            "comment",
            comment_id,
            "user",
            "edited",
            serde_json::json!({"previous_revision":revision,"revision":next}),
            time,
        )?;
        tx.commit()
            .map_err(|e| format!("Impossible de valider la modification du commentaire : {e}"))?;
        let _ = version_id;
        Ok(())
    }

    pub fn resolve_comment(
        &mut self,
        project_id: &str,
        comment_id: &str,
        expected_revision: u64,
    ) -> Result<(), String> {
        self.active_project(project_id)?;
        let time = now_ms();
        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        let changed=tx.execute("UPDATE studio_comments SET status='resolved',selected_for_batch=0,updated_at_ms=?1 WHERE comment_id=?2 AND revision=?3 AND status='to_verify' AND version_id IN (SELECT v.version_id FROM studio_versions v JOIN studio_renders r USING(render_id) WHERE r.project_id=?4)",params![time,comment_id,expected_revision as i64,project_id]).map_err(|e|e.to_string())?;
        if changed != 1 {
            return Err("La remarque n’est pas à vérifier sur cette révision.".into());
        }
        insert_event(
            &tx,
            project_id,
            "comment",
            comment_id,
            "user",
            "resolved",
            serde_json::json!({"revision":expected_revision}),
            time,
        )?;
        tx.commit()
            .map_err(|e| format!("Impossible de valider la résolution : {e}"))?;
        Ok(())
    }

    pub fn withdraw_comment(
        &mut self,
        project_id: &str,
        comment_id: &str,
        expected_revision: u64,
    ) -> Result<(), String> {
        self.active_project(project_id)?;
        let time = now_ms();
        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        let changed=tx.execute("UPDATE studio_comments SET status='withdrawn',selected_for_batch=0,updated_at_ms=?1 WHERE comment_id=?2 AND revision=?3 AND version_id IN (SELECT v.version_id FROM studio_versions v JOIN studio_renders r USING(render_id) WHERE r.project_id=?4) AND status!='withdrawn'",params![time,comment_id,expected_revision as i64,project_id]).map_err(|e|e.to_string())?;
        if changed != 1 {
            return Err("Le commentaire a changé ou ne relève pas de ce projet.".into());
        }
        insert_event(
            &tx,
            project_id,
            "comment",
            comment_id,
            "user",
            "withdrawn",
            serde_json::json!({"revision":expected_revision}),
            time,
        )?;
        tx.commit()
            .map_err(|e| format!("Impossible de valider le retrait du commentaire : {e}"))?;
        Ok(())
    }

    pub fn reopen_comment(
        &mut self,
        project_id: &str,
        comment_id: &str,
        expected_revision: u64,
    ) -> Result<(), String> {
        self.active_project(project_id)?;
        let time = now_ms();
        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        let changed=tx.execute("UPDATE studio_comments SET status='needs_correction',selected_for_batch=0,updated_at_ms=?1 WHERE comment_id=?2 AND revision=?3 AND status IN ('resolved','blocked','to_verify') AND version_id IN (SELECT v.version_id FROM studio_versions v JOIN studio_renders r USING(render_id) WHERE r.project_id=?4)",params![time,comment_id,expected_revision as i64,project_id]).map_err(|e|e.to_string())?;
        if changed != 1 {
            return Err(
                "Seule une remarque bloquée, à vérifier ou résolue peut être rouverte.".into(),
            );
        }
        insert_event(
            &tx,
            project_id,
            "comment",
            comment_id,
            "user",
            "reopened",
            serde_json::json!({"revision":expected_revision}),
            time,
        )?;
        tx.commit()
            .map_err(|e| format!("Impossible de valider la réouverture : {e}"))?;
        Ok(())
    }

    pub fn toggle_comment_selection(
        &self,
        project_id: &str,
        comment_id: &str,
        selected: bool,
    ) -> Result<(), String> {
        self.active_project(project_id)?;
        let changed=self.database.connection.execute("UPDATE studio_comments SET selected_for_batch=?1,updated_at_ms=?2 WHERE comment_id=?3 AND status='needs_correction' AND version_id IN (SELECT v.version_id FROM studio_versions v JOIN studio_renders r USING(render_id) WHERE r.project_id=?4)",params![i64::from(selected),now_ms(),comment_id,project_id]).map_err(|e|format!("Impossible de sélectionner le commentaire : {e}"))?;
        if changed != 1 {
            return Err("Seule une remarque à corriger peut être sélectionnée pour un lot.".into());
        }
        Ok(())
    }

    fn ensure_version_project(&self, project_id: &str, version_id: &str) -> Result<(), String> {
        let owner:Option<String>=self.database.connection.query_row("SELECT r.project_id FROM studio_versions v JOIN studio_renders r USING(render_id) WHERE v.version_id=?1",[version_id],|row|row.get(0)).optional().map_err(|e|e.to_string())?;
        if owner.as_deref() == Some(project_id) {
            Ok(())
        } else {
            Err("La version n’appartient pas au projet déclaré.".into())
        }
    }

    pub fn create_batch(
        &mut self,
        project_id: &str,
        version_id: &str,
        request_id: &str,
        general_instruction: &str,
    ) -> Result<CorrectionBatch, String> {
        self.active_project(project_id)?;
        if request_id.trim().is_empty() {
            return Err("La demande doit avoir un identifiant idempotent.".into());
        }
        if let Some(batch) = self.batch_by_request(request_id)? {
            if batch.project_id == project_id && batch.base_version_id == version_id {
                return Ok(batch);
            }
            return Err("Cet identifiant de demande est déjà utilisé pour un autre projet ou une autre version.".into());
        }
        let time = now_ms();
        let batch_id = uuid::Uuid::new_v4().to_string();
        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        let render_project:String=tx.query_row("SELECT r.project_id FROM studio_versions v JOIN studio_renders r USING(render_id) WHERE v.version_id=?1",[version_id],|row|row.get(0)).optional().map_err(|e|e.to_string())?.ok_or("Version de départ inconnue.")?;
        if render_project != project_id {
            return Err("La version de départ ne relève pas du projet déclaré.".into());
        }
        let selected = {
            let mut statement = tx
                .prepare("SELECT comment_id,version_id,frame_index,pts,time_base_num,time_base_den,timestamp_us,proof_path,proof_sha256,body,status,revision FROM studio_comments WHERE version_id=?1 AND selected_for_batch=1 AND status='needs_correction' ORDER BY timestamp_us,created_at_ms,comment_id")
                .map_err(|e| e.to_string())?;
            let rows = statement
                .query_map([version_id], |row| {
                    let comment_id: String = row.get(0)?;
                    let revision = row.get::<_, i64>(11)? as u64;
                    let frozen_json = serde_json::json!({
                        "comment_id": &comment_id,
                        "version_id": row.get::<_, String>(1)?,
                        "frame_index": row.get::<_, i64>(2)? as u64,
                        "pts": row.get::<_, i64>(3)?,
                        "time_base_num": row.get::<_, i64>(4)? as u32,
                        "time_base_den": row.get::<_, i64>(5)? as u32,
                        "timestamp_us": row.get::<_, i64>(6)?,
                        "proof_path": row.get::<_, String>(7)?,
                        "proof_sha256": row.get::<_, String>(8)?,
                        "body": row.get::<_, String>(9)?,
                        "status": row.get::<_, String>(10)?,
                        "revision": revision,
                    });
                    Ok(SelectedCommentRow {
                        comment_id,
                        revision,
                        frozen_json,
                    })
                })
                .map_err(|e| e.to_string())?;
            rows.collect::<rusqlite::Result<Vec<SelectedCommentRow>>>()
                .map_err(|e| e.to_string())?
        };
        if selected.is_empty() {
            return Err(
                "Sélectionnez au moins une remarque de cette version avant de créer une demande."
                    .into(),
            );
        }
        tx.execute("INSERT INTO studio_correction_batches(batch_id,request_id,project_id,base_version_id,general_instruction,status,created_at_ms,updated_at_ms) VALUES(?1,?2,?3,?4,?5,'pending',?6,?6)",params![batch_id,request_id,project_id,version_id,general_instruction,time]).map_err(|e|format!("Impossible de créer la demande groupée : {e}"))?;
        for item in selected {
            tx.execute(
                "INSERT INTO studio_correction_items(batch_id,comment_id,comment_revision,frozen_comment_json,updated_at_ms) VALUES(?1,?2,?3,?4,?5)",
                params![batch_id, item.comment_id, item.revision as i64, item.frozen_json.to_string(), time],
            )
            .map_err(|e| format!("Impossible de figer une remarque dans le lot : {e}"))?;
            tx.execute(
                "UPDATE studio_comments SET status='sent',selected_for_batch=0,updated_at_ms=?1 WHERE comment_id=?2 AND revision=?3",
                params![time, item.comment_id, item.revision as i64],
            )
            .map_err(|e| e.to_string())?;
        }
        insert_event(
            &tx,
            project_id,
            "batch",
            &batch_id,
            "user",
            "created",
            serde_json::json!({"base_version_id":version_id,"item_count":selected_count(&tx,&batch_id)?}),
            time,
        )?;
        tx.commit()
            .map_err(|e| format!("Impossible de valider la demande groupée : {e}"))?;
        self.batch(&batch_id)
    }

    pub fn list_batches(
        &self,
        project_id: &str,
        offset: u32,
        limit: u32,
    ) -> Result<Vec<CorrectionBatch>, String> {
        self.active_project(project_id)?;
        let mut statement=self.database.connection.prepare("SELECT batch_id FROM studio_correction_batches WHERE project_id=?1 ORDER BY created_at_ms DESC,batch_id LIMIT ?2 OFFSET ?3").map_err(|e|e.to_string())?;
        let ids = statement
            .query_map(params![project_id, limit.clamp(1, 100), offset], |row| {
                row.get::<_, String>(0)
            })
            .map_err(|e| e.to_string())?;
        let mut batches = Vec::new();
        for id in ids {
            batches.push(self.batch(&id.map_err(|e| e.to_string())?)?)
        }
        Ok(batches)
    }

    pub fn batch(&self, batch_id: &str) -> Result<CorrectionBatch, String> {
        let mut batch=self.database.connection.query_row("SELECT batch_id,request_id,project_id,base_version_id,general_instruction,status,agent_id,lease_expires_at_ms,created_at_ms,updated_at_ms FROM studio_correction_batches WHERE batch_id=?1",[batch_id],|row|Ok(CorrectionBatch{batch_id:row.get(0)?,request_id:row.get(1)?,project_id:row.get(2)?,base_version_id:row.get(3)?,general_instruction:row.get(4)?,status:row.get(5)?,agent_id:row.get(6)?,lease_expires_at_ms:row.get(7)?,created_at_ms:row.get(8)?,updated_at_ms:row.get(9)?,items:Vec::new()})).optional().map_err(|e|format!("Impossible de lire la demande groupée : {e}"))?.ok_or_else(||format!("Demande de correction inconnue : {batch_id}"))?;
        let mut statement=self.database.connection.prepare("SELECT comment_id,comment_revision,frozen_comment_json,result_status,explanation,verification_frame_index,verification_pts,verification_time_us,blocked_reason FROM studio_correction_items WHERE batch_id=?1 ORDER BY comment_revision,comment_id").map_err(|e|e.to_string())?;
        batch.items = statement
            .query_map([batch_id], |row| {
                let json: String = row.get(2)?;
                Ok(BatchItem {
                    comment_id: row.get(0)?,
                    comment_revision: row.get::<_, i64>(1)? as u64,
                    frozen_comment_json: serde_json::from_str(&json).unwrap_or(Value::Null),
                    result_status: row.get(3)?,
                    explanation: row.get(4)?,
                    verification_frame_index: row.get::<_, Option<i64>>(5)?.map(|v| v as u64),
                    verification_pts: row.get(6)?,
                    verification_time_us: row.get(7)?,
                    blocked_reason: row.get(8)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|e| format!("Une remarque figée dans le lot est illisible : {e}"))?;
        Ok(batch)
    }

    pub fn claim_next(
        &mut self,
        project_id: &str,
        agent_id: &str,
    ) -> Result<Option<CorrectionBatch>, String> {
        self.active_project(project_id)?;
        let agent_id = agent_id.trim();
        if agent_id.is_empty() {
            return Err("L’agent doit déclarer un identifiant.".into());
        }
        let time = now_ms();
        let expires = time + super::CLAIM_LEASE_MS;
        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        let candidate:Option<String>=tx.query_row("SELECT batch_id FROM studio_correction_batches WHERE project_id=?1 AND (status IN ('pending','partial','released') OR (status='claimed' AND lease_expires_at_ms<?2)) ORDER BY created_at_ms,batch_id LIMIT 1",params![project_id,time],|row|row.get(0)).optional().map_err(|e|e.to_string())?;
        let Some(batch_id) = candidate else {
            tx.commit().map_err(|e| e.to_string())?;
            return Ok(None);
        };
        tx.execute("UPDATE studio_correction_batches SET status='claimed',agent_id=?1,lease_expires_at_ms=?2,updated_at_ms=?3 WHERE batch_id=?4",params![agent_id,expires,time,batch_id]).map_err(|e|e.to_string())?;
        tx.execute("UPDATE studio_comments SET status='in_progress',updated_at_ms=?1 WHERE comment_id IN (SELECT i.comment_id FROM studio_correction_items i JOIN studio_correction_batches b USING(batch_id) WHERE b.batch_id=?2 AND i.comment_revision=(SELECT revision FROM studio_comments c WHERE c.comment_id=i.comment_id)) AND status='sent'",params![time,batch_id]).map_err(|e|e.to_string())?;
        insert_event(
            &tx,
            project_id,
            "batch",
            &batch_id,
            agent_id,
            "claimed",
            serde_json::json!({"lease_expires_at_ms":expires}),
            time,
        )?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(Some(self.batch(&batch_id)?))
    }

    pub fn renew_claim(
        &mut self,
        project_id: &str,
        batch_id: &str,
        agent_id: &str,
    ) -> Result<CorrectionBatch, String> {
        self.change_claim(project_id, batch_id, agent_id, "renew")?;
        self.batch(batch_id)
    }
    pub fn release_claim(
        &mut self,
        project_id: &str,
        batch_id: &str,
        agent_id: &str,
    ) -> Result<CorrectionBatch, String> {
        self.change_claim(project_id, batch_id, agent_id, "release")?;
        self.batch(batch_id)
    }

    fn change_claim(
        &mut self,
        project_id: &str,
        batch_id: &str,
        agent_id: &str,
        action: &str,
    ) -> Result<(), String> {
        self.active_project(project_id)?;
        let time = now_ms();
        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        let (owner,status,expires):(Option<String>,String,Option<i64>)=tx.query_row("SELECT agent_id,status,lease_expires_at_ms FROM studio_correction_batches WHERE batch_id=?1 AND project_id=?2",params![batch_id,project_id],|row|Ok((row.get(0)?,row.get(1)?,row.get(2)?))).optional().map_err(|e|e.to_string())?.ok_or("Demande de correction inconnue pour ce projet.")?;
        if status != "claimed"
            || owner.as_deref() != Some(agent_id)
            || expires.is_none_or(|value| value < time)
        {
            return Err("Le bail est expiré ou détenu par un autre agent.".into());
        }
        let (next_status, next_expiry) = if action == "renew" {
            ("claimed", Some(time + super::CLAIM_LEASE_MS))
        } else {
            ("released", None)
        };
        tx.execute("UPDATE studio_correction_batches SET status=?1,agent_id=?2,lease_expires_at_ms=?3,updated_at_ms=?4 WHERE batch_id=?5",params![next_status,if action=="renew"{Some(agent_id)}else{None},next_expiry,time,batch_id]).map_err(|e|e.to_string())?;
        if action == "release" {
            tx.execute("UPDATE studio_comments SET status='sent',updated_at_ms=?1 WHERE comment_id IN (SELECT i.comment_id FROM studio_correction_items i WHERE i.batch_id=?2 AND i.comment_revision=(SELECT c.revision FROM studio_comments c WHERE c.comment_id=i.comment_id)) AND status='in_progress'",params![time,batch_id]).map_err(|e|e.to_string())?;
        }
        insert_event(
            &tx,
            project_id,
            "batch",
            batch_id,
            agent_id,
            action,
            serde_json::json!({"lease_expires_at_ms":next_expiry}),
            time,
        )?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn batch_by_request(&self, request_id: &str) -> Result<Option<CorrectionBatch>, String> {
        let id: Option<String> = self
            .database
            .connection
            .query_row(
                "SELECT batch_id FROM studio_correction_batches WHERE request_id=?1",
                [request_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        id.map(|id| self.batch(&id)).transpose()
    }

    pub fn submit_correction(
        &mut self,
        project_id: &str,
        batch_id: &str,
        agent_id: &str,
        version_id: &str,
        results: &[CorrectionResult],
        verification_index: &super::FrameIndex,
    ) -> Result<CorrectionBatch, String> {
        self.active_project(project_id)?;
        let output_version = self.version(version_id)?;
        if output_version.correction_batch_id.as_deref() != Some(batch_id) {
            return Err("La nouvelle version n’est pas liée à cette demande de correction.".into());
        }
        let time = now_ms();
        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        let (base_version,status,owner,expiry):(String,String,Option<String>,Option<i64>)=tx.query_row("SELECT base_version_id,status,agent_id,lease_expires_at_ms FROM studio_correction_batches WHERE batch_id=?1 AND project_id=?2",params![batch_id,project_id],|row|Ok((row.get(0)?,row.get(1)?,row.get(2)?,row.get(3)?))).optional().map_err(|e|e.to_string())?.ok_or("Demande de correction inconnue pour ce projet.")?;
        if output_version.previous_version_id.as_deref() != Some(base_version.as_str()) {
            return Err(
                "La nouvelle version ne descend pas de la version de départ de cette demande."
                    .into(),
            );
        }
        if status != "claimed"
            || owner.as_deref() != Some(agent_id)
            || expiry.is_none_or(|value| value < time)
        {
            return Err("Le bail du lot est expiré ou détenu par un autre agent.".into());
        }
        let mut seen = std::collections::BTreeSet::new();
        for result in results {
            if !seen.insert(result.comment_id.as_str()) {
                return Err("La remise contient deux résultats pour la même remarque.".into());
            }
            if !matches!(result.outcome.as_str(), "corrected" | "blocked") {
                return Err("outcome doit être corrected ou blocked.".into());
            }
            if result.outcome == "corrected" {
                let Some(verification_frame_index) = result.verification_frame_index else {
                    return Err("Une correction exige une explication et un ancrage vérifiable dans la nouvelle version.".into());
                };
                if result
                    .explanation
                    .as_deref()
                    .is_none_or(|text| text.trim().is_empty())
                    || verification_frame_index >= output_version.frame_count
                    || result.verification_pts.is_none()
                    || result.verification_time_us.is_none_or(|value| {
                        value < 0 || value > output_version.duration_us.saturating_add(250_000)
                    })
                {
                    return Err("Une correction exige une explication et un ancrage vérifiable dans la nouvelle version.".into());
                }
                let point = verification_index.point(verification_frame_index)
                    .ok_or("L’image de vérification ne figure pas dans l’index exact de la nouvelle version.")?;
                if Some(point.pts) != result.verification_pts
                    || Some(point.timestamp_us) != result.verification_time_us
                {
                    return Err("L’index, le PTS et le temps de vérification ne correspondent pas à la même image de la nouvelle version.".into());
                }
            } else if result
                .blocked_reason
                .as_deref()
                .is_none_or(|text| text.trim().is_empty())
            {
                return Err("Une remarque non traitée exige une cause de blocage.".into());
            }
            let frozen:Option<(i64,Option<String>)>=tx.query_row("SELECT comment_revision,result_status FROM studio_correction_items WHERE batch_id=?1 AND comment_id=?2",params![batch_id,result.comment_id],|row|Ok((row.get(0)?,row.get(1)?))).optional().map_err(|e|e.to_string())?;
            if frozen.as_ref().map(|item| item.0) != Some(result.comment_revision as i64) {
                return Err(format!(
                    "La révision de la remarque {} ne correspond pas à la copie figée du lot.",
                    result.comment_id
                ));
            }
            if frozen.is_some_and(|item| item.1.is_some()) {
                return Err(format!(
                    "La remarque {} a déjà un résultat enregistré dans ce lot.",
                    result.comment_id
                ));
            }
            let expected_status = if result.outcome == "corrected" {
                "corrected"
            } else {
                "blocked"
            };
            let updated=tx.execute("UPDATE studio_correction_items SET result_status=?1,explanation=?2,verification_frame_index=?3,verification_pts=?4,verification_time_us=?5,blocked_reason=?6,updated_at_ms=?7 WHERE batch_id=?8 AND comment_id=?9 AND result_status IS NULL",params![expected_status,result.explanation,result.verification_frame_index.map(|v|v as i64),result.verification_pts,result.verification_time_us,result.blocked_reason,time,batch_id,result.comment_id]).map_err(|e|format!("Impossible d’enregistrer le résultat de correction : {e}"))?;
            if updated != 1 {
                return Err("Le résultat a déjà été remis par un autre traitement.".into());
            }
            let new_comment_status = if result.outcome == "corrected" {
                "to_verify"
            } else {
                "blocked"
            };
            tx.execute("UPDATE studio_comments SET status=?1,updated_at_ms=?2 WHERE comment_id=?3 AND revision=?4 AND status='in_progress'",params![new_comment_status,time,result.comment_id,result.comment_revision as i64]).map_err(|e|e.to_string())?;
        }
        let remaining:i64=tx.query_row("SELECT count(*) FROM studio_correction_items WHERE batch_id=?1 AND result_status IS NULL",[batch_id],|row|row.get(0)).map_err(|e|e.to_string())?;
        let complete = remaining == 0;
        tx.execute("UPDATE studio_correction_batches SET status=?1,agent_id=NULL,lease_expires_at_ms=NULL,updated_at_ms=?2 WHERE batch_id=?3",params![if complete{"submitted"}else{"partial"},time,batch_id]).map_err(|e|e.to_string())?;
        insert_event(
            &tx,
            project_id,
            "batch",
            batch_id,
            agent_id,
            "submitted",
            serde_json::json!({"version_id":version_id,"result_count":results.len(),"complete":complete}),
            time,
        )?;
        tx.commit()
            .map_err(|e| format!("Impossible de publier le retour agent : {e}"))?;
        self.batch(batch_id)
    }

    pub(crate) fn ensure_anchor(
        &self,
        version_id: &str,
        frame_index: u64,
        timestamp_us: i64,
        proof_path: &str,
        proof_sha: &str,
    ) -> Result<(), String> {
        self.ensure_frame_target(version_id, frame_index, timestamp_us)?;
        if proof_path.is_empty() || proof_sha.is_empty() {
            return Err("Le commentaire exige une preuve exacte préparée.".into());
        }
        let candidate = PathBuf::from(proof_path)
            .canonicalize()
            .map_err(|e| format!("Image de référence introuvable : {e}"))?;
        let root = self
            .desktop_root
            .join("editing-studio")
            .canonicalize()
            .map_err(|e| e.to_string())?;
        if !candidate.starts_with(&root) || !candidate.is_file() {
            return Err(
                "La preuve doit être enregistrée dans le dossier Desktop contrôlé du Studio."
                    .into(),
            );
        }
        let actual = crate::editing_studio::media::hash_file(&candidate)?;
        if !actual.eq_ignore_ascii_case(proof_sha) {
            return Err("L’empreinte de l’image figée ne correspond plus à celle préparée.".into());
        }
        Ok(())
    }

    fn ensure_frame_target(
        &self,
        version_id: &str,
        frame_index: u64,
        timestamp_us: i64,
    ) -> Result<(), String> {
        let version = self.version(version_id)?;
        if frame_index >= version.frame_count
            || timestamp_us < 0
            || timestamp_us > version.duration_us + version.duration_us / 20
        {
            return Err("L’ancrage demandé ne correspond pas aux limites de cette version.".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        editing_studio::{
            Composition, CompositionAsset, CompositionAssetKind, SCHEMA_VERSION, TextAudioEdit,
            media::{FrameIndex, FramePoint, MediaInfo, hash_file},
        },
        storage::Database,
    };
    use rusqlite::Connection;

    fn test_store(root: &std::path::Path) -> StudioStore {
        let project_root = root.join("project");
        let project_dir = project_root.join("00000001");
        std::fs::create_dir_all(&project_dir).unwrap();
        std::fs::write(
            project_dir.join("Info.md"),
            "# Fixture\n\n- Identifiant local du dossier : `00000001`\n- Titre exact du projet : Fixture\n- Identifiant Studio (`projectId`) : `studio-fixture`\n- Identifiant CapCut (`draftId`) :\n- État de la liaison : non vérifiée\n- Statut du projet : actif\n",
        )
        .unwrap();
        let canonical_project_root = project_root.canonicalize().unwrap();
        let database_path = root.join("studio-test.sqlite");
        let initialize = !database_path.exists();
        let connection = Connection::open(&database_path).unwrap();
        if initialize {
            connection.execute_batch(
                "CREATE TABLE project_registry(folder_id TEXT,project_id TEXT,title TEXT,draft_id TEXT,archived INTEGER,link_status TEXT,observed_capcut_title TEXT,link_issue TEXT);
                 INSERT INTO project_registry VALUES('fixture','studio-fixture','Fixture',NULL,0,'missing',NULL,NULL);
                 CREATE TABLE app_settings(setting_key TEXT PRIMARY KEY,value_json TEXT NOT NULL,updated_at_ms INTEGER NOT NULL);
                 CREATE TABLE studio_compositions(composition_id TEXT PRIMARY KEY,project_id TEXT,revision INTEGER,payload_json TEXT,created_at_ms INTEGER,updated_at_ms INTEGER);
                 CREATE TABLE studio_renders(render_id TEXT PRIMARY KEY,project_id TEXT,name TEXT,created_at_ms INTEGER);
                 CREATE TABLE studio_versions(version_id TEXT PRIMARY KEY,render_id TEXT,version_number INTEGER,previous_version_id TEXT,storage_path TEXT,sha256 TEXT,duration_us INTEGER,width INTEGER,height INTEGER,frame_count INTEGER,fps_num INTEGER,fps_den INTEGER,time_base_num INTEGER,time_base_den INTEGER,codec TEXT,origin TEXT,artifact_id TEXT,request_id TEXT,correction_batch_id TEXT,created_at_ms INTEGER,UNIQUE(render_id,version_number));
                 CREATE TABLE studio_comments(comment_id TEXT PRIMARY KEY,version_id TEXT,frame_index INTEGER,pts INTEGER,time_base_num INTEGER,time_base_den INTEGER,timestamp_us INTEGER,proof_path TEXT,proof_sha256 TEXT,body TEXT,status TEXT,revision INTEGER,selected_for_batch INTEGER,created_at_ms INTEGER,updated_at_ms INTEGER);
                 CREATE TABLE studio_comment_revisions(comment_id TEXT,revision INTEGER,body TEXT,actor TEXT,created_at_ms INTEGER,PRIMARY KEY(comment_id,revision));
                 CREATE TABLE studio_correction_batches(batch_id TEXT PRIMARY KEY,request_id TEXT UNIQUE,project_id TEXT,base_version_id TEXT,general_instruction TEXT,status TEXT,agent_id TEXT,lease_expires_at_ms INTEGER,created_at_ms INTEGER,updated_at_ms INTEGER);
                 CREATE TABLE studio_correction_items(batch_id TEXT,comment_id TEXT,comment_revision INTEGER,frozen_comment_json TEXT,result_status TEXT,explanation TEXT,verification_frame_index INTEGER,verification_pts INTEGER,verification_time_us INTEGER,blocked_reason TEXT,updated_at_ms INTEGER,PRIMARY KEY(batch_id,comment_id));
                 CREATE TABLE studio_drafts(project_id TEXT,version_id TEXT,frame_index INTEGER,pts INTEGER,time_base_num INTEGER,time_base_den INTEGER,timestamp_us INTEGER,proof_path TEXT,proof_sha256 TEXT,body TEXT,updated_at_ms INTEGER,PRIMARY KEY(project_id,version_id));
                 CREATE TABLE studio_events(event_id INTEGER PRIMARY KEY AUTOINCREMENT,project_id TEXT,entity_type TEXT,entity_id TEXT,actor TEXT,event_type TEXT,payload_json TEXT,created_at_ms INTEGER);"
            ).unwrap();
        }
        StudioStore {
            database: Database { connection },
            desktop_root: root.to_path_buf(),
            canonical_project_root: Some(canonical_project_root),
        }
    }

    #[test]
    fn active_project_resolves_from_canonical_files_when_worktree_cache_is_empty() {
        let root = std::env::temp_dir().join(format!(
            "track-content-studio-canonical-project-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let store = test_store(&root);
        store
            .database
            .connection
            .execute("DELETE FROM project_registry", [])
            .unwrap();

        let project = store.active_project("studio-fixture").unwrap();
        assert_eq!(project.folder_id, "00000001");
        assert_eq!(project.title, "Fixture");
        assert_eq!(project.link_status, "unverified");
        assert!(
            store
                .list_renders("studio-fixture", 0, 10)
                .unwrap()
                .is_empty()
        );

        let _ = std::fs::remove_dir_all(root);
    }

    fn media_info() -> MediaInfo {
        MediaInfo {
            duration_seconds: 2.0,
            width: 64,
            height: 64,
            frame_count: 2,
            fps_num: 30,
            fps_den: 1,
            time_base_num: 1,
            time_base_den: 30,
            codec: "h264".into(),
        }
    }

    fn request(
        request_id: &str,
        source: &std::path::Path,
        sha256: String,
        previous: Option<String>,
        batch: Option<String>,
    ) -> PresentRequest {
        PresentRequest {
            schema_version: SCHEMA_VERSION,
            request_id: request_id.into(),
            project_id: "studio-fixture".into(),
            render_id: previous.as_ref().map(|_| "render-fixture".into()),
            name: previous.is_none().then(|| "Fixture render".into()),
            expected_previous_version_id: previous,
            artifact_id: None,
            path: Some(source.to_path_buf()),
            sha256,
            origin: "agent".into(),
            agent_id: Some("agent-test".into()),
            correction_batch_id: batch,
        }
    }

    #[test]
    fn composition_text_audio_survives_save_reload_and_rejects_stale_revision() {
        let root = std::env::temp_dir().join(format!(
            "track-content-studio-text-audio-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let mut store = test_store(&root);
        let mut composition = Composition::blank("studio-fixture", "Atelier texte audio");
        composition
            .apply_text_audio_edits(&[TextAudioEdit::SetScript {
                text: "Écoutez…\nle mot important !".into(),
            }])
            .unwrap();
        let saved = store.save_composition(&composition).unwrap();
        assert_eq!(saved.revision, 1);

        let loaded = store.list_compositions("studio-fixture").unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].revision, 1);
        assert_eq!(loaded[0].text_audio.script, "Écoutez…\nle mot important !");
        assert_eq!(
            loaded[0].schema_version,
            crate::editing_studio::composition::COMPOSITION_SCHEMA_VERSION
        );

        let mut fresh = loaded[0].clone();
        let mut stale = loaded[0].clone();
        fresh
            .apply_text_audio_edits(&[TextAudioEdit::SetScript {
                text: "Le script est corrigé.".into(),
            }])
            .unwrap();
        assert_eq!(store.save_composition(&fresh).unwrap().revision, 2);
        stale
            .apply_text_audio_edits(&[TextAudioEdit::SetScript {
                text: "Une ancienne version.".into(),
            }])
            .unwrap();
        assert!(store.save_composition(&stale).is_err());
        assert_eq!(
            store.list_compositions("studio-fixture").unwrap()[0]
                .text_audio
                .script,
            "Le script est corrigé."
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn composition_load_rejects_oversize_json_before_deserialization() {
        let root = std::env::temp_dir().join(format!(
            "track-content-studio-payload-limit-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let mut store = test_store(&root);
        let composition = Composition::blank("studio-fixture", "Payload borne");
        let saved = store.save_composition(&composition).unwrap();
        let stored_bytes: i64 = store
            .database
            .connection
            .query_row(
                "SELECT length(CAST(payload_json AS BLOB)) FROM studio_compositions WHERE project_id = ?1",
                ["studio-fixture"],
                |row| row.get(0),
            )
            .unwrap();
        assert!(stored_bytes > 1);

        let error = store
            .list_compositions_with_payload_limit("studio-fixture", 1)
            .unwrap_err();
        assert!(error.contains("limite autorisée de 1 octets"));
        assert!(saved.revision > 0);
        drop(store);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn composition_pages_use_a_stable_keyset_and_preserve_all_rows() {
        let root = std::env::temp_dir().join(format!(
            "track-content-studio-composition-pages-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let mut store = test_store(&root);
        for composition_id in ["page-a", "page-b", "page-c"] {
            let mut composition = Composition::blank("studio-fixture", composition_id);
            composition.composition_id = composition_id.to_owned();
            store.save_composition(&composition).unwrap();
            store
                .database
                .connection
                .execute(
                    "UPDATE studio_compositions
                     SET created_at_ms = 100, updated_at_ms = 100
                     WHERE composition_id = ?1",
                    [composition_id],
                )
                .unwrap();
        }
        for index in 0..49 {
            let composition_id = format!("zz-page-{index:02}");
            let mut composition = Composition::blank("studio-fixture", &composition_id);
            composition.composition_id = composition_id.clone();
            if index == 48 {
                composition.assets.push(CompositionAsset {
                    asset_id: "asset-on-second-page".into(),
                    kind: CompositionAssetKind::Audio,
                    name: "Deuxième page".into(),
                    path: "fixture-audio.wav".into(),
                    sha256: "a".repeat(64),
                    duration_us: 1,
                    width: 0,
                    height: 0,
                    fps_num: 0,
                    fps_den: 1,
                    waveform_path: None,
                    source_path: None,
                });
            }
            store.save_composition(&composition).unwrap();
            store
                .database
                .connection
                .execute(
                    "UPDATE studio_compositions
                     SET created_at_ms = 100, updated_at_ms = 100
                     WHERE composition_id = ?1",
                    [&composition_id],
                )
                .unwrap();
        }

        let first = store
            .list_composition_page("studio-fixture", None, 2)
            .unwrap();
        let next_cursor = first.next_cursor.clone().unwrap();
        assert_eq!(
            first
                .items
                .iter()
                .map(|composition| composition.composition_id.as_str())
                .collect::<Vec<_>>(),
            ["page-a", "page-b"]
        );
        let second = store
            .list_composition_page("studio-fixture", Some(&next_cursor), 2)
            .unwrap();
        assert_eq!(
            second
                .items
                .iter()
                .map(|composition| composition.composition_id.as_str())
                .collect::<Vec<_>>(),
            ["page-c", "zz-page-00"]
        );
        assert!(second.next_cursor.is_some());
        let mut next_cursor = second.next_cursor.clone();
        let mut paged_items = first.items;
        paged_items.extend(second.items);
        while let Some(cursor) = next_cursor {
            let page = store
                .list_composition_page("studio-fixture", Some(&cursor), 2)
                .unwrap();
            next_cursor = page.next_cursor.clone();
            paged_items.extend(page.items);
        }
        crate::editing_studio::composition_store::merge_project_composition_assets(
            &mut paged_items,
        );
        let complete_list = store.list_compositions("studio-fixture").unwrap();
        assert_eq!(paged_items, complete_list);
        assert_eq!(complete_list.len(), 52);
        assert_eq!(complete_list.first().unwrap().composition_id, "page-a");
        assert_eq!(complete_list.last().unwrap().composition_id, "zz-page-48");
        assert!(complete_list.iter().all(|composition| {
            composition
                .assets
                .iter()
                .any(|asset| asset.asset_id == "asset-on-second-page")
        }));
        assert!(
            store
                .list_composition_page("studio-fixture", None, 0)
                .is_err()
        );
        assert!(
            store
                .list_composition_page("studio-fixture", None, 101)
                .is_err()
        );
        drop(store);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn complete_composition_list_uses_stable_creation_order_and_persists_primary_order() {
        let root = std::env::temp_dir().join(format!(
            "track-content-studio-composition-order-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let mut store = test_store(&root);
        for (composition_id, updated_at_ms) in [
            ("a-created-first", 100_i64),
            ("b-updated-latest", 300),
            ("c-updated-middle", 200),
        ] {
            let mut composition = Composition::blank("studio-fixture", composition_id);
            composition.composition_id = composition_id.to_owned();
            store.save_composition(&composition).unwrap();
            store
                .database
                .connection
                .execute(
                    "UPDATE studio_compositions
                     SET created_at_ms = 100, updated_at_ms = ?2
                     WHERE composition_id = ?1",
                    rusqlite::params![composition_id, updated_at_ms],
                )
                .unwrap();
        }

        let paged = store
            .list_composition_page("studio-fixture", None, 3)
            .unwrap();
        assert_eq!(
            paged
                .items
                .iter()
                .map(|composition| composition.composition_id.as_str())
                .collect::<Vec<_>>(),
            ["a-created-first", "b-updated-latest", "c-updated-middle"]
        );
        let complete = store.list_compositions("studio-fixture").unwrap();
        assert_eq!(
            complete
                .iter()
                .map(|composition| composition.composition_id.as_str())
                .collect::<Vec<_>>(),
            ["a-created-first", "b-updated-latest", "c-updated-middle"]
        );

        store
            .save_composition_order(
                "studio-fixture",
                &[
                    "c-updated-middle".to_owned(),
                    "a-created-first".to_owned(),
                    "b-updated-latest".to_owned(),
                ],
            )
            .unwrap();
        let mut edited = store
            .list_compositions("studio-fixture")
            .unwrap()
            .into_iter()
            .find(|composition| composition.composition_id == "a-created-first")
            .unwrap();
        edited.name = "Éditée après le pin".into();
        store.save_composition(&edited).unwrap();
        let manually_ordered = store.list_compositions("studio-fixture").unwrap();
        assert_eq!(
            manually_ordered
                .iter()
                .map(|composition| composition.composition_id.as_str())
                .collect::<Vec<_>>(),
            ["c-updated-middle", "a-created-first", "b-updated-latest"]
        );

        let mut new_composition = Composition::blank("studio-fixture", "Chronologie 04");
        new_composition.composition_id = "d-created-later".to_owned();
        store.save_composition(&new_composition).unwrap();
        drop(store);

        let mut store = test_store(&root);
        let reloaded = store.list_compositions("studio-fixture").unwrap();
        assert_eq!(
            reloaded
                .iter()
                .map(|composition| composition.composition_id.as_str())
                .collect::<Vec<_>>(),
            [
                "c-updated-middle",
                "a-created-first",
                "b-updated-latest",
                "d-created-later"
            ]
        );
        store
            .delete_composition("studio-fixture", "c-updated-middle")
            .unwrap();
        drop(store);
        let store = test_store(&root);
        let after_delete = store.list_compositions("studio-fixture").unwrap();
        assert_eq!(
            after_delete
                .iter()
                .map(|composition| composition.composition_id.as_str())
                .collect::<Vec<_>>(),
            ["a-created-first", "b-updated-latest", "d-created-later"]
        );

        drop(store);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn review_batch_requires_an_exact_new_frame_and_only_user_resolves() {
        let root = std::env::temp_dir().join(format!(
            "track-content-studio-test-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(root.join("editing-studio")).unwrap();
        let source_v1 = root.join("source-v1.mp4");
        let source_v2 = root.join("source-v2.mp4");
        std::fs::write(&source_v1, b"synthetic version one").unwrap();
        std::fs::write(&source_v2, b"synthetic version two").unwrap();
        let proof = root.join("editing-studio/proof-0.png");
        std::fs::write(&proof, b"synthetic frame proof").unwrap();
        let proof_hash = hash_file(&proof).unwrap();
        let mut store = test_store(&root);
        let v1_request = request(
            "present-v1",
            &source_v1,
            hash_file(&source_v1).unwrap(),
            None,
            None,
        );
        let first = store
            .add_presented_version(&v1_request, &media_info(), &v1_request.sha256, &source_v1)
            .unwrap();
        assert_eq!(first.version_number, 1);
        let retried = store
            .add_presented_version(&v1_request, &media_info(), &v1_request.sha256, &source_v1)
            .unwrap();
        assert_eq!(retried.version_id, first.version_id);
        let mut retry_without_source = v1_request.clone();
        retry_without_source.path = Some(root.join("source-already-removed.mp4"));
        let recovered =
            super::super::media::present_media(&mut store, &retry_without_source, "agent").unwrap();
        assert_eq!(recovered.version_id, first.version_id);
        let draft = CommentDraft {
            project_id: "studio-fixture".into(),
            version_id: first.version_id.clone(),
            frame_index: 0,
            pts: 0,
            time_base_num: 1,
            time_base_den: 30,
            timestamp_us: 0,
            proof_path: proof.display().to_string(),
            proof_sha256: proof_hash,
            body: "Corriger le contraste sur ce plan.".into(),
            updated_at_ms: 0,
        };
        let mut pending_proof = draft.clone();
        pending_proof.proof_path.clear();
        pending_proof.proof_sha256.clear();
        store.save_draft(&pending_proof).unwrap();
        let restored = store
            .draft("studio-fixture", &first.version_id)
            .unwrap()
            .unwrap();
        assert_eq!(restored.body, draft.body);
        assert_eq!(restored.frame_index, draft.frame_index);
        assert!(restored.proof_path.is_empty());
        assert!(restored.proof_sha256.is_empty());
        store.save_draft(&draft).unwrap();
        let comment = store.create_comment(&draft).unwrap();
        store
            .toggle_comment_selection("studio-fixture", &comment.comment_id, true)
            .unwrap();
        let batch = store
            .create_batch(
                "studio-fixture",
                &first.version_id,
                "batch-request",
                "Garder un rendu naturel.",
            )
            .unwrap();
        assert_eq!(batch.status, "pending");
        assert_eq!(batch.items.len(), 1);
        assert_eq!(
            batch.items[0].frozen_comment_json["body"],
            "Corriger le contraste sur ce plan."
        );
        assert_eq!(
            store
                .claim_next("studio-fixture", "agent-test")
                .unwrap()
                .unwrap()
                .status,
            "claimed"
        );

        let mut v2_request = request(
            "present-v2",
            &source_v2,
            hash_file(&source_v2).unwrap(),
            Some(first.version_id.clone()),
            Some(batch.batch_id.clone()),
        );
        v2_request.render_id = Some(first.render_id.clone());
        let second = store
            .add_presented_version(&v2_request, &media_info(), &v2_request.sha256, &source_v2)
            .unwrap();
        assert_eq!(second.version_number, 2);
        assert_eq!(
            store.list_renders("studio-fixture", 0, 10).unwrap()[0].open_comment_count,
            1,
            "les remarques encore ouvertes d’une ancienne version restent comptées au niveau du rendu"
        );
        let index = FrameIndex {
            points: vec![
                FramePoint {
                    frame_index: 0,
                    pts: 0,
                    timestamp_us: 0,
                },
                FramePoint {
                    frame_index: 1,
                    pts: 30,
                    timestamp_us: 1_000_000,
                },
            ],
        };
        let invalid = CorrectionResult {
            comment_id: comment.comment_id.clone(),
            comment_revision: comment.revision,
            outcome: "corrected".into(),
            explanation: Some("Le contraste est corrigé.".into()),
            verification_frame_index: Some(1),
            verification_pts: Some(29),
            verification_time_us: Some(1_000_000),
            blocked_reason: None,
        };
        assert!(
            store
                .submit_correction(
                    "studio-fixture",
                    &batch.batch_id,
                    "agent-test",
                    &second.version_id,
                    &[invalid],
                    &index
                )
                .is_err()
        );
        let valid = CorrectionResult {
            comment_id: comment.comment_id.clone(),
            comment_revision: comment.revision,
            outcome: "corrected".into(),
            explanation: Some("Le contraste est corrigé.".into()),
            verification_frame_index: Some(1),
            verification_pts: Some(30),
            verification_time_us: Some(1_000_000),
            blocked_reason: None,
        };
        let submitted = store
            .submit_correction(
                "studio-fixture",
                &batch.batch_id,
                "agent-test",
                &second.version_id,
                &[valid],
                &index,
            )
            .unwrap();
        assert_eq!(submitted.status, "submitted");
        let pending_review = store
            .comments("studio-fixture", &first.version_id, 0, 10)
            .unwrap()
            .remove(0);
        assert_eq!(pending_review.status, "to_verify");
        store
            .resolve_comment("studio-fixture", &comment.comment_id, comment.revision)
            .unwrap();
        assert_eq!(
            store
                .comments("studio-fixture", &first.version_id, 0, 10)
                .unwrap()[0]
                .status,
            "resolved"
        );
        let _ = std::fs::remove_dir_all(root);
    }
}

impl StudioStore {
    pub(crate) fn existing_presentation(
        &self,
        request: &PresentRequest,
    ) -> Result<Option<Version>, String> {
        #[allow(clippy::type_complexity)]
        let existing: Option<(
            String,
            String,
            String,
            String,
            String,
            Option<String>,
            Option<String>,
            Option<String>,
            String,
        )> = self
            .database
            .connection
            .query_row(
                "SELECT v.version_id,r.project_id,v.sha256,v.render_id,r.name,
                 v.previous_version_id,v.correction_batch_id,v.artifact_id,v.origin
                 FROM studio_versions v JOIN studio_renders r USING(render_id)
                 WHERE v.request_id=?1",
                [&request.request_id],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                        row.get(5)?,
                        row.get(6)?,
                        row.get(7)?,
                        row.get(8)?,
                    ))
                },
            )
            .optional()
            .map_err(|error| {
                format!("Impossible de vérifier la reprise de présentation : {error}")
            })?;
        let Some((
            existing_id,
            existing_project,
            existing_sha,
            existing_render_id,
            existing_name,
            previous,
            batch,
            artifact,
            origin,
        )) = existing
        else {
            return Ok(None);
        };
        let same_target = match request.render_id.as_deref() {
            Some(render_id) => render_id == existing_render_id,
            None => request
                .name
                .as_deref()
                .is_some_and(|name| name.trim() == existing_name),
        };
        if existing_project != request.project_id
            || !existing_sha.eq_ignore_ascii_case(&request.sha256)
            || !same_target
            || previous != request.expected_previous_version_id
            || batch != request.correction_batch_id
            || artifact != request.artifact_id
            || origin != request.origin
        {
            return Err(
                "request_id a déjà publié une version avec un autre projet, fichier ou contexte."
                    .into(),
            );
        }
        self.version(&existing_id).map(Some)
    }

    pub fn add_presented_version(
        &mut self,
        request: &PresentRequest,
        info: &super::MediaInfo,
        source_sha: &str,
        source_path: &std::path::Path,
    ) -> Result<Version, String> {
        let project = self.active_project(&request.project_id)?;
        if project.archived {
            return Err("Un rendu ne peut pas être présenté dans un projet archivé.".into());
        }
        if let Some(existing) = self.existing_presentation(request)? {
            if !existing.sha256.eq_ignore_ascii_case(source_sha) {
                return Err("request_id a déjà publié une version avec un autre projet, fichier ou contexte.".into());
            }
            return Ok(existing);
        }
        if info.frame_count == 0
            || !info.duration_seconds.is_finite()
            || info.duration_seconds <= 0.0
        {
            return Err("Les métadonnées vidéo ne décrivent aucune image exploitable.".into());
        }
        if !matches!(request.origin.as_str(), "agent" | "user") {
            return Err("L’origine doit être agent ou user.".into());
        }
        let registry_folder = project.folder_id.clone();
        let staging = self
            .desktop_root
            .join("editing-studio")
            .join(format!("{}.partial", uuid::Uuid::new_v4()));
        let _staging_guard = StagingPath(staging.clone());
        let mut input = std::fs::File::open(source_path)
            .map_err(|e| format!("Impossible d’ouvrir le média : {e}"))?;
        let mut output = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&staging)
            .map_err(|e| format!("Impossible de préparer une copie contrôlée : {e}"))?;
        std::io::copy(&mut input, &mut output)
            .map_err(|e| format!("Copie du rendu interrompue : {e}"))?;
        output
            .sync_all()
            .map_err(|e| format!("Impossible de vérifier l’écriture du rendu : {e}"))?;
        drop(output);
        let copied_sha = crate::editing_studio::media::hash_file(&staging)?;
        if !copied_sha.eq_ignore_ascii_case(source_sha) {
            return Err("La copie du rendu ne correspond pas à l’empreinte de la source.".into());
        }
        let time = now_ms();
        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| format!("Impossible de réserver le numéro de version : {e}"))?;
        let render_id = if let Some(render_id) = request.render_id.as_deref() {
            let owner: String = tx
                .query_row(
                    "SELECT project_id FROM studio_renders WHERE render_id=?1",
                    [render_id],
                    |row| row.get(0),
                )
                .optional()
                .map_err(|e| e.to_string())?
                .ok_or(
                    "Rendu inconnu : créez un rendu explicite ou choisissez un rendu existant.",
                )?;
            if owner != request.project_id {
                return Err("Le rendu sélectionné appartient à un autre projet.".into());
            }
            render_id.to_owned()
        } else {
            let Some(render_name) = request
                .name
                .as_deref()
                .map(str::trim)
                .filter(|name| !name.is_empty())
            else {
                return Err("Un premier rendu doit déclarer son nom.".into());
            };
            let render_id = uuid::Uuid::new_v4().to_string();
            tx.execute(
                "INSERT INTO studio_renders(render_id,project_id,name,created_at_ms) VALUES(?1,?2,?3,?4)",
                params![render_id, request.project_id, render_name, time],
            )
            .map_err(|e| e.to_string())?;
            render_id
        };
        let previous:Option<String>=tx.query_row("SELECT version_id FROM studio_versions WHERE render_id=?1 ORDER BY version_number DESC LIMIT 1",[&render_id],|row|row.get(0)).optional().map_err(|e|e.to_string())?;
        if previous.as_deref() != request.expected_previous_version_id.as_deref() {
            return Err("La version précédente a changé; relisez le rendu avant de présenter cette version.".into());
        }
        if let Some(batch_id) = request.correction_batch_id.as_deref() {
            let (owner,base,status,agent,expiry):(String,String,String,Option<String>,Option<i64>)=tx.query_row("SELECT project_id,base_version_id,status,agent_id,lease_expires_at_ms FROM studio_correction_batches WHERE batch_id=?1",[batch_id],|row|Ok((row.get(0)?,row.get(1)?,row.get(2)?,row.get(3)?,row.get(4)?))).optional().map_err(|e|e.to_string())?.ok_or("Demande de correction inconnue.")?;
            if owner != request.project_id || Some(base.as_str()) != previous.as_deref() {
                return Err(
                    "La demande de correction ne correspond pas à la version précédente.".into(),
                );
            }
            if request.origin == "agent"
                && (status != "claimed"
                    || agent.as_deref() != request.agent_id.as_deref()
                    || expiry.is_none_or(|time| time < now_ms()))
            {
                return Err("Le bail de la demande doit appartenir à cet agent avant de présenter sa correction.".into());
            }
        }
        let version_number: i64 = tx
            .query_row(
                "SELECT coalesce(max(version_number),0)+1 FROM studio_versions WHERE render_id=?1",
                [&render_id],
                |row| row.get(0),
            )
            .map_err(|e| e.to_string())?;
        let relative = PathBuf::from("editing-studio")
            .join(registry_folder)
            .join(&render_id)
            .join(format!("version-{version_number:04}.mp4"));
        let target = self.desktop_root.join(&relative);
        let parent = target.parent().ok_or("Dossier de version invalide.")?;
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Impossible de préparer le dossier de rendu : {e}"))?;
        if target.exists() {
            return Err(
                "Le chemin de cette version existe déjà; aucun fichier ne sera écrasé.".into(),
            );
        }
        let frame_count = i64::try_from(info.frame_count)
            .map_err(|_| "La vidéo contient trop d’images pour être indexée sur ce profil.")?;
        std::fs::rename(&staging, &target).map_err(|error| {
            format!("Impossible de publier la copie vérifiée du rendu : {error}")
        })?;
        let version_id = uuid::Uuid::new_v4().to_string();
        let insertion=tx.execute("INSERT INTO studio_versions(version_id,render_id,version_number,previous_version_id,storage_path,sha256,duration_us,width,height,frame_count,fps_num,fps_den,time_base_num,time_base_den,codec,origin,artifact_id,request_id,correction_batch_id,created_at_ms) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20)",params![version_id,render_id,version_number,previous,target.display().to_string(),copied_sha,(info.duration_seconds*1_000_000.0).round() as i64,info.width,info.height,frame_count,info.fps_num,info.fps_den,info.time_base_num,info.time_base_den,info.codec,request.origin,request.artifact_id,request.request_id,request.correction_batch_id,time]);
        if let Err(error) = insertion {
            let _ = std::fs::remove_file(&target);
            return Err(format!(
                "Impossible d’enregistrer la nouvelle version : {error}"
            ));
        }
        if let Err(error) = insert_event(
            &tx,
            &request.project_id,
            "version",
            &version_id,
            &request.origin,
            "presented",
            serde_json::json!({"render_id":render_id,"version_number":version_number,"request_id":request.request_id,"correction_batch_id":request.correction_batch_id}),
            time,
        ) {
            let _ = std::fs::remove_file(&target);
            return Err(error);
        }
        if let Err(error) = tx.commit() {
            let _ = std::fs::remove_file(&target);
            return Err(format!(
                "Impossible de valider la nouvelle version : {error}"
            ));
        }
        self.version(&version_id)
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PresentRequest {
    pub schema_version: u32,
    pub request_id: String,
    pub project_id: String,
    pub render_id: Option<String>,
    pub name: Option<String>,
    pub expected_previous_version_id: Option<String>,
    pub artifact_id: Option<String>,
    pub path: Option<PathBuf>,
    pub sha256: String,
    #[serde(default = "default_agent_origin")]
    pub origin: String,
    #[serde(default)]
    pub agent_id: Option<String>,
    pub correction_batch_id: Option<String>,
}
fn default_agent_origin() -> String {
    "agent".into()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CorrectionItem {
    pub batch_id: String,
    pub comment_id: String,
    pub comment_revision: u64,
    pub result_status: Option<String>,
    pub explanation: Option<String>,
    pub verification_frame_index: Option<u64>,
    pub verification_pts: Option<i64>,
    pub verification_time_us: Option<i64>,
    pub blocked_reason: Option<String>,
    pub batch_status: String,
    pub agent_id: Option<String>,
    pub lease_expires_at_ms: Option<i64>,
}

fn version_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Version> {
    Ok(Version {
        version_id: row.get(0)?,
        render_id: row.get(1)?,
        version_number: row.get(2)?,
        previous_version_id: row.get(3)?,
        storage_path: row.get(4)?,
        sha256: row.get(5)?,
        duration_us: row.get(6)?,
        width: row.get::<_, i64>(7)? as u32,
        height: row.get::<_, i64>(8)? as u32,
        frame_count: row.get::<_, i64>(9)? as u64,
        fps_num: row.get::<_, i64>(10)? as u32,
        fps_den: row.get::<_, i64>(11)? as u32,
        time_base_num: row.get::<_, i64>(12)? as u32,
        time_base_den: row.get::<_, i64>(13)? as u32,
        codec: row.get(14)?,
        origin: row.get(15)?,
        artifact_id: row.get(16)?,
        correction_batch_id: row.get(17)?,
        created_at_ms: row.get(18)?,
    })
}
fn comment_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Comment> {
    Ok(Comment {
        comment_id: row.get(0)?,
        version_id: row.get(1)?,
        frame_index: row.get::<_, i64>(2)? as u64,
        pts: row.get(3)?,
        time_base_num: row.get::<_, i64>(4)? as u32,
        time_base_den: row.get::<_, i64>(5)? as u32,
        timestamp_us: row.get(6)?,
        proof_path: row.get(7)?,
        proof_sha256: row.get(8)?,
        body: row.get(9)?,
        status: row.get(10)?,
        revision: row.get::<_, i64>(11)? as u64,
        selected_for_batch: row.get::<_, i64>(12)? != 0,
        created_at_ms: row.get(13)?,
        updated_at_ms: row.get(14)?,
        correction: None,
        meta: None,
    })
}
fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or(0)
}
struct StagingPath(PathBuf);
impl Drop for StagingPath {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
#[allow(clippy::too_many_arguments)]
pub(super) fn insert_event(
    tx: &Transaction<'_>,
    project_id: &str,
    entity_type: &str,
    entity_id: &str,
    actor: &str,
    event_type: &str,
    payload: Value,
    at: i64,
) -> Result<(), String> {
    tx.execute("INSERT INTO studio_events(project_id,entity_type,entity_id,actor,event_type,payload_json,created_at_ms) VALUES(?1,?2,?3,?4,?5,?6,?7)",params![project_id,entity_type,entity_id,actor,event_type,payload.to_string(),at]).map(|_|()).map_err(|e|format!("Impossible d’écrire l’historique du Studio : {e}"))
}
fn selected_count(tx: &Transaction<'_>, batch_id: &str) -> Result<i64, String> {
    tx.query_row(
        "SELECT count(*) FROM studio_correction_items WHERE batch_id=?1",
        [batch_id],
        |row| row.get(0),
    )
    .map_err(|e| e.to_string())
}

impl StudioStore {
    pub fn delete_draft(&self, project_id: &str, version_id: &str) -> Result<(), String> {
        self.active_project(project_id)?;
        self.ensure_version_project(project_id, version_id)?;
        self.database
            .connection
            .execute(
                "DELETE FROM studio_drafts WHERE project_id=?1 AND version_id=?2",
                params![project_id, version_id],
            )
            .map_err(|error| format!("Impossible de supprimer le brouillon du Studio : {error}"))?;
        Ok(())
    }
}
