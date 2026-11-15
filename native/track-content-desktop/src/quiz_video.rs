use crate::storage::{ArtifactRecord, Database, OperationRecord};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::Digest;
use std::io::Read;
use std::path::{Path, PathBuf};

pub const VERSION: u32 = 1;
pub const FPS: u32 = 30;
pub const DEFAULT_DURATION_SECONDS: u32 = 9;
pub const MIN_DURATION_SECONDS: u32 = 5;
pub const MAX_DURATION_SECONDS: u32 = 15;
pub const SUBJECT_LABEL: &str = "DRAPEAUX D’AFRIQUE";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Country {
    pub id: &'static str,
    pub name: &'static str,
    pub flag_pattern: &'static str,
    pub title: &'static str,
    pub hook: &'static str,
    pub question: &'static str,
    pub options: [&'static str; 3],
    pub correct_index: usize,
    pub explanation: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Template {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub animation_variant: &'static str,
    pub background_color: &'static str,
    pub accent_color: &'static str,
    pub secondary_color: &'static str,
    pub tags: &'static [&'static str],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Keyframe {
    pub index: u8,
    pub label: &'static str,
    pub timing: &'static str,
    pub purpose: &'static str,
}

pub const COUNTRIES: &[Country] = &[
    Country {
        id: "ghana",
        name: "Ghana",
        flag_pattern: "ghana",
        title: "Quiz drapeaux d’Afrique · Ghana",
        hook: "Tu reconnais ce drapeau ?",
        question: "Quel pays correspond à ce drapeau ?",
        options: ["Ghana", "Éthiopie", "Sénégal"],
        correct_index: 0,
        explanation: "Le Ghana se reconnaît à ses bandes rouge, jaune et verte, avec une étoile noire.",
    },
    Country {
        id: "senegal",
        name: "Sénégal",
        flag_pattern: "senegal",
        title: "Quiz drapeaux d’Afrique · Sénégal",
        hook: "Ce drapeau te dit quelque chose ?",
        question: "Quel pays possède ce drapeau ?",
        options: ["Sénégal", "Mali", "Cameroun"],
        correct_index: 0,
        explanation: "Le Sénégal possède trois bandes verticales verte, jaune et rouge, avec une étoile verte au centre.",
    },
    Country {
        id: "nigeria",
        name: "Nigeria",
        flag_pattern: "nigeria",
        title: "Quiz drapeaux d’Afrique · Nigeria",
        hook: "À quel pays appartient ce drapeau ?",
        question: "Quel pays correspond à ce drapeau ?",
        options: ["Nigeria", "Niger", "Côte d’Ivoire"],
        correct_index: 0,
        explanation: "Le drapeau du Nigeria alterne trois bandes verticales : vert, blanc, vert.",
    },
];

pub const TEMPLATES: &[Template] = &[
    Template {
        id: "africa-flags-mosaic",
        name: "Mosaïque éclat",
        description: "Les couleurs du drapeau se construisent en tuiles, puis les réponses poppent une par une.",
        animation_variant: "mosaic-pop",
        background_color: "#12182d",
        accent_color: "#f8c84e",
        secondary_color: "#ee5b4d",
        tags: &["drapeaux", "Afrique", "mosaïque", "pop"],
    },
    Template {
        id: "africa-flags-scanner",
        name: "Scanner national",
        description: "Une ligne de scan traverse l’indice et verrouille la bonne réponse à la fin.",
        animation_variant: "scanner-reveal",
        background_color: "#0b2030",
        accent_color: "#65e6cf",
        secondary_color: "#4e8cff",
        tags: &["drapeaux", "Afrique", "scanner", "pédagogie"],
    },
    Template {
        id: "africa-flags-scoreboard",
        name: "Scoreboard express",
        description: "Un rendu plus compétitif : points, impact sonore suggéré et révélation punchy.",
        animation_variant: "score-punch",
        background_color: "#24152b",
        accent_color: "#ff7b54",
        secondary_color: "#9e7bff",
        tags: &["drapeaux", "Afrique", "score", "compétition"],
    },
];

pub const KEYFRAMES: &[Keyframe] = &[
    Keyframe {
        index: 1,
        label: "Fond sujet",
        timing: "0,00–0,35 s",
        purpose: "Installer la palette Afrique et le rythme.",
    },
    Keyframe {
        index: 2,
        label: "Badge quiz",
        timing: "0,35–0,70 s",
        purpose: "Identifier le format en un regard.",
    },
    Keyframe {
        index: 3,
        label: "Question unique",
        timing: "0,70–1,35 s",
        purpose: "Supprimer l’accroche redondante et poser une seule consigne.",
    },
    Keyframe {
        index: 4,
        label: "Indice drapeau",
        timing: "1,35–1,90 s",
        purpose: "Montrer l’indice visuel sans écrire le nom du pays.",
    },
    Keyframe {
        index: 5,
        label: "Option A",
        timing: "1,90–2,35 s",
        purpose: "Faire apparaître un premier choix neutre et lisible.",
    },
    Keyframe {
        index: 6,
        label: "Options B/C",
        timing: "2,35–2,85 s",
        purpose: "Compléter les choix sans marquer la réponse correcte.",
    },
    Keyframe {
        index: 7,
        label: "Temps de réflexion",
        timing: "2,85–3,85 s",
        purpose: "Maintenir les choix et afficher une progression claire.",
    },
    Keyframe {
        index: 8,
        label: "Révélation différée",
        timing: "3,85–4,55 s",
        purpose: "Révéler la bonne réponse seulement après l’attente.",
    },
    Keyframe {
        index: 9,
        label: "Explication + CTA",
        timing: "4,55–5,00 s",
        purpose: "Donner le fait à retenir puis inviter à commenter.",
    },
];

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Draft {
    pub version: u32,
    pub template_id: String,
    pub country_id: String,
    pub title: String,
    pub hook: String,
    pub question: String,
    pub options: Vec<String>,
    pub correct_index: usize,
    pub explanation: String,
    pub duration_seconds: u32,
    pub updated_at: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preflight {
    pub ready: bool,
    pub blockers: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct SavedOutputs {
    pub operation: OperationRecord,
    pub artifacts: Vec<ArtifactRecord>,
    pub result_dir: PathBuf,
}

impl Default for Draft {
    fn default() -> Self {
        Self::for_country("ghana")
    }
}

impl Draft {
    pub fn for_country(country_id: &str) -> Self {
        let country = get_country(country_id);
        let template = &TEMPLATES[0];
        Self {
            version: VERSION,
            template_id: template.id.to_owned(),
            country_id: country.id.to_owned(),
            title: country.title.to_owned(),
            hook: country.hook.to_owned(),
            question: country.question.to_owned(),
            options: country
                .options
                .iter()
                .map(|value| (*value).to_owned())
                .collect(),
            correct_index: country.correct_index,
            explanation: country.explanation.to_owned(),
            duration_seconds: DEFAULT_DURATION_SECONDS,
            updated_at: iso_timestamp_now(),
        }
    }

    pub fn template(&self) -> &'static Template {
        TEMPLATES
            .iter()
            .find(|template| template.id == self.template_id)
            .unwrap_or(&TEMPLATES[0])
    }

    pub fn country(&self) -> &'static Country {
        get_country(&self.country_id)
    }

    pub fn set_template(&mut self, template_id: &str) {
        self.template_id = get_template(template_id).id.to_owned();
        self.updated_at = iso_timestamp_now();
    }

    pub fn touch(&mut self) {
        self.updated_at = iso_timestamp_now();
    }

    pub fn set_country(&mut self, country_id: &str) {
        let template_id = self.template_id.clone();
        *self = Self::for_country(country_id);
        self.set_template(&template_id);
    }

    pub fn preflight(&self) -> Preflight {
        let mut blockers = Vec::new();
        let mut warnings = Vec::new();
        let options_ready =
            self.options.len() == 3 && self.options.iter().all(|value| value.trim().len() >= 2);
        let answer_ready = self.correct_index < self.options.len();
        let question_ready = self.question.trim().chars().count() >= 8;
        let explanation_ready = self.explanation.trim().chars().count() >= 12;
        if !question_ready {
            blockers.push("La question doit contenir au moins 8 caractères.".to_owned());
        }
        if !options_ready {
            blockers.push("Renseignez exactement 3 réponses courtes.".to_owned());
        }
        if !answer_ready {
            blockers.push("Choisissez une réponse correcte parmi les 3 options.".to_owned());
        }
        if !explanation_ready {
            blockers.push("Ajoutez une explication pour la révélation finale.".to_owned());
        }
        if self.title.trim().is_empty() {
            blockers.push("Le titre du résultat est obligatoire.".to_owned());
        }
        if !(MIN_DURATION_SECONDS..=MAX_DURATION_SECONDS).contains(&self.duration_seconds) {
            blockers.push(format!("La durée doit être comprise entre {MIN_DURATION_SECONDS} et {MAX_DURATION_SECONDS} secondes."));
        }
        if self.options.iter().any(|value| value.chars().count() > 18) {
            warnings
                .push("Une option est longue : elle risque de passer sur deux lignes.".to_owned());
        }
        if self.explanation.chars().count() > 145 {
            warnings.push("L’explication sera condensée dans le rendu de 5 secondes.".to_owned());
        }
        if self.duration_seconds < 8 {
            warnings.push("La réflexion est très courte sous 8 secondes ; 9 secondes est la durée recommandée pour ce format.".to_owned());
        }
        Preflight {
            ready: blockers.is_empty(),
            blockers,
            warnings,
        }
    }

    pub fn prompt(&self) -> String {
        let template = self.template();
        let country = self.country();
        let correct_letter = char::from(b'A' + self.correct_index.min(25) as u8);
        let options = (0..3)
            .map(|index| {
                format!(
                    "{} « {} »",
                    char::from(b'A' + index as u8),
                    self.options.get(index).map(String::as_str).unwrap_or("")
                )
            })
            .collect::<Vec<_>>()
            .join(", ");
        let animation = match template.animation_variant {
            "mosaic-pop" => "une construction en tuiles et des pop-in décalés",
            "scanner-reveal" => "une ligne de scan, une grille fine et une révélation par balayage",
            _ => "un impact scoreboard, des numéros qui punchent et une révélation compétitive",
        };
        format!(
            "Créer un quiz vertical 9:16 de {} secondes, 30 fps, sujet « DRAPEAUX D’AFRIQUE », variante « {} ».\nPays cible : « {} ». Rendre le drapeau avec le motif « {} » et ne jamais le remplacer par un autre pays. Afficher une seule question principale, exactement « {} ». Ne pas afficher séparément l’accroche éditoriale « {} » si elle répète la question.\nAfficher trois cartes-réponses dans cet ordre : {}. La bonne réponse est {}, « {} ».\n{}\nLa direction « {} » utilise {}.\nConserver exactement la position, la palette {}/{}, une typographie lisible sur mobile, des marges de sécurité hautes et basses, et la continuité entre chaque étape. Physique souple, mouvements courts et synchronisés. Les réponses doivent rester visuellement équivalentes et neutres jusqu’à la fin du compte à rebours.\nInterdit : nom du pays écrit dans l’indice, question répétée, réponse correcte pré-sélectionnée, symbole de correction avant la révélation, morphing, mains ou visages déformés, nouveaux personnages ou objets, changement de drapeau, changement de couleurs, déplacement brusque, coupe, texte supplémentaire, logo, watermark ou rénovation instantanée.\nExplication à afficher après la réponse : « {} ».",
            self.duration_seconds,
            template.name,
            country.name,
            country.flag_pattern,
            self.question,
            self.hook,
            options,
            correct_letter,
            self.options
                .get(self.correct_index)
                .map(String::as_str)
                .unwrap_or(""),
            timeline(self.duration_seconds),
            template.name,
            animation,
            template.background_color,
            template.accent_color,
            self.explanation,
        )
    }

    pub fn manifest(&self) -> Value {
        let template = self.template();
        let country = self.country();
        json!({
            "version": VERSION, "tool": "quiz-video", "title": self.title,
            "subject": "africa-flags", "subjectLabel": SUBJECT_LABEL,
            "templateId": template.id, "templateName": template.name,
            "animationVariant": template.animation_variant, "countryId": country.id,
            "countryName": country.name, "flagPattern": country.flag_pattern,
            "format": "9:16", "fps": FPS, "durationSeconds": self.duration_seconds,
            "keyframes": KEYFRAMES.iter().map(|item| json!({"index": item.index, "label": item.label, "timing": item.timing, "purpose": item.purpose})).collect::<Vec<_>>(),
            "hook": self.hook, "question": self.question,
            "options": (0..3).map(|index| json!({"label": self.options.get(index).cloned().unwrap_or_default(), "letter": char::from(b'A' + index as u8).to_string(), "correct": index == self.correct_index})).collect::<Vec<_>>(),
            "explanation": self.explanation, "prompt": self.prompt()
        })
    }
}

pub fn renderer_request(project_id: &str, draft: &Draft) -> Value {
    let template = draft.template();
    json!({
        "schemaVersion": 1,
        "projectId": project_id,
        "draft": draft,
        "template": {
            "id": template.id, "version": 1, "subject": "africa-flags", "subjectLabel": SUBJECT_LABEL,
            "name": template.name, "description": template.description, "animationVariant": template.animation_variant,
            "backgroundColor": template.background_color, "accentColor": template.accent_color,
            "secondaryColor": template.secondary_color, "tags": template.tags,
        }
    })
}

pub fn get_country(id: &str) -> &'static Country {
    COUNTRIES
        .iter()
        .find(|country| country.id == id)
        .unwrap_or(&COUNTRIES[0])
}

pub fn get_template(id: &str) -> &'static Template {
    TEMPLATES
        .iter()
        .find(|template| template.id == id)
        .unwrap_or(&TEMPLATES[0])
}

pub fn timeline(duration_seconds: u32) -> &'static str {
    if duration_seconds >= 8 {
        "Déroulé étendu : 0–0,8 s badge; 0,8–1,35 s question unique; 1,35–2,25 s indice visuel sans nom de pays; 2,25–5,8 s trois choix neutres maintenus avec progression; 5,8–6,65 s révélation différée; 6,45–7,35 s explication courte; fin CTA. Pour une durée supérieure, prolonger le temps de réflexion et l’explication sans ajouter de coupe."
    } else {
        "Déroulé standard compressé : 0–0,7 s badge; 0,7–1,9 s question unique et indice sans réponse; 1,9–2,85 s apparition des trois cartes neutres; 2,85–3,45 s compte à rebours; après l’attente seulement, révélation de la réponse correcte puis explication et CTA. Préférer 9 secondes pour une lecture confortable."
    }
}

pub fn save_outputs(project_id: &str, draft: &Draft) -> Result<SavedOutputs, String> {
    let local_app_data = crate::desktop_data::local_root_os()
        .map(PathBuf::from)
        .ok_or_else(|| {
            "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); les résultats Desktop ne peuvent pas être enregistrés."
                .to_owned()
        })?;
    let mut database = Database::open()?;
    save_outputs_with_database(&mut database, &local_app_data, project_id, draft)
}

pub fn save_rendered_artifact(
    project_id: &str,
    run_id: &str,
    receipt: &Value,
    started_at_ms: Option<i64>,
    completed_at_ms: Option<i64>,
) -> Result<(), String> {
    let local_app_data = crate::desktop_data::local_root_os()
        .map(PathBuf::from)
        .ok_or_else(|| {
            "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); le MP4 ne peut pas rejoindre la bibliothèque Desktop."
                .to_owned()
        })?;
    let mut database = Database::open()?;
    save_rendered_artifact_with_database(
        &mut database,
        &local_app_data,
        project_id,
        run_id,
        receipt,
        started_at_ms,
        completed_at_ms,
    )
}

fn save_rendered_artifact_with_database(
    database: &mut Database,
    local_app_data: &Path,
    project_id: &str,
    run_id: &str,
    receipt: &Value,
    started_at_ms: Option<i64>,
    completed_at_ms: Option<i64>,
) -> Result<(), String> {
    if receipt.get("format").and_then(Value::as_str) != Some("track-content-quiz-video-render")
        || receipt.get("schemaVersion").and_then(Value::as_u64) != Some(1)
        || receipt.get("projectId").and_then(Value::as_str) != Some(project_id)
    {
        return Err(
            "Le reçu de rendu Quiz ne correspond pas au schéma v1 ou au projet actif.".to_owned(),
        );
    }
    if run_id.is_empty()
        || !run_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    {
        return Err("Identifiant d’exécution Quiz invalide.".to_owned());
    }
    let render_id = receipt
        .get("renderId")
        .and_then(Value::as_str)
        .filter(|id| {
            let Some(tail) = id.strip_prefix("quiz-video-") else {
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
        .ok_or_else(|| "Identifiant de rendu HyperFrames Quiz invalide.".to_owned())?;
    let quality = receipt
        .get("quality")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let (expected_width, expected_height) = match quality {
        "preview" => (540, 960),
        "final" => (1080, 1920),
        _ => return Err("Qualité de rendu Quiz inconnue.".to_owned()),
    };
    let width = receipt
        .get("width")
        .and_then(Value::as_u64)
        .ok_or_else(|| "Largeur du MP4 absente du reçu.".to_owned())?;
    let height = receipt
        .get("height")
        .and_then(Value::as_u64)
        .ok_or_else(|| "Hauteur du MP4 absente du reçu.".to_owned())?;
    if (width, height) != (expected_width, expected_height) {
        return Err("Les dimensions du MP4 ne correspondent pas à la qualité demandée.".to_owned());
    }
    let duration_seconds = receipt
        .get("durationSeconds")
        .and_then(Value::as_u64)
        .filter(|duration| {
            (MIN_DURATION_SECONDS as u64..=MAX_DURATION_SECONDS as u64).contains(duration)
        })
        .ok_or_else(|| "Durée de MP4 Quiz invalide.".to_owned())?;
    let template_id = receipt
        .get("templateId")
        .and_then(Value::as_str)
        .filter(|id| TEMPLATES.iter().any(|template| template.id == *id))
        .ok_or_else(|| "Template Quiz inconnu dans le reçu.".to_owned())?;
    let country_id = receipt
        .get("countryId")
        .and_then(Value::as_str)
        .filter(|id| COUNTRIES.iter().any(|country| country.id == *id))
        .ok_or_else(|| "Pays Quiz inconnu dans le reçu.".to_owned())?;
    let file_name = receipt
        .get("fileName")
        .and_then(Value::as_str)
        .ok_or_else(|| "Nom du MP4 absent du reçu.".to_owned())?;
    let file_path = receipt
        .get("filePath")
        .and_then(Value::as_str)
        .map(PathBuf::from)
        .ok_or_else(|| "Chemin du MP4 absent du reçu.".to_owned())?;
    if receipt.get("mimeType").and_then(Value::as_str) != Some("video/mp4")
        || Path::new(file_name).components().count() != 1
        || !file_name.to_ascii_lowercase().ends_with(".mp4")
    {
        return Err("Nom de MP4 Quiz invalide.".to_owned());
    }
    let expected_size = receipt
        .get("size")
        .and_then(Value::as_u64)
        .filter(|size| *size > 0)
        .ok_or_else(|| "Taille du MP4 absente ou nulle.".to_owned())?;
    let expected_sha = receipt
        .get("sha256")
        .and_then(Value::as_str)
        .filter(|hash| hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .ok_or_else(|| "Empreinte SHA-256 du MP4 invalide.".to_owned())?;
    let expected_root = local_app_data
        .join("TrackContent")
        .join("Desktop")
        .join("artifacts")
        .join("quiz-video-renders");
    let canonical_root = expected_root
        .canonicalize()
        .map_err(|error| format!("Bibliothèque de rendus Quiz inaccessible : {error}"))?;
    let project_key = format!("{:x}", sha2::Sha256::digest(project_id.as_bytes()));
    let expected_project_dir = canonical_root
        .join(&project_key[..24])
        .canonicalize()
        .map_err(|error| format!("Dossier de rendu Quiz du projet introuvable : {error}"))?;
    if expected_project_dir.parent() != Some(canonical_root.as_path()) {
        return Err("Dossier de rendu Quiz du projet hors de la bibliothèque Desktop.".to_owned());
    }
    let file_info = std::fs::symlink_metadata(&file_path)
        .map_err(|error| format!("MP4 Quiz introuvable : {error}"))?;
    if file_info.file_type().is_symlink()
        || !file_info.is_file()
        || file_info.len() != expected_size
    {
        return Err(
            "Le MP4 Quiz n’est pas un fichier ordinaire ou sa taille diffère du reçu.".to_owned(),
        );
    }
    let canonical_file = file_path
        .canonicalize()
        .map_err(|error| format!("MP4 Quiz illisible : {error}"))?;
    if canonical_file.parent() != Some(expected_project_dir.as_path()) {
        return Err("Le MP4 Quiz se trouve hors du dossier d’artefacts de son projet.".to_owned());
    }
    let mut file = std::fs::File::open(&canonical_file)
        .map_err(|error| format!("Impossible de vérifier le MP4 Quiz : {error}"))?;
    let mut hash = sha2::Sha256::new();
    let mut buffer = [0u8; 1024 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|error| format!("Lecture de contrôle du MP4 Quiz échouée : {error}"))?;
        if read == 0 {
            break;
        }
        hash.update(&buffer[..read]);
    }
    let actual_sha = format!("{:x}", hash.finalize());
    if !actual_sha.eq_ignore_ascii_case(expected_sha) {
        return Err("L’empreinte du MP4 Quiz diffère du reçu.".to_owned());
    }
    let project = database
        .list_projects()?
        .into_iter()
        .find(|project| project.project_id == project_id)
        .ok_or_else(|| format!("Projet Desktop {project_id} introuvable."))?;
    let completed_at_ms = completed_at_ms
        .or_else(|| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .ok()
                .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        })
        .ok_or_else(|| "Horodatage de fin du rendu indisponible.".to_owned())?;
    let operation_id = format!("quiz-video-render-{run_id}");
    let artifact = ArtifactRecord {
        artifact_id: format!("{operation_id}-video"),
        project_id: project_id.to_owned(),
        tool_id: "quiz-video".to_owned(),
        kind: "video".to_owned(),
        name: file_name.to_owned(),
        mime_type: "video/mp4".to_owned(),
        storage_ref: canonical_file.display().to_string(),
        sha256: actual_sha.clone(),
        prompt: None,
        metadata: json!({ "operationId": operation_id, "quality": quality, "width": width, "height": height, "durationSeconds": duration_seconds, "templateId": template_id, "countryId": country_id }),
        created_at_ms: started_at_ms.unwrap_or(completed_at_ms),
        updated_at_ms: completed_at_ms,
    };
    let operation = OperationRecord {
        operation_id,
        project_id: project_id.to_owned(),
        draft_id: project.draft_id,
        tool_id: "quiz-video".to_owned(),
        status: "completed".to_owned(),
        settings: json!({ "quality": quality, "width": width, "height": height, "durationSeconds": duration_seconds, "templateId": template_id, "countryId": country_id }),
        inputs: json!({ "renderId": render_id, "agentRunId": run_id }),
        outputs: json!({ "artifactIds": [artifact.artifact_id], "path": canonical_file.display().to_string(), "sizeBytes": expected_size, "sha256": actual_sha }),
        error: None,
        created_at_ms: started_at_ms.unwrap_or(completed_at_ms),
        started_at_ms,
        completed_at_ms: Some(completed_at_ms),
        duration_ms: started_at_ms.map(|started| (completed_at_ms - started).max(0)),
    };
    database.save_operation_and_artifact(&operation, &artifact)
}

fn save_outputs_with_database(
    database: &mut Database,
    local_app_data: &Path,
    project_id: &str,
    draft: &Draft,
) -> Result<SavedOutputs, String> {
    if project_id.trim().is_empty() || project_id == "desktop-global" {
        return Err("Un projectId natif actif est obligatoire.".to_owned());
    }
    let project = database
        .list_projects()?
        .into_iter()
        .find(|project| project.project_id == project_id)
        .ok_or_else(|| format!("Le projectId natif {project_id} n’existe pas."))?;
    let preflight = draft.preflight();
    if !preflight.ready {
        return Err(format!(
            "Le précontrôle bloque l’export : {}",
            preflight.blockers.join(" ")
        ));
    }
    let project_key = format!("{:x}", sha2::Sha256::digest(project_id.as_bytes()));
    let operation_id = format!("quiz-video-{}", uuid::Uuid::new_v4());
    let result_dir = local_app_data
        .join("TrackContent")
        .join("Desktop")
        .join("artifacts")
        .join("quiz-video")
        .join(&project_key[..24])
        .join(&operation_id);
    std::fs::create_dir_all(&result_dir)
        .map_err(|error| format!("Impossible de créer le dossier des résultats : {error}"))?;
    let manifest = serde_json::to_string_pretty(&draft.manifest())
        .map_err(|error| format!("Manifeste invalide : {error}"))?;
    let prompt = draft.prompt();
    let outputs = [
        (
            "manifest.json",
            "manifest",
            "application/json",
            manifest.as_bytes(),
        ),
        ("prompt.txt", "prompt", "text/plain", prompt.as_bytes()),
    ];
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or_default();
    let mut artifacts = Vec::new();
    let mut result_refs = Vec::new();
    for (name, kind, mime_type, bytes) in outputs {
        let path = result_dir.join(name);
        std::fs::OpenOptions::new().write(true).create_new(true).open(&path)
            .and_then(|mut file| std::io::Write::write_all(&mut file, bytes))
            .map_err(|error| format!("Écriture de {} impossible; les sorties déjà écrites restent conservées : {error}", path.display()))?;
        let sha256 = format!("{:x}", sha2::Sha256::digest(bytes));
        artifacts.push(ArtifactRecord {
            artifact_id: format!("{operation_id}-{kind}"), project_id: project_id.to_owned(), tool_id: "quiz-video".to_owned(),
            kind: kind.to_owned(), name: name.to_owned(), mime_type: mime_type.to_owned(), storage_ref: path.display().to_string(),
            sha256: sha256.clone(), prompt: (kind == "prompt").then(|| prompt.clone()),
            metadata: json!({"operationId": operation_id, "templateId": draft.template_id, "countryId": draft.country_id, "durationSeconds": draft.duration_seconds}),
            created_at_ms: now_ms, updated_at_ms: now_ms,
        });
        result_refs
            .push(json!({"name": name, "path": path.display().to_string(), "sha256": sha256}));
    }
    let operation = OperationRecord {
        operation_id,
        project_id: project_id.to_owned(),
        draft_id: project.draft_id,
        tool_id: "quiz-video".to_owned(),
        status: "completed".to_owned(),
        settings: json!({"templateId": draft.template_id, "countryId": draft.country_id, "durationSeconds": draft.duration_seconds}),
        inputs: json!({"title": draft.title, "question": draft.question, "options": draft.options, "correctIndex": draft.correct_index}),
        outputs: json!({"keyframeCount": KEYFRAMES.len(), "artifacts": result_refs}),
        error: None,
        created_at_ms: now_ms,
        started_at_ms: None,
        completed_at_ms: Some(now_ms),
        duration_ms: None,
    };
    database.save_operation_and_artifacts(&operation, &artifacts)
        .map_err(|error| format!("Les fichiers sont conservés dans {}, mais l’enregistrement SQLite a échoué : {error}", result_dir.display()))?;
    Ok(SavedOutputs {
        operation,
        artifacts,
        result_dir,
    })
}

fn iso_timestamp_now() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    format!("{}", now.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposes_three_country_presets_and_three_templates() {
        assert_eq!(COUNTRIES.len(), 3);
        assert_eq!(TEMPLATES.len(), 3);
        assert_eq!(KEYFRAMES.len(), 9);
        assert!(Draft::default().preflight().ready);
    }

    #[test]
    fn preflight_rejects_missing_answer_and_reports_short_duration() {
        let mut draft = Draft::default();
        draft.correct_index = 4;
        draft.duration_seconds = 5;
        let result = draft.preflight();
        assert!(!result.ready);
        assert!(
            result
                .blockers
                .iter()
                .any(|item| item.contains("réponse correcte"))
        );
        assert!(
            result
                .warnings
                .iter()
                .any(|item| item.contains("très courte"))
        );
    }

    #[test]
    fn manifest_keeps_three_neutral_options_and_one_delayed_answer() {
        let draft = Draft::for_country("senegal");
        let manifest = draft.manifest();
        assert_eq!(manifest["format"], "9:16");
        assert_eq!(manifest["fps"], FPS);
        assert_eq!(manifest["options"].as_array().unwrap().len(), 3);
        assert_eq!(manifest["options"][0]["correct"], true);
        assert!(draft.prompt().contains("révélation différée"));
    }

    #[test]
    fn verifies_and_registers_the_rendered_quiz_receipt() {
        let root = std::env::temp_dir().join(format!(
            "track-content-quiz-render-{}",
            uuid::Uuid::new_v4()
        ));
        let data_root = root.join("TrackContent").join("Desktop");
        let mut database = Database::open_at(&root).unwrap();
        database.connection.execute(
            "INSERT INTO projects(project_id,title,created_at_ms,updated_at_ms) VALUES('project-quiz','Quiz',1,1)", [],
        ).unwrap();
        let project_key = format!("{:x}", sha2::Sha256::digest(b"project-quiz"));
        let output_dir = data_root
            .join("artifacts")
            .join("quiz-video-renders")
            .join(&project_key[..24]);
        std::fs::create_dir_all(&output_dir).unwrap();
        let file_path = output_dir.join("quiz-video-12345678.mp4");
        let bytes = b"verified-quiz-render";
        std::fs::write(&file_path, bytes).unwrap();
        let sha256 = format!("{:x}", sha2::Sha256::digest(bytes));
        let receipt = json!({
            "format": "track-content-quiz-video-render", "schemaVersion": 1, "projectId": "project-quiz",
            "renderId": "quiz-video-12345678-abcdef12", "quality": "preview", "fileName": "quiz-9s-preview.mp4",
            "filePath": file_path.display().to_string(), "mimeType": "video/mp4", "size": bytes.len(),
            "width": 540, "height": 960, "durationSeconds": 9, "sha256": sha256,
            "durationMs": 4000, "templateId": "africa-flags-mosaic", "countryId": "ghana"
        });
        save_rendered_artifact_with_database(
            &mut database,
            &root,
            "project-quiz",
            "agent-run-abc",
            &receipt,
            Some(1000),
            Some(5000),
        )
        .unwrap();
        let operations = database.list_operations("project-quiz").unwrap();
        let artifacts = database.list_artifacts("project-quiz").unwrap();
        assert_eq!(operations.len(), 1);
        assert_eq!(operations[0].duration_ms, Some(4000));
        assert_eq!(artifacts.len(), 1);
        assert_eq!(artifacts[0].sha256, sha256);
        drop(database);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn renderer_request_is_closed_versioned_and_keeps_the_selected_template() {
        let mut draft = Draft::for_country("senegal");
        draft.set_template("africa-flags-scanner");
        let request = renderer_request("project-42", &draft);
        assert_eq!(request["schemaVersion"], 1);
        assert_eq!(request["projectId"], "project-42");
        assert_eq!(request["draft"]["countryId"], "senegal");
        assert_eq!(request["template"]["id"], "africa-flags-scanner");
        assert_eq!(request["template"]["animationVariant"], "scanner-reveal");
        assert_eq!(request["draft"]["options"].as_array().unwrap().len(), 3);
        assert_eq!(request.as_object().unwrap().len(), 4);
    }
}
