//! Retouche ciblée « ✦ Retoucher » : un geste humain sur l'aperçu devient un ticket court que tout
//! agent reçoit par `editing-studio corrections next`, avec le même bail que les lots de revue.

use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{OptionalExtension, Row, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::motion_craft_recipes::now_ms;
use super::store::StudioStore;

/// Un ticket reste lisible d'un coup d'œil par un agent : jamais d'image encodée dedans.
const MAX_TICKET_BYTES: usize = 1_200;
const MAX_INSTRUCTION_CHARS: usize = 280;
const LATEST_TICKET: &str = "production/agent-inbox/latest-targeted-edit.json";
const CAPTURES_DIR: &str = "docs/agent-captures";
const COLUMNS: &str = "batch_id, project_id, ticket_json, status, agent_id, lease_expires_at_ms, \
     outcome_json, created_at_ms, updated_at_ms";
/// À prendre : jamais réservé, rendu, ou réservé par un agent qui ne donne plus signe de vie.
const AVAILABLE: &str =
    "(status IN ('pending','released') OR (status='claimed' AND lease_expires_at_ms < ?2))";

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TargetRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TargetedEditRequest {
    pub project_id: String,
    pub composition_id: String,
    pub expected_revision: u64,
    pub clip_id: String,
    pub clip_kind: String,
    #[serde(default)]
    pub component: Option<String>,
    #[serde(default)]
    pub sub_element_id: Option<String>,
    #[serde(default)]
    pub sub_element_rect: Option<TargetRect>,
    pub playhead_us: i64,
    #[serde(default)]
    pub local_time_sec: Option<f64>,
    /// Seulement les champs réellement retouchés sur la cible.
    #[serde(default)]
    pub active_human_overrides: Option<Map<String, Value>>,
    /// Capture de l'aperçu à joindre, prise par `desktop.screenshot`.
    #[serde(default)]
    pub snapshot_source_path: Option<PathBuf>,
    pub user_instruction: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetedEditReceipt {
    pub ok: bool,
    pub batch_id: String,
    pub ticket_path: String,
    pub clipboard_text: String,
    pub pending_count: u32,
}

/// Ticket tel que le reçoit un agent, dans la même forme qu'un lot de correction.
#[derive(Clone, Debug, Serialize)]
pub struct TargetedEditBatch {
    pub kind: &'static str,
    pub batch_id: String,
    pub project_id: String,
    pub status: String,
    pub agent_id: Option<String>,
    pub lease_expires_at_ms: Option<i64>,
    pub ticket: Value,
    pub outcome: Option<Value>,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TargetedEditOutcome {
    pub schema_version: u32,
    pub project_id: String,
    pub batch_id: String,
    pub agent_id: String,
    /// `corrected` ou `blocked`.
    pub outcome: String,
    /// Ce qui a été fait, ou ce qui bloque.
    pub explanation: String,
}

fn read_batch(row: &Row<'_>) -> rusqlite::Result<TargetedEditBatch> {
    let parse = |raw: String| serde_json::from_str(&raw).unwrap_or(Value::Null);
    Ok(TargetedEditBatch {
        kind: "targeted_edit",
        batch_id: row.get(0)?,
        project_id: row.get(1)?,
        ticket: parse(row.get(2)?),
        status: row.get(3)?,
        agent_id: row.get(4)?,
        lease_expires_at_ms: row.get(5)?,
        outcome: row.get::<_, Option<String>>(6)?.map(parse),
        created_at_ms: row.get(7)?,
        updated_at_ms: row.get(8)?,
    })
}

fn format_timecode(playhead_us: i64) -> String {
    let centiseconds = playhead_us.max(0) / 10_000;
    format!(
        "{:02}:{:02}.{:02}",
        centiseconds / 6_000,
        centiseconds / 100 % 60,
        centiseconds % 100
    )
}

/// Ticket final, ramené sous sa taille maximale : les valeurs des retouches cèdent la place à leurs
/// seuls noms avant de refuser une demande.
fn build_ticket(
    request: &TargetedEditRequest,
    batch_id: &str,
    snapshot_path: Option<&str>,
) -> Result<Value, String> {
    let rounded = |value: f64| (value * 100.0).round() / 100.0;
    let mut ticket = json!({
        "ticketId": batch_id,
        "projectId": request.project_id,
        "compositionId": request.composition_id,
        "expectedRevision": request.expected_revision,
        "clipId": request.clip_id,
        "clipKind": request.clip_kind,
        "playheadUs": request.playhead_us,
        "userInstruction": request.user_instruction.trim(),
    });
    let optional = [
        ("component", request.component.as_ref().map(|v| json!(v))),
        ("subElementId", request.sub_element_id.as_ref().map(|v| json!(v))),
        (
            "subElementRect",
            request.sub_element_rect.map(|rect| {
                json!({
                    "x": rounded(rect.x), "y": rounded(rect.y),
                    "w": rounded(rect.w), "h": rounded(rect.h),
                })
            }),
        ),
        (
            "localTimeSec",
            request.local_time_sec.map(|sec| json!(rounded(sec))),
        ),
        (
            "activeHumanOverrides",
            request
                .active_human_overrides
                .as_ref()
                .filter(|fields| !fields.is_empty())
                .map(|fields| json!(fields)),
        ),
        ("snapshotPngPath", snapshot_path.map(|path| json!(path))),
    ];
    for (key, value) in optional {
        if let Some(value) = value {
            ticket[key] = value;
        }
    }
    if ticket.to_string().len() > MAX_TICKET_BYTES
        && let Some(fields) = &request.active_human_overrides
    {
        ticket["activeHumanOverrides"] = json!(fields.keys().collect::<Vec<_>>());
    }
    if ticket.to_string().len() > MAX_TICKET_BYTES {
        return Err(format!(
            "Le ticket de retouche dépasse {MAX_TICKET_BYTES} octets : raccourcis la consigne."
        ));
    }
    Ok(ticket)
}

impl StudioStore {
    fn ensure_targeted_edits_table(&self) -> Result<(), String> {
        self.database
            .connection
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS studio_targeted_edits (
                    batch_id TEXT PRIMARY KEY,
                    project_id TEXT NOT NULL,
                    ticket_json TEXT NOT NULL,
                    status TEXT NOT NULL,
                    agent_id TEXT,
                    lease_expires_at_ms INTEGER,
                    outcome_json TEXT,
                    created_at_ms INTEGER NOT NULL,
                    updated_at_ms INTEGER NOT NULL
                 );
                 CREATE INDEX IF NOT EXISTS idx_studio_targeted_edits_project
                    ON studio_targeted_edits(project_id, status, created_at_ms);",
            )
            .map_err(|e| format!("Préparation de la file de retouches impossible : {e}"))
    }

    /// Dossier du projet et son chemin relatif lisible par un agent (`project/<dossier>`).
    fn targeted_project_dir(&self, project_id: &str) -> Result<(PathBuf, String), String> {
        let folder_id = self.active_project(project_id)?.folder_id;
        let root = self
            .canonical_project_root
            .as_ref()
            .ok_or("Dossier des projets introuvable.")?;
        let root_name = root
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("project");
        Ok((
            root.join(&folder_id),
            format!("{root_name}/{folder_id}"),
        ))
    }

    /// Copie la capture dans le projet. Seules celles prises par le logiciel sont acceptées.
    fn attach_snapshot(
        &self,
        source: &Path,
        project_dir: &Path,
        batch_id: &str,
    ) -> Result<String, String> {
        let captures = self
            .desktop_root
            .join("agent-snapshots")
            .canonicalize()
            .map_err(|_| "Aucune capture de l'aperçu n'est disponible.".to_owned())?;
        let source = source
            .canonicalize()
            .map_err(|_| "La capture de l'aperçu est introuvable.".to_owned())?;
        let is_png = source
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("png"));
        if !is_png || !source.starts_with(&captures) {
            return Err("La capture jointe doit être un PNG pris par l'aperçu du Studio.".into());
        }
        let relative = format!("{CAPTURES_DIR}/point-{batch_id}.png");
        let target = project_dir.join(&relative);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Création du dossier de captures impossible : {e}"))?;
        }
        fs::copy(&source, &target).map_err(|e| format!("Copie de la capture impossible : {e}"))?;
        Ok(relative)
    }

    /// Met une retouche ciblée en file et écrit son miroir dans le dossier du projet.
    pub fn submit_targeted_edit(
        &mut self,
        request: &TargetedEditRequest,
    ) -> Result<TargetedEditReceipt, String> {
        let instruction = request.user_instruction.trim();
        if instruction.is_empty() {
            return Err("Écris ce qu'il faut changer avant d'envoyer la retouche.".into());
        }
        if instruction.chars().count() > MAX_INSTRUCTION_CHARS {
            return Err(format!(
                "La consigne de retouche est limitée à {MAX_INSTRUCTION_CHARS} caractères."
            ));
        }
        let composition = self
            .get_composition(&request.project_id, &request.composition_id)?
            .ok_or_else(|| format!("Composition introuvable : {}", request.composition_id))?;
        if !composition.clip_exists(&request.clip_id) {
            return Err(format!("Clip introuvable : {}", request.clip_id));
        }
        self.ensure_targeted_edits_table()?;

        let batch_id = format!("te_{}", &uuid::Uuid::new_v4().simple().to_string()[..12]);
        let (project_dir, relative_dir) = self.targeted_project_dir(&request.project_id)?;
        let snapshot = request
            .snapshot_source_path
            .as_deref()
            .map(|source| self.attach_snapshot(source, &project_dir, &batch_id))
            .transpose()?
            .map(|relative| format!("{relative_dir}/{relative}"));
        let ticket = build_ticket(request, &batch_id, snapshot.as_deref())?;
        let time = now_ms();
        self.database
            .connection
            .execute(
                "INSERT INTO studio_targeted_edits
                   (batch_id, project_id, ticket_json, status, created_at_ms, updated_at_ms)
                 VALUES (?1, ?2, ?3, 'pending', ?4, ?4)",
                params![batch_id, request.project_id, ticket.to_string(), time],
            )
            .map_err(|e| format!("Enregistrement de la retouche impossible : {e}"))?;

        let mirror = project_dir.join(LATEST_TICKET);
        if let Some(parent) = mirror.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Création de la boîte de réception impossible : {e}"))?;
        }
        let body = serde_json::to_string_pretty(&ticket).map_err(|e| e.to_string())?;
        fs::write(&mirror, format!("{body}\n"))
            .map_err(|e| format!("Écriture du ticket de retouche impossible : {e}"))?;

        let ticket_path = format!("{relative_dir}/{LATEST_TICKET}");
        let clipboard_text = format!(
            "Applique le ticket de retouche ciblée {ticket_path} (clip {}, élément {} @ {} : \"{instruction}\")\n\
             Ticket {batch_id} · à prendre avec : editing-studio corrections next {} --claim <agent-id>",
            request.clip_id,
            request.sub_element_id.as_deref().unwrap_or("global"),
            format_timecode(request.playhead_us),
            request.project_id,
        );
        Ok(TargetedEditReceipt {
            ok: true,
            batch_id,
            ticket_path,
            clipboard_text,
            pending_count: self.pending_targeted_edits(&request.project_id)?,
        })
    }

    /// Retouches qu'aucun agent n'est en train de traiter.
    pub fn pending_targeted_edits(&self, project_id: &str) -> Result<u32, String> {
        self.ensure_targeted_edits_table()?;
        self.database
            .connection
            .query_row(
                &format!(
                    "SELECT count(*) FROM studio_targeted_edits WHERE project_id = ?1 AND {AVAILABLE}"
                ),
                params![project_id, now_ms()],
                |row| row.get(0),
            )
            .map_err(|e| format!("Lecture de la file de retouches impossible : {e}"))
    }

    pub fn list_targeted_edits(
        &self,
        project_id: &str,
        offset: u32,
        limit: u32,
    ) -> Result<Vec<TargetedEditBatch>, String> {
        self.active_project(project_id)?;
        self.ensure_targeted_edits_table()?;
        let mut statement = self
            .database
            .connection
            .prepare(&format!(
                "SELECT {COLUMNS} FROM studio_targeted_edits WHERE project_id = ?1
                 ORDER BY created_at_ms DESC, batch_id LIMIT ?2 OFFSET ?3"
            ))
            .map_err(|e| e.to_string())?;
        statement
            .query_map(params![project_id, limit.clamp(1, 100), offset], read_batch)
            .and_then(Iterator::collect)
            .map_err(|e| format!("Lecture de la file de retouches impossible : {e}"))
    }

    /// `None` si l'identifiant n'est pas celui d'une retouche ciblée de ce projet.
    pub fn targeted_edit(
        &self,
        project_id: &str,
        batch_id: &str,
    ) -> Result<Option<TargetedEditBatch>, String> {
        self.ensure_targeted_edits_table()?;
        self.database
            .connection
            .query_row(
                &format!(
                    "SELECT {COLUMNS} FROM studio_targeted_edits
                     WHERE project_id = ?1 AND batch_id = ?2"
                ),
                params![project_id, batch_id],
                read_batch,
            )
            .optional()
            .map_err(|e| format!("Lecture de la retouche impossible : {e}"))
    }

    /// Réserve la plus ancienne retouche disponible pour un agent.
    pub fn claim_next_targeted_edit(
        &mut self,
        project_id: &str,
        agent_id: &str,
    ) -> Result<Option<TargetedEditBatch>, String> {
        self.active_project(project_id)?;
        let agent_id = agent_id.trim();
        if agent_id.is_empty() {
            return Err("L’agent doit déclarer un identifiant.".into());
        }
        self.ensure_targeted_edits_table()?;
        let time = now_ms();
        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        let candidate: Option<String> = tx
            .query_row(
                &format!(
                    "SELECT batch_id FROM studio_targeted_edits WHERE project_id = ?1 AND {AVAILABLE}
                     ORDER BY created_at_ms, batch_id LIMIT 1"
                ),
                params![project_id, time],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let Some(batch_id) = candidate else {
            return Ok(None);
        };
        tx.execute(
            "UPDATE studio_targeted_edits
             SET status = 'claimed', agent_id = ?1, lease_expires_at_ms = ?2, updated_at_ms = ?3
             WHERE batch_id = ?4",
            params![agent_id, time + super::CLAIM_LEASE_MS, time, batch_id],
        )
        .and_then(|_| tx.commit())
        .map_err(|e| format!("Réservation de la retouche impossible : {e}"))?;
        self.targeted_edit(project_id, &batch_id)
    }

    /// Change une retouche tenue par `agent_id` ; refuse si son bail a expiré.
    fn update_claimed_targeted_edit(
        &mut self,
        project_id: &str,
        batch_id: &str,
        agent_id: &str,
        status: &str,
        outcome: Option<&Value>,
    ) -> Result<TargetedEditBatch, String> {
        self.ensure_targeted_edits_table()?;
        let time = now_ms();
        let keeps_claim = status == "claimed";
        let updated = self
            .database
            .connection
            .execute(
                "UPDATE studio_targeted_edits
                 SET status = ?1, agent_id = ?2, lease_expires_at_ms = ?3, outcome_json = ?4,
                     updated_at_ms = ?5
                 WHERE project_id = ?6 AND batch_id = ?7 AND status = 'claimed'
                   AND agent_id = ?8 AND lease_expires_at_ms >= ?5",
                params![
                    status,
                    (status != "released").then_some(agent_id),
                    keeps_claim.then_some(time + super::CLAIM_LEASE_MS),
                    outcome.map(Value::to_string),
                    time,
                    project_id,
                    batch_id,
                    agent_id
                ],
            )
            .map_err(|e| format!("Mise à jour de la retouche impossible : {e}"))?;
        if updated == 0 {
            return Err("Le bail est expiré ou détenu par un autre agent.".into());
        }
        self.targeted_edit(project_id, batch_id)?
            .ok_or_else(|| "Retouche ciblée introuvable.".to_owned())
    }

    pub fn renew_targeted_edit(
        &mut self,
        project_id: &str,
        batch_id: &str,
        agent_id: &str,
    ) -> Result<TargetedEditBatch, String> {
        self.update_claimed_targeted_edit(project_id, batch_id, agent_id, "claimed", None)
    }

    pub fn release_targeted_edit(
        &mut self,
        project_id: &str,
        batch_id: &str,
        agent_id: &str,
    ) -> Result<TargetedEditBatch, String> {
        self.update_claimed_targeted_edit(project_id, batch_id, agent_id, "released", None)
    }

    /// Clôt une retouche. Elle porte sur la timeline : aucune version de rendu n'est exigée.
    pub fn complete_targeted_edit(
        &mut self,
        outcome: &TargetedEditOutcome,
    ) -> Result<TargetedEditBatch, String> {
        if !matches!(outcome.outcome.as_str(), "corrected" | "blocked") {
            return Err("outcome doit être corrected ou blocked.".into());
        }
        if outcome.explanation.trim().is_empty() {
            return Err("La remise exige une explication.".into());
        }
        self.update_claimed_targeted_edit(
            &outcome.project_id,
            &outcome.batch_id,
            &outcome.agent_id,
            "submitted",
            Some(&json!({
                "outcome": outcome.outcome,
                "explanation": outcome.explanation.trim(),
            })),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::Composition;

    struct Fixture {
        dir: PathBuf,
        store: StudioStore,
        project_id: String,
        composition_id: String,
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    fn fixture() -> Fixture {
        let dir = std::env::temp_dir().join(format!("tc_retouche_{}", uuid::Uuid::new_v4()));
        let desktop_root = dir.join("app").join("desktop");
        fs::create_dir_all(&desktop_root).unwrap();
        let mut store = StudioStore::from_root(&desktop_root).expect("store");
        let project = crate::storage::ProjectRegistryProjection {
            folder_id: "00000001".to_owned(),
            project_id: format!("projet-{}", uuid::Uuid::new_v4()),
            title: "Retouche".to_owned(),
            draft_id: None,
            archived: false,
            link_status: Default::default(),
            observed_capcut_title: None,
            link_issue: None,
        };
        store
            .database
            .ensure_local_quiz_test_project_registry(&project, &"0".repeat(64))
            .expect("projet");
        let mut composition = Composition::blank(&project.project_id, "Main");
        composition.text_clips.push(
            serde_json::from_value(json!({
                "clip_id": "t1", "track_id": composition.tracks[0].track_id, "start_us": 0,
                "duration_us": 2_000_000, "text": "Titre", "font_size_px": 48.0,
                "color_hex": "#ffffff", "x_percent": 50.0, "y_percent": 50.0,
                "alignment": "center", "bold": false
            }))
            .expect("clip texte"),
        );
        let saved = store.save_composition(&composition).expect("composition");
        Fixture {
            dir,
            store,
            project_id: project.project_id,
            composition_id: saved.composition_id,
        }
    }

    fn request(fixture: &Fixture, instruction: &str) -> TargetedEditRequest {
        serde_json::from_value(json!({
            "projectId": fixture.project_id,
            "compositionId": fixture.composition_id,
            "expectedRevision": 1,
            "clipId": "t1",
            "clipKind": "text",
            "playheadUs": 83_450_000,
            "userInstruction": instruction,
        }))
        .unwrap()
    }

    #[test]
    fn ticket_stays_small_and_reports_the_exact_target() {
        let fixture = fixture();
        let mut request = request(&fixture, "Agrandir le titre");
        request.sub_element_id = Some("headline".into());
        let mut overrides = Map::new();
        for index in 0..60 {
            overrides.insert(format!("champ{index}"), json!("valeur assez longue pour déborder"));
        }
        request.active_human_overrides = Some(overrides);
        assert!(build_ticket(&request, "te_1", None).is_ok_and(|ticket| {
            ticket.to_string().len() <= MAX_TICKET_BYTES
                && ticket["activeHumanOverrides"].is_array()
                && ticket["subElementId"] == "headline"
        }));

        request.active_human_overrides = Some(Map::from_iter([("dx".to_owned(), json!(12))]));
        let ticket = build_ticket(&request, "te_1", Some("project/1/point.png")).unwrap();
        assert_eq!(ticket["activeHumanOverrides"]["dx"], 12);
        assert_eq!(ticket["snapshotPngPath"], "project/1/point.png");
        assert_eq!(format_timecode(83_450_000), "01:23.45");
    }

    #[test]
    fn a_ticket_is_claimed_once_then_closed_by_its_agent() {
        let mut fixture = fixture();
        fixture.store.ensure_targeted_edits_table().unwrap();
        let ticket = build_ticket(&request(&fixture, "Plus grand"), "te_a", None).unwrap();
        fixture
            .store
            .database
            .connection
            .execute(
                "INSERT INTO studio_targeted_edits
                   (batch_id, project_id, ticket_json, status, created_at_ms, updated_at_ms)
                 VALUES ('te_a', ?1, ?2, 'pending', 1, 1)",
                params![fixture.project_id, ticket.to_string()],
            )
            .unwrap();
        let project_id = fixture.project_id.clone();
        let store = &mut fixture.store;
        assert_eq!(store.pending_targeted_edits(&project_id), Ok(1));

        let claimed = store
            .claim_next_targeted_edit(&project_id, "agent-1")
            .unwrap()
            .expect("une retouche à prendre");
        assert_eq!(claimed.kind, "targeted_edit");
        assert_eq!(claimed.ticket["userInstruction"], "Plus grand");
        assert_eq!(store.pending_targeted_edits(&project_id), Ok(0));
        assert!(
            store
                .claim_next_targeted_edit(&project_id, "agent-2")
                .unwrap()
                .is_none()
        );

        let mut outcome = TargetedEditOutcome {
            schema_version: 1,
            project_id: project_id.clone(),
            batch_id: "te_a".into(),
            agent_id: "agent-2".into(),
            outcome: "corrected".into(),
            explanation: "Titre passé à 72 px".into(),
        };
        assert!(store.complete_targeted_edit(&outcome).is_err());
        outcome.agent_id = "agent-1".into();
        let closed = store.complete_targeted_edit(&outcome).unwrap();
        assert_eq!(closed.status, "submitted");
        assert_eq!(closed.outcome.unwrap()["outcome"], "corrected");
    }

    #[test]
    fn a_released_ticket_returns_to_the_queue() {
        let mut fixture = fixture();
        fixture.store.ensure_targeted_edits_table().unwrap();
        fixture
            .store
            .database
            .connection
            .execute(
                "INSERT INTO studio_targeted_edits
                   (batch_id, project_id, ticket_json, status, created_at_ms, updated_at_ms)
                 VALUES ('te_b', ?1, '{}', 'pending', 1, 1)",
                params![fixture.project_id],
            )
            .unwrap();
        let project_id = fixture.project_id.clone();
        let store = &mut fixture.store;
        store
            .claim_next_targeted_edit(&project_id, "agent-1")
            .unwrap()
            .expect("prise");
        let released = store
            .release_targeted_edit(&project_id, "te_b", "agent-1")
            .unwrap();
        assert_eq!(released.status, "released");
        assert_eq!(released.agent_id, None);
        assert_eq!(store.pending_targeted_edits(&project_id), Ok(1));
    }

    #[test]
    fn unknown_clip_or_empty_instruction_is_refused() {
        let mut fixture = fixture();
        let mut request = request(&fixture, "Plus grand");
        request.clip_id = "absent".into();
        let error = fixture.store.submit_targeted_edit(&request).unwrap_err();
        assert!(error.contains("Clip introuvable"), "{error}");
        request.clip_id = "t1".into();
        request.user_instruction = "   ".into();
        assert!(fixture.store.submit_targeted_edit(&request).is_err());
    }
}
