//! Read-only discovery of the canonical `project/` directory shared by the
//! Desktop dossier reader and automatic project registry synchronization.

use std::path::{Path, PathBuf};

fn is_project_root(path: &Path) -> bool {
    path.is_dir() && path.join("AGENTS.md").is_file() && path.join("Index.md").is_file()
}

fn project_root_candidate(path: &Path) -> Option<PathBuf> {
    if is_project_root(path) {
        return path.canonicalize().ok();
    }
    let child = path.join("project");
    is_project_root(&child)
        .then(|| child.canonicalize().ok())
        .flatten()
}

/// Finds the project's canonical `project/` directory without copying it.
/// An explicit environment setting wins. In a Git checkout, every worktree
/// resolves the primary checkout's project directory so identities cannot drift
/// with the branch used to launch Desktop.
pub fn discover_canonical_project_root() -> Result<PathBuf, String> {
    if let Some(configured) = std::env::var_os("TRACK_CONTENT_PROJECT_ROOT") {
        let path = PathBuf::from(configured);
        return project_root_candidate(&path).ok_or_else(|| {
            format!(
                "TRACK_CONTENT_PROJECT_ROOT ne désigne pas le registre project/ attendu : {}",
                path.display()
            )
        });
    }

    let primary_root = crate::worktree_runtime::primary_root()?;
    if let Some(root) = project_root_candidate(&primary_root.join("project")) {
        return Ok(root);
    }
    if !crate::worktree_runtime::is_primary_worktree() {
        return Err(format!(
            "Le registre canonique project/ est absent du worktree principal : {}",
            primary_root.join("project").display()
        ));
    }

    let starts = [
        Some(PathBuf::from(env!("CARGO_MANIFEST_DIR"))),
        std::env::current_dir().ok(),
    ];
    for start in starts.into_iter().flatten() {
        for ancestor in start.ancestors() {
            if let Some(root) = project_root_candidate(ancestor) {
                return Ok(root);
            }
        }
    }

    Err("Le registre canonique project/ est introuvable. Définis TRACK_CONTENT_PROJECT_ROOT vers le dossier project/ du dépôt.".to_owned())
}
