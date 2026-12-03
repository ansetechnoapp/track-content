//! Native review and export of a speech analysis produced by the existing
//! Track Content analysis engine. This module does not perform inference or
//! mutate a CapCut project; those adapters remain separate work.

use crate::storage::{ArtifactRecord, Database, OperationRecord};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub const REQUEST_FORMAT: &str = "track-content-speech-review-request-v1";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    Remove,
    Keep,
}

impl Default for Decision {
    fn default() -> Self {
        Self::Remove
    }
}

impl Decision {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Remove => "retirer",
            Self::Keep => "conserver",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "kebab-case")]
pub enum VisualContext {
    HumanVisible,
    NonHumanVisible,
    #[default]
    Unknown,
}

impl VisualContext {
    pub fn label(&self) -> &'static str {
        match self {
            Self::HumanVisible => "humain visible",
            Self::NonHumanVisible => "aucun humain détecté",
            Self::Unknown => "contexte inconnu",
        }
    }

    fn separation_category(&self) -> Option<&'static str> {
        match self {
            Self::HumanVisible => Some("speech-human"),
            Self::NonHumanVisible => Some("speech-non-human"),
            Self::Unknown => None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewSegment {
    pub segment_id: String,
    pub start_seconds: f64,
    pub end_seconds: f64,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub confidence: Option<f64>,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub sources: Vec<String>,
    #[serde(default)]
    pub visual_context: VisualContext,
    #[serde(default)]
    pub decision: Decision,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SeparationRange {
    pub start: f64,
    pub end: f64,
    pub category: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewRequest {
    pub format: String,
    pub schema_version: u32,
    pub project_id: String,
    pub draft_id: String,
    pub expected_revision: i64,
    pub source_path: String,
    #[serde(default)]
    pub analysis_version: String,
    #[serde(default)]
    pub source_media_id: Option<String>,
    #[serde(default)]
    pub source_sha256: Option<String>,
    pub duration_seconds: f64,
    pub sensitivity: String,
    pub keep_ambiguous: bool,
    pub merge_short_gaps: bool,
    pub segments: Vec<ReviewSegment>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Preflight {
    pub ready: bool,
    pub blockers: Vec<String>,
    pub warnings: Vec<String>,
    pub remove_count: usize,
    pub keep_count: usize,
    pub removed_duration_seconds: f64,
}

pub struct SavedReview {
    pub operation: OperationRecord,
    pub artifacts: Vec<ArtifactRecord>,
    pub result_dir: PathBuf,
}

impl ReviewRequest {
    #[cfg(test)]
    pub fn from_analysis_json(
        input: &Value,
        project_id: &str,
        draft_id: &str,
        expected_revision: i64,
        source_path: &str,
    ) -> Result<Self, String> {
        let analysis = input.get("analysis").unwrap_or(input);
        let duration = analysis
            .get("duration")
            .and_then(Value::as_f64)
            .ok_or_else(|| "Le rapport n’a pas de durée d’analyse valide.".to_owned())?;
        let rows = analysis
            .get("segments")
            .and_then(Value::as_array)
            .ok_or_else(|| "Le rapport d’analyse ne contient aucun tableau segments.".to_owned())?;
        if rows.len() > 5000 {
            return Err("Le rapport contient plus de 5 000 segments.".to_owned());
        }
        let segments = rows
            .iter()
            .enumerate()
            .map(|(index, row)| {
                let number = |key: &str| row.get(key).and_then(Value::as_f64);
                let start_seconds = number("start")
                    .ok_or_else(|| format!("Le segment {} n’a pas de début valide.", index + 1))?;
                let end_seconds = number("end")
                    .ok_or_else(|| format!("Le segment {} n’a pas de fin valide.", index + 1))?;
                let sources = row
                    .get("sources")
                    .and_then(Value::as_array)
                    .map(|values| {
                        values
                            .iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();
                Ok(ReviewSegment {
                    segment_id: row
                        .get("segmentId")
                        .or_else(|| row.get("id"))
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                        .filter(|id| !id.trim().is_empty())
                        .unwrap_or_else(|| format!("segment-{}", index + 1)),
                    start_seconds,
                    end_seconds,
                    text: row
                        .get("text")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                    confidence: number("confidence"),
                    reason: row
                        .get("reason")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                    sources,
                    visual_context: match row.get("visualContext").and_then(Value::as_str) {
                        Some("human-visible") => VisualContext::HumanVisible,
                        Some("non-human-visible") => VisualContext::NonHumanVisible,
                        _ => VisualContext::Unknown,
                    },
                    decision: match row
                        .get("review")
                        .or_else(|| row.get("decision"))
                        .and_then(Value::as_str)
                    {
                        Some("keep" | "conserver") => Decision::Keep,
                        _ => Decision::Remove,
                    },
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let inherited_path = input
            .get("state")
            .and_then(|state| state.get("sourcePath"))
            .or_else(|| input.get("sourcePath"))
            .and_then(Value::as_str)
            .unwrap_or_default();
        let chosen_source = if source_path.trim().is_empty() {
            inherited_path
        } else {
            source_path
        };
        let source_sha256 = analysis
            .get("sourceHash")
            .or_else(|| analysis.get("source_sha256"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        let analysis_version = analysis
            .get("analysisVersion")
            .or_else(|| analysis.get("analysis_version"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let sensitivity = analysis
            .get("sensitivity")
            .or_else(|| {
                input
                    .get("state")
                    .and_then(|state| state.get("sensitivity"))
            })
            .or_else(|| {
                input
                    .get("settings")
                    .and_then(|settings| settings.get("sensitivity"))
            })
            .and_then(Value::as_str)
            .unwrap_or("normal")
            .to_owned();
        let keep_ambiguous = input
            .get("state")
            .and_then(|state| state.get("keepAmbiguous"))
            .or_else(|| input.get("keepAmbiguous"))
            .or_else(|| {
                input
                    .get("settings")
                    .and_then(|settings| settings.get("keepAmbiguous"))
            })
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let merge_short_gaps = input
            .get("state")
            .and_then(|state| state.get("mergeShortGaps"))
            .or_else(|| input.get("mergeShortGaps"))
            .or_else(|| {
                input
                    .get("settings")
                    .and_then(|settings| settings.get("mergeShortGaps"))
            })
            .and_then(Value::as_bool)
            .unwrap_or(true);
        Ok(Self {
            format: REQUEST_FORMAT.to_owned(),
            schema_version: 1,
            project_id: project_id.to_owned(),
            draft_id: draft_id.to_owned(),
            expected_revision,
            source_path: chosen_source.to_owned(),
            analysis_version,
            source_media_id: analysis
                .get("sourceMediaId")
                .and_then(Value::as_str)
                .map(str::to_owned),
            source_sha256,
            duration_seconds: duration,
            sensitivity,
            keep_ambiguous,
            merge_short_gaps,
            segments,
        })
    }

    pub fn preflight(&self) -> Preflight {
        let mut blockers = Vec::new();
        let mut warnings = Vec::new();
        if self.format != REQUEST_FORMAT || self.schema_version != 1 {
            blockers.push(
                "Le format de demande doit être track-content-speech-review-request-v1, version 1."
                    .to_owned(),
            );
        }
        if self.project_id.trim().is_empty()
            || self.project_id == "desktop-global"
            || self.project_id.len() > 150
        {
            blockers.push(
                "Un projectId natif explicite de 150 caractères maximum est obligatoire."
                    .to_owned(),
            );
        }
        if self.draft_id.trim().is_empty() || self.draft_id.len() > 200 {
            blockers.push(
                "Un draftId CapCut lié au projet, limité à 200 caractères, est obligatoire."
                    .to_owned(),
            );
        }
        if self.expected_revision < 1 {
            blockers.push("La révision attendue doit être positive.".to_owned());
        }
        if !self.duration_seconds.is_finite()
            || self.duration_seconds <= 0.0
            || self.duration_seconds > 86_400.0
        {
            blockers.push(
                "La durée de la source doit être comprise entre 0 et 86 400 secondes.".to_owned(),
            );
        }
        if !matches!(self.sensitivity.as_str(), "prudent" | "normal" | "agressif") {
            blockers.push("La sensibilité doit être prudent, normal ou agressif.".to_owned());
        }
        let source = Path::new(&self.source_path);
        if self.source_path.trim().is_empty()
            || self.source_path.len() > 32_768
            || !source.is_file()
        {
            blockers.push("Le fichier vidéo source doit exister, rester accessible et son chemin ne pas dépasser 32 768 caractères.".to_owned());
        }
        if let Some(hash) = &self.source_sha256 {
            if hash.len() != 64 || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                blockers.push("L’empreinte source SHA-256 n’est pas valide.".to_owned());
            }
        } else {
            warnings.push("Le rapport ne fournit pas d’empreinte source; le fichier sélectionné ne peut pas être comparé à la source analysée.".to_owned());
        }
        if self.segments.len() > 5000 {
            blockers.push("La revue dépasse la limite de 5 000 segments.".to_owned());
        }
        let mut ids = std::collections::BTreeSet::new();
        let mut previous_end = 0.0;
        let mut remove_count = 0;
        let mut keep_count = 0;
        let mut removed_duration_seconds = 0.0;
        for (index, segment) in self.segments.iter().enumerate() {
            if segment.segment_id.trim().is_empty()
                || segment.segment_id.len() > 200
                || !ids.insert(segment.segment_id.as_str())
            {
                blockers.push(format!(
                    "L’identifiant du segment {} est vide ou dupliqué.",
                    index + 1
                ));
            }
            if !segment.start_seconds.is_finite()
                || !segment.end_seconds.is_finite()
                || segment.start_seconds < 0.0
                || segment.end_seconds <= segment.start_seconds
                || segment.end_seconds > self.duration_seconds + 0.001
            {
                blockers.push(format!(
                    "Les bornes du segment {} doivent rester dans la durée source.",
                    index + 1
                ));
            }
            if index > 0 && segment.start_seconds < previous_end - 0.001 {
                blockers.push(format!(
                    "Le segment {} chevauche le précédent; corrigez la timeline avant export.",
                    index + 1
                ));
            }
            previous_end = segment.end_seconds;
            if segment.text.chars().count() > 2000 {
                blockers.push(format!(
                    "Le texte du segment {} dépasse 2 000 caractères.",
                    index + 1
                ));
            }
            if segment.reason.chars().count() > 1000
                || segment
                    .sources
                    .iter()
                    .any(|source| source.chars().count() > 100)
            {
                blockers.push(format!(
                    "Le motif ou une source du segment {} dépasse sa limite de caractères.",
                    index + 1
                ));
            }
            if segment.confidence.is_some_and(|confidence| {
                !confidence.is_finite() || !(0.0..=1.0).contains(&confidence)
            }) {
                blockers.push(format!(
                    "La confiance du segment {} doit être comprise entre 0 et 1.",
                    index + 1
                ));
            }
            if segment.confidence.is_none() {
                warnings.push(format!(
                    "Le segment {} n’a pas de score de confiance; vérifiez-le manuellement.",
                    index + 1
                ));
            }
            match segment.decision {
                Decision::Remove => {
                    remove_count += 1;
                    removed_duration_seconds +=
                        (segment.end_seconds - segment.start_seconds).max(0.0);
                }
                Decision::Keep => keep_count += 1,
            }
        }
        Preflight {
            ready: blockers.is_empty(),
            blockers,
            warnings,
            remove_count,
            keep_count,
            removed_duration_seconds,
        }
    }

    /// Build only the explicitly reviewed speech ranges. CapCut's separate
    /// adapter places every other interval in its RESTE category.
    pub fn separation_ranges(&self) -> Result<Vec<SeparationRange>, String> {
        let preflight = self.preflight();
        if !preflight.ready {
            return Err(format!(
                "La séparation est bloquée par la revue : {}",
                preflight.blockers.join(" ")
            ));
        }
        if preflight.remove_count == 0 {
            return Err("Aucune plage parlée n’est marquée pour la séparation.".to_owned());
        }
        let mut ranges = Vec::with_capacity(preflight.remove_count);
        for segment in self
            .segments
            .iter()
            .filter(|segment| segment.decision == Decision::Remove)
        {
            let category = segment.visual_context.separation_category().ok_or_else(|| {
                format!("Le segment {} n’a pas de contexte visuel confirmé; relancez l’analyse visuelle ou corrigez la revue.", segment.segment_id)
            })?;
            ranges.push(SeparationRange {
                start: segment.start_seconds,
                end: segment.end_seconds,
                category: category.to_owned(),
            });
        }
        Ok(ranges)
    }

    pub fn report(&self) -> Value {
        let preflight = self.preflight();
        let removal_ranges = self.segments.iter().filter(|segment| segment.decision == Decision::Remove)
            .map(|segment| json!({"segment_id":segment.segment_id,"start_seconds":segment.start_seconds,"end_seconds":segment.end_seconds,"text":segment.text,"reason":segment.reason,"sources":segment.sources}))
            .collect::<Vec<_>>();
        json!({"format":"track-content-speech-reviewed-report-v1","schema_version":1,
            "project_id":self.project_id,"draft_id":self.draft_id,"expected_revision":self.expected_revision,
            "source_path":self.source_path,"analysis_version":self.analysis_version,"source_media_id":self.source_media_id,"source_sha256":self.source_sha256,"duration_seconds":self.duration_seconds,
            "settings":{"sensitivity":self.sensitivity,"keep_ambiguous":self.keep_ambiguous,"merge_short_gaps":self.merge_short_gaps},
            "preflight":preflight,"segments":self.segments,"removal_ranges":removal_ranges,
            "capcut_write_performed":false})
    }

    pub fn markdown(&self) -> String {
        let preflight = self.preflight();
        let mut output = format!(
            "# Revue des segments parlés\n\n- projectId : `{}`\n- draftId : `{}`\n- Source : `{}`\n- Durée : {:.3} s\n- Segments à retirer : {}\n- Segments conservés : {}\n- Durée retirée préparée : {:.3} s\n\n> Ce rapport prépare la décision; il n’écrit pas dans CapCut.\n\n| Début (s) | Fin (s) | Décision | Contexte visuel | Confiance | Texte | Motif |\n|---:|---:|---|---|---:|---|---|\n",
            self.project_id,
            self.draft_id,
            self.source_path,
            self.duration_seconds,
            preflight.remove_count,
            preflight.keep_count,
            preflight.removed_duration_seconds
        );
        for segment in &self.segments {
            let confidence = segment
                .confidence
                .map(|value| format!("{value:.3}"))
                .unwrap_or_else(|| "—".to_owned());
            output.push_str(&format!(
                "| {:.3} | {:.3} | {} | {} | {} | {} | {} |\n",
                segment.start_seconds,
                segment.end_seconds,
                segment.decision.label(),
                segment.visual_context.label(),
                confidence,
                markdown_cell(&segment.text),
                markdown_cell(&segment.reason)
            ));
        }
        output
    }
}

fn markdown_cell(value: &str) -> String {
    value.replace('|', "\\|").replace('\n', " ")
}

pub fn read_request(path: &str) -> Result<ReviewRequest, String> {
    let bytes = std::fs::read(path)
        .map_err(|error| format!("Impossible de lire la demande speech : {error}"))?;
    if bytes.len() > 8 * 1024 * 1024 {
        return Err("La demande speech dépasse 8 Mio.".to_owned());
    }
    let request: ReviewRequest = serde_json::from_slice(&bytes)
        .map_err(|error| format!("Demande speech JSON invalide : {error}"))?;
    if request.format != REQUEST_FORMAT || request.schema_version != 1 {
        return Err("Format/version de demande speech inconnu.".to_owned());
    }
    Ok(request)
}

pub fn validate_link(request: &ReviewRequest, database: &Database) -> Result<String, String> {
    let project = database
        .list_projects()?
        .into_iter()
        .find(|project| project.project_id == request.project_id)
        .ok_or_else(|| format!("Le projectId natif {} n’existe pas.", request.project_id))?;
    if project.draft_id.as_deref() != Some(request.draft_id.as_str()) {
        return Err(
            "Le draftId demandé ne correspond pas à la liaison CapCut persistante de ce projectId."
                .to_owned(),
        );
    }
    let (revision, _) = database.load_project_revision(&request.project_id)?;
    if revision != request.expected_revision {
        return Err(format!(
            "La révision du projet est passée de {} à {}; rechargez le contexte avant export.",
            request.expected_revision, revision
        ));
    }
    Ok(project.title)
}

pub fn save_outputs(request: &ReviewRequest) -> Result<SavedReview, String> {
    let local_app_data = crate::desktop_data::local_root_os()
        .map(PathBuf::from)
        .ok_or_else(|| {
            "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); les résultats Desktop ne peuvent pas être enregistrés."
                .to_owned()
        })?;
    let mut database = Database::open()?;
    let project_title = validate_link(request, &database)?;
    let preflight = request.preflight();
    if !preflight.ready {
        return Err(format!(
            "Le précontrôle bloque l’export : {}",
            preflight.blockers.join(" ")
        ));
    }
    verify_source(request)?;
    let project_key = format!("{:x}", Sha256::digest(request.project_id.as_bytes()));
    let operation_id = format!("speech-review-{}", uuid::Uuid::new_v4());
    let result_dir = local_app_data
        .join("TrackContent")
        .join("Desktop")
        .join("artifacts")
        .join("speech")
        .join(&project_key[..24])
        .join(&operation_id);
    std::fs::create_dir_all(&result_dir)
        .map_err(|error| format!("Impossible de créer le dossier des résultats : {error}"))?;
    let report = serde_json::to_string_pretty(&request.report())
        .map_err(|error| format!("Rapport de revue invalide : {error}"))?;
    let markdown = request.markdown();
    let outputs = [
        (
            "review-report.json",
            "report",
            "application/json",
            report.as_bytes(),
        ),
        (
            "review-report.md",
            "review",
            "text/markdown",
            markdown.as_bytes(),
        ),
    ];
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or_default();
    let mut artifacts = Vec::new();
    let mut result_refs = Vec::new();
    for (name, kind, mime_type, bytes) in outputs {
        let path = result_dir.join(name);
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|error| format!("Écriture de {} impossible : {error}", path.display()))?;
        std::io::Write::write_all(&mut file, bytes)
            .and_then(|_| file.sync_all())
            .map_err(|error| {
                format!(
                    "Écriture complète de {} impossible : {error}",
                    path.display()
                )
            })?;
        let sha256 = format!("{:x}", Sha256::digest(bytes));
        artifacts.push(ArtifactRecord { artifact_id: format!("{operation_id}-{kind}"), project_id: request.project_id.clone(), tool_id: "speech".to_owned(),
            kind: kind.to_owned(), name: name.to_owned(), mime_type: mime_type.to_owned(), storage_ref: path.display().to_string(), sha256: sha256.clone(), prompt: None,
            metadata: json!({"operationId":operation_id,"draftId":request.draft_id,"expectedRevision":request.expected_revision,"segmentCount":request.segments.len()}),
            created_at_ms: now_ms, updated_at_ms: now_ms });
        result_refs.push(json!({"name":name,"path":path.display().to_string(),"sha256":sha256}));
    }
    let operation = OperationRecord {
        operation_id,
        project_id: request.project_id.clone(),
        draft_id: Some(request.draft_id.clone()),
        tool_id: "speech".to_owned(),
        status: "completed".to_owned(),
        settings: json!({"sensitivity":request.sensitivity,"keepAmbiguous":request.keep_ambiguous,"mergeShortGaps":request.merge_short_gaps}),
        inputs: json!({"sourcePath":request.source_path,"sourceSha256":request.source_sha256,"durationSeconds":request.duration_seconds,"projectTitle":project_title}),
        outputs: json!({"removeCount":preflight.remove_count,"keepCount":preflight.keep_count,"removedDurationSeconds":preflight.removed_duration_seconds,"artifacts":result_refs,"capcutWritePerformed":false}),
        error: None,
        created_at_ms: now_ms,
        started_at_ms: None,
        completed_at_ms: Some(now_ms),
        duration_ms: None,
    };
    database.save_operation_and_artifacts(&operation, &artifacts)
        .map_err(|error| format!("Les fichiers sont conservés dans {}, mais l’enregistrement SQLite a échoué : {error}", result_dir.display()))?;
    Ok(SavedReview {
        operation,
        artifacts,
        result_dir,
    })
}

pub fn verify_source(request: &ReviewRequest) -> Result<(), String> {
    if let Some(expected_hash) = &request.source_sha256 {
        let actual_hash = hash_file(Path::new(&request.source_path))?;
        if !actual_hash.eq_ignore_ascii_case(expected_hash) {
            return Err("L’empreinte de la vidéo ne correspond plus à celle du rapport d’analyse; aucun résultat n’a été enregistré.".to_owned());
        }
    }
    Ok(())
}

fn hash_file(path: &Path) -> Result<String, String> {
    use std::io::Read;
    let mut file = std::fs::File::open(path).map_err(|error| {
        format!("Impossible d’ouvrir la source pour vérifier son empreinte : {error}")
    })?;
    let mut digest = Sha256::new();
    let mut buffer = vec![0_u8; 1024 * 1024];
    loop {
        let read = file.read(&mut buffer).map_err(|error| {
            format!("Lecture de la source interrompue pendant la vérification SHA-256 : {error}")
        })?;
        if read == 0 {
            break;
        }
        digest.update(&buffer[..read]);
    }
    Ok(format!("{:x}", digest.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn source_file() -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("track-content-speech-{}.mp4", uuid::Uuid::new_v4()));
        std::fs::write(&path, b"source").unwrap();
        path
    }

    #[test]
    fn imports_analysis_envelope_and_preserves_reviewable_fields() {
        let path = source_file();
        let value = json!({"state":{"sourcePath":path},"analysis":{"duration":8.0,"sourceHash":"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef","segments":[{"start":1.0,"end":2.0,"text":"Bonjour","confidence":0.9,"reason":"parole confirmée","sources":["speech"],"visualContext":"human-visible"}]}});
        let request =
            ReviewRequest::from_analysis_json(&value, "project-1", "draft-1", 2, "").unwrap();
        assert_eq!(request.segments.len(), 1);
        assert_eq!(request.segments[0].text, "Bonjour");
        assert_eq!(request.segments[0].decision, Decision::Remove);
        assert_eq!(
            request.segments[0].visual_context,
            VisualContext::HumanVisible
        );
        let ranges = request.separation_ranges().unwrap();
        assert_eq!(
            ranges,
            vec![SeparationRange {
                start: 1.0,
                end: 2.0,
                category: "speech-human".to_owned(),
            }]
        );
        assert_eq!(
            serde_json::to_value(ranges).unwrap(),
            json!([{
                "start": 1.0, "end": 2.0, "category": "speech-human"
            }])
        );
        assert!(request.preflight().ready);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn separation_plan_requires_visual_context_only_for_removed_segments() {
        let path = source_file();
        let value = json!({"duration":8.0,"segments":[
            {"start":1.0,"end":2.0,"text":"Bonjour","visualContext":"non-human-visible"},
            {"start":3.0,"end":4.0,"text":"À garder","visualContext":"unknown","review":"keep"}
        ]});
        let mut request = ReviewRequest::from_analysis_json(
            &value,
            "project-1",
            "draft-1",
            2,
            path.to_str().unwrap(),
        )
        .unwrap();
        assert_eq!(
            request.separation_ranges().unwrap()[0].category,
            "speech-non-human"
        );
        request.segments[0].visual_context = VisualContext::Unknown;
        assert!(
            request
                .separation_ranges()
                .unwrap_err()
                .contains("contexte visuel confirmé")
        );
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn preflight_rejects_overlapping_ranges_and_bad_confidence() {
        let path = source_file();
        let value = json!({"duration":8.0,"segments":[{"start":1.0,"end":3.0,"text":"A","confidence":0.5},{"start":2.5,"end":4.0,"text":"B","confidence":1.5}]});
        let request = ReviewRequest::from_analysis_json(
            &value,
            "project-1",
            "draft-1",
            2,
            path.to_str().unwrap(),
        )
        .unwrap();
        let preflight = request.preflight();
        assert!(!preflight.ready);
        assert!(
            preflight
                .blockers
                .iter()
                .any(|blocker| blocker.contains("chevauche"))
        );
        assert!(
            preflight
                .blockers
                .iter()
                .any(|blocker| blocker.contains("confiance"))
        );
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn report_never_claims_it_changed_capcut() {
        let path = source_file();
        let value = json!({"duration":8.0,"segments":[{"start":1.0,"end":2.0,"text":"Bonjour"}]});
        let request = ReviewRequest::from_analysis_json(
            &value,
            "project-1",
            "draft-1",
            2,
            path.to_str().unwrap(),
        )
        .unwrap();
        assert_eq!(request.report()["capcut_write_performed"], false);
        assert_eq!(request.preflight().remove_count, 1);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn source_hash_mismatch_blocks_review_export() {
        let path = source_file();
        let value = json!({"duration":8.0,"sourceHash":"0000000000000000000000000000000000000000000000000000000000000000","segments":[{"start":1.0,"end":2.0,"text":"Bonjour"}]});
        let request = ReviewRequest::from_analysis_json(
            &value,
            "project-1",
            "draft-1",
            2,
            path.to_str().unwrap(),
        )
        .unwrap();
        assert!(verify_source(&request).unwrap_err().contains("empreinte"));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn analysis_import_preserves_the_selected_capcut_source_and_settings() {
        let path = source_file();
        let value = json!({
            "sourcePath": path,
            "settings": {"sensitivity": "agressif", "keepAmbiguous": false, "mergeShortGaps": false},
            "analysis": {"duration": 8.0, "sourceMediaId": "media-7", "segments": [{"start": 1.0, "end": 2.0, "text": "Bonjour", "review": "keep"}]}
        });
        let request =
            ReviewRequest::from_analysis_json(&value, "project-1", "draft-1", 2, "").unwrap();
        assert_eq!(request.source_media_id.as_deref(), Some("media-7"));
        assert_eq!(request.sensitivity, "agressif");
        assert!(!request.keep_ambiguous);
        assert!(!request.merge_short_gaps);
        assert_eq!(request.segments[0].decision, Decision::Keep);
        std::fs::remove_file(path).unwrap();
    }
}
