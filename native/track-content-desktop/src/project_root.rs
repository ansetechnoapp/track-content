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

#[cfg(test)]
pub(crate) mod test_env {
    use std::ffi::OsString;
    use std::path::Path;
    use std::sync::{Mutex, MutexGuard, OnceLock};

    static ENV_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

    fn lock_env() -> MutexGuard<'static, ()> {
        ENV_LOCK
            .get_or_init(|| Mutex::new(()))
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub(crate) struct ProjectRootEnvGuard {
        _lock: MutexGuard<'static, ()>,
        previous_project_root: Option<OsString>,
        previous_media_root: Option<OsString>,
        restore_media_root: bool,
    }

    impl ProjectRootEnvGuard {
        pub(crate) fn set(project_root: &Path) -> Self {
            let lock = lock_env();
            let previous_project_root = std::env::var_os("TRACK_CONTENT_PROJECT_ROOT");
            // SAFETY: serialized across test threads by ENV_LOCK.
            unsafe {
                std::env::set_var("TRACK_CONTENT_PROJECT_ROOT", project_root);
            }
            Self {
                _lock: lock,
                previous_project_root,
                previous_media_root: None,
                restore_media_root: false,
            }
        }

        pub(crate) fn set_with_media_root(
            project_root: &Path,
            media_root: Option<&Path>,
        ) -> Self {
            let lock = lock_env();
            let previous_project_root = std::env::var_os("TRACK_CONTENT_PROJECT_ROOT");
            let previous_media_root = std::env::var_os("TRACK_CONTENT_MEDIA_ROOT");
            // SAFETY: serialized across test threads by ENV_LOCK.
            unsafe {
                std::env::set_var("TRACK_CONTENT_PROJECT_ROOT", project_root);
                match media_root {
                    Some(path) => std::env::set_var("TRACK_CONTENT_MEDIA_ROOT", path),
                    None => std::env::remove_var("TRACK_CONTENT_MEDIA_ROOT"),
                }
            }
            Self {
                _lock: lock,
                previous_project_root,
                previous_media_root,
                restore_media_root: true,
            }
        }
    }

    impl Drop for ProjectRootEnvGuard {
        fn drop(&mut self) {
            // SAFETY: still holds `_lock` until after `drop` finishes.
            unsafe {
                match &self.previous_project_root {
                    Some(val) => std::env::set_var("TRACK_CONTENT_PROJECT_ROOT", val),
                    None => std::env::remove_var("TRACK_CONTENT_PROJECT_ROOT"),
                }
                if self.restore_media_root {
                    match &self.previous_media_root {
                        Some(val) => std::env::set_var("TRACK_CONTENT_MEDIA_ROOT", val),
                        None => std::env::remove_var("TRACK_CONTENT_MEDIA_ROOT"),
                    }
                }
            }
        }
    }

    #[test]
    fn project_root_env_guard_restores_previous_value_and_serializes() {
        let initial_project_root = std::env::var_os("TRACK_CONTENT_PROJECT_ROOT");
        let initial_media_root = std::env::var_os("TRACK_CONTENT_MEDIA_ROOT");

        {
            let _guard = ProjectRootEnvGuard::set(Path::new("C:\\temp\\tc_test_root_1"));
            assert_eq!(
                std::env::var_os("TRACK_CONTENT_PROJECT_ROOT").as_deref(),
                Some(std::ffi::OsStr::new("C:\\temp\\tc_test_root_1"))
            );
        }
        assert_eq!(std::env::var_os("TRACK_CONTENT_PROJECT_ROOT"), initial_project_root);

        {
            let _guard = ProjectRootEnvGuard::set_with_media_root(
                Path::new("C:\\temp\\tc_test_root_2"),
                Some(Path::new("C:\\temp\\tc_test_media_2")),
            );
            assert_eq!(
                std::env::var_os("TRACK_CONTENT_PROJECT_ROOT").as_deref(),
                Some(std::ffi::OsStr::new("C:\\temp\\tc_test_root_2"))
            );
            assert_eq!(
                std::env::var_os("TRACK_CONTENT_MEDIA_ROOT").as_deref(),
                Some(std::ffi::OsStr::new("C:\\temp\\tc_test_media_2"))
            );
        }
        assert_eq!(std::env::var_os("TRACK_CONTENT_PROJECT_ROOT"), initial_project_root);
        assert_eq!(std::env::var_os("TRACK_CONTENT_MEDIA_ROOT"), initial_media_root);
    }
}
