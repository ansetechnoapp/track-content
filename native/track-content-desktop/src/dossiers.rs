//! Native access to allowlisted project dossier documents.
//! Only users.md is writable, with an optimistic SHA-256 check before replace.

use crate::storage::Database;
use crate::storage::{ArtifactRecord, NativeProjectSummary, OperationRecord};
use rusqlite::OptionalExtension;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use uuid::Uuid;

const DOCUMENT_NAMES: &[&str] = &["Info.md", "plan.md", "Prompts.md", "users.md"];
const MAX_USER_NOTES_BYTES: usize = 100_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DossierSummary {
    pub folder_id: String,
    pub title: String,
    pub content_type: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DossierPromptFile {
    pub file_name: String,
    pub title: String,
    pub content: String,
    pub is_scene: bool,
}

#[derive(Clone, Debug)]
pub struct DossierRevision {
    pub source_fingerprint: String,
    pub documents: BTreeMap<String, String>,
    pub prompt_files: Vec<DossierPromptFile>,
}

#[derive(Clone, Debug)]
pub struct DossierView {
    pub summary: DossierSummary,
    pub documents: BTreeMap<String, String>,
    pub prompt_files: Vec<DossierPromptFile>,
    pub revisions: Vec<DossierRevision>,
    pub users_sha256: String,
}

impl DossierView {
    pub fn has_document(&self, document: &str) -> bool {
        match document.strip_prefix("prompt:") {
            Some(name) => self.prompt_files.iter().any(|file| file.file_name == name),
            None => self.documents.contains_key(document),
        }
    }
}

#[derive(Clone, Debug)]
pub struct DossierImportPreview {
    pub source_path: String,
    pub source_fingerprint: String,
    pub project_count: usize,
    pub file_count: usize,
    pub artifact_count: usize,
    pub legacy_artifact_count: usize,
    pub legacy_execution_count: usize,
    pub unlinked_history_count: usize,
    pub bytes: u64,
    pub new_projects: usize,
    pub divergent_projects: usize,
    pub already_imported: bool,
}

#[derive(Clone, Debug)]
pub struct DossierImportReport {
    pub source_fingerprint: String,
    pub projects_added: usize,
    pub files_added: usize,
    pub artifact_count: usize,
    pub legacy_artifact_count: usize,
    pub legacy_execution_count: usize,
    pub unlinked_history_count: usize,
    pub divergent_projects_preserved: usize,
    pub already_imported: bool,
    pub index_cleanup_warning: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DossierImportProgress {
    pub phase: String,
    pub completed_bytes: u64,
    pub total_bytes: u64,
    pub files_completed: usize,
    pub total_files: usize,
    pub current_file: String,
}

#[derive(Debug)]
pub struct DossierImportControl {
    cancelled: AtomicBool,
    progress: Mutex<DossierImportProgress>,
    #[cfg(test)]
    cancel_after_copy_bytes: std::sync::atomic::AtomicU64,
}

impl Default for DossierImportControl {
    fn default() -> Self {
        Self {
            cancelled: AtomicBool::new(false),
            progress: Mutex::new(DossierImportProgress::default()),
            #[cfg(test)]
            cancel_after_copy_bytes: std::sync::atomic::AtomicU64::new(u64::MAX),
        }
    }
}

impl DossierImportControl {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn request_cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }

    pub fn cancellation_requested(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }

    pub fn progress(&self) -> DossierImportProgress {
        self.progress
            .lock()
            .map(|progress| progress.clone())
            .unwrap_or_default()
    }

    fn check_cancelled(&self) -> Result<(), String> {
        if self.cancellation_requested() {
            Err("Import annulé par l’utilisateur.".to_owned())
        } else {
            Ok(())
        }
    }

    fn set_phase(&self, phase: &str) {
        if let Ok(mut progress) = self.progress.lock() {
            progress.phase = phase.to_owned();
        }
    }

    fn set_current_file(&self, path: &Path) {
        if let Ok(mut progress) = self.progress.lock() {
            progress.current_file = path.to_string_lossy().into_owned();
        }
    }

    fn configure_copy(&self, total_bytes: u64, total_files: usize) {
        if let Ok(mut progress) = self.progress.lock() {
            *progress = DossierImportProgress {
                phase: "Copie des fichiers vérifiés".to_owned(),
                total_bytes,
                total_files,
                ..DossierImportProgress::default()
            };
        }
    }

    fn advance_bytes(&self, bytes: u64) {
        if let Ok(mut progress) = self.progress.lock() {
            progress.completed_bytes = progress.completed_bytes.saturating_add(bytes);
            #[cfg(test)]
            if progress.phase == "Copie des fichiers vérifiés"
                && progress.completed_bytes >= self.cancel_after_copy_bytes.load(Ordering::Acquire)
            {
                self.cancelled.store(true, Ordering::Release);
            }
        }
    }

    fn finish_file(&self) {
        if let Ok(mut progress) = self.progress.lock() {
            progress.files_completed = progress
                .files_completed
                .saturating_add(1)
                .min(progress.total_files);
            progress.current_file.clear();
        }
    }

    fn finish(&self) {
        if let Ok(mut progress) = self.progress.lock() {
            progress.phase = "Import terminé".to_owned();
            progress.completed_bytes = progress.total_bytes;
            progress.files_completed = progress.total_files;
            progress.current_file.clear();
        }
    }

    #[cfg(test)]
    fn cancel_after_copy_bytes(&self, bytes: u64) {
        self.cancel_after_copy_bytes.store(bytes, Ordering::Release);
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DossierCreatePreview {
    pub folder_id: String,
    pub project_id: String,
    pub title: String,
    pub draft_id: String,
    pub existing_dossier_count: usize,
    pub registry_fingerprint: String,
    pub index_fingerprint: String,
    pub native_index_exists: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DossierCreateReport {
    pub folder_id: String,
    pub project_id: String,
    pub title: String,
    pub draft_id: String,
    pub index_path: String,
    pub operation_id: String,
    pub approved_at_ms: i64,
    pub index_cleanup_warning: Option<String>,
}

#[derive(Clone, Debug)]
struct ImportFile {
    relative_path: PathBuf,
    content: Vec<u8>,
}

#[derive(Clone, Debug)]
struct ImportArtifact {
    folder_id: String,
    project_id: String,
    project_title: String,
    source_draft_id: String,
    relative_path: PathBuf,
    source_path: PathBuf,
    size_bytes: u64,
    sha256: String,
}

#[derive(Clone, Debug)]
struct ImportSnapshot {
    fingerprint: String,
    project_ids: Vec<String>,
    files: Vec<ImportFile>,
    artifacts: Vec<ImportArtifact>,
    legacy_work_files: Vec<LegacyWorkFile>,
    source_projects: BTreeMap<String, SourceProjectIdentity>,
    bytes: u64,
}

#[derive(Clone, Debug)]
struct LegacyWorkFile {
    source_path: PathBuf,
    relative_path: PathBuf,
    source_relative_path: String,
    size_bytes: u64,
    sha256: String,
    payload: Option<LegacyWorkPayload>,
}

#[derive(Clone, Debug)]
enum LegacyWorkPayload {
    ToolArtifact {
        artifact_id: String,
        project_id: String,
        tool_id: String,
        name: String,
        source_kind: String,
        source_mime_type: String,
        prompt: Option<String>,
        metadata: serde_json::Value,
        created_at_ms: Option<i64>,
        updated_at_ms: Option<i64>,
    },
    AgentRun {
        source_project_id: String,
        run: serde_json::Value,
    },
}

#[derive(Clone, Debug)]
struct SourceProjectIdentity {
    folder_id: String,
    project_id: String,
    title: String,
    draft_id: String,
}

#[derive(Clone, Debug)]
struct LegacyImportPlan {
    artifacts: Vec<ArtifactRecord>,
    operations: Vec<OperationRecord>,
    unlinked_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveUserNotesResult {
    Saved {
        sha256: String,
    },
    Conflict {
        current_content: String,
        current_sha256: String,
    },
}

#[derive(Clone, Debug)]
pub struct DossierStore {
    project_root: PathBuf,
    local_app_data_root: PathBuf,
    canonical_source: bool,
}

impl DossierStore {
    /// Opens the canonical project/ register directly; it never creates a
    /// second copy whose contents could become stale.
    pub fn discover() -> Result<Self, String> {
        // Import helpers below use open_at() with the profile-local root. Open
        // through the canonical constructor first so the legacy LocalAppData
        // database is migrated before any helper can create a fresh Desktop DB.
        drop(Database::open()?);
        let local_app_data =
            PathBuf::from(crate::desktop_data::local_root_os().ok_or_else(|| {
                "Windows n'a pas fourni LOCALAPPDATA pour le stockage des dossiers.".to_owned()
            })?);
        let project_root = crate::project_root::discover_canonical_project_root()?;
        Ok(Self {
            project_root,
            local_app_data_root: local_app_data,
            canonical_source: true,
        })
    }

    #[cfg(test)]
    pub fn new(project_root: PathBuf) -> Self {
        let local_app_data_root = project_root.join(".test-local-appdata");
        Self {
            project_root,
            local_app_data_root,
            canonical_source: false,
        }
    }

    pub fn list(&self) -> Result<Vec<DossierSummary>, String> {
        let root_info = fs::symlink_metadata(&self.project_root)
            .map_err(|error| format!("Impossible de lire le registre project/: {error}"))?;
        if !root_info.is_dir() || root_info.file_type().is_symlink() {
            return Err("Le registre project/ n'est pas un dossier local régulier.".to_owned());
        }
        let mut projects = Vec::new();
        for entry in fs::read_dir(&self.project_root)
            .map_err(|error| format!("Impossible de parcourir project/: {error}"))?
        {
            let entry = entry
                .map_err(|error| format!("Lecture d'un dossier de projet impossible : {error}"))?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if !valid_folder_id(&name) {
                continue;
            }
            let info = fs::symlink_metadata(entry.path())
                .map_err(|error| format!("Impossible de vérifier {name} : {error}"))?;
            if !info.is_dir() || info.file_type().is_symlink() {
                continue;
            }
            let contents = read_regular_file(&entry.path().join("Info.md"), true)?;
            projects.push(summary_from_info(name, &contents));
        }
        projects.sort_by(|left, right| compare_numeric_ids(&left.folder_id, &right.folder_id));
        Ok(projects)
    }

    pub fn load(&self, folder_id: &str) -> Result<DossierView, String> {
        let folder = self.folder_path(folder_id)?;
        let mut documents = BTreeMap::new();
        for name in DOCUMENT_NAMES {
            let content = read_regular_file(&folder.join(name), true)?;
            documents.insert((*name).to_owned(), content);
        }
        let info = documents.get("Info.md").cloned().unwrap_or_default();
        let users = documents.get("users.md").cloned().unwrap_or_default();
        Ok(DossierView {
            summary: summary_from_info(folder_id.to_owned(), &info),
            documents,
            prompt_files: self.read_prompt_files(&folder)?,
            revisions: self.read_revisions(folder_id)?,
            users_sha256: sha256(users.as_bytes()),
        })
    }

    #[cfg(test)]
    pub fn load_registry_document(&self, name: &str) -> Result<String, String> {
        if !matches!(name, "AGENTS.md" | "Index.md" | "memory-index.md") {
            return Err("Document de référence non autorisé.".to_owned());
        }
        if name == "Index.md" {
            let native_index = self.project_root.join("Index.md");
            if native_index.exists() {
                return read_regular_file(&native_index, false);
            }
        }
        read_regular_file(&self.project_root.join("_registry").join(name), false)
    }

    pub fn preview_project_dossier(
        &self,
        project: &NativeProjectSummary,
    ) -> Result<DossierCreatePreview, String> {
        if self.canonical_source {
            return Err("Les nouveaux dossiers canoniques doivent être créés par tools/project-dossier-manager.mjs afin de synchroniser Studio, CapCut et project/.".to_owned());
        }
        validate_project_dossier_identity(project)?;
        let persisted = Database::open_at(&self.local_app_data_root)?
            .list_projects()?
            .into_iter()
            .find(|candidate| candidate.project_id == project.project_id)
            .ok_or_else(|| {
                format!(
                    "Le projet {} n’est plus actif dans la bibliothèque Desktop.",
                    project.project_id
                )
            })?;
        if persisted.title != project.title
            || persisted.draft_id != project.draft_id
            || persisted.capcut_title != project.capcut_title
        {
            return Err("La liaison persistante a changé depuis le chargement du projet. Actualise la bibliothèque avant l’aperçu.".to_owned());
        }
        let index_path = self.active_index_path()?;
        let index = read_regular_file(&index_path, false)?;
        let counter = parse_last_assigned_id(&index)?;
        let entries = self.list()?;
        let mut highest = counter;
        let mut digest = Sha256::new();
        digest.update(index.as_bytes());
        for entry in &entries {
            let info_path = self.folder_path(&entry.folder_id)?.join("Info.md");
            let info = read_regular_file(&info_path, true)?;
            digest.update(entry.folder_id.as_bytes());
            digest.update([0]);
            digest.update(info.as_bytes());
            digest.update([0xff]);
            let id = entry
                .folder_id
                .parse::<u128>()
                .map_err(|_| format!("Identifiant local invalide : {}.", entry.folder_id))?;
            highest = highest.max(id);
            let project_id = dossier_field(&info, "Identifiant Studio (`projectId`)");
            let draft_id = dossier_field(&info, "Identifiant CapCut (`draftId`)");
            if !project_id.is_empty() && project_id == project.project_id {
                return Err(format!(
                    "Le projet {} possède déjà le dossier {}.",
                    project.project_id, entry.folder_id
                ));
            }
            if !draft_id.is_empty() && draft_id == project.draft_id.as_deref().unwrap_or_default() {
                return Err(format!(
                    "Le brouillon {} apparaît déjà dans le dossier {}.",
                    project.draft_id.as_deref().unwrap_or_default(),
                    entry.folder_id
                ));
            }
        }
        let next = highest.checked_add(1).ok_or_else(|| {
            "La suite des identifiants de dossier a atteint sa limite.".to_owned()
        })?;
        let folder_id = format!("{next:08}");
        let folder_path = self.project_root.join(&folder_id);
        if folder_path.exists() {
            return Err(format!(
                "Le prochain identifiant {folder_id} est déjà utilisé; l’index doit être audité."
            ));
        }
        Ok(DossierCreatePreview {
            folder_id,
            project_id: project.project_id.clone(),
            title: project.title.clone(),
            draft_id: project.draft_id.clone().unwrap_or_default(),
            existing_dossier_count: entries.len(),
            registry_fingerprint: digest
                .finalize()
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect(),
            index_fingerprint: sha256(index.as_bytes()),
            native_index_exists: index_path == self.project_root.join("Index.md"),
        })
    }

    /// Creates only a local dossier for an already imported, persistently linked project.
    /// It never creates a Studio record or mutates a CapCut draft.
    pub fn create_project_dossier(
        &self,
        project: &NativeProjectSummary,
        expected_folder_id: &str,
        expected_registry_fingerprint: &str,
    ) -> Result<DossierCreateReport, String> {
        if self.canonical_source {
            return Err("La création d’un dossier canonique doit passer par tools/project-dossier-manager.mjs afin de synchroniser Studio, CapCut et project/.".to_owned());
        }
        let root_info = fs::symlink_metadata(&self.project_root)
            .map_err(|error| format!("Impossible de vérifier le registre local : {error}"))?;
        if !root_info.is_dir() || root_info.file_type().is_symlink() {
            return Err("Le registre local des dossiers n’est pas un dossier régulier.".to_owned());
        }
        with_dossier_write_lock(&self.local_app_data_root, &self.project_root, || {
            let preview = self.preview_project_dossier(project)?;
            if preview.folder_id != expected_folder_id
                || preview.registry_fingerprint != expected_registry_fingerprint
            {
                return Err("Le registre ou le prochain identifiant a changé depuis l’aperçu. Recommence la prévisualisation.".to_owned());
            }
            let started_at_ms = now_ms();
            let root_info = fs::symlink_metadata(&self.project_root)
                .map_err(|error| format!("Impossible de vérifier le registre local : {error}"))?;
            if !root_info.is_dir() || root_info.file_type().is_symlink() {
                return Err(
                    "Le registre local des dossiers n’est pas un dossier régulier.".to_owned(),
                );
            }
            let stage = self
                .project_root
                .join(format!(".create-{}", Uuid::new_v4()));
            fs::create_dir(&stage).map_err(|error| {
                format!("Impossible de préparer le dossier temporaire : {error}")
            })?;
            let result = (|| {
                fs::create_dir_all(stage.join("Prompts/Scenes"))
                    .map_err(|error| format!("Impossible de préparer Prompts/Scenes : {error}"))?;
                let title = markdown_identity(&project.title);
                let project_id = markdown_identity(&project.project_id);
                let draft_id = markdown_identity(project.draft_id.as_deref().unwrap_or_default());
                let info = format!(
                    "# Informations du projet — dossier `{}`\n\n## Identité et liaison\n\n- Identifiant local du dossier : `{}`\n- Titre exact du projet : {}\n- Identifiant Studio (`projectId`) : {}\n- Identifiant CapCut (`draftId`) : {}\n- Titre CapCut vérifié : {}\n- État de la liaison : Studio ↔ CapCut vérifiée; import local relu\n- Date de liaison connue : À renseigner\n- Dernier contrôle : création locale Desktop\n\n## Production\n\n- Catégorie : À classer\n- Sujet : À préciser\n- Type de contenu : À préciser\n- Niche : À préciser\n- Ligne éditoriale : À préciser\n- Format : À préciser\n- Durée cible : À définir\n- Outil de génération image/vidéo : À choisir\n- Éditeur final : CapCut\n- Destination / canal : À préciser\n\n## Direction et précisions\n\n- Style : À préciser\n- Public : À préciser\n- Promesse : À préciser\n- Prompt pack : [Prompts.md](./Prompts.md)\n- Progression : [plan.md](./plan.md)\n- Avis de l’utilisateur : [users.md](./users.md)\n",
                    preview.folder_id, preview.folder_id, title, project_id, draft_id, title,
                );
                let plan = format!(
                    "# Plan de production — dossier `{}`\n\n> Canevas générique. Distinguer les faits confirmés des propositions et ne marquer une étape qu’après vérification observable.\n\n## Classification et profil de production\n\n- Statut : à confirmer\n- Type éditorial : à confirmer\n- Approche de production : à déterminer à partir du brief et des sources disponibles\n- Forme narrative : à déterminer\n- Approche visuelle / montage : à déterminer\n- Profil de production : à choisir\n- Faits et indices : aucun brief local supplémentaire n’a été fourni à la création\n- Ressources présentes / manquantes : à inventorier\n- Décisions bloquantes : aucune décision encore confirmée\n\n## Objectif\n\n- Projet : {}\n- Brief connu : à préciser avec l’utilisateur\n- Livrable : à confirmer\n- Public / destination : à préciser\n- Format : à préciser\n- Prompt pack : [Prompts.md](./Prompts.md)\n\n## Étapes\n\n- [ ] 1. Confirmer le brief, la classification, le format et les décisions manquantes.\n- [ ] 2. Préparer la structure des scènes ou séquences.\n- [ ] 3. Lire les références, les prompts et les médias sources disponibles.\n- [ ] 4. Produire ou réunir les médias, puis contrôler leur cohérence.\n- [ ] 5. Rassembler les médias dans le projet CapCut lié.\n- [ ] 6. Monter, relire et valider le résultat dans CapCut.\n- [ ] 7. Confirmer l’export et sa destination.\n\n## Points d’arrêt et décisions\n\n- Décisions ouvertes : à préciser avec l’utilisateur.\n- Lire les retours dans [users.md](./users.md) avant chaque nouvelle passe.\n- Dernière mise à jour : création locale Desktop\n",
                    preview.folder_id, title,
                );
                let prompts = format!(
                    "# Prompts — dossier `{}`\n\nProjet : {}\nGénérateur : à choisir\n\n> Canevas générique. Compléter après lecture du brief, des références et des retours utilisateur.\n\n## Références et continuité\n\nÀ définir à partir des sources présentes.\n\n## Prompts image\n\nÀ préparer selon le nombre de clips planifiés.\n\n## Prompts vidéo\n\nÀ préparer par scène après validation de l’approche de production.\n",
                    preview.folder_id, title,
                );
                write_new_file(&stage.join("Info.md"), info.as_bytes())?;
                write_new_file(&stage.join("plan.md"), plan.as_bytes())?;
                write_new_file(&stage.join("Prompts.md"), prompts.as_bytes())?;
                write_new_file(&stage.join("users.md"), b"")?;
                let destination = self.project_root.join(&preview.folder_id);
                fs::rename(&stage, &destination)
                .map_err(|error| format!("Impossible d’attribuer le dossier {} sans écraser une version existante : {error}", preview.folder_id))?;
                let index_result = (|| {
                    let entries = self.list()?;
                    let index = self.render_native_index(&entries, &preview.folder_id)?;
                    self.write_native_index(
                        &index,
                        &preview.index_fingerprint,
                        preview.native_index_exists,
                    )
                })();
                let index_cleanup_warning =
                    finish_created_dossier_index_write(index_result, &destination, |path| {
                        fs::remove_dir_all(path)
                    })?;
                let approved_at_ms = now_ms();
                let operation_id = format!("dossier-create-{}", Uuid::new_v4().simple());
                let operation = OperationRecord {
                    operation_id: operation_id.clone(),
                    project_id: project.project_id.clone(),
                    draft_id: project.draft_id.clone(),
                    tool_id: "dossiers".to_owned(),
                    status: "completed".to_owned(),
                    settings: serde_json::json!({"action":"create-folder","folder_id":preview.folder_id,"gui_approval_required":true}),
                    inputs: serde_json::json!({"title":project.title,"project_id":project.project_id,"draft_id":preview.draft_id,"registry_fingerprint":preview.registry_fingerprint}),
                    outputs: serde_json::json!({"folder_path":destination,"index_path":self.project_root.join("Index.md"),"human_approved_in_gui":true,"approved_at_ms":approved_at_ms}),
                    error: None,
                    created_at_ms: started_at_ms,
                    started_at_ms: Some(started_at_ms),
                    completed_at_ms: Some(approved_at_ms),
                    duration_ms: Some(approved_at_ms.saturating_sub(started_at_ms).max(0)),
                };
                if let Err(error) = Database::open_at(&self.local_app_data_root)
                    .and_then(|mut database| database.save_operation_record(&operation))
                {
                    let primary = format!(
                        "Le dossier et l’index sont créés, mais l’enregistrement de l’approbation dans SQLite a échoué : {error}"
                    );
                    return Err(match &index_cleanup_warning {
                        Some(warning) => format!("{primary}; {warning}"),
                        None => primary,
                    });
                }
                Ok(DossierCreateReport {
                    folder_id: preview.folder_id.clone(),
                    project_id: project.project_id.clone(),
                    title: project.title.clone(),
                    draft_id: preview.draft_id.clone(),
                    index_path: self
                        .project_root
                        .join("Index.md")
                        .to_string_lossy()
                        .into_owned(),
                    operation_id,
                    approved_at_ms,
                    index_cleanup_warning,
                })
            })();
            match fs::remove_dir_all(&stage) {
                Ok(()) => result,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => result,
                Err(cleanup) => match result {
                    Err(primary) => Err(format!(
                        "{primary}; suppression du dossier temporaire {} impossible : {cleanup}",
                        stage.display()
                    )),
                    Ok(report) => {
                        eprintln!(
                            "Avertissement : la création de {} a réussi, mais le dossier temporaire {} n’a pas pu être supprimé : {cleanup}",
                            report.folder_id,
                            stage.display()
                        );
                        Ok(report)
                    }
                },
            }
        })
    }

    #[cfg(test)]
    pub fn preview_import(&self, source_root: &Path) -> Result<DossierImportPreview, String> {
        self.preview_import_with_control(source_root, None)
    }

    pub fn preview_import_controlled(
        &self,
        source_root: &Path,
        control: &DossierImportControl,
    ) -> Result<DossierImportPreview, String> {
        self.preview_import_with_control(source_root, Some(control))
    }

    #[cfg(test)]
    fn preview_import_with_memory_snapshot(
        &self,
        source_root: &Path,
        memory_index: &Path,
    ) -> Result<DossierImportPreview, String> {
        self.preview_import_inner(source_root, Some(memory_index), None)
    }

    fn preview_import_with_control(
        &self,
        source_root: &Path,
        control: Option<&DossierImportControl>,
    ) -> Result<DossierImportPreview, String> {
        self.preview_import_inner(source_root, None, control)
    }

    fn preview_import_inner(
        &self,
        source_root: &Path,
        memory_index: Option<&Path>,
        control: Option<&DossierImportControl>,
    ) -> Result<DossierImportPreview, String> {
        if let Some(control) = control {
            control.set_phase("Analyse de la source avant aperçu");
            control.check_cancelled()?;
        }
        validate_source_project_identities(source_root, &self.local_app_data_root, control)?;
        let snapshot = collect_import_snapshot_controlled(source_root, memory_index, control)?;
        if let Some(control) = control {
            control.check_cancelled()?;
            control.set_phase("Contrôle des liaisons et de l’historique");
        }
        validate_import_artifact_projects(&snapshot, &self.local_app_data_root)?;
        let legacy_plan =
            build_legacy_import_plan(&snapshot, &self.local_app_data_root, &self.project_root)?;
        if let Some(control) = control {
            control.check_cancelled()?;
        }
        let existing_projects = self
            .list()?
            .into_iter()
            .map(|row| row.folder_id)
            .collect::<std::collections::HashSet<_>>();
        let mut divergent_ids = std::collections::HashSet::new();
        for file in &snapshot.files {
            if let Some(control) = control {
                control.check_cancelled()?;
            }
            let active = self.project_root.join(&file.relative_path);
            if !active.exists() {
                continue;
            }
            let current = read_bytes_regular_file(&active)?;
            if current != file.content {
                if let Some(group) = import_group(&file.relative_path) {
                    divergent_ids.insert(group);
                }
            }
        }
        for artifact in &snapshot.artifacts {
            if let Some(control) = control {
                control.check_cancelled()?;
                control.set_phase("Comparaison des artefacts locaux");
            }
            let active = self.project_root.join(&artifact.relative_path);
            if active.exists()
                && hash_regular_file_controlled(&active, control)?
                    != (artifact.size_bytes, artifact.sha256.clone())
            {
                divergent_ids.insert(artifact.folder_id.clone());
            }
        }
        let new_projects = snapshot
            .project_ids
            .iter()
            .filter(|id| !existing_projects.contains(*id))
            .count();
        let already_imported = self.has_import_receipt(&snapshot.fingerprint)?;
        let preview = DossierImportPreview {
            source_path: source_root.to_string_lossy().into_owned(),
            source_fingerprint: snapshot.fingerprint,
            project_count: snapshot.project_ids.len(),
            file_count: snapshot.files.len()
                + snapshot.artifacts.len()
                + snapshot.legacy_work_files.len(),
            artifact_count: snapshot.artifacts.len(),
            legacy_artifact_count: legacy_plan.artifacts.len(),
            legacy_execution_count: legacy_plan.operations.len(),
            unlinked_history_count: legacy_plan.unlinked_count,
            bytes: snapshot.bytes,
            new_projects,
            divergent_projects: divergent_ids
                .iter()
                .filter(|id| valid_folder_id(id))
                .count(),
            already_imported,
        };
        if let Some(control) = control {
            control.set_phase("Aperçu prêt");
        }
        Ok(preview)
    }

    #[cfg(test)]
    pub fn apply_import(
        &self,
        source_root: &Path,
        expected_fingerprint: &str,
    ) -> Result<DossierImportReport, String> {
        self.apply_import_with_control(source_root, expected_fingerprint, None)
    }

    pub fn apply_import_controlled(
        &self,
        source_root: &Path,
        expected_fingerprint: &str,
        control: &DossierImportControl,
    ) -> Result<DossierImportReport, String> {
        self.apply_import_with_control(source_root, expected_fingerprint, Some(control))
    }

    #[cfg(test)]
    fn apply_import_with_memory_snapshot(
        &self,
        source_root: &Path,
        expected_fingerprint: &str,
        memory_index: &Path,
    ) -> Result<DossierImportReport, String> {
        self.apply_import_inner(source_root, expected_fingerprint, Some(memory_index), None)
    }

    fn apply_import_with_control(
        &self,
        source_root: &Path,
        expected_fingerprint: &str,
        control: Option<&DossierImportControl>,
    ) -> Result<DossierImportReport, String> {
        self.apply_import_inner(source_root, expected_fingerprint, None, control)
    }

    fn apply_import_inner(
        &self,
        source_root: &Path,
        expected_fingerprint: &str,
        memory_index: Option<&Path>,
        control: Option<&DossierImportControl>,
    ) -> Result<DossierImportReport, String> {
        if self.canonical_source {
            return Err("L’import de dossiers dans le registre canonique est désactivé; les dossiers doivent être écrits par le gestionnaire de projets partagé.".to_owned());
        }
        if let Some(control) = control {
            control.set_phase("Revalidation de la source avant import");
            control.check_cancelled()?;
        }
        validate_source_project_identities(source_root, &self.local_app_data_root, control)?;
        let snapshot = collect_import_snapshot_controlled(source_root, memory_index, control)?;
        if snapshot.fingerprint != expected_fingerprint {
            return Err("Le contenu de project/ a changé depuis l'aperçu. Relance l'aperçu avant de confirmer.".to_owned());
        }
        if let Some(control) = control {
            control.check_cancelled()?;
        }
        with_dossier_write_lock(&self.local_app_data_root, &self.project_root, || {
            if self.has_import_receipt(&snapshot.fingerprint)? {
                if let Some(control) = control {
                    control.finish();
                }
                return Ok(DossierImportReport {
                    source_fingerprint: snapshot.fingerprint,
                    projects_added: 0,
                    files_added: 0,
                    artifact_count: 0,
                    legacy_artifact_count: 0,
                    legacy_execution_count: 0,
                    unlinked_history_count: 0,
                    divergent_projects_preserved: 0,
                    already_imported: true,
                    index_cleanup_warning: None,
                });
            }
            let artifact_project_drafts =
                validate_import_artifact_projects(&snapshot, &self.local_app_data_root)?;
            let legacy_plan =
                build_legacy_import_plan(&snapshot, &self.local_app_data_root, &self.project_root)?;

            let existing_ids = self
                .list()?
                .into_iter()
                .map(|row| row.folder_id)
                .collect::<std::collections::HashSet<_>>();
            let mut divergent_ids = std::collections::HashSet::new();
            for file in &snapshot.files {
                if let Some(control) = control {
                    control.check_cancelled()?;
                    control.set_phase("Comparaison des versions Desktop");
                }
                let active = self.project_root.join(&file.relative_path);
                if active.exists() && read_bytes_regular_file(&active)? != file.content {
                    if let Some(group) = import_group(&file.relative_path) {
                        divergent_ids.insert(group);
                    }
                }
            }
            for artifact in &snapshot.artifacts {
                if let Some(control) = control {
                    control.check_cancelled()?;
                    control.set_phase("Comparaison des artefacts Desktop");
                }
                let active = self.project_root.join(&artifact.relative_path);
                if active.exists()
                    && hash_regular_file_controlled(&active, control)?
                        != (artifact.size_bytes, artifact.sha256.clone())
                {
                    divergent_ids.insert(artifact.folder_id.clone());
                }
            }

            if let Some(control) = control {
                control.check_cancelled()?;
                control.configure_copy(
                    snapshot.bytes,
                    snapshot.files.len()
                        + snapshot.artifacts.len()
                        + snapshot.legacy_work_files.len(),
                );
            }
            let revision_root = self
                .project_root
                .join("revisions")
                .join(&snapshot.fingerprint[..16]);
            let mut files_added = 0;
            for file in &snapshot.files {
                if let Some(control) = control {
                    control.check_cancelled()?;
                    control.set_current_file(&file.relative_path);
                }
                let first = file
                    .relative_path
                    .components()
                    .next()
                    .and_then(|part| part.as_os_str().to_str())
                    .unwrap_or_default();
                let destination = if divergent_ids.contains(first) {
                    revision_root.join(&file.relative_path)
                } else {
                    self.project_root.join(&file.relative_path)
                };
                let relative_destination =
                    destination.strip_prefix(&self.project_root).map_err(|_| {
                        "La destination d’un document sort du stockage Desktop.".to_owned()
                    })?;
                let parent_relative = relative_destination
                    .parent()
                    .ok_or_else(|| "Chemin de dossier importé invalide.".to_owned())?;
                let parent = ensure_import_parent(&self.project_root, parent_relative)?;
                let safe_destination = parent.join(
                    relative_destination
                        .file_name()
                        .ok_or_else(|| "Document importé sans nom de fichier.".to_owned())?,
                );
                if safe_destination.exists() {
                    if read_bytes_regular_file(&safe_destination)? == file.content {
                        if let Some(control) = control {
                            control.advance_bytes(file.content.len() as u64);
                            control.finish_file();
                        }
                        continue;
                    }
                    return Err(format!(
                        "Le fichier de destination de l'import contient déjà une autre version : {}",
                        safe_destination.display()
                    ));
                }
                write_new_file(&safe_destination, &file.content)?;
                files_added += 1;
                if let Some(control) = control {
                    control.advance_bytes(file.content.len() as u64);
                    control.finish_file();
                }
            }

            let imported_at_ms = now_ms();
            let mut database = Database::open_at(&self.local_app_data_root)?;
            let mut artifacts_by_project = BTreeMap::<String, Vec<&ImportArtifact>>::new();
            for artifact in &snapshot.artifacts {
                if let Some(control) = control {
                    control.check_cancelled()?;
                    control.set_current_file(&artifact.relative_path);
                }
                artifacts_by_project
                    .entry(artifact.project_id.clone())
                    .or_default()
                    .push(artifact);
                let first = artifact
                    .relative_path
                    .components()
                    .next()
                    .and_then(|part| part.as_os_str().to_str())
                    .unwrap_or_default();
                let destination = if divergent_ids.contains(first) {
                    revision_root.join(&artifact.relative_path)
                } else {
                    self.project_root.join(&artifact.relative_path)
                };
                let destination_relative =
                    destination.strip_prefix(&self.project_root).map_err(|_| {
                        "La destination d’un artefact sort du stockage Desktop.".to_owned()
                    })?;
                if copy_artifact_verified_controlled(
                    &self.project_root,
                    &artifact.source_path,
                    destination_relative,
                    artifact.size_bytes,
                    &artifact.sha256,
                    control,
                )? {
                    files_added += 1;
                }
                if let Some(control) = control {
                    control.finish_file();
                }
            }
            for (project_id, project_artifacts) in artifacts_by_project {
                if let Some(control) = control {
                    control.check_cancelled()?;
                    control.set_phase("Inscription des artefacts dans SQLite");
                }
                let mut records = Vec::with_capacity(project_artifacts.len());
                for artifact in &project_artifacts {
                    let first = artifact
                        .relative_path
                        .components()
                        .next()
                        .and_then(|part| part.as_os_str().to_str())
                        .unwrap_or_default();
                    let storage_path = if divergent_ids.contains(first) {
                        revision_root.join(&artifact.relative_path)
                    } else {
                        self.project_root.join(&artifact.relative_path)
                    };
                    let identity = format!(
                        "{}\0{}\0{}",
                        artifact.project_id,
                        relative_path_string(&artifact.relative_path),
                        artifact.sha256
                    );
                    let artifact_id = format!("dossier-artifact-{}", sha256(identity.as_bytes()));
                    let (kind, mime_type) = artifact_file_type(&artifact.relative_path);
                    records.push(ArtifactRecord {
                        artifact_id,
                        project_id: project_id.clone(),
                        tool_id: "dossiers".to_owned(),
                        kind: kind.to_owned(),
                        name: artifact
                            .relative_path
                            .file_name()
                            .and_then(|name| name.to_str())
                            .unwrap_or("artefact importé")
                            .to_owned(),
                        mime_type: mime_type.to_owned(),
                        storage_ref: storage_path.to_string_lossy().into_owned(),
                        sha256: artifact.sha256.clone(),
                        prompt: None,
                        metadata: serde_json::json!({
                            "source_kind": "project-production",
                            "source_relative_path": relative_path_string(&artifact.relative_path),
                            "source_project_id": artifact.project_id,
                            "source_draft_id": artifact.source_draft_id,
                            "source_project_title": artifact.project_title,
                            "dossier_folder_id": artifact.folder_id,
                            "size_bytes": artifact.size_bytes,
                            "import_fingerprint": snapshot.fingerprint,
                        }),
                        created_at_ms: imported_at_ms,
                        updated_at_ms: imported_at_ms,
                    });
                }
                let operation_id = format!(
                    "dossier-import-{}",
                    sha256(format!("{}\0{}", snapshot.fingerprint, project_id).as_bytes())
                );
                let operation = OperationRecord {
                    operation_id,
                    project_id: project_id.clone(),
                    draft_id: artifact_project_drafts.get(&project_id).cloned().flatten(),
                    tool_id: "dossiers".to_owned(),
                    status: "completed".to_owned(),
                    settings: serde_json::json!({"action":"import-production-artifacts","schema_version":1}),
                    inputs: serde_json::json!({"source_path":source_root,"source_fingerprint":snapshot.fingerprint,"artifact_count":records.len()}),
                    outputs: serde_json::json!({"artifact_ids":records.iter().map(|record| record.artifact_id.as_str()).collect::<Vec<_>>(),"dossier_folder_ids":project_artifacts.iter().map(|artifact| artifact.folder_id.as_str()).collect::<std::collections::BTreeSet<_>>()}),
                    error: None,
                    created_at_ms: imported_at_ms,
                    started_at_ms: None,
                    completed_at_ms: Some(imported_at_ms),
                    duration_ms: None,
                };
                database.save_operation_and_artifacts(&operation, &records)?;
            }

            for legacy in &snapshot.legacy_work_files {
                if let Some(control) = control {
                    control.check_cancelled()?;
                    control.set_phase("Copie des historiques vérifiés");
                    control.set_current_file(&legacy.relative_path);
                }
                if copy_artifact_verified_controlled(
                    &self.project_root,
                    &legacy.source_path,
                    &legacy.relative_path,
                    legacy.size_bytes,
                    &legacy.sha256,
                    control,
                )? {
                    files_added += 1;
                }
                if let Some(control) = control {
                    control.finish_file();
                }
            }
            for operation in &legacy_plan.operations {
                if let Some(control) = control {
                    control.check_cancelled()?;
                    control.set_phase("Inscription des historiques dans SQLite");
                }
                database.save_operation_record(operation)?;
            }
            for artifact in &legacy_plan.artifacts {
                if let Some(control) = control {
                    control.check_cancelled()?;
                }
                database.save_artifact(artifact)?;
            }

            if let Some(control) = control {
                control.set_phase("Mise à jour de l’index local");
                control.check_cancelled()?;
            }
            let native_index = self.project_root.join("Index.md");
            let mut index_cleanup_warning = None;
            if native_index.exists() {
                let current_index = read_regular_file(&native_index, false)?;
                let old_counter = parse_last_assigned_id(&current_index)?;
                let mut highest = old_counter;
                for entry in self.list()? {
                    highest = highest.max(entry.folder_id.parse::<u128>().map_err(|_| {
                        format!("Identifiant local invalide : {}.", entry.folder_id)
                    })?);
                }
                let entries = self.list()?;
                let updated_index = self.render_native_index(&entries, &format!("{highest:08}"))?;
                index_cleanup_warning = self.write_native_index(
                    &updated_index,
                    &sha256(current_index.as_bytes()),
                    true,
                )?;
            }

            let mut report = DossierImportReport {
                source_fingerprint: snapshot.fingerprint,
                projects_added: snapshot
                    .project_ids
                    .iter()
                    .filter(|id| !existing_ids.contains(*id))
                    .count(),
                files_added,
                artifact_count: snapshot.artifacts.len(),
                legacy_artifact_count: legacy_plan.artifacts.len(),
                legacy_execution_count: legacy_plan.operations.len(),
                unlinked_history_count: legacy_plan.unlinked_count,
                divergent_projects_preserved: divergent_ids
                    .iter()
                    .filter(|id| valid_folder_id(id))
                    .count(),
                already_imported: false,
                index_cleanup_warning,
            };
            report.already_imported = !self.save_import_receipt(source_root, &report)?;
            if let Some(control) = control {
                control.finish();
            }
            Ok(report)
        })
    }

    fn has_import_receipt(&self, fingerprint: &str) -> Result<bool, String> {
        let database = Database::open_at(&self.local_app_data_root)?;
        database.connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM import_receipts WHERE source_kind='project-dossiers' AND source_fingerprint=?1)",
            [fingerprint],
            |row| row.get::<_, bool>(0),
        ).map_err(|error| format!("Impossible de vérifier le reçu SQLite des dossiers : {error}"))
    }

    fn save_import_receipt(
        &self,
        source_root: &Path,
        report: &DossierImportReport,
    ) -> Result<bool, String> {
        let database = Database::open_at(&self.local_app_data_root)?;
        let imported_at_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|error| format!("Horloge système invalide pour le reçu d'import : {error}"))?
            .as_millis()
            .min(i64::MAX as u128) as i64;
        let report_json = serde_json::json!({
            "schema_version": 1,
            "source_fingerprint": report.source_fingerprint,
            "projects_added": report.projects_added,
            "files_added": report.files_added,
            "artifact_count": report.artifact_count,
            "legacy_artifact_count": report.legacy_artifact_count,
            "legacy_execution_count": report.legacy_execution_count,
            "unlinked_history_count": report.unlinked_history_count,
            "divergent_projects_preserved": report.divergent_projects_preserved,
        })
        .to_string();
        let inserted = database.connection.execute(
            "INSERT OR IGNORE INTO import_receipts(import_id,source_kind,source_fingerprint,source_ref,report_json,imported_at_ms) VALUES(?1,'project-dossiers',?2,?3,?4,?5)",
            rusqlite::params![Uuid::new_v4().to_string(), report.source_fingerprint, source_root.to_string_lossy(), report_json, imported_at_ms],
        ).map_err(|error| format!("Impossible d'enregistrer le reçu SQLite des dossiers : {error}"))?;
        Ok(inserted == 1)
    }

    pub fn save_user_notes(
        &self,
        folder_id: &str,
        content: &str,
        expected_sha256: &str,
    ) -> Result<SaveUserNotesResult, String> {
        if content.len() > MAX_USER_NOTES_BYTES {
            return Err("users.md accepte au maximum 100 Ko de texte UTF-8.".to_owned());
        }
        if expected_sha256.len() != 64
            || !expected_sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            return Err("L'empreinte de départ de users.md est invalide.".to_owned());
        }
        with_dossier_write_lock(&self.local_app_data_root, &self.project_root, || {
            let folder = self.folder_path(folder_id)?;
            let target = folder.join("users.md");
            let current = read_regular_file(&target, true)?;
            let current_sha256 = sha256(current.as_bytes());
            if current_sha256 != expected_sha256 {
                return Ok(SaveUserNotesResult::Conflict {
                    current_content: current,
                    current_sha256,
                });
            }

            let temporary = folder.join(format!(".users-{}.pending", Uuid::new_v4()));
            write_new_file(&temporary, content.as_bytes())?;
            // Recheck just before replacing, so an external edit made during the
            // write is returned as a conflict instead of being lost.
            let latest = match read_regular_file(&target, true) {
                Ok(latest) => latest,
                Err(error) => {
                    return Err(preserve_primary_with_cleanup(
                        &error,
                        &temporary,
                        "nettoyage du fichier temporaire",
                        |path| fs::remove_file(path),
                    ));
                }
            };
            let latest_sha256 = sha256(latest.as_bytes());
            if latest_sha256 != expected_sha256 {
                let primary = "users.md a changé pendant la préparation; le nouveau contenu n’a pas été publié.";
                let diagnostic = preserve_primary_with_cleanup(
                    primary,
                    &temporary,
                    "nettoyage du fichier temporaire",
                    |path| fs::remove_file(path),
                );
                if diagnostic != primary {
                    return Err(diagnostic);
                }
                return Ok(SaveUserNotesResult::Conflict {
                    current_content: latest,
                    current_sha256: latest_sha256,
                });
            }
            if let Some((current_content, current_sha256)) =
                replace_file_with_rollback(&temporary, &target, &folder, expected_sha256)?
            {
                return Ok(SaveUserNotesResult::Conflict {
                    current_content,
                    current_sha256,
                });
            }
            Ok(SaveUserNotesResult::Saved {
                sha256: sha256(content.as_bytes()),
            })
        })
    }

    #[cfg(test)]
    pub fn export_copy(&self, destination: &Path, content: &str) -> Result<(), String> {
        if destination.exists() {
            return Err("Le fichier de destination existe déjà; choisis un autre nom pour éviter de l'écraser.".to_owned());
        }
        let parent = destination
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .ok_or_else(|| "Choisis un chemin de destination complet.".to_owned())?;
        let parent_info = fs::symlink_metadata(parent)
            .map_err(|error| format!("Le dossier de destination est inaccessible : {error}"))?;
        if !parent_info.is_dir() || parent_info.file_type().is_symlink() {
            return Err(
                "Le dossier de destination doit être un dossier local régulier.".to_owned(),
            );
        }
        let canonical_root = fs::canonicalize(&self.project_root).map_err(|error| {
            format!("Le registre local des dossiers est inaccessible : {error}")
        })?;
        let canonical_parent = fs::canonicalize(parent)
            .map_err(|error| format!("Le dossier de destination est inaccessible : {error}"))?;
        if canonical_parent.starts_with(&canonical_root) {
            with_dossier_write_lock(&self.local_app_data_root, &self.project_root, || {
                write_new_file(destination, content.as_bytes())
            })
        } else {
            write_new_file(destination, content.as_bytes())
        }
    }

    fn active_index_path(&self) -> Result<PathBuf, String> {
        let native = self.project_root.join("Index.md");
        let imported = self.project_root.join("_registry/Index.md");
        let selected = if native.exists() { native } else { imported };
        let info = fs::symlink_metadata(&selected)
            .map_err(|error| format!("Importe d’abord le registre project/ pour connaître le compteur des dossiers : {error}"))?;
        if !info.is_file() || info.file_type().is_symlink() {
            return Err("Index.md n’est pas un fichier local régulier.".to_owned());
        }
        Ok(selected)
    }

    fn write_native_index(
        &self,
        content: &str,
        expected_sha256: &str,
        native_index_existed: bool,
    ) -> Result<Option<String>, String> {
        let target = self.project_root.join("Index.md");
        let temporary = self
            .project_root
            .join(format!(".index-{}.tmp", Uuid::new_v4()));
        write_new_file(&temporary, content.as_bytes())?;
        if !target.exists() {
            if native_index_existed {
                let primary = "Index.md a été supprimé après l’aperçu; recommence la création.";
                return Err(preserve_primary_with_cleanup(
                    primary,
                    &temporary,
                    "nettoyage du fichier temporaire",
                    |path| fs::remove_file(path),
                ));
            }
            return match fs::rename(&temporary, &target) {
                Ok(()) => Ok(None),
                Err(error) => {
                    let primary = format!("Impossible d’initialiser l’Index.md Desktop : {error}");
                    Err(preserve_primary_with_cleanup(
                        &primary,
                        &temporary,
                        "nettoyage du fichier temporaire",
                        |path| fs::remove_file(path),
                    ))
                }
            };
        }
        if !native_index_existed {
            let primary =
                "Un Index.md Desktop est apparu après l’aperçu; vérifie-le puis recommence.";
            return Err(preserve_primary_with_cleanup(
                primary,
                &temporary,
                "nettoyage du fichier temporaire",
                |path| fs::remove_file(path),
            ));
        }
        let current = match read_regular_file(&target, false) {
            Ok(current) => current,
            Err(error) => {
                return Err(preserve_primary_with_cleanup(
                    &error,
                    &temporary,
                    "nettoyage du fichier temporaire",
                    |path| fs::remove_file(path),
                ));
            }
        };
        let current_sha256 = sha256(current.as_bytes());
        if current_sha256 != expected_sha256 {
            let primary =
                "Index.md a changé après l’aperçu; le nouveau dossier n’a pas remplacé l’index.";
            return Err(preserve_primary_with_cleanup(
                primary,
                &temporary,
                "nettoyage du fichier temporaire",
                |path| fs::remove_file(path),
            ));
        }
        replace_index_with_rollback(&temporary, &target, &self.project_root, expected_sha256)
    }

    fn render_native_index(
        &self,
        entries: &[DossierSummary],
        last_assigned: &str,
    ) -> Result<String, String> {
        let mut output = String::from(
            "# Index des dossiers de production Desktop\n\nLes lignes ci-dessous sont générées depuis les dossiers locaux importés ou créés par Desktop. L’Index source importé reste conservé sous `_registry/Index.md`.\n\n## Dossiers locaux\n\n| Dossier | Titre exact | Type de contenu | `projectId` | `draftId` |\n|---|---|---|---|---|\n",
        );
        for entry in entries {
            let info =
                read_regular_file(&self.folder_path(&entry.folder_id)?.join("Info.md"), true)?;
            let project_id = dossier_field(&info, "Identifiant Studio (`projectId`)");
            let draft_id = dossier_field(&info, "Identifiant CapCut (`draftId`)");
            output.push_str(&format!(
                "| [{}](./{}/Info.md) | {} | {} | `{}` | `{}` |\n",
                entry.folder_id,
                entry.folder_id,
                markdown_cell(&entry.title),
                markdown_cell(if entry.content_type.is_empty() {
                    "Non classé"
                } else {
                    &entry.content_type
                }),
                markdown_cell(if project_id.is_empty() {
                    "À renseigner"
                } else {
                    &project_id
                }),
                markdown_cell(if draft_id.is_empty() {
                    "À renseigner"
                } else {
                    &draft_id
                }),
            ));
        }
        let id = last_assigned
            .parse::<u128>()
            .map_err(|_| "Identifiant attribué invalide pour Index.md.".to_owned())?;
        let next = id.checked_add(1).ok_or_else(|| {
            "La suite des identifiants de dossier a atteint sa limite.".to_owned()
        })?;
        output.push_str(&format!(
            "\n## Compteur de dossiers\n\n- Dernier identifiant attribué : `{}`\n- Prochain identifiant : `{next:08}`\n",
            format!("{id:08}"),
        ));
        Ok(output)
    }

    fn folder_path(&self, folder_id: &str) -> Result<PathBuf, String> {
        if !valid_folder_id(folder_id) {
            return Err("Identifiant de dossier invalide.".to_owned());
        }
        let folder = self.project_root.join(folder_id);
        let metadata = fs::symlink_metadata(&folder)
            .map_err(|error| format!("Dossier {folder_id} introuvable : {error}"))?;
        if !metadata.is_dir() || metadata.file_type().is_symlink() {
            return Err("Le dossier de projet n'est pas un dossier local régulier.".to_owned());
        }
        Ok(folder)
    }

    fn read_prompt_files(&self, folder: &Path) -> Result<Vec<DossierPromptFile>, String> {
        let prompt_root = folder.join("Prompts");
        let mut files = read_prompt_directory(&prompt_root, false, "")?;
        files.extend(read_prompt_directory(
            &prompt_root.join("Scenes"),
            true,
            "Scenes/",
        )?);
        files.sort_by(|left, right| {
            if left.is_scene != right.is_scene {
                return left.is_scene.cmp(&right.is_scene);
            }
            prompt_sequence(&left.file_name)
                .cmp(&prompt_sequence(&right.file_name))
                .then_with(|| left.file_name.cmp(&right.file_name))
        });
        Ok(files)
    }

    fn read_revisions(&self, folder_id: &str) -> Result<Vec<DossierRevision>, String> {
        let revisions_root = self.project_root.join("revisions");
        let metadata = match fs::symlink_metadata(&revisions_root) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => {
                return Err(format!(
                    "Impossible de lire les versions de dossiers : {error}"
                ));
            }
        };
        if !metadata.is_dir() || metadata.file_type().is_symlink() {
            return Err(
                "Le répertoire des versions de dossiers n'est pas un dossier régulier.".to_owned(),
            );
        }
        let mut revisions = Vec::new();
        for entry in fs::read_dir(&revisions_root)
            .map_err(|error| format!("Impossible de parcourir les versions : {error}"))?
        {
            let entry =
                entry.map_err(|error| format!("Lecture d'une version impossible : {error}"))?;
            let fingerprint = entry.file_name().to_string_lossy().into_owned();
            if fingerprint.len() != 16 || !fingerprint.bytes().all(|byte| byte.is_ascii_hexdigit())
            {
                continue;
            }
            let snapshot_folder = entry.path().join(folder_id);
            let folder_info = match fs::symlink_metadata(&snapshot_folder) {
                Ok(info) => info,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(error) => {
                    return Err(format!(
                        "Impossible de vérifier une version de dossier : {error}"
                    ));
                }
            };
            if !folder_info.is_dir() || folder_info.file_type().is_symlink() {
                continue;
            }
            let mut documents = BTreeMap::new();
            for name in DOCUMENT_NAMES {
                documents.insert(
                    (*name).to_owned(),
                    read_regular_file(&snapshot_folder.join(name), true)?,
                );
            }
            let mut prompt_files =
                read_prompt_directory(&snapshot_folder.join("Prompts"), false, "")?;
            prompt_files.extend(read_prompt_directory(
                &snapshot_folder.join("Prompts/Scenes"),
                true,
                "Scenes/",
            )?);
            revisions.push(DossierRevision {
                source_fingerprint: fingerprint,
                documents,
                prompt_files,
            });
        }
        revisions.sort_by(|left, right| left.source_fingerprint.cmp(&right.source_fingerprint));
        Ok(revisions)
    }
}

#[derive(Debug)]
struct DossierWriteLock {
    _file: File,
}

impl DossierWriteLock {
    fn acquire(local_app_data_root: &Path, project_root: &Path) -> Result<Self, String> {
        let path = dossier_write_lock_path(local_app_data_root, project_root)?;
        match fs::symlink_metadata(&path) {
            Ok(info) if info.is_file() && !info.file_type().is_symlink() => {}
            Ok(_) => {
                return Err(format!(
                    "Le fichier de verrou local n’est pas un fichier régulier : {}",
                    path.display()
                ));
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(format!(
                    "Impossible de vérifier le fichier de verrou local {} : {error}",
                    path.display()
                ));
            }
        }
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .map_err(|error| {
                format!(
                    "Impossible d’ouvrir le verrou du registre local {} : {error}",
                    path.display()
                )
            })?;
        match file.try_lock() {
            Ok(()) => Ok(Self { _file: file }),
            Err(std::fs::TryLockError::WouldBlock) => Err(format!(
                "Une autre opération modifie déjà le registre local (verrou {} actif).",
                path.display()
            )),
            Err(std::fs::TryLockError::Error(error)) => Err(format!(
                "Impossible d’acquérir le verrou du registre local {} : {error}",
                path.display()
            )),
        }
    }
}

fn dossier_write_lock_path(
    local_app_data_root: &Path,
    project_root: &Path,
) -> Result<PathBuf, String> {
    let root_info = fs::symlink_metadata(project_root)
        .map_err(|error| format!("Impossible de vérifier le registre local : {error}"))?;
    if !root_info.is_dir() || root_info.file_type().is_symlink() {
        return Err("Le registre local des dossiers n’est pas un dossier régulier.".to_owned());
    }
    let canonical_root = fs::canonicalize(project_root)
        .map_err(|error| format!("Impossible de résoudre le registre local : {error}"))?;
    let root_key = sha256(canonical_root.to_string_lossy().as_bytes());
    let lock_directory = local_app_data_root.join("locks").join("dossiers");
    fs::create_dir_all(&lock_directory).map_err(|error| {
        format!(
            "Impossible de préparer le répertoire des verrous locaux {} : {error}",
            lock_directory.display()
        )
    })?;
    for directory in [
        local_app_data_root.to_path_buf(),
        local_app_data_root.join("locks"),
        lock_directory.clone(),
    ] {
        let info = fs::symlink_metadata(&directory).map_err(|error| {
            format!(
                "Impossible de vérifier le répertoire des verrous locaux {} : {error}",
                directory.display()
            )
        })?;
        if !info.is_dir() || info.file_type().is_symlink() {
            return Err(format!(
                "Le répertoire des verrous locaux n’est pas un dossier régulier : {}",
                directory.display()
            ));
        }
    }
    Ok(lock_directory.join(format!("dossier-write-{root_key}.lock")))
}

fn with_dossier_write_lock<T>(
    local_app_data_root: &Path,
    project_root: &Path,
    operation: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    // The OS releases the file lock when this handle is dropped, including on
    // early returns and unwinding. Keep the lock file: deleting it would
    // create a race in which another writer could lock a replacement inode.
    let _lock = DossierWriteLock::acquire(local_app_data_root, project_root)?;
    operation()
}

fn validate_project_dossier_identity(project: &NativeProjectSummary) -> Result<(), String> {
    let draft_id = project.draft_id.as_deref().unwrap_or_default();
    let capcut_title = project.capcut_title.as_deref().unwrap_or_default();
    let invalid_text = |value: &str| {
        value.trim().is_empty() || value.len() > 240 || value.chars().any(char::is_control)
    };
    if invalid_text(&project.title) || invalid_text(&project.project_id) || invalid_text(draft_id) {
        return Err("Le titre, le projectId et le draftId doivent être complets et sans caractères de contrôle.".to_owned());
    }
    if project.title != project.title.trim()
        || project.project_id != project.project_id.trim()
        || draft_id != draft_id.trim()
    {
        return Err(
            "Le titre, le projectId et le draftId ne doivent pas avoir d’espaces périphériques."
                .to_owned(),
        );
    }
    if project.project_id == "desktop-global"
        || project.title.chars().count() > 160
        || draft_id.len() > 200
    {
        return Err(
            "Le contexte du projet dépasse les limites autorisées pour un dossier de production."
                .to_owned(),
        );
    }
    if capcut_title != project.title {
        return Err("Création bloquée : les titres du projet Desktop et de son brouillon CapCut ne sont pas exactement identiques.".to_owned());
    }
    Ok(())
}

fn parse_last_assigned_id(index: &str) -> Result<u128, String> {
    let line = index.lines().find(|line| line.trim_start().starts_with("- Dernier identifiant attribué :"))
        .ok_or_else(|| "Index.md n’a pas de compteur « Dernier identifiant attribué »; la création est bloquée.".to_owned())?;
    let value = line.split('`').nth(1).ok_or_else(|| {
        "Le compteur de Index.md doit être encadré par des accents graves.".to_owned()
    })?;
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("Le compteur de Index.md doit contenir uniquement des chiffres.".to_owned());
    }
    value.parse::<u128>().map_err(|_| {
        "Le compteur de Index.md dépasse la plage numérique prise en charge.".to_owned()
    })
}

fn dossier_field(info: &str, label: &str) -> String {
    info.lines()
        .find_map(|line| line.strip_prefix(&format!("- {label} : ")))
        .map(|value| value.trim().trim_matches('`').to_owned())
        .unwrap_or_default()
}

fn markdown_identity(value: &str) -> String {
    let longest = value
        .split(|character| character != '`')
        .map(str::len)
        .max()
        .unwrap_or(0);
    let delimiter = "`".repeat(longest + 1);
    format!("{delimiter}{value}{delimiter}")
}

fn markdown_cell(value: &str) -> String {
    value
        .replace('|', "\\|")
        .replace('\r', " ")
        .replace('\n', " ")
        .trim()
        .to_owned()
}

fn collect_import_snapshot_controlled(
    source_root: &Path,
    memory_index_override: Option<&Path>,
    control: Option<&DossierImportControl>,
) -> Result<ImportSnapshot, String> {
    if let Some(control) = control {
        control.check_cancelled()?;
        control.set_phase("Inventaire des dossiers source");
    }
    let root_info = fs::symlink_metadata(source_root)
        .map_err(|error| format!("Dossier source project/ inaccessible : {error}"))?;
    if !root_info.is_dir() || root_info.file_type().is_symlink() {
        return Err("La source d'import doit être le dossier project/ régulier.".to_owned());
    }
    let mut files = Vec::new();
    let mut artifacts = Vec::new();
    let mut source_projects = BTreeMap::<String, SourceProjectIdentity>::new();
    for name in ["AGENTS.md", "Index.md"] {
        if let Some(control) = control {
            control.check_cancelled()?;
            control.set_current_file(&source_root.join(name));
        }
        let content = read_regular_file(&source_root.join(name), false)?;
        files.push(ImportFile {
            relative_path: PathBuf::from("_registry").join(name),
            content: content.into_bytes(),
        });
    }
    let memory_index = memory_index_override
        .map(Path::to_path_buf)
        .unwrap_or_else(|| {
            source_root
                .parent()
                .unwrap_or(source_root)
                .join("memory/index.md")
        });
    if memory_index.exists() {
        if let Some(control) = control {
            control.check_cancelled()?;
            control.set_current_file(&memory_index);
        }
        let content = read_regular_file(&memory_index, false)?;
        files.push(ImportFile {
            relative_path: PathBuf::from("_registry/memory-index.md"),
            content: content.into_bytes(),
        });
    }
    let mut project_ids = Vec::new();
    for entry in fs::read_dir(source_root)
        .map_err(|error| format!("Impossible de parcourir la source project/ : {error}"))?
    {
        if let Some(control) = control {
            control.check_cancelled()?;
        }
        let entry =
            entry.map_err(|error| format!("Lecture d'un élément project/ impossible : {error}"))?;
        let folder_id = entry.file_name().to_string_lossy().into_owned();
        if !valid_folder_id(&folder_id) {
            continue;
        }
        let info = fs::symlink_metadata(entry.path())
            .map_err(|error| format!("Impossible de vérifier le dossier {folder_id} : {error}"))?;
        if !info.is_dir() || info.file_type().is_symlink() {
            continue;
        }
        project_ids.push(folder_id.clone());
        if let Some(control) = control {
            control.set_current_file(&entry.path().join("Info.md"));
        }
        let project_info = read_regular_file(&entry.path().join("Info.md"), false)?;
        let source_project_id = dossier_field(&project_info, "Identifiant Studio (`projectId`)");
        let source_project_title = dossier_field(&project_info, "Titre exact du projet");
        let source_draft_id = dossier_field(&project_info, "Identifiant CapCut (`draftId`)");
        if !source_project_id.is_empty() && !source_project_title.is_empty() {
            let identity = SourceProjectIdentity {
                folder_id: folder_id.clone(),
                project_id: source_project_id.clone(),
                title: source_project_title,
                draft_id: source_draft_id,
            };
            for alias in [&folder_id, &source_project_id] {
                match source_projects.get(alias) {
                    Some(existing)
                        if existing.folder_id != identity.folder_id
                            || existing.project_id != identity.project_id =>
                    {
                        return Err(format!(
                            "L’alias de projet source « {alias} » désigne plusieurs dossiers; l’import est bloqué."
                        ));
                    }
                    Some(_) => {}
                    None => {
                        source_projects.insert(alias.clone(), identity.clone());
                    }
                }
            }
        }
        for name in DOCUMENT_NAMES {
            if let Some(control) = control {
                control.check_cancelled()?;
            }
            let path = entry.path().join(name);
            if !path.exists() && *name != "Info.md" {
                continue;
            }
            let content = read_regular_file(&path, *name != "Info.md")?;
            files.push(ImportFile {
                relative_path: PathBuf::from(&folder_id).join(name),
                content: content.into_bytes(),
            });
        }
        let prompts = entry.path().join("Prompts");
        for (directory, is_scene, prefix) in [
            (&prompts, false, ""),
            (&prompts.join("Scenes"), true, "Scenes/"),
        ] {
            let metadata = match fs::symlink_metadata(directory) {
                Ok(metadata) => metadata,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(error) => {
                    return Err(format!(
                        "Impossible de vérifier {} : {error}",
                        directory.display()
                    ));
                }
            };
            if !metadata.is_dir() || metadata.file_type().is_symlink() {
                return Err(format!(
                    "{} doit être un dossier local régulier.",
                    directory.display()
                ));
            }
            if let Some(control) = control {
                control.check_cancelled()?;
                control.set_current_file(directory);
            }
            for prompt in read_prompt_directory(directory, is_scene, prefix)? {
                if let Some(control) = control {
                    control.check_cancelled()?;
                }
                files.push(ImportFile {
                    relative_path: PathBuf::from(&folder_id)
                        .join("Prompts")
                        .join(prompt.file_name),
                    content: prompt.content.into_bytes(),
                });
            }
        }

        let production = entry.path().join("production");
        let production_info = match fs::symlink_metadata(&production) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => {
                return Err(format!(
                    "Impossible de vérifier {} : {error}",
                    production.display()
                ));
            }
        };
        if !production_info.is_dir() || production_info.file_type().is_symlink() {
            return Err(format!(
                "{} doit être un dossier local régulier.",
                production.display()
            ));
        }
        let mut production_files = Vec::new();
        collect_regular_files_recursive_controlled(&production, &mut production_files, control)?;
        if production_files.is_empty() {
            continue;
        }
        let project_id = source_project_id;
        let project_title = source_projects
            .get(&folder_id)
            .map(|identity| identity.title.clone())
            .unwrap_or_default();
        if project_id.is_empty() || project_title.is_empty() {
            return Err(format!(
                "Le dossier {folder_id} contient des fichiers de production, mais Info.md ne fournit pas un projectId et un titre exact exploitables."
            ));
        }
        let source_draft_id = dossier_field(&project_info, "Identifiant CapCut (`draftId`)");
        production_files.sort();
        for source_path in production_files {
            if let Some(control) = control {
                control.check_cancelled()?;
                control.set_phase("Vérification des empreintes de production");
            }
            let metadata = fs::symlink_metadata(&source_path).map_err(|error| {
                format!("Impossible de vérifier {} : {error}", source_path.display())
            })?;
            let (size_bytes, digest) = hash_regular_file_controlled(&source_path, control)?;
            if metadata.len() != size_bytes {
                return Err(format!(
                    "{} a changé pendant son empreinte; relance l’aperçu.",
                    source_path.display()
                ));
            }
            let under_production = source_path.strip_prefix(&production).map_err(|_| {
                format!(
                    "Le chemin {} sort de son dossier de production.",
                    source_path.display()
                )
            })?;
            artifacts.push(ImportArtifact {
                folder_id: folder_id.clone(),
                project_id: project_id.clone(),
                project_title: project_title.clone(),
                source_draft_id: source_draft_id.clone(),
                relative_path: PathBuf::from(&folder_id)
                    .join("production")
                    .join(under_production),
                source_path,
                size_bytes,
                sha256: digest,
            });
        }
    }
    project_ids.sort_by(|left, right| compare_numeric_ids(left, right));
    if project_ids.is_empty() {
        return Err("La source project/ ne contient aucun dossier-projet numérique.".to_owned());
    }
    files.sort_by(|left, right| left.relative_path.cmp(&right.relative_path));
    artifacts.sort_by(|left, right| left.relative_path.cmp(&right.relative_path));
    let legacy_work_files = collect_legacy_work_files_controlled(source_root, control)?;
    let mut digest = Sha256::new();
    let mut bytes = 0_u64;
    for file in &files {
        if let Some(control) = control {
            control.check_cancelled()?;
        }
        let path = file.relative_path.to_string_lossy().replace('\\', "/");
        digest.update(path.as_bytes());
        digest.update([0]);
        digest.update((file.content.len() as u64).to_le_bytes());
        digest.update(&file.content);
        digest.update([0xff]);
        bytes = bytes
            .checked_add(file.content.len() as u64)
            .ok_or_else(|| {
                "La taille des fichiers de project/ dépasse la capacité prise en charge.".to_owned()
            })?;
    }
    for artifact in &artifacts {
        if let Some(control) = control {
            control.check_cancelled()?;
        }
        let path = relative_path_string(&artifact.relative_path);
        digest.update(path.as_bytes());
        digest.update([0]);
        digest.update(artifact.size_bytes.to_le_bytes());
        digest.update(artifact.sha256.as_bytes());
        digest.update([0xff]);
        bytes = bytes.checked_add(artifact.size_bytes).ok_or_else(|| {
            "La taille des fichiers de project/ dépasse la capacité prise en charge.".to_owned()
        })?;
    }
    for legacy in &legacy_work_files {
        if let Some(control) = control {
            control.check_cancelled()?;
        }
        digest.update(legacy.source_relative_path.as_bytes());
        digest.update([0]);
        digest.update(legacy.size_bytes.to_le_bytes());
        digest.update(legacy.sha256.as_bytes());
        digest.update([0xff]);
        bytes = bytes.checked_add(legacy.size_bytes).ok_or_else(|| {
            "La taille des historiques work/ dépasse la capacité prise en charge.".to_owned()
        })?;
    }
    let fingerprint = digest
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    Ok(ImportSnapshot {
        fingerprint,
        project_ids,
        files,
        artifacts,
        legacy_work_files,
        source_projects,
        bytes,
    })
}

fn collect_legacy_work_files_controlled(
    source_root: &Path,
    control: Option<&DossierImportControl>,
) -> Result<Vec<LegacyWorkFile>, String> {
    let Some(repository_root) = source_root.parent() else {
        return Ok(Vec::new());
    };
    let work_root = repository_root.join("work");
    match fs::symlink_metadata(&work_root) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => {
            return Err(format!(
                "Impossible de vérifier l’historique work/ : {error}"
            ));
        }
        Ok(metadata) if !metadata.is_dir() || metadata.file_type().is_symlink() => {
            return Err("Le dossier work/ historique doit être un dossier régulier.".to_owned());
        }
        Ok(_) => {}
    }
    let mut result = Vec::new();
    for root_name in ["tools-artifacts", "agent-script-runs"] {
        let history_root = work_root.join(root_name);
        match fs::symlink_metadata(&history_root) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => {
                return Err(format!(
                    "Impossible de vérifier {} : {error}",
                    history_root.display()
                ));
            }
            Ok(metadata) if !metadata.is_dir() || metadata.file_type().is_symlink() => {
                return Err(format!(
                    "{} doit être un dossier régulier.",
                    history_root.display()
                ));
            }
            Ok(_) => {}
        }
        let mut source_files = Vec::new();
        collect_regular_files_recursive_controlled(&history_root, &mut source_files, control)?;
        source_files.sort();
        for source_path in source_files {
            if let Some(control) = control {
                control.check_cancelled()?;
                control.set_phase("Vérification des historiques de travail");
            }
            let (size_bytes, file_sha256) = hash_regular_file_controlled(&source_path, control)?;
            let relative = source_path
                .strip_prefix(&work_root)
                .map_err(|_| format!("Le fichier {} sort de work/.", source_path.display()))?;
            let source_relative_path = relative_path_string(relative);
            let mut source_root_path = PathBuf::from("_legacy/work");
            source_root_path.push(relative);
            let payload = if size_bytes <= 64 * 1024 * 1024 {
                parse_legacy_work_payload(&source_path)?
            } else {
                None
            };
            result.push(LegacyWorkFile {
                source_path,
                relative_path: source_root_path,
                source_relative_path,
                size_bytes,
                sha256: file_sha256,
                payload,
            });
        }
    }
    result.sort_by(|left, right| left.source_relative_path.cmp(&right.source_relative_path));
    Ok(result)
}

fn parse_legacy_work_payload(path: &Path) -> Result<Option<LegacyWorkPayload>, String> {
    let file = File::open(path).map_err(|error| {
        format!(
            "Impossible d’ouvrir l’historique work/ {} : {error}",
            path.display()
        )
    })?;
    parse_legacy_work_payload_reader(file, path)
}

fn parse_legacy_work_payload_reader(
    reader: impl Read,
    path: &Path,
) -> Result<Option<LegacyWorkPayload>, String> {
    let value: serde_json::Value = match serde_json::from_reader(reader) {
        Ok(value) => value,
        Err(error) if error.is_io() => {
            return Err(format!(
                "Impossible de lire l’historique work/ {} : {error}",
                path.display()
            ));
        }
        Err(_) => return Ok(None),
    };
    let Some(object) = value.as_object() else {
        return Ok(None);
    };
    if let (
        Some(artifact_id),
        Some(project_id),
        Some(tool_id),
        Some(name),
        Some(kind),
        Some(mime_type),
    ) = (
        object.get("artifactId").and_then(serde_json::Value::as_str),
        object.get("projectId").and_then(serde_json::Value::as_str),
        object.get("toolId").and_then(serde_json::Value::as_str),
        object.get("name").and_then(serde_json::Value::as_str),
        object.get("kind").and_then(serde_json::Value::as_str),
        object.get("mimeType").and_then(serde_json::Value::as_str),
    ) {
        return Ok(Some(LegacyWorkPayload::ToolArtifact {
            artifact_id: artifact_id.to_owned(),
            project_id: project_id.to_owned(),
            tool_id: tool_id.to_owned(),
            name: name.to_owned(),
            source_kind: kind.to_owned(),
            source_mime_type: mime_type.to_owned(),
            prompt: object
                .get("prompt")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned),
            metadata: object
                .get("metadata")
                .cloned()
                .unwrap_or_else(|| serde_json::json!({})),
            created_at_ms: object.get("createdAt").and_then(legacy_timestamp_ms),
            updated_at_ms: object.get("updatedAt").and_then(legacy_timestamp_ms),
        }));
    }
    if object
        .get("runId")
        .and_then(serde_json::Value::as_str)
        .is_some()
        && object
            .get("scriptId")
            .and_then(serde_json::Value::as_str)
            .is_some()
    {
        return Ok(Some(LegacyWorkPayload::AgentRun {
            source_project_id: object
                .get("projectId")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            run: value,
        }));
    }
    Ok(None)
}

fn legacy_timestamp_ms(value: &serde_json::Value) -> Option<i64> {
    let text = value.as_str()?;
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

fn collect_regular_files_recursive_controlled(
    directory: &Path,
    files: &mut Vec<PathBuf>,
    control: Option<&DossierImportControl>,
) -> Result<(), String> {
    if let Some(control) = control {
        control.check_cancelled()?;
        control.set_current_file(directory);
    }
    let mut entries = fs::read_dir(directory)
        .map_err(|error| format!("Impossible de parcourir {} : {error}", directory.display()))?
        .map(|entry| {
            entry.map_err(|error| {
                format!(
                    "Lecture d’un élément de {} impossible : {error}",
                    directory.display()
                )
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        if let Some(control) = control {
            control.check_cancelled()?;
        }
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path)
            .map_err(|error| format!("Impossible de vérifier {} : {error}", path.display()))?;
        if metadata.file_type().is_symlink() {
            return Err(format!(
                "{} est un lien symbolique; l’import le refuse pour garder la source confinée au dossier.",
                path.display()
            ));
        }
        if metadata.is_dir() {
            collect_regular_files_recursive_controlled(&path, files, control)?;
        } else if metadata.is_file() {
            files.push(path);
        } else {
            return Err(format!(
                "{} n’est ni un dossier ni un fichier régulier.",
                path.display()
            ));
        }
    }
    Ok(())
}

fn validate_source_project_identities(
    source_root: &Path,
    local_app_data_root: &Path,
    control: Option<&DossierImportControl>,
) -> Result<(), String> {
    let root_info = fs::symlink_metadata(source_root)
        .map_err(|error| format!("Dossier source project/ inaccessible : {error}"))?;
    if !root_info.is_dir() || root_info.file_type().is_symlink() {
        return Err("La source d’import doit être le dossier project/ régulier.".to_owned());
    }

    let mut entries = fs::read_dir(source_root)
        .map_err(|error| format!("Impossible de parcourir project/ : {error}"))?
        .map(|entry| {
            entry.map_err(|error| format!("Lecture d’un dossier source impossible : {error}"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(|entry| entry.file_name());

    let mut identities = BTreeMap::<String, SourceProjectIdentity>::new();
    for entry in entries {
        if let Some(control) = control {
            control.check_cancelled()?;
        }
        let folder_id = entry.file_name().to_string_lossy().into_owned();
        if !valid_folder_id(&folder_id) {
            continue;
        }
        let folder_info = fs::symlink_metadata(entry.path())
            .map_err(|error| format!("Impossible de vérifier le dossier {folder_id} : {error}"))?;
        if folder_info.file_type().is_symlink() {
            return Err(format!(
                "Le dossier source {folder_id} est un lien symbolique; l’import le refuse."
            ));
        }
        if !folder_info.is_dir() {
            continue;
        }
        let info_path = entry.path().join("Info.md");
        if let Some(control) = control {
            control.set_current_file(&info_path);
        }
        let contents = read_regular_file(&info_path, false)?;
        let project_id = dossier_field(&contents, "Identifiant Studio (`projectId`)");
        let title = dossier_field(&contents, "Titre exact du projet");
        if project_id.is_empty() || title.is_empty() {
            continue;
        }
        let identity = SourceProjectIdentity {
            folder_id: folder_id.clone(),
            project_id: project_id.clone(),
            title,
            draft_id: dossier_field(&contents, "Identifiant CapCut (`draftId`)"),
        };
        if let Some(existing) = identities.get(&project_id) {
            if existing.folder_id != identity.folder_id
                || existing.title != identity.title
                || existing.draft_id != identity.draft_id
            {
                return Err(format!(
                    "Plusieurs dossiers source associent le projectId {project_id} à des identités différentes; aucun hachage ni import n’a été lancé."
                ));
            }
            continue;
        }
        identities.insert(project_id, identity);
    }

    if identities.is_empty() {
        return Ok(());
    }
    let database = Database::open_at(local_app_data_root)?;
    for (project_id, identity) in identities {
        if let Some(control) = control {
            control.check_cancelled()?;
            control.set_phase("Vérification des identités Desktop avant hachage");
        }
        let stored = database
            .connection
            .query_row(
                "SELECT p.title,l.draft_id,l.studio_title,l.capcut_title FROM projects p LEFT JOIN capcut_links l ON l.project_id=p.project_id WHERE p.project_id=?1",
                [&project_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, Option<String>>(1)?,
                        row.get::<_, Option<String>>(2)?,
                        row.get::<_, Option<String>>(3)?,
                    ))
                },
            )
            .optional()
            .map_err(|error| {
                format!("Impossible de vérifier l’identité Desktop du projet {project_id} : {error}")
            })?
            .ok_or_else(|| {
                format!(
                    "Le dossier {} référence le projet {}, absent de SQLite Desktop. Importe d’abord la source D1; aucun fichier volumineux n’a été haché.",
                    identity.folder_id, identity.project_id
                )
            })?;
        if stored.0 != identity.title {
            return Err(format!(
                "Le titre du projet {} diffère entre Info.md (« {} ») et Desktop (« {} »); aucun fichier volumineux n’a été haché.",
                identity.project_id, identity.title, stored.0
            ));
        }
        if let Some(draft_id) = stored.1.as_deref() {
            if stored.2.as_deref() != Some(identity.title.as_str())
                || stored.3.as_deref() != Some(identity.title.as_str())
            {
                return Err(format!(
                    "La liaison CapCut locale du projet {} ne respecte pas son titre exact; aucun fichier volumineux n’a été haché.",
                    identity.project_id
                ));
            }
            if !identity.draft_id.is_empty() && identity.draft_id != draft_id {
                return Err(format!(
                    "Info.md du dossier {} référence le brouillon {}, mais Desktop lie le projet {} au brouillon {}; aucun fichier volumineux n’a été haché.",
                    identity.folder_id, identity.draft_id, identity.project_id, draft_id
                ));
            }
        }
    }
    Ok(())
}

fn validate_import_artifact_projects(
    snapshot: &ImportSnapshot,
    local_app_data_root: &Path,
) -> Result<BTreeMap<String, Option<String>>, String> {
    if snapshot.artifacts.is_empty() {
        return Ok(BTreeMap::new());
    }
    let database = Database::open_at(local_app_data_root)?;
    let mut source_projects = BTreeMap::<String, (String, String, String)>::new();
    for artifact in &snapshot.artifacts {
        let value = (
            artifact.folder_id.clone(),
            artifact.project_title.clone(),
            artifact.source_draft_id.clone(),
        );
        match source_projects.get(&artifact.project_id) {
            Some(existing) if existing != &value => {
                return Err(format!(
                    "Plusieurs dossiers source associent le projectId {} à des identités différentes; l’import des artefacts est bloqué.",
                    artifact.project_id
                ));
            }
            Some(_) => {}
            None => {
                source_projects.insert(artifact.project_id.clone(), value);
            }
        }
    }
    let mut resolved = BTreeMap::new();
    for (project_id, (folder_id, source_title, source_draft_id)) in source_projects {
        let stored = database.connection.query_row(
            "SELECT p.title,l.draft_id,l.studio_title,l.capcut_title FROM projects p LEFT JOIN capcut_links l ON l.project_id=p.project_id WHERE p.project_id=?1",
            [&project_id],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?, row.get::<_, Option<String>>(2)?, row.get::<_, Option<String>>(3)?)),
        ).optional().map_err(|error| format!("Impossible de vérifier l’identité Desktop du projet {project_id} : {error}"))?
            .ok_or_else(|| format!("Le dossier {folder_id} référence le projet {project_id}, absent de la bibliothèque Desktop. Importe d’abord la copie D1 puis relance l’aperçu."))?;
        if stored.0 != source_title {
            return Err(format!(
                "Le titre du projet {project_id} diffère entre Info.md (« {source_title} ») et Desktop (« {} »); l’import des artefacts est bloqué.",
                stored.0
            ));
        }
        if let Some(draft_id) = stored.1.as_deref() {
            if stored.2.as_deref() != Some(source_title.as_str())
                || stored.3.as_deref() != Some(source_title.as_str())
            {
                return Err(format!(
                    "La liaison CapCut locale du projet {project_id} ne respecte pas le titre exact « {source_title} »; l’import des artefacts est bloqué."
                ));
            }
            if !source_draft_id.is_empty() && source_draft_id != draft_id {
                return Err(format!(
                    "Info.md du dossier {folder_id} référence le brouillon {source_draft_id}, mais Desktop lie le projet {project_id} au brouillon {draft_id}; corrige la liaison ou relance l’import sans masquer l’écart."
                ));
            }
        }
        resolved.insert(project_id, stored.1);
    }
    Ok(resolved)
}

fn build_legacy_import_plan(
    snapshot: &ImportSnapshot,
    local_app_data_root: &Path,
    destination_root: &Path,
) -> Result<LegacyImportPlan, String> {
    let database = Database::open_at(local_app_data_root)?;
    let mut artifacts = Vec::new();
    let mut operations = Vec::new();
    let mut matched_files = std::collections::HashSet::<String>::new();

    for legacy in &snapshot.legacy_work_files {
        let Some(payload) = &legacy.payload else {
            continue;
        };
        match payload {
            LegacyWorkPayload::ToolArtifact {
                artifact_id,
                project_id: source_project_id,
                tool_id,
                name,
                source_kind,
                source_mime_type,
                prompt,
                metadata,
                created_at_ms,
                updated_at_ms,
            } => {
                let Some((project_id, _)) =
                    resolve_legacy_project(source_project_id, snapshot, &database)?
                else {
                    continue;
                };
                let storage_ref = destination_root
                    .join(&legacy.relative_path)
                    .to_string_lossy()
                    .into_owned();
                let mut retained_metadata = metadata.clone();
                if !retained_metadata.is_object() {
                    retained_metadata = serde_json::json!({"source_metadata": retained_metadata});
                }
                if let Some(object) = retained_metadata.as_object_mut() {
                    object.insert(
                        "legacy_source_kind".to_owned(),
                        serde_json::Value::String(source_kind.clone()),
                    );
                    object.insert(
                        "legacy_source_mime_type".to_owned(),
                        serde_json::Value::String(source_mime_type.clone()),
                    );
                    object.insert(
                        "legacy_source_project_id".to_owned(),
                        serde_json::Value::String(source_project_id.clone()),
                    );
                    object.insert(
                        "legacy_source_relative_path".to_owned(),
                        serde_json::Value::String(legacy.source_relative_path.clone()),
                    );
                    object.insert(
                        "legacy_manifest_sha256".to_owned(),
                        serde_json::Value::String(legacy.sha256.clone()),
                    );
                    object.insert(
                        "legacy_content_is_in_manifest".to_owned(),
                        serde_json::Value::Bool(true),
                    );
                }
                artifacts.push(ArtifactRecord {
                    artifact_id: artifact_id.clone(),
                    project_id,
                    tool_id: tool_id.clone(),
                    kind: "report".to_owned(),
                    name: name.clone(),
                    mime_type: "application/json".to_owned(),
                    storage_ref,
                    sha256: legacy.sha256.clone(),
                    prompt: prompt.clone(),
                    metadata: retained_metadata,
                    created_at_ms: created_at_ms.unwrap_or_default(),
                    updated_at_ms: updated_at_ms.or(*created_at_ms).unwrap_or_default(),
                });
                matched_files.insert(legacy.source_relative_path.clone());
            }
            LegacyWorkPayload::AgentRun {
                source_project_id,
                run,
            } => {
                let Some((project_id, draft_id)) =
                    resolve_legacy_project(source_project_id, snapshot, &database)?
                else {
                    continue;
                };
                let operation_id = run
                    .get("runId")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default();
                let script_id = run
                    .get("scriptId")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default();
                if operation_id.is_empty() || script_id.is_empty() {
                    continue;
                }
                let raw_status = run
                    .get("status")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("unknown");
                let status = if matches!(raw_status, "queued" | "running") {
                    "interrupted"
                } else {
                    raw_status
                };
                let created_at_ms = run
                    .get("createdAt")
                    .and_then(legacy_timestamp_ms)
                    .unwrap_or_default();
                let started_at_ms = run.get("startedAt").and_then(legacy_timestamp_ms);
                let completed_at_ms = run.get("completedAt").and_then(legacy_timestamp_ms);
                let error = run
                    .get("error")
                    .and_then(serde_json::Value::as_str)
                    .filter(|text| !text.is_empty())
                    .map(str::to_owned);
                let archived_path = destination_root
                    .join(&legacy.relative_path)
                    .to_string_lossy()
                    .into_owned();
                operations.push(OperationRecord {
                    operation_id: operation_id.to_owned(),
                    project_id,
                    draft_id,
                    tool_id: script_id.to_owned(),
                    status: status.to_owned(),
                    settings: serde_json::json!({
                        "source": "legacy-agent-script-run",
                        "script_id": script_id,
                        "script_type": run.get("scriptType"),
                        "dry_run": run.get("dryRun"),
                    }),
                    inputs: serde_json::json!({
                        "legacy_source_relative_path": legacy.source_relative_path,
                        "legacy_archive_path": archived_path,
                        "inputs": run.get("inputs"),
                        "resources": run.get("resources"),
                        "command_preview": run.get("commandPreview"),
                    }),
                    outputs: serde_json::json!({
                        "legacy_record": run,
                        "raw_status": raw_status,
                    }),
                    error,
                    created_at_ms,
                    started_at_ms,
                    completed_at_ms,
                    duration_ms: None,
                });
                matched_files.insert(legacy.source_relative_path.clone());
            }
        }
    }
    artifacts.sort_by(|left, right| left.artifact_id.cmp(&right.artifact_id));
    operations.sort_by(|left, right| {
        (left.project_id.as_str(), left.operation_id.as_str())
            .cmp(&(right.project_id.as_str(), right.operation_id.as_str()))
    });
    Ok(LegacyImportPlan {
        unlinked_count: snapshot
            .legacy_work_files
            .len()
            .saturating_sub(matched_files.len()),
        artifacts,
        operations,
    })
}

fn resolve_legacy_project(
    source_project_id: &str,
    snapshot: &ImportSnapshot,
    database: &Database,
) -> Result<Option<(String, Option<String>)>, String> {
    if source_project_id.trim().is_empty() {
        return Ok(None);
    }
    let source_identity = snapshot.source_projects.get(source_project_id).cloned();
    let canonical_project_id = source_identity
        .as_ref()
        .map(|identity| identity.project_id.as_str())
        .unwrap_or(source_project_id);
    let stored = database.connection.query_row(
        "SELECT p.title,l.draft_id,l.studio_title,l.capcut_title FROM projects p LEFT JOIN capcut_links l ON l.project_id=p.project_id WHERE p.project_id=?1",
        [canonical_project_id],
        |row| Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?, row.get::<_, Option<String>>(2)?, row.get::<_, Option<String>>(3)?)),
    ).optional().map_err(|error| format!("Impossible de vérifier le projet de l’historique {source_project_id} : {error}"))?;
    let Some((title, draft_id, studio_title, capcut_title)) = stored else {
        return Ok(None);
    };
    if let Some(identity) = &source_identity {
        if identity.title != title {
            return Err(format!(
                "Le titre du projet {} diffère entre son dossier « {} » et Desktop (« {title} »); l’import de l’historique est bloqué.",
                identity.project_id, identity.title
            ));
        }
        if let Some(draft) = draft_id.as_deref() {
            if studio_title.as_deref() != Some(title.as_str())
                || capcut_title.as_deref() != Some(title.as_str())
            {
                return Err(format!(
                    "La liaison CapCut locale du projet {} ne respecte pas son titre exact; l’import de l’historique est bloqué.",
                    identity.project_id
                ));
            }
            if !identity.draft_id.is_empty() && identity.draft_id != draft {
                return Err(format!(
                    "Le dossier {} et la liaison Desktop ne désignent pas le même brouillon CapCut pour {}; l’import de l’historique est bloqué.",
                    identity.folder_id, identity.project_id
                ));
            }
        }
    } else if draft_id.is_some()
        && (studio_title.as_deref() != Some(title.as_str())
            || capcut_title.as_deref() != Some(title.as_str()))
    {
        return Err(format!(
            "La liaison CapCut locale du projet {canonical_project_id} ne respecte pas son titre exact; l’import de l’historique est bloqué."
        ));
    }
    Ok(Some((canonical_project_id.to_owned(), draft_id)))
}

fn relative_path_string(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn hash_regular_file(path: &Path) -> Result<(u64, String), String> {
    hash_regular_file_controlled(path, None)
}

fn hash_regular_file_controlled(
    path: &Path,
    control: Option<&DossierImportControl>,
) -> Result<(u64, String), String> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| format!("Impossible de vérifier {} : {error}", path.display()))?;
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err(format!(
            "{} n’est pas un fichier local régulier.",
            path.display()
        ));
    }
    let mut file = File::open(path)
        .map_err(|error| format!("Impossible de lire {} : {error}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut size_bytes = 0_u64;
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        if let Some(control) = control {
            control.check_cancelled()?;
            control.set_current_file(path);
        }
        let read = file
            .read(&mut buffer)
            .map_err(|error| format!("Lecture de {} impossible : {error}", path.display()))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        size_bytes = size_bytes.checked_add(read as u64).ok_or_else(|| {
            format!(
                "La taille de {} dépasse la capacité prise en charge.",
                path.display()
            )
        })?;
        if let Some(control) = control {
            control.advance_bytes(read as u64);
        }
    }
    let after = file
        .metadata()
        .map_err(|error| format!("Impossible de revérifier {} : {error}", path.display()))?;
    if after.len() != size_bytes || metadata.len() != size_bytes {
        return Err(format!(
            "{} a changé pendant la lecture de son empreinte.",
            path.display()
        ));
    }
    Ok((
        size_bytes,
        hasher
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect(),
    ))
}

fn ensure_import_parent(root: &Path, relative_parent: &Path) -> Result<PathBuf, String> {
    let root_info = fs::symlink_metadata(root).map_err(|error| {
        format!(
            "Impossible de vérifier le stockage Desktop {} : {error}",
            root.display()
        )
    })?;
    if !root_info.is_dir() || root_info.file_type().is_symlink() {
        return Err(format!(
            "Le stockage Desktop {} n’est pas un dossier local régulier.",
            root.display()
        ));
    }
    let mut current = root.to_path_buf();
    for component in relative_parent.components() {
        let std::path::Component::Normal(name) = component else {
            return Err(
                "Le chemin de destination de l’import contient un composant invalide.".to_owned(),
            );
        };
        let next = current.join(name);
        match fs::symlink_metadata(&next) {
            Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => {
                current = next
            }
            Ok(_) => {
                return Err(format!(
                    "Le chemin de destination {} contient un lien ou un élément non-dossier.",
                    next.display()
                ));
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                fs::create_dir(&next).map_err(|create_error| {
                    format!(
                        "Impossible de créer le dossier {} : {create_error}",
                        next.display()
                    )
                })?;
                current = next;
            }
            Err(error) => {
                return Err(format!(
                    "Impossible de vérifier le dossier {} : {error}",
                    next.display()
                ));
            }
        }
    }
    Ok(current)
}

fn copy_artifact_verified_controlled(
    root: &Path,
    source: &Path,
    relative_destination: &Path,
    expected_size: u64,
    expected_sha256: &str,
    control: Option<&DossierImportControl>,
) -> Result<bool, String> {
    if let Some(control) = control {
        control.check_cancelled()?;
    }
    let parent_relative = relative_destination
        .parent()
        .ok_or_else(|| "Destination d’artefact sans dossier parent.".to_owned())?;
    let parent = ensure_import_parent(root, parent_relative)?;
    let file_name = relative_destination
        .file_name()
        .ok_or_else(|| "Destination d’artefact sans nom de fichier.".to_owned())?;
    let destination = parent.join(file_name);
    if destination.exists() {
        let existing = if let Some(control) = control {
            hash_regular_file_controlled(&destination, Some(control))?
        } else {
            hash_regular_file(&destination)?
        };
        if existing == (expected_size, expected_sha256.to_owned()) {
            return Ok(false);
        }
        return Err(format!(
            "Le fichier destination existe avec un autre contenu : {}",
            destination.display()
        ));
    }
    let temporary = parent.join(format!(".import-{}.pending", Uuid::new_v4().simple()));
    let mut temporary_created = false;
    let result = (|| {
        let mut input = File::open(source)
            .map_err(|error| format!("Impossible de lire {} : {error}", source.display()))?;
        let mut output = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
            .map_err(|error| {
                format!(
                    "Impossible de préparer une copie temporaire de {} : {error}",
                    destination.display()
                )
            })?;
        temporary_created = true;
        let mut hasher = Sha256::new();
        let mut copied = 0_u64;
        let mut buffer = [0_u8; 64 * 1024];
        loop {
            if let Some(control) = control {
                control.check_cancelled()?;
                control.set_current_file(source);
            }
            let read = input
                .read(&mut buffer)
                .map_err(|error| format!("Lecture de {} impossible : {error}", source.display()))?;
            if read == 0 {
                break;
            }
            output.write_all(&buffer[..read]).map_err(|error| {
                format!("Écriture de {} impossible : {error}", temporary.display())
            })?;
            hasher.update(&buffer[..read]);
            copied = copied.checked_add(read as u64).ok_or_else(|| {
                "La copie dépasse la capacité de taille prise en charge.".to_owned()
            })?;
            if let Some(control) = control {
                control.advance_bytes(read as u64);
                control.check_cancelled()?;
            }
        }
        if let Some(control) = control {
            control.check_cancelled()?;
        }
        output.sync_all().map_err(|error| {
            format!(
                "Synchronisation de {} impossible : {error}",
                temporary.display()
            )
        })?;
        drop(output);
        let digest = hasher
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        if copied != expected_size || digest != expected_sha256 {
            return Err(format!(
                "{} a changé après l’aperçu; sa copie vérifiée est rejetée.",
                source.display()
            ));
        }
        resolve_artifact_rename_result(
            fs::rename(&temporary, &destination),
            &destination,
            expected_size,
            expected_sha256,
        )
    })();
    if temporary_created {
        finalize_artifact_temporary(result, &temporary, |path| fs::remove_file(path))
    } else {
        result
    }
}

fn finalize_artifact_temporary(
    result: Result<bool, String>,
    temporary: &Path,
    remove: impl FnOnce(&Path) -> std::io::Result<()>,
) -> Result<bool, String> {
    match (result, remove(temporary)) {
        (result, Ok(())) => result,
        (result, Err(error)) if error.kind() == std::io::ErrorKind::NotFound => result,
        (Err(primary), Err(cleanup)) => Err(format!(
            "{primary}; nettoyage de la copie temporaire {} impossible : {cleanup}",
            temporary.display()
        )),
        (Ok(imported), Err(cleanup)) => Err(format!(
            "{}; la copie temporaire {} n’a pas pu être nettoyée : {cleanup}",
            if imported {
                "L’artefact est publié"
            } else {
                "L’artefact Desktop identique est conservé"
            },
            temporary.display()
        )),
    }
}

fn resolve_artifact_rename_result(
    rename_result: std::io::Result<()>,
    destination: &Path,
    expected_size: u64,
    expected_sha256: &str,
) -> Result<bool, String> {
    let Err(rename_error) = rename_result else {
        return Ok(true);
    };
    let install_error = format!(
        "Impossible d’installer la copie vérifiée de {} : {rename_error}",
        destination.display()
    );
    match fs::symlink_metadata(destination) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Err(install_error),
        Err(error) => Err(format!(
            "{install_error}; vérification de la destination concurrente {} impossible : {error}",
            destination.display()
        )),
        Ok(_) => match hash_regular_file(destination) {
            Ok((size, digest)) if size == expected_size && digest == expected_sha256 => {
                // A concurrent importer installed the exact expected file; replay is idempotent.
                Ok(false)
            }
            Ok(_) => Err(format!(
                "{install_error}; la destination apparue pendant l’import contient un contenu différent : {}",
                destination.display()
            )),
            Err(error) => Err(format!(
                "{install_error}; vérification du contenu de la destination {} impossible : {error}",
                destination.display()
            )),
        },
    }
}

fn artifact_file_type(path: &Path) -> (&'static str, &'static str) {
    match path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "png" => ("image", "image/png"),
        "jpg" | "jpeg" => ("image", "image/jpeg"),
        "webp" => ("image", "image/webp"),
        "gif" => ("image", "image/gif"),
        "mp4" => ("video", "video/mp4"),
        "mov" => ("video", "video/quicktime"),
        "webm" => ("video", "video/webm"),
        "mp3" => ("audio", "audio/mpeg"),
        "wav" => ("audio", "audio/wav"),
        "json" => ("report", "application/json"),
        "md" => ("document", "text/markdown"),
        "txt" => ("document", "text/plain"),
        _ => ("file", "application/octet-stream"),
    }
}

fn read_bytes_regular_file(path: &Path) -> Result<Vec<u8>, String> {
    let info = fs::symlink_metadata(path)
        .map_err(|error| format!("Impossible de vérifier {} : {error}", path.display()))?;
    if !info.is_file() || info.file_type().is_symlink() {
        return Err(format!(
            "{} n'est pas un fichier local régulier.",
            path.display()
        ));
    }
    fs::read(path).map_err(|error| format!("Lecture de {} impossible : {error}", path.display()))
}

fn valid_folder_id(value: &str) -> bool {
    value.len() >= 8 && value.bytes().all(|byte| byte.is_ascii_digit())
}

fn import_group(path: &Path) -> Option<String> {
    let first = path.components().next()?.as_os_str().to_str()?;
    (valid_folder_id(first) || first == "_registry").then(|| first.to_owned())
}

fn compare_numeric_ids(left: &str, right: &str) -> std::cmp::Ordering {
    left.len().cmp(&right.len()).then_with(|| left.cmp(right))
}

fn summary_from_info(folder_id: String, info: &str) -> DossierSummary {
    let field = |label: &str| {
        info.lines()
            .find_map(|line| {
                line.strip_prefix(&format!("- {label} : "))
                    .map(|value| value.trim().trim_matches(char::from(96)).to_owned())
            })
            .unwrap_or_default()
    };
    let title = field("Titre exact du projet");
    let content_type = field("Type de contenu");
    let content_type = if matches!(
        content_type.to_lowercase().as_str(),
        "" | "à renseigner" | "à préciser" | "à classer" | "à définir" | "non classé"
    ) {
        String::new()
    } else {
        content_type
    };
    DossierSummary {
        folder_id,
        title: if title.is_empty() {
            "Titre à renseigner".to_owned()
        } else {
            title
        },
        content_type,
    }
}

fn read_regular_file(path: &Path, missing_is_empty: bool) -> Result<String, String> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if missing_is_empty && error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(String::new());
        }
        Err(error) => return Err(format!("Impossible de lire {} : {error}", path.display())),
    };
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err(format!(
            "{} n'est pas un fichier local régulier.",
            path.display()
        ));
    }
    fs::read_to_string(path)
        .map_err(|error| format!("Lecture de {} impossible : {error}", path.display()))
}

fn read_prompt_directory(
    directory: &Path,
    is_scene: bool,
    prefix: &str,
) -> Result<Vec<DossierPromptFile>, String> {
    let metadata = match fs::symlink_metadata(directory) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => {
            return Err(format!(
                "Impossible de vérifier {} : {error}",
                directory.display()
            ));
        }
    };
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Err(format!(
            "{} doit être un dossier local régulier.",
            directory.display()
        ));
    }
    let mut files = Vec::new();
    for entry in fs::read_dir(directory)
        .map_err(|error| format!("Impossible de parcourir {} : {error}", directory.display()))?
    {
        let entry = entry.map_err(|error| format!("Lecture d'un prompt impossible : {error}"))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let valid = if is_scene {
            valid_numbered_name(&name, "scene-")
        } else {
            valid_numbered_name(&name, "")
        };
        if !valid {
            continue;
        }
        let metadata = fs::symlink_metadata(entry.path()).map_err(|error| {
            format!(
                "Impossible de vérifier {} : {error}",
                entry.path().display()
            )
        })?;
        if !metadata.is_file() || metadata.file_type().is_symlink() {
            continue;
        }
        let content = fs::read_to_string(entry.path()).map_err(|error| {
            format!("Lecture de {} impossible : {error}", entry.path().display())
        })?;
        let title = content
            .lines()
            .find_map(|line| line.strip_prefix("# ").map(str::trim))
            .filter(|value| !value.is_empty())
            .unwrap_or(&name)
            .to_owned();
        files.push(DossierPromptFile {
            file_name: format!("{prefix}{name}"),
            title,
            content,
            is_scene,
        });
    }
    Ok(files)
}

fn valid_numbered_name(name: &str, prefix: &str) -> bool {
    let Some(stem) = name.strip_suffix(".md") else {
        return false;
    };
    let Some(stem) = stem.strip_prefix(prefix) else {
        return false;
    };
    let Some((digits, slug)) = stem.split_once('-') else {
        return false;
    };
    digits.len() >= 2
        && digits.bytes().all(|byte| byte.is_ascii_digit())
        && !slug.is_empty()
        && slug
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

fn prompt_sequence(name: &str) -> u64 {
    name.strip_prefix("Scenes/scene-")
        .unwrap_or(name)
        .split('-')
        .next()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0)
}

fn sha256(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or_default()
}

fn write_new_file(path: &Path, content: &[u8]) -> Result<(), String> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| {
            format!(
                "Impossible de créer {} sans écraser un fichier existant : {error}",
                path.display()
            )
        })?;
    if let Err(error) = file.write_all(content).and_then(|_| file.sync_all()) {
        drop(file);
        let primary = format!("Écriture de {} impossible : {error}", path.display());
        return Err(preserve_primary_with_cleanup(
            &primary,
            path,
            "nettoyage du fichier partiellement écrit",
            |path| fs::remove_file(path),
        ));
    }
    Ok(())
}

fn rollback_file_replacement_with(
    primary: &str,
    backup_and_target: Option<(&Path, &Path)>,
    temporary: &Path,
    mut rename: impl FnMut(&Path, &Path) -> std::io::Result<()>,
    mut remove_file: impl FnMut(&Path) -> std::io::Result<()>,
) -> Result<(), String> {
    let mut details = Vec::new();
    let mut errors = Vec::new();
    if let Some((backup, target)) = backup_and_target {
        match rename(backup, target) {
            Ok(()) => details.push(format!(
                "l’ancienne version de {} a été restaurée depuis {}",
                target.display(),
                backup.display()
            )),
            Err(error) => errors.push(format!(
                "restauration de {} depuis la sauvegarde {} impossible : {error}",
                target.display(),
                backup.display()
            )),
        }
    }
    match remove_file(temporary) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => errors.push(format!(
            "nettoyage du fichier temporaire {} impossible : {error}",
            temporary.display()
        )),
    }

    if errors.is_empty() {
        Ok(())
    } else {
        details.extend(errors);
        Err(format!("{primary}; {}", details.join("; ")))
    }
}

fn preserve_primary_with_cleanup(
    primary: &str,
    path: &Path,
    cleanup_label: &str,
    remove: impl FnOnce(&Path) -> std::io::Result<()>,
) -> String {
    match remove(path) {
        Ok(()) => primary.to_owned(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => primary.to_owned(),
        Err(error) => format!(
            "{primary}; {cleanup_label} de {} impossible : {error}",
            path.display()
        ),
    }
}

fn finish_created_dossier_index_write(
    index_result: Result<Option<String>, String>,
    destination: &Path,
    remove_created_directory: impl FnOnce(&Path) -> std::io::Result<()>,
) -> Result<Option<String>, String> {
    match index_result {
        Ok(warning) => Ok(warning),
        Err(error) => Err(preserve_primary_with_cleanup(
            &error,
            destination,
            "suppression du dossier créé après l’échec de l’index",
            remove_created_directory,
        )),
    }
}

fn remove_published_backup(path: &Path, label: &str) -> Result<(), String> {
    published_backup_cleanup_warning(path, label, |path| fs::remove_file(path)).map_or(Ok(()), Err)
}

fn published_backup_cleanup_warning(
    path: &Path,
    label: &str,
    remove_backup: impl FnOnce(&Path) -> std::io::Result<()>,
) -> Option<String> {
    match remove_backup(path) {
        Ok(()) => None,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => Some(format!(
            "{label} est publié, mais la sauvegarde temporaire {} n’a pas pu être nettoyée : {error}",
            path.display()
        )),
    }
}

fn replace_file_with_rollback(
    temporary: &Path,
    target: &Path,
    folder: &Path,
    expected_sha256: &str,
) -> Result<Option<(String, String)>, String> {
    let backup = folder.join(format!(".users-{}.backup", Uuid::new_v4()));
    let had_target = target.exists();
    if had_target {
        fs::rename(target, &backup)
            .map_err(|error| format!("Sauvegarde temporaire de users.md impossible : {error}"))?;
        let current = match read_regular_file(&backup, false) {
            Ok(current) => current,
            Err(error) => {
                rollback_file_replacement_with(
                    &error,
                    Some((&backup, target)),
                    temporary,
                    |source, destination| fs::rename(source, destination),
                    |path| fs::remove_file(path),
                )?;
                return Err(format!("{error}; l’ancienne version a été restaurée."));
            }
        };
        let current_sha256 = sha256(current.as_bytes());
        if current_sha256 != expected_sha256 {
            let primary = "Conflit users.md : le fichier a changé depuis l’aperçu; la version distante est conservée.";
            rollback_file_replacement_with(
                primary,
                Some((&backup, target)),
                temporary,
                |source, destination| fs::rename(source, destination),
                |path| fs::remove_file(path),
            )?;
            return Ok(Some((current, current_sha256)));
        }
    }
    if let Err(error) = fs::rename(temporary, target) {
        let primary = format!("Remplacement de users.md impossible : {error}");
        return match rollback_file_replacement_with(
            &primary,
            had_target.then_some((&backup, target)),
            temporary,
            |source, destination| fs::rename(source, destination),
            |path| fs::remove_file(path),
        ) {
            Ok(()) if had_target => Err(format!(
                "{primary}; l’ancienne version de {} a été restaurée.",
                target.display()
            )),
            Ok(()) => Err(primary),
            Err(error) => Err(error),
        };
    }
    if had_target {
        remove_published_backup(&backup, "users.md")?;
    }
    Ok(None)
}

fn replace_index_with_rollback(
    temporary: &Path,
    target: &Path,
    folder: &Path,
    expected_sha256: &str,
) -> Result<Option<String>, String> {
    replace_index_with_rollback_with(temporary, target, folder, expected_sha256, |path| {
        fs::remove_file(path)
    })
}

fn replace_index_with_rollback_with(
    temporary: &Path,
    target: &Path,
    folder: &Path,
    expected_sha256: &str,
    remove_backup: impl FnOnce(&Path) -> std::io::Result<()>,
) -> Result<Option<String>, String> {
    let backup = folder.join(format!(".index-{}.backup", Uuid::new_v4()));
    fs::rename(target, &backup)
        .map_err(|error| format!("Sauvegarde temporaire de Index.md impossible : {error}"))?;
    let current = match read_regular_file(&backup, false) {
        Ok(current) => current,
        Err(error) => {
            rollback_file_replacement_with(
                &error,
                Some((&backup, target)),
                temporary,
                |source, destination| fs::rename(source, destination),
                |path| fs::remove_file(path),
            )?;
            return Err(format!("{error}; l’ancienne version a été restaurée."));
        }
    };
    if sha256(current.as_bytes()) != expected_sha256 {
        let primary = "Index.md a changé pendant la création; la version précédente est conservée.";
        rollback_file_replacement_with(
            primary,
            Some((&backup, target)),
            temporary,
            |source, destination| fs::rename(source, destination),
            |path| fs::remove_file(path),
        )?;
        return Err(primary.to_owned());
    }
    if let Err(error) = fs::rename(temporary, target) {
        let primary = format!("Remplacement de Index.md impossible : {error}");
        return match rollback_file_replacement_with(
            &primary,
            Some((&backup, target)),
            temporary,
            |source, destination| fs::rename(source, destination),
            |path| fs::remove_file(path),
        ) {
            Ok(()) => Err(format!(
                "{primary}; l’ancienne version de {} a été restaurée.",
                target.display()
            )),
            Err(error) => Err(error),
        };
    }
    Ok(published_backup_cleanup_warning(
        &backup,
        "Index.md",
        remove_backup,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FailingLegacyReader;

    impl Read for FailingLegacyReader {
        fn read(&mut self, _buffer: &mut [u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("synthetic legacy read failure"))
        }
    }

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let root =
                std::env::temp_dir().join(format!("track-content-dossiers-{}", Uuid::new_v4()));
            fs::create_dir_all(root.join("00000008/Prompts/Scenes")).unwrap();
            fs::create_dir_all(root.join("00000009")).unwrap();
            fs::write(
                root.join("00000008/Info.md"),
                "- Titre exact du projet : Premier\n- Type de contenu : Tutoriel\n",
            )
            .unwrap();
            fs::write(root.join("00000008/plan.md"), "Plan initial\n").unwrap();
            fs::write(root.join("00000008/users.md"), "Avis original\n").unwrap();
            fs::write(
                root.join("00000008/Prompts/01-intro.md"),
                "# Guide\nTexte du guide",
            )
            .unwrap();
            fs::write(
                root.join("00000008/Prompts/Scenes/scene-02-demo.md"),
                "# Scène\nPrompt scène",
            )
            .unwrap();
            fs::write(
                root.join("00000009/Info.md"),
                "- Titre exact du projet : Deuxième\n",
            )
            .unwrap();
            Self(root)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn dossier_write_lock_serializes_mutations_and_releases_on_error() {
        let fixture = Fixture::new();
        let project_root = fixture.0.join("project");
        let local_app_data_root = fixture.0.join("appdata");
        fs::create_dir(&project_root).unwrap();
        let lock_path = dossier_write_lock_path(&local_app_data_root, &project_root).unwrap();
        assert!(lock_path.starts_with(&local_app_data_root));
        assert!(!lock_path.starts_with(&project_root));
        assert_eq!(
            dossier_write_lock_path(&local_app_data_root, &project_root.join(".")).unwrap(),
            lock_path,
            "aliases of the canonical registry share one lock path"
        );
        fs::write(&lock_path, b"persistent lock metadata").unwrap();

        let error = with_dossier_write_lock(
            &local_app_data_root,
            &project_root,
            || -> Result<(), String> {
                assert!(lock_path.is_file());
                let contention =
                    DossierWriteLock::acquire(&local_app_data_root, &project_root).unwrap_err();
                assert!(contention.contains("opération modifie déjà"));
                Err("synthetic write failure".to_owned())
            },
        )
        .unwrap_err();

        assert!(error.contains("synthetic write failure"));
        assert!(lock_path.is_file(), "the lock sentinel remains reusable");
        assert_eq!(
            fs::read(&lock_path).unwrap(),
            b"persistent lock metadata",
            "opening a held lock never truncates its persistent file"
        );
        assert!(
            !project_root.join(".dossier-write.lock").exists(),
            "the canonical project register stays free of lock files"
        );
        let value = with_dossier_write_lock(&local_app_data_root, &project_root, || Ok("released"))
            .expect("dropping the file handle releases the OS lock");
        assert_eq!(value, "released");
    }

    #[test]
    fn export_copy_inside_project_root_uses_the_shared_write_lock() {
        let fixture = Fixture::new();
        let store = DossierStore::new(fixture.0.clone());
        let destination = fixture.0.join("00000008/export.md");
        let _lock =
            DossierWriteLock::acquire(&store.local_app_data_root, &store.project_root).unwrap();

        let error = store.export_copy(&destination, "copy").unwrap_err();

        assert!(error.contains("opération modifie déjà"));
        assert!(!destination.exists());
    }

    #[test]
    fn rollback_preserves_primary_and_reports_restore_and_temp_cleanup_failures() {
        let backup = Path::new(".index-backup");
        let target = Path::new("Index.md");
        let temporary = Path::new(".index-pending");
        let mut restore_attempted = false;
        let mut cleanup_attempted = false;

        let error = rollback_file_replacement_with(
            "publication failed: primary cause",
            Some((backup, target)),
            temporary,
            |source, destination| {
                restore_attempted = true;
                assert_eq!(source, backup);
                assert_eq!(destination, target);
                Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "restore denied",
                ))
            },
            |path| {
                cleanup_attempted = true;
                assert_eq!(path, temporary);
                Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "cleanup denied",
                ))
            },
        )
        .unwrap_err();

        assert!(restore_attempted);
        assert!(cleanup_attempted);
        assert!(error.contains("publication failed: primary cause"));
        assert!(error.contains(".index-backup"));
        assert!(error.contains("Index.md"));
        assert!(error.contains("restore denied"));
        assert!(error.contains(".index-pending"));
        assert!(error.contains("cleanup denied"));
        assert!(!error.contains("ancienne version de Index.md a été restaurée"));
    }

    #[test]
    fn rollback_treats_missing_temporary_file_as_cleaned() {
        let backup = Path::new(".index-backup");
        let target = Path::new("Index.md");
        let temporary = Path::new(".index-pending");

        let result = rollback_file_replacement_with(
            "primary cause",
            Some((backup, target)),
            temporary,
            |_, _| Ok(()),
            |_| {
                Err(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "already gone",
                ))
            },
        );

        assert_eq!(result, Ok(()));
    }

    #[test]
    fn index_backup_cleanup_failure_keeps_published_index_and_returns_warning() {
        let fixture = Fixture::new();
        let target = fixture.0.join("Index.md");
        let temporary = fixture.0.join(".index-pending");
        fs::write(&target, "index précédent").unwrap();
        fs::write(&temporary, "nouvel index").unwrap();
        let expected_sha256 = sha256("index précédent".as_bytes());

        let result = replace_index_with_rollback_with(
            &temporary,
            &target,
            &fixture.0,
            &expected_sha256,
            |_| {
                Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "backup locked",
                ))
            },
        )
        .unwrap();

        let warning = result.expect("published index must report the cleanup warning");
        assert!(warning.contains("Index.md est publié"));
        assert!(warning.contains("backup locked"));
        assert_eq!(fs::read_to_string(&target).unwrap(), "nouvel index");
        assert!(fs::read_dir(&fixture.0).unwrap().any(|entry| {
            entry.is_ok_and(|entry| entry.file_name().to_string_lossy().starts_with(".index-"))
        }));
    }

    #[test]
    fn failed_dossier_cleanup_keeps_primary_and_reports_residual_path() {
        let destination = Path::new("project/00000012");
        let error = preserve_primary_with_cleanup(
            "Index.md write failed",
            destination,
            "suppression du dossier créé",
            |path| {
                assert_eq!(path, destination);
                Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "directory is locked",
                ))
            },
        );

        assert!(error.contains("Index.md write failed"));
        assert!(error.contains("project/00000012"));
        assert!(error.contains("directory is locked"));
    }

    #[test]
    fn published_index_cleanup_warning_keeps_created_dossier() {
        let fixture = Fixture::new();
        let destination = fixture.0.join("00000012");
        fs::create_dir(&destination).unwrap();
        fs::write(destination.join("Info.md"), "dossier publié").unwrap();
        let mut cleanup_attempted = false;

        let result = finish_created_dossier_index_write(
            Ok(Some(
                "Index.md est publié, mais le backup reste présent.".to_owned(),
            )),
            &destination,
            |_| {
                cleanup_attempted = true;
                Err(std::io::Error::other("dossier ne doit pas être supprimé"))
            },
        )
        .unwrap();

        assert_eq!(
            result.as_deref(),
            Some("Index.md est publié, mais le backup reste présent.")
        );
        assert!(!cleanup_attempted);
        assert_eq!(
            fs::read_to_string(destination.join("Info.md")).unwrap(),
            "dossier publié"
        );
    }

    #[test]
    fn failed_artifact_copy_keeps_primary_and_reports_pending_file_residue() {
        let temporary = Path::new(".import-test.pending");
        let error =
            finalize_artifact_temporary(Err("source read failed".to_owned()), temporary, |path| {
                assert_eq!(path, temporary);
                Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "cleanup denied",
                ))
            })
            .unwrap_err();

        assert!(error.contains("source read failed"));
        assert!(error.contains(".import-test.pending"));
        assert!(error.contains("cleanup denied"));
    }

    #[test]
    fn legacy_payload_reader_preserves_io_cause_and_keeps_bad_json_archivable() {
        let path = Path::new("work/agent-script-runs/broken.json");
        let error = parse_legacy_work_payload_reader(FailingLegacyReader, path).unwrap_err();
        assert!(error.contains("work/agent-script-runs/broken.json"));
        assert!(error.contains("synthetic legacy read failure"));

        let payload =
            parse_legacy_work_payload_reader(std::io::Cursor::new(b"{ invalid"), path).unwrap();
        assert!(payload.is_none());
    }

    #[test]
    fn lists_and_reads_allowlisted_documents_and_prompt_files() {
        let fixture = Fixture::new();
        let store = DossierStore::new(fixture.0.clone());
        let rows = store.list().unwrap();
        assert_eq!(
            rows.iter()
                .map(|row| row.folder_id.as_str())
                .collect::<Vec<_>>(),
            vec!["00000008", "00000009"]
        );
        assert_eq!(rows[0].content_type, "Tutoriel");
        let view = store.load("00000008").unwrap();
        assert_eq!(view.documents["plan.md"], "Plan initial\n");
        assert_eq!(view.prompt_files.len(), 2);
        assert_eq!(view.prompt_files[0].file_name, "01-intro.md");
        assert_eq!(view.prompt_files[1].file_name, "Scenes/scene-02-demo.md");
    }

    #[test]
    fn saves_users_notes_with_compare_and_swap_and_preserves_conflicting_text() {
        let fixture = Fixture::new();
        let store = DossierStore::new(fixture.0.clone());
        let initial = store.load("00000008").unwrap();
        fs::write(fixture.0.join("00000008/users.md"), "Avis modifié ailleurs").unwrap();
        let conflict = store
            .save_user_notes("00000008", "Mon texte", &initial.users_sha256)
            .unwrap();
        assert!(
            matches!(conflict, SaveUserNotesResult::Conflict { ref current_content, .. } if current_content == "Avis modifié ailleurs")
        );
        let current = store.load("00000008").unwrap();
        let saved = store
            .save_user_notes("00000008", "Mes mots exacts", &current.users_sha256)
            .unwrap();
        assert!(matches!(saved, SaveUserNotesResult::Saved { .. }));
        assert_eq!(
            store.load("00000008").unwrap().documents["users.md"],
            "Mes mots exacts"
        );
    }

    #[test]
    fn save_users_notes_refuses_to_race_a_dossier_import() {
        let fixture = Fixture::new();
        let store = DossierStore::new(fixture.0.clone());
        let initial = store.load("00000008").unwrap();
        let _lock =
            DossierWriteLock::acquire(&store.local_app_data_root, &store.project_root).unwrap();

        let error = store
            .save_user_notes("00000008", "Brouillon conservé", &initial.users_sha256)
            .unwrap_err();

        assert!(error.contains("opération modifie déjà"));
        assert_eq!(
            fs::read_to_string(fixture.0.join("00000008/users.md")).unwrap(),
            "Avis original\n"
        );
    }

    #[test]
    fn export_never_overwrites_a_file() {
        let fixture = Fixture::new();
        let store = DossierStore::new(fixture.0.clone());
        let destination = fixture.0.join("copy.md");
        store.export_copy(&destination, "copie").unwrap();
        assert_eq!(fs::read_to_string(&destination).unwrap(), "copie");
        assert!(store.export_copy(&destination, "écraser").is_err());
        assert_eq!(fs::read_to_string(destination).unwrap(), "copie");
    }

    fn linked_project(project_id: &str, title: &str, draft_id: &str) -> NativeProjectSummary {
        NativeProjectSummary {
            project_id: project_id.to_owned(),
            title: title.to_owned(),
            current_revision: 1,
            draft_id: Some(draft_id.to_owned()),
            capcut_title: Some(title.to_owned()),
        }
    }

    fn seed_native_project(store: &DossierStore, project: &NativeProjectSummary) {
        let database = Database::open_at(&store.local_app_data_root).unwrap();
        let now = now_ms();
        database.connection.execute(
            "INSERT INTO projects(project_id,title,current_revision,source,created_at_ms,updated_at_ms) VALUES(?1,?2,1,'native',?3,?3)",
            rusqlite::params![project.project_id, project.title, now],
        ).unwrap();
        database.connection.execute(
            "INSERT INTO capcut_links(project_id,draft_id,studio_title,capcut_title,linked_at_ms) VALUES(?1,?2,?3,?3,?4)",
            rusqlite::params![project.project_id, project.draft_id, project.title, now],
        ).unwrap();
    }

    #[test]
    fn project_dossier_creation_uses_max_index_and_folder_id_and_updates_native_index() {
        let fixture = Fixture::new();
        fs::create_dir_all(fixture.0.join("_registry")).unwrap();
        let source_index = "# Source index\n\n- Dernier identifiant attribué : `00000009`\n";
        fs::write(fixture.0.join("_registry/Index.md"), source_index).unwrap();
        let store = DossierStore::new(fixture.0.clone());
        let first = linked_project("project-a", "Projet natif exact", "draft-a");
        seed_native_project(&store, &first);
        let preview = store.preview_project_dossier(&first).unwrap();
        assert_eq!(
            preview.folder_id, "00000010",
            "l’ID max de l’Index l’emporte sur le nombre de dossiers"
        );
        let _lock =
            DossierWriteLock::acquire(&store.local_app_data_root, &store.project_root).unwrap();
        let lock_error = store
            .create_project_dossier(&first, &preview.folder_id, &preview.registry_fingerprint)
            .unwrap_err();
        assert!(lock_error.contains("opération modifie déjà"));
        drop(_lock);
        let report = store
            .create_project_dossier(&first, &preview.folder_id, &preview.registry_fingerprint)
            .unwrap();
        assert_eq!(report.folder_id, "00000010");
        let dossier = store.load("00000010").unwrap();
        assert!(
            dossier.documents["Info.md"].contains("Titre exact du projet : `Projet natif exact`")
        );
        assert!(dossier.documents["plan.md"].contains("## Classification et profil de production"));
        assert!(dossier.documents["plan.md"].contains("à déterminer"));
        assert_eq!(dossier.documents["users.md"], "");
        assert!(
            fs::read_to_string(fixture.0.join("Index.md"))
                .unwrap()
                .contains("Prochain identifiant : `00000011`")
        );
        assert_eq!(
            fs::read_to_string(fixture.0.join("_registry/Index.md")).unwrap(),
            source_index,
            "l’index importé reste inchangé"
        );
        let operations = Database::open_at(&store.local_app_data_root)
            .unwrap()
            .list_operations("project-a")
            .unwrap();
        assert_eq!(operations.len(), 1);
        assert_eq!(operations[0].tool_id, "dossiers");
        assert_eq!(operations[0].outputs["human_approved_in_gui"], true);

        let second = linked_project("project-b", "Deuxième projet exact", "draft-b");
        seed_native_project(&store, &second);
        let next = store.preview_project_dossier(&second).unwrap();
        assert_eq!(next.folder_id, "00000011");
        store
            .create_project_dossier(&second, &next.folder_id, &next.registry_fingerprint)
            .unwrap();
        assert!(
            store
                .load_registry_document("Index.md")
                .unwrap()
                .contains("Deuxième projet exact")
        );
    }

    #[test]
    fn project_dossier_creation_rejects_stale_registry_duplicate_links_and_title_mismatch() {
        let fixture = Fixture::new();
        fs::create_dir_all(fixture.0.join("_registry")).unwrap();
        fs::write(
            fixture.0.join("_registry/Index.md"),
            "- Dernier identifiant attribué : `00000009`\n",
        )
        .unwrap();
        let store = DossierStore::new(fixture.0.clone());
        let project = linked_project("project-a", "Projet A", "draft-a");
        seed_native_project(&store, &project);
        let preview = store.preview_project_dossier(&project).unwrap();
        fs::write(fixture.0.join("00000008/Info.md"), "- Titre exact du projet : Premier\n- Identifiant Studio (`projectId`) : `project-other`\n").unwrap();
        assert!(
            store
                .create_project_dossier(&project, &preview.folder_id, &preview.registry_fingerprint)
                .is_err()
        );
        assert!(!fixture.0.join(&preview.folder_id).exists());

        let mismatched = NativeProjectSummary {
            capcut_title: Some("Projet A modifié".to_owned()),
            ..project.clone()
        };
        assert!(
            store
                .preview_project_dossier(&mismatched)
                .unwrap_err()
                .contains("exactement identiques")
        );
        fs::write(
            fixture.0.join("00000008/Info.md"),
            "- Titre exact du projet : Premier\n- Identifiant Studio (`projectId`) : `project-a`\n",
        )
        .unwrap();
        assert!(
            store
                .preview_project_dossier(&project)
                .unwrap_err()
                .contains("possède déjà le dossier")
        );
        fs::write(fixture.0.join("00000008/Info.md"), "- Titre exact du projet : Premier\n- Identifiant Studio (`projectId`) : `project-other`\n- Identifiant CapCut (`draftId`) : `draft-a`\n").unwrap();
        assert!(
            store
                .preview_project_dossier(&project)
                .unwrap_err()
                .contains("apparaît déjà dans le dossier")
        );
    }

    #[test]
    fn concurrent_artifact_destination_with_expected_hash_is_idempotent() {
        let root = std::env::temp_dir().join(format!(
            "track-content-artifact-rename-race-{}",
            Uuid::new_v4()
        ));
        fs::create_dir_all(&root).unwrap();
        let destination = root.join("artifact.bin");
        let bytes = b"concurrent expected artifact";
        fs::write(&destination, bytes).unwrap();

        let result = resolve_artifact_rename_result(
            Err(std::io::Error::other("synthetic rename failure")),
            &destination,
            bytes.len() as u64,
            &sha256(bytes),
        );

        assert_eq!(result, Ok(false));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn concurrent_artifact_destination_hash_error_keeps_rename_and_hash_context() {
        let root = std::env::temp_dir().join(format!(
            "track-content-artifact-rename-hash-error-{}",
            Uuid::new_v4()
        ));
        let destination = root.join("artifact.bin");
        fs::create_dir_all(&destination).unwrap();

        let error = resolve_artifact_rename_result(
            Err(std::io::Error::other("synthetic rename failure")),
            &destination,
            10,
            "expected-digest",
        )
        .unwrap_err();

        assert!(error.contains("synthetic rename failure"), "{error}");
        assert!(error.contains("vérification du contenu"), "{error}");
        assert!(
            error.contains("n’est pas un fichier local régulier"),
            "{error}"
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn concurrent_artifact_destination_with_different_hash_keeps_rename_error() {
        let root = std::env::temp_dir().join(format!(
            "track-content-artifact-rename-conflict-{}",
            Uuid::new_v4()
        ));
        fs::create_dir_all(&root).unwrap();
        let destination = root.join("artifact.bin");
        fs::write(&destination, b"other content").unwrap();

        let error = resolve_artifact_rename_result(
            Err(std::io::Error::other("synthetic rename failure")),
            &destination,
            10,
            "expected-digest",
        )
        .unwrap_err();

        assert!(error.contains("synthetic rename failure"), "{error}");
        assert!(error.contains("contenu différent"), "{error}");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn imports_are_previewed_read_only_idempotent_and_keep_divergent_dossier_versions() {
        let root =
            std::env::temp_dir().join(format!("track-content-dossier-import-{}", Uuid::new_v4()));
        let source = root.join("project-source");
        let destination = root.join("desktop/project-dossiers");
        fs::create_dir_all(source.join("00000008/Prompts/Scenes")).unwrap();
        fs::create_dir_all(source.join("00000008/production/previews")).unwrap();
        fs::create_dir_all(root.join("memory")).unwrap();
        fs::write(source.join("AGENTS.md"), "Règles source\n").unwrap();
        fs::write(source.join("Index.md"), "Index source\n").unwrap();
        fs::write(root.join("memory/index.md"), "Mémoire opérationnelle\n").unwrap();
        fs::write(source.join("00000008/Info.md"), "- Titre exact du projet : `Projet test`\n- Identifiant Studio (`projectId`) : `project-a`\n- Identifiant CapCut (`draftId`) : `draft-a`\n").unwrap();
        fs::write(source.join("00000008/plan.md"), "Plan version 1\n").unwrap();
        fs::write(source.join("00000008/users.md"), "Avis utilisateur\n").unwrap();
        fs::write(
            source.join("00000008/Prompts/Scenes/scene-01-test.md"),
            "# Scène\nPrompt original",
        )
        .unwrap();
        let source_artifact = source.join("00000008/production/previews/preview.png");
        let artifact_bytes = [0_u8, 1, 2, 3, 255];
        fs::write(&source_artifact, artifact_bytes).unwrap();
        let source_plan = source.join("00000008/plan.md");
        fs::create_dir_all(&destination).unwrap();
        let store = DossierStore::new(destination.clone());
        seed_native_project(
            &store,
            &linked_project("project-a", "Projet test", "draft-a"),
        );

        let preview = store.preview_import(&source).unwrap();
        assert_eq!(preview.project_count, 1);
        assert_eq!(preview.new_projects, 1);
        assert_eq!(preview.artifact_count, 1);
        assert_eq!(
            preview.file_count, 8,
            "l’aperçu compte les documents texte et l’artefact binaire"
        );
        assert_eq!(preview.bytes, ("Règles source\nIndex source\nMémoire opérationnelle\n- Titre exact du projet : `Projet test`\n- Identifiant Studio (`projectId`) : `project-a`\n- Identifiant CapCut (`draftId`) : `draft-a`\nPlan version 1\nAvis utilisateur\n# Scène\nPrompt original".len() + artifact_bytes.len()) as u64);
        assert!(!preview.already_imported);
        fs::write(&source_plan, "Plan changé après aperçu\n").unwrap();
        assert!(
            store
                .apply_import(&source, &preview.source_fingerprint)
                .is_err()
        );
        assert!(!destination.join("00000008/Info.md").exists());
        fs::write(&source_plan, "Plan version 1\n").unwrap();
        let _lock =
            DossierWriteLock::acquire(&store.local_app_data_root, &store.project_root).unwrap();
        let lock_error = store
            .apply_import(&source, &preview.source_fingerprint)
            .unwrap_err();
        assert!(lock_error.contains("opération modifie déjà"));
        assert!(!destination.join("00000008/Info.md").exists());
        drop(_lock);
        let report = store
            .apply_import(&source, &preview.source_fingerprint)
            .unwrap();
        assert_eq!(report.projects_added, 1);
        assert_eq!(
            store.load_registry_document("Index.md").unwrap(),
            "Index source\n"
        );
        assert_eq!(
            store.load_registry_document("memory-index.md").unwrap(),
            "Mémoire opérationnelle\n"
        );
        assert_eq!(
            fs::read_to_string(&source_plan).unwrap(),
            "Plan version 1\n",
            "l'import ne modifie pas sa source"
        );
        assert_eq!(
            fs::read(&source_artifact).unwrap(),
            artifact_bytes,
            "l’import laisse les artefacts sources inchangés"
        );
        assert_eq!(
            store.load("00000008").unwrap().documents["plan.md"],
            "Plan version 1\n"
        );
        assert_eq!(
            fs::read(destination.join("00000008/production/previews/preview.png")).unwrap(),
            artifact_bytes
        );
        let imported_artifacts = Database::open_at(&store.local_app_data_root)
            .unwrap()
            .list_artifacts("project-a")
            .unwrap();
        assert_eq!(imported_artifacts.len(), 1);
        assert_eq!(imported_artifacts[0].kind, "image");
        assert_eq!(imported_artifacts[0].mime_type, "image/png");
        assert_eq!(imported_artifacts[0].sha256, sha256(&artifact_bytes));
        assert_eq!(
            imported_artifacts[0].metadata["source_relative_path"],
            "00000008/production/previews/preview.png"
        );

        fs::write(&source_plan, "Plan version 2\n").unwrap();
        let revised = store.preview_import(&source).unwrap();
        assert_eq!(revised.divergent_projects, 1);
        let report = store
            .apply_import(&source, &revised.source_fingerprint)
            .unwrap();
        assert_eq!(report.divergent_projects_preserved, 1);
        let active = store.load("00000008").unwrap();
        assert_eq!(active.documents["plan.md"], "Plan version 1\n");
        assert_eq!(active.revisions.len(), 1);
        assert_eq!(active.revisions[0].documents["plan.md"], "Plan version 2\n");
        assert!(store.preview_import(&source).unwrap().already_imported);
        assert!(
            store
                .apply_import(&source, &revised.source_fingerprint)
                .unwrap()
                .already_imported
        );
        assert_eq!(
            Database::open_at(&store.local_app_data_root)
                .unwrap()
                .list_artifacts("project-a")
                .unwrap()
                .len(),
            1,
            "les empreintes empêchent de dupliquer l’artefact à une nouvelle importation"
        );

        drop(store);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn dossier_import_cancellation_cleans_pending_copy_and_can_resume_idempotently() {
        let root = std::env::temp_dir().join(format!(
            "track-content-dossier-import-cancel-{}",
            Uuid::new_v4()
        ));
        let source = root.join("project");
        let destination = root.join("desktop/project-dossiers");
        let artifact_relative = PathBuf::from("00000008/production/previews/large.bin");
        fs::create_dir_all(source.join("00000008/production/previews")).unwrap();
        fs::create_dir_all(root.join("memory")).unwrap();
        fs::write(source.join("AGENTS.md"), "Règles source\n").unwrap();
        fs::write(source.join("Index.md"), "Index source\n").unwrap();
        fs::write(root.join("memory/index.md"), "Mémoire opérationnelle\n").unwrap();
        let info = "- Titre exact du projet : `Projet reprise`\n- Identifiant Studio (`projectId`) : `project-resume`\n- Identifiant CapCut (`draftId`) : `draft-resume`\n";
        fs::write(source.join("00000008/Info.md"), info).unwrap();
        fs::write(source.join("00000008/plan.md"), "Plan reprise\n").unwrap();
        fs::write(source.join("00000008/users.md"), "Avis\n").unwrap();
        let source_artifact = source.join(&artifact_relative);
        let source_bytes = vec![0x5a; 2 * 1024 * 1024];
        fs::write(&source_artifact, &source_bytes).unwrap();

        fs::create_dir_all(&destination).unwrap();
        let store = DossierStore::new(destination.clone());
        seed_native_project(
            &store,
            &linked_project("project-resume", "Projet reprise", "draft-resume"),
        );
        let preview = store.preview_import(&source).unwrap();
        let document_bytes = [
            "Règles source\n",
            "Index source\n",
            "Mémoire opérationnelle\n",
            info,
            "Plan reprise\n",
            "Avis\n",
        ]
        .iter()
        .map(|text| text.len() as u64)
        .sum::<u64>();
        let control = DossierImportControl::new();
        control.cancel_after_copy_bytes(document_bytes + 1);
        let error = store
            .apply_import_controlled(&source, &preview.source_fingerprint, &control)
            .unwrap_err();
        assert!(error.contains("Import annulé par l’utilisateur"));
        assert!(control.cancellation_requested());
        let progress = control.progress();
        assert!(progress.completed_bytes < progress.total_bytes);
        assert!(
            !destination.join(&artifact_relative).exists(),
            "le média temporaire ne devient pas un fichier final"
        );
        let production_destination = destination.join("00000008/production/previews");
        assert!(
            fs::read_dir(&production_destination).unwrap().all(|entry| {
                !entry
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .ends_with(".pending")
            }),
            "l’annulation supprime le fichier de transfert partiel"
        );
        assert_eq!(
            fs::read(&source_artifact).unwrap(),
            source_bytes,
            "la source reste intacte après annulation"
        );
        assert!(
            !store.preview_import(&source).unwrap().already_imported,
            "un import annulé ne crée pas de reçu final"
        );

        let resume_control = DossierImportControl::new();
        let report = store
            .apply_import_controlled(&source, &preview.source_fingerprint, &resume_control)
            .unwrap();
        assert!(!report.already_imported);
        assert_eq!(
            fs::read(destination.join(&artifact_relative)).unwrap(),
            source_bytes
        );
        let replay = store
            .apply_import_controlled(
                &source,
                &preview.source_fingerprint,
                &DossierImportControl::new(),
            )
            .unwrap();
        assert!(
            replay.already_imported,
            "le rejeu après reprise utilise le reçu idempotent"
        );

        drop(store);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn imports_legacy_work_artifacts_and_executions_and_keeps_unlinked_records_archived() {
        let root = std::env::temp_dir().join(format!(
            "track-content-legacy-work-import-{}",
            Uuid::new_v4()
        ));
        let repository = root.join("source");
        let source = repository.join("project");
        let work = repository.join("work");
        let destination = root.join("appdata/TrackContent/Desktop/project-dossiers");
        fs::create_dir_all(source.join("00000005")).unwrap();
        fs::create_dir_all(work.join("tools-artifacts/content-hash/project-a")).unwrap();
        fs::create_dir_all(work.join("tools-artifacts/content-hash/missing-project")).unwrap();
        fs::create_dir_all(work.join("agent-script-runs/content-hash/00000005")).unwrap();
        fs::create_dir_all(work.join("agent-script-runs/content-hash/cli-local")).unwrap();
        fs::write(source.join("AGENTS.md"), "Rules\n").unwrap();
        fs::write(source.join("Index.md"), "Index\n").unwrap();
        fs::write(source.join("00000005/Info.md"), "- Titre exact du projet : `Projet historique`\n- Identifiant Studio (`projectId`) : `project-a`\n- Identifiant CapCut (`draftId`) : `draft-a`\n").unwrap();
        let artifact = serde_json::json!({
            "artifactId":"legacy-artifact-1", "projectId":"project-a", "toolId":"motion",
            "name":"Image historique", "kind":"image", "mimeType":"image/png",
            "data":"data:image/png;base64,iVBORw0KGgo=", "metadata":{"scene":3},
            "createdAt":"2026-09-30T10:00:00.125Z", "updatedAt":"2026-09-30T10:01:00.000Z"
        });
        let artifact_path = work.join("tools-artifacts/content-hash/project-a/image.json");
        let artifact_bytes = serde_json::to_vec(&artifact).unwrap();
        fs::write(&artifact_path, &artifact_bytes).unwrap();
        let unlinked_artifact = serde_json::json!({
            "artifactId":"legacy-unlinked", "projectId":"missing-project", "toolId":"motion",
            "name":"Résultat sans projet", "kind":"image", "mimeType":"image/png",
            "data":"data:image/png;base64,AA==", "metadata":{}
        });
        fs::write(
            work.join("tools-artifacts/content-hash/missing-project/result.json"),
            serde_json::to_vec(&unlinked_artifact).unwrap(),
        )
        .unwrap();
        let run = serde_json::json!({
            "runId":"agent-run-history-1", "projectId":"00000005", "scriptId":"audio.voice-audition",
            "scriptType":"task", "status":"failed", "dryRun":false, "inputs":{"manifestPath":"project/00000005/production/audio.json"},
            "resources":{"memoryMiB":512}, "steps":[], "logs":[{"message":"échec historique"}],
            "createdAt":"2026-09-30T10:02:03.456Z", "startedAt":"2026-09-30T10:02:04.000Z",
            "completedAt":"2026-09-30T10:02:07.000Z", "error":"résultat vocal invalide"
        });
        let run_path = work.join("agent-script-runs/content-hash/00000005/run.json");
        let run_bytes = serde_json::to_vec(&run).unwrap();
        fs::write(&run_path, &run_bytes).unwrap();
        let unlinked_run = serde_json::json!({
            "runId":"agent-run-unlinked", "projectId":"cli-local", "scriptId":"doctor",
            "status":"completed", "createdAt":"2026-09-30T10:02:03.456Z"
        });
        fs::write(
            work.join("agent-script-runs/content-hash/cli-local/run.json"),
            serde_json::to_vec(&unlinked_run).unwrap(),
        )
        .unwrap();

        fs::create_dir_all(&destination).unwrap();
        let store = DossierStore::new(destination.clone());
        seed_native_project(
            &store,
            &linked_project("project-a", "Projet historique", "draft-a"),
        );
        let source_hashes = [
            hash_regular_file(&artifact_path).unwrap(),
            hash_regular_file(&run_path).unwrap(),
        ];
        let preview = store.preview_import(&source).unwrap();
        assert_eq!(preview.project_count, 1);
        assert_eq!(preview.legacy_artifact_count, 1);
        assert_eq!(preview.legacy_execution_count, 1);
        assert_eq!(preview.unlinked_history_count, 2);
        assert_eq!(
            preview.file_count, 7,
            "les quatre historiques archivés apparaissent dans le compte de fichiers"
        );
        let report = store
            .apply_import(&source, &preview.source_fingerprint)
            .unwrap();
        assert_eq!(report.files_added, preview.file_count);
        assert_eq!(report.legacy_artifact_count, 1);
        assert_eq!(report.legacy_execution_count, 1);
        assert_eq!(report.unlinked_history_count, 2);
        assert_eq!(
            hash_regular_file(&artifact_path).unwrap(),
            source_hashes[0],
            "l’import ne modifie pas le manifeste source"
        );
        assert_eq!(
            hash_regular_file(&run_path).unwrap(),
            source_hashes[1],
            "l’import ne modifie pas l’exécution source"
        );

        let database = Database::open_at(&store.local_app_data_root).unwrap();
        let imported_artifacts = database.list_artifacts("project-a").unwrap();
        assert_eq!(imported_artifacts.len(), 1);
        assert_eq!(imported_artifacts[0].artifact_id, "legacy-artifact-1");
        assert_eq!(imported_artifacts[0].kind, "report");
        assert_eq!(imported_artifacts[0].mime_type, "application/json");
        assert_eq!(
            imported_artifacts[0].metadata["legacy_source_kind"],
            "image"
        );
        assert!(Path::new(&imported_artifacts[0].storage_ref).is_file());
        assert_eq!(
            fs::read(imported_artifacts[0].storage_ref.clone()).unwrap(),
            artifact_bytes,
            "le manifeste source, avec sa donnée image, reste archivé sans altération"
        );
        let operations = database.list_operations("project-a").unwrap();
        let imported_run = operations
            .iter()
            .find(|operation| operation.operation_id == "agent-run-history-1")
            .unwrap();
        assert_eq!(imported_run.tool_id, "audio.voice-audition");
        assert_eq!(imported_run.status, "failed");
        assert_eq!(
            imported_run.created_at_ms,
            legacy_timestamp_ms(run.get("createdAt").unwrap()).unwrap()
        );
        assert_eq!(
            imported_run.started_at_ms,
            legacy_timestamp_ms(run.get("startedAt").unwrap())
        );
        assert_eq!(
            imported_run.completed_at_ms,
            legacy_timestamp_ms(run.get("completedAt").unwrap())
        );
        assert_eq!(
            imported_run.duration_ms, None,
            "l’import ne calcule pas une durée absente du format historique"
        );

        let second = store
            .apply_import(&source, &preview.source_fingerprint)
            .unwrap();
        assert!(second.already_imported);
        assert_eq!(database.list_artifacts("project-a").unwrap().len(), 1);
        drop(database);
        drop(store);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn imports_real_project_production_to_a_temporary_desktop_copy_when_configured() {
        let Ok(source) = std::env::var("TRACK_CONTENT_TEST_PROJECT_SOURCE") else {
            return;
        };
        let source = PathBuf::from(source);
        let root = std::env::temp_dir().join(format!(
            "track-content-dossier-real-import-{}",
            Uuid::new_v4()
        ));
        fs::create_dir_all(&root).unwrap();
        let destination = root.join("desktop/project-dossiers");
        fs::create_dir_all(&destination).unwrap();
        let memory_source = source.parent().unwrap_or(&source).join("memory/index.md");
        let memory_snapshot = root.join("source-snapshot/memory/index.md");
        fs::create_dir_all(memory_snapshot.parent().unwrap()).unwrap();
        fs::copy(&memory_source, &memory_snapshot).unwrap();
        let store = DossierStore::new(destination.clone());
        let source_entries = fs::read_dir(&source)
            .unwrap()
            .map(Result::unwrap)
            .collect::<Vec<_>>();
        for entry in &source_entries {
            let folder_id = entry.file_name().to_string_lossy().into_owned();
            if !valid_folder_id(&folder_id) || !entry.file_type().unwrap().is_dir() {
                continue;
            }
            let info = read_regular_file(&entry.path().join("Info.md"), false).unwrap();
            let project = linked_project(
                &dossier_field(&info, "Identifiant Studio (`projectId`)"),
                &dossier_field(&info, "Titre exact du projet"),
                &dossier_field(&info, "Identifiant CapCut (`draftId`)"),
            );
            assert!(
                !project.project_id.is_empty()
                    && !project.title.is_empty()
                    && !project.draft_id.as_deref().unwrap_or_default().is_empty(),
                "Info.md doit fournir l’identité exacte pour {}",
                entry.path().display()
            );
            seed_native_project(&store, &project);
        }

        let result = (|| {
            let preview = store.preview_import_with_memory_snapshot(&source, &memory_snapshot)?;
            assert_eq!(preview.project_count, 7);
            assert!(
                preview.artifact_count >= 100,
                "l’aperçu doit compter les productions binaires actuelles"
            );
            assert!(
                preview.bytes > 2_000_000_000,
                "l’aperçu doit annoncer la taille observée des productions"
            );
            let report = store.apply_import_with_memory_snapshot(
                &source,
                &preview.source_fingerprint,
                &memory_snapshot,
            )?;
            assert_eq!(report.projects_added, 7);
            assert_eq!(report.artifact_count, preview.artifact_count);
            assert_eq!(report.files_added, preview.file_count);
            let database = Database::open_at(&store.local_app_data_root)?;
            let imported_count: i64 = database
                .connection
                .query_row("SELECT COUNT(*) FROM artifacts", [], |row| row.get(0))
                .map_err(|error| format!("Lecture du catalogue importé impossible : {error}"))?;
            assert_eq!(
                imported_count,
                (preview.artifact_count + preview.legacy_artifact_count) as i64
            );
            assert!(
                database
                    .list_operations("projet-7ff0f8c8-f63b-4366-8a99-ba12c401958d")?
                    .iter()
                    .any(|operation| operation.tool_id == "dossiers"
                        && operation.settings["action"] == "import-production-artifacts")
            );
            let mut linked_run_count = 0;
            for entry in &source_entries {
                let folder_id = entry.file_name().to_string_lossy().into_owned();
                if !valid_folder_id(&folder_id)
                    || !entry
                        .file_type()
                        .map_err(|error| format!("Dossier source illisible : {error}"))?
                        .is_dir()
                {
                    continue;
                }
                let info = read_regular_file(&entry.path().join("Info.md"), false)?;
                let project_id = dossier_field(&info, "Identifiant Studio (`projectId`)");
                if project_id.is_empty() {
                    continue;
                }
                linked_run_count += database
                    .list_operations(&project_id)?
                    .iter()
                    .filter(|operation| operation.settings["source"] == "legacy-agent-script-run")
                    .count();
            }
            assert_eq!(linked_run_count, preview.legacy_execution_count);
            assert!(
                store.has_import_receipt(&preview.source_fingerprint)?,
                "le reçu de l’instantané appliqué doit rester enregistré"
            );
            Ok::<(), String>(())
        })();
        drop(store);
        let _ = fs::remove_dir_all(&root);
        result.unwrap();
    }
}
