use std::{
    fs,
    path::{Path, PathBuf},
};

/// Locate the packaged or development demo-media directory without making any
/// individual video a compile-time input.
pub fn demos_directory() -> PathBuf {
    let mut candidates = Vec::new();

    if let Ok(executable) = std::env::current_exe()
        && let Some(parent) = executable.parent()
    {
        for ancestor in parent.ancestors() {
            candidates.push(ancestor.join("public").join("demos"));
        }
    }

    candidates.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("public")
            .join("demos"),
    );
    if let Ok(current_directory) = std::env::current_dir() {
        candidates.push(current_directory.join("public").join("demos"));
    }

    candidates
        .iter()
        .find(|candidate| candidate.is_dir())
        .cloned()
        .or_else(|| candidates.into_iter().next())
        .unwrap_or_else(|| PathBuf::from("public").join("demos"))
}

pub fn video_path(name: &str) -> Result<PathBuf, String> {
    let path = Path::new(name);
    if path.components().count() != 1
        || !matches!(
            path.extension()
                .and_then(|extension| extension.to_str())
                .map(str::to_ascii_lowercase)
                .as_deref(),
            Some("mp4" | "webm")
        )
    {
        return Err("Nom de ressource vidéo de démonstration invalide.".to_owned());
    }
    Ok(demos_directory().join(path))
}

pub fn video_exists(name: &str) -> bool {
    video_path(name)
        .ok()
        .and_then(|path| fs::symlink_metadata(path).ok())
        .is_some_and(|metadata| metadata.is_file() && !metadata.file_type().is_symlink())
}

pub fn read_video(name: &str) -> Result<Vec<u8>, String> {
    let path = video_path(name)?;
    match fs::symlink_metadata(&path) {
        Ok(metadata) if metadata.is_file() && !metadata.file_type().is_symlink() => {}
        Ok(_) => {
            return Err(format!(
                "La vidéo de démonstration « {name} » n’est pas un fichier ordinaire : {}",
                path.display()
            ));
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(format!(
                "Vidéo de démonstration absente : {}. Le logiciel reste utilisable sans cette ressource.",
                path.display()
            ));
        }
        Err(error) => {
            return Err(format!(
                "Impossible de vérifier la vidéo de démonstration {} : {error}",
                path.display()
            ));
        }
    }
    fs::read(&path).map_err(|error| {
        format!(
            "Impossible de lire la vidéo de démonstration {} : {error}",
            path.display()
        )
    })
}
