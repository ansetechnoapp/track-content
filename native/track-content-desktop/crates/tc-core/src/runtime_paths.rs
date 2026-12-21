use std::ffi::OsString;
use std::path::{Path, PathBuf};

pub fn distribution_root(executable: &Path) -> Result<PathBuf, String> {
    if let Some(bundle_root) = executable
        .parent()
        .and_then(|directory| read_development_bundle_root(directory).ok().flatten())
    {
        return Ok(bundle_root);
    }
    for candidate in executable.ancestors() {
        if candidate.join("tools/agent-script-registry.mjs").is_file()
            && candidate
                .join("native/track-content-desktop/script-bridge.mjs")
                .is_file()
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
        || !root
            .join("native/track-content-desktop/script-bridge.mjs")
            .is_file()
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

pub fn runtime_search_path(
    root: &Path,
    existing: Option<OsString>,
) -> Result<OsString, String> {
    let mut paths = vec![root.join("runtime"), root.join("runtime/python")];
    if let Some(existing) = existing {
        paths.extend(std::env::split_paths(&existing));
    }
    std::env::join_paths(paths)
        .map_err(|error| format!("Impossible de préparer le PATH du runtime Desktop : {error}"))
}
