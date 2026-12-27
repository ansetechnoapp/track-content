//! Dispatch des commandes RPC `browser.*` vers l'hôte navigateur intégré (CEF).

use super::BridgeContext;
use crate::ui_bridge::browser::{BrowserCommandSender, BrowserUiCommand, BrowserViewportRect};
use serde_json::{Value, json};

/// Au-delà de quelques surfaces, l’hôte masque de toute façon la page entière.
const MAX_OCCLUSION_RECTS: usize = 32;

fn viewport_rect(value: &Value) -> Option<BrowserViewportRect> {
    Some(BrowserViewportRect {
        x: value.get("x")?.as_f64()?,
        y: value.get("y")?.as_f64()?,
        width: value.get("width")?.as_f64()?,
        height: value.get("height")?.as_f64()?,
    })
}

pub(super) fn dispatch(
    method: &str,
    params: &Value,
    context: &BridgeContext,
) -> Option<Result<Value, (&'static str, String)>> {
    BrowserCommandSender::take_last_sent();
    let result = match method {
        "browser.command.result" => {
            let Some(seq) = params.get("commandSeq").and_then(Value::as_u64) else {
                return Some(Err((
                    "invalid_params",
                    "Le paramètre commandSeq est requis.".to_owned(),
                )));
            };
            return Some(Ok(context
                .browser_state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .command_outcome(seq)));
        }
        "browser.state" => Ok(context
            .browser_state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .snapshot
            .clone()),
        "browser.viewport.sync" => {
            let rect = params.get("rect").and_then(viewport_rect);
            let occlusion_rects = params
                .get("occlusionRects")
                .and_then(Value::as_array)
                .map(|rects| {
                    rects
                        .iter()
                        .take(MAX_OCCLUSION_RECTS)
                        .filter_map(viewport_rect)
                        .collect()
                })
                .unwrap_or_default();
            let mode = params
                .get("mode")
                .and_then(Value::as_str)
                .unwrap_or("hidden")
                .to_owned();
            let visible = params
                .get("visible")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let overlay = params
                .get("overlayOccluding")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            {
                let mut state = context
                    .browser_state
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                state.viewport.mode = mode;
                state.viewport.visible = visible;
                state.viewport.rect = rect;
                state.viewport.overlay_occluding = overlay;
                state.viewport.occlusion_rects = occlusion_rects;
            }
            let _ = context.browser_tx.send(BrowserUiCommand::ViewportSync);
            Ok(json!({"ok": true}))
        }
        "browser.favicon.get" => {
            let key = params
                .get("faviconKey")
                .and_then(Value::as_str)
                .unwrap_or_default();
            context
                .browser_state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .favicons
                .get(key)
                .map(|png| json!({"dataUrl": format!("data:image/png;base64,{png}")}))
                .ok_or(("not_found", "Icône de page indisponible.".to_owned()))
        }
        "browser.rail.toggle" => {
            let _ = context.browser_tx.send(BrowserUiCommand::RailToggle);
            Ok(json!({"ok": true}))
        }
        "browser.dock_overlay.set" => {
            let open = params.get("open").and_then(Value::as_bool).unwrap_or(false);
            let _ = context.browser_tx.send(BrowserUiCommand::DockOverlaySet(open));
            Ok(json!({"ok": true}))
        }
        "browser.session.select" => {
            let view = params
                .get("view")
                .and_then(Value::as_str)
                .unwrap_or("principal")
                .to_owned();
            let session_id = params
                .get("sessionId")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let _ = context
                .browser_tx
                .send(BrowserUiCommand::SessionSelect(view, session_id));
            Ok(json!({"ok": true}))
        }
        "browser.session.create" => {
            let name = params
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .trim()
                .to_owned();
            if name.is_empty() {
                return Some(Err(("invalid_params", "Saisis un nom de session.".to_owned())));
            }
            let _ = context.browser_tx.send(BrowserUiCommand::SessionCreate(name));
            Ok(json!({"ok": true}))
        }
        "browser.session.delete" => {
            let session_id = params
                .get("sessionId")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .trim()
                .to_owned();
            if session_id.is_empty() {
                return Some(Err((
                    "invalid_params",
                    "Identifiant de session manquant.".to_owned(),
                )));
            }
            let _ = context
                .browser_tx
                .send(BrowserUiCommand::SessionDelete(session_id));
            Ok(json!({"ok": true}))
        }
        "browser.session.detach" => {
            let session_id = params
                .get("sessionId")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .trim()
                .to_owned();
            if session_id.is_empty() {
                return Some(Err((
                    "invalid_params",
                    "Identifiant de session manquant.".to_owned(),
                )));
            }
            let _ = context
                .browser_tx
                .send(BrowserUiCommand::SessionDetach(session_id));
            Ok(json!({"ok": true}))
        }
        "browser.session.rename" => {
            let session_id = params
                .get("sessionId")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let name = params
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let _ = context
                .browser_tx
                .send(BrowserUiCommand::SessionRename(session_id, name));
            Ok(json!({"ok": true}))
        }
        "browser.session.retry_catalog" => {
            let _ = context
                .browser_tx
                .send(BrowserUiCommand::SessionRetryCatalog);
            Ok(json!({"ok": true}))
        }
        "browser.page.create" => {
            let _ = context.browser_tx.send(BrowserUiCommand::PageCreate);
            Ok(json!({"ok": true}))
        }
        "browser.page.activate"
        | "browser.page.close"
        | "browser.page.discard"
        | "browser.page.detach"
        | "browser.page.reattach" => {
            let Some(page_id) = params
                .get("pageId")
                .and_then(Value::as_i64)
                .and_then(|value| i32::try_from(value).ok())
            else {
                return Some(Err((
                    "invalid_params",
                    "Le paramètre numérique pageId est requis.".to_owned(),
                )));
            };
            let command = match method {
                "browser.page.activate" => BrowserUiCommand::PageActivate(page_id),
                "browser.page.close" => BrowserUiCommand::PageClose(page_id),
                "browser.page.discard" => BrowserUiCommand::PageDiscard(page_id),
                "browser.page.detach" => BrowserUiCommand::PageDetach(page_id),
                _ => BrowserUiCommand::PageReattach(page_id),
            };
            let _ = context.browser_tx.send(command);
            Ok(json!({"ok": true}))
        }
        "browser.page.open_in_session" => {
            let url = params
                .get("url")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let session_id = params
                .get("sessionId")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let _ = context
                .browser_tx
                .send(BrowserUiCommand::PageOpenInSession(url, session_id));
            Ok(json!({"ok": true}))
        }
        "browser.nav" => {
            let action = params
                .get("action")
                .and_then(Value::as_str)
                .unwrap_or("reload")
                .to_owned();
            let url = params
                .get("url")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let _ = context.browser_tx.send(BrowserUiCommand::Nav(action, url));
            Ok(json!({"ok": true}))
        }
        "browser.media.toggle_picker" => {
            let _ = context
                .browser_tx
                .send(BrowserUiCommand::MediaTogglePicker);
            Ok(json!({"ok": true}))
        }
        "browser.media.import"
        | "browser.media.reverify"
        | "browser.media.retry_failures"
        | "browser.media.open_folder"
        | "browser.media.release_pending" => {
            let command = match method {
                "browser.media.reverify" => BrowserUiCommand::MediaReverify,
                "browser.media.retry_failures" => BrowserUiCommand::MediaRetryFailures,
                "browser.media.open_folder" => BrowserUiCommand::MediaOpenFolder,
                "browser.media.release_pending" => BrowserUiCommand::MediaReleasePending,
                _ => BrowserUiCommand::MediaImport,
            };
            let _ = context.browser_tx.send(command);
            Ok(json!({"ok": true}))
        }
        "browser.media.retry_downloads" => {
            let _ = context
                .browser_tx
                .send(BrowserUiCommand::MediaRetryDownloads);
            Ok(json!({"ok": true}))
        }
        "browser.bookmarks.retry" => {
            let _ = context.browser_tx.send(BrowserUiCommand::BookmarksRetry);
            Ok(json!({"ok": true}))
        }
        "browser.bookmarks.retry_migration" => {
            let _ = context
                .browser_tx
                .send(BrowserUiCommand::BookmarksRetryMigration);
            Ok(json!({"ok": true}))
        }
        "browser.extensions.sync" => {
            let _ = context.browser_tx.send(BrowserUiCommand::ExtensionsSync);
            Ok(json!({"ok": true}))
        }
        "browser.extensions.pick_local" => {
            let kind = params
                .get("kind")
                .and_then(Value::as_str)
                .unwrap_or("folder")
                .trim()
                .to_ascii_lowercase();
            if !matches!(kind.as_str(), "folder" | "crx") {
                return Some(Err((
                    "invalid_params",
                    "Le paramètre kind doit valoir folder ou crx.".to_owned(),
                )));
            }
            let _ = context
                .browser_tx
                .send(BrowserUiCommand::ExtensionsPickLocal(kind));
            Ok(json!({"ok": true}))
        }
        "browser.extensions.install_local" => {
            let path = params
                .get("path")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .trim()
                .to_owned();
            if path.is_empty() {
                return Some(Err((
                    "invalid_params",
                    "Le paramètre path est requis.".to_owned(),
                )));
            }
            let _ = context
                .browser_tx
                .send(BrowserUiCommand::ExtensionsInstallLocal(path));
            Ok(json!({"ok": true}))
        }
        "browser.extensions.set_enabled" => {
            let id = params
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .trim()
                .to_owned();
            let Some(enabled) = params.get("enabled").and_then(Value::as_bool) else {
                return Some(Err((
                    "invalid_params",
                    "Le paramètre booléen enabled est requis.".to_owned(),
                )));
            };
            if id.is_empty() {
                return Some(Err((
                    "invalid_params",
                    "Identifiant d’extension manquant.".to_owned(),
                )));
            }
            let _ = context
                .browser_tx
                .send(BrowserUiCommand::ExtensionsSetEnabled(id, enabled));
            Ok(json!({"ok": true}))
        }
        "browser.extensions.remove" => {
            let id = params
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .trim()
                .to_owned();
            if id.is_empty() {
                return Some(Err((
                    "invalid_params",
                    "Identifiant d’extension manquant.".to_owned(),
                )));
            }
            let _ = context
                .browser_tx
                .send(BrowserUiCommand::ExtensionsRemove(id));
            Ok(json!({"ok": true}))
        }
        "browser.extensions.apply_restart" => {
            let _ = context
                .browser_tx
                .send(BrowserUiCommand::ExtensionsApplyRestart);
            Ok(json!({"ok": true}))
        }
        "browser.extensions.update" => {
            let id = params
                .get("id")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|id| !id.is_empty())
                .map(str::to_owned);
            let accept = params
                .get("acceptPermissions")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if accept && id.is_none() {
                return Some(Err((
                    "invalid_params",
                    "acceptPermissions exige l’identifiant d’une seule extension.".to_owned(),
                )));
            }
            let _ = context
                .browser_tx
                .send(BrowserUiCommand::ExtensionsUpdate(id, accept));
            Ok(json!({"ok": true}))
        }
        "browser.presentation.retry" => {
            let _ = context
                .browser_tx
                .send(BrowserUiCommand::PresentationRetry);
            Ok(json!({"ok": true}))
        }
        "browser.close.retry" => {
            let _ = context.browser_tx.send(BrowserUiCommand::CloseRetry);
            Ok(json!({"ok": true}))
        }
        "browser.errors.dismiss" => {
            let _ = context.browser_tx.send(BrowserUiCommand::ErrorsDismiss);
            Ok(json!({"ok": true}))
        }
        "browser.errors.retry" => {
            let _ = context.browser_tx.send(BrowserUiCommand::ErrorsRetry);
            Ok(json!({"ok": true}))
        }
        _ => return None,
    };
    if method != "browser.state" && result.is_ok() {
        context.notify_host_wakeup();
    }
    let seq = BrowserCommandSender::take_last_sent();
    let result = result.map(|mut value| {
        if let (Some(seq), Some(object)) = (seq, value.as_object_mut()) {
            object.insert("commandSeq".to_owned(), json!(seq));
        }
        value
    });
    Some(result)
}
