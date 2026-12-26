//! Routes `analytics.*` : audience d’une chaîne, accord Google, imports, courbe et sonde.

use super::handlers::BridgeContext;
use super::protocol::PushEvent;
use crate::channel_analytics::{
    AnalyticsError, AnalyticsPlatform, AnalyticsResult, ChannelScope, overview, post_mortem,
    probes::{self, BrowserActivity, ProbeRecipeId},
    sync,
    youtube_oauth::{self, ChannelOAuthAttempt, VerifiedYouTubeChannelIdentity},
};
use crate::events::EventHub;
use serde::Serialize;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

type RpcError = (&'static str, String);
type RpcResult = Result<Value, RpcError>;

/// Dernière demande d’accord Google : la seule que l’interface suit.
static CURRENT_ATTEMPT: Mutex<Option<Value>> = Mutex::new(None);

pub fn dispatch(
    method: &str,
    params: &Value,
    context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> Option<RpcResult> {
    method.starts_with("analytics.").then(|| handle(method, params, context, events))
}

fn handle(
    method: &str,
    params: &Value,
    context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> RpcResult {
    match method {
        "analytics.pulse" => reply(overview::pulse(channel_id(params).as_deref())),
        "analytics.overview" => reply(overview::channel(&scope(params)?)),
        "analytics.video_for_project" => {
            let project = project_reference(params, &["projectId", "project_id"], context)?;
            let scope = scope(params)?;
            reply(post_mortem::curve_for_project(
                &scope.account_id,
                requested_channel(params, &scope),
                &project,
                composition_id(params).as_deref(),
            ))
        }
        "analytics.post_mortem" => {
            let names = ["target", "projectId", "project_id", "externalVideoId", "external_video_id"];
            let target = project_reference(params, &names, context)?;
            let scope = scope(params)?;
            reply(post_mortem::report(
                &scope.account_id,
                requested_channel(params, &scope),
                &target,
                composition_id(params).as_deref(),
            ))
        }
        "analytics.probe" => probe(params, context),
        "analytics.sync_youtube" => {
            let scope = scope(params)?;
            updated(&scope, events, sync::sync_youtube(&scope))
        }
        "analytics.reporting_sync" => {
            let scope = scope(params)?;
            updated(&scope, events, sync::sync_reach(&scope))
        }
        "analytics.import_tiktok_csv" => import_tiktok_csv(params, events),
        "analytics.oauth.start" => start_oauth(params, context),
        "analytics.oauth.status" => Ok(current_attempt()
            .clone()
            .unwrap_or_else(|| json!({ "status": "idle" }))),
        "analytics.oauth.disconnect" => {
            let scope = scope(params)?;
            youtube_oauth::disconnect(&scope).map_err(rpc_error)?;
            events.push(PushEvent::new("workspace.changed", workspace_summary()?));
            let done = json!({ "disconnected": true, "channelId": scope.channel.channel_id });
            updated(&scope, events, Ok(done))
        }
        other => Err(("unknown_method", format!("Méthode analytique inconnue : {other}"))),
    }
}

fn probe(params: &Value, context: &BridgeContext) -> RpcResult {
    let scope = scope(params)?;
    let recipe = text(params, &["recipe"])
        .ok_or_else(|| ("invalid_params", "Paramètre recipe requis.".to_owned()))?;
    let recipe = ProbeRecipeId::parse(&recipe).map_err(rpc_error)?;
    let visual = params.get("visualCapture").and_then(Value::as_bool).unwrap_or(false);
    let browser = {
        let state = context.browser_state.lock().unwrap_or_else(PoisonError::into_inner);
        BrowserActivity::from_snapshot(&state.snapshot)
    };
    let video_id = text(params, &["videoId", "video_id"]);
    reply(probes::prepare_for_desktop(&scope, recipe, video_id, visual, browser))
}

/// Sans `filePath`, ouvre le sélecteur de fichiers du système.
fn import_tiktok_csv(params: &Value, events: &mut Vec<PushEvent>) -> RpcResult {
    let scope = scope(params)?;
    scope.ensure_unlocked().map_err(rpc_error)?;
    scope.require(AnalyticsPlatform::Tiktok).map_err(rpc_error)?;
    let video = video_level(params)?;
    let path = match text(params, &["filePath", "file_path"]) {
        Some(path) => PathBuf::from(path),
        None => {
            let picked = rfd::FileDialog::new()
                .set_title("Importer un export TikTok Studio")
                .add_filter("Export CSV TikTok Studio", &["csv"])
                .pick_file();
            match picked {
                Some(path) => path,
                None => return Ok(json!({ "cancelled": true })),
            }
        }
    };
    let video = video.as_ref().map(|(id, seconds)| (id.as_str(), *seconds));
    updated(&scope, events, sync::import_tiktok_csv(&scope, &path, video))
}

fn video_level(params: &Value) -> Result<Option<(String, f64)>, RpcError> {
    let seconds = params
        .get("durationSec")
        .or_else(|| params.get("duration_sec"))
        .and_then(Value::as_f64)
        .filter(|seconds| seconds.is_finite() && *seconds > 0.0);
    let video_id = text(params, &["videoId", "video_id"]);
    match (text(params, &["level"]).as_deref(), video_id, seconds) {
        (None | Some("overview"), None, _) => Ok(None),
        (None | Some("video"), Some(video_id), Some(seconds)) => Ok(Some((video_id, seconds))),
        _ => Err((
            "invalid_params",
            "La courbe d’une vidéo demande son identifiant et sa durée en secondes.".to_owned(),
        )),
    }
}

fn start_oauth(params: &Value, context: &BridgeContext) -> RpcResult {
    let scope = scope(params)?;
    let attempt = ChannelOAuthAttempt::begin(&scope).map_err(rpc_error)?;
    if params.get("openSystemBrowser").and_then(Value::as_bool).unwrap_or(false) {
        crate::google_drive::oauth::open_in_system_browser(&attempt.authorize_url)
            .map_err(|error| ("browser_open_error", error))?;
    }
    let attempt_id = uuid::Uuid::new_v4().simple().to_string();
    let channel_id = scope.channel.channel_id;
    let pending = json!({
        "status": "pending",
        "attemptId": attempt_id,
        "channelId": channel_id,
        "authorizeUrl": attempt.authorize_url,
    });
    *current_attempt() = Some(pending.clone());
    let hub = context.hub.clone();
    std::thread::spawn(move || {
        let outcome = attempt.finish(&channel_id);
        let Some(result) = settle_attempt(&attempt_id, &channel_id, &outcome) else {
            return;
        };
        let Some(hub) = hub else { return };
        hub.broadcast(&PushEvent::new("analytics.oauth.updated", result));
        if outcome.is_ok() {
            publish_new_connection(&hub, &channel_id);
        }
    });
    Ok(pending)
}

/// Une demande remplacée par une plus récente expire en silence, mais un accord donné compte toujours.
fn settle_attempt(
    attempt_id: &str,
    channel_id: &str,
    outcome: &AnalyticsResult<VerifiedYouTubeChannelIdentity>,
) -> Option<Value> {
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
    let mut current = current_attempt();
    let followed = current.as_ref().is_some_and(|attempt| attempt["attemptId"] == attempt_id);
    if !followed && outcome.is_err() {
        return None;
    }
    *current = Some(result.clone());
    Some(result)
}

fn publish_new_connection(hub: &Arc<EventHub>, channel_id: &str) {
    match workspace_summary() {
        Ok(summary) => hub.broadcast(&PushEvent::new("workspace.changed", summary)),
        Err((_, error)) => eprintln!("[analytics] Fiche de chaîne non rafraîchie : {error}"),
    }
    hub.broadcast(&PushEvent::new("analytics.updated", json!({ "channelId": channel_id })));
}

fn current_attempt() -> std::sync::MutexGuard<'static, Option<Value>> {
    CURRENT_ATTEMPT.lock().unwrap_or_else(PoisonError::into_inner)
}

fn workspace_summary() -> RpcResult {
    crate::workspace_hub::bootstrap_summary_json().map_err(|error| ("workspace_unavailable", error))
}

fn updated<T: Serialize>(
    scope: &ChannelScope,
    events: &mut Vec<PushEvent>,
    result: AnalyticsResult<T>,
) -> RpcResult {
    // Un refus peut aussi changer l’état affiché, par exemple une connexion révoquée.
    let channel_id = &scope.channel.channel_id;
    events.push(PushEvent::new("analytics.updated", json!({ "channelId": channel_id })));
    reply(result)
}

fn scope(params: &Value) -> Result<ChannelScope, RpcError> {
    ChannelScope::load(channel_id(params).as_deref()).map_err(rpc_error)
}

fn channel_id(params: &Value) -> Option<String> {
    text(params, &["channelId", "channel_id"])
}

/// La chaîne ne filtre que si elle est demandée : la chaîne active n’est qu’un repli.
fn requested_channel<'a>(params: &Value, scope: &'a ChannelScope) -> Option<&'a str> {
    channel_id(params).map(|_| scope.channel.channel_id.as_str())
}

fn composition_id(params: &Value) -> Option<String> {
    text(params, &["compositionId", "composition_id"])
}

fn project_reference(
    params: &Value,
    names: &[&str],
    context: &BridgeContext,
) -> Result<String, RpcError> {
    text(params, names)
        .or_else(|| Some(context.active_project_and_folder().0))
        .filter(|reference| !reference.trim().is_empty())
        .ok_or_else(|| ("invalid_params", "Aucun projet ni aucune vidéo désignés.".to_owned()))
}

fn text(params: &Value, names: &[&str]) -> Option<String> {
    names
        .iter()
        .find_map(|name| params.get(*name))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

fn reply<T: Serialize>(result: AnalyticsResult<T>) -> RpcResult {
    serde_json::to_value(result.map_err(rpc_error)?)
        .map_err(|error| ("serialization_error", format!("Réponse analytique illisible : {error}")))
}

fn rpc_error(error: AnalyticsError) -> RpcError {
    (error.code, error.message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_expired_older_request_never_hides_the_one_in_progress() {
        let pending = json!({ "status": "pending", "attemptId": "second", "channelId": "ch_1" });
        *current_attempt() = Some(pending.clone());
        let expired = Err(AnalyticsError::new("oauth_error", "délai dépassé"));
        assert_eq!(settle_attempt("first", "ch_1", &expired), None);
        assert_eq!(current_attempt().clone(), Some(pending));

        let failed = settle_attempt("second", "ch_1", &expired).expect("the followed request");
        assert_eq!((failed["status"].as_str(), failed["error"].as_str()), (Some("error"), Some("délai dépassé")));

        // L’accord donné avec le premier lien relie vraiment la chaîne : il faut le dire.
        let agreed = Ok(VerifiedYouTubeChannelIdentity {
            external_channel_id: "UC123".into(),
            external_handle: Some("@labo".into()),
            title: "Labo".into(),
        });
        let connected = settle_attempt("first", "ch_1", &agreed).expect("a real connection");
        assert_eq!(connected["status"], "connected");
        *current_attempt() = None;
    }

    #[test]
    fn a_browser_never_opened_is_known_to_be_free() {
        let initial = crate::ui_bridge::browser::initial_snapshot();
        assert_eq!(BrowserActivity::from_snapshot(&initial), Ok(BrowserActivity::default()));
    }

    #[test]
    fn a_video_curve_is_never_imported_as_a_channel_export() {
        let curve = json!({ "videoId": "7345678901234567890", "durationSec": 42.5 });
        assert_eq!(video_level(&curve), Ok(Some(("7345678901234567890".to_owned(), 42.5))));
        assert_eq!(video_level(&json!({})), Ok(None));
        assert_eq!(video_level(&json!({ "level": "overview" })), Ok(None));
        for incomplete in [
            json!({ "level": "video" }),
            json!({ "videoId": "7345678901234567890" }),
            json!({ "videoId": "7345678901234567890", "durationSec": 0 }),
            json!({ "level": "overview", "videoId": "1", "durationSec": 3 }),
        ] {
            assert!(video_level(&incomplete).is_err(), "{incomplete}");
        }
    }
}
