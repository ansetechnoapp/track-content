//! CEF windowless browser reserved for project rendering jobs.
use cef::*;
use std::path::Path;

pub const TARGET_URL: &str = "about:blank#track-content-offscreen-renderer-v1";
const VIEW_WIDTH: i32 = 1920;
const VIEW_HEIGHT: i32 = 1080;
const FRAME_RATE: i32 = 60;

pub fn create_context(profile: &Path) -> Result<RequestContext, String> {
    let cache_path = profile.join("Renderer");
    std::fs::create_dir_all(&cache_path).map_err(|error| {
        format!("Impossible de préparer le profil isolé du rendu CEF : {error}")
    })?;
    let settings = RequestContextSettings {
        cache_path: CefString::from(cache_path.to_string_lossy().as_ref()),
        persist_session_cookies: 0,
        ..Default::default()
    };
    request_context_create_context(Some(&settings), None)
        .ok_or_else(|| "Création du contexte CEF isolé pour le rendu impossible.".to_owned())
}

pub fn window_info() -> WindowInfo {
    let mut info = WindowInfo {
        runtime_style: RuntimeStyle::ALLOY,
        bounds: Rect {
            x: 0,
            y: 0,
            width: VIEW_WIDTH,
            height: VIEW_HEIGHT,
        },
        ..Default::default()
    }
    .set_as_windowless(sys::HWND(std::ptr::null_mut()));
    info.shared_texture_enabled = 1;
    info
}

pub fn browser_settings() -> BrowserSettings {
    BrowserSettings {
        windowless_frame_rate: FRAME_RATE,
        background_color: 0xFF080D0F,
        ..Default::default()
    }
}

pub fn handler() -> RenderHandler {
    RenderSurface::new()
}

wrap_render_handler! {
    struct RenderSurface;
    impl RenderHandler {
        fn view_rect(&self, _browser: Option<&mut Browser>, rect: Option<&mut Rect>) {
            let Some(rect) = rect else { return; };
            rect.x = 0;
            rect.y = 0;
            rect.width = VIEW_WIDTH;
            rect.height = VIEW_HEIGHT;
        }

        fn on_paint(
            &self,
            _browser: Option<&mut Browser>,
            _type_: PaintElementType,
            _dirty_rects: Option<&[Rect]>,
            _buffer: *const u8,
            _width: i32,
            _height: i32,
        ) {}

        fn on_accelerated_paint(
            &self,
            _browser: Option<&mut Browser>,
            _type_: PaintElementType,
            _dirty_rects: Option<&[Rect]>,
            _info: Option<&AcceleratedPaintInfo>,
        ) {}
    }
}
