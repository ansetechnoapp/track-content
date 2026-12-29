//! Persistance SQLite WAL autonome (`assisted_generation.db`) pour la File Multi-Projets
//! « Prompts & Génération Assistée » (Lot C — 0 octet dans `storage/mod.rs`).

use super::contract::{
    AssistedBatchCopyResult, AssistedDeliveryReport, AssistedJobCreateRequest, AssistedJobKind,
    AssistedJobState, AssistedPromptJob, AssistedQueueSummary, host_matches_allowed,
    validate_and_resolve_request,
};
use crate::editing_studio::ai_video_pool::provenance_store::upsert_provenance;
use crate::editing_studio::ai_video_pool::quota::{AiVideoQuotaStore, now_unix_sec};
use crate::editing_studio::ai_video_pool::{
    CommercialStatus, MediaProvenanceV1, OriginKind, WatermarkStatus, load_builtin_registry,
};
use crate::google_drive::scope::sha256_file;
use crate::storage::Database;
use rusqlite::{Connection, OptionalExtension, params};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use uuid::Uuid;

const SCHEMA_SQL: &str = "
CREATE TABLE IF NOT EXISTS assisted_prompt_jobs (
    job_id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    project_title TEXT NOT NULL,
    folder_id TEXT NOT NULL DEFAULT '',
    channel_id TEXT NOT NULL DEFAULT '',
    passage_id TEXT,
    kind TEXT NOT NULL,
    provider_id TEXT NOT NULL,
    provider_label TEXT NOT NULL,
    target_url TEXT NOT NULL,
    allowed_hosts_json TEXT NOT NULL DEFAULT '[]',
    model_hint TEXT,
    aspect_ratio TEXT NOT NULL DEFAULT '16:9',
    dispatch_strategy TEXT NOT NULL DEFAULT 'on_demand',
    prompt_text TEXT NOT NULL,
    negative_prompt TEXT,
    anchor_image_path TEXT,
    expected_resolution TEXT,
    needs_upscale INTEGER NOT NULL DEFAULT 0,
    recommended_upscaler TEXT,
    needs_endcard_trim_ms INTEGER NOT NULL DEFAULT 0,
    state TEXT NOT NULL DEFAULT 'queued',
    armed_page_id INTEGER,
    armed_at_ms INTEGER,
    delivered_path TEXT,
    delivered_sha256 TEXT,
    delivery_origin TEXT,
    notes TEXT,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_assisted_jobs_state ON assisted_prompt_jobs(state, armed_at_ms ASC, created_at_ms ASC);
CREATE INDEX IF NOT EXISTS idx_assisted_jobs_project ON assisted_prompt_jobs(project_id, updated_at_ms DESC);

CREATE TABLE IF NOT EXISTS assisted_inbox_ingested (
    entry_key TEXT PRIMARY KEY,
    job_id TEXT NOT NULL,
    sha256 TEXT NOT NULL,
    ingested_at_ms INTEGER NOT NULL
);
";

pub struct AssistedGenerationStore {
    conn: Connection,
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn default_db_path() -> Result<PathBuf, String> {
    Ok(crate::desktop_data::root()?.join("assisted_generation.db"))
}

fn resolve_project_meta(
    project_id: &str,
    req_title: Option<&str>,
    req_folder: Option<&str>,
) -> (String, String) {
    let mut title = req_title
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let mut folder = req_folder
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);

    if (title.is_none() || folder.is_none())
        && let Ok(db) = Database::open()
        && let Ok(list) = db.list_project_registry(false)
        && let Some(found) = list
            .into_iter()
            .find(|p| p.project_id == project_id || p.folder_id == project_id)
    {
        if title.is_none() {
            title = Some(found.title);
        }
        if folder.is_none() {
            folder = Some(found.folder_id);
        }
    }

    (
        title.unwrap_or_else(|| project_id.to_owned()),
        folder.unwrap_or_default(),
    )
}

fn map_job_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<AssistedPromptJob> {
    let kind_raw: String = row.get(6)?;
    let state_raw: String = row.get(21)?;
    let hosts_raw: String = row.get(10)?;
    let allowed_hosts: Vec<String> = serde_json::from_str(&hosts_raw).unwrap_or_default();
    Ok(AssistedPromptJob {
        job_id: row.get(0)?,
        project_id: row.get(1)?,
        project_title: row.get(2)?,
        folder_id: row.get(3)?,
        channel_id: row.get(4)?,
        passage_id: row.get(5)?,
        kind: AssistedJobKind::parse(&kind_raw).unwrap_or(AssistedJobKind::AiVideoClip),
        provider_id: row.get(7)?,
        provider_label: row.get(8)?,
        target_url: row.get(9)?,
        allowed_hosts,
        model_hint: row.get(11)?,
        aspect_ratio: row.get(12)?,
        dispatch_strategy: row.get(13)?,
        prompt_text: row.get(14)?,
        negative_prompt: row.get(15)?,
        anchor_image_path: row.get(16)?,
        expected_resolution: row.get(17)?,
        needs_upscale: row.get::<_, i64>(18)? != 0,
        recommended_upscaler: row.get(19)?,
        needs_endcard_trim_ms: row.get::<_, i64>(20)?.max(0) as u32,
        state: AssistedJobState::parse(&state_raw).unwrap_or(AssistedJobState::Queued),
        armed_page_id: row.get(22)?,
        armed_at_ms: row.get(23)?,
        delivered_path: row.get(24)?,
        delivered_sha256: row.get(25)?,
        delivery_origin: row.get(26)?,
        notes: row.get(27)?,
        created_at_ms: row.get(28)?,
        updated_at_ms: row.get(29)?,
    })
}

const SELECT_JOB_COLS: &str = "
    job_id, project_id, project_title, folder_id, channel_id, passage_id,
    kind, provider_id, provider_label, target_url, allowed_hosts_json,
    model_hint, aspect_ratio, dispatch_strategy, prompt_text, negative_prompt,
    anchor_image_path, expected_resolution, needs_upscale, recommended_upscaler,
    needs_endcard_trim_ms, state, armed_page_id, armed_at_ms, delivered_path,
    delivered_sha256, delivery_origin, notes, created_at_ms, updated_at_ms
";

impl AssistedGenerationStore {
    pub fn open() -> Result<Self, String> {
        Self::open_at(&default_db_path()?)
    }

    pub fn open_at(path: &Path) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Création dossier assisted_generation.db impossible : {e}"))?;
        }
        let conn = Connection::open(path)
            .map_err(|e| format!("Ouverture assisted_generation.db impossible : {e}"))?;
        conn.busy_timeout(Duration::from_secs(2))
            .map_err(|e| format!("busy_timeout assisted_generation.db impossible : {e}"))?;
        let _ = conn.pragma_update(None, "journal_mode", "WAL");
        let _ = conn.pragma_update(None, "synchronous", "NORMAL");
        conn.execute_batch(SCHEMA_SQL)
            .map_err(|e| format!("Initialisation schéma assisted_generation.db impossible : {e}"))?;
        Ok(Self { conn })
    }

    pub fn enqueue(&mut self, req: &AssistedJobCreateRequest) -> Result<AssistedPromptJob, String> {
        let resolved = validate_and_resolve_request(req)?;
        let (project_title, folder_id) = resolve_project_meta(
            req.project_id.trim(),
            req.project_title.as_deref(),
            req.folder_id.as_deref(),
        );
        let now = now_ms();
        let job_id = format!("apj_{}", &Uuid::new_v4().simple().to_string()[..12]);
        let hosts_json =
            serde_json::to_string(&resolved.allowed_hosts).unwrap_or_else(|_| "[]".to_owned());
        let expected_res = req
            .expected_resolution
            .clone()
            .or(resolved.default_resolution);
        let aspect = if req.aspect_ratio.trim().is_empty() {
            "16:9"
        } else {
            req.aspect_ratio.trim()
        };
        let dispatch = if req.dispatch_strategy.trim().is_empty() {
            if resolved.provider_id == "taaft" || resolved.provider_id == "colab_gpu_notebook" {
                "background_batch"
            } else {
                "on_demand"
            }
        } else {
            req.dispatch_strategy.trim()
        };

        self.conn
            .execute(
                "INSERT INTO assisted_prompt_jobs (
                    job_id, project_id, project_title, folder_id, channel_id, passage_id,
                    kind, provider_id, provider_label, target_url, allowed_hosts_json,
                    model_hint, aspect_ratio, dispatch_strategy, prompt_text, negative_prompt,
                    anchor_image_path, expected_resolution, needs_upscale, recommended_upscaler,
                    needs_endcard_trim_ms, state, armed_page_id, armed_at_ms, delivered_path,
                    delivered_sha256, delivery_origin, notes, created_at_ms, updated_at_ms
                 ) VALUES (
                    ?1, ?2, ?3, ?4, ?5, ?6,
                    ?7, ?8, ?9, ?10, ?11,
                    ?12, ?13, ?14, ?15, ?16,
                    ?17, ?18, ?19, ?20,
                    ?21, 'queued', NULL, NULL, NULL,
                    NULL, NULL, ?22, ?23, ?23
                 )",
                params![
                    job_id,
                    req.project_id.trim(),
                    project_title,
                    folder_id,
                    req.channel_id.as_deref().unwrap_or("").trim(),
                    req.passage_id.as_deref().map(str::trim).filter(|s| !s.is_empty()),
                    req.kind.as_str(),
                    resolved.provider_id,
                    resolved.provider_label,
                    resolved.target_url,
                    hosts_json,
                    req.model_hint.as_deref().map(str::trim).filter(|s| !s.is_empty()),
                    aspect,
                    dispatch,
                    req.prompt_text.trim(),
                    req.negative_prompt.as_deref().map(str::trim).filter(|s| !s.is_empty()),
                    req.anchor_image_path.as_deref().map(str::trim).filter(|s| !s.is_empty()),
                    expected_res,
                    if req.needs_upscale { 1i64 } else { 0i64 },
                    req.recommended_upscaler.as_deref().map(str::trim).filter(|s| !s.is_empty()),
                    i64::from(resolved.needs_endcard_trim_ms),
                    req.notes.as_deref().map(str::trim).filter(|s| !s.is_empty()),
                    now,
                ],
            )
            .map_err(|e| format!("Insertion job assisté impossible : {e}"))?;

        self.get(&job_id)?
            .ok_or_else(|| "Job assisté créé introuvable.".to_owned())
    }

    pub fn get(&self, job_id: &str) -> Result<Option<AssistedPromptJob>, String> {
        let sql = format!("SELECT {SELECT_JOB_COLS} FROM assisted_prompt_jobs WHERE job_id = ?1");
        self.conn
            .query_row(&sql, params![job_id.trim()], map_job_row)
            .optional()
            .map_err(|e| format!("Lecture job assisté impossible : {e}"))
    }

    pub fn list(
        &self,
        project_id: Option<&str>,
        state: Option<AssistedJobState>,
        provider_id: Option<&str>,
        include_done: bool,
    ) -> Result<Vec<AssistedPromptJob>, String> {
        let sql = format!(
            "SELECT {SELECT_JOB_COLS} FROM assisted_prompt_jobs
             ORDER BY
               CASE state WHEN 'armed' THEN 0 WHEN 'queued' THEN 1 WHEN 'completed' THEN 2 ELSE 3 END ASC,
               COALESCE(armed_at_ms, created_at_ms) ASC
             LIMIT 200"
        );
        let mut stmt = self
            .conn
            .prepare(&sql)
            .map_err(|e| format!("Lecture file assistée impossible : {e}"))?;
        let rows = stmt
            .query_map([], map_job_row)
            .map_err(|e| format!("Requête file assistée impossible : {e}"))?;
        let pid_filter = project_id.map(str::trim).filter(|s| !s.is_empty());
        let prov_filter = provider_id.map(str::trim).filter(|s| !s.is_empty());
        let mut out = Vec::new();
        for row in rows {
            let job = row.map_err(|e| e.to_string())?;
            if let Some(pid) = pid_filter
                && job.project_id != pid
                && job.folder_id != pid
            {
                continue;
            }
            if let Some(st) = state {
                if job.state != st {
                    continue;
                }
            } else if !include_done
                && matches!(
                    job.state,
                    AssistedJobState::Completed | AssistedJobState::Cancelled
                )
            {
                continue;
            }
            if let Some(prov) = prov_filter
                && !job.provider_id.eq_ignore_ascii_case(prov)
            {
                continue;
            }
            out.push(job);
        }
        Ok(out)
    }

    pub fn summary(&self) -> Result<AssistedQueueSummary, String> {
        let all = self.list(None, None, None, true)?;
        let mut sum = AssistedQueueSummary::default();
        for job in &all {
            match job.state {
                AssistedJobState::Queued => sum.queued_count += 1,
                AssistedJobState::Armed => {
                    sum.armed_count += 1;
                    if sum.armed_job_id.is_none() {
                        sum.armed_job_id = Some(job.job_id.clone());
                        sum.armed_project_title = Some(job.project_title.clone());
                        sum.armed_provider_label = Some(job.provider_label.clone());
                    }
                }
                AssistedJobState::Completed => sum.completed_count += 1,
                AssistedJobState::Cancelled => {}
            }
        }
        sum.pending_count = sum.queued_count + sum.armed_count;
        Ok(sum)
    }

    pub fn has_pending_jobs(&self) -> bool {
        self.conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM assisted_prompt_jobs WHERE state IN ('queued', 'armed'))",
                [],
                |row| row.get::<_, i64>(0),
            )
            .unwrap_or(0)
            != 0
    }

    /// Arme un job pour capture de téléchargement CEF ciblée (`page_id` + `allowed_hosts`).
    pub fn arm_job(&mut self, job_id: &str, page_id: Option<i32>) -> Result<AssistedPromptJob, String> {
        let Some(job) = self.get(job_id)? else {
            return Err(format!("Job assisté introuvable : {job_id}"));
        };
        if matches!(
            job.state,
            AssistedJobState::Completed | AssistedJobState::Cancelled
        ) {
            return Err(format!(
                "Impossible d'armer un job déjà clôturé ({}).",
                job.state.as_str()
            ));
        }
        let now = now_ms();
        self.conn
            .execute(
                "UPDATE assisted_prompt_jobs SET state = 'armed', armed_page_id = ?1, armed_at_ms = ?2, updated_at_ms = ?2 WHERE job_id = ?3",
                params![page_id, now, job.job_id],
            )
            .map_err(|e| format!("Armement job assisté impossible : {e}"))?;
        self.get(&job.job_id)?
            .ok_or_else(|| "Job assisté introuvable après armement.".to_owned())
    }

    pub fn disarm_job(&mut self, job_id: &str) -> Result<AssistedPromptJob, String> {
        let now = now_ms();
        self.conn
            .execute(
                "UPDATE assisted_prompt_jobs SET state = 'queued', armed_page_id = NULL, armed_at_ms = NULL, updated_at_ms = ?1 WHERE job_id = ?2 AND state = 'armed'",
                params![now, job_id.trim()],
            )
            .map_err(|e| format!("Désarmement job assisté impossible : {e}"))?;
        self.get(job_id)?
            .ok_or_else(|| format!("Job assisté introuvable : {job_id}"))
    }

    pub fn cancel_job(&mut self, job_id: &str) -> Result<AssistedPromptJob, String> {
        let now = now_ms();
        self.conn
            .execute(
                "UPDATE assisted_prompt_jobs SET state = 'cancelled', armed_page_id = NULL, updated_at_ms = ?1 WHERE job_id = ?2",
                params![now, job_id.trim()],
            )
            .map_err(|e| format!("Annulation job assisté impossible : {e}"))?;
        self.get(job_id)?
            .ok_or_else(|| format!("Job assisté introuvable : {job_id}"))
    }

    /// Résout de manière déterministe (FIFO) le job armé correspondant au téléchargement CEF :
    /// exige une correspondance stricte d'hôte (`allowed_hosts`) et priorise le `page_id` exact.
    /// Ne capture JAMAIS un téléchargement issu d'un autre site ou d'un autre onglet non armé.
    pub fn match_armed_job_for_download(
        &self,
        page_id: Option<i32>,
        source_page_url: &str,
    ) -> Result<Option<AssistedPromptJob>, String> {
        if source_page_url.trim().is_empty() {
            return Ok(None);
        }
        let armed = self.list(None, Some(AssistedJobState::Armed), None, false)?;
        // 1. Correspondance exacte (page_id + allowed_hosts) en FIFO
        if let Some(pid) = page_id
            && let Some(exact) = armed.iter().find(|job| {
                job.armed_page_id == Some(pid)
                    && host_matches_allowed(source_page_url, &job.allowed_hosts)
            })
        {
            return Ok(Some(exact.clone()));
        }
        // 2. Repli strict sur job armé sans page_id figé + allowed_hosts identique en FIFO
        if let Some(host_only) = armed.iter().find(|job| {
            job.armed_page_id.is_none()
                && host_matches_allowed(source_page_url, &job.allowed_hosts)
        }) {
            return Ok(Some(host_only.clone()));
        }
        Ok(None)
    }

    /// Résout en FIFO un job armé appartenant exactement à `project_id` et dont
    /// `allowed_hosts` correspond à `source_page_url`, que `armed_page_id` soit `Some` ou `None`.
    pub fn match_armed_job_for_project_delivery(
        &self,
        project_id: &str,
        source_page_url: &str,
    ) -> Result<Option<AssistedPromptJob>, String> {
        if project_id.trim().is_empty() || source_page_url.trim().is_empty() {
            return Ok(None);
        }
        let armed = self.list(Some(project_id), Some(AssistedJobState::Armed), None, false)?;
        Ok(armed
            .into_iter()
            .find(|job| host_matches_allowed(source_page_url, &job.allowed_hosts)))
    }

    /// Marque un job comme livré lorsque le fichier est déjà rangé dans le hub média (ex. via CEF).
    pub fn mark_delivered_in_place(
        &mut self,
        job_id: &str,
        final_media_path: &str,
        sha256: &str,
        origin: &str,
    ) -> Result<AssistedPromptJob, String> {
        let now = now_ms();
        self.conn
            .execute(
                "UPDATE assisted_prompt_jobs
                 SET state = 'completed', armed_page_id = NULL, delivered_path = ?1,
                     delivered_sha256 = ?2, delivery_origin = ?3, updated_at_ms = ?4
                 WHERE job_id = ?5",
                params![final_media_path, sha256, origin, now, job_id.trim()],
            )
            .map_err(|e| format!("Clôture job assisté impossible : {e}"))?;
        let job = self
            .get(job_id)?
            .ok_or_else(|| format!("Job assisté introuvable : {job_id}"))?;
        let _ = seal_provenance_and_quota(&job, sha256, origin);
        Ok(job)
    }

    /// Ingère un fichier livré (glisser-déposer local, boîte `_assisted_inbox/` ou CLI `deliver`),
    /// le copie dans le bon dossier média du projet cible (jamais le mauvais projet), calcule son
    /// SHA-256, scelle sa provenance commerciale (`MediaProvenanceV1`) et clôture le job.
    pub fn deliver_file(
        &mut self,
        job_id: &str,
        source_file: &Path,
        origin: &str,
        media_root_override: Option<&Path>,
    ) -> Result<AssistedDeliveryReport, String> {
        if !source_file.is_file() {
            return Err(format!(
                "Fichier livré introuvable : {}",
                source_file.display()
            ));
        }
        let job = self
            .get(job_id)?
            .ok_or_else(|| format!("Job assisté introuvable : {job_id}"))?;
        if job.state == AssistedJobState::Cancelled {
            return Err(format!("Le job {} a été annulé.", job.job_id));
        }

        let sha256 = sha256_file(source_file)?;
        let ext = source_file
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .filter(|e| {
                matches!(
                    e.as_str(),
                    "mp4" | "mov" | "webm" | "mkv" | "png" | "jpg" | "jpeg" | "webp" | "wav" | "mp3"
                )
            })
            .ok_or_else(|| {
                format!(
                    "Extension média non supportée pour la livraison assistée : {}",
                    source_file.display()
                )
            })?;

        let dest_dir = resolve_delivery_dir(&job, media_root_override)?;
        fs::create_dir_all(&dest_dir)
            .map_err(|e| format!("Création dossier cible {} impossible : {e}", dest_dir.display()))?;
        let filename = format!("{}_{}.{}", job.job_id, &sha256[..8], ext);
        let dest_path = dest_dir.join(filename);
        if dest_path != source_file {
            let tmp = dest_path.with_extension(format!("{ext}.part"));
            fs::copy(source_file, &tmp)
                .map_err(|e| format!("Copie fichier livré impossible : {e}"))?;
            fs::rename(&tmp, &dest_path)
                .map_err(|e| format!("Finalisation atomique du fichier livré impossible : {e}"))?;
        }
        let dest_str = dest_path.to_string_lossy().into_owned();
        let now = now_ms();
        self.conn
            .execute(
                "UPDATE assisted_prompt_jobs
                 SET state = 'completed', armed_page_id = NULL, delivered_path = ?1,
                     delivered_sha256 = ?2, delivery_origin = ?3, updated_at_ms = ?4
                 WHERE job_id = ?5",
                params![dest_str, sha256, origin, now, job.job_id],
            )
            .map_err(|e| format!("Mise à jour livraison assistée impossible : {e}"))?;

        let updated = self
            .get(&job.job_id)?
            .ok_or_else(|| "Job assisté introuvable après livraison.".to_owned())?;
        let (provenance_sealed, quota_recorded) =
            seal_provenance_and_quota(&updated, &sha256, origin);

        Ok(AssistedDeliveryReport {
            job: updated,
            destination_path: dest_str,
            sha256,
            origin: origin.to_owned(),
            provenance_sealed,
            quota_recorded,
        })
    }

    /// Construit un lot copier-coller groupé (ex. 4 prompts TAAFT en lot anticipé) sans rien déléguer en recherche.
    pub fn build_copy_batch(
        &self,
        provider_id: Option<&str>,
        project_id: Option<&str>,
        max_items: usize,
    ) -> Result<AssistedBatchCopyResult, String> {
        let pending = self.list(project_id, None, provider_id, false)?;
        let capped: Vec<AssistedPromptJob> = pending
            .into_iter()
            .take(max_items.clamp(1, 12))
            .collect();
        if capped.is_empty() {
            return Err("Aucun prompt en attente correspondant à ce filtre.".to_owned());
        }
        let first = &capped[0];
        let mut blocks = Vec::new();
        for (idx, job) in capped.iter().enumerate() {
            let mut header = format!(
                "### [{}/{}] {} · Projet: {} ({})",
                idx + 1,
                capped.len(),
                job.job_id,
                job.project_title,
                job.aspect_ratio
            );
            if let Some(ref m) = job.model_hint {
                header.push_str(&format!(" · Modèle: {m}"));
            }
            if let Some(ref anchor) = job.anchor_image_path {
                header.push_str(&format!("\nImage ancre (I2V): {anchor}"));
            }
            let mut body = format!("{header}\n{}\n", job.prompt_text);
            if let Some(ref neg) = job.negative_prompt {
                body.push_str(&format!("À éviter: {neg}\n"));
            }
            body.push_str(&format!(
                "Nom de dépôt Drive (_assisted_inbox/): {}__clip.mp4",
                job.job_id
            ));
            blocks.push(body);
        }
        Ok(AssistedBatchCopyResult {
            provider_id: first.provider_id.clone(),
            provider_label: first.provider_label.clone(),
            target_url: first.target_url.clone(),
            job_ids: capped.iter().map(|j| j.job_id.clone()).collect(),
            count: capped.len(),
            copy_text: blocks.join("\n\n---\n\n"),
        })
    }

    pub fn is_inbox_entry_ingested(&self, entry_key: &str) -> bool {
        self.conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM assisted_inbox_ingested WHERE entry_key = ?1)",
                params![entry_key],
                |row| row.get::<_, i64>(0),
            )
            .unwrap_or(0)
            != 0
    }

    pub fn record_inbox_ingested(
        &mut self,
        entry_key: &str,
        job_id: &str,
        sha256: &str,
    ) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT OR REPLACE INTO assisted_inbox_ingested (entry_key, job_id, sha256, ingested_at_ms) VALUES (?1, ?2, ?3, ?4)",
                params![entry_key, job_id, sha256, now_ms()],
            )
            .map_err(|e| format!("Enregistrement inbox assistée impossible : {e}"))?;
        Ok(())
    }
}

fn resolve_delivery_dir(
    job: &AssistedPromptJob,
    media_root_override: Option<&Path>,
) -> Result<PathBuf, String> {
    let sub = job.kind.media_subfolder();
    if let Some(root) = media_root_override {
        let base = if !job.folder_id.trim().is_empty() {
            root.join(&job.folder_id)
        } else {
            root.join(&job.project_id)
        };
        return Ok(base.join(sub.replace('/', std::path::MAIN_SEPARATOR_STR)));
    }
    if !job.folder_id.trim().is_empty()
        && let Ok(project_root) = crate::project_root::discover_canonical_project_root()
        && let Some(workspace_root) = project_root.parent()
    {
        return Ok(workspace_root
            .join("medias")
            .join(&job.folder_id)
            .join(sub.replace('/', std::path::MAIN_SEPARATOR_STR)));
    }
    Ok(crate::desktop_data::root()?
        .join("assisted-deliveries")
        .join(&job.project_id)
        .join(sub.replace('/', std::path::MAIN_SEPARATOR_STR)))
}

fn seal_provenance_and_quota(
    job: &AssistedPromptJob,
    sha256: &str,
    origin: &str,
) -> (bool, bool) {
    let mut prov_ok = false;
    let mut quota_ok = false;
    let reg = load_builtin_registry().ok();
    let origin_kind = match job.kind {
        AssistedJobKind::AiImageEscalated => OriginKind::AiImage,
        AssistedJobKind::AudioOrVoiceExternal => OriginKind::RealFootage,
        AssistedJobKind::AiVideoClip | AssistedJobKind::AiVideoUpscale => OriginKind::AiVideo,
    };
    let spec = reg
        .as_ref()
        .and_then(|r| r.providers.iter().find(|p| p.id == job.provider_id));
    let prov = MediaProvenanceV1 {
        schema_version: 1,
        provider_id: job.provider_id.clone(),
        model_id: job.model_hint.clone().unwrap_or_default(),
        origin_kind,
        commercial_status: spec
            .map(|s| s.commercial_status)
            .unwrap_or(CommercialStatus::VerifiedCommercial),
        license_spdx: spec
            .map(|s| s.license_note.clone())
            .unwrap_or_else(|| "Verified commercial (assisted queue)".to_owned()),
        ai_role: None,
        generation_method: if job.kind == AssistedJobKind::AiVideoUpscale {
            "upscale".to_owned()
        } else {
            "assisted_generation".to_owned()
        },
        has_embedded_ai_audio: spec.is_some_and(|s| s.has_embedded_ai_audio),
        needs_endcard_trim_ms: job.needs_endcard_trim_ms,
        watermark_status: spec
            .map(|s| s.watermark_status)
            .unwrap_or(WatermarkStatus::Clean),
        source_url: job.target_url.clone(),
        anchor_frame_sha256: None,
        input_sha256: None,
        output_sha256: Some(sha256.to_owned()),
        passage_id: job.passage_id.clone(),
        notes: format!("Livré via File Assistée ({origin}) · job {}", job.job_id),
    };
    if let Ok(db) = Database::open()
        && upsert_provenance(&db.connection, sha256, &job.project_id, &prov).is_ok()
    {
        prov_ok = true;
    }
    if matches!(
        job.kind,
        AssistedJobKind::AiVideoClip | AssistedJobKind::AiVideoUpscale
    ) && let Some(ref registry) = reg
        && let Ok(mut qstore) = AiVideoQuotaStore::open_default()
        && qstore
            .record_clip_usage(
                registry,
                &job.provider_id,
                job.model_hint.as_deref(),
                1,
                now_unix_sec(),
            )
            .is_ok()
    {
        quota_ok = true;
    }
    (prov_ok, quota_ok)
}
