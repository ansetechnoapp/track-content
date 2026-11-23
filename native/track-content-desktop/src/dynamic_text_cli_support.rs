#![allow(dead_code)]
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::Digest;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::storage::{ArtifactRecord, Database, OperationRecord};

pub const MIN_DURATION_SECONDS: u32 = 3;
pub const MAX_DURATION_SECONDS: u32 = 180;
pub const DEFAULT_DURATION_SECONDS: u32 = 30;
pub const FPS: u32 = 30;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Template {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub use_case: &'static str,
    pub safe_zone: &'static str,
    pub max_lines: u8,
    pub font_size: u32,
    pub font_weight: u32,
    pub letter_spacing: f32,
    pub primary_color: &'static str,
    pub accent_color: &'static str,
    pub background_color: &'static str,
    pub enter_effect: &'static str,
    pub active_effect: &'static str,
    pub capcut_editable: bool,
    pub tags: &'static [&'static str],
}

pub const TEMPLATES: &[Template] = &[
    Template {
        id: "clean-captions",
        name: "Sous-titre propre",
        description: "Lecture stable, contraste élevé et mouvement discret.",
        use_case: "Voix off, tutoriels et vidéos explicatives.",
        safe_zone: "lower",
        max_lines: 2,
        font_size: 54,
        font_weight: 700,
        letter_spacing: 0.0,
        primary_color: "#ffffff",
        accent_color: "#c9f467",
        background_color: "#111827",
        enter_effect: "fade-up",
        active_effect: "highlight-word",
        capcut_editable: true,
        tags: &["sous-titre", "lisible", "voix", "tutoriel"],
    },
    Template {
        id: "karaoke-highlight",
        name: "Karaoké mot par mot",
        description: "Le mot prononcé devient immédiatement visible en accent.",
        use_case: "Narration courte, storytelling et rythme social.",
        safe_zone: "lower",
        max_lines: 1,
        font_size: 66,
        font_weight: 850,
        letter_spacing: 1.0,
        primary_color: "#f8fafc",
        accent_color: "#ffcf5a",
        background_color: "#10121d",
        enter_effect: "pop",
        active_effect: "highlight-word",
        capcut_editable: true,
        tags: &["karaoké", "mot par mot", "rythme", "social"],
    },
    Template {
        id: "hook-impact",
        name: "Hook impact",
        description: "Accroche courte en capitales avec apparition énergique.",
        use_case: "Les premières secondes et les phrases d’ouverture.",
        safe_zone: "center",
        max_lines: 2,
        font_size: 82,
        font_weight: 900,
        letter_spacing: 2.0,
        primary_color: "#ffffff",
        accent_color: "#ff426d",
        background_color: "#251225",
        enter_effect: "pop",
        active_effect: "keyword-punch",
        capcut_editable: true,
        tags: &["hook", "accroche", "impact", "zoom"],
    },
    Template {
        id: "keyword-punch",
        name: "Mot-clé central",
        description: "Un mot important prend la place visuelle sans perdre le contexte.",
        use_case: "Chiffres, erreurs, résultats et idées fortes.",
        safe_zone: "center",
        max_lines: 2,
        font_size: 76,
        font_weight: 850,
        letter_spacing: 0.0,
        primary_color: "#f8fafc",
        accent_color: "#48d7ff",
        background_color: "#0b1d2a",
        enter_effect: "slide-left",
        active_effect: "keyword-punch",
        capcut_editable: false,
        tags: &["mot-clé", "chiffre", "résultat", "preuve"],
    },
    Template {
        id: "advice-card",
        name: "Carte conseil",
        description: "Bloc arrondi, repère de progression et texte pédagogique.",
        use_case: "Astuces, étapes et listes courtes.",
        safe_zone: "center",
        max_lines: 2,
        font_size: 48,
        font_weight: 720,
        letter_spacing: 0.0,
        primary_color: "#172033",
        accent_color: "#c9f467",
        background_color: "#eaf2d5",
        enter_effect: "card",
        active_effect: "card-pulse",
        capcut_editable: true,
        tags: &["conseil", "étape", "liste", "pédagogie"],
    },
    Template {
        id: "cta-final",
        name: "CTA final",
        description: "Appel à l’action clair avec badge et pulsation légère.",
        use_case: "Fin de vidéo, abonnement, commentaire ou téléchargement.",
        safe_zone: "lower",
        max_lines: 2,
        font_size: 60,
        font_weight: 850,
        letter_spacing: 0.5,
        primary_color: "#ffffff",
        accent_color: "#9f7aea",
        background_color: "#181229",
        enter_effect: "badge",
        active_effect: "cta-pulse",
        capcut_editable: true,
        tags: &["cta", "fin", "abonnement", "action"],
    },
];

impl Template {
    pub fn renderer_value(&self, draft: &Draft) -> Value {
        json!({
            "id": self.id, "version": 1, "name": self.name, "description": self.description,
            "useCase": self.use_case, "safeZone": self.safe_zone, "maxLines": self.max_lines,
            "fontSize": self.font_size, "fontWeight": self.font_weight, "letterSpacing": self.letter_spacing,
            "primaryColor": self.primary_color, "accentColor": draft.accent_color,
            "backgroundColor": draft.background_color, "enterEffect": self.enter_effect,
            "activeEffect": self.active_effect, "capcutEditable": self.capcut_editable,
            "tags": self.tags,
        })
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Cue {
    pub id: String,
    pub text: String,
    pub start_us: u64,
    pub duration_us: u64,
    pub role: String,
    pub emphasis: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Draft {
    pub version: u32,
    pub template_id: String,
    pub title: String,
    pub text: String,
    pub duration_seconds: u32,
    pub cues: Vec<Cue>,
    pub show_progress: bool,
    pub accent_color: String,
    pub background_color: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preflight {
    pub ready: bool,
    pub blockers: Vec<String>,
    pub warnings: Vec<String>,
    pub word_count: usize,
    pub estimated_lines: usize,
}

pub struct SavedOutputs {
    pub operation: OperationRecord,
    pub artifacts: Vec<ArtifactRecord>,
    pub result_dir: PathBuf,
}

#[derive(Debug)]
pub struct SavedRender {
    pub operation: OperationRecord,
}

impl Default for Draft {
    fn default() -> Self {
        let template = &TEMPLATES[0];
        let text = "Voici une idée claire à retenir".to_owned();
        Self {
            version: 1,
            template_id: template.id.to_owned(),
            title: template.name.to_owned(),
            cues: create_cues(&text, DEFAULT_DURATION_SECONDS),
            text,
            duration_seconds: DEFAULT_DURATION_SECONDS,
            show_progress: true,
            accent_color: template.accent_color.to_owned(),
            background_color: template.background_color.to_owned(),
            updated_at: iso_timestamp_now(),
        }
    }
}

impl Draft {
    pub fn template(&self) -> &'static Template {
        TEMPLATES
            .iter()
            .find(|template| template.id == self.template_id)
            .unwrap_or(&TEMPLATES[0])
    }

    pub fn refresh_cues(&mut self) {
        self.title = if self.title.trim().is_empty() {
            self.template().name.to_owned()
        } else {
            self.title.trim().chars().take(160).collect()
        };
        self.text = self
            .text
            .replace("\r\n", "\n")
            .trim()
            .chars()
            .take(5000)
            .collect();
        self.duration_seconds = self
            .duration_seconds
            .clamp(MIN_DURATION_SECONDS, MAX_DURATION_SECONDS);
        self.cues = create_cues(&self.text, self.duration_seconds);
        self.updated_at = iso_timestamp_now();
    }

    pub fn set_template(&mut self, id: &str) {
        let previous = self.template();
        let next = TEMPLATES
            .iter()
            .find(|template| template.id == id)
            .unwrap_or(&TEMPLATES[0]);
        if self.title == previous.name {
            self.title = next.name.to_owned();
        }
        self.template_id = next.id.to_owned();
        self.accent_color = next.accent_color.to_owned();
        self.background_color = next.background_color.to_owned();
        self.updated_at = iso_timestamp_now();
    }

    pub fn preflight(&self) -> Preflight {
        let template = self.template();
        let estimated_lines = estimate_lines(self, template);
        let mut blockers = Vec::new();
        let mut warnings = Vec::new();
        if self.text.trim().is_empty() {
            blockers.push("Saisissez un texte à animer.".to_owned());
        }
        if self.cues.is_empty() {
            blockers.push("Aucun mot synchronisé n’a pu être construit.".to_owned());
        }
        if estimated_lines > template.max_lines as usize {
            blockers.push(format!(
                "Le texte dépasse environ {} ligne(s) dans le template choisi.",
                template.max_lines
            ));
        }
        if self.cues.len() > 160 {
            warnings.push(
                "Le texte est long pour une animation mot par mot ; vérifiez la lisibilité."
                    .to_owned(),
            );
        }
        if !template.capcut_editable {
            warnings.push("Ce template est éditable dans le MP4/manifest, mais son effet complet n’est pas garanti dans CapCut.".to_owned());
        }
        Preflight {
            ready: blockers.is_empty(),
            blockers,
            warnings,
            word_count: self.cues.len(),
            estimated_lines,
        }
    }

    pub fn srt(&self) -> String {
        self.cues
            .iter()
            .enumerate()
            .map(|(index, cue)| {
                let start_ms = cue.start_us / 1000;
                let end_ms = (cue.start_us + cue.duration_us)
                    .div_ceil(1000)
                    .max(start_ms + 1);
                format!(
                    "{}\n{} --> {}\n{}\n",
                    index + 1,
                    srt_timestamp(start_ms),
                    srt_timestamp(end_ms),
                    cue.text
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn manifest(&self) -> Value {
        let template = self.template();
        json!({
            "version": 1, "tool": "dynamic-text", "templateId": template.id, "templateName": template.name,
            "format": "9:16", "fps": FPS, "title": self.title, "text": self.text,
            "durationSeconds": self.duration_seconds, "safeZone": template.safe_zone, "maxLines": template.max_lines,
            "capcutEditable": template.capcut_editable,
            "style": {
                "fontSize": template.font_size, "fontWeight": template.font_weight, "letterSpacing": template.letter_spacing,
                "primaryColor": template.primary_color, "accentColor": self.accent_color, "backgroundColor": self.background_color,
                "enterEffect": template.enter_effect, "activeEffect": template.active_effect
            },
            "showProgress": self.show_progress,
            "cues": self.cues
        })
    }

    pub fn render_request(&self, project_id: &str, quality: &str) -> Result<Value, String> {
        if project_id.trim().is_empty() || project_id == "desktop-global" {
            return Err(
                "Un projectId actif est obligatoire pour rendre le texte dynamique.".to_owned(),
            );
        }
        if !matches!(quality, "preview" | "final") {
            return Err("La qualité doit être preview ou final.".to_owned());
        }
        let preflight = self.preflight();
        if !preflight.ready {
            return Err(format!(
                "Le précontrôle du texte dynamique bloque le rendu : {}",
                preflight.blockers.join(" ")
            ));
        }
        Ok(json!({
            "schema_version": 1,
            "request_id": uuid::Uuid::new_v4().to_string(),
            "project_id": project_id,
            "quality": quality,
            "draft": self,
            "template": self.template().renderer_value(self),
        }))
    }
}

pub fn save_outputs(
    project_id: &str,
    draft_id: Option<&str>,
    draft: &Draft,
) -> Result<SavedOutputs, String> {
    let local_app_data = crate::desktop_data::local_root_os()
        .map(PathBuf::from)
        .ok_or_else(|| {
            "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); les résultats Desktop ne peuvent pas être enregistrés."
                .to_owned()
        })?;
    let mut database = Database::open()?;
    save_outputs_with_database(&mut database, &local_app_data, project_id, draft_id, draft)
}

fn save_outputs_with_database(
    database: &mut Database,
    local_app_data: &Path,
    project_id: &str,
    draft_id: Option<&str>,
    draft: &Draft,
) -> Result<SavedOutputs, String> {
    if project_id.trim().is_empty() || project_id == "desktop-global" {
        return Err(
            "Un projectId natif sélectionné est obligatoire pour enregistrer les résultats."
                .to_owned(),
        );
    }
    let project = database
        .list_projects()?
        .into_iter()
        .find(|project| project.project_id == project_id)
        .ok_or_else(|| format!("Le projectId natif {project_id} n’existe pas."))?;
    if draft_id.is_some_and(|draft_id| project.draft_id.as_deref() != Some(draft_id)) {
        return Err(
            "Le draftId fourni ne correspond pas à la liaison CapCut persistante de ce projet."
                .to_owned(),
        );
    }
    let preflight = draft.preflight();
    if !preflight.ready {
        return Err(format!(
            "Le précontrôle bloque l’enregistrement : {}",
            preflight.blockers.join(" ")
        ));
    }
    let project_key = format!("{:x}", sha2::Sha256::digest(project_id.as_bytes()));
    let operation_id = format!("dynamic-text-{}", uuid::Uuid::new_v4());
    let result_dir = local_app_data
        .join("TrackContent")
        .join("Desktop")
        .join("artifacts")
        .join("dynamic-text")
        .join(&project_key[..24])
        .join(&operation_id);
    std::fs::create_dir_all(&result_dir)
        .map_err(|error| format!("Impossible de créer le dossier des résultats : {error}"))?;
    let srt = draft.srt();
    let manifest = serde_json::to_string_pretty(&draft.manifest())
        .map_err(|error| format!("Impossible de construire le manifeste : {error}"))?;
    let result_contents = [
        (
            "captions.srt",
            "subtitle",
            "application/x-subrip",
            srt.as_bytes(),
        ),
        (
            "manifest.json",
            "manifest",
            "application/json",
            manifest.as_bytes(),
        ),
    ];
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or_default();
    let mut artifacts = Vec::new();
    let mut result_paths = Vec::new();
    for (file_name, kind, mime_type, bytes) in result_contents {
        let path = result_dir.join(file_name);
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .and_then(|mut file| std::io::Write::write_all(&mut file, bytes))
            .map_err(|error| {
                format!(
                    "Écriture de {} impossible; le dossier de sortie est conservé : {error}",
                    path.display()
                )
            })?;
        let sha256 = format!("{:x}", sha2::Sha256::digest(bytes));
        artifacts.push(ArtifactRecord {
            artifact_id: format!("{operation_id}-{kind}"), project_id: project_id.to_owned(), tool_id: "dynamic-text".to_owned(),
            kind: kind.to_owned(), name: file_name.to_owned(), mime_type: mime_type.to_owned(), storage_ref: path.display().to_string(),
            sha256: sha256.clone(), prompt: None,
            metadata: json!({ "operationId": operation_id, "templateId": draft.template_id, "durationSeconds": draft.duration_seconds, "wordCount": draft.cues.len() }),
            created_at_ms: now_ms, updated_at_ms: now_ms,
        });
        result_paths.push(
            json!({ "name": file_name, "path": path.display().to_string(), "sha256": sha256 }),
        );
    }
    let operation = OperationRecord {
        operation_id,
        project_id: project_id.to_owned(),
        draft_id: draft_id.map(str::to_owned).or(project.draft_id),
        tool_id: "dynamic-text".to_owned(),
        status: "completed".to_owned(),
        settings: json!({ "templateId": draft.template_id, "durationSeconds": draft.duration_seconds, "accentColor": draft.accent_color, "showProgress": draft.show_progress }),
        inputs: json!({ "title": draft.title, "text": draft.text }),
        outputs: json!({ "wordCount": draft.cues.len(), "artifacts": result_paths }),
        error: None,
        created_at_ms: now_ms,
        started_at_ms: None,
        completed_at_ms: Some(now_ms),
        duration_ms: None,
    };
    database.save_operation_and_artifacts(&operation, &artifacts)
        .map_err(|error| format!("Les fichiers sont conservés dans {}, mais l’enregistrement atomique dans SQLite a échoué : {error}", result_dir.display()))?;
    Ok(SavedOutputs {
        operation,
        artifacts,
        result_dir,
    })
}

pub fn save_render_receipt(
    project_id: &str,
    draft_id: Option<&str>,
    receipt: &Value,
) -> Result<SavedRender, String> {
    let local_app_data = crate::desktop_data::local_root_os()
        .map(PathBuf::from)
        .ok_or_else(|| {
            "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); le MP4 ne peut pas être inscrit aux résultats Desktop."
                .to_owned()
        })?;
    let data_root = local_app_data.join("TrackContent").join("Desktop");
    let mut database = Database::open()?;
    save_render_receipt_with_database(&mut database, &data_root, project_id, draft_id, receipt)
}

fn save_render_receipt_with_database(
    database: &mut Database,
    data_root: &Path,
    project_id: &str,
    draft_id: Option<&str>,
    receipt: &Value,
) -> Result<SavedRender, String> {
    if receipt.get("format").and_then(Value::as_str) != Some("track-content-dynamic-text-render-v1")
        || receipt.get("schemaVersion").and_then(Value::as_u64) != Some(1)
        || receipt.get("projectId").and_then(Value::as_str) != Some(project_id)
    {
        return Err(
            "Le reçu du rendu ne correspond pas au schéma v1 ou au projet actif.".to_owned(),
        );
    }
    if project_id.trim().is_empty() || project_id == "desktop-global" {
        return Err("Un projectId actif est nécessaire pour inscrire le MP4.".to_owned());
    }
    let quality = receipt
        .get("quality")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let (expected_width, expected_height) = match quality {
        "preview" => (540, 960),
        "final" => (1080, 1920),
        _ => return Err("La qualité du reçu de rendu est invalide.".to_owned()),
    };
    let width = receipt
        .get("width")
        .and_then(Value::as_u64)
        .ok_or_else(|| "Largeur absente du reçu.".to_owned())?;
    let height = receipt
        .get("height")
        .and_then(Value::as_u64)
        .ok_or_else(|| "Hauteur absente du reçu.".to_owned())?;
    if (width, height) != (expected_width, expected_height) {
        return Err(format!(
            "Dimensions MP4 inattendues : {width} × {height}, attendues {expected_width} × {expected_height}."
        ));
    }
    let duration_seconds = receipt
        .get("durationSeconds")
        .and_then(Value::as_u64)
        .filter(|duration| {
            (MIN_DURATION_SECONDS as u64..=MAX_DURATION_SECONDS as u64).contains(duration)
        })
        .ok_or_else(|| "Durée du MP4 absente ou hors limites.".to_owned())?;
    let file_name = receipt
        .get("fileName")
        .and_then(Value::as_str)
        .ok_or_else(|| "Nom du MP4 absent du reçu.".to_owned())?;
    let output_path = receipt
        .get("outputPath")
        .and_then(Value::as_str)
        .map(PathBuf::from)
        .ok_or_else(|| "Chemin du MP4 absent du reçu.".to_owned())?;
    if output_path.file_name().and_then(|name| name.to_str()) != Some(file_name)
        || Path::new(file_name).components().count() != 1
        || !file_name.to_ascii_lowercase().ends_with(".mp4")
    {
        return Err("Le nom du MP4 ne correspond pas au chemin du reçu.".to_owned());
    }
    let expected_size = receipt
        .get("sizeBytes")
        .and_then(Value::as_u64)
        .filter(|size| *size > 0)
        .ok_or_else(|| "Taille MP4 absente ou nulle dans le reçu.".to_owned())?;
    let expected_hash = receipt
        .get("sha256")
        .and_then(Value::as_str)
        .filter(|hash| hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .ok_or_else(|| "Empreinte SHA-256 absente ou invalide dans le reçu.".to_owned())?;
    let render_id = receipt
        .get("renderId")
        .and_then(Value::as_str)
        .filter(|id| {
            let Some(tail) = id.strip_prefix("dynamic-text-") else {
                return false;
            };
            let Some((millis, suffix)) = tail.split_once('-') else {
                return false;
            };
            !millis.is_empty()
                && millis.bytes().all(|byte| byte.is_ascii_digit())
                && suffix.len() == 8
                && suffix.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
        .ok_or_else(|| "Identifiant de rendu invalide.".to_owned())?;
    let started_at = receipt
        .get("renderStartedAt")
        .and_then(Value::as_str)
        .and_then(parse_iso_timestamp_ms)
        .ok_or_else(|| "Horodatage de début du moteur invalide.".to_owned())?;
    let completed_at = receipt
        .get("completedAt")
        .and_then(Value::as_str)
        .and_then(parse_iso_timestamp_ms)
        .ok_or_else(|| "Horodatage de fin du moteur invalide.".to_owned())?;
    if completed_at < started_at {
        return Err("L’horodatage de fin précède le début du rendu.".to_owned());
    }

    let project = database
        .list_projects()?
        .into_iter()
        .find(|project| project.project_id == project_id)
        .ok_or_else(|| format!("Le projet Desktop {project_id} n’existe pas."))?;
    if draft_id.is_some_and(|draft_id| project.draft_id.as_deref() != Some(draft_id)) {
        return Err(
            "Le draftId reçu ne correspond pas à la liaison CapCut persistante du projet."
                .to_owned(),
        );
    }

    let artifact_root = data_root
        .join("artifacts")
        .join("dynamic-text")
        .canonicalize()
        .map_err(|error| format!("Bibliothèque Desktop de rendus inaccessible : {error}"))?;
    let project_key = format!("{:x}", sha2::Sha256::digest(project_id.as_bytes()));
    let expected_project_dir = artifact_root
        .join(&project_key[..24])
        .canonicalize()
        .map_err(|error| format!("Dossier de résultats du projet introuvable : {error}"))?;
    if expected_project_dir.parent() != Some(artifact_root.as_path()) {
        return Err("Dossier de résultats du projet hors de la bibliothèque Desktop.".to_owned());
    }
    let output_dir_input = receipt
        .get("outputDirectory")
        .and_then(Value::as_str)
        .map(PathBuf::from)
        .ok_or_else(|| "Dossier de sortie absent du reçu.".to_owned())?;
    let output_dir_info = std::fs::symlink_metadata(&output_dir_input)
        .map_err(|error| format!("Dossier de sortie absent : {error}"))?;
    if output_dir_info.file_type().is_symlink() || !output_dir_info.is_dir() {
        return Err(
            "Le dossier de sortie est un lien symbolique ou n’est pas un dossier ordinaire."
                .to_owned(),
        );
    }
    let output_dir = output_dir_input
        .canonicalize()
        .map_err(|error| format!("Dossier de sortie illisible : {error}"))?;
    if output_dir.parent() != Some(expected_project_dir.as_path())
        || !output_dir
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with("render-"))
    {
        return Err(
            "Le dossier du MP4 est hors du dossier de résultats Desktop du projet.".to_owned(),
        );
    }
    let file_info = std::fs::symlink_metadata(&output_path)
        .map_err(|error| format!("MP4 rendu introuvable : {error}"))?;
    if file_info.file_type().is_symlink()
        || !file_info.is_file()
        || file_info.len() != expected_size
    {
        return Err(
            "Le MP4 n’est pas un fichier ordinaire ou sa taille diffère du reçu.".to_owned(),
        );
    }
    let canonical_file = output_path
        .canonicalize()
        .map_err(|error| format!("MP4 rendu illisible : {error}"))?;
    if canonical_file.parent() != Some(output_dir.as_path()) {
        return Err("Le MP4 se trouve hors du dossier de sortie indiqué.".to_owned());
    }
    let mut file = std::fs::File::open(&canonical_file)
        .map_err(|error| format!("MP4 rendu impossible à vérifier : {error}"))?;
    let mut hash = sha2::Sha256::new();
    let mut buffer = [0u8; 1024 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|error| format!("Lecture de contrôle du MP4 échouée : {error}"))?;
        if read == 0 {
            break;
        }
        hash.update(&buffer[..read]);
    }
    let actual_hash = format!("{:x}", hash.finalize());
    if !actual_hash.eq_ignore_ascii_case(expected_hash) {
        return Err("L’empreinte SHA-256 du MP4 ne correspond pas au reçu du moteur.".to_owned());
    }
    let now_ms = completed_at;
    let operation_id = format!("dynamic-text-render-{render_id}");
    let artifact = ArtifactRecord {
        artifact_id: format!("{operation_id}-video"),
        project_id: project_id.to_owned(),
        tool_id: "dynamic-text".to_owned(),
        kind: "video".to_owned(),
        name: file_name.to_owned(),
        mime_type: "video/mp4".to_owned(),
        storage_ref: canonical_file.display().to_string(),
        sha256: actual_hash.clone(),
        prompt: None,
        metadata: json!({ "operationId": operation_id, "renderId": render_id, "quality": quality, "width": width, "height": height, "durationSeconds": duration_seconds }),
        created_at_ms: started_at,
        updated_at_ms: now_ms,
    };
    let operation = OperationRecord {
        operation_id,
        project_id: project_id.to_owned(),
        draft_id: draft_id.map(str::to_owned).or(project.draft_id),
        tool_id: "dynamic-text".to_owned(),
        status: "completed".to_owned(),
        settings: json!({ "quality": quality, "width": width, "height": height, "durationSeconds": duration_seconds }),
        inputs: json!({ "renderId": render_id, "requestId": receipt.get("requestId") }),
        outputs: json!({ "artifactIds": [artifact.artifact_id], "path": canonical_file.display().to_string(), "sizeBytes": expected_size, "sha256": actual_hash }),
        error: None,
        created_at_ms: started_at,
        started_at_ms: Some(started_at),
        completed_at_ms: Some(completed_at),
        duration_ms: Some(completed_at - started_at),
    };
    database.save_operation_and_artifact(&operation, &artifact)?;
    Ok(SavedRender { operation })
}

fn parse_iso_timestamp_ms(text: &str) -> Option<i64> {
    let (date, time) = text.split_once('T')?;
    if date.len() != 10 || !time.ends_with('Z') {
        return None;
    }
    let year: i64 = date.get(0..4)?.parse().ok()?;
    let month: i64 = date.get(5..7)?.parse().ok()?;
    let day: i64 = date.get(8..10)?.parse().ok()?;
    if date.as_bytes().get(4) != Some(&b'-')
        || date.as_bytes().get(7) != Some(&b'-')
        || !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
    {
        return None;
    }
    let clock = time.strip_suffix('Z')?;
    let (whole_seconds, fraction) = clock.split_once('.').unwrap_or((clock, ""));
    if whole_seconds.len() != 8
        || whole_seconds.as_bytes().get(2) != Some(&b':')
        || whole_seconds.as_bytes().get(5) != Some(&b':')
        || fraction.len() > 9
        || !fraction.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    let hour: i64 = whole_seconds.get(0..2)?.parse().ok()?;
    let minute: i64 = whole_seconds.get(3..5)?.parse().ok()?;
    let second: i64 = whole_seconds.get(6..8)?.parse().ok()?;
    if hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    let fraction_ms = if fraction.is_empty() {
        0
    } else {
        format!("{:0<3}", &fraction[..fraction.len().min(3)])
            .parse::<i64>()
            .ok()?
    };
    let adjusted_year = year - i64::from(month <= 2);
    let era = adjusted_year.div_euclid(400);
    let year_of_era = adjusted_year - era * 400;
    let shifted_month = month + if month > 2 { -3 } else { 9 };
    let day_of_year = (153 * shifted_month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days_since_epoch = era * 146_097 + day_of_era - 719_468;
    Some((((days_since_epoch * 24 + hour) * 60 + minute) * 60 + second) * 1000 + fraction_ms)
}

pub fn create_cues(text: &str, duration_seconds: u32) -> Vec<Cue> {
    let words: Vec<&str> = text.split_whitespace().take(400).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let duration_us =
        duration_seconds.clamp(MIN_DURATION_SECONDS, MAX_DURATION_SECONDS) as u64 * 1_000_000;
    let slot_us = (duration_us / words.len() as u64).max(1);
    words
        .iter()
        .enumerate()
        .map(|(index, word)| {
            let start_us = (index as u64 * slot_us).min(duration_us - 1);
            let end_us = if index + 1 == words.len() {
                duration_us
            } else {
                ((index as u64 + 1) * slot_us).min(duration_us)
            };
            let letters = word
                .chars()
                .filter(|character| character.is_alphabetic())
                .count();
            let role = if word
                .chars()
                .any(|character| character.is_ascii_digit() || matches!(character, '%' | '€' | '$'))
            {
                "number"
            } else if index >= words.len().saturating_sub(3) {
                "cta"
            } else if letters >= 7 || index == 0 {
                "important"
            } else {
                "normal"
            };
            Cue {
                id: format!("cue-{:04}", index + 1),
                text: (*word).to_owned(),
                start_us,
                duration_us: (end_us - start_us).max(1),
                role: role.to_owned(),
                emphasis: role != "normal",
            }
        })
        .collect()
}

fn estimate_lines(draft: &Draft, template: &Template) -> usize {
    let before = if template.max_lines == 1 { 2 } else { 3 };
    let after = if template.max_lines == 1 { 3 } else { 4 };
    let chars_per_line = (900.0 / (template.font_size as f64 * 0.5)).floor().max(8.0) as usize;
    let mut maximum = 1;
    for index in 0..draft.cues.len() {
        let start = index.saturating_sub(before);
        let end = draft.cues.len().min(index + after);
        let length = draft.cues[start..end]
            .iter()
            .map(|cue| cue.text.chars().count())
            .sum::<usize>()
            + end.saturating_sub(start + 1);
        maximum = maximum.max(length.div_ceil(chars_per_line));
    }
    maximum
}

fn srt_timestamp(milliseconds: u64) -> String {
    let hours = milliseconds / 3_600_000;
    let minutes = milliseconds % 3_600_000 / 60_000;
    let seconds = milliseconds % 60_000 / 1_000;
    let millis = milliseconds % 1_000;
    format!("{hours:02}:{minutes:02}:{seconds:02},{millis:03}")
}

fn iso_timestamp_now() -> String {
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64;
    let seconds = millis.div_euclid(1000);
    let days = seconds.div_euclid(86_400);
    let day_seconds = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        day_seconds / 3600,
        day_seconds % 3600 / 60,
        day_seconds % 60,
        millis.rem_euclid(1000)
    )
}

fn civil_from_days(days_since_epoch: i64) -> (i64, i64, i64) {
    let z = days_since_epoch + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    year += i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposes_the_six_web_templates_and_creates_bounded_cues() {
        assert_eq!(TEMPLATES.len(), 6);
        let cues = create_cues("Bonjour le monde 42% et voilà", 3);
        assert_eq!(cues.len(), 6);
        assert_eq!(cues[0].id, "cue-0001");
        assert_eq!(cues[3].role, "number");
        assert_eq!(
            cues.last().unwrap().start_us + cues.last().unwrap().duration_us,
            3_000_000
        );
        assert!(create_cues(&vec!["mot"; 500].join(" "), 30).len() <= 400);
    }

    #[test]
    fn generated_exports_and_preflight_are_deterministic_for_a_draft() {
        let draft = Draft::default();
        assert!(draft.preflight().ready);
        assert!(draft.srt().starts_with("1\n00:00:00,000 -->"));
        let manifest = draft.manifest();
        assert_eq!(manifest["tool"], "dynamic-text");
        assert_eq!(manifest["fps"], 30);
        assert_eq!(manifest["cues"].as_array().unwrap().len(), draft.cues.len());
    }

    #[test]
    fn template_switch_updates_default_title_and_theme() {
        let mut draft = Draft::default();
        draft.set_template("hook-impact");
        assert_eq!(draft.title, "Hook impact");
        assert_eq!(draft.accent_color, "#ff426d");
        assert_eq!(draft.template().safe_zone, "center");
    }

    #[test]
    fn native_render_request_preserves_the_complete_template_and_project_scope() {
        let draft = Draft::default();
        let request = draft.render_request("project-a", "preview").unwrap();
        assert_eq!(request["schema_version"], 1);
        assert!(
            request["request_id"]
                .as_str()
                .is_some_and(|id| id.len() == 36)
        );
        assert_eq!(request["project_id"], "project-a");
        assert_eq!(request["draft"]["templateId"], request["template"]["id"]);
        assert_eq!(request["template"]["version"], 1);
        assert_eq!(request["template"]["tags"].as_array().unwrap().len(), 4);
        assert!(draft.render_request("desktop-global", "preview").is_err());
        assert!(draft.render_request("project-a", "ultra").is_err());
    }

    #[test]
    fn saves_srt_and_manifest_as_hashed_project_artifacts() {
        let root = std::env::temp_dir().join(format!(
            "track-content-dynamic-text-{}",
            uuid::Uuid::new_v4()
        ));
        let mut database = Database::open_at(&root).unwrap();
        database.connection.execute(
            "INSERT INTO projects(project_id,title,created_at_ms,updated_at_ms) VALUES('project-a','Projet A',1,1)", [],
        ).unwrap();
        let saved =
            save_outputs_with_database(&mut database, &root, "project-a", None, &Draft::default())
                .unwrap();
        assert_eq!(saved.artifacts.len(), 2);
        assert_eq!(database.list_operations("project-a").unwrap().len(), 1);
        assert_eq!(database.list_artifacts("project-a").unwrap().len(), 2);
        for artifact in &saved.artifacts {
            let bytes = std::fs::read(&artifact.storage_ref).unwrap();
            assert_eq!(
                format!("{:x}", sha2::Sha256::digest(&bytes)),
                artifact.sha256
            );
        }
        assert!(saved.result_dir.join("captions.srt").is_file());
        assert!(saved.result_dir.join("manifest.json").is_file());
        drop(database);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn validates_and_registers_a_rendered_mp4_atomically() {
        let root = std::env::temp_dir().join(format!(
            "track-content-dynamic-render-{}",
            uuid::Uuid::new_v4()
        ));
        let data_root = root.join("TrackContent").join("Desktop");
        let mut database = Database::open_at(&root).unwrap();
        database.connection.execute(
            "INSERT INTO projects(project_id,title,created_at_ms,updated_at_ms) VALUES('project-a','Projet A',1,1)", [],
        ).unwrap();
        let project_key = format!("{:x}", sha2::Sha256::digest(b"project-a"));
        let output_dir = data_root
            .join("artifacts")
            .join("dynamic-text")
            .join(&project_key[..24])
            .join("render-test");
        std::fs::create_dir_all(&output_dir).unwrap();
        let output_path = output_dir.join("titre-30s-preview.mp4");
        let bytes = b"verified-render-bytes";
        std::fs::write(&output_path, bytes).unwrap();
        let sha256 = format!("{:x}", sha2::Sha256::digest(bytes));
        let receipt = json!({
            "format": "track-content-dynamic-text-render-v1", "schemaVersion": 1,
            "projectId": "project-a", "quality": "preview", "renderId": "dynamic-text-12345678-abcdef12",
            "fileName": "titre-30s-preview.mp4", "outputPath": output_path.display().to_string(),
            "outputDirectory": output_dir.display().to_string(), "sizeBytes": bytes.len(), "sha256": sha256,
            "width": 540, "height": 960, "durationSeconds": 30,
            "renderStartedAt": "2026-09-30T12:00:00.000Z", "completedAt": "2026-09-30T12:00:04.250Z",
            "requestId": "test-request"
        });
        let saved = save_render_receipt_with_database(
            &mut database,
            &data_root,
            "project-a",
            None,
            &receipt,
        )
        .unwrap();
        assert_eq!(saved.operation.duration_ms, Some(4250));
        assert_eq!(database.list_operations("project-a").unwrap().len(), 1);
        assert_eq!(
            database.list_artifacts("project-a").unwrap()[0].sha256,
            sha256
        );
        let mut tampered = receipt.clone();
        tampered["sha256"] = json!("f".repeat(64));
        assert!(
            save_render_receipt_with_database(
                &mut database,
                &data_root,
                "project-a",
                None,
                &tampered
            )
            .unwrap_err()
            .contains("empreinte")
        );
        drop(database);
        std::fs::remove_dir_all(root).unwrap();
    }
}
