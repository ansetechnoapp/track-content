//! Project-scoped inventory and timeline reconciliation for fabrication artifacts.

use std::{
    collections::{HashMap, HashSet},
    env, fs,
    io::Read,
    path::{Path, PathBuf},
    process::Command,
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
const HASH_LIMIT_BYTES: u64 = 8 * 1024 * 1024;
const MAX_TREE_DEPTH: usize = 48;

#[derive(Clone, Debug)]
pub(crate) struct ProjectArtifactRoots {
    pub project_id: String,
    pub folder_id: String,
    pub repository_root: PathBuf,
    pub project_directory: PathBuf,
    pub production_directory: Option<PathBuf>,
    pub media_directory: Option<PathBuf>,
    pub work_directory: Option<PathBuf>,
    pub motion_cache_directory: Option<PathBuf>,
    pub lifecycle_index_path: PathBuf,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct RenderLockState {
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
    pub(crate) fn for_project_id(project_id: &str) -> Result<Self, String> {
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

pub(crate) fn project_title_from_info(roots: &ProjectArtifactRoots) -> String {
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

pub(crate) fn scan_project_code_artifacts_at(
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

    let render_active = local_render_active || !render_state.lock_files.is_empty();
    let mut artifacts = Vec::with_capacity(candidates.len());
    for candidate in candidates {
        match make_artifact(
            candidate,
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
                if path
                    .file_name()
                    .is_some_and(|name| name == "lifecycle-index.json")
                {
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

fn make_artifact(
    candidate: ArtifactCandidate,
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
        file_fingerprint(&candidate.path, candidate.is_directory)?;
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
        sha256.as_deref(),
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
    } else if candidate.area == ArtifactArea::MotionCache || production_preview {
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
    sha256: Option<&str>,
    compositions: &[Composition],
) -> Vec<TimelineArtifactUsage> {
    let normalized_target = normalized_path(path);
    let mut usages = Vec::new();
    let mut seen = HashSet::new();
    for composition in compositions {
        for asset in &composition.assets {
            let asset_path = PathBuf::from(&asset.path);
            let normalized_asset = normalized_path(&asset_path);
            let path_match = if is_directory {
                normalized_asset == normalized_target
                    || normalized_asset
                        .starts_with(&format!("{}/", normalized_target.trim_end_matches('/')))
            } else {
                normalized_asset == normalized_target
            };
            let hash_match = sha256.is_some_and(|value| {
                !asset.sha256.is_empty() && value.eq_ignore_ascii_case(&asset.sha256)
            });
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
        }
    }
    usages.sort_by(|left, right| {
        left.chronology_name
            .cmp(&right.chronology_name)
            .then(left.time_us.cmp(&right.time_us))
    });
    usages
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
        if event.action == super::ArtifactLifecycleAction::RoleClassified {
            if let Some(role) = event.creative_role {
                roles.insert(event.relative_path.clone(), role);
            }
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
        .split(|character| matches!(character, ':' | '—' | '–' | '|'))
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

pub(crate) fn directory_contains_source_recipe(path: &Path) -> Result<bool, String> {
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

pub(crate) fn file_fingerprint(
    path: &Path,
    is_directory: bool,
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
        Some(hash_file(path)?)
    } else {
        None
    };
    Ok((size, modified, hash))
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

fn connect_code_outputs(artifacts: &mut [ScannedProjectArtifact]) {
    let candidates = artifacts
        .iter()
        .filter(|artifact| !artifact.is_code && !artifact.is_directory)
        .map(|artifact| {
            (
                artifact.absolute_path.clone(),
                artifact.file_name.to_lowercase(),
            )
        })
        .collect::<Vec<_>>();
    for code in artifacts.iter_mut().filter(|artifact| artifact.is_code) {
        let stem = code
            .absolute_path
            .file_stem()
            .map(|value| value.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if stem.len() < 4 {
            continue;
        }
        code.generated_outputs = candidates
            .iter()
            .filter(|(_, name)| name.contains(&stem))
            .map(|(path, _)| path.clone())
            .collect();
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

pub(crate) fn discover_render_locks(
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
        use std::os::windows::process::CommandExt;
        let mut command = Command::new("tasklist");
        command.creation_flags(0x0800_0000);
        command
    };
    #[cfg(not(windows))]
    let mut command = Command::new("kill");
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

fn normalized_path(path: &Path) -> String {
    let resolved = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let value = resolved.to_string_lossy().replace('\\', "/");
    if cfg!(windows) {
        value.to_lowercase()
    } else {
        value
    }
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
            lifecycle_index_path: root.join("project/00000016/production/lifecycle-index.json"),
        }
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
        let usages = reconcile_artifact_path(&path, false, None, &[first, second]);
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
        let artifact = make_artifact(source, &[], true, true, false, &[], &HashMap::new()).unwrap();
        assert!(!artifact.purgeable);
        assert!(candidates.iter().any(|candidate| {
            candidate.relative_path == "medias/00000016/.staging/b-roll"
                && candidate.protected == false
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
