//! Canonical paths for project-owned media in the shared `medias/` hub.
use std::{
    env, fs,
    ffi::OsStr,
    path::{Component, Path, PathBuf},
};
use sha2::Digest;

const PROJECT_ID_LABEL: &str = "- Identifiant Studio (`projectId`)";
const MIN_FOLDER_ID_LENGTH: usize = 8;
const MAX_FOLDER_ID_LENGTH: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ProjectMediaCategory {
    Broll,
    Images,
    References,
    SourceAudio,
    GeneratedVoice,
    FlowImages,
}

impl ProjectMediaCategory {
    fn components(self) -> &'static [&'static str] {
        match self {
            Self::Broll => &["01_sources", "b-roll"],
            Self::Images => &["01_sources", "images"],
            Self::References => &["01_sources", "references"],
            Self::SourceAudio => &["01_sources", "audio"],
            Self::GeneratedVoice => &["02_generations", "voix"],
            Self::FlowImages => &["02_generations", "flow_images"],
        }
    }

    const STANDARD: [Self; 6] = [
        Self::Broll,
        Self::Images,
        Self::References,
        Self::SourceAudio,
        Self::GeneratedVoice,
        Self::FlowImages,
    ];
}

#[derive(Clone, Debug)]
pub(crate) struct ProjectMediaPaths {
    root: PathBuf,
    pub(crate) folder_id: String,
}

impl ProjectMediaPaths {
    pub(crate) fn for_project_id(project_id: &str) -> Result<Self, String> {
        if project_id.trim().is_empty() || project_id.len() > 160 {
            return Err("projectId est absent ou trop long pour résoudre le hub média.".to_owned());
        }
        let project_root = crate::project_root::discover_canonical_project_root()?;
        let folder_id = lookup_folder_id_at(&project_root, project_id)?;
        Ok(Self {
            root: resolve_media_root()?,
            folder_id,
        })
    }

    /// Creates the standard project folders used by media sources and outputs.
    pub(crate) fn ensure_standard_tree(&self) -> Result<(), String> {
        for category in ProjectMediaCategory::STANDARD {
            self.ensure_category_directory(category)?;
        }
        Ok(())
    }

    /// Resolve this project's directory under the shared media hub without
    /// creating it. The returned directory is canonical and cannot traverse
    /// a symbolic link outside the hub.
    pub(crate) fn canonical_project_directory(&self) -> Result<PathBuf, String> {
        self.existing_project_directory()?
            .ok_or_else(|| format!("Dossier média du projet absent : {}", self.folder_id))
    }

    /// Resolve the project directory under the media hub when it exists.
    /// Missing folders are normal for projects that have not imported media yet.
    pub(crate) fn existing_project_directory(&self) -> Result<Option<PathBuf>, String> {
        let root_metadata = match fs::symlink_metadata(&self.root) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => {
                return Err(format!(
                    "Impossible de lire le hub média {} : {error}",
                    self.root.display()
                ));
            }
        };
        if root_metadata.file_type().is_symlink() || !root_metadata.is_dir() {
            return Err(format!(
                "Le hub média doit être un dossier ordinaire : {}",
                self.root.display()
            ));
        }
        let canonical_root = canonical_root(&self.root, false)?;
        let project_directory = canonical_root.join(&self.folder_id);
        let metadata = match fs::symlink_metadata(&project_directory) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => {
                return Err(format!(
                    "Dossier média du projet illisible ({}): {error}",
                    project_directory.display()
                ));
            }
        };
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err(format!(
                "Dossier média du projet non régulier ou lien symbolique interdit : {}",
                project_directory.display()
            ));
        }
        let canonical_directory = project_directory
            .canonicalize()
            .map_err(|error| format!("Dossier média du projet illisible : {error}"))?;
        if !canonical_directory.starts_with(&canonical_root) {
            return Err("Le dossier média du projet sort du hub partagé.".to_owned());
        }
        Ok(Some(canonical_directory))
    }

    pub(crate) fn ensure_category_directory(
        &self,
        category: ProjectMediaCategory,
    ) -> Result<PathBuf, String> {
        ensure_directory_path(&self.root, std::iter::once(self.folder_id.as_str()).chain(category.components().iter().copied()))
    }

    pub(crate) fn ensure_render_tier_directory(&self, tier_dir: &str) -> Result<PathBuf, String> {
        if !matches!(
            tier_dir,
            "animatics_144p" | "previews_240p" | "previews_360p" | "finals_1080p"
        ) {
            return Err("Dossier de palier de rendu non reconnu.".to_owned());
        }
        ensure_directory_path(
            &self.root,
            [self.folder_id.as_str(), "04_rendus", tier_dir],
        )
    }

    /// Returns an existing canonical category folder without creating it.
    /// A missing folder is a normal empty-library state; links and non-directory
    /// path components remain errors.
    pub(crate) fn existing_category_directory(
        &self,
        category: ProjectMediaCategory,
    ) -> Result<Option<PathBuf>, String> {
        let root = canonical_root(&self.root, false)?;
        let components = std::iter::once(self.folder_id.as_str())
            .chain(category.components().iter().copied());
        let mut current = root.clone();
        for component in components {
            current.push(component);
            let metadata = match fs::symlink_metadata(&current) {
                Ok(metadata) => metadata,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
                Err(error) => {
                    return Err(format!(
                        "Impossible de lire le dossier média {} : {error}",
                        current.display()
                    ));
                }
            };
            if metadata.file_type().is_symlink() || !metadata.is_dir() {
                return Err(format!(
                    "Le chemin de catégorie média doit rester un dossier ordinaire : {}",
                    current.display()
                ));
            }
        }
        let canonical = current
            .canonicalize()
            .map_err(|error| format!("Dossier de catégorie média illisible : {error}"))?;
        if !canonical.starts_with(&root) {
            return Err("Le dossier de catégorie média sort du hub partagé.".to_owned());
        }
        Ok(Some(canonical))
    }

    pub(crate) fn ensure_staging_directory(
        &self,
        category: ProjectMediaCategory,
        operation_id: &str,
    ) -> Result<PathBuf, String> {
        if operation_id.trim().is_empty() || operation_id.len() > 256 {
            return Err("Identifiant d’opération média invalide pour le staging.".to_owned());
        }
        let hash = format!("{:x}", sha2::Sha256::digest(operation_id.as_bytes()));
        ensure_directory_path(
            &self.root,
            std::iter::once(self.folder_id.as_str())
                .chain(category.components().iter().copied())
                .chain([".staging", hash.as_str()]),
        )
    }

    /// Resolves an existing regular file below a fixed project category.
    /// Relative paths are accepted only when every component is an ordinary
    /// name and no symlink is present in the path.
    pub(crate) fn resolve_existing_file(
        &self,
        category: ProjectMediaCategory,
        relative: &str,
    ) -> Result<PathBuf, String> {
        let category_root = canonical_directory_path(
            &self.root,
            std::iter::once(self.folder_id.as_str()).chain(category.components().iter().copied()),
        )?;
        let relative_path = Path::new(relative);
        if relative.trim().is_empty()
            || relative_path.is_absolute()
            || relative_path.components().count() != 1
            || relative_path
                .components()
                .any(|component| !matches!(component, Component::Normal(_)))
            || relative
                .chars()
                .any(|character| matches!(character, '/' | '\\' | ':'))
        {
            return Err("Le chemin média du reçu doit rester relatif à sa catégorie.".to_owned());
        }
        let mut current = category_root.clone();
        for component in relative_path.components() {
            current.push(component.as_os_str());
            let metadata = fs::symlink_metadata(&current).map_err(|error| {
                format!("Fichier média du hub absent ou illisible ({}): {error}", current.display())
            })?;
            if metadata.file_type().is_symlink() {
                return Err("Un lien symbolique est interdit dans le chemin du hub média.".to_owned());
            }
        }
        let metadata = fs::metadata(&current).map_err(|error| error.to_string())?;
        if !metadata.is_file() {
            return Err("Le chemin média du hub ne désigne pas un fichier régulier.".to_owned());
        }
        let canonical = current.canonicalize().map_err(|error| error.to_string())?;
        if !canonical.starts_with(&category_root) {
            return Err("Le chemin média sort de la catégorie du projet.".to_owned());
        }
        Ok(canonical)
    }
}

/// Returns the configured hub path without creating it. The default is the
/// sibling `medias/` directory beside the canonical `project/` registry.
pub(crate) fn resolve_media_root() -> Result<PathBuf, String> {
    let project_root = crate::project_root::discover_canonical_project_root()?;
    resolve_media_root_from(env::var_os("TRACK_CONTENT_MEDIA_ROOT").as_deref(), &project_root)
}

/// Resolves an asset path to an existing file on disk if possible.
/// Supports absolute paths, relative paths into `medias/`, relative paths into `editing-studio`,
/// and relative paths from the workspace root.
pub(crate) fn resolve_existing_media_path(raw_path: &str) -> PathBuf {
    let raw = raw_path.trim();
    if raw.is_empty() {
        return PathBuf::new();
    }
    let path = PathBuf::from(raw);
    if path.is_file() {
        return path;
    }
    // 1. Try resolving against medias/ hub
    if let Ok(media_root) = resolve_media_root() {
        let joined = media_root.join(&path);
        if joined.is_file() {
            return joined;
        }
        if let Ok(stripped) = path.strip_prefix("medias") {
            let joined = media_root.join(stripped);
            if joined.is_file() {
                return joined;
            }
        }
    }
    // 2. Try resolving against desktop data roots (editing-studio, motion-media)
    if let Ok(root) = crate::desktop_data::root() {
        let studio_path = root.join("editing-studio").join(&path);
        if studio_path.is_file() {
            return studio_path;
        }
        let motion_path = root.join("motion-media").join(&path);
        if motion_path.is_file() {
            return motion_path;
        }
    }
    // 3. Try resolving against project parent (workspace root)
    if let Ok(project_root) = crate::project_root::discover_canonical_project_root() {
        if let Some(parent) = project_root.parent() {
            let joined = parent.join(&path);
            if joined.is_file() {
                return joined;
            }
        }
    }
    path
}

/// Returns whether the path is located within an allowed media storage location:
/// - The desktop editing-studio media root
/// - The canonical medias/ hub
/// - The motion-media root
pub(crate) fn is_allowed_media_path(path: &Path) -> bool {
    let Ok(canonical) = path.canonicalize() else {
        return false;
    };
    if let Ok(root) = crate::desktop_data::root() {
        if let Ok(studio_root) = root.join("editing-studio").canonicalize() {
            if canonical.starts_with(&studio_root) {
                return true;
            }
        }
        if let Ok(motion_root) = root.join("motion-media").canonicalize() {
            if canonical.starts_with(&motion_root) {
                return true;
            }
        }
    }
    if let Ok(media_root) = resolve_media_root() {
        if let Ok(media_canonical) = media_root.canonicalize() {
            if canonical.starts_with(&media_canonical) {
                return true;
            }
        }
    }
    false
}

fn resolve_media_root_from(override_root: Option<&OsStr>, project_root: &Path) -> Result<PathBuf, String> {
    let media_root = if let Some(override_root) = override_root {
        let configured = PathBuf::from(override_root);
        if !configured.is_absolute() {
            return Err("TRACK_CONTENT_MEDIA_ROOT doit être un chemin absolu.".to_owned());
        }
        if configured.components().any(|component| matches!(component, Component::ParentDir)) {
            return Err("TRACK_CONTENT_MEDIA_ROOT ne peut contenir de segment '..'.".to_owned());
        }
        configured
    } else {
        let parent = project_root
            .parent()
            .ok_or("Le registre project/ canonique n’a pas de dossier parent.")?;
        parent.join("medias")
    };
    ensure_media_root_is_separate(&media_root, project_root)?;
    Ok(media_root)
}

fn ensure_media_root_is_separate(media_root: &Path, project_root: &Path) -> Result<(), String> {
    let worktree_root = project_root
        .parent()
        .ok_or("Le registre project/ canonique n’a pas de dossier parent.")?;
    for name in ["project", "work", "analysis", "public"] {
        let forbidden = if name == "project" {
            project_root.to_path_buf()
        } else {
            worktree_root.join(name)
        };
        if path_is_within(&forbidden, media_root) {
            return Err(format!(
                "TRACK_CONTENT_MEDIA_ROOT ne peut pas résider dans {name}/."
            ));
        }
    }
    Ok(())
}

fn path_is_within(parent: &Path, child: &Path) -> bool {
    #[cfg(windows)]
    {
        let parent = parent
            .to_string_lossy()
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_lowercase();
        let child = child
            .to_string_lossy()
            .replace('/', "\\")
            .to_lowercase();
        child == parent
            || child
                .strip_prefix(&parent)
                .is_some_and(|suffix| suffix.starts_with('\\'))
    }
    #[cfg(not(windows))]
    {
        child == parent || child.starts_with(parent)
    }
}

fn lookup_folder_id_at(project_root: &Path, project_id: &str) -> Result<String, String> {
    let canonical_root = project_root
        .canonicalize()
        .map_err(|error| format!("Registre project/ illisible : {error}"))?;
    let mut match_folder = None;
    for entry in fs::read_dir(&canonical_root).map_err(|error| {
        format!("Impossible de lire le registre project/ canonique : {error}")
    })? {
        let entry = entry.map_err(|error| error.to_string())?;
        let folder_id = entry.file_name().to_string_lossy().into_owned();
        if !is_safe_folder_id(&folder_id) {
            continue;
        }
        let folder_path = entry.path();
        let folder_metadata = fs::symlink_metadata(&folder_path)
            .map_err(|error| format!("Dossier de projet {folder_id} illisible : {error}"))?;
        if folder_metadata.file_type().is_symlink() || !folder_metadata.is_dir() {
            return Err(format!("Le dossier canonique {folder_id} n’est pas un dossier régulier."));
        }
        let canonical_folder = folder_path
            .canonicalize()
            .map_err(|error| format!("Dossier de projet {folder_id} illisible : {error}"))?;
        if canonical_folder.parent() != Some(canonical_root.as_path()) {
            return Err(format!("Le dossier canonique {folder_id} sort du registre project/."));
        }
        let info_path = canonical_folder.join("Info.md");
        let info_metadata = fs::symlink_metadata(&info_path)
            .map_err(|error| format!("{folder_id}/Info.md absent ou illisible : {error}"))?;
        if info_metadata.file_type().is_symlink() || !info_metadata.is_file() {
            return Err(format!("{folder_id}/Info.md n’est pas un fichier régulier."));
        }
        let info = fs::read_to_string(&info_path)
            .map_err(|error| format!("{folder_id}/Info.md illisible : {error}"))?;
        let observed = info_value(&info, PROJECT_ID_LABEL);
        if observed == project_id {
            if match_folder.replace(folder_id.clone()).is_some() {
                return Err(format!("Le projectId {project_id} apparaît dans plusieurs Info.md."));
            }
        }
    }
    match_folder.ok_or_else(|| format!("Le projectId {project_id} est absent du registre project/ canonique."))
}

fn is_safe_folder_id(folder_id: &str) -> bool {
    (MIN_FOLDER_ID_LENGTH..=MAX_FOLDER_ID_LENGTH).contains(&folder_id.len())
        && folder_id.bytes().all(|byte| byte.is_ascii_digit())
}

fn info_value(contents: &str, prefix: &str) -> String {
    contents
        .lines()
        .find(|line| line.starts_with(prefix))
        .and_then(|line| line.split_once(" : ").map(|(_, value)| value.trim()))
        .map(|value| value.trim_matches('`').to_owned())
        .unwrap_or_default()
}

fn canonical_root(root: &Path, create: bool) -> Result<PathBuf, String> {
    if !root.is_absolute() {
        return Err("La racine du hub média doit être absolue.".to_owned());
    }
    let mut current = PathBuf::new();
    for component in root.components() {
        match component {
            Component::Prefix(_) => {
                current.push(component.as_os_str());
                continue;
            }
            Component::CurDir => continue,
            Component::ParentDir => {
                return Err("La racine du hub média contient un segment '..'.".to_owned());
            }
            Component::RootDir | Component::Normal(_) => current.push(component.as_os_str()),
        }
        if current.as_os_str().is_empty() {
            continue;
        }
        match fs::symlink_metadata(&current) {
            Ok(metadata) => {
                if metadata.file_type().is_symlink() || !metadata.is_dir() {
                    return Err(format!(
                        "La racine du hub média traverse un lien symbolique ou un fichier : {}",
                        current.display()
                    ));
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound && create => {
                fs::create_dir(&current).map_err(|error| {
                    format!("Impossible de préparer le hub média {} : {error}", current.display())
                })?;
                let metadata = fs::symlink_metadata(&current).map_err(|error| {
                    format!("Hub média absent ou illisible ({}): {error}", current.display())
                })?;
                if metadata.file_type().is_symlink() || !metadata.is_dir() {
                    return Err(format!(
                        "La racine du hub média traverse un lien symbolique ou un fichier : {}",
                        current.display()
                    ));
                }
            }
            Err(error) => {
                return Err(format!(
                    "Hub média absent ou illisible ({}): {error}",
                    current.display()
                ));
            }
        }
    }
    let canonical = root
        .canonicalize()
        .map_err(|error| format!("Racine du hub média illisible : {error}"))?;
    if !canonical.is_dir() {
        return Err("La racine résolue du hub média n’est pas un dossier.".to_owned());
    }
    Ok(canonical)
}

fn ensure_directory_path<'a>(
    root: &Path,
    components: impl IntoIterator<Item = &'a str>,
) -> Result<PathBuf, String> {
    let canonical_root = canonical_root(root, true)?;
    let mut current = canonical_root.clone();
    for component in components {
        if component.is_empty()
            || component == "."
            || component == ".."
            || component.contains('/')
            || component.contains('\\')
            || component.contains(':')
        {
            return Err(format!("Composant de chemin média interdit : {component}"));
        }
        current.push(component);
        match fs::symlink_metadata(&current) {
            Ok(metadata) => {
                if metadata.file_type().is_symlink() || !metadata.is_dir() {
                    return Err(format!("Dossier média non régulier ou lien symbolique interdit : {}", current.display()));
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                fs::create_dir(&current).map_err(|error| {
                    format!("Impossible de créer le dossier média {} : {error}", current.display())
                })?;
            }
            Err(error) => return Err(format!("Dossier média illisible {} : {error}", current.display())),
        }
        let canonical_current = current
            .canonicalize()
            .map_err(|error| format!("Dossier média illisible {} : {error}", current.display()))?;
        if !canonical_current.starts_with(&canonical_root) {
            return Err(format!("Le dossier média sort du hub : {}", current.display()));
        }
        current = canonical_current;
    }
    Ok(current)
}

fn canonical_directory_path<'a>(
    root: &Path,
    components: impl IntoIterator<Item = &'a str>,
) -> Result<PathBuf, String> {
    let canonical_root = canonical_root(root, false)?;
    let mut current = canonical_root.clone();
    for component in components {
        if component.is_empty()
            || component == "."
            || component == ".."
            || component.contains('/')
            || component.contains('\\')
            || component.contains(':')
        {
            return Err(format!("Composant de chemin média interdit : {component}"));
        }
        current.push(component);
        let metadata = fs::symlink_metadata(&current).map_err(|error| {
            format!("Dossier média absent ou illisible ({}): {error}", current.display())
        })?;
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err(format!("Dossier média non régulier ou lien symbolique interdit : {}", current.display()));
        }
        current = current
            .canonicalize()
            .map_err(|error| format!("Dossier média illisible {} : {error}", current.display()))?;
        if !current.starts_with(&canonical_root) {
            return Err("Le dossier média sort de la racine du hub.".to_owned());
        }
    }
    Ok(current)
}

#[cfg(test)]
mod tests {
    use super::{
        ProjectMediaCategory, ensure_directory_path, lookup_folder_id_at,
        resolve_media_root_from, is_safe_folder_id,
    };
    use std::{ffi::OsStr, fs};

    fn temp_root(label: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!(
            "track-media-paths-{label}-{}",
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn default_root_is_sibling_of_canonical_project_directory() {
        let repo = temp_root("default-root");
        let project_root = repo.join("project");
        assert_eq!(
            resolve_media_root_from(None, &project_root).unwrap(),
            repo.join("medias")
        );
        let _ = fs::remove_dir_all(repo);
    }

    #[test]
    fn override_requires_an_absolute_non_traversing_path() {
        let root = temp_root("override");
        let project_root = root.join("project");
        fs::create_dir_all(&project_root).unwrap();
        let media_root = root.join("medias");
        assert!(resolve_media_root_from(Some(media_root.as_os_str()), &project_root).is_ok());
        assert!(resolve_media_root_from(Some(OsStr::new("relative/media")), &project_root).is_err());
        let traversing = root.join("..").join("outside");
        assert!(resolve_media_root_from(Some(traversing.as_os_str()), &project_root).is_err());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn media_root_overrides_are_outside_forbidden_project_directories() {
        let root = temp_root("forbidden-media-root");
        let project_root = root.join("project");
        fs::create_dir_all(&project_root).unwrap();
        for name in ["project", "work", "analysis", "public"] {
            let media_root = root.join(name).join("medias");
            assert!(resolve_media_root_from(Some(media_root.as_os_str()), &project_root).is_err());
        }
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn folder_id_and_category_reject_path_injection() {
        assert!(is_safe_folder_id("00000016"));
        assert!(!is_safe_folder_id("../outside"));
        assert!(!is_safe_folder_id("123"));
        assert_eq!(
            ProjectMediaCategory::FlowImages.components(),
            &["02_generations", "flow_images"]
        );
        assert_eq!(
            ProjectMediaCategory::References.components(),
            &["01_sources", "references"]
        );
        assert!(ProjectMediaCategory::STANDARD.iter().all(|category| {
            category.components().iter().all(|component| {
                !component.is_empty()
                    && !component.contains('/')
                    && !component.contains('\\')
                    && *component != "."
                    && *component != ".."
            })
        }));
    }

    #[test]
    fn project_id_lookup_reads_only_canonical_info_identity() {
        let root = temp_root("lookup");
        let project = root.join("00000016");
        fs::create_dir_all(&project).unwrap();
        fs::write(
            project.join("Info.md"),
            "- Identifiant Studio (`projectId`) : `project-sixteen`\n",
        )
        .unwrap();
        assert_eq!(
            lookup_folder_id_at(&root, "project-sixteen").unwrap(),
            "00000016"
        );
        assert!(lookup_folder_id_at(&root, "unknown-project").is_err());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn standard_tree_creation_rejects_symlink_components_when_supported() {
        let root = temp_root("tree");
        let hub = root.join("medias");
        let directory = ensure_directory_path(
            &hub,
            ["00000016", "02_generations", "flow_images"],
        )
        .unwrap();
        assert!(directory.ends_with("02_generations/flow_images"));
        #[cfg(unix)]
        {
            let outside = root.join("outside");
            fs::create_dir_all(&outside).unwrap();
            let project_link = hub.join("00000017");
            std::os::unix::fs::symlink(&outside, &project_link).unwrap();
            assert!(ensure_directory_path(&hub, ["00000017", "02_generations"]).is_err());
        }
        let _ = fs::remove_dir_all(root);
    }

    #[cfg(unix)]
    #[test]
    fn hub_root_creation_rejects_a_symlink_in_its_parent_path() {
        let root = temp_root("root-symlink");
        let outside = root.join("outside");
        fs::create_dir_all(&outside).unwrap();
        let linked_parent = root.join("linked-parent");
        std::os::unix::fs::symlink(&outside, &linked_parent).unwrap();
        let hub = linked_parent.join("medias");
        assert!(ensure_directory_path(&hub, ["00000016", "02_generations"]).is_err());
        assert!(!outside.join("medias").exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn generated_voice_resolves_a_basename_only_inside_its_hub_category() {
        let root = temp_root("voice");
        let media_root = root.join("medias");
        let audio_directory = ensure_directory_path(
            &media_root,
            ["00000016", "02_generations", "voix"],
        )
        .unwrap();
        fs::write(audio_directory.join("narration.mp3"), b"mp3 fixture").unwrap();
        let paths = super::ProjectMediaPaths {
            root: media_root,
            folder_id: "00000016".to_owned(),
        };

        let resolved = paths
            .resolve_existing_file(ProjectMediaCategory::GeneratedVoice, "narration.mp3")
            .unwrap();
        assert_eq!(resolved.parent(), Some(audio_directory.as_path()));
        assert!(paths
            .resolve_existing_file(
                ProjectMediaCategory::GeneratedVoice,
                "nested/narration.mp3"
            )
            .is_err());
        assert!(paths
            .resolve_existing_file(ProjectMediaCategory::GeneratedVoice, "../narration.mp3")
            .is_err());
        assert!(paths
            .resolve_existing_file(
                ProjectMediaCategory::GeneratedVoice,
                "narration.mp3:alternate-stream"
            )
            .is_err());

        let _ = fs::remove_dir_all(root);
    }
}
