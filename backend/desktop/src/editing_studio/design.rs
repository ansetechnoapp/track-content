//! Versioned styleframes and durable, project-scoped review for the Editing Studio.

use super::{SCHEMA_VERSION, store::insert_event};
use crate::{editing_studio::StudioStore, project_root::discover_canonical_project_root};
use image::ImageFormat;
use rusqlite::{OptionalExtension, Row, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    fs::{self, OpenOptions},
    io::Write,
    path::{Component, Path, PathBuf},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

const MAX_DESIGN_IMAGE_BYTES: usize = 48 * 1024 * 1024;
const MAX_DESIGN_PIXELS: u64 = 80_000_000;
const DESIGN_CLAIM_LEASE_MS: i64 = 15 * 60 * 1000;
const MAX_EVENTS_PAGE: u32 = 100;
pub const REQUIRED_DESIGN_FRAMES_PER_SCENE: usize = 12;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DesignAnchor {
    General,
    Point {
        x: f64,
        y: f64,
    },
    Region {
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    },
}

impl DesignAnchor {
    fn validate(&self) -> Result<(), String> {
        let inside = |value: f64| value.is_finite() && (0.0..=1.0).contains(&value);
        match self {
            Self::General => Ok(()),
            Self::Point { x, y } if inside(*x) && inside(*y) => Ok(()),
            Self::Region {
                x,
                y,
                width,
                height,
            } if inside(*x)
                && inside(*y)
                && width.is_finite()
                && height.is_finite()
                && *width > 0.0
                && *height > 0.0
                && x + width <= 1.0
                && y + height <= 1.0 =>
            {
                Ok(())
            }
            _ => Err("L’ancrage doit rester dans l’image normalisée entre 0 et 1.".into()),
        }
    }

    fn kind(&self) -> &'static str {
        match self {
            Self::General => "general",
            Self::Point { .. } => "point",
            Self::Region { .. } => "region",
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DesignCommentKind {
    Correct,
    Redo,
    Note,
}

impl DesignCommentKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Correct => "correct",
            Self::Redo => "redo",
            Self::Note => "note",
        }
    }

    fn is_correction(self) -> bool {
        matches!(self, Self::Correct | Self::Redo)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DesignScenePlan {
    #[serde(default)]
    pub scene_id: Option<String>,
    pub sequence: u32,
    pub title: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DesignPlanRequest {
    pub schema_version: u32,
    pub request_id: String,
    pub project_id: String,
    pub expected_board_revision: i64,
    pub agent_id: String,
    pub scenes: Vec<DesignScenePlan>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DesignPlanReceipt {
    pub planned: bool,
    pub request_id: String,
    pub project_id: String,
    pub board_revision: i64,
    pub scenes: Vec<DesignScene>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DesignPresentRequest {
    pub schema_version: u32,
    pub request_id: String,
    pub project_id: String,
    #[serde(default)]
    pub scene_id: Option<String>,
    pub scene_order: u32,
    pub scene_title: String,
    #[serde(default)]
    pub frame_id: Option<String>,
    pub frame_order: u32,
    #[serde(default)]
    pub expected_board_revision: Option<i64>,
    pub source_path: PathBuf,
    pub sha256: String,
    pub intent: String,
    pub visual_rationale: String,
    pub motion_plan: String,
    #[serde(default = "agent_origin")]
    pub origin: String,
    #[serde(default)]
    pub agent_id: Option<String>,
    #[serde(default)]
    pub claim_id: Option<String>,
    #[serde(default)]
    pub source_revision_id: Option<String>,
    #[serde(default)]
    pub comment_id: Option<String>,
    #[serde(default)]
    pub comment_revision: Option<u64>,
    #[serde(default)]
    pub response_explanation: Option<String>,
    #[serde(default)]
    pub treated_comment_ids: Vec<String>,
}

fn agent_origin() -> String {
    "agent".into()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DesignPresentReceipt {
    pub presented: bool,
    pub request_id: String,
    pub project_id: String,
    pub board_revision: i64,
    pub scene_id: String,
    pub frame_id: String,
    pub treated_comment_ids: Vec<String>,
    pub revision: DesignRevision,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DesignRevision {
    pub revision_id: String,
    pub frame_id: String,
    pub revision_number: u32,
    pub previous_revision_id: Option<String>,
    pub relative_path: String,
    pub source_path: String,
    pub sha256: String,
    pub mime_type: String,
    pub width: u32,
    pub height: u32,
    pub intent: String,
    pub visual_rationale: String,
    pub motion_plan: String,
    pub decision_status: String,
    pub origin: String,
    pub agent_id: Option<String>,
    pub claim_id: Option<String>,
    pub response_explanation: Option<String>,
    pub created_at_ms: i64,
    pub image_available: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DesignFrame {
    pub frame_id: String,
    pub sequence: u32,
    #[serde(default)]
    pub duration_us: Option<i64>,
    /// Composition clip currently representing this frame, mirrored from ImageClip.design_frame_id.
    #[serde(default)]
    pub clip_id: Option<String>,
    pub revisions: Vec<DesignRevision>,
    pub current: DesignRevision,
    pub pending_corrections: u32,
    pub working_corrections: u32,
    pub corrections_to_verify: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DesignScene {
    pub scene_id: String,
    pub sequence: u32,
    pub title: String,
    pub state: String,
    pub frames: Vec<DesignFrame>,
}

impl DesignScene {
    pub fn has_required_frame_set(&self) -> bool {
        if self.frames.len() != REQUIRED_DESIGN_FRAMES_PER_SCENE || self.state == "preparing" {
            return false;
        }

        let mut sequences = [false; REQUIRED_DESIGN_FRAMES_PER_SCENE];
        let mut image_hashes = HashSet::with_capacity(REQUIRED_DESIGN_FRAMES_PER_SCENE);
        for frame in &self.frames {
            if !(1..=REQUIRED_DESIGN_FRAMES_PER_SCENE as u32).contains(&frame.sequence) {
                return false;
            }
            let slot = &mut sequences[(frame.sequence - 1) as usize];
            if *slot || !image_hashes.insert(frame.current.sha256.to_ascii_lowercase()) {
                return false;
            }
            *slot = true;
        }
        sequences.into_iter().all(|present| present)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DesignBoard {
    pub project_id: String,
    pub project_title: String,
    pub revision: i64,
    pub approved_revision: Option<i64>,
    pub approved_at_ms: Option<i64>,
    pub approval_current: bool,
    pub can_approve: bool,
    pub block_reason: Option<String>,
    pub scenes: Vec<DesignScene>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DesignCommentDraft {
    pub project_id: String,
    pub revision_id: String,
    pub body: String,
    pub kind: DesignCommentKind,
    pub anchor: DesignAnchor,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DesignComment {
    pub comment_id: String,
    pub project_id: String,
    pub frame_id: String,
    pub revision_id: String,
    pub kind: DesignCommentKind,
    pub anchor: DesignAnchor,
    pub body: String,
    pub status: String,
    pub revision: u64,
    pub corrected_revision_id: Option<String>,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DesignCorrectionClaim {
    pub claim_id: String,
    pub project_id: String,
    pub agent_id: String,
    pub status: String,
    pub lease_expires_at_ms: i64,
    pub comment: DesignComment,
    pub target: DesignRevision,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DesignEvent {
    pub event_id: i64,
    pub project_id: String,
    pub entity_type: String,
    pub entity_id: String,
    pub actor: String,
    pub event_type: String,
    pub payload: Value,
    pub created_at_ms: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DesignEventsPage {
    pub project_id: String,
    pub after_event_id: i64,
    pub next_event_id: i64,
    pub has_more: bool,
    pub events: Vec<DesignEvent>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DesignApprovalReceipt {
    pub project_id: String,
    pub board_revision: i64,
    pub approved_at_ms: i64,
    pub current: bool,
}

pub struct DesignStore {
    studio: StudioStore,
    project_root_override: Option<PathBuf>,
}

impl DesignStore {
    pub fn open() -> Result<Self, String> {
        Ok(Self {
            studio: StudioStore::open()?,
            project_root_override: None,
        })
    }

    #[cfg(test)]
    fn with_test_store(studio: StudioStore, project_root: PathBuf) -> Self {
        Self {
            studio,
            project_root_override: Some(project_root),
        }
    }

    fn project_context(
        &self,
        project_id: &str,
    ) -> Result<(crate::storage::ProjectRegistryProjection, PathBuf, PathBuf), String> {
        let project = self.studio.active_project(project_id)?;
        if project.folder_id.len() < 8
            || !project.folder_id.bytes().all(|byte| byte.is_ascii_digit())
        {
            return Err("Le dossier canonique du projet a un identifiant invalide.".into());
        }
        let root = match &self.project_root_override {
            Some(root) => root.clone(),
            None => discover_canonical_project_root()?,
        };
        let root_meta = fs::symlink_metadata(&root).map_err(|error| {
            format!("Le registre canonique project/ est inaccessible : {error}")
        })?;
        if !root_meta.is_dir() || root_meta.file_type().is_symlink() {
            return Err(
                "Le registre canonique project/ doit être un dossier local régulier.".into(),
            );
        }
        let root = root
            .canonicalize()
            .map_err(|error| format!("Impossible de résoudre la racine project/ : {error}"))?;
        let folder = root.join(&project.folder_id);
        let folder_meta = fs::symlink_metadata(&folder).map_err(|error| {
            format!(
                "Le dossier {} est inaccessible : {error}",
                project.folder_id
            )
        })?;
        if !folder_meta.is_dir() || folder_meta.file_type().is_symlink() {
            return Err(
                "Le dossier de projet canonique doit être un dossier local régulier.".into(),
            );
        }
        let folder = folder
            .canonicalize()
            .map_err(|error| format!("Impossible de résoudre le dossier de projet : {error}"))?;
        if !folder.starts_with(&root) {
            return Err("Le dossier du projet sort du registre project/ canonique.".into());
        }
        let info_path = folder.join("Info.md");
        let info_meta = fs::symlink_metadata(&info_path)
            .map_err(|error| format!("Info.md du dossier projet est inaccessible : {error}"))?;
        if !info_meta.is_file() || info_meta.file_type().is_symlink() {
            return Err("Info.md du projet doit être un fichier local régulier.".into());
        }
        let info = fs::read_to_string(&info_path)
            .map_err(|error| format!("Impossible de lire Info.md du projet : {error}"))?;
        if info_field(&info, "Identifiant Studio (`projectId`)") != project_id
            || info_field(&info, "Titre exact du projet") != project.title
        {
            return Err(
                "Le dossier canonique ne confirme plus l’identité Studio et le titre enregistrés."
                    .into(),
            );
        }
        Ok((project, root, folder))
    }

    pub fn board(&self, project_id: &str) -> Result<DesignBoard, String> {
        let (project, _root, folder) = self.project_context(project_id)?;
        let (revision, approved_revision, approved_at_ms): (i64, Option<i64>, Option<i64>) = self
            .studio
            .database
            .connection
            .query_row(
                "SELECT revision,approved_revision,approved_at_ms FROM studio_design_boards WHERE project_id=?1",
                [project_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(|error| format!("Impossible de lire la révision de la planche : {error}"))?
            .unwrap_or((0, None, None));

        let mut scene_statement = self
            .studio
            .database
            .connection
            .prepare("SELECT scene_id,sequence,title,state FROM studio_design_scenes WHERE project_id=?1 ORDER BY sequence,scene_id")
            .map_err(|error| format!("Impossible de lire les scènes de conception : {error}"))?;
        let scene_rows = scene_statement
            .query_map([project_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, u32>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                ))
            })
            .map_err(|error| {
                format!("Impossible de parcourir les scènes de conception : {error}")
            })?;
        let mut scenes = Vec::new();
        for scene_row in scene_rows {
            let (scene_id, sequence, title, state) =
                scene_row.map_err(|error| error.to_string())?;
            let mut frame_statement = self
                .studio
                .database
                .connection
                .prepare("SELECT frame_id,sequence,duration_us,clip_id FROM studio_design_frames WHERE scene_id=?1 AND project_id=?2 ORDER BY sequence,frame_id")
                .map_err(|error| format!("Impossible de lire les images de conception : {error}"))?;
            let frame_rows = frame_statement
                .query_map(params![scene_id, project_id], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, u32>(1)?,
                        row.get::<_, Option<i64>>(2)?,
                        row.get::<_, Option<String>>(3)?,
                    ))
                })
                .map_err(|error| {
                    format!("Impossible de parcourir les images de conception : {error}")
                })?;
            let mut frames = Vec::new();
            for frame_row in frame_rows {
                let (frame_id, frame_sequence, duration_us, clip_id) =
                    frame_row.map_err(|error| error.to_string())?;
                let revisions = self.revisions_for_frame(project_id, &frame_id, &folder)?;
                if let Some(current) = revisions.last().cloned() {
                    frames.push(DesignFrame {
                        frame_id,
                        sequence: frame_sequence,
                        duration_us,
                        clip_id,
                        revisions,
                        current,
                        pending_corrections: 0,
                        working_corrections: 0,
                        corrections_to_verify: 0,
                    });
                }
            }
            scenes.push(DesignScene {
                scene_id,
                sequence,
                title,
                state,
                frames,
            });
        }

        let mut comment_counts = std::collections::HashMap::<String, (u32, u32, u32)>::new();
        let mut comments_statement = self
            .studio
            .database
            .connection
            .prepare("SELECT r.frame_id,SUM(c.status='pending'),SUM(c.status='in_progress'),SUM(c.status='to_verify') FROM studio_design_comments c JOIN studio_design_revisions r ON r.revision_id=c.revision_id WHERE c.project_id=?1 AND c.kind IN ('correct','redo') AND c.status IN ('pending','in_progress','to_verify') GROUP BY r.frame_id")
            .map_err(|error| format!("Impossible de compter les retours des images : {error}"))?;
        let counts = comments_statement
            .query_map([project_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, u32>(1)?,
                    row.get::<_, u32>(2)?,
                    row.get::<_, u32>(3)?,
                ))
            })
            .map_err(|error| format!("Impossible de lire les états de correction : {error}"))?;
        for row in counts {
            let (frame_id, pending, working, to_verify) =
                row.map_err(|error| format!("Un état de correction est illisible : {error}"))?;
            comment_counts.insert(frame_id, (pending, working, to_verify));
        }
        for frame in scenes.iter_mut().flat_map(|scene| &mut scene.frames) {
            if let Some((pending, working, to_verify)) = comment_counts.get(&frame.frame_id) {
                frame.pending_corrections = *pending;
                frame.working_corrections = *working;
                frame.corrections_to_verify = *to_verify;
            }
        }

        let current_open: i64 = self
            .studio
            .database
            .connection
            .query_row(
                "SELECT count(*) FROM studio_design_comments WHERE project_id=?1 AND kind IN ('correct','redo') AND status IN ('pending','in_progress','to_verify','blocked')",
                [project_id],
                |row| row.get(0),
            )
            .map_err(|error| format!("Impossible de vérifier les corrections encore ouvertes : {error}"))?;
        let incomplete_scene = scenes.iter().find(|scene| !scene.has_required_frame_set());
        let any_missing_file = scenes
            .iter()
            .flat_map(|scene| &scene.frames)
            .any(|frame| !frame.current.image_available);
        let block_reason = if scenes.is_empty() {
            Some("La planche doit contenir au moins une scène.".into())
        } else if let Some(scene) = incomplete_scene {
            Some(Self::scene_frame_requirement_reason(scene))
        } else if any_missing_file {
            Some("Une image de la planche est introuvable dans le dossier canonique.".into())
        } else if current_open > 0 {
            Some(format!(
                "{current_open} correction(s) attendent une prise en charge ou une vérification."
            ))
        } else {
            None
        };
        Ok(DesignBoard {
            project_id: project_id.to_owned(),
            project_title: project.title,
            revision,
            approved_revision,
            approved_at_ms,
            approval_current: approved_revision == Some(revision) && block_reason.is_none(),
            can_approve: block_reason.is_none(),
            block_reason,
            scenes,
        })
    }

    fn scene_frame_requirement_reason(scene: &DesignScene) -> String {
        let count = scene.frames.len();
        let required = REQUIRED_DESIGN_FRAMES_PER_SCENE;
        if count < required {
            format!(
                "La scène « {} » doit présenter exactement {required} frames distinctes ({count}/{required}); il en manque {}.",
                scene.title,
                required - count,
            )
        } else if count > required {
            format!(
                "La scène « {} » contient {count} frames; exactement {required}, ordonnées de 1 à {required}, sont attendues.",
                scene.title,
            )
        } else {
            format!(
                "La scène « {} » doit avoir une image distincte à chacun des rangs 1 à {required}.",
                scene.title,
            )
        }
    }

    fn revisions_for_frame(
        &self,
        project_id: &str,
        frame_id: &str,
        folder: &Path,
    ) -> Result<Vec<DesignRevision>, String> {
        let mut statement = self
            .studio
            .database
            .connection
            .prepare("SELECT revision_id,frame_id,revision_number,previous_revision_id,storage_path,sha256,mime_type,width,height,intent,visual_rationale,motion_plan,decision_status,origin,agent_id,claim_id,response_explanation,created_at_ms FROM studio_design_revisions WHERE project_id=?1 AND frame_id=?2 ORDER BY revision_number")
            .map_err(|error| format!("Impossible de lire les versions de l’image : {error}"))?;
        let rows = statement
            .query_map(params![project_id, frame_id], |row| {
                design_revision_row(row, folder)
            })
            .map_err(|error| {
                format!("Impossible de parcourir les versions de l’image : {error}")
            })?;
        let mut revisions = Vec::new();
        for row in rows {
            revisions.push(
                row.map_err(|error| format!("Une révision d’image est illisible : {error}"))?,
            );
        }
        Ok(revisions)
    }

    pub fn image_revision(
        &self,
        project_id: &str,
        revision_id: &str,
    ) -> Result<DesignRevision, String> {
        self.studio.active_project(project_id)?;
        let (_project, _root, folder) = self.project_context(project_id)?;
        let mut statement = self
            .studio
            .database
            .connection
            .prepare("SELECT revision_id,frame_id,revision_number,previous_revision_id,storage_path,sha256,mime_type,width,height,intent,visual_rationale,motion_plan,decision_status,origin,agent_id,claim_id,response_explanation,created_at_ms FROM studio_design_revisions WHERE project_id=?1 AND revision_id=?2")
            .map_err(|error| format!("Impossible de préparer la lecture de l’image : {error}"))?;
        statement
            .query_row(params![project_id, revision_id], |row| {
                design_revision_row(row, &folder)
            })
            .optional()
            .map_err(|error| format!("Impossible de lire la révision d’image : {error}"))?
            .ok_or_else(|| "La révision d’image n’appartient pas au projet demandé.".into())
    }

    pub fn plan_scenes(
        &mut self,
        request: &DesignPlanRequest,
    ) -> Result<DesignPlanReceipt, String> {
        if request.schema_version != SCHEMA_VERSION || request.expected_board_revision < 0 {
            return Err(
                "La planche exige schema_version 1 et une révision attendue valide.".into(),
            );
        }
        validate_request_id(&request.request_id)?;
        validate_agent_id(&request.agent_id)?;
        if request.scenes.is_empty() || request.scenes.len() > 200 {
            return Err("Le plan doit contenir de 1 à 200 scènes.".into());
        }
        let mut ordered = request.scenes.iter().collect::<Vec<_>>();
        ordered.sort_by_key(|scene| scene.sequence);
        for (index, scene) in ordered.iter().enumerate() {
            if scene.sequence != (index + 1) as u32 {
                return Err(
                    "Les scènes du plan doivent être uniques et ordonnées de 1 à N.".into(),
                );
            }
            validate_short_text(&scene.title, 240, "Le titre de scène")?;
            if let Some(scene_id) = &scene.scene_id {
                validate_uuidish(scene_id, "scene_id")?;
            }
        }
        let (project, _root, _folder) = self.project_context(&request.project_id)?;
        let request_json = serde_json::to_vec(request).map_err(|error| error.to_string())?;
        let request_sha = sha256(&request_json);
        let time = now_ms();
        let tx = self
            .studio
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| {
                format!("Impossible de réserver la planche de conception : {error}")
            })?;
        let previous: Option<(String, String)> = tx
            .query_row(
                "SELECT request_sha256,response_json FROM studio_design_requests WHERE project_id=?1 AND request_id=?2",
                params![request.project_id, request.request_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|error| format!("Impossible de vérifier la demande de planche : {error}"))?;
        if let Some((previous_sha, response_json)) = previous {
            if previous_sha != request_sha {
                return Err(
                    "Ce request_id a déjà été utilisé avec un autre plan de scènes.".into(),
                );
            }
            let mut receipt: DesignPlanReceipt =
                serde_json::from_str(&response_json).map_err(|error| {
                    format!("Le reçu de planche enregistré est illisible : {error}")
                })?;
            tx.commit().map_err(|error| error.to_string())?;
            receipt.scenes = self.board(&request.project_id)?.scenes;
            return Ok(receipt);
        }
        ensure_board_row(&tx, &request.project_id, time)?;
        let current_revision: i64 = tx
            .query_row(
                "SELECT revision FROM studio_design_boards WHERE project_id=?1",
                [&request.project_id],
                |row| row.get(0),
            )
            .map_err(|error| error.to_string())?;
        if current_revision != request.expected_board_revision {
            return Err(format!(
                "La planche a changé (révision {current_revision}); relis-la avant de préparer les scènes."
            ));
        }
        let mut scene_ids = Vec::new();
        let mut changed = false;
        for scene in ordered {
            let existing: Option<(String, String)> = tx
                .query_row(
                    "SELECT scene_id,title FROM studio_design_scenes WHERE project_id=?1 AND sequence=?2",
                    params![request.project_id, scene.sequence],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()
                .map_err(|error| format!("Impossible de vérifier la scène {} : {error}", scene.sequence))?;
            if let Some((scene_id, title)) = existing {
                if title != scene.title
                    || scene.scene_id.as_deref().is_some_and(|id| id != scene_id)
                {
                    return Err(format!(
                        "La scène {} existe déjà sous une autre identité ou un autre titre.",
                        scene.sequence
                    ));
                }
                scene_ids.push(scene_id);
            } else {
                let scene_id = scene
                    .scene_id
                    .clone()
                    .unwrap_or_else(|| Uuid::new_v4().to_string());
                let collision: bool = tx
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM studio_design_scenes WHERE scene_id=?1)",
                        [&scene_id],
                        |row| row.get::<_, i64>(0),
                    )
                    .map_err(|error| error.to_string())?
                    != 0;
                if collision {
                    return Err("Le scene_id demandé appartient déjà à un autre projet.".into());
                }
                tx.execute(
                    "INSERT INTO studio_design_scenes(scene_id,project_id,sequence,title,state,created_at_ms,updated_at_ms) VALUES(?1,?2,?3,?4,'preparing',?5,?5)",
                    params![scene_id, request.project_id, scene.sequence, scene.title, time],
                )
                .map_err(|error| format!("Impossible d’enregistrer la scène : {error}"))?;
                scene_ids.push(scene_id);
                changed = true;
            }
        }
        let next_revision = if changed {
            current_revision.saturating_add(1)
        } else {
            current_revision
        };
        if changed {
            tx.execute(
                "UPDATE studio_design_boards SET revision=?1,approved_revision=NULL,approved_at_ms=NULL,updated_at_ms=?2 WHERE project_id=?3",
                params![next_revision, time, request.project_id],
            )
            .map_err(|error| format!("Impossible d’invalider l’ancienne validation : {error}"))?;
            insert_event(
                &tx,
                &request.project_id,
                "design_board",
                &request.request_id,
                &request.agent_id,
                "design.board.planned",
                json!({"board_revision":next_revision,"scene_ids":scene_ids}),
                time,
            )?;
        }
        let response = DesignPlanReceipt {
            planned: true,
            request_id: request.request_id.clone(),
            project_id: request.project_id.clone(),
            board_revision: next_revision,
            scenes: Vec::new(),
        };
        let response_json = serde_json::to_string(&response).map_err(|error| error.to_string())?;
        tx.execute(
            "INSERT INTO studio_design_requests(project_id,request_id,request_sha256,response_json,created_at_ms) VALUES(?1,?2,?3,?4,?5)",
            params![request.project_id, request.request_id, request_sha, response_json, time],
        )
        .map_err(|error| format!("Impossible d’enregistrer le reçu idempotent : {error}"))?;
        tx.commit()
            .map_err(|error| format!("Impossible de publier le plan de scènes : {error}"))?;
        let mut response = response;
        response.scenes = self.board(&request.project_id)?.scenes;
        // The response stored before commit remains a small durable replay receipt.
        let _ = project;
        Ok(response)
    }

    pub fn present(
        &mut self,
        request: &DesignPresentRequest,
    ) -> Result<DesignPresentReceipt, String> {
        validate_present_request(request)?;
        let (project, _root, folder) = self.project_context(&request.project_id)?;
        let request_bytes = serde_json::to_vec(request).map_err(|error| error.to_string())?;
        let request_sha = sha256(&request_bytes);
        if let Some(existing) =
            self.revision_by_request(&request.project_id, &request.request_id, &folder)?
        {
            let previous_sha: String = self.studio.database.connection.query_row(
                "SELECT request_sha256 FROM studio_design_revisions WHERE project_id=?1 AND request_id=?2",
                params![request.project_id, request.request_id],
                |row| row.get(0),
            ).map_err(|error| format!("Impossible de vérifier la reprise de présentation : {error}"))?;
            if previous_sha == request_sha {
                let scene_id = self.scene_for_frame(&request.project_id, &existing.frame_id)?;
                let board_revision = self.board(&request.project_id)?.revision;
                return Ok(DesignPresentReceipt {
                    presented: true,
                    request_id: request.request_id.clone(),
                    project_id: request.project_id.clone(),
                    board_revision,
                    scene_id,
                    frame_id: existing.frame_id.clone(),
                    treated_comment_ids: request.treated_comment_ids.clone(),
                    revision: existing,
                });
            }
            return Err("Ce request_id a déjà présenté une autre image ou description.".into());
        }

        let (bytes, width, height, mime_type, extension) =
            stage_design_image(&request.source_path, &request.sha256)?;
        let stage_path = folder
            .join("production")
            .join("design-frames")
            .join(format!(".incoming-{}.{}", Uuid::new_v4(), extension));
        let mut staging = StagingFile::create(stage_path, &bytes)?;
        let time = now_ms();
        let revision_id = Uuid::new_v4().to_string();
        let proposed_frame_id = request
            .frame_id
            .clone()
            .unwrap_or_else(|| Uuid::new_v4().to_string());
        let tx = self
            .studio
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| {
                format!("Impossible de réserver la présentation de frame : {error}")
            })?;
        ensure_project_still_active(&tx, &request.project_id, &project.folder_id)?;
        ensure_board_row(&tx, &request.project_id, time)?;
        let (board_revision,): (i64,) = tx
            .query_row(
                "SELECT revision FROM studio_design_boards WHERE project_id=?1",
                [&request.project_id],
                |row| Ok((row.get(0)?,)),
            )
            .map_err(|error| error.to_string())?;
        let is_correction = request.claim_id.is_some();
        if !is_correction && request.expected_board_revision != Some(board_revision) {
            return Err(format!(
                "La planche a changé (révision {board_revision}); relis-la avant de présenter une nouvelle frame."
            ));
        }

        let scene_id = match request.scene_id.as_deref() {
            Some(scene_id) => {
                let existing: Option<(u32, String)> = tx
                    .query_row("SELECT sequence,title FROM studio_design_scenes WHERE project_id=?1 AND scene_id=?2", params![request.project_id, scene_id], |row| Ok((row.get(0)?,row.get(1)?)))
                    .optional()
                    .map_err(|error| error.to_string())?;
                match existing {
                    Some((order, title)) if order == request.scene_order && title == request.scene_title => scene_id.to_owned(),
                    Some(_) => return Err("La scène cible ne correspond plus au projet, à l’ordre ou au titre.".into()),
                    None => return Err("La scène cible n’existe pas dans la planche du projet.".into()),
                }
            }
            None => {
                if let Some((scene_id, title)) = tx
                    .query_row("SELECT scene_id,title FROM studio_design_scenes WHERE project_id=?1 AND sequence=?2", params![request.project_id, request.scene_order], |row| Ok((row.get::<_,String>(0)?,row.get::<_,String>(1)?)))
                    .optional()
                    .map_err(|error| error.to_string())?
                {
                    if title != request.scene_title {
                        return Err("Une scène porte déjà cet ordre avec un autre titre.".into());
                    }
                    scene_id
                } else {
                    let scene_id = Uuid::new_v4().to_string();
                    tx.execute("INSERT INTO studio_design_scenes(scene_id,project_id,sequence,title,state,created_at_ms,updated_at_ms) VALUES(?1,?2,?3,?4,'preparing',?5,?5)", params![scene_id,request.project_id,request.scene_order,request.scene_title,time]).map_err(|error|format!("Impossible de créer la scène de conception : {error}"))?;
                    scene_id
                }
            }
        };

        let frame_id = if let Some(frame_id) = &request.frame_id {
            let existing: Option<(String, u32)> = tx
                .query_row("SELECT scene_id,sequence FROM studio_design_frames WHERE project_id=?1 AND frame_id=?2", params![request.project_id, frame_id], |row| Ok((row.get(0)?,row.get(1)?)))
                .optional()
                .map_err(|error| error.to_string())?;
            match existing {
                Some((frame_scene_id, sequence))
                    if frame_scene_id == scene_id && sequence == request.frame_order =>
                {
                    frame_id.clone()
                }
                Some(_) => {
                    return Err(
                        "La frame cible n’appartient pas à cette scène ou son ordre a changé."
                            .into(),
                    );
                }
                None => return Err("La frame cible n’existe pas dans le projet demandé.".into()),
            }
        } else {
            let collision: bool = tx
                .query_row("SELECT EXISTS(SELECT 1 FROM studio_design_frames WHERE scene_id=?1 AND sequence=?2)", params![scene_id,request.frame_order], |row| row.get::<_,i64>(0))
                .map_err(|error| error.to_string())? != 0;
            if collision {
                return Err("Une frame existe déjà à cet ordre; fournis son frame_id pour créer une nouvelle révision.".into());
            }
            proposed_frame_id.clone()
        };

        let duplicate_current_image: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM studio_design_frames f JOIN studio_design_revisions r ON r.project_id=f.project_id AND r.frame_id=f.frame_id WHERE f.project_id=?1 AND f.scene_id=?2 AND f.frame_id<>?3 AND r.revision_number=(SELECT max(r2.revision_number) FROM studio_design_revisions r2 WHERE r2.project_id=f.project_id AND r2.frame_id=f.frame_id) AND lower(r.sha256)=lower(?4))",
                params![request.project_id, scene_id, frame_id, request.sha256],
                |row| row.get::<_, i64>(0),
            )
            .map_err(|error| format!("Impossible de vérifier que les frames sont distinctes : {error}"))?
            != 0;
        if duplicate_current_image {
            return Err(
                "Chaque frame d’une scène doit avoir une image distincte; cette image existe déjà dans la scène.".into(),
            );
        }

        let (revision_number, previous_revision_id): (u32, Option<String>) = tx
            .query_row(
                "SELECT coalesce(max(revision_number),0), (SELECT revision_id FROM studio_design_revisions WHERE frame_id=?1 ORDER BY revision_number DESC LIMIT 1) FROM studio_design_revisions WHERE frame_id=?1",
                [&frame_id],
                |row| Ok((row.get::<_,u32>(0)?.saturating_add(1),row.get(1)?)),
            )
            .map_err(|error| format!("Impossible de numéroter la révision de frame : {error}"))?;

        let correction = if let Some(claim_id) = &request.claim_id {
            Some(validate_submission_claim(
                &tx, request, claim_id, &frame_id,
            )?)
        } else {
            None
        };
        if request.claim_id.is_none()
            && (request.comment_id.is_some()
                || request.source_revision_id.is_some()
                || request.comment_revision.is_some()
                || !request.treated_comment_ids.is_empty())
        {
            return Err(
                "Les remarques traitées exigent une réservation de correction valide.".into(),
            );
        }
        if let Some((claim_id, comment_id, comment_revision)) = &correction {
            if request.comment_id.as_deref() != Some(comment_id.as_str())
                || request.comment_revision != Some(*comment_revision)
                || request.treated_comment_ids != [comment_id.clone()]
            {
                return Err(
                    "La remise doit citer exactement la remarque et sa révision réservées.".into(),
                );
            }
            if request
                .response_explanation
                .as_deref().is_none_or(|value| value.trim().is_empty())
            {
                return Err(
                    "La remise de correction doit expliquer les changements apportés.".into(),
                );
            }
            let _ = claim_id;
        }

        if request.frame_id.is_none() {
            tx.execute("INSERT INTO studio_design_frames(frame_id,project_id,scene_id,sequence,created_at_ms) VALUES(?1,?2,?3,?4,?5)", params![frame_id,request.project_id,scene_id,request.frame_order,time]).map_err(|error|format!("Impossible d’enregistrer la frame de conception : {error}"))?;
        }
        let relative_path =
            format!("production/design-frames/{frame_id}/{revision_id}.{extension}");
        publish_staged_image(&mut staging, &folder, &relative_path)?;
        tx.execute(
            "INSERT INTO studio_design_revisions(revision_id,project_id,frame_id,revision_number,previous_revision_id,storage_path,sha256,mime_type,width,height,intent,visual_rationale,motion_plan,decision_status,origin,agent_id,request_id,request_sha256,claim_id,response_explanation,created_at_ms) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,'proposed',?14,?15,?16,?17,?18,?19,?20)",
            params![revision_id,request.project_id,frame_id,revision_number,previous_revision_id,relative_path,request.sha256.to_ascii_lowercase(),mime_type,width,height,request.intent,request.visual_rationale,request.motion_plan,request.origin,request.agent_id,request.request_id,request_sha,request.claim_id,request.response_explanation,time],
        )
        .map_err(|error| format!("Impossible d’enregistrer la révision d’image : {error}"))?;
        tx.execute("UPDATE studio_design_scenes SET state='proposal',updated_at_ms=?1 WHERE scene_id=?2 AND project_id=?3", params![time,scene_id,request.project_id]).map_err(|error|format!("Impossible de mettre à jour l’état de la scène : {error}"))?;
        let next_board_revision = board_revision.saturating_add(1);
        tx.execute("UPDATE studio_design_boards SET revision=?1,approved_revision=NULL,approved_at_ms=NULL,updated_at_ms=?2 WHERE project_id=?3", params![next_board_revision,time,request.project_id]).map_err(|error|format!("Impossible d’invalider l’autorisation d’animation : {error}"))?;
        insert_event(
            &tx,
            &request.project_id,
            "design_revision",
            &revision_id,
            request.agent_id.as_deref().unwrap_or("user"),
            "design.revision.presented",
            json!({"scene_id":scene_id,"frame_id":frame_id,"revision_id":revision_id,"revision_number":revision_number,"board_revision":next_board_revision,"request_id":request.request_id,"sha256":request.sha256}),
            time,
        )?;
        if let Some((claim_id, comment_id, comment_revision)) = correction {
            let changed = tx.execute("UPDATE studio_design_comments SET status='to_verify',corrected_revision_id=?1,updated_at_ms=?2 WHERE comment_id=?3 AND revision=?4 AND status='in_progress'", params![revision_id,time,comment_id,comment_revision as i64]).map_err(|error|format!("Impossible de publier la correction sur sa remarque : {error}"))?;
            if changed != 1 {
                return Err("La remarque a changé pendant la remise; la nouvelle image n’a pas été publiée.".into());
            }
            let changed_claim = tx.execute("UPDATE studio_design_claims SET status='submitted',submitted_revision_id=?1,updated_at_ms=?2 WHERE claim_id=?3 AND status='working' AND agent_id=?4 AND comment_id=?5 AND comment_revision=?6", params![revision_id,time,claim_id,request.agent_id,comment_id,comment_revision as i64]).map_err(|error|format!("Impossible d’accuser réception de la correction : {error}"))?;
            if changed_claim != 1 {
                return Err(
                    "La réservation de correction n’est plus détenue par cet agent.".into(),
                );
            }
            insert_event(
                &tx,
                &request.project_id,
                "design_comment",
                &comment_id,
                request.agent_id.as_deref().unwrap_or("agent"),
                "design.correction.to_verify",
                json!({"comment_revision":comment_revision,"revision_id":revision_id,"claim_id":claim_id,"explanation":request.response_explanation,"treated_comment_ids":request.treated_comment_ids,"board_revision":next_board_revision}),
                time,
            )?;
        }
        tx.commit()
            .map_err(|error| format!("Impossible de publier l’image de conception : {error}"))?;
        staging.keep_published();
        let revision = self.image_revision(&request.project_id, &revision_id)?;
        Ok(DesignPresentReceipt {
            presented: true,
            request_id: request.request_id.clone(),
            project_id: request.project_id.clone(),
            board_revision: next_board_revision,
            scene_id,
            frame_id,
            treated_comment_ids: request.treated_comment_ids.clone(),
            revision,
        })
    }

    pub fn comments(
        &self,
        project_id: &str,
        revision_id: &str,
        offset: u32,
        limit: u32,
    ) -> Result<Vec<DesignComment>, String> {
        self.studio.active_project(project_id)?;
        ensure_revision_project(&self.studio.database.connection, project_id, revision_id)?;
        let limit = limit.clamp(1, MAX_EVENTS_PAGE);
        let mut statement = self
            .studio
            .database
            .connection
            .prepare("SELECT c.comment_id,c.project_id,r.frame_id,c.revision_id,c.kind,c.anchor_json,c.body,c.status,c.revision,c.corrected_revision_id,c.created_at_ms,c.updated_at_ms FROM studio_design_comments c JOIN studio_design_revisions r ON r.revision_id=c.revision_id WHERE c.project_id=?1 AND c.revision_id=?2 ORDER BY c.created_at_ms,c.comment_id LIMIT ?3 OFFSET ?4")
            .map_err(|error| format!("Impossible de préparer les remarques de frame : {error}"))?;
        let rows = statement
            .query_map(
                params![project_id, revision_id, limit, offset],
                design_comment_row,
            )
            .map_err(|error| format!("Impossible de parcourir les remarques de frame : {error}"))?;
        let mut comments = Vec::new();
        for row in rows {
            comments.push(
                row.map_err(|error| format!("Une remarque de frame est illisible : {error}"))?,
            );
        }
        Ok(comments)
    }

    pub fn save_comment_draft(&mut self, draft: &DesignCommentDraft) -> Result<(), String> {
        self.studio.active_project(&draft.project_id)?;
        validate_body(&draft.body, true)?;
        draft.anchor.validate()?;
        ensure_revision_project(
            &self.studio.database.connection,
            &draft.project_id,
            &draft.revision_id,
        )?;
        let anchor_json =
            serde_json::to_string(&draft.anchor).map_err(|error| error.to_string())?;
        let time = now_ms();
        self.studio
            .database
            .connection
            .execute(
                "INSERT INTO studio_design_drafts(project_id,revision_id,body,kind,anchor_type,anchor_json,updated_at_ms) VALUES(?1,?2,?3,?4,?5,?6,?7) ON CONFLICT(project_id,revision_id) DO UPDATE SET body=excluded.body,kind=excluded.kind,anchor_type=excluded.anchor_type,anchor_json=excluded.anchor_json,updated_at_ms=excluded.updated_at_ms",
                params![draft.project_id, draft.revision_id, draft.body, draft.kind.as_str(), draft.anchor.kind(), anchor_json, time],
            )
            .map_err(|error| format!("Impossible de sauvegarder le brouillon de remarque : {error}"))?;
        Ok(())
    }

    #[cfg(test)]
    pub fn comment_draft(
        &self,
        project_id: &str,
        revision_id: &str,
    ) -> Result<Option<DesignCommentDraft>, String> {
        self.studio.active_project(project_id)?;
        ensure_revision_project(&self.studio.database.connection, project_id, revision_id)?;
        let value: Option<(String, String, String)> = self
            .studio
            .database
            .connection
            .query_row(
                "SELECT body,kind,anchor_json FROM studio_design_drafts WHERE project_id=?1 AND revision_id=?2",
                params![project_id, revision_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(|error| format!("Impossible de reprendre le brouillon de remarque : {error}"))?;
        value
            .map(|(body, kind, anchor_json)| {
                Ok(DesignCommentDraft {
                    project_id: project_id.to_owned(),
                    revision_id: revision_id.to_owned(),
                    body,
                    kind: parse_kind(&kind)?,
                    anchor: serde_json::from_str(&anchor_json).map_err(|error| {
                        format!("L’ancrage du brouillon est illisible : {error}")
                    })?,
                })
            })
            .transpose()
    }

    pub fn publish_comment(&mut self, draft: &DesignCommentDraft) -> Result<DesignComment, String> {
        self.studio.active_project(&draft.project_id)?;
        validate_body(&draft.body, false)?;
        draft.anchor.validate()?;
        let anchor_json =
            serde_json::to_string(&draft.anchor).map_err(|error| error.to_string())?;
        let time = now_ms();
        let comment_id = Uuid::new_v4().to_string();
        let tx = self
            .studio
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| format!("Impossible de publier la remarque : {error}"))?;
        let (frame_id,): (String,) = tx
            .query_row(
                "SELECT frame_id FROM studio_design_revisions WHERE project_id=?1 AND revision_id=?2",
                params![draft.project_id, draft.revision_id],
                |row| Ok((row.get(0)?,)),
            )
            .optional()
            .map_err(|error| error.to_string())?
            .ok_or("La révision ciblée n’appartient pas au projet actif.")?;
        let status = if draft.kind.is_correction() {
            "pending"
        } else {
            "open"
        };
        tx.execute(
            "INSERT INTO studio_design_comments(comment_id,project_id,revision_id,kind,anchor_type,anchor_json,body,status,revision,created_at_ms,updated_at_ms) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,1,?9,?9)",
            params![comment_id,draft.project_id,draft.revision_id,draft.kind.as_str(),draft.anchor.kind(),anchor_json,draft.body,status,time],
        )
        .map_err(|error| format!("Impossible d’enregistrer la remarque de conception : {error}"))?;
        tx.execute(
            "INSERT INTO studio_design_comment_revisions(comment_id,revision,body,anchor_json,actor,created_at_ms) VALUES(?1,1,?2,?3,'user',?4)",
            params![comment_id,draft.body,anchor_json,time],
        )
        .map_err(|error| format!("Impossible de conserver l’historique de la remarque : {error}"))?;
        let mut board_revision = board_revision_tx(&tx, &draft.project_id)?;
        if draft.kind.is_correction() {
            board_revision = bump_board_revision(&tx, &draft.project_id, time)?;
        }
        insert_event(
            &tx,
            &draft.project_id,
            "design_comment",
            &comment_id,
            "user",
            if draft.kind.is_correction() {
                "design.correction.requested"
            } else {
                "design.comment.created"
            },
            json!({"revision_id":draft.revision_id,"frame_id":frame_id,"kind":draft.kind,"anchor":draft.anchor,"comment_revision":1,"status":status,"board_revision":board_revision}),
            time,
        )?;
        tx.execute(
            "DELETE FROM studio_design_drafts WHERE project_id=?1 AND revision_id=?2",
            params![draft.project_id, draft.revision_id],
        )
        .map_err(|error| error.to_string())?;
        tx.commit()
            .map_err(|error| format!("Impossible de publier l’événement de remarque : {error}"))?;
        self.comment_by_id(&draft.project_id, &comment_id)
    }

    fn comment_by_id(&self, project_id: &str, comment_id: &str) -> Result<DesignComment, String> {
        let mut statement = self
            .studio
            .database
            .connection
            .prepare("SELECT c.comment_id,c.project_id,r.frame_id,c.revision_id,c.kind,c.anchor_json,c.body,c.status,c.revision,c.corrected_revision_id,c.created_at_ms,c.updated_at_ms FROM studio_design_comments c JOIN studio_design_revisions r ON r.revision_id=c.revision_id WHERE c.project_id=?1 AND c.comment_id=?2")
            .map_err(|error| error.to_string())?;
        statement
            .query_row(params![project_id, comment_id], design_comment_row)
            .optional()
            .map_err(|error| error.to_string())?
            .ok_or_else(|| "La remarque n’existe plus dans ce projet.".into())
    }

    pub fn claim_next(
        &mut self,
        project_id: &str,
        agent_id: &str,
    ) -> Result<Option<DesignCorrectionClaim>, String> {
        self.studio.active_project(project_id)?;
        validate_agent_id(agent_id)?;
        let time = now_ms();
        let tx = self
            .studio
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| format!("Impossible de réserver une correction de frame : {error}"))?;
        expire_design_claims(&tx, project_id, time)?;
        let pending: Option<(String, i64, String, String)> = tx
            .query_row(
                "SELECT c.comment_id,c.revision,c.revision_id,r.frame_id FROM studio_design_comments c JOIN studio_design_revisions r ON r.revision_id=c.revision_id WHERE c.project_id=?1 AND c.kind IN ('correct','redo') AND c.status='pending' AND NOT EXISTS(SELECT 1 FROM studio_design_claims q WHERE q.comment_id=c.comment_id AND q.status IN ('claimed','working')) ORDER BY c.created_at_ms,c.comment_id LIMIT 1",
                [project_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()
            .map_err(|error| format!("Impossible de lire la file des corrections de conception : {error}"))?;
        let Some((comment_id, comment_revision, target_revision_id, _frame_id)) = pending else {
            tx.commit().map_err(|error| error.to_string())?;
            return Ok(None);
        };
        let claim_id = Uuid::new_v4().to_string();
        let expires = time.saturating_add(DESIGN_CLAIM_LEASE_MS);
        tx.execute(
            "INSERT INTO studio_design_claims(claim_id,project_id,comment_id,comment_revision,agent_id,status,lease_expires_at_ms,created_at_ms,updated_at_ms) VALUES(?1,?2,?3,?4,?5,'claimed',?6,?7,?7)",
            params![claim_id,project_id,comment_id,comment_revision,agent_id,expires,time],
        )
        .map_err(|error| format!("Impossible de réserver la correction : {error}"))?;
        insert_event(
            &tx,
            project_id,
            "design_claim",
            &claim_id,
            agent_id,
            "design.correction.claimed",
            json!({"comment_id":comment_id,"comment_revision":comment_revision,"target_revision_id":target_revision_id,"lease_expires_at_ms":expires}),
            time,
        )?;
        tx.commit()
            .map_err(|error| format!("Impossible de valider la réservation : {error}"))?;
        self.claim_by_id(project_id, &claim_id).map(Some)
    }

    pub fn acknowledge_claim(
        &mut self,
        project_id: &str,
        claim_id: &str,
        agent_id: &str,
    ) -> Result<DesignCorrectionClaim, String> {
        self.studio.active_project(project_id)?;
        let time = now_ms();
        let tx = self
            .studio
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| {
                format!("Impossible d’accuser réception de la correction : {error}")
            })?;
        let (comment_id, comment_revision, expires, status): (String, i64, i64, String) = tx
            .query_row("SELECT comment_id,comment_revision,lease_expires_at_ms,status FROM studio_design_claims WHERE project_id=?1 AND claim_id=?2 AND agent_id=?3", params![project_id,claim_id,agent_id], |row| Ok((row.get(0)?,row.get(1)?,row.get(2)?,row.get(3)?)))
            .optional()
            .map_err(|error| error.to_string())?
            .ok_or("La réservation de correction n’appartient pas à cet agent ou projet.")?;
        if expires <= time || status != "claimed" {
            return Err(
                "La correction n’est plus en attente de prise en charge par cet agent.".into(),
            );
        }
        let changed = tx.execute("UPDATE studio_design_claims SET status='working',updated_at_ms=?1 WHERE claim_id=?2 AND status='claimed' AND lease_expires_at_ms>?1", params![time,claim_id]).map_err(|error|error.to_string())?;
        if changed != 1 {
            return Err("La réservation vient d’être prise ou a expiré.".into());
        }
        let changed = tx.execute("UPDATE studio_design_comments SET status='in_progress',updated_at_ms=?1 WHERE comment_id=?2 AND revision=?3 AND status='pending'", params![time,comment_id,comment_revision]).map_err(|error|error.to_string())?;
        if changed != 1 {
            return Err("La remarque a changé avant l’accusé de réception.".into());
        }
        insert_event(
            &tx,
            project_id,
            "design_claim",
            claim_id,
            agent_id,
            "design.correction.acknowledged",
            json!({"comment_id":comment_id,"comment_revision":comment_revision}),
            time,
        )?;
        tx.commit().map_err(|error| error.to_string())?;
        self.claim_by_id(project_id, claim_id)
    }

    pub fn renew_claim(
        &mut self,
        project_id: &str,
        claim_id: &str,
        agent_id: &str,
    ) -> Result<DesignCorrectionClaim, String> {
        self.studio.active_project(project_id)?;
        let time = now_ms();
        let expires = time.saturating_add(DESIGN_CLAIM_LEASE_MS);
        let tx = self
            .studio
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| error.to_string())?;
        let changed = tx.execute("UPDATE studio_design_claims SET lease_expires_at_ms=?1,updated_at_ms=?2 WHERE project_id=?3 AND claim_id=?4 AND agent_id=?5 AND status IN ('claimed','working') AND lease_expires_at_ms>?2", params![expires,time,project_id,claim_id,agent_id]).map_err(|error|format!("Impossible de renouveler la réservation : {error}"))?;
        if changed != 1 {
            return Err("La réservation a expiré ou n’appartient pas à cet agent.".into());
        }
        insert_event(
            &tx,
            project_id,
            "design_claim",
            claim_id,
            agent_id,
            "design.correction.lease_renewed",
            json!({"lease_expires_at_ms":expires}),
            time,
        )?;
        tx.commit().map_err(|error| error.to_string())?;
        self.claim_by_id(project_id, claim_id)
    }

    pub fn release_claim(
        &mut self,
        project_id: &str,
        claim_id: &str,
        agent_id: &str,
    ) -> Result<DesignCorrectionClaim, String> {
        self.studio.active_project(project_id)?;
        let time = now_ms();
        let tx = self
            .studio
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| error.to_string())?;
        let (comment_id, comment_revision): (String, i64) = tx
            .query_row("SELECT comment_id,comment_revision FROM studio_design_claims WHERE project_id=?1 AND claim_id=?2 AND agent_id=?3 AND status IN ('claimed','working')", params![project_id,claim_id,agent_id], |row| Ok((row.get(0)?,row.get(1)?)))
            .optional()
            .map_err(|error| error.to_string())?
            .ok_or("La réservation active n’appartient pas à cet agent.")?;
        tx.execute(
            "UPDATE studio_design_claims SET status='released',updated_at_ms=?1 WHERE claim_id=?2",
            params![time, claim_id],
        )
        .map_err(|error| error.to_string())?;
        tx.execute("UPDATE studio_design_comments SET status='pending',updated_at_ms=?1 WHERE comment_id=?2 AND revision=?3 AND status='in_progress'", params![time,comment_id,comment_revision]).map_err(|error|error.to_string())?;
        insert_event(
            &tx,
            project_id,
            "design_claim",
            claim_id,
            agent_id,
            "design.correction.released",
            json!({"comment_id":comment_id,"comment_revision":comment_revision}),
            time,
        )?;
        tx.commit().map_err(|error| error.to_string())?;
        self.claim_by_id(project_id, claim_id)
    }

    fn claim_by_id(
        &self,
        project_id: &str,
        claim_id: &str,
    ) -> Result<DesignCorrectionClaim, String> {
        let (agent_id, status, lease_expires_at_ms, comment_id): (String, String, i64, String) = self
            .studio
            .database
            .connection
            .query_row("SELECT agent_id,status,lease_expires_at_ms,comment_id FROM studio_design_claims WHERE project_id=?1 AND claim_id=?2", params![project_id,claim_id], |row| Ok((row.get(0)?,row.get(1)?,row.get(2)?,row.get(3)?)))
            .optional()
            .map_err(|error| error.to_string())?
            .ok_or("La réservation de correction est introuvable.")?;
        let comment = self.comment_by_id(project_id, &comment_id)?;
        let target = self.image_revision(project_id, &comment.revision_id)?;
        Ok(DesignCorrectionClaim {
            claim_id: claim_id.to_owned(),
            project_id: project_id.to_owned(),
            agent_id,
            status,
            lease_expires_at_ms,
            comment,
            target,
        })
    }

    pub fn resolve_comment(
        &mut self,
        project_id: &str,
        comment_id: &str,
    ) -> Result<DesignComment, String> {
        self.studio.active_project(project_id)?;
        let time = now_ms();
        let tx = self
            .studio
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| error.to_string())?;
        let (kind, revision, status): (String, i64, String) = tx
            .query_row("SELECT kind,revision,status FROM studio_design_comments WHERE project_id=?1 AND comment_id=?2", params![project_id,comment_id], |row| Ok((row.get(0)?,row.get(1)?,row.get(2)?)))
            .optional()
            .map_err(|error| error.to_string())?
            .ok_or("La remarque n’existe pas dans ce projet.")?;
        if kind != "note" || status != "open" {
            return Err(
                "Seule une remarque simple ouverte peut être résolue sans correction.".into(),
            );
        }
        tx.execute("UPDATE studio_design_comments SET status='resolved',updated_at_ms=?1 WHERE project_id=?2 AND comment_id=?3 AND revision=?4 AND status='open'", params![time,project_id,comment_id,revision]).map_err(|error|error.to_string())?;
        insert_event(
            &tx,
            project_id,
            "design_comment",
            comment_id,
            "user",
            "design.comment.resolved",
            json!({"comment_revision":revision}),
            time,
        )?;
        tx.commit().map_err(|error| error.to_string())?;
        self.comment_by_id(project_id, comment_id)
    }

    pub fn accept_correction(
        &mut self,
        project_id: &str,
        comment_id: &str,
    ) -> Result<DesignComment, String> {
        self.studio.active_project(project_id)?;
        let time = now_ms();
        let tx = self
            .studio
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| error.to_string())?;
        let (comment_revision, corrected_revision, frame_id): (i64, Option<String>, String) = tx
            .query_row("SELECT c.revision,c.corrected_revision_id,r.frame_id FROM studio_design_comments c JOIN studio_design_revisions r ON r.revision_id=c.revision_id WHERE c.project_id=?1 AND c.comment_id=?2 AND c.kind IN ('correct','redo') AND c.status='to_verify'", params![project_id,comment_id], |row| Ok((row.get(0)?,row.get(1)?,row.get(2)?)))
            .optional()
            .map_err(|error| error.to_string())?
            .ok_or("La remarque ne contient aucune correction prête à vérifier.")?;
        let corrected_revision =
            corrected_revision.ok_or("La correction ne pointe vers aucune nouvelle révision.")?;
        let current_revision: String = tx
            .query_row("SELECT revision_id FROM studio_design_revisions WHERE project_id=?1 AND frame_id=?2 ORDER BY revision_number DESC LIMIT 1", params![project_id,frame_id], |row| row.get(0))
            .map_err(|error| error.to_string())?;
        if corrected_revision != current_revision {
            return Err("Une révision plus récente est arrivée; compare-la avant de décider sur cette correction.".into());
        }
        tx.execute("UPDATE studio_design_revisions SET decision_status='accepted' WHERE project_id=?1 AND revision_id=?2", params![project_id,corrected_revision]).map_err(|error|error.to_string())?;
        let changed = tx.execute("UPDATE studio_design_comments SET status='resolved',updated_at_ms=?1 WHERE project_id=?2 AND comment_id=?3 AND revision=?4 AND status='to_verify'", params![time,project_id,comment_id,comment_revision]).map_err(|error|error.to_string())?;
        if changed != 1 {
            return Err("La remarque a changé pendant la vérification.".into());
        }
        let next_revision = bump_board_revision(&tx, project_id, time)?;
        insert_event(
            &tx,
            project_id,
            "design_comment",
            comment_id,
            "user",
            "design.correction.accepted",
            json!({"comment_revision":comment_revision,"revision_id":corrected_revision,"board_revision":next_revision}),
            time,
        )?;
        tx.commit().map_err(|error| error.to_string())?;
        self.comment_by_id(project_id, comment_id)
    }

    pub fn request_rework(
        &mut self,
        project_id: &str,
        comment_id: &str,
        body: &str,
    ) -> Result<DesignComment, String> {
        self.studio.active_project(project_id)?;
        validate_body(body, false)?;
        let time = now_ms();
        let tx = self
            .studio
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| error.to_string())?;
        let (old_revision, anchor_json, kind): (i64, String, String) = tx
            .query_row("SELECT revision,anchor_json,kind FROM studio_design_comments WHERE project_id=?1 AND comment_id=?2 AND status='to_verify'", params![project_id,comment_id], |row| Ok((row.get(0)?,row.get(1)?,row.get(2)?)))
            .optional()
            .map_err(|error| error.to_string())?
            .ok_or("La remarque n’est pas dans l’état À vérifier.")?;
        let next_comment_revision = old_revision.saturating_add(1);
        tx.execute("INSERT INTO studio_design_comment_revisions(comment_id,revision,body,anchor_json,actor,created_at_ms) SELECT comment_id,?1,?2,anchor_json,'user',?3 FROM studio_design_comments WHERE comment_id=?4", params![next_comment_revision,body,time,comment_id]).map_err(|error|error.to_string())?;
        tx.execute("UPDATE studio_design_comments SET body=?1,revision=?2,status='pending',corrected_revision_id=NULL,updated_at_ms=?3 WHERE project_id=?4 AND comment_id=?5 AND revision=?6 AND status='to_verify'", params![body,next_comment_revision,time,project_id,comment_id,old_revision]).map_err(|error|error.to_string())?;
        let next_board_revision = bump_board_revision(&tx, project_id, time)?;
        insert_event(
            &tx,
            project_id,
            "design_comment",
            comment_id,
            "user",
            "design.correction.reopened",
            json!({"comment_revision":next_comment_revision,"kind":kind,"anchor":serde_json::from_str::<Value>(&anchor_json).unwrap_or(Value::Null),"board_revision":next_board_revision}),
            time,
        )?;
        tx.commit().map_err(|error| error.to_string())?;
        self.comment_by_id(project_id, comment_id)
    }

    pub fn reopen_comment(
        &mut self,
        project_id: &str,
        comment_id: &str,
    ) -> Result<DesignComment, String> {
        self.studio.active_project(project_id)?;
        let time = now_ms();
        let tx = self
            .studio
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| error.to_string())?;
        let (kind, revision, status): (String, i64, String) = tx
            .query_row(
                "SELECT kind,revision,status FROM studio_design_comments WHERE project_id=?1 AND comment_id=?2",
                params![project_id, comment_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(|error| error.to_string())?
            .ok_or("La remarque n’existe pas dans ce projet.")?;
        if status != "resolved" {
            return Err("Seule une remarque résolue peut être rouverte.".into());
        }
        let next_status = if kind == "note" { "open" } else { "pending" };
        let changed = tx
            .execute(
                "UPDATE studio_design_comments SET status=?1,corrected_revision_id=CASE WHEN kind='note' THEN corrected_revision_id ELSE NULL END,updated_at_ms=?2 WHERE project_id=?3 AND comment_id=?4 AND revision=?5 AND status='resolved'",
                params![next_status, time, project_id, comment_id, revision],
            )
            .map_err(|error| error.to_string())?;
        if changed != 1 {
            return Err("La remarque a changé pendant la réouverture.".into());
        }
        let board_revision = if kind != "note" {
            Some(bump_board_revision(&tx, project_id, time)?)
        } else {
            None
        };
        insert_event(
            &tx,
            project_id,
            "design_comment",
            comment_id,
            "user",
            "design.comment.reopened",
            json!({
                "comment_revision": revision,
                "kind": kind,
                "next_status": next_status,
                "board_revision": board_revision,
            }),
            time,
        )?;
        tx.commit().map_err(|error| error.to_string())?;
        self.comment_by_id(project_id, comment_id)
    }

    pub fn dismiss_comment(
        &mut self,
        project_id: &str,
        comment_id: &str,
    ) -> Result<DesignComment, String> {
        self.studio.active_project(project_id)?;
        let time = now_ms();
        let tx = self
            .studio
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| error.to_string())?;
        let (kind, revision, status): (String, i64, String) = tx
            .query_row(
                "SELECT kind,revision,status FROM studio_design_comments WHERE project_id=?1 AND comment_id=?2",
                params![project_id, comment_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(|error| error.to_string())?
            .ok_or("La remarque n’existe pas dans ce projet.")?;
        if status == "dismissed" {
            return Err("Cette remarque est déjà retirée.".into());
        }
        if status == "resolved" {
            return Err("Une remarque déjà résolue ne peut pas être retirée.".into());
        }
        let changed = tx
            .execute(
                "UPDATE studio_design_comments SET status='dismissed',updated_at_ms=?1 WHERE project_id=?2 AND comment_id=?3 AND revision=?4",
                params![time, project_id, comment_id, revision],
            )
            .map_err(|error| error.to_string())?;
        if changed != 1 {
            return Err("La remarque a changé pendant le retrait.".into());
        }
        tx.execute(
            "UPDATE studio_design_claims SET status='released',updated_at_ms=?1 WHERE project_id=?2 AND comment_id=?3 AND status IN ('claimed','working')",
            params![time, project_id, comment_id],
        )
        .map_err(|error| error.to_string())?;
        let board_revision = if kind != "note" {
            Some(bump_board_revision(&tx, project_id, time)?)
        } else {
            None
        };
        insert_event(
            &tx,
            project_id,
            "design_comment",
            comment_id,
            "user",
            "design.comment.dismissed",
            json!({
                "comment_revision": revision,
                "kind": kind,
                "previous_status": status,
                "board_revision": board_revision,
            }),
            time,
        )?;
        tx.commit().map_err(|error| error.to_string())?;
        self.comment_by_id(project_id, comment_id)
    }

    pub fn approve_board(&mut self, project_id: &str) -> Result<DesignApprovalReceipt, String> {
        let (project, _root, folder) = self.project_context(project_id)?;
        let time = now_ms();
        let tx = self
            .studio
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| format!("Impossible de valider la planche : {error}"))?;
        ensure_project_still_active(&tx, project_id, &project.folder_id)?;
        let board_revision = board_revision_tx(&tx, project_id)?;
        let scene_count: i64 = tx
            .query_row(
                "SELECT count(*) FROM studio_design_scenes WHERE project_id=?1",
                [project_id],
                |row| row.get(0),
            )
            .map_err(|error| error.to_string())?;
        if scene_count == 0 {
            return Err("La planche ne contient aucune scène.".into());
        }
        #[allow(clippy::type_complexity)]
        let incomplete_scene: Option<(
            String,
            String,
            i64,
            i64,
            i64,
            i64,
            Option<u32>,
            Option<u32>,
        )> = tx
            .query_row(
                "SELECT s.title,s.state,COUNT(DISTINCT f.frame_id),COUNT(DISTINCT f.sequence),COUNT(DISTINCT lower(r.sha256)),COUNT(DISTINCT r.frame_id),MIN(f.sequence),MAX(f.sequence) FROM studio_design_scenes s LEFT JOIN studio_design_frames f ON f.project_id=s.project_id AND f.scene_id=s.scene_id LEFT JOIN studio_design_revisions r ON r.project_id=f.project_id AND r.frame_id=f.frame_id AND r.revision_number=(SELECT max(r2.revision_number) FROM studio_design_revisions r2 WHERE r2.project_id=f.project_id AND r2.frame_id=f.frame_id) WHERE s.project_id=?1 GROUP BY s.scene_id,s.title,s.state,s.sequence HAVING s.state='preparing' OR COUNT(DISTINCT f.frame_id)<>?2 OR COUNT(DISTINCT f.sequence)<>?2 OR COUNT(DISTINCT lower(r.sha256))<>?2 OR COUNT(DISTINCT r.frame_id)<>?2 OR MIN(f.sequence)<>1 OR MAX(f.sequence)<>?2 ORDER BY s.sequence LIMIT 1",
                params![project_id, REQUIRED_DESIGN_FRAMES_PER_SCENE as i64],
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
                    ))
                },
            )
            .optional()
            .map_err(|error| format!("Impossible de vérifier les douze frames de chaque scène : {error}"))?;
        if let Some((
            title,
            state,
            frame_count,
            sequence_count,
            distinct_images,
            current_images,
            min_order,
            max_order,
        )) = incomplete_scene
        {
            let required = REQUIRED_DESIGN_FRAMES_PER_SCENE as i64;
            let reason = if frame_count < required {
                format!(
                    "La scène « {title} » doit présenter exactement {required} frames distinctes ({frame_count}/{required}); il en manque {}.",
                    required - frame_count
                )
            } else if frame_count > required {
                format!(
                    "La scène « {title} » contient {frame_count} frames; exactement {required}, ordonnées de 1 à {required}, sont attendues."
                )
            } else if current_images < required {
                format!(
                    "La scène « {title} » doit avoir une image courante pour chacune de ses {required} frames."
                )
            } else if distinct_images < required {
                format!(
                    "La scène « {title} » doit présenter {required} images distinctes; au moins deux frames ont le même fichier image."
                )
            } else if sequence_count != required
                || min_order != Some(1)
                || max_order != Some(required as u32)
            {
                format!(
                    "Les frames de la scène « {title} » doivent utiliser une fois chacun les rangs 1 à {required}."
                )
            } else if state == "preparing" {
                format!("La scène « {title} » est encore en préparation.")
            } else {
                format!(
                    "La scène « {title} » doit présenter exactement {required} frames distinctes."
                )
            };
            return Err(reason);
        }
        let open_comments: i64 = tx
            .query_row("SELECT count(*) FROM studio_design_comments WHERE project_id=?1 AND kind IN ('correct','redo') AND status IN ('pending','in_progress','to_verify','blocked')", [project_id], |row| row.get(0))
            .map_err(|error| error.to_string())?;
        if open_comments > 0 {
            return Err(format!(
                "La planche garde {open_comments} correction(s) à traiter ou à vérifier."
            ));
        }
        let current_paths: Vec<(String, String, String)> = {
            let mut statement = tx
                .prepare("SELECT r.revision_id,r.storage_path,r.sha256 FROM studio_design_frames f JOIN studio_design_revisions r ON r.frame_id=f.frame_id WHERE f.project_id=?1 AND r.revision_number=(SELECT max(r2.revision_number) FROM studio_design_revisions r2 WHERE r2.frame_id=f.frame_id)")
                .map_err(|error| error.to_string())?;
            statement
                .query_map([project_id], |row| {
                    Ok((row.get(0)?, row.get(1)?, row.get(2)?))
                })
                .map_err(|error| error.to_string())?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(|error| error.to_string())?
        };
        for (revision_id, relative, expected_sha) in &current_paths {
            let path = resolve_stored_image(&folder, relative)?;
            let bytes = fs::read(&path).map_err(|error| {
                format!("L’image courante {revision_id} est inaccessible : {error}")
            })?;
            if bytes.len() > MAX_DESIGN_IMAGE_BYTES
                || !sha256(&bytes).eq_ignore_ascii_case(expected_sha)
            {
                return Err(format!(
                    "L’image courante {revision_id} a été modifiée; la planche ne peut pas être autorisée."
                ));
            }
        }
        tx.execute("UPDATE studio_design_revisions SET decision_status='accepted' WHERE project_id=?1 AND revision_id IN (SELECT r.revision_id FROM studio_design_frames f JOIN studio_design_revisions r ON r.frame_id=f.frame_id WHERE f.project_id=?1 AND r.revision_number=(SELECT max(r2.revision_number) FROM studio_design_revisions r2 WHERE r2.frame_id=f.frame_id))", [project_id]).map_err(|error|format!("Impossible d’accepter les images courantes : {error}"))?;
        tx.execute("UPDATE studio_design_boards SET approved_revision=?1,approved_at_ms=?2,updated_at_ms=?2 WHERE project_id=?3 AND revision=?1", params![board_revision,time,project_id]).map_err(|error|format!("Impossible d’enregistrer la révision autorisée : {error}"))?;
        insert_event(
            &tx,
            project_id,
            "design_board",
            project_id,
            "user",
            "design.board.approved",
            json!({"board_revision":board_revision,"approved_at_ms":time,"current_frames":current_paths.len()}),
            time,
        )?;
        tx.commit()
            .map_err(|error| format!("Impossible de valider la planche de conception : {error}"))?;
        Ok(DesignApprovalReceipt {
            project_id: project_id.to_owned(),
            board_revision,
            approved_at_ms: time,
            current: true,
        })
    }

    pub fn require_current_approval(
        &self,
        project_id: &str,
    ) -> Result<DesignApprovalReceipt, String> {
        let board = self.board(project_id)?;
        if !board.approval_current {
            return Err(board.block_reason.unwrap_or_else(|| {
                "La planche doit être validée à sa révision courante avant l’animation.".into()
            }));
        }
        let (_project, _root, folder) = self.project_context(project_id)?;
        for frame in board.scenes.iter().flat_map(|scene| &scene.frames) {
            let path = resolve_stored_image(&folder, &frame.current.relative_path)?;
            let bytes = fs::read(&path)
                .map_err(|error| format!("Une image approuvée est inaccessible : {error}"))?;
            if bytes.len() > MAX_DESIGN_IMAGE_BYTES
                || !sha256(&bytes).eq_ignore_ascii_case(&frame.current.sha256)
            {
                return Err("Une image approuvée a changé depuis la validation; réouvre et valide la planche.".into());
            }
        }
        Ok(DesignApprovalReceipt {
            project_id: project_id.to_owned(),
            board_revision: board.revision,
            approved_at_ms: board.approved_at_ms.unwrap_or_default(),
            current: true,
        })
    }

    pub fn events(
        &self,
        project_id: &str,
        after_event_id: i64,
        wait_ms: u32,
    ) -> Result<DesignEventsPage, String> {
        self.studio.active_project(project_id)?;
        if after_event_id < 0 || wait_ms > 30_000 {
            return Err(
                "Le curseur doit être positif et l’attente ne peut dépasser 30000 ms.".into(),
            );
        }
        let started = std::time::Instant::now();
        loop {
            let page = self.events_now(project_id, after_event_id)?;
            if !page.events.is_empty() || started.elapsed() >= Duration::from_millis(wait_ms.into())
            {
                return Ok(page);
            }
            thread::sleep(
                Duration::from_millis(100)
                    .min(Duration::from_millis(wait_ms.into()).saturating_sub(started.elapsed())),
            );
        }
    }

    #[cfg(test)]
    pub fn latest_event_id(&self, project_id: &str) -> Result<i64, String> {
        self.studio.active_project(project_id)?;
        self.studio
            .database
            .connection
            .query_row(
                "SELECT coalesce(max(event_id),0) FROM studio_events WHERE project_id=?1 AND event_type LIKE 'design.%'",
                [project_id],
                |row| row.get(0),
            )
            .map_err(|error| format!("Impossible de reprendre le curseur de planche : {error}"))
    }

    fn events_now(
        &self,
        project_id: &str,
        after_event_id: i64,
    ) -> Result<DesignEventsPage, String> {
        let mut statement = self
            .studio
            .database
            .connection
            .prepare("SELECT event_id,project_id,entity_type,entity_id,actor,event_type,payload_json,created_at_ms FROM studio_events WHERE project_id=?1 AND event_id>?2 AND event_type LIKE 'design.%' ORDER BY event_id LIMIT ?3")
            .map_err(|error| format!("Impossible de préparer l’écoute de conception : {error}"))?;
        let rows = statement
            .query_map(
                params![project_id, after_event_id, MAX_EVENTS_PAGE],
                |row| {
                    let payload: String = row.get(6)?;
                    Ok(DesignEvent {
                        event_id: row.get(0)?,
                        project_id: row.get(1)?,
                        entity_type: row.get(2)?,
                        entity_id: row.get(3)?,
                        actor: row.get(4)?,
                        event_type: row.get(5)?,
                        payload: serde_json::from_str(&payload).unwrap_or(Value::Null),
                        created_at_ms: row.get(7)?,
                    })
                },
            )
            .map_err(|error| {
                format!("Impossible de lire les événements de conception : {error}")
            })?;
        let events = rows
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|error| format!("Un événement de conception est illisible : {error}"))?;
        let next_event_id = events.last().map_or(after_event_id, |event| event.event_id);
        let has_more: bool = self
            .studio
            .database
            .connection
            .query_row("SELECT EXISTS(SELECT 1 FROM studio_events WHERE project_id=?1 AND event_id>?2 AND event_type LIKE 'design.%')", params![project_id,next_event_id], |row| row.get::<_,i64>(0))
            .map_err(|error| format!("Impossible de vérifier la reprise de l’écoute : {error}"))? != 0;
        Ok(DesignEventsPage {
            project_id: project_id.to_owned(),
            after_event_id,
            next_event_id,
            has_more,
            events,
        })
    }

    fn revision_by_request(
        &self,
        project_id: &str,
        request_id: &str,
        folder: &Path,
    ) -> Result<Option<DesignRevision>, String> {
        let mut statement = self
            .studio
            .database
            .connection
            .prepare("SELECT revision_id,frame_id,revision_number,previous_revision_id,storage_path,sha256,mime_type,width,height,intent,visual_rationale,motion_plan,decision_status,origin,agent_id,claim_id,response_explanation,created_at_ms FROM studio_design_revisions WHERE project_id=?1 AND request_id=?2")
            .map_err(|error| error.to_string())?;
        statement
            .query_row(params![project_id, request_id], |row| {
                design_revision_row(row, folder)
            })
            .optional()
            .map_err(|error| {
                format!("Impossible de retrouver la présentation précédente : {error}")
            })
    }

    fn scene_for_frame(&self, project_id: &str, frame_id: &str) -> Result<String, String> {
        self.studio
            .database
            .connection
            .query_row(
                "SELECT scene_id FROM studio_design_frames WHERE project_id=?1 AND frame_id=?2",
                params![project_id, frame_id],
                |row| row.get(0),
            )
            .map_err(|error| format!("Impossible de retrouver la scène de la frame : {error}"))
    }
}

fn design_revision_row(row: &Row<'_>, folder: &Path) -> rusqlite::Result<DesignRevision> {
    let relative_path: String = row.get(4)?;
    let image_path = folder.join(&relative_path);
    let available = fs::symlink_metadata(&image_path)
        .map(|metadata| metadata.is_file() && !metadata.file_type().is_symlink())
        .unwrap_or(false);
    Ok(DesignRevision {
        revision_id: row.get(0)?,
        frame_id: row.get(1)?,
        revision_number: row.get(2)?,
        previous_revision_id: row.get(3)?,
        relative_path,
        source_path: image_path.to_string_lossy().into_owned(),
        sha256: row.get(5)?,
        mime_type: row.get(6)?,
        width: row.get(7)?,
        height: row.get(8)?,
        intent: row.get(9)?,
        visual_rationale: row.get(10)?,
        motion_plan: row.get(11)?,
        decision_status: row.get(12)?,
        origin: row.get(13)?,
        agent_id: row.get(14)?,
        claim_id: row.get(15)?,
        response_explanation: row.get(16)?,
        created_at_ms: row.get(17)?,
        image_available: available,
    })
}

fn design_comment_row(row: &Row<'_>) -> rusqlite::Result<DesignComment> {
    let kind: String = row.get(4)?;
    let anchor: String = row.get(5)?;
    Ok(DesignComment {
        comment_id: row.get(0)?,
        project_id: row.get(1)?,
        frame_id: row.get(2)?,
        revision_id: row.get(3)?,
        kind: parse_kind(&kind).map_err(|_| rusqlite::Error::InvalidQuery)?,
        anchor: serde_json::from_str(&anchor).map_err(|_| rusqlite::Error::InvalidQuery)?,
        body: row.get(6)?,
        status: row.get(7)?,
        revision: row.get::<_, i64>(8)?.max(0) as u64,
        corrected_revision_id: row.get(9)?,
        created_at_ms: row.get(10)?,
        updated_at_ms: row.get(11)?,
    })
}

fn parse_kind(value: &str) -> Result<DesignCommentKind, String> {
    match value {
        "correct" => Ok(DesignCommentKind::Correct),
        "redo" => Ok(DesignCommentKind::Redo),
        "note" => Ok(DesignCommentKind::Note),
        _ => Err("Le type de remarque de conception est inconnu.".into()),
    }
}

fn validate_present_request(request: &DesignPresentRequest) -> Result<(), String> {
    if request.schema_version != SCHEMA_VERSION {
        return Err("La présentation exige schema_version 1.".into());
    }
    validate_request_id(&request.request_id)?;
    validate_short_text(&request.scene_title, 240, "Le titre de scène")?;
    validate_short_text(&request.intent, 2_000, "L’intention")?;
    validate_short_text(
        &request.visual_rationale,
        4_000,
        "La justification visuelle",
    )?;
    validate_short_text(&request.motion_plan, 4_000, "Le mouvement et le raccord")?;
    if request.scene_order == 0
        || request.scene_order > 200
        || request.frame_order == 0
        || request.frame_order > 500
    {
        return Err("L’ordre de scène ou de frame est hors limites.".into());
    }
    if request.frame_id.is_none() && request.frame_order > REQUIRED_DESIGN_FRAMES_PER_SCENE as u32 {
        return Err(format!(
            "Une nouvelle scène accepte douze frames distinctes, numérotées de 1 à {REQUIRED_DESIGN_FRAMES_PER_SCENE}."
        ));
    }
    if !matches!(request.origin.as_str(), "agent" | "user") {
        return Err("origin doit être agent ou user.".into());
    }
    if request.origin == "agent" {
        validate_agent_id(request.agent_id.as_deref().unwrap_or_default())?;
    } else if request.claim_id.is_some() || request.agent_id.is_some() {
        return Err(
            "Une présentation utilisateur ne peut revendiquer une réservation agent.".into(),
        );
    }
    if !is_sha256(&request.sha256) {
        return Err("sha256 doit être une empreinte SHA-256 hexadécimale de 64 caractères.".into());
    }
    if let Some(value) = &request.scene_id {
        validate_uuidish(value, "scene_id")?;
    }
    if let Some(value) = &request.frame_id {
        validate_uuidish(value, "frame_id")?;
    }
    if request
        .expected_board_revision
        .is_some_and(|value| value < 0)
    {
        return Err("expected_board_revision ne peut être négative.".into());
    }
    let correction_parts = [
        request.claim_id.is_some(),
        request.source_revision_id.is_some(),
        request.comment_id.is_some(),
        request.comment_revision.is_some(),
    ];
    let has_any_correction = correction_parts.iter().any(|value| *value);
    if has_any_correction && !correction_parts.iter().all(|value| *value) {
        return Err("Une remise corrective doit inclure claim_id, source_revision_id, comment_id et comment_revision.".into());
    }
    if has_any_correction && (request.origin != "agent" || request.frame_id.is_none()) {
        return Err(
            "Une correction agent doit cibler une frame existante et porter origin=agent.".into(),
        );
    }
    if request.treated_comment_ids.len() > 1 {
        return Err("Une réservation traite une remarque à la fois.".into());
    }
    if request
        .treated_comment_ids
        .iter()
        .any(|value| value.trim().is_empty())
    {
        return Err("treated_comment_ids contient un identifiant vide.".into());
    }
    Ok(())
}

fn validate_request_id(value: &str) -> Result<(), String> {
    if value.trim().is_empty() || value.len() > 120 || value.chars().any(char::is_control) {
        Err("request_id doit contenir de 1 à 120 caractères sans contrôle.".into())
    } else {
        Ok(())
    }
}

fn validate_agent_id(value: &str) -> Result<(), String> {
    if value.trim().is_empty() || value.len() > 120 || value.chars().any(char::is_control) {
        Err("agent_id doit contenir de 1 à 120 caractères sans contrôle.".into())
    } else {
        Ok(())
    }
}

fn validate_uuidish(value: &str, label: &str) -> Result<(), String> {
    if Uuid::parse_str(value).is_ok() {
        Ok(())
    } else {
        Err(format!("{label} doit être un UUID connu."))
    }
}

fn validate_short_text(value: &str, max_bytes: usize, label: &str) -> Result<(), String> {
    if value.trim().is_empty() || value.len() > max_bytes || value.chars().any(|char| char == '\0')
    {
        Err(format!(
            "{label} doit contenir du texte et rester sous {max_bytes} octets."
        ))
    } else {
        Ok(())
    }
}

fn validate_body(value: &str, allow_empty: bool) -> Result<(), String> {
    if value.len() > 8_000
        || value.chars().any(|char| char == '\0')
        || (!allow_empty && value.trim().is_empty())
    {
        Err("Le texte de remarque doit contenir au plus 8000 octets et ne peut être vide après publication.".into())
    } else {
        Ok(())
    }
}

fn is_sha256(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or(0)
}

fn info_field(info: &str, label: &str) -> String {
    let prefix = format!("- {label} : `");
    info.lines()
        .find_map(|line| line.strip_prefix(&prefix))
        .and_then(|value| value.strip_suffix('`'))
        .unwrap_or_default()
        .to_owned()
}

fn ensure_board_row(
    tx: &rusqlite::Transaction<'_>,
    project_id: &str,
    time: i64,
) -> Result<(), String> {
    tx.execute(
        "INSERT OR IGNORE INTO studio_design_boards(project_id,revision,approved_revision,approved_at_ms,updated_at_ms) VALUES(?1,0,NULL,NULL,?2)",
        params![project_id, time],
    )
    .map_err(|error| format!("Impossible d’initialiser la planche du projet : {error}"))?;
    Ok(())
}

fn board_revision_tx(tx: &rusqlite::Transaction<'_>, project_id: &str) -> Result<i64, String> {
    tx.query_row(
        "SELECT revision FROM studio_design_boards WHERE project_id=?1",
        [project_id],
        |row| row.get(0),
    )
    .map_err(|error| {
        format!("Impossible de lire la révision transactionnelle de la planche : {error}")
    })
}

fn bump_board_revision(
    tx: &rusqlite::Transaction<'_>,
    project_id: &str,
    time: i64,
) -> Result<i64, String> {
    ensure_board_row(tx, project_id, time)?;
    tx.execute(
        "UPDATE studio_design_boards SET revision=revision+1,approved_revision=NULL,approved_at_ms=NULL,updated_at_ms=?1 WHERE project_id=?2",
        params![time, project_id],
    )
    .map_err(|error| format!("Impossible d’invalider la validation de planche : {error}"))?;
    board_revision_tx(tx, project_id)
}

fn ensure_project_still_active(
    tx: &rusqlite::Transaction<'_>,
    project_id: &str,
    folder_id: &str,
) -> Result<(), String> {
    let exists: bool = tx
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM project_registry WHERE project_id=?1 AND folder_id=?2 AND archived=0)",
            params![project_id, folder_id],
            |row| row.get::<_, i64>(0),
        )
        .map_err(|error| error.to_string())?
        != 0;
    if exists {
        Ok(())
    } else {
        Err("Le projet a été archivé ou sa liaison canonique a changé pendant la demande.".into())
    }
}

fn ensure_revision_project(
    connection: &rusqlite::Connection,
    project_id: &str,
    revision_id: &str,
) -> Result<(), String> {
    let belongs: bool = connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM studio_design_revisions WHERE project_id=?1 AND revision_id=?2)",
            params![project_id, revision_id],
            |row| row.get::<_, i64>(0),
        )
        .map_err(|error| error.to_string())?
        != 0;
    if belongs {
        Ok(())
    } else {
        Err("La révision d’image n’appartient pas au projet explicitement demandé.".into())
    }
}

fn inspect_design_image(
    bytes: &[u8],
    extension: Option<&str>,
) -> Result<(u32, u32, String), String> {
    if bytes.is_empty() || bytes.len() > MAX_DESIGN_IMAGE_BYTES {
        return Err("L’image de conception est vide ou dépasse 48 Mio.".into());
    }
    let extension = extension.unwrap_or_default().to_ascii_lowercase();
    let expected = match extension.as_str() {
        "png" => (ImageFormat::Png, "image/png"),
        "jpg" | "jpeg" => (ImageFormat::Jpeg, "image/jpeg"),
        "webp" => (ImageFormat::WebP, "image/webp"),
        _ => return Err("Les frames doivent être des fichiers PNG, JPEG ou WebP.".into()),
    };
    let detected = image::guess_format(bytes)
        .map_err(|error| format!("Le format de l’image ne peut pas être détecté : {error}"))?;
    if detected != expected.0 {
        return Err(
            "L’extension du fichier et le format réel de l’image ne correspondent pas.".into(),
        );
    }
    let decoded = image::load_from_memory_with_format(bytes, detected)
        .map_err(|error| format!("L’image de conception ne peut pas être décodée : {error}"))?;
    let width = decoded.width();
    let height = decoded.height();
    if width == 0
        || height == 0
        || width > 16_000
        || height > 16_000
        || u64::from(width) * u64::from(height) > MAX_DESIGN_PIXELS
    {
        return Err(
            "La résolution de l’image dépasse les limites de sécurité (16000 px / 80 mégapixels)."
                .into(),
        );
    }
    Ok((width, height, expected.1.to_owned()))
}

fn stage_design_image(
    source: &Path,
    expected_sha: &str,
) -> Result<(Vec<u8>, u32, u32, String, String), String> {
    if !source.is_absolute() {
        return Err("source_path doit être un chemin local absolu.".into());
    }
    let source_meta = fs::symlink_metadata(source)
        .map_err(|error| format!("L’image source est inaccessible : {error}"))?;
    if !source_meta.is_file()
        || source_meta.file_type().is_symlink()
        || source_meta.len() > MAX_DESIGN_IMAGE_BYTES as u64
    {
        return Err("L’image source doit être un fichier régulier de 48 Mio au plus.".into());
    }
    let source_real = source
        .canonicalize()
        .map_err(|error| format!("Impossible de résoudre l’image source : {error}"))?;
    let bytes = fs::read(&source_real)
        .map_err(|error| format!("Impossible de lire l’image source : {error}"))?;
    if bytes.len() > MAX_DESIGN_IMAGE_BYTES || !sha256(&bytes).eq_ignore_ascii_case(expected_sha) {
        return Err("L’empreinte SHA-256 de l’image source ne correspond pas à la demande.".into());
    }
    let extension = source_real
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let (width, height, mime) = inspect_design_image(&bytes, Some(&extension))?;
    Ok((bytes, width, height, mime, extension))
}

struct StagingFile {
    path: PathBuf,
    published: Option<PathBuf>,
    keep: bool,
}

impl StagingFile {
    fn create(path: PathBuf, bytes: &[u8]) -> Result<Self, String> {
        let parent = path
            .parent()
            .ok_or("Le chemin temporaire de l’image n’a pas de dossier parent.")?;
        create_safe_directory_tree(parent)?;
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|error| {
                format!("Impossible de préparer le fichier temporaire de la frame : {error}")
            })?;
        file.write_all(bytes)
            .and_then(|()| file.sync_all())
            .map_err(|error| {
                format!("Impossible d’écrire le fichier temporaire de la frame : {error}")
            })?;
        Ok(Self {
            path,
            published: None,
            keep: false,
        })
    }

    fn keep_published(&mut self) {
        self.keep = true;
    }
}

impl Drop for StagingFile {
    fn drop(&mut self) {
        if !self.keep {
            if let Some(path) = self.published.take() {
                let _ = fs::remove_file(path);
            }
            let _ = fs::remove_file(&self.path);
        }
    }
}

fn create_safe_directory_tree(path: &Path) -> Result<(), String> {
    let mut current = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Prefix(prefix) => current.push(prefix.as_os_str()),
            Component::RootDir => current.push(component.as_os_str()),
            Component::Normal(part) => {
                current.push(part);
                match fs::symlink_metadata(&current) {
                    Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => {}
                    Ok(_) => {
                        return Err(format!(
                            "Le chemin d’image traverse un élément qui n’est pas un dossier local : {}",
                            current.display()
                        ));
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                        fs::create_dir(&current).map_err(|create_error| {
                            format!("Impossible de créer {} : {create_error}", current.display())
                        })?;
                    }
                    Err(error) => {
                        return Err(format!(
                            "Impossible de vérifier {} : {error}",
                            current.display()
                        ));
                    }
                }
            }
            Component::CurDir => {}
            Component::ParentDir => {
                return Err("Les dossiers de styleframes ne peuvent pas contenir ..".into());
            }
        }
    }
    Ok(())
}

fn resolve_stored_image(folder: &Path, relative: &str) -> Result<PathBuf, String> {
    let relative_path = Path::new(relative);
    if relative_path.is_absolute()
        || relative_path
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
        || !relative.starts_with("production/design-frames/")
    {
        return Err("La référence de frame n’est pas un chemin relatif canonique.".into());
    }
    let path = folder.join(relative_path);
    let metadata = fs::symlink_metadata(&path)
        .map_err(|error| format!("Le fichier de frame est inaccessible : {error}"))?;
    if !metadata.is_file()
        || metadata.file_type().is_symlink()
        || metadata.len() > MAX_DESIGN_IMAGE_BYTES as u64
    {
        return Err(
            "Le fichier de frame n’est pas une image locale régulière dans les limites autorisées."
                .into(),
        );
    }
    let canonical_folder = folder.canonicalize().map_err(|error| error.to_string())?;
    let canonical = path.canonicalize().map_err(|error| error.to_string())?;
    if !canonical.starts_with(&canonical_folder) {
        return Err("Le fichier de frame sort du dossier canonique du projet.".into());
    }
    Ok(canonical)
}

fn publish_staged_image(
    staging: &mut StagingFile,
    folder: &Path,
    relative_path: &str,
) -> Result<PathBuf, String> {
    let final_path = folder.join(relative_path);
    let parent = final_path
        .parent()
        .ok_or("Le chemin final de frame est invalide.")?;
    create_safe_directory_tree(parent)?;
    if final_path.exists() {
        return Err("Le nom final de cette révision d’image est déjà utilisé.".into());
    }
    fs::rename(&staging.path, &final_path).map_err(|error| {
        format!("Impossible de publier l’image versionnée dans le dossier projet : {error}")
    })?;
    staging.published = Some(final_path.clone());
    Ok(final_path)
}

fn validate_submission_claim(
    tx: &rusqlite::Transaction<'_>,
    request: &DesignPresentRequest,
    claim_id: &str,
    frame_id: &str,
) -> Result<(String, String, u64), String> {
    let agent_id = request.agent_id.as_deref().unwrap_or_default();
    let comment_id = request.comment_id.as_deref().unwrap_or_default();
    let source_revision_id = request.source_revision_id.as_deref().unwrap_or_default();
    let comment_revision = request.comment_revision.unwrap_or_default();
    let time = now_ms();
    let claim: Option<(String, String, i64, String, String, String)> = tx
        .query_row("SELECT q.agent_id,q.status,q.lease_expires_at_ms,q.comment_id,r.frame_id,c.revision_id FROM studio_design_claims q JOIN studio_design_comments c ON c.comment_id=q.comment_id JOIN studio_design_revisions r ON r.revision_id=c.revision_id WHERE q.project_id=?1 AND q.claim_id=?2", params![request.project_id,claim_id], |row| Ok((row.get(0)?,row.get(1)?,row.get(2)?,row.get(3)?,row.get(4)?,row.get(5)?)))
        .optional()
        .map_err(|error| format!("Impossible de vérifier le bail de correction : {error}"))?;
    let Some((owner, status, expires, claimed_comment, claimed_frame, target_revision)) = claim
    else {
        return Err("La réservation de correction est introuvable dans ce projet.".into());
    };
    if owner != agent_id || status != "working" || expires <= time {
        return Err("La correction doit être accusée en cours et son bail doit encore appartenir à cet agent.".into());
    }
    if claimed_comment != comment_id
        || claimed_frame != frame_id
        || target_revision != source_revision_id
    {
        return Err(
            "La remise ne correspond pas à l’image et à la remarque prises en charge.".into(),
        );
    }
    let current_revision: i64 = tx
        .query_row("SELECT revision FROM studio_design_comments WHERE project_id=?1 AND comment_id=?2 AND status='in_progress'", params![request.project_id,comment_id], |row| row.get(0))
        .map_err(|error| format!("La remarque n’est plus en cours : {error}"))?;
    if current_revision != comment_revision as i64 {
        return Err(
            "La remarque a été modifiée pendant le travail; cette sortie doit être réévaluée."
                .into(),
        );
    }
    Ok((claim_id.to_owned(), comment_id.to_owned(), comment_revision))
}

fn expire_design_claims(
    tx: &rusqlite::Transaction<'_>,
    project_id: &str,
    time: i64,
) -> Result<(), String> {
    let expired: Vec<(String, String, i64)> = {
        let mut statement = tx
            .prepare("SELECT claim_id,comment_id,comment_revision FROM studio_design_claims WHERE project_id=?1 AND status IN ('claimed','working') AND lease_expires_at_ms<=?2")
            .map_err(|error| error.to_string())?;
        statement
            .query_map(params![project_id, time], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .map_err(|error| error.to_string())?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|error| error.to_string())?
    };
    for (claim_id, comment_id, comment_revision) in expired {
        tx.execute("UPDATE studio_design_claims SET status='expired',updated_at_ms=?1 WHERE claim_id=?2 AND status IN ('claimed','working')", params![time,claim_id]).map_err(|error|error.to_string())?;
        tx.execute("UPDATE studio_design_comments SET status='pending',updated_at_ms=?1 WHERE project_id=?2 AND comment_id=?3 AND revision=?4 AND status='in_progress'", params![time,project_id,comment_id,comment_revision]).map_err(|error|error.to_string())?;
        insert_event(
            tx,
            project_id,
            "design_claim",
            &claim_id,
            "system",
            "design.correction.lease_expired",
            json!({"comment_id":comment_id,"comment_revision":comment_revision}),
            time,
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::Database;
    use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
    use std::{
        io::Cursor,
        sync::mpsc,
        time::{Duration, Instant},
    };

    const PROJECT_ID: &str = "project-design-fixture";
    const PROJECT_FOLDER: &str = "00000001";
    const PROJECT_TITLE: &str = "Design fixture";

    fn fixture() -> (PathBuf, PathBuf, DesignStore) {
        let root =
            std::env::temp_dir().join(format!("track-content-design-test-{}", Uuid::new_v4()));
        let local_root = root.join("local-app-data");
        let projects_root = root.join("project");
        let folder = projects_root.join(PROJECT_FOLDER);
        fs::create_dir_all(&folder).unwrap();
        fs::create_dir_all(root.join("TrackContent/Desktop")).unwrap();
        fs::write(
            folder.join("Info.md"),
            format!("- Identifiant local du dossier : `{PROJECT_FOLDER}`\n- Titre exact du projet : `{PROJECT_TITLE}`\n- Identifiant Studio (`projectId`) : `{PROJECT_ID}`\n"),
        ).unwrap();
        let database = Database::open_at(&local_root).unwrap();
        database.connection.execute(
            "INSERT INTO project_registry(folder_id,project_id,title,draft_id,archived,link_status,source_fingerprint,updated_at_ms) VALUES(?1,?2,?3,'draft-fixture',0,'verified','fixture',1)",
            params![PROJECT_FOLDER, PROJECT_ID, PROJECT_TITLE],
        ).unwrap();
        let studio = StudioStore {
            database,
            desktop_root: root.join("TrackContent/Desktop"),
            canonical_project_root: Some(projects_root.clone()),
        };
        let store = DesignStore::with_test_store(studio, projects_root.clone());
        (root, projects_root, store)
    }

    fn png_source(root: &Path, name: &str, color: [u8; 4]) -> (PathBuf, String) {
        let image = RgbaImage::from_pixel(96, 54, Rgba(color));
        let mut cursor = Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(image)
            .write_to(&mut cursor, ImageFormat::Png)
            .unwrap();
        let bytes = cursor.into_inner();
        let path = root.join(name);
        fs::write(&path, &bytes).unwrap();
        (path, sha256(&bytes))
    }

    fn plan(store: &mut DesignStore) -> DesignPlanReceipt {
        store
            .plan_scenes(&DesignPlanRequest {
                schema_version: SCHEMA_VERSION,
                request_id: Uuid::new_v4().to_string(),
                project_id: PROJECT_ID.into(),
                expected_board_revision: 0,
                agent_id: "design-agent".into(),
                scenes: vec![DesignScenePlan {
                    scene_id: None,
                    sequence: 1,
                    title: "Ouverture énergique".into(),
                }],
            })
            .unwrap()
    }

    fn present_request(
        plan: &DesignPlanReceipt,
        source_path: PathBuf,
        sha256: String,
        frame_id: Option<String>,
        expected_board_revision: Option<i64>,
        correction: Option<(&DesignComment, &DesignCorrectionClaim)>,
        explanation: &str,
    ) -> DesignPresentRequest {
        let (source_revision_id, comment_id, comment_revision, claim_id, treated_comment_ids) =
            if let Some((comment, claim)) = correction {
                (
                    Some(comment.revision_id.clone()),
                    Some(comment.comment_id.clone()),
                    Some(comment.revision),
                    Some(claim.claim_id.clone()),
                    vec![comment.comment_id.clone()],
                )
            } else {
                (None, None, None, None, Vec::new())
            };
        DesignPresentRequest {
            schema_version: SCHEMA_VERSION,
            request_id: Uuid::new_v4().to_string(),
            project_id: PROJECT_ID.into(),
            scene_id: Some(plan.scenes[0].scene_id.clone()),
            scene_order: 1,
            scene_title: plan.scenes[0].title.clone(),
            frame_id,
            frame_order: 1,
            expected_board_revision,
            source_path,
            sha256,
            intent: "Faire sentir l’effort avant de révéler le résultat".into(),
            visual_rationale: "Le sujet reste lisible dans le format vertical".into(),
            motion_plan: "Le cadrage avance lentement puis raccorde sur le geste suivant".into(),
            origin: "agent".into(),
            agent_id: Some("design-agent".into()),
            claim_id,
            source_revision_id,
            comment_id,
            comment_revision,
            response_explanation: (!explanation.is_empty()).then(|| explanation.to_owned()),
            treated_comment_ids,
        }
    }

    #[test]
    fn correction_round_trip_requires_exact_board_approval_and_keeps_old_revisions() {
        let (root, project_root, mut store) = fixture();
        let planned = plan(&mut store);
        let (stale_path, stale_sha) = png_source(&root, "stale-frame.png", [8, 8, 8, 255]);
        assert!(
            store
                .present(&present_request(
                    &planned,
                    stale_path,
                    stale_sha,
                    None,
                    Some(planned.board_revision - 1),
                    None,
                    "",
                ))
                .is_err()
        );
        assert_eq!(
            store.board(PROJECT_ID).unwrap().revision,
            planned.board_revision
        );
        let (v1_path, v1_sha) = png_source(&root, "frame-v1.png", [15, 40, 60, 255]);
        let v1 = store
            .present(&present_request(
                &planned,
                v1_path,
                v1_sha,
                None,
                Some(planned.board_revision),
                None,
                "",
            ))
            .unwrap();
        let incomplete_board = store.board(PROJECT_ID).unwrap();
        assert!(!incomplete_board.can_approve);
        assert!(!incomplete_board.scenes[0].has_required_frame_set());
        assert!(store.approve_board(PROJECT_ID).is_err());
        assert!(store.require_current_approval(PROJECT_ID).is_err());

        let (duplicate_path, duplicate_sha) =
            png_source(&root, "duplicate-frame.png", [15, 40, 60, 255]);
        let mut duplicate_request = present_request(
            &planned,
            duplicate_path,
            duplicate_sha,
            None,
            Some(incomplete_board.revision),
            None,
            "",
        );
        duplicate_request.frame_order = 2;
        assert!(store.present(&duplicate_request).is_err());

        for frame_order in 2..=REQUIRED_DESIGN_FRAMES_PER_SCENE as u32 {
            let (frame_path, frame_sha) = png_source(
                &root,
                &format!("frame-{frame_order}.png"),
                [frame_order as u8, 200, 20, 255],
            );
            let expected_board_revision = store.board(PROJECT_ID).unwrap().revision;
            let mut request = present_request(
                &planned,
                frame_path,
                frame_sha,
                None,
                Some(expected_board_revision),
                None,
                "",
            );
            request.frame_order = frame_order;
            store.present(&request).unwrap();
        }

        let draft = DesignCommentDraft {
            project_id: PROJECT_ID.into(),
            revision_id: v1.revision.revision_id.clone(),
            body: "Comparer la taille du titre avec le visage.".into(),
            kind: DesignCommentKind::Note,
            anchor: DesignAnchor::Region {
                x: 0.1,
                y: 0.1,
                width: 0.4,
                height: 0.3,
            },
        };
        store.save_comment_draft(&draft).unwrap();
        drop(store);
        let database = Database::open_at(&root.join("local-app-data")).unwrap();
        let studio = StudioStore {
            database,
            desktop_root: root.join("TrackContent/Desktop"),
            canonical_project_root: Some(project_root.clone()),
        };
        let mut store = DesignStore::with_test_store(studio, project_root.clone());
        let resumed_draft = store
            .comment_draft(PROJECT_ID, &v1.revision.revision_id)
            .unwrap()
            .unwrap();
        assert_eq!(resumed_draft.body, draft.body);
        assert_eq!(resumed_draft.anchor, draft.anchor);

        let initial_board = store.board(PROJECT_ID).unwrap();
        assert!(initial_board.can_approve);
        assert!(initial_board.scenes[0].has_required_frame_set());
        assert_eq!(
            initial_board.scenes[0].frames.len(),
            REQUIRED_DESIGN_FRAMES_PER_SCENE
        );
        assert_eq!(initial_board.scenes[0].frames[0].revisions.len(), 1);
        assert!(store.require_current_approval(PROJECT_ID).is_err());
        let approved_v1 = store.approve_board(PROJECT_ID).unwrap();
        assert_eq!(approved_v1.board_revision, initial_board.revision);
        assert!(store.require_current_approval(PROJECT_ID).unwrap().current);

        let event_cursor = store.latest_event_id(PROJECT_ID).unwrap();
        let watcher_local_root = root.join("local-app-data");
        let watcher_project_root = project_root.clone();
        let (ready_tx, ready_rx) = mpsc::channel();
        let watcher = std::thread::spawn(move || {
            let database = Database::open_at(&watcher_local_root).unwrap();
            let studio = StudioStore {
                database,
                desktop_root: watcher_local_root
                    .parent()
                    .unwrap()
                    .join("TrackContent/Desktop"),
                canonical_project_root: Some(watcher_project_root.clone()),
            };
            let watcher_store = DesignStore::with_test_store(studio, watcher_project_root);
            ready_tx.send(()).unwrap();
            let started = Instant::now();
            let page = watcher_store
                .events(PROJECT_ID, event_cursor, 1_500)
                .unwrap();
            (started.elapsed(), page)
        });
        ready_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let published_at = Instant::now();
        let correction = store
            .publish_comment(&DesignCommentDraft {
                project_id: PROJECT_ID.into(),
                revision_id: v1.revision.revision_id.clone(),
                body: "Le titre manque de contraste dans cette zone.".into(),
                kind: DesignCommentKind::Correct,
                anchor: DesignAnchor::Point { x: 0.72, y: 0.28 },
            })
            .unwrap();
        let publish_to_listener = published_at.elapsed();
        let (listener_elapsed, page) = watcher.join().unwrap();
        assert!(
            publish_to_listener < Duration::from_secs(2),
            "La publication locale a dépassé la cible de deux secondes."
        );
        assert!(
            listener_elapsed < Duration::from_secs(2),
            "L’écoute durable a dépassé la cible de deux secondes."
        );
        assert!(page.events.iter().any(|event| {
            event.entity_id == correction.comment_id
                && event.event_type == "design.correction.requested"
        }));
        assert_eq!(
            store.board(PROJECT_ID).unwrap().scenes[0].frames[0].pending_corrections,
            1
        );
        assert!(store.require_current_approval(PROJECT_ID).is_err());

        let claim = store
            .claim_next(PROJECT_ID, "design-agent")
            .unwrap()
            .unwrap();
        assert_eq!(claim.status, "claimed");
        assert!(
            store
                .claim_next(PROJECT_ID, "second-agent")
                .unwrap()
                .is_none()
        );
        let claim = store
            .acknowledge_claim(PROJECT_ID, &claim.claim_id, "design-agent")
            .unwrap();
        assert_eq!(claim.status, "working");
        assert_eq!(claim.comment.status, "in_progress");

        let (v2_path, v2_sha) = png_source(&root, "frame-v2.png", [15, 120, 85, 255]);
        let v2_request = present_request(
            &planned,
            v2_path,
            v2_sha,
            Some(v1.frame_id.clone()),
            None,
            Some((&correction, &claim)),
            "Titre agrandi et contrasté selon la remarque.",
        );
        let v2 = store.present(&v2_request).unwrap();
        assert_eq!(v2.revision.revision_number, 2);
        let verification = store
            .comments(PROJECT_ID, &correction.revision_id, 0, 100)
            .unwrap();
        assert_eq!(verification[0].status, "to_verify");
        assert_eq!(
            store.board(PROJECT_ID).unwrap().scenes[0].frames[0].corrections_to_verify,
            1
        );
        assert!(store.approve_board(PROJECT_ID).is_err());

        let reopened = store
            .request_rework(
                PROJECT_ID,
                &correction.comment_id,
                "Le titre est mieux contrasté, mais il faut encore l’éloigner du visage.",
            )
            .unwrap();
        assert_eq!(reopened.status, "pending");
        assert_eq!(reopened.revision, 2);
        let claim = store
            .claim_next(PROJECT_ID, "design-agent")
            .unwrap()
            .unwrap();
        let claim = store
            .acknowledge_claim(PROJECT_ID, &claim.claim_id, "design-agent")
            .unwrap();
        let (v3_path, v3_sha) = png_source(&root, "frame-v3.png", [20, 90, 135, 255]);
        let v3 = store
            .present(&present_request(
                &planned,
                v3_path,
                v3_sha,
                Some(v1.frame_id.clone()),
                None,
                Some((&reopened, &claim)),
                "Le titre a été déplacé loin du visage.",
            ))
            .unwrap();
        assert_eq!(v3.revision.revision_number, 3);
        let accepted = store
            .accept_correction(PROJECT_ID, &correction.comment_id)
            .unwrap();
        assert_eq!(accepted.status, "resolved");
        assert!(store.board(PROJECT_ID).unwrap().can_approve);
        let approved_v3 = store.approve_board(PROJECT_ID).unwrap();
        assert!(approved_v3.current);
        assert_eq!(
            store
                .require_current_approval(PROJECT_ID)
                .unwrap()
                .board_revision,
            approved_v3.board_revision
        );

        let board = store.board(PROJECT_ID).unwrap();
        let frame = &board.scenes[0].frames[0];
        assert_eq!(frame.revisions.len(), 3);
        assert_eq!(frame.current.revision_id, v3.revision.revision_id);
        assert_eq!(
            frame.current.previous_revision_id.as_deref(),
            Some(v2.revision.revision_id.as_str())
        );
        let stored_path = project_root
            .join(PROJECT_FOLDER)
            .join(&frame.current.relative_path);
        fs::write(&stored_path, b"tampered image").unwrap();
        assert!(store.require_current_approval(PROJECT_ID).is_err());
        assert!(store.board("some-other-project").is_err());

        let page = store.events(PROJECT_ID, 0, 0).unwrap();
        assert!(
            page.events
                .iter()
                .any(|event| event.event_type == "design.correction.requested")
        );
        assert!(
            page.events
                .iter()
                .any(|event| event.event_type == "design.correction.accepted")
        );
        let latest = store.latest_event_id(PROJECT_ID).unwrap();
        assert!(
            store
                .events(PROJECT_ID, latest, 0)
                .unwrap()
                .events
                .is_empty()
        );

        drop(store);
        let local_root = root.join("local-app-data");
        let database = Database::open_at(&local_root).unwrap();
        let studio = StudioStore {
            database,
            desktop_root: root.join("TrackContent/Desktop"),
            canonical_project_root: Some(project_root.clone()),
        };
        let reopened_store = DesignStore::with_test_store(studio, project_root);
        assert_eq!(reopened_store.latest_event_id(PROJECT_ID).unwrap(), latest);
        drop(reopened_store);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn lot0_reopen_and_dismiss_comment_lifecycle_unblocks_board_approval() {
        let (root, _project_root, mut store) = fixture();
        let planned = plan(&mut store);
        let mut first_revision_id = String::new();
        for frame_order in 1..=REQUIRED_DESIGN_FRAMES_PER_SCENE as u32 {
            let (frame_path, frame_sha) = png_source(
                &root,
                &format!("lot0-frame-{frame_order}.png"),
                [frame_order as u8, 120, 90, 255],
            );
            let expected_board_revision = store.board(PROJECT_ID).unwrap().revision;
            let mut request = present_request(
                &planned,
                frame_path,
                frame_sha,
                None,
                Some(expected_board_revision),
                None,
                "",
            );
            request.frame_order = frame_order;
            let receipt = store.present(&request).unwrap();
            if frame_order == 1 {
                first_revision_id = receipt.revision.revision_id;
            }
        }

        // Note -> resolve -> reopen -> resolve
        let note = store
            .publish_comment(&DesignCommentDraft {
                project_id: PROJECT_ID.into(),
                revision_id: first_revision_id.clone(),
                body: "Vérifier l'alignement du sous-titre.".into(),
                kind: DesignCommentKind::Note,
                anchor: DesignAnchor::General,
            })
            .unwrap();
        assert_eq!(store.resolve_comment(PROJECT_ID, &note.comment_id).unwrap().status, "resolved");
        assert_eq!(store.reopen_comment(PROJECT_ID, &note.comment_id).unwrap().status, "open");
        assert_eq!(store.resolve_comment(PROJECT_ID, &note.comment_id).unwrap().status, "resolved");

        // Redo -> claim -> dismiss releases active claim & unblocks board approval
        let redo = store
            .publish_comment(&DesignCommentDraft {
                project_id: PROJECT_ID.into(),
                revision_id: first_revision_id.clone(),
                body: "Refaire la composition avec un fond plus sombre.".into(),
                kind: DesignCommentKind::Redo,
                anchor: DesignAnchor::General,
            })
            .unwrap();
        let active_claim = store
            .claim_next(PROJECT_ID, "design-agent")
            .unwrap()
            .expect("claim for redo");
        assert!(!store.board(PROJECT_ID).unwrap().can_approve);
        assert_eq!(store.dismiss_comment(PROJECT_ID, &redo.comment_id).unwrap().status, "dismissed");
        let claim_status: String = store
            .studio
            .database
            .connection
            .query_row(
                "SELECT status FROM studio_design_claims WHERE claim_id=?1",
                [&active_claim.claim_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(claim_status, "released");
        assert!(store.board(PROJECT_ID).unwrap().can_approve);

        // Resolved correction -> reopen clears corrected_revision_id
        let corr = store
            .publish_comment(&DesignCommentDraft {
                project_id: PROJECT_ID.into(),
                revision_id: first_revision_id,
                body: "Ajuster le contraste.".into(),
                kind: DesignCommentKind::Correct,
                anchor: DesignAnchor::General,
            })
            .unwrap();
        let corr_claim = store.claim_next(PROJECT_ID, "design-agent").unwrap().unwrap();
        let corr_claim = store
            .acknowledge_claim(PROJECT_ID, &corr_claim.claim_id, "design-agent")
            .unwrap();
        let (c_path, c_sha) = png_source(&root, "lot0-corr-v2.png", [40, 140, 180, 255]);
        let corr_rev = store
            .present(&present_request(
                &planned,
                c_path,
                c_sha,
                Some(corr_claim.target.frame_id.clone()),
                None,
                Some((&corr, &corr_claim)),
                "Contraste renforcé.",
            ))
            .unwrap();
        assert_eq!(corr_rev.revision.revision_number, 2);
        let accepted = store.accept_correction(PROJECT_ID, &corr.comment_id).unwrap();
        assert_eq!(accepted.status, "resolved");
        assert!(accepted.corrected_revision_id.is_some());
        let reopened_corr = store.reopen_comment(PROJECT_ID, &corr.comment_id).unwrap();
        assert_eq!(reopened_corr.status, "pending");
        assert!(reopened_corr.corrected_revision_id.is_none());
        assert_eq!(store.dismiss_comment(PROJECT_ID, &corr.comment_id).unwrap().status, "dismissed");
        assert!(store.board(PROJECT_ID).unwrap().can_approve);
        assert!(store.approve_board(PROJECT_ID).unwrap().current);

        let events = store.events(PROJECT_ID, 0, 0).unwrap();
        assert!(events.events.iter().any(|e| e.event_type == "design.comment.reopened"));
        assert!(events.events.iter().any(|e| e.event_type == "design.comment.dismissed"));

        drop(store);
        fs::remove_dir_all(root).unwrap();
    }
}
