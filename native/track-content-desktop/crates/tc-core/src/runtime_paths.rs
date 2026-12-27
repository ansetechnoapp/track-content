use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Dossiers des sources Desktop dans un checkout ou un paquet : l'arborescence
/// actuelle, puis l'ancienne (paquets installés et checkouts existants).
pub const DESKTOP_DIRS: [&str; 2] = ["backend/desktop", "native/track-content-desktop"];

/// `relative` sous le dossier Desktop de `root` qui le contient.
pub fn desktop_path(root: &Path, relative: &str) -> PathBuf {
    DESKTOP_DIRS
        .iter()
        .map(|directory| root.join(directory).join(relative))
        .find(|candidate| candidate.exists())
        .unwrap_or_else(|| root.join(DESKTOP_DIRS[0]).join(relative))
}

pub fn distribution_root(executable: &Path) -> Result<PathBuf, String> {
    if let Some(bundle_root) = executable
        .parent()
        .and_then(|directory| read_development_bundle_root(directory).ok().flatten())
    {
        return Ok(bundle_root);
    }
    for candidate in executable.ancestors() {
        if candidate.join("tools/agent-script-registry.mjs").is_file()
            && desktop_path(candidate, "script-bridge.mjs").is_file()
        {
            return Ok(candidate.to_path_buf());
        }
    }
    Err("Impossible de localiser le catalogue des scripts agents installé à côté de l’application.".to_owned())
}

fn read_development_bundle_root(directory: &Path) -> Result<Option<PathBuf>, String> {
    let manifest_path = directory.join("bundle.json");
    let bytes = match std::fs::read(&manifest_path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("Manifeste du bundle Desktop illisible : {error}")),
    };
    if bytes.len() > 64 * 1024 {
        return Err("Manifeste du bundle Desktop trop volumineux.".to_owned());
    }
    let value: serde_json::Value = serde_json::from_slice(&bytes)
        .map_err(|error| format!("Manifeste du bundle Desktop invalide : {error}"))?;
    if value.get("schema_version").and_then(serde_json::Value::as_u64) != Some(1)
        || value.get("protocol_version").and_then(serde_json::Value::as_u64) != Some(5)
    {
        return Err("Version de bundle Desktop incompatible avec le pont de scripts.".to_owned());
    }
    let Some(root) = value
        .get("development_distribution_root")
        .and_then(serde_json::Value::as_str)
    else {
        return Ok(None);
    };
    let root = PathBuf::from(root);
    if !root.is_absolute()
        || !root.join("tools/agent-script-registry.mjs").is_file()
        || !desktop_path(&root, "script-bridge.mjs").is_file()
    {
        return Err("Le dossier source du bundle Desktop ne contient pas le pont de scripts attendu.".to_owned());
    }
    Ok(Some(external_process_path(
        &root.canonicalize().unwrap_or(root),
    )))
}

pub fn external_process_path(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        use std::path::{Component, Prefix};
        let mut components = path.components();
        if let Some(Component::Prefix(prefix)) = components.next() {
            let mut normal = match prefix.kind() {
                Prefix::VerbatimDisk(letter) => PathBuf::from(format!("{}:\\", letter as char)),
                Prefix::VerbatimUNC(server, share) => {
                    let mut unc = PathBuf::from(r"\\");
                    unc.push(server);
                    unc.push(share);
                    unc
                }
                _ => return path.to_path_buf(),
            };
            normal.extend(components);
            return normal;
        }
    }
    path.to_path_buf()
}

/// Dossier du runtime livré (Node, FFmpeg, CEF) : installation empaquetée, sinon arbre de développement.
pub fn resolve_runtime_dir(distribution_root: &Path) -> Option<PathBuf> {
    [distribution_root.join("runtime"), desktop_path(distribution_root, "runtime")]
        .into_iter()
        .find(|directory| directory.is_dir())
}

/// Dossier de la page et du moteur de scène : installation empaquetée, sinon arbre de développement.
pub fn resolve_motion_runtimes_dir(distribution_root: &Path) -> Option<PathBuf> {
    [
        distribution_root.join("resources/motion-runtimes"),
        desktop_path(distribution_root, "resources/motion-runtimes"),
    ]
    .into_iter()
    .find(|directory| directory.is_dir())
}

pub fn runtime_search_path(
    root: &Path,
    existing: Option<OsString>,
) -> Result<OsString, String> {
    let runtime = resolve_runtime_dir(root).unwrap_or_else(|| root.join("runtime"));
    let mut paths = vec![runtime.clone(), runtime.join("python")];
    if let Some(existing) = existing {
        paths.extend(std::env::split_paths(&existing));
    }
    std::env::join_paths(paths)
        .map_err(|error| format!("Impossible de préparer le PATH du runtime Desktop : {error}"))
}

#[cfg(test)]
mod tests {
    use super::{resolve_motion_runtimes_dir, resolve_runtime_dir, runtime_search_path};

    #[test]
    fn motion_runtimes_prefer_the_package_then_the_development_tree() {
        let root = std::env::temp_dir().join(format!("tc-motion-dir-{}", std::process::id()));
        let packaged = root.join("resources/motion-runtimes");
        let development = root.join("native/track-content-desktop/resources/motion-runtimes");
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(resolve_motion_runtimes_dir(&root), None);

        std::fs::create_dir_all(&development).expect("arbre de développement");
        assert_eq!(resolve_motion_runtimes_dir(&root), Some(development));

        std::fs::create_dir_all(&packaged).expect("installation empaquetée");
        assert_eq!(resolve_motion_runtimes_dir(&root), Some(packaged));
        std::fs::remove_dir_all(&root).expect("nettoyage");
    }

    #[test]
    fn runtime_dir_prefers_the_package_then_the_development_tree() {
        let root = std::env::temp_dir().join(format!("tc-runtime-dir-{}", std::process::id()));
        let development = root.join("native/track-content-desktop/runtime");
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(resolve_runtime_dir(&root), None);

        std::fs::create_dir_all(&development).unwrap();
        assert_eq!(resolve_runtime_dir(&root), Some(development.clone()));
        let search = runtime_search_path(&root, None).unwrap();
        assert_eq!(std::env::split_paths(&search).next(), Some(development));

        std::fs::create_dir_all(root.join("runtime")).unwrap();
        assert_eq!(resolve_runtime_dir(&root), Some(root.join("runtime")));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
