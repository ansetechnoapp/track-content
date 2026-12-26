//! Persistent CEF request contexts keyed by stable browser-session IDs.
use crate::{keyboard_relay::BrowserAppearance, protocol::valid_session_id};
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
    appearance: Option<BrowserAppearance>,
}

impl SessionContexts {
    pub(crate) fn new(appearance: Option<BrowserAppearance>) -> Self {
        Self {
            appearance,
            ..Self::default()
        }
    }

    /// Recolore les sessions ouvertes; les suivantes naissent avec ce thème.
    pub(crate) fn apply_appearance(&mut self, appearance: BrowserAppearance) {
        self.appearance = Some(appearance);
        for context in self.contexts.values() {
            set_color_scheme(context, self.appearance);
        }
    }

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
            let path = profile.join("Default");
            std::fs::create_dir_all(&path).map_err(|error| error.to_string())?;
            validate_session_cache_path(session_id, profile, &path, &path, &self.cache_paths)?;
            let context = request_context_get_global_context()
                .ok_or_else(|| "Contexte CEF historique indisponible.".to_owned())?;
            let actual_path = CefString::from(&context.cache_path()).to_string();
            if !actual_path.is_empty() {
                validate_session_cache_path(
                    session_id,
                    profile,
                    &path,
                    Path::new(&actual_path),
                    &self.cache_paths,
                )?;
            }
            set_color_scheme(&context, self.appearance);
            self.cache_paths.insert(session_id.to_owned(), path);
            self.contexts.insert(session_id.to_owned(), context);
            return Ok(());
        }
        // Chromium currently rejects nested RequestContext profile paths even
        // when they are below root_cache_path. Keep each context at one direct
        // child level so the cache is persistent and accepted by CEF.
        let path = session_cache_path(profile, session_id);
        std::fs::create_dir_all(&path).map_err(|error| error.to_string())?;
        validate_session_cache_path(session_id, profile, &path, &path, &self.cache_paths)?;
        let settings = RequestContextSettings {
            cache_path: CefString::from(path.to_string_lossy().as_ref()),
            persist_session_cookies: 1,
            ..Default::default()
        };
        let context = request_context_create_context(Some(&settings), None)
            .ok_or_else(|| "Création du contexte isolé CEF impossible.".to_owned())?;
        let actual_path = CefString::from(&context.cache_path()).to_string();
        validate_session_cache_path(
            session_id,
            profile,
            &path,
            Path::new(&actual_path),
            &self.cache_paths,
        )?;
        set_color_scheme(&context, self.appearance);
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
        } else if let Some(actual_key) = cache_path_key(Path::new(&actual_path)) {
            self.cache_paths
                .iter()
                .filter(|(_, path)| cache_path_key(path).as_deref() == Some(actual_key.as_str()))
                .map(|(session_id, _)| session_id.clone())
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };

        resolve_session_id(&same_contexts, &path_matches)
    }
}

/// Couleur utilisateur 0 : Chromium garde ses teintes par défaut.
fn set_color_scheme(context: &RequestContext, appearance: Option<BrowserAppearance>) {
    if let Some(appearance) = appearance {
        context.set_chrome_color_scheme(appearance.cef_color_variant(), 0);
    }
}

fn cache_path_key(path: &Path) -> Option<String> {
    if path.as_os_str().is_empty() {
        return None;
    }
    let path = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().ok()?.join(path)
    };
    let resolved = std::fs::canonicalize(&path).unwrap_or(path);
    Some(
        resolved
            .to_string_lossy()
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_ascii_lowercase(),
    )
}

fn validate_session_cache_path(
    session_id: &str,
    profile: &Path,
    expected_path: &Path,
    actual_path: &Path,
    registered_paths: &HashMap<String, PathBuf>,
) -> Result<(), String> {
    let expected_key = cache_path_key(expected_path)
        .ok_or_else(|| format!("Profil persistant introuvable pour la session {session_id}."))?;
    let actual_key = cache_path_key(actual_path)
        .ok_or_else(|| format!("Profil CEF impossible à vérifier pour la session {session_id}."))?;
    if actual_key != expected_key {
        eprintln!(
            "CEF session profile mismatch: session={session_id}, expected={}, actual={}",
            expected_path.display(),
            actual_path.display()
        );
        return Err(format!(
            "CEF a associé la session {session_id} à un autre profil; ouverture bloquée pour éviter le partage de cookies et de données locales."
        ));
    }

    let default_key = cache_path_key(&profile.join("Default"))
        .ok_or("Profil CEF historique impossible à vérifier.")?;
    if session_id != "default" && expected_key == default_key {
        return Err(format!(
            "Le profil de la session {session_id} correspond à Personnel; ouverture bloquée pour éviter le partage de données."
        ));
    }

    if registered_paths.iter().any(|(registered_id, path)| {
        registered_id != session_id
            && cache_path_key(path).as_deref() == Some(expected_key.as_str())
    }) {
        return Err(format!(
            "Le profil de la session {session_id} est déjà utilisé par une autre session; ouverture bloquée pour éviter le partage de données."
        ));
    }
    Ok(())
}

fn resolve_session_id(same_contexts: &[String], path_matches: &[String]) -> Option<String> {
    match (same_contexts, path_matches) {
        // A unique profile path can disambiguate CEF's ambiguous IsSame result.
        (same, [session_id]) if same.is_empty() || same.contains(session_id) => {
            Some(session_id.clone())
        }
        // A unique identity can resolve a missing or ambiguous path only when
        // the path does not contradict that identity.
        ([session_id], paths) if paths.is_empty() || paths.contains(session_id) => {
            Some(session_id.clone())
        }
        _ => None,
    }
}

fn session_cache_path(profile: &Path, session_id: &str) -> std::path::PathBuf {
    profile.join(session_id)
}

#[cfg(test)]
mod tests {
    use super::{
        cache_path_key, resolve_session_id, session_cache_path, validate_session_cache_path,
    };
    use std::{collections::HashMap, path::Path};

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

    #[test]
    fn ambiguous_cef_identity_is_resolved_by_one_matching_profile_path() {
        let same_contexts = vec!["default".to_owned(), "research".to_owned()];
        let path_matches = vec!["research".to_owned()];

        assert_eq!(
            resolve_session_id(&same_contexts, &path_matches),
            Some("research".to_owned())
        );
    }

    #[test]
    fn contradictory_identity_and_profile_path_are_rejected() {
        let same_contexts = vec!["research".to_owned()];
        let path_matches = vec!["default".to_owned()];

        assert_eq!(resolve_session_id(&same_contexts, &path_matches), None);
    }

    #[test]
    fn unique_identity_can_resolve_an_ambiguous_but_matching_path_set() {
        let same_contexts = vec!["research".to_owned()];
        let path_matches = vec!["research".to_owned(), "other".to_owned()];

        assert_eq!(
            resolve_session_id(&same_contexts, &path_matches),
            Some("research".to_owned())
        );
    }

    #[test]
    fn registration_rejects_a_cef_profile_mismatch_or_a_shared_profile() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "browser-session-paths-{}-{nonce}",
            std::process::id()
        ));
        let default_path = root.join("Default");
        let research_path = root.join("research");
        let other_path = root.join("other");
        std::fs::create_dir_all(&default_path).unwrap();
        std::fs::create_dir_all(&research_path).unwrap();
        std::fs::create_dir_all(&other_path).unwrap();
        let registered = HashMap::from([("default".to_owned(), default_path.clone())]);

        assert!(
            validate_session_cache_path(
                "research",
                &root,
                &research_path,
                &research_path,
                &registered,
            )
            .is_ok()
        );
        assert!(
            validate_session_cache_path(
                "research",
                &root,
                &research_path,
                &default_path,
                &registered,
            )
            .is_err()
        );
        assert!(
            validate_session_cache_path(
                "research",
                &root,
                &default_path,
                &default_path,
                &HashMap::new(),
            )
            .is_err()
        );

        let shared = HashMap::from([("other".to_owned(), research_path.clone())]);
        assert!(validate_session_cache_path(
            "research",
            &root,
            &research_path,
            &research_path,
            &shared,
        )
        .is_err());

        assert_ne!(
            cache_path_key(&default_path),
            cache_path_key(&research_path)
        );
        let _ = std::fs::remove_dir_all(root);
    }
}
