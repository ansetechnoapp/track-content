//! Routes RPC `channel_publish.*` (Lot 3B — parité 1:1 avec `channel-publish *` + pont CEF).

use super::browser::BrowserUiCommand;
use super::handlers::BridgeContext;
use super::protocol::PushEvent;
use crate::channel_analytics::ChannelScope;
use crate::channel_publish::{
    self, PublishError, YouTubeUploadRequest, oauth, youtube_upload,
};
use serde::Serialize;
use serde_json::{Value, json};
use std::sync::{Mutex, PoisonError};

type RpcError = (&'static str, String);
type RpcResult = Result<Value, RpcError>;

static CURRENT_UPLOAD_ATTEMPT: Mutex<Option<Value>> = Mutex::new(None);

pub fn dispatch(
    method: &str,
    params: &Value,
    context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> Option<RpcResult> {
    if !method.starts_with("channel_publish.") {
        return None;
    }
    Some(handle(method, params, context, events))
}

fn handle(
    method: &str,
    params: &Value,
    context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> RpcResult {
    let channel = optional_string(params, &["channelId", "channel_id"])?;
    match method {
        "channel_publish.status" => {
            let summary = channel_publish::status_summary(channel.as_deref()).map_err(rpc_error)?;
            let oauth_attempt = CURRENT_UPLOAD_ATTEMPT
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            Ok(json!({
                "summary": summary,
                "oauthAttempt": oauth_attempt,
            }))
        }
        "channel_publish.oauth.start" => start_upload_oauth(channel.as_deref(), params, context),
        "channel_publish.oauth.disconnect" => {
            let scope = ChannelScope::load(channel.as_deref())
                .map_err(|err| (err.code, err.message))?;
            oauth::disconnect(&scope).map_err(rpc_error)?;
            events.push(PushEvent::new(
                "channel_publish.updated",
                json!({ "channelId": scope.channel.channel_id }),
            ));
            Ok(json!({
                "disconnected": true,
                "channelId": scope.channel.channel_id,
            }))
        }
        "channel_publish.youtube.upload" => {
            let source = params
                .get("request")
                .or_else(|| params.get("payload"))
                .unwrap_or(params);
            let req: YouTubeUploadRequest = serde_json::from_value(source.clone()).map_err(|err| {
                ("invalid_params", format!("Requête channel_publish.youtube.upload invalide : {err}"))
            })?;
            let report =
                youtube_upload::upload_video(channel.as_deref(), &req).map_err(rpc_error)?;
            if report.linked_item_id.is_some()
                && let Ok(plan_store) = crate::channel_plan::store::ChannelPlanStore::open()
                && let Ok(summary) = plan_store.summary_json(Some(&report.channel_id))
            {
                events.push(PushEvent::new("channel_plan.updated", summary));
            }
            events.push(PushEvent::new(
                "channel_publish.updated",
                json!({ "channelId": report.channel_id, "externalVideoId": report.external_video_id }),
            ));
            to_json(report)
        }
        "channel_publish.open_studio" => {
            let video_id = optional_string(params, &["videoId", "video_id", "externalVideoId"])?
                .filter(|s| !s.trim().is_empty())
                .ok_or(("invalid_params", "Paramètre requis : videoId.".to_owned()))?;
            let target =
                channel_publish::studio_bridge_target(channel.as_deref(), &video_id).map_err(rpc_error)?;
            let mut opened_in_cef = false;
            if let Some(ref session_id) = target.cef_session_id {
                let _ = context.browser_tx.send(BrowserUiCommand::PageOpenInSession(
                    target.studio_edit_url.clone(),
                    session_id.clone(),
                ));
                opened_in_cef = true;
            }
            Ok(json!({
                "openedInCef": opened_in_cef,
                "target": target,
            }))
        }
        _ => Err((
            "unknown_method",
            format!("Méthode de publication inconnue : {method}"),
        )),
    }
}

fn start_upload_oauth(
    channel: Option<&str>,
    params: &Value,
    context: &BridgeContext,
) -> RpcResult {
    let scope = ChannelScope::load(channel).map_err(|err| (err.code, err.message))?;
    let attempt = oauth::UploadOAuthAttempt::begin(&scope).map_err(rpc_error)?;
    if params
        .get("openSystemBrowser")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        crate::google_drive::oauth::open_in_system_browser(&attempt.authorize_url)
            .map_err(|error| ("browser_open_error", error))?;
    } else if let Some(session_id) = channel_publish::channel_cef_session_id(&scope)
        && params
            .get("openInCef")
            .and_then(Value::as_bool)
            .unwrap_or(false)
    {
        let _ = context.browser_tx.send(BrowserUiCommand::PageOpenInSession(
            attempt.authorize_url.clone(),
            session_id,
        ));
    }
    let attempt_id = uuid::Uuid::new_v4().simple().to_string();
    let channel_id = scope.channel.channel_id;
    let pending = json!({
        "status": "pending",
        "attemptId": attempt_id,
        "channelId": channel_id,
        "authorizeUrl": attempt.authorize_url,
    });
    *CURRENT_UPLOAD_ATTEMPT
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = Some(pending.clone());
    let hub = context.hub.clone();
    std::thread::spawn(move || {
        let outcome = attempt.finish(&channel_id);
        let result = match outcome {
            Ok(identity) => json!({
                "status": "connected",
                "attemptId": attempt_id,
                "channelId": channel_id,
                "externalChannelId": identity.external_channel_id,
                "externalHandle": identity.external_handle,
            }),
            Err(error) => json!({
                "status": "error",
                "attemptId": attempt_id,
                "channelId": channel_id,
                "code": error.code,
                "error": error.message,
            }),
        };
        *CURRENT_UPLOAD_ATTEMPT
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(result.clone());
        if let Some(hub) = hub {
            hub.broadcast(&PushEvent::new("channel_publish.oauth.updated", result));
        }
    });
    Ok(pending)
}

fn optional_string(params: &Value, names: &[&str]) -> Result<Option<String>, RpcError> {
    for name in names {
        if let Some(value) = params.get(*name) {
            return value
                .as_str()
                .map(|value| Some(value.to_owned()))
                .ok_or_else(|| {
                    (
                        "invalid_params",
                        format!("Le paramètre {name} doit être une chaîne."),
                    )
                });
        }
    }
    Ok(None)
}

fn to_json<T: Serialize>(value: T) -> RpcResult {
    serde_json::to_value(value).map_err(|error| {
        (
            "serialization_error",
            format!("Réponse de publication invalide : {error}"),
        )
    })
}

fn rpc_error(error: PublishError) -> RpcError {
    (error.code, error.message)
}
