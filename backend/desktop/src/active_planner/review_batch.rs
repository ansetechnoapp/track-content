use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::store::ActivePlannerStore;
use super::{PlannerError, PlannerResult};
use crate::capability_lab::store::CapabilityLabStore;

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReviewBatchItemRequest {
    pub comment_id: String,
    pub route: String,
    #[serde(default)]
    pub target_step_key: Option<String>,
    #[serde(default)]
    pub phase: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct ReviewBatchRequest {
    pub version_id: Option<String>,
    pub agent_id: Option<String>,
    pub items: Vec<ReviewBatchItemRequest>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewBatchItemOutcome {
    pub comment_id: String,
    pub route: String,
    pub action: String,
    pub target_id: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewBatchReport {
    pub ok: bool,
    pub project_id: String,
    pub processed_count: usize,
    pub reopened_steps: usize,
    pub inserted_steps: usize,
    pub created_project_skills: usize,
    pub promoted_niche_skills: usize,
    pub logged_software_gaps: usize,
    pub items: Vec<ReviewBatchItemOutcome>,
}

fn infer_phase_from_tag(tag: Option<&str>) -> &'static str {
    match tag.map(str::trim) {
        Some("audio") => "audio",
        Some("text" | "fact_check") => "script",
        Some("visual") => "visuals",
        _ => "assembly",
    }
}

fn format_tc(sec: f64) -> String {
    let total = sec.max(0.0).round() as u64;
    format!("{:02}:{:02}", total / 60, total % 60)
}

fn short_hash(input: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in input.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:08x}")
}

fn open_capability_lab_matching(store: &ActivePlannerStore) -> Result<CapabilityLabStore, String> {
    if let Some(db_path) = store
        .database
        .connection
        .path()
        .map(str::trim)
        .filter(|p| !p.is_empty())
    {
        let c1 = rusqlite::Connection::open(db_path).map_err(|e| e.to_string())?;
        let c2 = rusqlite::Connection::open(db_path).map_err(|e| e.to_string())?;
        let db = crate::storage::Database { connection: c1 };
        let hub_db = crate::storage::Database { connection: c2 };
        let hub = crate::workspace_hub::store::WorkspaceHubStore::from_database(hub_db)
            .map_err(|e| e.to_string())?;
        return CapabilityLabStore::build(db, hub).map_err(|e| e.to_string());
    }
    CapabilityLabStore::open().map_err(|e| e.to_string())
}

impl ActivePlannerStore {
    pub fn apply_review_batch(
        &mut self,
        project_id: &str,
        payload: &Value,
    ) -> PlannerResult<ReviewBatchReport> {
        let req: ReviewBatchRequest = serde_json::from_value(payload.clone())
            .map_err(|e| PlannerError::invalid(format!("Requête review-batch invalide : {e}")))?;

        let mut items = req.items;
        if items.is_empty() {
            let vid = req
                .version_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| {
                    PlannerError::invalid("items vide et versionId absent pour apply_review_batch.")
                })?;
            let comments = self
                .studio
                .comments(project_id, vid, 0, 250)
                .map_err(PlannerError::invalid)?;
            for c in comments {
                if c.status == "needs_correction" {
                    items.push(ReviewBatchItemRequest {
                        comment_id: c.comment_id,
                        route: "timeline_fix".to_owned(),
                        target_step_key: None,
                        phase: None,
                        note: None,
                    });
                }
            }
        }

        if items.is_empty() {
            return Err(PlannerError::invalid(
                "Aucun commentaire à traiter dans le lot de revue.",
            ));
        }

        self.ensure_unlocked()?;
        let context = self.active_context()?;
        let plan = self.plan_in_scope(project_id, &context)?;
        let steps = self.steps_for(&plan.plan_id)?;
        let agent_id = req
            .agent_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("review_batch")
            .to_owned();

        let mut reopened_steps = 0usize;
        let mut inserted_steps = 0usize;
        let mut created_project_skills = 0usize;
        let mut promoted_niche_skills = 0usize;
        let mut logged_software_gaps = 0usize;
        let mut outcomes = Vec::with_capacity(items.len());
        let mut used_step_reopen = false;

        for item in &items {
            let comment = self
                .studio
                .comments_for_comment(project_id, &item.comment_id)
                .map_err(PlannerError::invalid)?;
            let tc = if let Some(meta) = comment.meta.as_ref() {
                if meta.is_global {
                    "Global".to_owned()
                } else if let Some(end_us) = meta.end_timestamp_us.filter(|&e| e > comment.timestamp_us) {
                    format!(
                        "{} → {}",
                        format_tc(comment.timestamp_us as f64 / 1_000_000.0),
                        format_tc(end_us as f64 / 1_000_000.0)
                    )
                } else {
                    format_tc(comment.timestamp_us as f64 / 1_000_000.0)
                }
            } else {
                format_tc(comment.timestamp_us as f64 / 1_000_000.0)
            };
            let category_tag = comment
                .meta
                .as_ref()
                .and_then(|m| m.category_tag.as_deref());
            let resolved_phase = item
                .phase
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| infer_phase_from_tag(category_tag));
            let base_note = item
                .note
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(comment.body.as_str());
            let mut enriched_parts = Vec::new();
            if let Some(tag) = category_tag {
                enriched_parts.push(format!("[{tag}]"));
            }
            enriched_parts.push(base_note.to_owned());
            if let Some(clip_id) = comment.meta.as_ref().and_then(|m| m.target_clip_id.as_deref()) {
                enriched_parts.push(format!("(clip={clip_id})"));
            }
            if let Some(ann_path) = comment.meta.as_ref().and_then(|m| m.annotated_proof_path.as_deref()) {
                enriched_parts.push(format!("(preuve_annotée={ann_path})"));
            }
            let note_text_owned = enriched_parts.join(" ");
            let note_text = note_text_owned.as_str();

            match item.route.as_str() {
                "timeline_fix" => {
                    let target_key = item
                        .target_step_key
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned)
                        .or_else(|| {
                            if resolved_phase != "assembly" {
                                steps
                                    .iter()
                                    .rev()
                                    .find(|s| s.phase == resolved_phase)
                                    .map(|s| s.step_key.clone())
                            } else {
                                None
                            }
                        })
                        .or_else(|| {
                            steps
                                .iter()
                                .find(|s| s.step_key == "timeline_rough_cut")
                                .map(|s| s.step_key.clone())
                        })
                        .or_else(|| {
                            steps
                                .iter()
                                .rev()
                                .find(|s| s.phase == "assembly")
                                .map(|s| s.step_key.clone())
                        });

                    let existing_step = target_key
                        .as_deref()
                        .and_then(|k| steps.iter().find(|s| s.step_key == k));

                    if let Some(step) = existing_step
                        && !used_step_reopen
                        && matches!(step.status.as_str(), "done" | "skipped")
                    {
                        let reason = format!("[{tc}] {note_text}");
                        self.reopen_step(
                            project_id,
                            &step.step_key,
                            &json!({
                                "reason": reason,
                                "agentId": agent_id,
                            }),
                        )?;
                        used_step_reopen = true;
                        reopened_steps += 1;
                        outcomes.push(ReviewBatchItemOutcome {
                            comment_id: comment.comment_id,
                            route: item.route.clone(),
                            action: "reopened_step".to_owned(),
                            target_id: step.step_key.clone(),
                        });
                        continue;
                    }
                    let short_id = short_hash(&comment.comment_id);
                    let new_key = format!("review_fix_{short_id}");
                    self.insert_step(
                        project_id,
                        Some(&json!({
                            "stepKey": new_key,
                            "phase": resolved_phase,
                            "title": format!("Retouche [{tc}]"),
                            "objective": format!("[{tc}] {note_text}"),
                            "requiresHumanGate": false,
                        })),
                    )?;
                    inserted_steps += 1;
                    outcomes.push(ReviewBatchItemOutcome {
                        comment_id: comment.comment_id,
                        route: item.route.clone(),
                        action: "inserted_step".to_owned(),
                        target_id: new_key,
                    });
                }
                "project_skill" | "niche_skill" => {
                    let slug = format!("rev-{}", short_hash(&comment.comment_id));
                    let created = self.upsert_project_skill(
                        project_id,
                        &json!({
                            "slug": slug,
                            "title": format!("Retour revue [{tc}]"),
                            "scopeKind": "phase",
                            "scopeValue": resolved_phase,
                            "origin": "human_decision",
                            "rulesAdd": [format!("[{tc}] {note_text}")],
                        }),
                    )?;
                    let skill_id = created.project_skill_id;
                    created_project_skills += 1;
                    if item.route == "niche_skill" {
                        let _ = self.promote_project_skill_to_niche(
                            project_id,
                            &skill_id,
                            None,
                        )?;
                        promoted_niche_skills += 1;
                    }
                    outcomes.push(ReviewBatchItemOutcome {
                        comment_id: comment.comment_id,
                        route: item.route.clone(),
                        action: if item.route == "niche_skill" {
                            "promoted_niche_skill".to_owned()
                        } else {
                            "created_project_skill".to_owned()
                        },
                        target_id: skill_id,
                    });
                }
                "software_gap" => {
                    let cap = open_capability_lab_matching(self)
                        .map_err(|e| PlannerError::new("database_error", e))?;
                    let mut gap_body = json!({
                        "title": format!("Revue [{tc}] : {}", note_text.chars().take(80).collect::<String>()),
                        "layer": "workflow",
                        "severity": "medium",
                        "reference_timecode": tc,
                        "symptom": format!("Projet {project_id} @ {tc} : {note_text}"),
                    });
                    let preferred_evidence = comment
                        .meta
                        .as_ref()
                        .and_then(|m| m.annotated_proof_path.as_deref())
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| comment.proof_path.trim());
                    if !preferred_evidence.is_empty() {
                        gap_body["evidence_path"] = json!(preferred_evidence);
                    }
                    let gap = cap
                        .create_gap(Some(&plan.channel_id), &gap_body)
                        .map_err(|e| PlannerError::new("database_error", e.to_string()))?;
                    logged_software_gaps += 1;
                    outcomes.push(ReviewBatchItemOutcome {
                        comment_id: comment.comment_id,
                        route: item.route.clone(),
                        action: "logged_software_gap".to_owned(),
                        target_id: gap.gap_id,
                    });
                }
                other => {
                    return Err(PlannerError::invalid(format!(
                        "Route review_batch inconnue : {other}."
                    )));
                }
            }
        }

        Ok(ReviewBatchReport {
            ok: true,
            project_id: project_id.to_owned(),
            processed_count: outcomes.len(),
            reopened_steps,
            inserted_steps,
            created_project_skills,
            promoted_niche_skills,
            logged_software_gaps,
            items: outcomes,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_review_batch_routes_all_four_targets_on_isolated_db() {
        let dir = std::env::temp_dir().join(format!(
            "qrm_rb_4routes_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut store = ActivePlannerStore::from_path(&dir).unwrap();
        let pid = "proj_rb_test";
        let _ = store.init_plan(pid, None).unwrap();

        let render_id = "ren_rb_1";
        let version_id = "ver_rb_1";
        store
            .database
            .connection
            .execute(
                "INSERT OR IGNORE INTO projects (project_id, title, created_at_ms, updated_at_ms)
                 VALUES (?1, 'RB Test', 0, 0)",
                rusqlite::params![pid],
            )
            .unwrap();
        store
            .database
            .connection
            .execute(
                "INSERT OR IGNORE INTO project_registry (folder_id, project_id, title, draft_id, archived, link_status, observed_capcut_title, link_issue, source_fingerprint, updated_at_ms)
                 VALUES ('folder-rb-test', ?1, 'RB Test', NULL, 0, 'missing', NULL, NULL, '0000000000000000000000000000000000000000000000000000000000000000', 0)",
                rusqlite::params![pid],
            )
            .unwrap();
        store
            .database
            .connection
            .execute(
                "INSERT INTO studio_renders (render_id, project_id, name, created_at_ms)
                 VALUES (?1, ?2, 'Render 1', 0)",
                rusqlite::params![render_id, pid],
            )
            .unwrap();
        store
            .database
            .connection
            .execute(
                "INSERT INTO studio_versions (version_id, render_id, version_number, request_id, storage_path, sha256, duration_us, width, height, frame_count, fps_num, fps_den, time_base_num, time_base_den, codec, origin, created_at_ms)
                 VALUES (?1, ?2, 1, 'req_1', 'renders/v1.mp4', '0000000000000000000000000000000000000000000000000000000000000000', 60000000, 1920, 1080, 1800, 30, 1, 1, 1000000, 'h264', 'local', 0)",
                rusqlite::params![version_id, render_id],
            )
            .unwrap();

        let comments = [
            ("c_fix", 12_000_000i64, "Couper le blanc"),
            ("c_proj", 25_000_000i64, "Toujours afficher le titre"),
            ("c_niche", 40_000_000i64, "Rythme sous 4 s sur cette niche"),
            ("c_gap", 55_000_000i64, "Export 4K HDR manquant"),
        ];
        for (cid, ts, body) in comments {
            store
                .database
                .connection
                .execute(
                    "INSERT INTO studio_comments (comment_id, version_id, frame_index, pts, time_base_num, time_base_den, timestamp_us, proof_path, proof_sha256, body, status, revision, selected_for_batch, created_at_ms, updated_at_ms)
                     VALUES (?1, ?2, 0, ?3, 1, 1000000, ?3, 'proofs/frame.png', '1111111111111111111111111111111111111111111111111111111111111111', ?4, 'needs_correction', 1, 1, 0, 0)",
                    rusqlite::params![cid, version_id, ts, body],
                )
                .unwrap();
        }

        let report = store
            .apply_review_batch(
                pid,
                &json!({
                    "versionId": version_id,
                    "items": [
                        { "commentId": "c_fix", "route": "timeline_fix" },
                        { "commentId": "c_proj", "route": "project_skill", "phase": "assembly" },
                        { "commentId": "c_niche", "route": "niche_skill", "phase": "assembly" },
                        { "commentId": "c_gap", "route": "software_gap" }
                    ]
                }),
            )
            .unwrap();

        assert_eq!(report.processed_count, 4);
        assert!(report.reopened_steps + report.inserted_steps >= 1);
        assert_eq!(report.created_project_skills, 2);
        assert_eq!(report.promoted_niche_skills, 1);
        assert_eq!(report.logged_software_gaps, 1);

        let gap_count: i64 = store
            .database
            .connection
            .query_row(
                "SELECT COUNT(*) FROM capability_software_gaps",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(gap_count, 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn apply_review_batch_enriches_live_audio_range_tag_and_annotated_proof() {
        let dir = std::env::temp_dir().join(format!(
            "tc-review-batch-live-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let mut planner_store = ActivePlannerStore::from_path(&dir).unwrap();
        let pid = "proj_rb_live";
        let _ = planner_store.init_plan(pid, None).unwrap();
        planner_store
            .database
            .connection
            .execute(
                "INSERT OR IGNORE INTO projects (project_id, title, created_at_ms, updated_at_ms) VALUES (?1, 'Live Audio Batch', 0, 0)",
                rusqlite::params![pid],
            )
            .unwrap();
        planner_store
            .database
            .connection
            .execute(
                "INSERT OR IGNORE INTO project_registry (folder_id, project_id, title, draft_id, archived, link_status, observed_capcut_title, link_issue, source_fingerprint, updated_at_ms)
                 VALUES ('folder-rb-live', ?1, 'Live Audio Batch', NULL, 0, 'missing', NULL, NULL, '0000000000000000000000000000000000000000000000000000000000000000', 0)",
                rusqlite::params![pid],
            )
            .unwrap();
        let mut studio = crate::editing_studio::StudioStore::from_root(&dir).unwrap();
        let comp = crate::editing_studio::Composition::blank(pid, "Podcast");
        let comp = studio.save_composition(&comp).unwrap();
        let version = crate::editing_studio::review_live::ensure_live_composition_version(
            &studio,
            pid,
            &comp.composition_id,
        )
        .unwrap();
        let proof_file = dir.join("live-audio.png");
        std::fs::write(&proof_file, b"png").unwrap();
        let proof_sha = crate::editing_studio::hash_file(&proof_file).unwrap();
        let comment_id = "cmt_rb_live";
        studio
            .database
            .connection
            .execute(
                "INSERT INTO studio_comments (comment_id, version_id, frame_index, pts, time_base_num, time_base_den, timestamp_us, proof_path, proof_sha256, body, status, revision, selected_for_batch, created_at_ms, updated_at_ms)
                 VALUES (?1, ?2, 0, 0, 1, 30, 72000000, ?3, ?4, 'Baisser la musique', 'needs_correction', 1, 1, 0, 0)",
                rusqlite::params![comment_id, version.version_id, proof_file.to_string_lossy().as_ref(), proof_sha],
            )
            .unwrap();
        crate::editing_studio::review_live::upsert_comment_meta(
            &studio.database.connection,
            comment_id,
            &crate::editing_studio::review_live::CommentReviewMeta {
                source_kind: "composition_audio".into(),
                composition_id: Some(comp.composition_id),
                composition_revision: Some(1),
                end_timestamp_us: Some(78_000_000),
                is_global: false,
                category_tag: Some("audio".into()),
                target_clip_id: Some("aud_1".into()),
                target_track_id: Some("t_audio".into()),
                offset_in_clip_us: Some(1_000_000),
                transcript_excerpt: Some("Passage clé".into()),
                annotation: None,
                annotated_proof_path: Some("live-audio-annotated.png".into()),
            },
        )
        .unwrap();

        let outcome = planner_store
            .apply_review_batch(
                pid,
                &json!({
                    "items": [{
                        "commentId": comment_id,
                        "route": "software_gap"
                    }]
                }),
            )
            .unwrap();
        assert_eq!(outcome.logged_software_gaps, 1);

        let (symptom, evidence): (String, Option<String>) = planner_store
            .database
            .connection
            .query_row(
                "SELECT symptom, evidence_path FROM capability_software_gaps LIMIT 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert!(symptom.contains("→"), "plage [A → B] attendue : {symptom}");
        assert!(symptom.contains("[audio]"), "tag [audio] attendu : {symptom}");
        assert!(symptom.contains("live-audio-annotated.png"), "preuve annotée attendue : {symptom}");
        assert_eq!(evidence.as_deref(), Some("live-audio-annotated.png"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn apply_review_batch_infers_phase_from_comment_category_tag() {
        assert_eq!(infer_phase_from_tag(Some("audio")), "audio");
        assert_eq!(infer_phase_from_tag(Some("visual")), "visuals");
        assert_eq!(infer_phase_from_tag(Some("text")), "script");
        assert_eq!(infer_phase_from_tag(Some("fact_check")), "script");
        assert_eq!(infer_phase_from_tag(Some("motion")), "assembly");
        assert_eq!(infer_phase_from_tag(None), "assembly");

        let dir = std::env::temp_dir().join(format!(
            "tc-review-batch-phase-{}",
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let mut planner_store = ActivePlannerStore::from_path(&dir).unwrap();
        let pid = "proj_rb_phase";
        let _ = planner_store.init_plan(pid, None).unwrap();
        planner_store
            .database
            .connection
            .execute(
                "INSERT OR IGNORE INTO projects (project_id, title, created_at_ms, updated_at_ms) VALUES (?1, 'Phase Batch', 0, 0)",
                rusqlite::params![pid],
            )
            .unwrap();
        planner_store
            .database
            .connection
            .execute(
                "INSERT OR IGNORE INTO project_registry (folder_id, project_id, title, draft_id, archived, link_status, observed_capcut_title, link_issue, source_fingerprint, updated_at_ms)
                 VALUES ('folder-rb-phase', ?1, 'Phase Batch', NULL, 0, 'missing', NULL, NULL, '0000000000000000000000000000000000000000000000000000000000000000', 0)",
                rusqlite::params![pid],
            )
            .unwrap();
        let mut studio = crate::editing_studio::StudioStore::from_root(&dir).unwrap();
        let comp = crate::editing_studio::Composition::blank(pid, "Doc");
        let comp = studio.save_composition(&comp).unwrap();
        let version = crate::editing_studio::review_live::ensure_live_composition_version(
            &studio,
            pid,
            &comp.composition_id,
        )
        .unwrap();
        let proof_file = dir.join("proof.png");
        std::fs::write(&proof_file, b"png").unwrap();
        let proof_sha = crate::editing_studio::hash_file(&proof_file).unwrap();

        for (cid, tag, body) in [
            ("cmt_audio", "audio", "Ducking musique trop fort"),
            ("cmt_visual", "visual", "Remplacer le plan flou"),
            ("cmt_fact", "fact_check", "Vérifier le chiffre 2026"),
        ] {
            studio
                .database
                .connection
                .execute(
                    "INSERT INTO studio_comments (comment_id, version_id, frame_index, pts, time_base_num, time_base_den, timestamp_us, proof_path, proof_sha256, body, status, revision, selected_for_batch, created_at_ms, updated_at_ms)
                     VALUES (?1, ?2, 0, 0, 1, 30, 10000000, ?3, ?4, ?5, 'needs_correction', 1, 1, 0, 0)",
                    rusqlite::params![cid, version.version_id, proof_file.to_string_lossy().as_ref(), proof_sha, body],
                )
                .unwrap();
            crate::editing_studio::review_live::upsert_comment_meta(
                &studio.database.connection,
                cid,
                &crate::editing_studio::review_live::CommentReviewMeta {
                    source_kind: "composition_live".into(),
                    composition_id: Some(comp.composition_id.clone()),
                    composition_revision: Some(1),
                    end_timestamp_us: None,
                    is_global: false,
                    category_tag: Some(tag.into()),
                    target_clip_id: None,
                    target_track_id: None,
                    offset_in_clip_us: None,
                    transcript_excerpt: None,
                    annotation: None,
                    annotated_proof_path: None,
                },
            )
            .unwrap();
        }

        let report = planner_store
            .apply_review_batch(
                pid,
                &json!({
                    "items": [
                        { "commentId": "cmt_audio", "route": "project_skill" },
                        { "commentId": "cmt_visual", "route": "timeline_fix" },
                        { "commentId": "cmt_fact", "route": "project_skill" }
                    ]
                }),
            )
            .unwrap();
        assert_eq!(report.created_project_skills, 2);
        assert_eq!(report.inserted_steps, 1);

        let skills = planner_store.list_project_skills(pid, None, false).unwrap();
        assert!(skills.iter().any(|s| s.scope_value == "audio"), "phase audio attendue");
        assert!(skills.iter().any(|s| s.scope_value == "script"), "phase script attendue");

        let detail = planner_store.show_plan(pid).unwrap();
        let inserted = detail
            .steps
            .iter()
            .find(|s| s.step_key.starts_with("review_fix_"))
            .expect("étape retouche insérée");
        assert_eq!(inserted.phase, "visuals");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
