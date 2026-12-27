//! Shared URL contract for the isolated CEF offscreen renderer.
//!
//! This file is included by both Desktop and the CEF helper so the CLI-side
//! authorization and the browser-side navigation guard accept the same route
//! shapes.

use std::collections::BTreeMap;

/// Page hôte ouverte au démarrage. Le composant CEF n'accepte ici que ce
/// document inerte exact : il crée lui-même la cible windowless
/// (`about:blank#track-content-offscreen-renderer-v1`). Lui passer cette
/// dernière le fait sortir aussitôt en code 2.
pub const CANVAS_RENDERER_HOST_URL: &str = "about:blank";
/// Profil lu par `browser cdp` pour trouver le moteur : une seule source.
pub const CANVAS_RENDERER_PROFILE: &str = "canvas-renderer-cef-profile";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OffscreenRendererUrlClaims {
    pub canonical_url: String,
    pub project_id: String,
    pub run_id: String,
    pub route: OffscreenRendererRoute,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OffscreenRendererRoute {
    StudioPreview {
        composition_id: String,
        revision: u64,
    },
    CanvasRender {
        action: String,
    },
}

fn safe_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 160
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
}

/// Parse the one complete loopback route that may be authorized for OSR.
/// The input must already be URL-canonical, as produced by `URL.href` in the
/// renderer client; this keeps the CEF request URL byte-for-byte comparable.
pub fn parse_offscreen_renderer_url(value: &str) -> Result<OffscreenRendererUrlClaims, String> {
    if value.len() > 2048 {
        return Err("URL CanvasRenderer trop longue.".into());
    }
    let parsed = url::Url::parse(value).map_err(|_| "URL CanvasRenderer invalide.".to_owned())?;
    if parsed.scheme() != "http"
        || parsed.host_str() != Some("127.0.0.1")
        || parsed.port().is_none_or(|port| port == 0)
        || parsed.path() != "/"
        || parsed.query().is_none()
        || parsed.fragment().is_some()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.as_str() != value
    {
        return Err(
            "URL CanvasRenderer doit être une origine loopback canonique avec port explicite."
                .into(),
        );
    }

    const QUERY_KEYS: [&str; 9] = [
        "token",
        "projectId",
        "compositionId",
        "revision",
        "runId",
        "renderMode",
        "tcRenderer",
        "renderer",
        "action",
    ];
    let mut query = BTreeMap::new();
    for (key, entry) in parsed.query_pairs() {
        if !QUERY_KEYS.contains(&key.as_ref())
            || query.insert(key.into_owned(), entry.into_owned()).is_some()
        {
            return Err("Claims URL CanvasRenderer inconnus ou dupliqués.".into());
        }
    }

    let studio_route = query.len() == 7
        && query.contains_key("compositionId")
        && query.contains_key("revision")
        && !query.contains_key("renderer")
        && !query.contains_key("action");
    let canvas_route = query.len() == 7
        && !query.contains_key("compositionId")
        && !query.contains_key("revision")
        && query.contains_key("renderer")
        && query.contains_key("action");
    let token = query.get("token").map(String::as_str).unwrap_or_default();
    let project_id = query
        .get("projectId")
        .map(String::as_str)
        .unwrap_or_default();
    let run_id = query.get("runId").map(String::as_str).unwrap_or_default();
    if !studio_route && !canvas_route
        || token.len() != 48
        || !token.bytes().all(|byte| byte.is_ascii_hexdigit())
        || !safe_id(project_id)
        || !safe_id(run_id)
        || query.get("renderMode").map(String::as_str) != Some("cef_osr")
        || query.get("tcRenderer").map(String::as_str) != Some("1")
    {
        return Err("Claims URL CanvasRenderer incomplets ou invalides.".into());
    }

    let route = if studio_route {
        let composition_id = query
            .get("compositionId")
            .filter(|value| safe_id(value))
            .cloned()
            .ok_or("compositionId CanvasRenderer invalide.")?;
        let revision_text = query
            .get("revision")
            .ok_or("revision CanvasRenderer absente.")?;
        let revision = revision_text
            .parse::<u64>()
            .ok()
            .filter(|revision| *revision > 0 && revision.to_string() == *revision_text)
            .ok_or("revision CanvasRenderer invalide.")?;
        OffscreenRendererRoute::StudioPreview {
            composition_id,
            revision,
        }
    } else {
        if query.get("renderer").map(String::as_str) != Some("canvas-webcodecs") {
            return Err("renderer CanvasRenderer invalide.".into());
        }
        let action = query
            .get("action")
            .filter(|value| matches!(value.as_str(), "render" | "export-frame"))
            .cloned()
            .ok_or("action CanvasRenderer invalide.")?;
        OffscreenRendererRoute::CanvasRender { action }
    };

    Ok(OffscreenRendererUrlClaims {
        canonical_url: parsed.into(),
        project_id: project_id.to_owned(),
        run_id: run_id.to_owned(),
        route,
    })
}

pub fn validate_offscreen_renderer_url_for_project(
    value: &str,
    expected_project_id: &str,
) -> Result<OffscreenRendererUrlClaims, String> {
    let claims = parse_offscreen_renderer_url(value)?;
    if claims.project_id != expected_project_id {
        return Err("L’URL CanvasRenderer désigne un autre projet.".into());
    }
    Ok(claims)
}

#[cfg(test)]
mod tests {
    use super::{
        OffscreenRendererRoute, parse_offscreen_renderer_url,
        validate_offscreen_renderer_url_for_project,
    };

    fn canvas_url(project_id: &str, run_id: &str) -> String {
        format!(
            "http://127.0.0.1:17384/?token=0123456789abcdef0123456789abcdef0123456789abcdef&projectId={project_id}&runId={run_id}&renderer=canvas-webcodecs&action=render&renderMode=cef_osr&tcRenderer=1"
        )
    }

    #[test]
    fn renderer_run_id_uses_the_shared_ascii_grammar_and_160_character_limit() {
        let accepted = format!("a{}", "_.-Z9".repeat(31));
        assert_eq!(accepted.len(), 156);
        let url = canvas_url("00000001", &accepted);
        assert_eq!(parse_offscreen_renderer_url(&url).unwrap().run_id, accepted);

        let accepted_160 = format!("{}a", "x".repeat(159));
        assert!(parse_offscreen_renderer_url(&canvas_url("00000001", &accepted_160)).is_ok());
        let rejected_161 = format!("{}a", "x".repeat(160));
        assert!(parse_offscreen_renderer_url(&canvas_url("00000001", &rejected_161)).is_err());
        assert!(parse_offscreen_renderer_url(&canvas_url("00000001", "run:with:colon")).is_err());
        assert!(parse_offscreen_renderer_url(&canvas_url("00000001", "run-é")).is_err());
    }

    #[test]
    fn renderer_url_binds_the_expected_project_and_preserves_the_studio_snapshot() {
        let url = "http://127.0.0.1:17384/?token=0123456789abcdef0123456789abcdef0123456789abcdef&projectId=00000001&compositionId=composition-1&revision=7&runId=studio-preview-1&renderMode=cef_osr&tcRenderer=1";
        let claims = validate_offscreen_renderer_url_for_project(url, "00000001").unwrap();
        assert_eq!(claims.project_id, "00000001");
        assert_eq!(claims.run_id, "studio-preview-1");
        assert_eq!(
            claims.route,
            OffscreenRendererRoute::StudioPreview {
                composition_id: "composition-1".into(),
                revision: 7,
            }
        );
        assert!(validate_offscreen_renderer_url_for_project(url, "00000002").is_err());
    }

    #[test]
    fn renderer_url_rejects_noncanonical_origins_and_ambiguous_claims() {
        let valid = canvas_url("00000001", "run-1");
        assert!(parse_offscreen_renderer_url(&valid).is_ok());
        assert!(parse_offscreen_renderer_url(&valid.replace("http://", "HTTP://")).is_err());
        assert!(parse_offscreen_renderer_url(&valid.replace("127.0.0.1", "localhost")).is_err());
        assert!(parse_offscreen_renderer_url(&valid.replace(":17384", "")).is_err());
        assert!(parse_offscreen_renderer_url(&format!("{valid}&runId=run-2")).is_err());
        assert!(
            parse_offscreen_renderer_url(&valid.replace("action=render", "action=render#fragment"))
                .is_err()
        );
    }
}
