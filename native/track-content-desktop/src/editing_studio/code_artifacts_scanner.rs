//! Project-scoped inventory and timeline reconciliation for fabrication artifacts.

use std::{
    collections::{HashMap, HashSet},
    env, fs,
    io::Read,
    path::{Component, Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::{SystemTime, UNIX_EPOCH},
};

use sha2::{Digest, Sha256};

use super::{
    ArtifactCreativeRole, ArtifactLifecycleIndex, ArtifactLifecycleStatus, Composition,
    ProjectCodeArtifactsSnapshot, ProjectStorageMetrics, ScannedProjectArtifact,
    TimelineArtifactUsage,
};
use crate::project_media_paths::ProjectMediaPaths;

const CODE_EXTENSIONS: &[&str] = &[
    "mjs", "js", "ts", "tsx", "jsx", "py", "ps1", "html", "css", "svg", "glsl", "wgsl", "frag",
    "vert", "sh", "bat", "cmd", "rs",
];
const GENERIC_CODE_STEMS: &[&str] = &["index", "main", "app", "test", "scene", "script"];
const HASH_LIMIT_BYTES: u64 = 8 * 1024 * 1024;
const MATCHING_ASSET_HASH_LIMIT_BYTES: u64 = 128 * 1024 * 1024;
const MAX_TREE_DEPTH: usize = 48;
const HASH_CACHE_MAX_ENTRIES: usize = 4096;
const HASH_CACHE_MIN_AGE_MS: i64 = 2_000;

type FingerprintHashCache = HashMap<PathBuf, (u64, i64, String)>;

static FINGERPRINT_HASH_CACHE: OnceLock<Mutex<FingerprintHashCache>> = OnceLock::new();

#[derive(Clone, Debug)]
pub struct ProjectArtifactRoots {
    pub project_id: String,
    pub folder_id: String,
    pub repository_root: PathBuf,
    pub project_directory: PathBuf,
    pub production_directory: Option<PathBuf>,
    pub media_directory: Option<PathBuf>,
    pub work_directory: Option<PathBuf>,
    pub motion_cache_directory: Option<PathBuf>,
    /// `editing-studio/<projet>/compositions` du profil Desktop : chaque montage y garde les
    /// segments déjà exportés dans `.cache/spans`.
    pub compositions_directory: Option<PathBuf>,
    pub lifecycle_index_path: PathBuf,
}

#[derive(Clone, Debug, Default)]
pub struct RenderLockState {
    pub verified: bool,
    pub lock_files: Vec<PathBuf>,
    pub warnings: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ArtifactArea {
    Production,
    MediaSource,
    MediaGeneration,
    MediaStaging,
    Work,
    MotionCache,
    SpanCache,
}

#[derive(Clone, Debug)]
struct ArtifactCandidate {
    path: PathBuf,
    relative_path: String,
    area: ArtifactArea,
    is_directory: bool,
    protected: bool,
}

#[derive(Default)]
struct ProjectIdentityTokens {
    stable: Vec<String>,
    title_slug: Option<String>,
}

impl ProjectIdentityTokens {
    fn matches_stable(&self, name: &str) -> bool {
        self.stable.iter().any(|token| name.contains(token))
    }

    fn matches_title_slug(&self, name: &str) -> bool {
        let Some(slug) = &self.title_slug else {
            return false;
        };
        name.split(|character: char| !character.is_alphanumeric())
            .any(|part| part == slug)
    }
}

impl ProjectArtifactRoots {
    pub fn for_project_id(project_id: &str) -> Result<Self, String> {
        let project_root = crate::project_root::discover_canonical_project_root()?;
        let (resolved_project_id, folder_id, media_paths) =
            match ProjectMediaPaths::for_project_id(project_id) {
                Ok(media_paths) => (
                    project_id.to_owned(),
                    media_paths.folder_id.clone(),
                    media_paths,
                ),
                Err(original_err) => {
                    // Si l'utilisateur ou l'agent a passé directement un folder_id (ex. "00000016")
                    if let Ok(dir) = safe_required_child_directory(&project_root, project_id) {
                        let info_path = dir.join("Info.md");
                        if info_path.is_file() {
                            let contents =
                                fs::read_to_string(&info_path).map_err(|e| e.to_string())?;
                            let real_id = contents
                                .lines()
                                .find(|line| line.starts_with("- Identifiant Studio (`projectId`)"))
                                .and_then(|line| {
                                    line.split_once(" : ").map(|(_, value)| value.trim())
                                })
                                .map(|value| value.trim_matches('`').to_owned())
                                .unwrap_or_default();
                            if !real_id.is_empty() {
                                let media_paths = ProjectMediaPaths::for_project_id(&real_id)?;
                                (real_id, media_paths.folder_id.clone(), media_paths)
                            } else {
                                return Err(original_err);
                            }
                        } else {
                            return Err(original_err);
                        }
                    } else {
                        return Err(original_err);
                    }
                }
            };
        let project_directory = safe_required_child_directory(&project_root, &folder_id)?;
        let repository_root = project_root
            .parent()
            .ok_or("Le registre project/ canonique n’a pas de dossier parent.")?
            .to_path_buf();
        let production_directory = safe_optional_child_directory(&project_directory, "production")?;
        let media_directory = media_paths.existing_project_directory()?;
        let work_directory = safe_optional_child_directory(&repository_root, "work")?;
        let motion_cache_directory =
            safe_optional_nested_directory(&repository_root, &[".cache", "motion"])?;
        let compositions_directory = safe_optional_nested_directory(
            &crate::desktop_data::root()?,
            &["editing-studio", &resolved_project_id, "compositions"],
        )?;
        let lifecycle_index_path = project_directory
            .join("production")
            .join("lifecycle-index.json");

        Ok(Self {
            project_id: resolved_project_id,
            folder_id,
            repository_root,
            project_directory,
            production_directory,
            media_directory,
            work_directory,
            motion_cache_directory,
            compositions_directory,
            lifecycle_index_path,
        })
    }

    fn relative_path(&self, path: &Path, area: ArtifactArea) -> Result<String, String> {
        let relative = match area {
            ArtifactArea::Production => {
                let root = self
                    .production_directory
                    .as_ref()
                    .ok_or("Le dossier production du projet est absent.")?;
                format!(
                    "production/{}",
                    slash_path(path.strip_prefix(root).map_err(|_| {
                        "L’artefact sort du dossier production autorisé.".to_owned()
                    })?)
                )
            }
            ArtifactArea::MediaSource
            | ArtifactArea::MediaGeneration
            | ArtifactArea::MediaStaging => {
                let root = self
                    .media_directory
                    .as_ref()
                    .ok_or("Le dossier média du projet est absent.")?;
                format!(
                    "medias/{}/{}",
                    self.folder_id,
                    slash_path(path.strip_prefix(root).map_err(|_| {
                        "L’artefact sort du hub média du projet.".to_owned()
                    })?)
                )
            }
            ArtifactArea::Work => {
                let root = self
                    .work_directory
                    .as_ref()
                    .ok_or("Le dossier work/ est absent.")?;
                format!(
                    "work/{}",
                    slash_path(path.strip_prefix(root).map_err(|_| {
                        "L’artefact sort du dossier work/ autorisé.".to_owned()
                    })?)
                )
            }
            ArtifactArea::MotionCache => {
                let root = self
                    .motion_cache_directory
                    .as_ref()
                    .ok_or("Le cache motion est absent.")?;
                format!(
                    ".cache/motion/{}",
                    slash_path(path.strip_prefix(root).map_err(|_| {
                        "L’artefact sort du cache motion autorisé.".to_owned()
                    })?)
                )
            }
            ArtifactArea::SpanCache => {
                let root = self
                    .compositions_directory
                    .as_ref()
                    .ok_or("Le dossier des montages est absent.")?;
                format!(
                    "compositions/{}",
                    slash_path(path.strip_prefix(root).map_err(|_| {
                        "L’artefact sort du dossier des montages autorisé.".to_owned()
                    })?)
                )
            }
        };
        Ok(relative.trim_end_matches('/').to_owned())
    }
}

pub fn scan_project_code_artifacts(
    project_id: &str,
    project_title: &str,
    compositions: &[Composition],
    timeline_verified: bool,
    local_render_active: bool,
) -> Result<ProjectCodeArtifactsSnapshot, String> {
    let roots = ProjectArtifactRoots::for_project_id(project_id)?;
    let render_state = discover_render_locks(&roots)?;
    scan_project_code_artifacts_at(
        &roots,
        project_title,
        compositions,
        timeline_verified,
        local_render_active,
        render_state,
    )
}

pub fn project_title_from_info(roots: &ProjectArtifactRoots) -> String {
    let path = roots.project_directory.join("Info.md");
    match fs::symlink_metadata(&path) {
        Ok(metadata) if metadata.is_file() && !metadata.file_type().is_symlink() => {}
        _ => return String::new(),
    }
    let contents = match fs::read_to_string(path) {
        Ok(contents) => contents,
        Err(_) => return String::new(),
    };
    contents
        .lines()
        .find_map(|line| {
            let trimmed = line.trim();
            let lower = trimmed.to_lowercase();
            if !(lower.starts_with("- titre exact")
                || lower.starts_with("- titre :")
                || lower.starts_with("- titre du projet"))
            {
                return None;
            }
            let (_, value) = trimmed.split_once(':')?;
            let value = value.trim().trim_matches('`').trim();
            (!value.is_empty() && !value.eq_ignore_ascii_case("à renseigner"))
                .then(|| value.to_owned())
        })
        .unwrap_or_default()
}

pub fn scan_project_code_artifacts_at(
    roots: &ProjectArtifactRoots,
    project_title: &str,
    compositions: &[Composition],
    timeline_verified: bool,
    local_render_active: bool,
    render_state: RenderLockState,
) -> Result<ProjectCodeArtifactsSnapshot, String> {
    let lifecycle_index = super::code_artifacts_purge::read_lifecycle_index(roots)?;
    let roles = current_roles(&lifecycle_index);
    let mut warnings = render_state.warnings.clone();
    if !timeline_verified {
        warnings
            .push("La chronologie n’a pas pu être vérifiée; toute purge reste bloquée.".to_owned());
    }

    let mut candidates = Vec::new();
    if let Some(production) = &roots.production_directory {
        collect_production_artifacts(production, roots, &mut candidates, &mut warnings)?;
    }
    if let Some(media) = &roots.media_directory {
        collect_media_artifacts(media, roots, &mut candidates, &mut warnings)?;
    }

    let identity_tokens = project_identity_tokens(roots, project_title, compositions);
    if let Some(work) = &roots.work_directory {
        collect_work_artifacts(
            work,
            roots,
            &identity_tokens,
            &mut candidates,
            &mut warnings,
        )?;
    }
    if let Some(cache) = &roots.motion_cache_directory {
        collect_motion_cache_artifacts(
            cache,
            roots,
            &identity_tokens,
            &mut candidates,
            &mut warnings,
        )?;
    }

    if let Some(directory) = &roots.compositions_directory {
        collect_orphan_spans(directory, roots, &mut candidates, &mut warnings)?;
    }

    let render_active = local_render_active || !render_state.lock_files.is_empty();
    let mut artifacts = Vec::with_capacity(candidates.len());
    for candidate in candidates {
        match make_artifact(
            candidate,
            &roots.repository_root,
            compositions,
            timeline_verified,
            render_state.verified,
            render_active,
            &render_state.lock_files,
            &roles,
        ) {
            Ok(artifact) => artifacts.push(artifact),
            Err(error) => warnings.push(error),
        }
    }
    connect_code_outputs(&mut artifacts);
    artifacts.sort_by(|left, right| {
        left.relative_project_path
            .to_lowercase()
            .cmp(&right.relative_project_path.to_lowercase())
    });
    let metrics = storage_metrics(&artifacts);

    Ok(ProjectCodeArtifactsSnapshot {
        project_id: roots.project_id.clone(),
        scanned_at_ms: now_ms(),
        timeline_verified,
        render_state_verified: render_state.verified,
        render_lock_files: render_state.lock_files,
        metrics,
        artifacts,
        warnings,
    })
}

fn is_ignored_system_file(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|value| value.to_str()) else {
        return false;
    };
    let lower = name.to_lowercase();
    matches!(
        lower.as_str(),
        ".gitkeep"
            | ".ds_store"
            | "thumbs.db"
            | "desktop.ini"
            | "lifecycle-index.json"
            | ".lifecycle-index.lock"
    ) || (lower.starts_with("lifecycle-index.") && lower.ends_with(".tmp"))
        || (lower.starts_with(".track-content-") && lower.ends_with(".lock"))
}

fn collect_production_artifacts(
    root: &Path,
    roots: &ProjectArtifactRoots,
    candidates: &mut Vec<ArtifactCandidate>,
    warnings: &mut Vec<String>,
) -> Result<(), String> {
    let mut pending = vec![(root.to_path_buf(), 0usize)];
    while let Some((directory, depth)) = pending.pop() {
        if depth > MAX_TREE_DEPTH {
            warnings.push(format!(
                "Profondeur de scan limitée : {}",
                directory.display()
            ));
            continue;
        }
        for entry in read_directory(&directory, warnings)? {
            let path = entry.path();
            let metadata = match fs::symlink_metadata(&path) {
                Ok(metadata) => metadata,
                Err(error) => {
                    warnings.push(format!("Impossible de lire {} : {error}", path.display()));
                    continue;
                }
            };
            if metadata.file_type().is_symlink() {
                warnings.push(format!("Lien symbolique ignoré : {}", path.display()));
                continue;
            }
            if metadata.is_dir() {
                let relative = slash_path(path.strip_prefix(root).unwrap_or(&path)).to_lowercase();
                if is_grouped_production_directory(&relative) {
                    if let Ok(relative_path) = roots.relative_path(&path, ArtifactArea::Production)
                    {
                        candidates.push(ArtifactCandidate {
                            path,
                            relative_path,
                            area: ArtifactArea::Production,
                            is_directory: true,
                            protected: false,
                        });
                    }
                } else {
                    pending.push((path, depth + 1));
                }
            } else if metadata.is_file() {
                if is_ignored_system_file(&path) {
                    continue;
                }
                if let Ok(relative_path) = roots.relative_path(&path, ArtifactArea::Production) {
                    candidates.push(ArtifactCandidate {
                        path,
                        relative_path,
                        area: ArtifactArea::Production,
                        is_directory: false,
                        protected: false,
                    });
                }
            }
        }
    }
    Ok(())
}

fn is_grouped_production_directory(relative: &str) -> bool {
    ["design-frames", "source-frames"]
        .iter()
        .any(|marker| relative == *marker || relative.ends_with(&format!("/{marker}")))
}

fn collect_media_artifacts(
    root: &Path,
    roots: &ProjectArtifactRoots,
    candidates: &mut Vec<ArtifactCandidate>,
    warnings: &mut Vec<String>,
) -> Result<(), String> {
    let mut pending = vec![(root.to_path_buf(), 0usize, false)];
    while let Some((directory, depth, inside_generations)) = pending.pop() {
        if depth > 8 {
            warnings.push(format!(
                "Profondeur du hub média limitée : {}",
                directory.display()
            ));
            continue;
        }
        for entry in read_directory(&directory, warnings)? {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_lowercase();
            let metadata = match fs::symlink_metadata(&path) {
                Ok(metadata) => metadata,
                Err(error) => {
                    warnings.push(format!("Impossible de lire {} : {error}", path.display()));
                    continue;
                }
            };
            if metadata.file_type().is_symlink() {
                warnings.push(format!("Lien symbolique ignoré : {}", path.display()));
                continue;
            }
            if metadata.is_dir() && name == ".staging" {
                collect_staging_children(&path, roots, candidates, warnings)?;
                continue;
            }
            if metadata.is_dir() {
                if depth == 0 && name != "02_generations" {
                    if let Ok(relative_path) = roots.relative_path(&path, ArtifactArea::MediaSource)
                    {
                        candidates.push(ArtifactCandidate {
                            path,
                            relative_path,
                            area: ArtifactArea::MediaSource,
                            is_directory: true,
                            protected: true,
                        });
                    }
                    continue;
                }
                let next_inside_generations = inside_generations || name == "02_generations";
                pending.push((path, depth + 1, next_inside_generations));
            } else if metadata.is_file() && inside_generations {
                if is_ignored_system_file(&path) {
                    continue;
                }
                if let Ok(relative_path) = roots.relative_path(&path, ArtifactArea::MediaGeneration)
                {
                    candidates.push(ArtifactCandidate {
                        path,
                        relative_path,
                        area: ArtifactArea::MediaGeneration,
                        is_directory: false,
                        protected: true,
                    });
                }
            } else if metadata.is_file() && depth == 0 {
                if is_ignored_system_file(&path) {
                    continue;
                }
                if let Ok(relative_path) = roots.relative_path(&path, ArtifactArea::MediaSource) {
                    candidates.push(ArtifactCandidate {
                        path,
                        relative_path,
                        area: ArtifactArea::MediaSource,
                        is_directory: false,
                        protected: true,
                    });
                }
            }
        }
    }
    Ok(())
}

fn collect_staging_children(
    staging_root: &Path,
    roots: &ProjectArtifactRoots,
    candidates: &mut Vec<ArtifactCandidate>,
    warnings: &mut Vec<String>,
) -> Result<(), String> {
    for entry in read_directory(staging_root, warnings)? {
        let path = entry.path();
        let metadata = match fs::symlink_metadata(&path) {
            Ok(metadata) => metadata,
            Err(error) => {
                warnings.push(format!("Impossible de lire {} : {error}", path.display()));
                continue;
            }
        };
        if metadata.file_type().is_symlink() {
            warnings.push(format!("Lien symbolique ignoré : {}", path.display()));
            continue;
        }
        if !metadata.is_dir() && !metadata.is_file() {
            continue;
        }
        if metadata.is_file() && is_ignored_system_file(&path) {
            continue;
        }
        if let Ok(relative_path) = roots.relative_path(&path, ArtifactArea::MediaStaging) {
            candidates.push(ArtifactCandidate {
                path,
                relative_path,
                area: ArtifactArea::MediaStaging,
                is_directory: metadata.is_dir(),
                protected: false,
            });
        }
    }
    Ok(())
}

fn collect_work_artifacts(
    root: &Path,
    roots: &ProjectArtifactRoots,
    identity_tokens: &ProjectIdentityTokens,
    candidates: &mut Vec<ArtifactCandidate>,
    warnings: &mut Vec<String>,
) -> Result<(), String> {
    for entry in read_directory(root, warnings)? {
        let path = entry.path();
        let metadata = match fs::symlink_metadata(&path) {
            Ok(metadata) => metadata,
            Err(error) => {
                warnings.push(format!("Impossible de lire {} : {error}", path.display()));
                continue;
            }
        };
        if metadata.file_type().is_symlink() {
            warnings.push(format!("Lien symbolique ignoré : {}", path.display()));
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_lowercase();
        let stable_match = identity_tokens.matches_stable(&name);
        let title_only_match = !stable_match && identity_tokens.matches_title_slug(&name);
        if !stable_match && !title_only_match {
            continue;
        }
        if !metadata.is_dir() && !metadata.is_file() {
            continue;
        }
        if let Ok(relative_path) = roots.relative_path(&path, ArtifactArea::Work) {
            candidates.push(ArtifactCandidate {
                path,
                relative_path,
                area: ArtifactArea::Work,
                is_directory: metadata.is_dir(),
                // A title-derived slug is useful for discovery, but too weak to
                // authorize a destructive purge by itself.
                protected: title_only_match,
            });
        }
    }
    Ok(())
}

/// Segments d'export qui ne servent plus au dernier MP4 complet de leur montage. Les autres ne
/// sont pas listés : un artefact absent du scan ne peut pas être purgé.
fn collect_orphan_spans(
    compositions_directory: &Path,
    roots: &ProjectArtifactRoots,
    candidates: &mut Vec<ArtifactCandidate>,
    warnings: &mut Vec<String>,
) -> Result<(), String> {
    for composition in read_directory(compositions_directory, warnings)? {
        let Some(spans) =
            safe_optional_nested_directory(&composition.path(), &[".cache", "spans"])?
        else {
            continue;
        };
        let active = super::native_export::span_cache::active_keys(&spans);
        for entry in read_directory(&spans, warnings)? {
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_file = entry.file_type().is_ok_and(|kind| kind.is_file());
            let Some((key, "mp4" | "m4a")) = name.split_once('.') else {
                continue;
            };
            if is_file && !active.contains(key) {
                let path = spans.join(&name);
                candidates.push(ArtifactCandidate {
                    relative_path: roots.relative_path(&path, ArtifactArea::SpanCache)?,
                    path,
                    area: ArtifactArea::SpanCache,
                    is_directory: false,
                    protected: false,
                });
            }
        }
    }
    Ok(())
}

fn collect_motion_cache_artifacts(
    root: &Path,
    roots: &ProjectArtifactRoots,
    identity_tokens: &ProjectIdentityTokens,
    candidates: &mut Vec<ArtifactCandidate>,
    warnings: &mut Vec<String>,
) -> Result<(), String> {
    let mut pending = vec![(root.to_path_buf(), 0usize)];
    while let Some((directory, depth)) = pending.pop() {
        if depth > MAX_TREE_DEPTH {
            warnings.push(format!(
                "Profondeur du cache motion limitée : {}",
                directory.display()
            ));
            continue;
        }
        for entry in read_directory(&directory, warnings)? {
            let path = entry.path();
            let metadata = match fs::symlink_metadata(&path) {
                Ok(metadata) => metadata,
                Err(error) => {
                    warnings.push(format!("Impossible de lire {} : {error}", path.display()));
                    continue;
                }
            };
            if metadata.file_type().is_symlink() {
                warnings.push(format!("Lien symbolique ignoré : {}", path.display()));
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if metadata.is_dir() {
                let stable_match = identity_tokens.matches_stable(&name);
                let title_only_match = !stable_match && identity_tokens.matches_title_slug(&name);
                if stable_match || title_only_match {
                    if let Ok(relative_path) = roots.relative_path(&path, ArtifactArea::MotionCache)
                    {
                        candidates.push(ArtifactCandidate {
                            path,
                            relative_path,
                            area: ArtifactArea::MotionCache,
                            is_directory: true,
                            protected: title_only_match,
                        });
                    }
                } else {
                    pending.push((path, depth + 1));
                }
            } else if metadata.is_file() {
                let stable_match = identity_tokens.matches_stable(&name);
                let title_only_match = !stable_match && identity_tokens.matches_title_slug(&name);
                if !stable_match && !title_only_match {
                    continue;
                }
                if let Ok(relative_path) = roots.relative_path(&path, ArtifactArea::MotionCache) {
                    candidates.push(ArtifactCandidate {
                        path,
                        relative_path,
                        area: ArtifactArea::MotionCache,
                        is_directory: false,
                        protected: title_only_match,
                    });
                }
            }
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn make_artifact(
    candidate: ArtifactCandidate,
    repository_root: &Path,
    compositions: &[Composition],
    timeline_verified: bool,
    render_state_verified: bool,
    render_active: bool,
    render_lock_files: &[PathBuf],
    roles: &HashMap<String, ArtifactCreativeRole>,
) -> Result<ScannedProjectArtifact, String> {
    let contains_source_recipe =
        candidate.is_directory && directory_contains_source_recipe(&candidate.path)?;
    let (size_bytes, modified_ms, sha256) =
        file_fingerprint_for_scan(&candidate.path, candidate.is_directory)?;
    let file_name = candidate
        .path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| candidate.relative_path.clone());
    let extension = candidate
        .path
        .extension()
        .map(|extension| extension.to_string_lossy().to_lowercase())
        .unwrap_or_else(|| {
            if candidate.is_directory {
                "dossier".to_owned()
            } else {
                String::new()
            }
        });
    let is_code = !candidate.is_directory && CODE_EXTENSIONS.contains(&extension.as_str());
    let timeline_usages = reconcile_artifact_path(
        &candidate.path,
        candidate.is_directory,
        size_bytes,
        sha256.as_deref(),
        repository_root,
        compositions,
    );
    let nearby_lock = nearby_operation_lock(&candidate.path);
    let base_status = classify_location(&candidate, is_code);
    let creative_role = roles
        .get(&candidate.relative_path)
        .copied()
        .unwrap_or(ArtifactCreativeRole::ToolingUtility);
    let job_lock = nearby_lock
        .clone()
        .or_else(|| render_lock_files.first().cloned());

    let (status, purgeable, purge_block_reason) = if !timeline_verified {
        (
            ArtifactLifecycleStatus::ExecutionStateUnknown {
                reason: "Les chronologies du projet ne sont pas chargées.".to_owned(),
            },
            false,
            Some("Vérification timeline indisponible.".to_owned()),
        )
    } else if !render_state_verified {
        (
            ArtifactLifecycleStatus::ExecutionStateUnknown {
                reason: "Les baux de rendu n’ont pas pu être vérifiés.".to_owned(),
            },
            false,
            Some("Vérification des calculs indisponible.".to_owned()),
        )
    } else if render_active || nearby_lock.is_some() {
        (
            ArtifactLifecycleStatus::ActiveJobRunning {
                lock_file: job_lock,
            },
            false,
            Some("Un calcul ou un bail de rendu est actif.".to_owned()),
        )
    } else if !timeline_usages.is_empty() {
        (
            ArtifactLifecycleStatus::ActiveInTimeline,
            false,
            Some("Ce fichier est utilisé dans une ou plusieurs chronologies.".to_owned()),
        )
    } else if candidate.protected || is_code || contains_source_recipe {
        let reason = if is_code {
            "Le code source est conservé par défaut.".to_owned()
        } else if contains_source_recipe {
            "Le dossier contient des recettes de sources protégées.".to_owned()
        } else if candidate.protected
            && matches!(
                candidate.area,
                ArtifactArea::Work | ArtifactArea::MotionCache
            )
        {
            "Le nom correspond au titre du projet seulement; un identifiant stable est requis pour autoriser la purge.".to_owned()
        } else {
            "Les fichiers générés du hub Médias restent gérés dans Médias.".to_owned()
        };
        (
            if is_code {
                ArtifactLifecycleStatus::SourceRecipe {
                    engine: detect_engine(&extension, &candidate.path),
                }
            } else {
                ArtifactLifecycleStatus::ProtectedProjectFile {
                    reason: reason.clone(),
                }
            },
            false,
            Some(reason),
        )
    } else {
        let purgeable = base_status.is_purge_candidate();
        let reason = (!purgeable).then(|| {
            "Cet élément ne se trouve pas dans un emplacement temporaire autorisé.".to_owned()
        });
        (base_status, purgeable, reason)
    };

    let id = artifact_id(&candidate.relative_path);
    let generated_outputs = Vec::new();
    let produced_by_code = None;
    Ok(ScannedProjectArtifact {
        id,
        absolute_path: candidate.path,
        relative_project_path: candidate.relative_path,
        file_name,
        extension,
        size_bytes,
        modified_ms,
        sha256,
        is_code,
        is_directory: candidate.is_directory,
        creative_role,
        status,
        timeline_usages,
        generated_outputs,
        produced_by_code,
        purgeable,
        purge_block_reason,
    })
}

fn classify_location(candidate: &ArtifactCandidate, is_code: bool) -> ArtifactLifecycleStatus {
    if is_code {
        return ArtifactLifecycleStatus::SourceRecipe {
            engine: detect_engine(
                candidate
                    .path
                    .extension()
                    .and_then(|value| value.to_str())
                    .unwrap_or(""),
                &candidate.path,
            ),
        };
    }
    let relative = candidate.relative_path.to_lowercase();
    let production_staging = candidate.area == ArtifactArea::Production
        && ["design-frames", "source-frames"].iter().any(|marker| {
            relative == *marker
                || relative.starts_with(&format!("{marker}/"))
                || relative.contains(&format!("/{marker}/"))
                || relative.ends_with(&format!("/{marker}"))
        });
    let production_preview = candidate.area == ArtifactArea::Production
        && (relative.starts_with("pixi-preview/renders/")
            || relative == "pixi-preview/renders"
            || relative.contains("/pixi-preview/renders/"));
    if candidate.area == ArtifactArea::MediaStaging
        || candidate.area == ArtifactArea::Work
        || production_staging
    {
        ArtifactLifecycleStatus::IntermediateStaging
    } else if matches!(candidate.area, ArtifactArea::MotionCache | ArtifactArea::SpanCache)
        || production_preview
    {
        ArtifactLifecycleStatus::OrphanUnreferenced
    } else {
        ArtifactLifecycleStatus::ProtectedProjectFile {
            reason: "Fichier de production hors des emplacements temporaires autorisés.".to_owned(),
        }
    }
}

fn reconcile_artifact_path(
    path: &Path,
    is_directory: bool,
    size_bytes: u64,
    sha256: Option<&str>,
    repository_root: &Path,
    compositions: &[Composition],
) -> Vec<TimelineArtifactUsage> {
    let normalized_target = normalized_path(path);
    let target_prefix = format!("{}/", normalized_target.trim_end_matches('/'));
    let target_file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_lowercase());
    let mut lazy_large_hash: Option<Option<String>> = None;
    let mut lazy_dir_children: Option<HashMap<String, Vec<PathBuf>>> = None;

    let mut usages = Vec::new();
    let mut seen = HashSet::new();
    for composition in compositions {
        for asset in &composition.assets {
            let asset_path = resolve_asset_path(&asset.path, repository_root);
            let normalized_asset = normalized_path(&asset_path);
            let path_match = if is_directory {
                normalized_asset == normalized_target
                    || normalized_asset.starts_with(&target_prefix)
            } else {
                normalized_asset == normalized_target
            };
            let hash_match = if path_match || asset.sha256.is_empty() {
                false
            } else if !is_directory {
                if let Some(value) = sha256 {
                    value.eq_ignore_ascii_case(&asset.sha256)
                } else if size_bytes <= MATCHING_ASSET_HASH_LIMIT_BYTES
                    && file_name_matches_asset(target_file_name.as_deref(), asset)
                {
                    let computed = lazy_large_hash.get_or_insert_with(|| {
                        cached_file_hash(path, MATCHING_ASSET_HASH_LIMIT_BYTES)
                    });
                    computed
                        .as_deref()
                        .is_some_and(|value| value.eq_ignore_ascii_case(&asset.sha256))
                } else {
                    false
                }
            } else {
                let children =
                    lazy_dir_children.get_or_insert_with(|| collect_directory_files_by_name(path));
                directory_has_matching_asset_hash(children, asset)
            };
            if !path_match && !hash_match {
                continue;
            }
            for clip in composition
                .video_clips
                .iter()
                .filter(|clip| clip.asset_id == asset.asset_id)
            {
                push_timeline_usage(
                    &mut usages,
                    &mut seen,
                    composition,
                    &clip.clip_id,
                    &clip.track_id,
                    clip.start_us,
                    clip.duration_us,
                );
            }
            for clip in composition
                .image_clips
                .iter()
                .filter(|clip| clip.asset_id == asset.asset_id)
            {
                push_timeline_usage(
                    &mut usages,
                    &mut seen,
                    composition,
                    &clip.clip_id,
                    &clip.track_id,
                    clip.start_us,
                    clip.duration_us,
                );
            }
            for clip in composition
                .audio_clips
                .iter()
                .filter(|clip| clip.asset_id == asset.asset_id)
            {
                push_timeline_usage(
                    &mut usages,
                    &mut seen,
                    composition,
                    &clip.clip_id,
                    &clip.track_id,
                    clip.start_us,
                    clip.duration_us,
                );
            }
            for sequencer in &composition.image_sequencers {
                let mut slot_start_us = sequencer.start_us;
                for slot in &sequencer.slots {
                    if slot.asset_id.as_deref() == Some(asset.asset_id.as_str()) {
                        let clip_id = format!("{}:{}", sequencer.instance_id, slot.slot_id);
                        push_timeline_usage(
                            &mut usages,
                            &mut seen,
                            composition,
                            &clip_id,
                            &sequencer.track_id,
                            slot_start_us,
                            slot.duration_us,
                        );
                    }
                    slot_start_us = slot_start_us.saturating_add(slot.duration_us);
                }
            }
        }
    }
    usages.sort_by(|left, right| {
        left.chronology_name
            .cmp(&right.chronology_name)
            .then(left.time_us.cmp(&right.time_us))
    });
    usages
}

fn resolve_asset_path(raw: &str, repository_root: &Path) -> PathBuf {
    let trimmed = raw.trim();
    let stripped = if let Some(rest) = trimmed.strip_prefix("file:///") {
        if cfg!(windows) {
            rest
        } else {
            &trimmed["file://".len()..]
        }
    } else {
        trimmed
    };
    let path = PathBuf::from(stripped);
    if path.is_absolute() {
        path
    } else {
        repository_root.join(path)
    }
}

fn file_name_matches_asset(
    candidate_lower_name: Option<&str>,
    asset: &super::CompositionAsset,
) -> bool {
    let Some(candidate_name) = candidate_lower_name else {
        return false;
    };
    if !asset.name.is_empty() && asset.name.to_lowercase() == candidate_name {
        return true;
    }
    Path::new(&asset.path)
        .file_name()
        .map(|name| name.to_string_lossy().to_lowercase())
        .is_some_and(|name| name == candidate_name)
}

fn collect_directory_files_by_name(root: &Path) -> HashMap<String, Vec<PathBuf>> {
    let mut by_name: HashMap<String, Vec<PathBuf>> = HashMap::new();
    let mut pending = vec![(root.to_path_buf(), 0usize)];
    while let Some((directory, depth)) = pending.pop() {
        if depth > MAX_TREE_DEPTH {
            continue;
        }
        let Ok(entries) = fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.flatten() {
            let child = entry.path();
            let Ok(metadata) = fs::symlink_metadata(&child) else {
                continue;
            };
            if metadata.file_type().is_symlink() {
                continue;
            }
            if metadata.is_dir() {
                pending.push((child, depth + 1));
            } else if metadata.is_file()
                && let Some(name) = child.file_name()
            {
                by_name
                    .entry(name.to_string_lossy().to_lowercase())
                    .or_default()
                    .push(child);
            }
        }
    }
    by_name
}

fn directory_has_matching_asset_hash(
    children: &HashMap<String, Vec<PathBuf>>,
    asset: &super::CompositionAsset,
) -> bool {
    let mut candidate_names = Vec::with_capacity(2);
    if !asset.name.is_empty() {
        candidate_names.push(asset.name.to_lowercase());
    }
    if let Some(path_name) = Path::new(&asset.path)
        .file_name()
        .map(|name| name.to_string_lossy().to_lowercase())
        && !candidate_names.contains(&path_name)
    {
        candidate_names.push(path_name);
    }
    for name in candidate_names {
        let Some(paths) = children.get(&name) else {
            continue;
        };
        for child_path in paths {
            if cached_file_hash(child_path, MATCHING_ASSET_HASH_LIMIT_BYTES)
                .as_deref()
                .is_some_and(|digest| digest.eq_ignore_ascii_case(&asset.sha256))
            {
                return true;
            }
        }
    }
    false
}

fn cached_file_hash(path: &Path, limit_bytes: u64) -> Option<String> {
    let metadata = fs::symlink_metadata(path).ok()?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return None;
    }
    let size = metadata.len();
    if size > limit_bytes {
        return None;
    }
    let modified = modified_ms(&metadata);
    let eligible_for_cache = now_ms().saturating_sub(modified) >= HASH_CACHE_MIN_AGE_MS;
    if eligible_for_cache
        && let Some(cached) = lookup_cached_hash(path, size, modified)
    {
        return Some(cached);
    }
    let computed = hash_file(path).ok()?;
    if eligible_for_cache {
        store_cached_hash(path, size, modified, &computed);
    }
    Some(computed)
}

fn push_timeline_usage(
    usages: &mut Vec<TimelineArtifactUsage>,
    seen: &mut HashSet<(String, String)>,
    composition: &Composition,
    clip_id: &str,
    track_id: &str,
    time_us: i64,
    duration_us: i64,
) {
    if !seen.insert((composition.composition_id.clone(), clip_id.to_owned())) {
        return;
    }
    let track_name = composition
        .tracks
        .iter()
        .find(|track| track.track_id == track_id)
        .map(|track| track.name.clone())
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| track_id.to_owned());
    usages.push(TimelineArtifactUsage {
        composition_id: composition.composition_id.clone(),
        chronology_name: composition.name.clone(),
        clip_id: clip_id.to_owned(),
        track_id: track_id.to_owned(),
        track_name,
        time_us,
        duration_us,
    });
}

fn current_roles(index: &ArtifactLifecycleIndex) -> HashMap<String, ArtifactCreativeRole> {
    let mut roles = HashMap::new();
    for event in &index.events {
        if event.action == super::ArtifactLifecycleAction::RoleClassified
            && let Some(role) = event.creative_role
        {
            roles.insert(event.relative_path.clone(), role);
        }
    }
    roles
}

fn project_identity_tokens(
    roots: &ProjectArtifactRoots,
    title: &str,
    compositions: &[Composition],
) -> ProjectIdentityTokens {
    let mut tokens = HashSet::new();
    tokens.insert(roots.folder_id.to_lowercase());
    tokens.insert(roots.project_id.to_lowercase());
    // Match one title slug for discovery only. It never establishes enough
    // project ownership to authorize a purge by itself.
    let slug_source = title
        .split([':', '—', '–', '|'])
        .next()
        .unwrap_or(title);
    let title_slug = slug_source
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| word.chars().count() >= 5)
        .next_back()
        .map(str::to_lowercase);
    for composition in compositions {
        if !composition.composition_id.trim().is_empty() {
            tokens.insert(composition.composition_id.to_lowercase());
        }
        for asset in &composition.assets {
            if asset.sha256.len() >= 8 {
                tokens.insert(asset.sha256[..8].to_lowercase());
            }
        }
    }
    ProjectIdentityTokens {
        stable: tokens.into_iter().collect(),
        title_slug,
    }
}

fn storage_metrics(artifacts: &[ScannedProjectArtifact]) -> ProjectStorageMetrics {
    let mut metrics = ProjectStorageMetrics::default();
    for artifact in artifacts {
        metrics.total_project_bytes = metrics
            .total_project_bytes
            .saturating_add(artifact.size_bytes);
        if artifact.is_code {
            metrics.code_files_count += 1;
            metrics.code_total_bytes = metrics.code_total_bytes.saturating_add(artifact.size_bytes);
        }
        if !artifact.timeline_usages.is_empty() {
            metrics.active_timeline_bytes = metrics
                .active_timeline_bytes
                .saturating_add(artifact.size_bytes);
        }
        if artifact.purgeable {
            if matches!(artifact.status, ArtifactLifecycleStatus::OrphanUnreferenced) {
                metrics.purgeable_orphan_bytes = metrics
                    .purgeable_orphan_bytes
                    .saturating_add(artifact.size_bytes);
            } else {
                metrics.purgeable_temp_bytes = metrics
                    .purgeable_temp_bytes
                    .saturating_add(artifact.size_bytes);
            }
            metrics.total_purgeable_bytes = metrics
                .total_purgeable_bytes
                .saturating_add(artifact.size_bytes);
        }
    }
    metrics
}

pub fn directory_contains_source_recipe(path: &Path) -> Result<bool, String> {
    let mut pending = vec![(path.to_path_buf(), 0usize)];
    while let Some((directory, depth)) = pending.pop() {
        if depth > MAX_TREE_DEPTH {
            return Err(format!(
                "Profondeur de vérification des recettes dépassée : {}",
                directory.display()
            ));
        }
        let entries = fs::read_dir(&directory).map_err(|error| {
            format!(
                "Dossier de purge illisible {} : {error}",
                directory.display()
            )
        })?;
        for entry in entries {
            let entry = entry.map_err(|error| {
                format!(
                    "Entrée de dossier de purge illisible dans {} : {error}",
                    directory.display()
                )
            })?;
            let metadata = fs::symlink_metadata(entry.path()).map_err(|error| {
                format!(
                    "Entrée de purge illisible {} : {error}",
                    entry.path().display()
                )
            })?;
            if metadata.file_type().is_symlink() {
                return Ok(true);
            }
            if metadata.is_dir() {
                pending.push((entry.path(), depth + 1));
            } else if !metadata.is_file()
                || entry
                    .path()
                    .extension()
                    .and_then(|extension| extension.to_str())
                    .is_some_and(|extension| {
                        CODE_EXTENSIONS.contains(&extension.to_lowercase().as_str())
                    })
            {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// Computes a fresh fingerprint directly from disk (uncached, fail-closed for purge checks).
pub fn file_fingerprint(
    path: &Path,
    is_directory: bool,
) -> Result<(u64, i64, Option<String>), String> {
    file_fingerprint_impl(path, is_directory, false)
}

/// Computes a fingerprint for periodic inventory scans, reusing cached SHA-256 digests
/// when the file has not been modified recently and `(size_bytes, modified_ms)` match.
fn file_fingerprint_for_scan(
    path: &Path,
    is_directory: bool,
) -> Result<(u64, i64, Option<String>), String> {
    file_fingerprint_impl(path, is_directory, true)
}

fn file_fingerprint_impl(
    path: &Path,
    is_directory: bool,
    allow_cache: bool,
) -> Result<(u64, i64, Option<String>), String> {
    if is_directory {
        let (bytes, modified) = tree_fingerprint(path, 0)?;
        return Ok((bytes, modified, None));
    }
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| format!("Impossible de lire {} : {error}", path.display()))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(format!(
            "L’artefact n’est plus un fichier ordinaire : {}",
            path.display()
        ));
    }
    let size = metadata.len();
    let modified = modified_ms(&metadata);
    let hash = if size <= HASH_LIMIT_BYTES {
        let eligible_for_cache =
            allow_cache && now_ms().saturating_sub(modified) >= HASH_CACHE_MIN_AGE_MS;
        if eligible_for_cache
            && let Some(cached) = lookup_cached_hash(path, size, modified)
        {
            Some(cached)
        } else {
            let computed = hash_file(path)?;
            if eligible_for_cache {
                store_cached_hash(path, size, modified, &computed);
            }
            Some(computed)
        }
    } else {
        None
    };
    Ok((size, modified, hash))
}

fn lookup_cached_hash(path: &Path, size: u64, modified: i64) -> Option<String> {
    let cache = FINGERPRINT_HASH_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let guard = cache.lock().ok()?;
    guard
        .get(path)
        .filter(|(cached_size, cached_modified, _)| {
            *cached_size == size && *cached_modified == modified
        })
        .map(|(_, _, hash)| hash.clone())
}

fn store_cached_hash(path: &Path, size: u64, modified: i64, hash: &str) {
    let cache = FINGERPRINT_HASH_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(mut guard) = cache.lock() {
        if guard.len() >= HASH_CACHE_MAX_ENTRIES {
            guard.clear();
        }
        guard.insert(path.to_path_buf(), (size, modified, hash.to_owned()));
    }
}

fn tree_fingerprint(path: &Path, depth: usize) -> Result<(u64, i64), String> {
    if depth > MAX_TREE_DEPTH {
        return Err(format!(
            "Profondeur de dossier excessive : {}",
            path.display()
        ));
    }
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| format!("Impossible de lire {} : {error}", path.display()))?;
    if metadata.file_type().is_symlink() {
        return Err(format!(
            "Lien symbolique interdit dans un dossier artefact : {}",
            path.display()
        ));
    }
    if metadata.is_file() {
        return Ok((metadata.len(), modified_ms(&metadata)));
    }
    if !metadata.is_dir() {
        return Ok((0, modified_ms(&metadata)));
    }
    let mut bytes = 0u64;
    let mut latest = modified_ms(&metadata);
    for entry in fs::read_dir(path)
        .map_err(|error| format!("Impossible de lire {} : {error}", path.display()))?
    {
        let entry = entry.map_err(|error| format!("Entrée de dossier illisible : {error}"))?;
        let child = entry.path();
        let (child_bytes, child_latest) = tree_fingerprint(&child, depth + 1)?;
        bytes = bytes.saturating_add(child_bytes);
        latest = latest.max(child_latest);
    }
    Ok((bytes, latest))
}

fn hash_file(path: &Path) -> Result<String, String> {
    let mut file = fs::File::open(path)
        .map_err(|error| format!("Impossible d’ouvrir {} : {error}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let count = file
            .read(&mut buffer)
            .map_err(|error| format!("Impossible de lire {} : {error}", path.display()))?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn nearby_operation_lock(path: &Path) -> Option<PathBuf> {
    let parent = path.parent()?;
    for name in [".render.lock", ".active.lock", "render.lock"] {
        let candidate = parent.join(name);
        if fs::symlink_metadata(&candidate)
            .is_ok_and(|metadata| metadata.is_file() && !metadata.file_type().is_symlink())
        {
            return Some(candidate);
        }
    }
    let sidecar = PathBuf::from(format!("{}.lock", path.display()));
    fs::symlink_metadata(&sidecar)
        .is_ok_and(|metadata| metadata.is_file() && !metadata.file_type().is_symlink())
        .then_some(sidecar)
}

fn detect_engine(extension: &str, path: &Path) -> String {
    let text = format!(
        "{} {}",
        extension.to_lowercase(),
        path.to_string_lossy().to_lowercase()
    );
    if text.contains("hyperframes") || extension.eq_ignore_ascii_case("html") {
        "hyperframes".to_owned()
    } else if text.contains("pixi") || ["mjs", "js", "ts", "tsx"].contains(&extension) {
        "pixijs".to_owned()
    } else if ["py"].contains(&extension) {
        "python".to_owned()
    } else if ["svg"].contains(&extension) {
        "svg".to_owned()
    } else if ["glsl", "wgsl", "frag", "vert"].contains(&extension) {
        "shader".to_owned()
    } else {
        "shell".to_owned()
    }
}

fn production_subdir_prefix(relative_project_path: &str) -> Option<String> {
    let rest = relative_project_path.strip_prefix("production/")?;
    let (folder, _) = rest.split_once('/')?;
    if folder.is_empty() {
        return None;
    }
    Some(format!("production/{}/", folder.to_lowercase()))
}

fn connect_code_outputs(artifacts: &mut [ScannedProjectArtifact]) {
    let candidates = artifacts
        .iter()
        .filter(|artifact| !artifact.is_code && !artifact.is_directory)
        .map(|artifact| {
            (
                artifact.absolute_path.clone(),
                artifact.file_name.to_lowercase(),
                artifact.relative_project_path.to_lowercase(),
            )
        })
        .collect::<Vec<_>>();
    for code in artifacts.iter_mut().filter(|artifact| artifact.is_code) {
        let stem = code
            .absolute_path
            .file_stem()
            .map(|value| value.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let specific_stem = stem.len() >= 4 && !GENERIC_CODE_STEMS.contains(&stem.as_str());
        let code_subdir = production_subdir_prefix(&code.relative_project_path);

        let mut linked = Vec::new();
        for (path, name, relative_lower) in &candidates {
            let subdir_match = code_subdir
                .as_deref()
                .is_some_and(|prefix| relative_lower.starts_with(prefix));
            let stem_match = specific_stem && name.contains(&stem);
            if (subdir_match || stem_match) && !linked.contains(path) {
                linked.push(path.clone());
            }
        }
        linked.sort();
        code.generated_outputs = linked;
    }
    let outputs = artifacts
        .iter()
        .filter(|artifact| artifact.is_code)
        .flat_map(|code| {
            code.generated_outputs
                .iter()
                .map(move |path| (path.clone(), code.absolute_path.clone()))
        })
        .collect::<HashMap<_, _>>();
    for artifact in artifacts.iter_mut() {
        if let Some(source) = outputs.get(&artifact.absolute_path) {
            artifact.produced_by_code = Some(source.clone());
        }
    }
}

pub fn discover_render_locks(
    roots: &ProjectArtifactRoots,
) -> Result<RenderLockState, String> {
    let primary_root =
        crate::worktree_runtime::primary_root().unwrap_or_else(|_| roots.repository_root.clone());
    let scheduler_root = match env::var_os("TRACK_RESOURCE_SCHEDULER_DIR") {
        Some(value) => {
            let configured = PathBuf::from(value);
            if configured.is_absolute() {
                configured
            } else {
                primary_root.join(configured)
            }
        }
        None => primary_root.join("work").join("resource-scheduler"),
    };
    let leases_directory = scheduler_root.join("leases");
    let entries = match fs::read_dir(&leases_directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(RenderLockState {
                verified: true,
                ..Default::default()
            });
        }
        Err(error) => {
            return Ok(RenderLockState {
                verified: false,
                warnings: vec![format!(
                    "Impossible de vérifier les baux de rendu : {error}"
                )],
                ..Default::default()
            });
        }
    };
    let mut state = RenderLockState {
        verified: true,
        ..Default::default()
    };
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                state.verified = false;
                state
                    .warnings
                    .push(format!("Entrée de bail illisible : {error}"));
                continue;
            }
        };
        if entry
            .path()
            .extension()
            .is_none_or(|extension| extension != "json")
        {
            continue;
        }
        let contents = match fs::read(entry.path()) {
            Ok(contents) => contents,
            Err(error) => {
                state.verified = false;
                state.warnings.push(format!(
                    "Bail illisible {} : {error}",
                    entry.path().display()
                ));
                continue;
            }
        };
        let value: serde_json::Value = match serde_json::from_slice(&contents) {
            Ok(value) => value,
            Err(error) => {
                state.verified = false;
                state.warnings.push(format!(
                    "Bail invalide {} : {error}",
                    entry.path().display()
                ));
                continue;
            }
        };
        let heavy_render = value
            .pointer("/resources/locks")
            .and_then(serde_json::Value::as_array)
            .is_some_and(|locks| {
                locks
                    .iter()
                    .any(|lock| lock.as_str() == Some("heavy-render"))
            });
        if !heavy_render {
            continue;
        }
        let pids = value
            .get("pids")
            .and_then(serde_json::Value::as_array)
            .map(|pids| {
                pids.iter()
                    .filter_map(serde_json::Value::as_u64)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_else(|| {
                value
                    .get("pid")
                    .and_then(serde_json::Value::as_u64)
                    .into_iter()
                    .collect()
            });
        if pids.is_empty() {
            state.verified = false;
            state.warnings.push(format!(
                "Bail heavy-render sans PID vérifiable : {}",
                entry.path().display()
            ));
            state.lock_files.push(entry.path());
            continue;
        }
        let mut process_check_failed = false;
        let mut active = false;
        for pid in pids {
            match process_is_alive(pid) {
                Some(true) => active = true,
                Some(false) => {}
                None => process_check_failed = true,
            }
        }
        if process_check_failed {
            state.verified = false;
            state.warnings.push(format!(
                "Impossible de vérifier le processus du bail : {}",
                entry.path().display()
            ));
        }
        if active || process_check_failed {
            state.lock_files.push(entry.path());
        }
    }
    state.lock_files.sort();
    state.lock_files.dedup();
    Ok(state)
}

fn process_is_alive(pid: u64) -> Option<bool> {
    if pid == 0 || pid > u32::MAX as u64 {
        return None;
    }
    #[cfg(windows)]
    let mut command = {
        crate::system_command::background_command("tasklist")
    };
    #[cfg(not(windows))]
    let mut command = crate::system_command::background_command("kill");
    #[cfg(windows)]
    command.args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"]);
    #[cfg(not(windows))]
    command.args(["-0", &pid.to_string()]);
    let output = command.output().ok()?;
    #[cfg(windows)]
    {
        if !output.status.success() {
            return None;
        }
        let listing = String::from_utf8_lossy(&output.stdout);
        Some(listing.contains(&format!("\"{pid}\"")))
    }
    #[cfg(not(windows))]
    {
        if output.status.success() {
            return Some(true);
        }
        let error = String::from_utf8_lossy(&output.stderr).to_lowercase();
        if error.contains("no such process") || error.contains("no process") {
            Some(false)
        } else {
            None
        }
    }
}

fn read_directory(path: &Path, warnings: &mut Vec<String>) -> Result<Vec<fs::DirEntry>, String> {
    let entries = match fs::read_dir(path) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => {
            warnings.push(format!(
                "Impossible de parcourir {} : {error}",
                path.display()
            ));
            return Ok(Vec::new());
        }
    };
    let mut entries = entries
        .filter_map(|entry| match entry {
            Ok(entry) => Some(entry),
            Err(error) => {
                warnings.push(format!(
                    "Entrée de dossier illisible dans {} : {error}",
                    path.display()
                ));
                None
            }
        })
        .collect::<Vec<_>>();
    entries.sort_by_key(|entry| entry.file_name().to_string_lossy().to_lowercase());
    Ok(entries)
}

fn safe_required_child_directory(root: &Path, name: &str) -> Result<PathBuf, String> {
    let path = root.join(name);
    let metadata = fs::symlink_metadata(&path).map_err(|error| {
        format!(
            "Dossier de projet absent ou illisible {} : {error}",
            path.display()
        )
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(format!(
            "Dossier de projet non régulier : {}",
            path.display()
        ));
    }
    let canonical_root = root
        .canonicalize()
        .map_err(|error| format!("Registre project/ illisible : {error}"))?;
    let canonical = path
        .canonicalize()
        .map_err(|error| format!("Dossier de projet illisible : {error}"))?;
    if !canonical.starts_with(&canonical_root) {
        return Err("Le dossier du projet sort du registre canonique.".to_owned());
    }
    Ok(canonical)
}

fn safe_optional_child_directory(root: &Path, name: &str) -> Result<Option<PathBuf>, String> {
    let path = root.join(name);
    match fs::symlink_metadata(&path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("Dossier illisible {} : {error}", path.display())),
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
            return Err(format!(
                "Le chemin doit être un dossier ordinaire : {}",
                path.display()
            ));
        }
        Ok(_) => {}
    }
    let canonical_root = root
        .canonicalize()
        .map_err(|error| format!("Racine illisible : {error}"))?;
    let canonical = path
        .canonicalize()
        .map_err(|error| format!("Dossier illisible : {error}"))?;
    if !canonical.starts_with(&canonical_root) {
        return Err(format!(
            "Le dossier sort de sa racine autorisée : {}",
            path.display()
        ));
    }
    Ok(Some(canonical))
}

fn safe_optional_nested_directory(
    root: &Path,
    components: &[&str],
) -> Result<Option<PathBuf>, String> {
    let mut current = root.to_path_buf();
    for component in components {
        current.push(component);
        match fs::symlink_metadata(&current) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(format!("Dossier illisible {} : {error}", current.display())),
            Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
                return Err(format!(
                    "Le chemin doit rester un dossier ordinaire : {}",
                    current.display()
                ));
            }
            Ok(_) => {}
        }
    }
    let canonical_root = root
        .canonicalize()
        .map_err(|error| format!("Racine illisible : {error}"))?;
    let canonical = current
        .canonicalize()
        .map_err(|error| format!("Dossier illisible : {error}"))?;
    if !canonical.starts_with(&canonical_root) {
        return Err("Le chemin du cache sort de la racine autorisée.".to_owned());
    }
    Ok(Some(canonical))
}

fn modified_ms(metadata: &fs::Metadata) -> i64 {
    metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or_default()
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or_default()
}

fn lexical_normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn strip_verbatim_prefix(raw: &str) -> String {
    let cleaned = if let Some(rest) = raw
        .strip_prefix("//?/UNC/")
        .or_else(|| raw.strip_prefix("//?/unc/"))
    {
        format!("//{rest}")
    } else if let Some(rest) = raw.strip_prefix("//?/") {
        rest.to_owned()
    } else {
        raw.to_owned()
    };
    if cfg!(windows) {
        cleaned.to_lowercase()
    } else {
        cleaned
    }
}

fn normalized_path(path: &Path) -> String {
    let resolved = path.canonicalize().unwrap_or_else(|_| lexical_normalize(path));
    let value = resolved.to_string_lossy().replace('\\', "/");
    strip_verbatim_prefix(&value)
}

fn slash_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn artifact_id(relative_path: &str) -> String {
    let digest = Sha256::digest(relative_path.to_lowercase().as_bytes());
    format!("artifact-{}", &format!("{:x}", digest)[..20])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::{CompositionAsset, CompositionAssetKind};
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_TEMP: AtomicU64 = AtomicU64::new(1);

    struct TempRoot(PathBuf);

    impl TempRoot {
        fn new() -> Self {
            let id = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
            let path =
                env::temp_dir().join(format!("track-artifacts-scan-{}-{id}", std::process::id()));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TempRoot {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn fixture_roots(root: &Path) -> ProjectArtifactRoots {
        let project_root = root.join("project");
        let project_directory = project_root.join("00000016");
        let production_directory = project_directory.join("production");
        let media_directory = root.join("medias").join("00000016");
        let work_directory = root.join("work");
        let motion_cache_directory = root.join(".cache").join("motion");
        for directory in [
            &project_root,
            &project_directory,
            &production_directory,
            &media_directory,
            &work_directory,
            &motion_cache_directory,
        ] {
            fs::create_dir_all(directory).unwrap();
        }
        ProjectArtifactRoots {
            project_id: "projet-test".to_owned(),
            folder_id: "00000016".to_owned(),
            repository_root: root.to_path_buf(),
            project_directory,
            production_directory: Some(production_directory),
            media_directory: Some(media_directory),
            work_directory: Some(work_directory),
            motion_cache_directory: Some(motion_cache_directory),
            compositions_directory: None,
            lifecycle_index_path: root.join("project/00000016/production/lifecycle-index.json"),
        }
    }

    #[test]
    fn only_spans_unused_by_the_last_complete_export_can_be_purged() {
        let temp = TempRoot::new();
        let mut roots = fixture_roots(&temp.0);
        let compositions = temp.0.join("compositions");
        let spans = compositions.join("montage-a/.cache/spans");
        fs::create_dir_all(&spans).unwrap();
        fs::create_dir_all(compositions.join("montage-sans-cache")).unwrap();
        for name in ["utile.mp4", "ancien.mp4", "ancien.receipt.json", "son.m4a"] {
            fs::write(spans.join(name), b"segment").unwrap();
        }
        fs::write(spans.join("active.json"), br#"{"keys":["utile","son"]}"#).unwrap();
        // Même forme que le chemin obtenu en production : canonique.
        roots.compositions_directory = Some(compositions.canonicalize().unwrap());
        let render_state = RenderLockState {
            verified: true,
            ..RenderLockState::default()
        };
        let snapshot =
            scan_project_code_artifacts_at(&roots, "", &[], true, false, render_state).unwrap();
        let listed: Vec<_> = snapshot
            .artifacts
            .iter()
            .map(|artifact| (artifact.relative_project_path.as_str(), artifact.purgeable))
            .collect();
        assert_eq!(listed, [("compositions/montage-a/.cache/spans/ancien.mp4", true)]);
    }

    #[test]
    fn scan_lists_fabrication_code_and_only_project_scoped_work() {
        let temp = TempRoot::new();
        let roots = fixture_roots(&temp.0);
        fs::write(
            roots
                .production_directory
                .as_ref()
                .unwrap()
                .join("scene.mjs"),
            "export const scene = true;",
        )
        .unwrap();
        fs::create_dir_all(
            roots
                .work_directory
                .as_ref()
                .unwrap()
                .join("chevaline-media"),
        )
        .unwrap();
        fs::write(
            roots
                .work_directory
                .as_ref()
                .unwrap()
                .join("chevaline-media/frame.png"),
            b"frame",
        )
        .unwrap();
        fs::create_dir_all(roots.work_directory.as_ref().unwrap().join("other-project")).unwrap();
        fs::write(
            roots
                .work_directory
                .as_ref()
                .unwrap()
                .join("other-project/keep.png"),
            b"keep",
        )
        .unwrap();
        let mut warnings = Vec::new();
        let mut candidates = Vec::new();
        collect_production_artifacts(
            roots.production_directory.as_ref().unwrap(),
            &roots,
            &mut candidates,
            &mut warnings,
        )
        .unwrap();
        collect_work_artifacts(
            roots.work_directory.as_ref().unwrap(),
            &roots,
            &ProjectIdentityTokens {
                title_slug: Some("chevaline".to_owned()),
                ..Default::default()
            },
            &mut candidates,
            &mut warnings,
        )
        .unwrap();
        assert_eq!(candidates.len(), 2);
        assert!(
            candidates
                .iter()
                .any(|candidate| candidate.relative_path == "production/scene.mjs")
        );
        assert!(
            candidates
                .iter()
                .any(|candidate| candidate.relative_path == "work/chevaline-media")
        );
        assert!(
            candidates
                .iter()
                .find(|candidate| candidate.relative_path == "work/chevaline-media")
                .unwrap()
                .protected
        );
        let title_only_candidate = candidates
            .iter()
            .find(|candidate| candidate.relative_path == "work/chevaline-media")
            .unwrap()
            .clone();
        let title_only_artifact = make_artifact(
            title_only_candidate,
            &roots.repository_root,
            &[],
            true,
            true,
            false,
            &[],
            &HashMap::new(),
        )
        .unwrap();
        assert!(!title_only_artifact.purgeable);
        assert!(matches!(
            title_only_artifact.status,
            ArtifactLifecycleStatus::ProtectedProjectFile { .. }
        ));
    }

    #[test]
    fn system_housekeeping_files_are_ignored_during_scan() {
        let temp = TempRoot::new();
        let roots = fixture_roots(&temp.0);
        let media = roots.media_directory.as_ref().unwrap();
        let prod = roots.production_directory.as_ref().unwrap();
        fs::create_dir_all(media.join("02_generations/voix")).unwrap();
        fs::create_dir_all(prod.join("hyperframes")).unwrap();
        fs::write(media.join(".gitkeep"), b"").unwrap();
        fs::write(media.join("02_generations/voix/.gitkeep"), b"").unwrap();
        fs::write(media.join("02_generations/voix/.DS_Store"), b"junk").unwrap();
        fs::write(media.join("02_generations/voix/take.mp3"), b"audio").unwrap();
        fs::write(prod.join(".gitkeep"), b"").unwrap();
        fs::write(prod.join("Thumbs.db"), b"junk").unwrap();
        fs::write(prod.join("hyperframes/.track-content-preview.lock"), b"").unwrap();
        fs::write(prod.join("scene.mjs"), b"export default 1;").unwrap();

        let mut warnings = Vec::new();
        let mut candidates = Vec::new();
        collect_production_artifacts(prod, &roots, &mut candidates, &mut warnings).unwrap();
        collect_media_artifacts(media, &roots, &mut candidates, &mut warnings).unwrap();

        let paths: Vec<&str> = candidates
            .iter()
            .map(|candidate| candidate.relative_path.as_str())
            .collect();
        assert!(paths.contains(&"production/scene.mjs"));
        assert!(paths.contains(&"medias/00000016/02_generations/voix/take.mp3"));
        assert!(!paths.iter().any(|path| path.ends_with(".gitkeep")));
        assert!(!paths.iter().any(|path| path.ends_with(".DS_Store")));
        assert!(!paths.iter().any(|path| path.ends_with("Thumbs.db")));
        assert!(
            !paths
                .iter()
                .any(|path| path.ends_with(".track-content-preview.lock"))
        );
    }

    #[test]
    fn work_scan_uses_project_slug_without_matching_generic_title_words() {
        let temp = TempRoot::new();
        let roots = fixture_roots(&temp.0);
        let work = roots.work_directory.as_ref().unwrap();
        for directory in [
            "chevaline-media",
            "minutes-cache",
            "mobile-backup",
            "00000016-cache",
        ] {
            fs::create_dir_all(work.join(directory)).unwrap();
            fs::write(work.join(directory).join("artifact.bin"), b"artifact").unwrap();
        }

        let title = "L'énigme de Chevaline : 8 minutes, 25 douilles, 0 mobile";
        let tokens = project_identity_tokens(&roots, title, &[]);
        let mut warnings = Vec::new();
        let mut candidates = Vec::new();
        collect_work_artifacts(work, &roots, &tokens, &mut candidates, &mut warnings).unwrap();

        assert!(
            candidates
                .iter()
                .any(|candidate| candidate.relative_path == "work/chevaline-media")
        );
        assert!(
            candidates
                .iter()
                .find(|candidate| candidate.relative_path == "work/chevaline-media")
                .unwrap()
                .protected
        );
        assert!(!candidates.iter().any(|candidate| {
            candidate.relative_path == "work/minutes-cache"
                || candidate.relative_path == "work/mobile-backup"
        }));
        assert!(
            !candidates
                .iter()
                .find(|candidate| candidate.relative_path == "work/00000016-cache")
                .unwrap()
                .protected
        );
    }

    #[test]
    fn timeline_reconciliation_matches_assets_across_chronologies() {
        let temp = TempRoot::new();
        let path = temp.0.join("clip.mp4");
        fs::write(&path, b"video").unwrap();
        let mut first = Composition::blank("projet-test", "Chronologie 01");
        let mut second = Composition::blank("projet-test", "Chronologie 02");
        for (composition, clip_id, start_us) in [
            (&mut first, "clip-a", 1_000_000),
            (&mut second, "clip-b", 2_000_000),
        ] {
            composition.assets.push(CompositionAsset {
                asset_id: "asset-1".to_owned(),
                kind: CompositionAssetKind::Video,
                name: "clip.mp4".to_owned(),
                path: path.to_string_lossy().into_owned(),
                sha256: String::new(),
                duration_us: 5_000_000,
                width: 1920,
                height: 1080,
                fps_num: 25,
                fps_den: 1,
                waveform_path: None,
                source_path: None,
            });
            composition
                .video_clips
                .push(crate::editing_studio::VideoClip {
                    clip_id: clip_id.to_owned(),
                    asset_id: "asset-1".to_owned(),
                    track_id: "track-v2".to_owned(),
                    start_us,
                    source_in_us: 0,
                    duration_us: 3_000_000,
                });
        }
        let usages = reconcile_artifact_path(&path, false, 5, None, &temp.0, &[first, second]);
        assert_eq!(usages.len(), 2);
        assert!(
            usages
                .iter()
                .any(|usage| usage.chronology_name == "Chronologie 01")
        );
        assert!(
            usages
                .iter()
                .any(|usage| usage.chronology_name == "Chronologie 02")
        );
    }

    #[test]
    fn timeline_reconciliation_resolves_relative_asset_paths_and_directory_hashes() {
        let temp = TempRoot::new();
        let roots = fixture_roots(&temp.0);
        let source_dir = roots.media_directory.as_ref().unwrap().join("01_sources");
        fs::create_dir_all(&source_dir).unwrap();
        let image_path = source_dir.join("lac-annecy.jpg");
        fs::write(&image_path, b"jpeg-payload").unwrap();
        let digest = hash_file(&image_path).unwrap();

        let copied_vault = temp.0.join("vault").join("copied.jpg");
        fs::create_dir_all(copied_vault.parent().unwrap()).unwrap();
        fs::write(&copied_vault, b"jpeg-payload").unwrap();

        let mut comp_relative = Composition::blank("projet-test", "Chronologie 01");
        comp_relative.assets.push(CompositionAsset {
            asset_id: "asset-rel".to_owned(),
            kind: CompositionAssetKind::Video,
            name: "lac-annecy.jpg".to_owned(),
            path: "medias/00000016/01_sources/lac-annecy.jpg".to_owned(),
            sha256: String::new(),
            duration_us: 1_000_000,
            width: 1280,
            height: 720,
            fps_num: 25,
            fps_den: 1,
            waveform_path: None,
            source_path: None,
        });
        comp_relative
            .video_clips
            .push(crate::editing_studio::VideoClip {
                clip_id: "clip-rel".to_owned(),
                asset_id: "asset-rel".to_owned(),
                track_id: "track-1".to_owned(),
                start_us: 0,
                source_in_us: 0,
                duration_us: 1_000_000,
            });

        let mut comp_copied = Composition::blank("projet-test", "Chronologie 02");
        comp_copied.assets.push(CompositionAsset {
            asset_id: "asset-copy".to_owned(),
            kind: CompositionAssetKind::Video,
            name: "lac-annecy.jpg".to_owned(),
            path: copied_vault.to_string_lossy().into_owned(),
            sha256: digest,
            duration_us: 1_000_000,
            width: 1280,
            height: 720,
            fps_num: 25,
            fps_den: 1,
            waveform_path: None,
            source_path: None,
        });
        comp_copied
            .video_clips
            .push(crate::editing_studio::VideoClip {
                clip_id: "clip-copy".to_owned(),
                asset_id: "asset-copy".to_owned(),
                track_id: "track-1".to_owned(),
                start_us: 500_000,
                source_in_us: 0,
                duration_us: 1_000_000,
            });

        let usages = reconcile_artifact_path(
            &source_dir,
            true,
            12,
            None,
            &roots.repository_root,
            &[comp_relative, comp_copied],
        );
        assert_eq!(usages.len(), 2);
        assert!(
            usages
                .iter()
                .any(|usage| usage.chronology_name == "Chronologie 01")
        );
        assert!(
            usages
                .iter()
                .any(|usage| usage.chronology_name == "Chronologie 02")
        );
    }

    #[test]
    fn strip_verbatim_prefix_normalizes_windows_extended_paths() {
        let stripped = strip_verbatim_prefix("//?/C:/Users/Test/project/clip.mp4");
        assert!(stripped.ends_with("/users/test/project/clip.mp4") || stripped == "C:/Users/Test/project/clip.mp4");
        assert!(!stripped.starts_with("//?/"));
        let unc = strip_verbatim_prefix("//?/UNC/server/share/clip.mp4");
        assert!(unc.starts_with("//server/share/") || unc.starts_with("//SERVER/"));
    }

    #[test]
    fn connect_code_outputs_links_same_production_subdir_without_generic_false_positives() {
        let temp = TempRoot::new();
        let roots = fixture_roots(&temp.0);
        let hf_dir = roots
            .production_directory
            .as_ref()
            .unwrap()
            .join("hyperframes");
        let other_dir = roots
            .production_directory
            .as_ref()
            .unwrap()
            .join("other");
        fs::create_dir_all(hf_dir.join("renders")).unwrap();
        fs::create_dir_all(&other_dir).unwrap();
        fs::write(hf_dir.join("index.html"), b"<html></html>").unwrap();
        fs::write(hf_dir.join("renders/intro.mp4"), b"mp4").unwrap();
        fs::write(other_dir.join("index-notes.txt"), b"notes").unwrap();

        let snapshot = scan_project_code_artifacts_at(
            &roots,
            "Projet test",
            &[],
            true,
            false,
            RenderLockState {
                verified: true,
                ..Default::default()
            },
        )
        .unwrap();
        let html = snapshot
            .artifacts
            .iter()
            .find(|item| item.relative_project_path == "production/hyperframes/index.html")
            .unwrap();
        assert_eq!(html.generated_outputs.len(), 1);
        assert!(
            html.generated_outputs[0]
                .to_string_lossy()
                .ends_with("intro.mp4")
        );
    }

    #[test]
    fn project_generated_media_is_not_a_purge_candidate() {
        let candidate = ArtifactCandidate {
            path: PathBuf::from("medias/00000016/02_generations/voix/take.mp3"),
            relative_path: "medias/00000016/02_generations/voix/take.mp3".to_owned(),
            area: ArtifactArea::MediaGeneration,
            is_directory: false,
            protected: true,
        };
        let status = classify_location(&candidate, false);
        assert!(!status.is_purge_candidate());
    }

    #[test]
    fn raw_media_sources_are_visible_but_never_purgeable() {
        let temp = TempRoot::new();
        let roots = fixture_roots(&temp.0);
        let source_directory = roots.media_directory.as_ref().unwrap().join("01_sources");
        fs::create_dir_all(&source_directory).unwrap();
        fs::write(source_directory.join("interview.mp4"), b"source").unwrap();
        let staging_file = roots
            .media_directory
            .as_ref()
            .unwrap()
            .join(".staging/b-roll/temp.mp4");
        fs::create_dir_all(staging_file.parent().unwrap()).unwrap();
        fs::write(&staging_file, b"temporary").unwrap();

        let mut candidates = Vec::new();
        let mut warnings = Vec::new();
        collect_media_artifacts(
            roots.media_directory.as_ref().unwrap(),
            &roots,
            &mut candidates,
            &mut warnings,
        )
        .unwrap();
        assert!(warnings.is_empty());
        let source = candidates
            .iter()
            .find(|candidate| candidate.relative_path == "medias/00000016/01_sources")
            .cloned()
            .unwrap();
        assert!(source.is_directory && source.protected);
        let artifact = make_artifact(
            source,
            &roots.repository_root,
            &[],
            true,
            true,
            false,
            &[],
            &HashMap::new(),
        )
        .unwrap();
        assert!(!artifact.purgeable);
        assert!(candidates.iter().any(|candidate| {
            candidate.relative_path == "medias/00000016/.staging/b-roll"
                && !candidate.protected
        }));
    }

    #[test]
    fn production_documents_with_draft_in_their_name_stay_protected() {
        let candidate = ArtifactCandidate {
            path: PathBuf::from("production/story-draft.md"),
            relative_path: "production/story-draft.md".to_owned(),
            area: ArtifactArea::Production,
            is_directory: false,
            protected: false,
        };
        let status = classify_location(&candidate, false);
        assert!(matches!(
            status,
            ArtifactLifecycleStatus::ProtectedProjectFile { .. }
        ));
        assert!(!status.is_purge_candidate());
    }
}
