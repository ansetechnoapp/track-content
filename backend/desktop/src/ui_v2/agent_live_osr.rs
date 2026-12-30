//! Gestion du cycle de vie et des baux `CanvasRenderer*` (OSR) pour le pont agent live.

use crate::agent_runtime::contract::Command;
use crate::offscreen_renderer_contract::{CANVAS_RENDERER_HOST_URL, CANVAS_RENDERER_PROFILE};
use crate::webview_host::{EmbeddedWebViewHost, Surface};
use serde_json::{Value, json};
use std::time::{SystemTime, UNIX_EPOCH};

pub(crate) const LEASE_TTL_MS: i64 = 120_000;

#[derive(Clone, Debug)]
struct ActiveLease {
    project_id: String,
    lease_id: String,
    owner_run_id: String,
    expires_at_ms: i64,
    /// Une URL a été transmise au moteur : la libération doit attendre son accusé.
    authorized: bool,
}

/// Réponse d'une commande OSR ; `awaits_engine` : seul l'accusé CEF peut la conclure.
pub(crate) struct OsrOutcome {
    pub(crate) value: Value,
    pub(crate) awaits_engine: bool,
}

#[derive(Default)]
pub(crate) struct CanvasRendererLeaseManager {
    active: Option<ActiveLease>,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

impl CanvasRendererLeaseManager {
    fn expire_if_needed(&mut self, now: i64) {
        if self.active.as_ref().is_some_and(|l| now > l.expires_at_ms) {
            self.active = None;
        }
    }

    /// Un bail expiré ferme le moteur : l'ancienne autorisation y resterait active
    /// et bloquerait tous les rendus suivants.
    #[cfg(windows)]
    pub(crate) fn poll_expiry(&mut self, webview_host: &mut EmbeddedWebViewHost) {
        let had_lease = self.active.is_some();
        self.expire_if_needed(now_ms());
        if had_lease && self.active.is_none() {
            webview_host.close_cef(Surface::CanvasRenderer);
        }
    }

    /// Accusé refusé ou jamais reçu : l'état du moteur n'est plus sûr.
    #[cfg(windows)]
    pub(crate) fn discard_engine(&mut self, webview_host: &mut EmbeddedWebViewHost) {
        self.active = None;
        webview_host.close_cef(Surface::CanvasRenderer);
    }

    fn validate_lease(&mut self, project_id: &str, lease_id: &str, owner_run_id: &str) -> Result<(), String> {
        let now = now_ms();
        self.expire_if_needed(now);
        let Some(active) = self.active.as_ref() else {
            return Err("PRECONDITION_FAILED: Aucun bail CanvasRenderer actif. Exécuter canvas_renderer_acquire d'abord.".into());
        };
        if active.lease_id != lease_id || active.owner_run_id != owner_run_id || active.project_id != project_id {
            return Err(format!(
                "PRECONDITION_FAILED: Bail CanvasRenderer invalide ou détenu par un autre run ({}).",
                active.lease_id
            ));
        }
        Ok(())
    }

    pub(crate) fn acquire(
        &mut self,
        project_id: &str,
        lease_id: &str,
        owner_run_id: &str,
        #[cfg(windows)] webview_host: &mut EmbeddedWebViewHost,
        #[cfg(windows)] window: Option<&dyn wry::raw_window_handle::HasWindowHandle>,
        pixels_per_point: f32,
        wakeup: &crate::host_window::HostWakeup,
    ) -> Result<Value, String> {
        let now = now_ms();
        self.expire_if_needed(now);
        if let Some(existing) = self.active.as_ref()
            && (existing.lease_id != lease_id || existing.owner_run_id != owner_run_id)
        {
            return Err(format!(
                "PRECONDITION_FAILED: Un autre bail CanvasRenderer est déjà actif ({}).",
                existing.lease_id
            ));
        }

        // Un nouveau rendu a droit à un essai neuf après l'échec du précédent.
        #[cfg(windows)]
        if self.active.is_none() && webview_host.canvas_renderer_failed() {
            webview_host.close_cef(Surface::CanvasRenderer);
        }
        #[cfg(windows)]
        let surface_ready = if let Some(win) = window {
            webview_host.prepare_cef(
                wakeup,
                win,
                Surface::CanvasRenderer,
                crate::host_window::HostRect::from_min_size(0.0, 0.0, 1280.0, 720.0),
                pixels_per_point,
                CANVAS_RENDERER_PROFILE,
                CANVAS_RENDERER_HOST_URL.to_owned(),
                crate::sites::CefSurfacePolicy {
                    navigation_origins: Some(Vec::new()),
                    download_directory: crate::desktop_data::root()?.join("canvas-renderer-downloads"),
                    allowed_download_extensions: Vec::new(),
                    filename_prefix: "canvas-render".to_owned(),
                    allow_data_downloads: false,
                    allow_blob_downloads: false,
                    download_origins: Some(Vec::new()),
                },
            )?;
            webview_host.has_view(Surface::CanvasRenderer)
        } else {
            false
        };
        #[cfg(not(windows))]
        let surface_ready = {
            let _ = (pixels_per_point, wakeup);
            false
        };

        let authorized = self.active.as_ref().is_some_and(|lease| lease.authorized);
        self.active = Some(ActiveLease {
            project_id: project_id.to_owned(),
            lease_id: lease_id.to_owned(),
            owner_run_id: owner_run_id.to_owned(),
            expires_at_ms: now + LEASE_TTL_MS,
            authorized,
        });

        Ok(json!({
            "lease_id": lease_id,
            "owner_run_id": owner_run_id,
            "project_id": project_id,
            "ttl_ms": LEASE_TTL_MS,
            "surface_ready": surface_ready,
        }))
    }

    pub(crate) fn authorize(
        &mut self,
        request_id: &str,
        project_id: &str,
        lease_id: &str,
        owner_run_id: &str,
        url: &str,
        #[cfg(windows)] webview_host: &EmbeddedWebViewHost,
    ) -> Result<OsrOutcome, String> {
        self.validate_lease(project_id, lease_id, owner_run_id)?;
        let claims = crate::offscreen_renderer_contract::validate_offscreen_renderer_url_for_project(
            url,
            project_id,
        )
        .map_err(|e| super::agent_live_studio::refusal_error("PRECONDITION_FAILED", &e, None))?;
        if claims.run_id != owner_run_id {
            return Err(super::agent_live_studio::refusal_error(
                "PRECONDITION_FAILED",
                "L’URL CanvasRenderer ne correspond pas au run propriétaire du bail.",
                None,
            ));
        }
        #[cfg(windows)]
        {
            webview_host.set_offscreen_renderer_authorization(
                request_id.to_owned(),
                lease_id.to_owned(),
                owner_run_id.to_owned(),
                Some(claims.canonical_url.clone()),
            )?;
            if let Some(active) = self.active.as_mut() {
                active.authorized = true;
            }
        }
        #[cfg(not(windows))]
        let _ = request_id;
        let route_meta = match &claims.route {
            crate::offscreen_renderer_contract::OffscreenRendererRoute::StudioPreview {
                composition_id,
                revision,
            } => json!({
                "kind": "studio_preview",
                "composition_id": composition_id,
                "revision": revision,
            }),
            crate::offscreen_renderer_contract::OffscreenRendererRoute::CanvasRender { action } => {
                json!({
                    "kind": "canvas_render",
                    "action": action,
                })
            }
        };
        Ok(OsrOutcome {
            value: json!({
                "authorized": true,
                "lease_id": lease_id,
                "project_id": claims.project_id,
                "run_id": claims.run_id,
                "url": claims.canonical_url,
                "route": route_meta,
            }),
            awaits_engine: cfg!(windows),
        })
    }

    pub(crate) fn release(
        &mut self,
        request_id: &str,
        project_id: &str,
        lease_id: &str,
        owner_run_id: &str,
        #[cfg(windows)] webview_host: &EmbeddedWebViewHost,
    ) -> Result<OsrOutcome, String> {
        self.validate_lease(project_id, lease_id, owner_run_id)?;
        // Le moteur n'accuse réception qu'une fois revenu au slot vide.
        #[cfg(windows)]
        let awaits_engine = self.active.as_ref().is_some_and(|lease| lease.authorized)
            && webview_host
                .set_offscreen_renderer_authorization(
                    request_id.to_owned(),
                    lease_id.to_owned(),
                    owner_run_id.to_owned(),
                    None,
                )
                .is_ok();
        #[cfg(not(windows))]
        let awaits_engine = {
            let _ = request_id;
            false
        };
        self.active = None;
        Ok(OsrOutcome {
            value: json!({
                "released": true,
                "lease_id": lease_id,
                "project_id": project_id,
            }),
            awaits_engine,
        })
    }

    pub(crate) fn quarantine(
        &mut self,
        project_id: &str,
        lease_id: &str,
        owner_run_id: &str,
        #[cfg(windows)] webview_host: &mut EmbeddedWebViewHost,
    ) -> Result<Value, String> {
        self.validate_lease(project_id, lease_id, owner_run_id)?;
        #[cfg(windows)]
        {
            let _ = webview_host.close_cef(Surface::CanvasRenderer);
        }
        self.active = None;
        Ok(json!({
            "quarantined": true,
            "lease_id": lease_id,
            "project_id": project_id,
        }))
    }
}

pub(crate) fn dispatch_osr_command(
    manager: &mut CanvasRendererLeaseManager,
    request_id: &str,
    command: Command,
    #[cfg(windows)] webview_host: &mut EmbeddedWebViewHost,
    #[cfg(windows)] window: Option<&dyn wry::raw_window_handle::HasWindowHandle>,
    pixels_per_point: f32,
    wakeup: &crate::host_window::HostWakeup,
) -> Result<OsrOutcome, String> {
    let immediate = |value| OsrOutcome {
        value,
        awaits_engine: false,
    };
    match command {
        Command::CanvasRendererAcquire {
            project_id,
            lease_id,
            owner_run_id,
        } => manager.acquire(
            &project_id,
            &lease_id,
            &owner_run_id,
            #[cfg(windows)]
            webview_host,
            #[cfg(windows)]
            window,
            pixels_per_point,
            wakeup,
        )
        .map(immediate),
        Command::CanvasRendererAuthorize {
            project_id,
            lease_id,
            owner_run_id,
            url,
        } => manager.authorize(
            request_id,
            &project_id,
            &lease_id,
            &owner_run_id,
            &url,
            #[cfg(windows)]
            webview_host,
        ),
        Command::CanvasRendererRelease {
            project_id,
            lease_id,
            owner_run_id,
        } => manager.release(
            request_id,
            &project_id,
            &lease_id,
            &owner_run_id,
            #[cfg(windows)]
            webview_host,
        ),
        Command::CanvasRendererQuarantine {
            project_id,
            lease_id,
            owner_run_id,
        } => manager.quarantine(
            &project_id,
            &lease_id,
            &owner_run_id,
            #[cfg(windows)]
            webview_host,
        )
        .map(immediate),
        _ => Err("Commande OSR non supportée.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agent_live_canvas_renderer_lease_acquire_authorize_release_and_conflict() {
        let mut mgr = CanvasRendererLeaseManager::default();
        let mut host = EmbeddedWebViewHost::default();
        let wakeup = crate::host_window::HostWakeup::noop();
        let acquired = mgr
            .acquire("proj_1", "lease_1", "run_1", &mut host, None, 1.0, &wakeup)
            .expect("acquire");
        assert_eq!(acquired["lease_id"], "lease_1");
        // Conflict with another lease_id
        assert!(mgr.acquire("proj_1", "lease_2", "run_2", &mut host, None, 1.0, &wakeup).is_err());
        // Authorize rejects non-canonical localhost URL, wrong projectId, and ambiguous prefix projectId
        assert!(mgr.authorize("req_1", "proj_1", "lease_1", "run_1", "http://localhost:17384/?projectId=proj_1", &host).is_err());
        let other_proj_url = "http://127.0.0.1:17384/?token=0123456789abcdef0123456789abcdef0123456789abcdef&projectId=proj_2&runId=run_1&renderer=canvas-webcodecs&action=render&renderMode=cef_osr&tcRenderer=1";
        assert!(mgr.authorize("req_1", "proj_1", "lease_1", "run_1", other_proj_url, &host).is_err());
        let prefix_proj_url = "http://127.0.0.1:17384/?token=0123456789abcdef0123456789abcdef0123456789abcdef&projectId=proj_10&runId=run_1&renderer=canvas-webcodecs&action=render&renderMode=cef_osr&tcRenderer=1";
        assert!(mgr.authorize("req_1", "proj_1", "lease_1", "run_1", prefix_proj_url, &host).is_err());
        let valid_url = "http://127.0.0.1:17384/?token=0123456789abcdef0123456789abcdef0123456789abcdef&projectId=proj_1&runId=run_1&renderer=canvas-webcodecs&action=render&renderMode=cef_osr&tcRenderer=1";
        let claims = crate::offscreen_renderer_contract::validate_offscreen_renderer_url_for_project(valid_url, "proj_1")
            .expect("canonical url should validate");
        assert_eq!(claims.project_id, "proj_1");
        match mgr.authorize("req_1", "proj_1", "lease_1", "run_1", valid_url, &host) {
            Ok(auth_res) => {
                assert_eq!(auth_res.value["authorized"], true);
                assert_eq!(auth_res.value["route"]["kind"], "canvas_render");
            }
            Err(err) => {
                assert!(!err.contains("PRECONDITION_FAILED"), "unexpected URL refusal: {err}");
            }
        }
        // Une URL valide mais destinée à un autre run est refusée.
        let other_run_url = valid_url.replace("runId=run_1", "runId=run_9");
        assert!(mgr.authorize("req_1", "proj_1", "lease_1", "run_1", &other_run_url, &host).is_err_and(|e| e.contains("run propriétaire")));
        // Release & quarantine ; sans autorisation transmise, rien à attendre du moteur.
        assert!(mgr.release("req_2", "proj_1", "lease_1", "run_1", &host).is_ok_and(|out| !out.awaits_engine));
        assert!(mgr.acquire("proj_1", "lease_2", "run_2", &mut host, None, 1.0, &wakeup).is_ok());
        assert!(mgr.quarantine("proj_1", "lease_2", "run_2", &mut host).is_ok());
    }

    /// Régression du 10 décembre 2026 : la page hôte recevait l'URL de la cible
    /// windowless et un autre profil. CEF sortait en code 2 avant tout export.
    #[test]
    fn canvas_renderer_host_page_is_accepted_by_the_cef_router() {
        let router = include_str!("../../browser-runtime/src/host/downloads_host.rs");
        assert_eq!(CANVAS_RENDERER_HOST_URL, "about:blank");
        assert!(router.contains("if url == \"about:blank\" {\n        return true;") || router.contains("if url == \"about:blank\" {\r\n        return true;"));
        let target = include_str!("../../browser-runtime/src/offscreen_renderer.rs");
        assert!(
            !target.contains(&format!("TARGET_URL: &str = \"{CANVAS_RENDERER_HOST_URL}\"")),
            "la page hôte et la cible windowless doivent rester distinctes"
        );
        assert_eq!(
            crate::browser_cdp::catalog()["canvas_renderer"]["profile"],
            CANVAS_RENDERER_PROFILE
        );
    }

    #[test]
    fn expired_lease_releases_the_engine_for_the_next_render() {
        let mut mgr = CanvasRendererLeaseManager::default();
        let mut host = EmbeddedWebViewHost::default();
        let wakeup = crate::host_window::HostWakeup::noop();
        mgr.acquire("proj_1", "lease_1", "run_1", &mut host, None, 1.0, &wakeup)
            .expect("acquire");
        mgr.poll_expiry(&mut host);
        assert!(mgr.active.is_some());
        mgr.active.as_mut().unwrap().expires_at_ms = 0;
        mgr.poll_expiry(&mut host);
        assert!(mgr.active.is_none());
        assert!(mgr.acquire("proj_1", "lease_2", "run_2", &mut host, None, 1.0, &wakeup).is_ok());
    }
}
