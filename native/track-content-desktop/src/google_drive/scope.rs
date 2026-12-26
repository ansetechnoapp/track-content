//! Deterministic local project file collector and safe path/write guards.
//!
//! Mirror namespace inside each Drive project folder:
//! - `docs/...` <-> `project/<folderId>/...` (including `docs/gemini_bridge/...`)
//! - `medias/...` <-> `medias/<folderId>/...` (opt-in only)

use super::types::{DriveScopeConfig, FileSnapshot, SkippedFile};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;

pub const GEMINI_INDEX_FILE: &str = "_GEMINI_INDEX.md";
pub const SYNC_RECEIPT_RELATIVE: &str = "production/google-drive-sync-receipt.json";
pub const IMPORTED_PROPOSALS_RECEIPT_RELATIVE: &str =
    "production/google-drive-imported-proposals.json";
const MAX_DOCUMENT_BYTES: u64 = 10 * 1024 * 1024;

const ALLOWED_DOCUMENT_EXTENSIONS: &[&str] = &[
    "md", "txt", "json", "csv", "srt", "vtt", "yaml", "yml", "html", "svg", "pdf",
];

const ALLOWED_BRIDGE_IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "webp"];

const ALLOWED_MEDIA_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "svg", "gif", "mp3", "wav", "flac", "m4a", "ogg", "mp4", "mov",
    "webm", "mkv",
];

const ALLOWED_MEDIA_CATEGORIES: &[&str] = &[
    "01_sources/images",
    "01_sources/references",
    "01_sources/audio",
    "01_sources/b-roll",
    "02_generations/voix",
    "02_generations/flow_images",
    "02_generations/ai_videos",
    "04_rendus/previews_360p",
    "04_rendus/previews_240p",
];

#[derive(Clone, Debug)]
pub struct ProjectLocalRoots {
    pub folder_id: String,
    pub project_id: String,
    pub project_title: String,
    pub project_dir: PathBuf,
    pub media_dir: Option<PathBuf>,
}

#[derive(Clone, Debug, Default)]
pub struct LocalInventory {
    pub files: BTreeMap<String, FileSnapshot>,
    pub skipped: Vec<SkippedFile>,
}

impl ProjectLocalRoots {
    /// Resolves canonical `project/<folderId>` and `medias/<folderId>` for an
    /// existing folder identifier.
    pub fn discover_for_folder(folder_id: &str) -> Result<Self, String> {
        let folder_id = folder_id.trim();
        if folder_id.len() < 8
            || folder_id.len() > 32
            || !folder_id.bytes().all(|byte| byte.is_ascii_digit())
        {
            return Err(format!(
                "Identifiant de dossier canonique invalide : « {folder_id} »."
            ));
        }
        let project_root = crate::project_root::discover_canonical_project_root()?;
        let project_dir = project_root.join(folder_id);
        let metadata = fs::symlink_metadata(&project_dir).map_err(|error| {
            format!(
                "Le dossier canonique project/{folder_id} est introuvable ou illisible : {error}"
            )
        })?;
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err(format!(
                "Le dossier canonique project/{folder_id} doit être un dossier régulier."
            ));
        }
        let canonical_project_dir = project_dir
            .canonicalize()
            .map_err(|error| format!("Impossible de résoudre project/{folder_id} : {error}"))?;
        let info_path = canonical_project_dir.join("Info.md");
        let info_contents = fs::read_to_string(&info_path)
            .map_err(|error| format!("Impossible de lire project/{folder_id}/Info.md : {error}"))?;
        let project_id = parse_info_field(&info_contents, "- Identifiant Studio (`projectId`)");
        let project_title = parse_info_field(&info_contents, "- Titre de production");
        let title_fallback = if project_title.is_empty() {
            parse_info_field(&info_contents, "- Titre exact")
        } else {
            project_title
        };
        let media_root = crate::project_media_paths::resolve_media_root().ok();
        let media_dir = media_root.map(|root| root.join(folder_id));

        Ok(Self {
            folder_id: folder_id.to_owned(),
            project_id,
            project_title: if title_fallback.is_empty() {
                folder_id.to_owned()
            } else {
                title_fallback
            },
            project_dir: canonical_project_dir,
            media_dir,
        })
    }

    pub fn collect_local_inventory(
        &self,
        scope: &DriveScopeConfig,
    ) -> Result<LocalInventory, String> {
        let mut inventory = LocalInventory::default();
        if scope.include_documents || scope.export_editing_context {
            collect_documents_recursive(&self.project_dir, &self.project_dir, scope, &mut inventory)?;
        }
        if let Some(media_dir) = &self.media_dir {
            let categories = enabled_media_categories(scope);
            if !categories.is_empty() && media_dir.exists() {
                let meta = fs::symlink_metadata(media_dir).map_err(|error| {
                    format!(
                        "Hub média projet illisible ({}) : {error}",
                        media_dir.display()
                    )
                })?;
                if meta.file_type().is_symlink() || !meta.is_dir() {
                    return Err(format!(
                        "Le dossier média projet ne doit pas être un lien symbolique : {}",
                        media_dir.display()
                    ));
                }
                let max_bytes = scope.max_media_bytes();
                for category in categories {
                    let category_dir =
                        media_dir.join(category.replace('/', std::path::MAIN_SEPARATOR_STR));
                    if !category_dir.exists() {
                        continue;
                    }
                    collect_media_recursive(
                        media_dir,
                        &category_dir,
                        category,
                        max_bytes,
                        &mut inventory,
                    )?;
                }
            }
        }
        Ok(inventory)
    }

    /// Resolves a normalized mirror path (`docs/...` or `medias/...`) to a safe
    /// local destination path, rejecting traversal, symlinks, forbidden extensions,
    /// and unconfigured media categories.
    pub fn resolve_local_path_for_mirror(
        &self,
        relative_path: &str,
        scope: &DriveScopeConfig,
        allow_create_media_dir: bool,
    ) -> Result<PathBuf, String> {
        validate_mirror_relative_path(relative_path)?;
        if let Some(doc_rel) = relative_path.strip_prefix("docs/") {
            if !doc_path_enabled_in_scope(doc_rel, scope) {
                return Err("La synchronisation des documents projet est désactivée.".to_owned());
            }
            if is_excluded_doc_path(doc_rel) {
                return Err(format!(
                    "Fichier document interne exclu de la synchronisation : {relative_path}"
                ));
            }
            if !is_allowed_doc_extension(doc_rel) {
                return Err(format!(
                    "Extension de document non autorisée à l’import depuis Drive : {relative_path}"
                ));
            }
            return join_safe_subpath(&self.project_dir, doc_rel);
        }
        if let Some(media_rel) = relative_path.strip_prefix("medias/") {
            let matched_category = enabled_media_categories(scope)
                .into_iter()
                .find(|cat| media_rel.starts_with(&format!("{cat}/")));
            if matched_category.is_none() {
                return Err(format!(
                    "Catégorie média non autorisée ou désactivée dans les paramètres : {relative_path}"
                ));
            }
            if !has_allowed_extension(media_rel, ALLOWED_MEDIA_EXTENSIONS) {
                return Err(format!(
                    "Extension média non autorisée à l’import depuis Drive : {relative_path}"
                ));
            }
            let media_dir = self.media_dir.as_ref().ok_or_else(|| {
                "Hub média local indisponible pour importer des médias depuis Drive.".to_owned()
            })?;
            if allow_create_media_dir && !media_dir.exists() {
                fs::create_dir_all(media_dir).map_err(|error| {
                    format!(
                        "Impossible de préparer le dossier média du projet ({}) : {error}",
                        media_dir.display()
                    )
                })?;
            }
            return join_safe_subpath(media_dir, media_rel);
        }
        Err(format!(
            "Chemin miroir hors périmètre (doit commencer par docs/ ou medias/) : {relative_path}"
        ))
    }

    pub fn read_local_file(
        &self,
        relative_path: &str,
        scope: &DriveScopeConfig,
    ) -> Result<Vec<u8>, String> {
        let path = self.resolve_local_path_for_mirror(relative_path, scope, false)?;
        let metadata = fs::symlink_metadata(&path)
            .map_err(|error| format!("Fichier local introuvable ({relative_path}) : {error}"))?;
        if metadata.file_type().is_symlink() || !metadata.is_file() {
            return Err(format!(
                "Fichier local invalide ou lien symbolique : {relative_path}"
            ));
        }
        fs::read(&path)
            .map_err(|error| format!("Lecture locale impossible ({relative_path}) : {error}"))
    }

    pub fn write_local_file_atomic(
        &self,
        relative_path: &str,
        bytes: &[u8],
        scope: &DriveScopeConfig,
    ) -> Result<PathBuf, String> {
        let max_bytes = if relative_path.starts_with("docs/") {
            MAX_DOCUMENT_BYTES
        } else {
            scope.max_media_bytes()
        };
        if bytes.len() as u64 > max_bytes {
            return Err(format!(
                "Fichier Drive trop volumineux pour {relative_path} ({} octets > limite {} octets).",
                bytes.len(),
                max_bytes
            ));
        }
        let target = self.resolve_local_path_for_mirror(relative_path, scope, true)?;
        write_bytes_atomic(&target, bytes)?;
        Ok(target)
    }

    pub fn write_sync_receipt(&self, json_bytes: &[u8]) -> Result<PathBuf, String> {
        let target = join_safe_subpath(&self.project_dir, SYNC_RECEIPT_RELATIVE)?;
        write_bytes_atomic(&target, json_bytes)?;
        Ok(target)
    }

    pub fn safe_project_subpath(&self, relative_posix: &str) -> Result<PathBuf, String> {
        join_safe_subpath(&self.project_dir, relative_posix)
    }
}

pub fn enabled_media_categories(scope: &DriveScopeConfig) -> Vec<&'static str> {
    let mut categories = Vec::new();
    if scope.include_images_and_refs {
        categories.push("01_sources/images");
        categories.push("01_sources/references");
    }
    if scope.include_audio_and_voice {
        categories.push("01_sources/audio");
        categories.push("02_generations/voix");
    }
    if scope.include_flow_images {
        categories.push("02_generations/flow_images");
    }
    if scope.include_ai_videos {
        categories.push("02_generations/ai_videos");
    }
    if scope.include_light_previews {
        categories.push("04_rendus/previews_360p");
        categories.push("04_rendus/previews_240p");
    }
    if scope.include_broll {
        categories.push("01_sources/b-roll");
    }
    categories
}

pub fn is_protected_identity_path(relative_path: &str) -> bool {
    relative_path.eq_ignore_ascii_case("docs/Info.md")
}

pub fn is_remote_file_eligible_for_scope(
    relative_path: &str,
    size_bytes: u64,
    scope: &DriveScopeConfig,
) -> Result<(), String> {
    validate_mirror_relative_path(relative_path)?;
    if let Some(doc_rel) = relative_path.strip_prefix("docs/") {
        if !doc_path_enabled_in_scope(doc_rel, scope) {
            return Err("Synchronisation des documents désactivée.".to_owned());
        }
        if is_excluded_doc_path(doc_rel) {
            return Err("Fichier système ou journal exclu.".to_owned());
        }
        if !is_allowed_doc_extension(doc_rel) {
            return Err("Extension non autorisée dans docs/.".to_owned());
        }
        if size_bytes > MAX_DOCUMENT_BYTES {
            return Err("Document supérieur à 10 Mo.".to_owned());
        }
        return Ok(());
    }
    if let Some(media_rel) = relative_path.strip_prefix("medias/") {
        let allowed_known = ALLOWED_MEDIA_CATEGORIES
            .iter()
            .any(|cat| media_rel.starts_with(&format!("{cat}/")));
        if !allowed_known {
            return Err("Sous-dossier média non reconnu.".to_owned());
        }
        let enabled = enabled_media_categories(scope)
            .into_iter()
            .any(|cat| media_rel.starts_with(&format!("{cat}/")));
        if !enabled {
            return Err("Catégorie média désactivée dans les paramètres.".to_owned());
        }
        if !has_allowed_extension(media_rel, ALLOWED_MEDIA_EXTENSIONS) {
            return Err("Extension média non autorisée.".to_owned());
        }
        if size_bytes > scope.max_media_bytes() {
            return Err(format!(
                "Média supérieur à la limite configurée ({} Mo).",
                scope.max_media_file_mb
            ));
        }
        return Ok(());
    }
    Err("Hors namespaces docs/ et medias/.".to_owned())
}

pub fn validate_mirror_relative_path(relative_path: &str) -> Result<(), String> {
    if relative_path.is_empty() || relative_path.len() > 260 {
        return Err("Chemin relatif miroir vide ou trop long.".to_owned());
    }
    if relative_path.contains('\\') || relative_path.contains(':') || relative_path.starts_with('/')
    {
        return Err(format!("Chemin relatif miroir invalide : {relative_path}"));
    }
    for segment in relative_path.split('/') {
        if segment.is_empty()
            || segment == "."
            || segment == ".."
            || segment.starts_with(".staging")
            || segment.starts_with(".cache")
            || segment == ".git"
            || segment.chars().any(|ch| ch.is_control())
        {
            return Err(format!(
                "Segment de chemin interdit dans le miroir Drive : {relative_path}"
            ));
        }
    }
    Ok(())
}

pub fn build_conflict_copy_path(relative_path: &str, timestamp_ms: i64) -> String {
    let suffix = format!(".drive-conflict-{timestamp_ms}");
    if let Some((dir, file_name)) = relative_path.rsplit_once('/') {
        let renamed = insert_suffix_before_ext(file_name, &suffix);
        format!("{dir}/{renamed}")
    } else {
        insert_suffix_before_ext(relative_path, &suffix)
    }
}

fn insert_suffix_before_ext(file_name: &str, suffix: &str) -> String {
    if let Some((stem, ext)) = file_name.rsplit_once('.')
        && !stem.is_empty()
        && !ext.is_empty()
    {
        return format!("{stem}{suffix}.{ext}");
    }
    format!("{file_name}{suffix}")
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = File::open(path)
        .map_err(|error| format!("Impossible d’ouvrir {} : {error}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let count = file
            .read(&mut buffer)
            .map_err(|error| format!("Lecture impossible de {} : {error}", path.display()))?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

pub fn sha256_bytes(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub fn write_bytes_atomic(target: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = target
        .parent()
        .ok_or_else(|| format!("Chemin cible sans dossier parent : {}", target.display()))?;
    fs::create_dir_all(parent).map_err(|error| {
        format!(
            "Impossible de créer le dossier parent {} : {error}",
            parent.display()
        )
    })?;
    let file_name = target
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("file");
    let tmp_path = parent.join(format!(
        ".{file_name}.track-sync-{}.tmp",
        uuid::Uuid::new_v4().simple()
    ));
    let write_result = (|| -> Result<(), String> {
        let mut tmp_file = File::create(&tmp_path).map_err(|error| {
            format!(
                "Impossible de créer le fichier temporaire {} : {error}",
                tmp_path.display()
            )
        })?;
        tmp_file.write_all(bytes).map_err(|error| {
            format!(
                "Écriture temporaire échouée sur {} : {error}",
                tmp_path.display()
            )
        })?;
        tmp_file.sync_all().map_err(|error| {
            format!(
                "Synchronisation disque échouée sur {} : {error}",
                tmp_path.display()
            )
        })?;
        Ok(())
    })();
    if let Err(error) = write_result {
        let _ = fs::remove_file(&tmp_path);
        return Err(error);
    }
    if target.exists() {
        // Windows rename fails if destination already exists on some filesystems;
        // remove after tmp is fully flushed, then rename.
        if fs::rename(&tmp_path, target).is_err() {
            fs::remove_file(target).map_err(|error| {
                let _ = fs::remove_file(&tmp_path);
                format!("Remplacement impossible sur {} : {error}", target.display())
            })?;
            fs::rename(&tmp_path, target).map_err(|error| {
                let _ = fs::remove_file(&tmp_path);
                format!(
                    "Publication atomique échouée sur {} : {error}",
                    target.display()
                )
            })?;
        }
    } else if let Err(error) = fs::rename(&tmp_path, target) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!(
            "Publication atomique échouée sur {} : {error}",
            target.display()
        ));
    }
    Ok(())
}

pub fn file_modified_ms(metadata: &fs::Metadata) -> i64 {
    metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or(0)
}

fn is_gemini_bridge_doc_path(doc_rel: &str) -> bool {
    doc_rel.to_ascii_lowercase().starts_with("gemini_bridge/")
}

fn doc_path_enabled_in_scope(doc_rel: &str, scope: &DriveScopeConfig) -> bool {
    if is_gemini_bridge_doc_path(doc_rel) {
        scope.export_editing_context || scope.include_documents
    } else {
        scope.include_documents
    }
}

fn is_allowed_doc_extension(doc_rel: &str) -> bool {
    if has_allowed_extension(doc_rel, ALLOWED_DOCUMENT_EXTENSIONS) {
        return true;
    }
    is_gemini_bridge_doc_path(doc_rel)
        && has_allowed_extension(doc_rel, ALLOWED_BRIDGE_IMAGE_EXTENSIONS)
}

fn collect_documents_recursive(
    root: &Path,
    current: &Path,
    scope: &DriveScopeConfig,
    inventory: &mut LocalInventory,
) -> Result<(), String> {
    let entries = fs::read_dir(current).map_err(|error| {
        format!(
            "Lecture du dossier {} impossible : {error}",
            current.display()
        )
    })?;
    for entry in entries {
        let entry = entry.map_err(|error| error.to_string())?;
        let path = entry.path();
        let file_name = entry.file_name().to_string_lossy().into_owned();
        if is_ignored_entry_name(&file_name) {
            continue;
        }
        let metadata = fs::symlink_metadata(&path)
            .map_err(|error| format!("Métadonnées illisibles pour {} : {error}", path.display()))?;
        if metadata.file_type().is_symlink() {
            continue;
        }
        if metadata.is_dir() {
            collect_documents_recursive(root, &path, scope, inventory)?;
            continue;
        }
        if !metadata.is_file() {
            continue;
        }
        let rel = path
            .strip_prefix(root)
            .map_err(|error| error.to_string())?
            .to_string_lossy()
            .replace('\\', "/");
        if !doc_path_enabled_in_scope(&rel, scope) {
            continue;
        }
        let mirror_path = format!("docs/{rel}");
        if is_excluded_doc_path(&rel) {
            continue;
        }
        let size_bytes = metadata.len();
        if !is_allowed_doc_extension(&rel) {
            inventory.skipped.push(SkippedFile {
                relative_path: mirror_path,
                reason: "Extension non texte/document ignorée dans project/".to_owned(),
                size_bytes,
            });
            continue;
        }
        if size_bytes > MAX_DOCUMENT_BYTES {
            inventory.skipped.push(SkippedFile {
                relative_path: mirror_path,
                reason: "Document supérieur à 10 Mo ignoré".to_owned(),
                size_bytes,
            });
            continue;
        }
        let sha256 = sha256_file(&path)?;
        inventory.files.insert(
            mirror_path.clone(),
            FileSnapshot {
                relative_path: mirror_path,
                sha256,
                size_bytes,
                modified_ms: file_modified_ms(&metadata),
            },
        );
    }
    Ok(())
}

fn collect_media_recursive(
    media_root: &Path,
    current: &Path,
    category: &str,
    max_media_bytes: u64,
    inventory: &mut LocalInventory,
) -> Result<(), String> {
    let entries = fs::read_dir(current).map_err(|error| {
        format!(
            "Lecture du dossier média {} impossible : {error}",
            current.display()
        )
    })?;
    for entry in entries {
        let entry = entry.map_err(|error| error.to_string())?;
        let path = entry.path();
        let file_name = entry.file_name().to_string_lossy().into_owned();
        if is_ignored_entry_name(&file_name) {
            continue;
        }
        let metadata = fs::symlink_metadata(&path).map_err(|error| {
            format!(
                "Métadonnées média illisibles ({}) : {error}",
                path.display()
            )
        })?;
        if metadata.file_type().is_symlink() {
            continue;
        }
        if metadata.is_dir() {
            collect_media_recursive(media_root, &path, category, max_media_bytes, inventory)?;
            continue;
        }
        if !metadata.is_file() {
            continue;
        }
        let rel = path
            .strip_prefix(media_root)
            .map_err(|error| error.to_string())?
            .to_string_lossy()
            .replace('\\', "/");
        let mirror_path = format!("medias/{rel}");
        let size_bytes = metadata.len();
        if !has_allowed_extension(&rel, ALLOWED_MEDIA_EXTENSIONS) {
            inventory.skipped.push(SkippedFile {
                relative_path: mirror_path,
                reason: format!("Extension non média ignorée dans {category}"),
                size_bytes,
            });
            continue;
        }
        if size_bytes > max_media_bytes {
            inventory.skipped.push(SkippedFile {
                relative_path: mirror_path,
                reason: format!(
                    "Fichier média > {} Mo exclu pour préserver le quota Drive",
                    max_media_bytes / (1024 * 1024)
                ),
                size_bytes,
            });
            continue;
        }
        let sha256 = sha256_file(&path)?;
        inventory.files.insert(
            mirror_path.clone(),
            FileSnapshot {
                relative_path: mirror_path,
                sha256,
                size_bytes,
                modified_ms: file_modified_ms(&metadata),
            },
        );
    }
    Ok(())
}

fn join_safe_subpath(root: &Path, relative_posix: &str) -> Result<PathBuf, String> {
    let mut current = root.to_path_buf();
    for segment in relative_posix.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err(format!("Sous-chemin interdit : {relative_posix}"));
        }
        let path_segment = Path::new(segment);
        if path_segment.components().count() != 1
            || !matches!(path_segment.components().next(), Some(Component::Normal(_)))
        {
            return Err(format!("Composant de chemin invalide : {relative_posix}"));
        }
        current.push(segment);
        if let Ok(meta) = fs::symlink_metadata(&current)
            && meta.file_type().is_symlink()
        {
            return Err(format!(
                "Lien symbolique interdit sur le chemin cible : {}",
                current.display()
            ));
        }
    }
    Ok(current)
}

fn is_ignored_entry_name(name: &str) -> bool {
    name.starts_with('.')
        || name.ends_with(".tmp")
        || name.ends_with(".lock")
        || name.eq_ignore_ascii_case("desktop.ini")
        || name.eq_ignore_ascii_case("thumbs.db")
        || name.eq_ignore_ascii_case(GEMINI_INDEX_FILE)
}

fn is_excluded_doc_path(doc_rel: &str) -> bool {
    let lower = doc_rel.to_ascii_lowercase();
    lower == SYNC_RECEIPT_RELATIVE
        || lower == IMPORTED_PROPOSALS_RECEIPT_RELATIVE
        || lower == "production/lifecycle-index.json"
        || lower.ends_with(".lock")
        || lower.ends_with(".tmp")
        || lower.starts_with("hyperframes-studio/")
        || lower.contains("/.staging/")
        || lower.contains("/.cache/")
}

fn has_allowed_extension(relative_path: &str, allowlist: &[&str]) -> bool {
    Path::new(relative_path)
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| {
            let lower = ext.to_ascii_lowercase();
            allowlist.iter().any(|allowed| *allowed == lower)
        })
        .unwrap_or(false)
}

fn parse_info_field(contents: &str, prefix: &str) -> String {
    contents
        .lines()
        .find(|line| line.starts_with(prefix))
        .and_then(|line| line.split_once(" : ").map(|(_, value)| value.trim()))
        .map(|value| value.trim_matches('`').to_owned())
        .unwrap_or_default()
}
