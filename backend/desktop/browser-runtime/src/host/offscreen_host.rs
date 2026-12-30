//! Gestion du client CEF windowless (OSR / CanvasRenderer) et de ses baux d'autorisation.

use super::{STATE, emit, parent_alive};
use crate::protocol::{Event, parse_offscreen_renderer_url};
use cef::*;
use std::sync::RwLock;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ActiveOffscreenRendererAuthorization {
    pub(super) lease_id: String,
    pub(super) owner_run_id: String,
    pub(super) url: String,
}

static OFFSCREEN_RENDERER_AUTHORIZATION: RwLock<Option<ActiveOffscreenRendererAuthorization>> =
    RwLock::new(None);

#[derive(Clone, Debug)]
pub(crate) struct PendingOffscreenRendererReset {
    pub(super) request_id: String,
    pub(super) lease_id: String,
    pub(super) owner_run_id: String,
}

pub(super) fn valid_request_id(request_id: &str) -> bool {
    !request_id.is_empty()
        && request_id.len() <= 80
        && request_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

pub(super) fn valid_offscreen_renderer_run_id(run_id: &str) -> bool {
    !run_id.is_empty()
        && run_id.len() <= 128
        && run_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
}

pub(super) fn create_offscreen_renderer_browser() -> bool {
    let context = STATE.with(|state| {
        state
            .borrow()
            .as_ref()
            .and_then(|state| state.offscreen_context.clone())
    });
    let Some(mut context) = context else {
        return false;
    };
    let window = crate::offscreen_renderer::window_info();
    let settings = crate::offscreen_renderer::browser_settings();
    let mut client = OffscreenClient::new();
    browser_host_create_browser(
        Some(&window),
        Some(&mut client),
        Some(&CefString::from(crate::offscreen_renderer::TARGET_URL)),
        Some(&settings),
        None,
        Some(&mut context),
    ) == 1
}

wrap_client! {
    struct OffscreenClient;
    impl Client {
        fn life_span_handler(&self) -> Option<LifeSpanHandler> { Some(OffscreenLifetime::new()) }
        fn render_handler(&self) -> Option<RenderHandler> { Some(crate::offscreen_renderer::handler()) }
        fn request_handler(&self) -> Option<RequestHandler> { Some(OffscreenRequest::new()) }
        fn load_handler(&self) -> Option<LoadHandler> { Some(OffscreenVisibility::new()) }
    }
}

wrap_life_span_handler! {
    struct OffscreenLifetime;
    impl LifeSpanHandler {
        fn on_before_popup(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _popup_id: i32,
            _target_url: Option<&CefString>,
            _target_frame_name: Option<&CefString>,
            _target_disposition: WindowOpenDisposition,
            _user_gesture: i32,
            _popup_features: Option<&PopupFeatures>,
            _window_info: Option<&mut WindowInfo>,
            _client: Option<&mut Option<Client>>,
            _settings: Option<&mut BrowserSettings>,
            _extra_info: Option<&mut Option<DictionaryValue>>,
            _no_javascript_access: Option<&mut i32>,
        ) -> i32 {
            1
        }

        fn on_after_created(&self, browser: Option<&mut Browser>) {
            let Some(browser) = browser else { return; };
            let closing = STATE.with(|state| {
                let mut state = state.borrow_mut();
                let Some(state) = state.as_mut() else { return true; };
                state.live_browsers.insert(browser.identifier(), browser.clone());
                state.offscreen_browser_id = Some(browser.identifier());
                state.closing
            });
            if let Some(host) = browser.host() {
                if closing {
                    host.close_browser(1);
                } else {
                    host.was_hidden(1);
                    host.set_windowless_frame_rate(1);
                }
            }
        }

        fn on_before_close(&self, browser: Option<&mut Browser>) {
            let Some(browser) = browser else { return; };
            let identifier = browser.identifier();
            let runtime_closed = STATE.with(|state| {
                let mut state = state.borrow_mut();
                let Some(state) = state.as_mut() else { return false; };
                state.live_browsers.remove(&identifier);
                if state.offscreen_browser_id == Some(identifier) {
                    state.offscreen_browser_id = None;
                }
                if !parent_alive(&state.config) { state.closing = true; }
                state.closing && state.live_browsers.is_empty()
            });
            if runtime_closed {
                emit(Event::Closed);
                quit_message_loop();
            }
        }
    }
}

wrap_request_handler! {
    struct OffscreenRequest;
    impl RequestHandler {
        fn on_before_browse(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            _user_gesture: i32,
            _is_redirect: i32,
        ) -> i32 {
            let is_main_frame = frame.is_some_and(|frame| frame.is_main() != 0);
            let Some(request) = request else { return 1; };
            let target = CefString::from(&request.url()).to_string();
            let authorization = active_offscreen_renderer_authorization();
            if offscreen_navigation_allowed(is_main_frame, &target, authorization.as_ref()) {
                0
            } else {
                1
            }
        }
    }
}

pub(super) fn update_offscreen_renderer_authorization(
    lease_id: &str,
    owner_run_id: &str,
    url: Option<&str>,
) -> Result<(), String> {
    if !valid_request_id(lease_id) || !valid_offscreen_renderer_run_id(owner_run_id) {
        return Err("Identité de bail ou de run OSR invalide.".into());
    }
    let claims = url.map(parse_offscreen_renderer_url).transpose()?;
    if claims
        .as_ref()
        .is_some_and(|claims| claims.run_id != owner_run_id)
    {
        return Err("L’URL autorisée désigne un autre run.".into());
    }

    let mut active = OFFSCREEN_RENDERER_AUTHORIZATION
        .write()
        .map_err(|_| "État d’autorisation OSR indisponible.".to_owned())?;
    match (active.as_ref(), claims) {
        (None, Some(claims)) => {
            *active = Some(ActiveOffscreenRendererAuthorization {
                lease_id: lease_id.to_owned(),
                owner_run_id: owner_run_id.to_owned(),
                url: claims.canonical_url,
            });
            Ok(())
        }
        (Some(current), Some(claims))
            if current.lease_id == lease_id
                && current.owner_run_id == owner_run_id
                && current.url == claims.canonical_url =>
        {
            Ok(())
        }
        (Some(current), Some(_))
            if current.lease_id == lease_id && current.owner_run_id == owner_run_id =>
        {
            Err("L’URL autorisée pour ce bail est déjà fixée et ne peut pas être remplacée.".into())
        }
        (Some(_), Some(_)) => Err("Une autre autorisation OSR est déjà active.".into()),
        (Some(current), None)
            if current.lease_id == lease_id && current.owner_run_id == owner_run_id =>
        {
            *active = None;
            Ok(())
        }
        (None, None) => Ok(()),
        (Some(_), None) => {
            Err("Le bail et le run ne correspondent pas à l’autorisation OSR.".into())
        }
    }
}

fn active_offscreen_renderer_authorization() -> Option<ActiveOffscreenRendererAuthorization> {
    OFFSCREEN_RENDERER_AUTHORIZATION
        .read()
        .ok()
        .and_then(|authorization| authorization.clone())
}

fn offscreen_render_url_allowed(
    target: &str,
    authorization: Option<&ActiveOffscreenRendererAuthorization>,
) -> bool {
    target == crate::offscreen_renderer::TARGET_URL
        || authorization.is_some_and(|active| target == active.url)
}

fn offscreen_render_url_active(
    target: &str,
    authorization: Option<&ActiveOffscreenRendererAuthorization>,
) -> bool {
    authorization.is_some_and(|active| target == active.url)
}

fn offscreen_navigation_allowed(
    is_main_frame: bool,
    target: &str,
    authorization: Option<&ActiveOffscreenRendererAuthorization>,
) -> bool {
    is_main_frame && offscreen_render_url_allowed(target, authorization)
}

pub(super) fn emit_offscreen_renderer_authorization_result(
    request_id: String,
    lease_id: String,
    owner_run_id: String,
    error: Option<String>,
) {
    emit(Event::OffscreenRendererAuthorizationResult {
        request_id,
        lease_id,
        owner_run_id,
        accepted: error.is_none(),
        error,
    });
}

// `None` means the blank-slot navigation is pending. The release ACK is sent
// only by `on_load_end`, after CEF confirms that the main frame reached it.
pub(super) fn begin_offscreen_renderer_reset(
    request_id: String,
    lease_id: String,
    owner_run_id: String,
) -> Option<Result<(), String>> {
    let browser = STATE.with(|state| {
        let state = state.borrow();
        let state = state.as_ref()?;
        state
            .offscreen_browser_id
            .and_then(|identifier| state.live_browsers.get(&identifier).cloned())
    });
    let Some(browser) = browser else {
        return Some(Err(
            "Cible windowless non prête pour sa remise au repos.".into()
        ));
    };
    let Some(frame) = browser.main_frame() else {
        return Some(Err("Frame principale windowless indisponible.".into()));
    };
    let current_url = CefString::from(&frame.url()).to_string();
    if current_url == crate::offscreen_renderer::TARGET_URL {
        hide_offscreen_renderer();
        return Some(Ok(()));
    }
    let accepted = STATE.with(|state| {
        let mut state = state.borrow_mut();
        let Some(state) = state.as_mut() else {
            return false;
        };
        if state.pending_offscreen_renderer_reset.is_some() {
            return false;
        }
        state.pending_offscreen_renderer_reset = Some(PendingOffscreenRendererReset {
            request_id,
            lease_id,
            owner_run_id,
        });
        true
    });
    if !accepted {
        return Some(Err("Une remise au repos OSR est déjà en cours.".into()));
    }
    frame.load_url(Some(&CefString::from(
        crate::offscreen_renderer::TARGET_URL,
    )));
    None
}

fn hide_offscreen_renderer() {
    let browser = STATE.with(|state| {
        let state = state.borrow();
        let state = state.as_ref()?;
        state
            .offscreen_browser_id
            .and_then(|identifier| state.live_browsers.get(&identifier).cloned())
    });
    if let Some(browser) = browser
        && let Some(host) = browser.host()
    {
        host.set_windowless_frame_rate(1);
        host.was_hidden(1);
    }
}

pub(super) fn wake_offscreen_renderer() {
    let browser = STATE.with(|state| {
        let state = state.borrow();
        let state = state.as_ref()?;
        state
            .offscreen_browser_id
            .and_then(|identifier| state.live_browsers.get(&identifier).cloned())
    });
    if let Some(browser) = browser
        && let Some(host) = browser.host()
    {
        // A hidden windowless renderer may stop servicing DevTools commands.
        // Wake it before the controller navigates or evaluates the render page.
        host.set_windowless_frame_rate(60);
        host.was_hidden(0);
    }
}

wrap_load_handler! {
    struct OffscreenVisibility;
    impl LoadHandler {
        fn on_load_start(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            _transition_type: TransitionType,
        ) {
            let (Some(browser), Some(frame)) = (browser, frame) else { return; };
            if frame.is_main() == 0 { return; }
            let authorization = active_offscreen_renderer_authorization();
            let active = offscreen_render_url_active(
                &CefString::from(&frame.url()).to_string(),
                authorization.as_ref(),
            );
            if let Some(host) = browser.host() {
                host.set_windowless_frame_rate(if active { 60 } else { 1 });
                host.was_hidden(if active { 0 } else { 1 });
            }
        }

        fn on_load_end(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            _http_status_code: i32,
        ) {
            let (Some(browser), Some(frame)) = (browser, frame) else { return; };
            if frame.is_main() == 0
                || CefString::from(&frame.url()).to_string()
                    != crate::offscreen_renderer::TARGET_URL
            {
                return;
            }
            let pending = STATE.with(|state| {
                let mut state = state.borrow_mut();
                let state = state.as_mut()?;
                if state.offscreen_browser_id != Some(browser.identifier()) { return None; }
                state.pending_offscreen_renderer_reset.take()
            });
            if let Some(pending) = pending {
                hide_offscreen_renderer();
                emit_offscreen_renderer_authorization_result(
                    pending.request_id,
                    pending.lease_id,
                    pending.owner_run_id,
                    None,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ActiveOffscreenRendererAuthorization, offscreen_navigation_allowed,
        offscreen_render_url_active, offscreen_render_url_allowed,
    };
    use crate::protocol::parse_offscreen_renderer_url;

    const VALID_OFFSCREEN_RENDER_ROUTE: &str = "http://127.0.0.1:17384/?token=0123456789abcdef0123456789abcdef0123456789abcdef&projectId=00000001&compositionId=123e4567-e89b-12d3-a456-426614174000&revision=1&runId=123e4567-e89b-12d3-a456-426614174001&renderMode=cef_osr&tcRenderer=1";
    const VALID_CANVAS_RENDER_ROUTE: &str = "http://127.0.0.1:17384/?token=0123456789abcdef0123456789abcdef0123456789abcdef&projectId=00000001&runId=agent-run-123e4567-e89b-12d3-a456-426614174000&renderer=canvas-webcodecs&action=render&renderMode=cef_osr&tcRenderer=1";

    fn authorization_for(url: &str, lease_id: &str) -> ActiveOffscreenRendererAuthorization {
        let claims = parse_offscreen_renderer_url(url)
            .expect("the test route must satisfy the shared OSR URL contract");
        ActiveOffscreenRendererAuthorization {
            lease_id: lease_id.to_owned(),
            owner_run_id: claims.run_id,
            url: claims.canonical_url,
        }
    }

    #[test]
    fn offscreen_renderer_allows_only_its_local_root_route() {
        let studio_authorization = authorization_for(VALID_OFFSCREEN_RENDER_ROUTE, "lease-studio");
        let canvas_authorization = authorization_for(VALID_CANVAS_RENDER_ROUTE, "lease-canvas");
        let export_frame_route =
            VALID_CANVAS_RENDER_ROUTE.replace("action=render", "action=export-frame");
        let export_frame_authorization =
            authorization_for(&export_frame_route, "lease-export-frame");

        assert!(offscreen_render_url_allowed(
            "about:blank#track-content-offscreen-renderer-v1",
            None
        ));
        assert!(!offscreen_render_url_allowed(
            VALID_OFFSCREEN_RENDER_ROUTE,
            None
        ));
        assert!(offscreen_render_url_allowed(
            VALID_OFFSCREEN_RENDER_ROUTE,
            Some(&studio_authorization)
        ));
        assert!(offscreen_render_url_allowed(
            VALID_CANVAS_RENDER_ROUTE,
            Some(&canvas_authorization)
        ));
        assert!(offscreen_render_url_allowed(
            &export_frame_route,
            Some(&export_frame_authorization)
        ));
        assert!(offscreen_render_url_active(
            VALID_OFFSCREEN_RENDER_ROUTE,
            Some(&studio_authorization)
        ));
        assert!(!offscreen_render_url_active(
            "about:blank#track-content-offscreen-renderer-v1",
            Some(&studio_authorization)
        ));
        assert!(!offscreen_render_url_allowed(
            VALID_CANVAS_RENDER_ROUTE,
            Some(&studio_authorization)
        ));
        assert!(!offscreen_render_url_allowed(
            &VALID_OFFSCREEN_RENDER_ROUTE.replace("http://", "https://"),
            Some(&studio_authorization)
        ));
        assert!(!offscreen_render_url_allowed(
            &VALID_OFFSCREEN_RENDER_ROUTE.replace("127.0.0.1", "localhost"),
            Some(&studio_authorization)
        ));
        assert!(!offscreen_render_url_allowed(
            &VALID_OFFSCREEN_RENDER_ROUTE.replace("/?token=", "/composition.js?token="),
            Some(&studio_authorization)
        ));
        assert!(!offscreen_render_url_allowed(
            &format!("{VALID_OFFSCREEN_RENDER_ROUTE}&other=1"),
            Some(&studio_authorization)
        ));
        assert!(!offscreen_render_url_allowed(
            &format!("{VALID_OFFSCREEN_RENDER_ROUTE}&tcRenderer=1"),
            Some(&studio_authorization)
        ));
        assert!(!offscreen_render_url_allowed(
            &VALID_OFFSCREEN_RENDER_ROUTE.replace("&tcRenderer=1", ""),
            Some(&studio_authorization)
        ));
        assert!(!offscreen_render_url_allowed(
            &VALID_OFFSCREEN_RENDER_ROUTE.replace("renderMode=cef_osr", "renderMode=tools_iframe"),
            Some(&studio_authorization)
        ));
        assert!(!offscreen_render_url_allowed(
            &VALID_CANVAS_RENDER_ROUTE.replace("renderer=canvas-webcodecs", "renderer=other"),
            Some(&canvas_authorization)
        ));
        assert!(!offscreen_render_url_allowed(
            &VALID_CANVAS_RENDER_ROUTE.replace("action=render", "action=navigate"),
            Some(&canvas_authorization)
        ));
        assert!(!offscreen_render_url_allowed(
            &VALID_CANVAS_RENDER_ROUTE.replace("&tcRenderer=1", "&tcRenderer=1&other=1"),
            Some(&canvas_authorization)
        ));
        assert!(!offscreen_render_url_allowed(
            &VALID_CANVAS_RENDER_ROUTE.replace("127.0.0.1:17384", "127.0.0.1"),
            Some(&canvas_authorization)
        ));
        assert!(!offscreen_render_url_allowed(
            "http://127.0.0.1:17384/",
            Some(&canvas_authorization)
        ));
    }

    #[test]
    fn offscreen_renderer_blocks_subframe_navigation() {
        let authorization = authorization_for(VALID_OFFSCREEN_RENDER_ROUTE, "lease-navigation");
        assert!(offscreen_navigation_allowed(
            true,
            VALID_OFFSCREEN_RENDER_ROUTE,
            Some(&authorization)
        ));
        assert!(!offscreen_navigation_allowed(
            false,
            VALID_OFFSCREEN_RENDER_ROUTE,
            Some(&authorization)
        ));
        assert!(!offscreen_navigation_allowed(
            true,
            VALID_OFFSCREEN_RENDER_ROUTE,
            None
        ));
        assert!(!offscreen_navigation_allowed(
            false,
            "https://example.com/frame.html",
            Some(&authorization)
        ));
    }
}
