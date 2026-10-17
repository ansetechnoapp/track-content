//! Persistent CEF request contexts keyed by stable browser-session IDs.
use crate::protocol::valid_session_id;
use cef::{
    CefString, ImplRequestContext, RequestContext, RequestContextSettings,
    request_context_create_context, request_context_get_global_context,
};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

const MAX_SESSIONS: usize = 32;

#[derive(Default)]
pub(crate) struct SessionContexts {
    contexts: HashMap<String, RequestContext>,
    cache_paths: HashMap<String, PathBuf>,
}

impl SessionContexts {
    pub(crate) fn register(&mut self, session_id: &str, profile: &Path) -> Result<(), String> {
        if !valid_session_id(session_id) {
            return Err("Identifiant de session CEF refusé.".into());
        }
        if self.contexts.contains_key(session_id) {
            return Ok(());
        }
        if self.contexts.len() >= MAX_SESSIONS {
            return Err("CEF refuse plus de 32 contextes de session.".into());
        }
        if session_id == "default" {
            let context = request_context_get_global_context()
                .ok_or_else(|| "Contexte CEF historique indisponible.".to_owned())?;
            self.cache_paths
                .insert(session_id.to_owned(), profile.join("Default"));
            self.contexts.insert(session_id.to_owned(), context);
            return Ok(());
        }
        // Chromium currently rejects nested RequestContext profile paths even
        // when they are below root_cache_path. Keep each context at one direct
        // child level so the cache is persistent and accepted by CEF.
        let path = session_cache_path(profile, session_id);
        std::fs::create_dir_all(&path).map_err(|error| error.to_string())?;
        let settings = RequestContextSettings {
            cache_path: CefString::from(path.to_string_lossy().as_ref()),
            persist_session_cookies: 1,
            ..Default::default()
        };
        let context = request_context_create_context(Some(&settings), None)
            .ok_or_else(|| "Création du contexte isolé CEF impossible.".to_owned())?;
        let actual_path = CefString::from(&context.cache_path()).to_string();
        if actual_path.is_empty() {
            return Err(format!(
                "CEF n’a pas accepté le profil persistant de la session {session_id}."
            ));
        }
        self.cache_paths.insert(session_id.to_owned(), path);
        self.contexts.insert(session_id.to_owned(), context);
        Ok(())
    }

    pub(crate) fn get_mut(&mut self, session_id: &str) -> Option<&mut RequestContext> {
        self.contexts.get_mut(session_id)
    }

    /// Uses a unique context identity or cache path; never guess an account.
    pub(crate) fn identify(&mut self, context: &mut RequestContext) -> Option<String> {
        let same_contexts = self
            .contexts
            .iter_mut()
            .filter_map(|(session_id, registered)| {
                (context.is_same(Some(registered)) != 0).then(|| session_id.clone())
            })
            .collect::<Vec<_>>();
        let actual_path = CefString::from(&context.cache_path()).to_string();
        let path_matches = if actual_path.is_empty() {
            Vec::new()
        } else if let Some(actual_key) = canonical_cache_key(Path::new(&actual_path)) {
            self.cache_paths
                .iter()
                .filter_map(|(session_id, path)| {
                    (canonical_cache_key(path).as_deref() == Some(actual_key.as_str()))
                        .then(|| session_id.clone())
                })
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };

        let resolved = match (same_contexts.as_slice(), path_matches.as_slice()) {
            // An exact, unique profile path can disambiguate contexts when CEF
            // reports more than one IsSame match.
            (same, [session_id]) if same.is_empty() || same.contains(session_id) => {
                Some(session_id.clone())
            }
            // Fall back to object identity when a path is absent or ambiguous.
            ([session_id], paths) if paths.is_empty() || paths.contains(session_id) => {
                Some(session_id.clone())
            }
            _ => None,
        };

        resolved
    }
}

fn canonical_cache_key(path: &Path) -> Option<String> {
    let resolved = std::fs::canonicalize(path).ok()?;
    Some(
        resolved
            .to_string_lossy()
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_ascii_lowercase(),
    )
}

fn session_cache_path(profile: &Path, session_id: &str) -> std::path::PathBuf {
    profile.join(session_id)
}

#[cfg(test)]
mod tests {
    use super::session_cache_path;
    use std::path::Path;

    #[test]
    fn persistent_session_cache_is_a_direct_root_child() {
        let root = Path::new(r"C:\TrackContent\cef\profile");
        let path = session_cache_path(root, "731f4165-c4b5-488e-9d15-3fda5023c183");
        assert_eq!(path.parent(), Some(root));
        assert_eq!(
            path.file_name().and_then(|name| name.to_str()),
            Some("731f4165-c4b5-488e-9d15-3fda5023c183")
        );
    }
}
