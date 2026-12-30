use super::handlers::BridgeContext;
use super::protocol::PushEvent;
use crate::niche_forge::{ForgeError, split_channel_id, store::NicheForgeStore};
use serde::Serialize;
use serde_json::{Value, json};

type RpcError = (&'static str, String);
type RpcResult = Result<Value, RpcError>;

pub fn dispatch(
    method: &str,
    params: &Value,
    _context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> Option<RpcResult> {
    if !method.starts_with("niche_forge.") {
        return None;
    }
    let result = NicheForgeStore::open()
        .map_err(rpc_error)
        .and_then(|mut store| handle(method, params, &mut store, events));
    Some(result)
}

fn handle(
    method: &str,
    params: &Value,
    store: &mut NicheForgeStore,
    events: &mut Vec<PushEvent>,
) -> RpcResult {
    let channel = optional_string(params, &["channelId", "channel_id"])?;
    let channel = channel.as_deref();
    match method {
        "niche_forge.summary" => to_json(store.summary(channel).map_err(rpc_error)?),
        "niche_forge.study_pack" => {
            let max = optional_usize(params, &["maxVideosPerCreator", "max_videos_per_creator"])?
                .unwrap_or(8);
            let window_days = optional_usize(params, &["windowDays", "window_days"])?
                .map(|v| u32::try_from(v).unwrap_or(u32::MAX));
            let include_stale = params
                .get("includeStale")
                .or_else(|| params.get("include_stale"))
                .and_then(Value::as_bool)
                .unwrap_or(false);
            to_json(
                store
                    .study_pack(channel, max, window_days, include_stale)
                    .map_err(rpc_error)?,
            )
        }
        "niche_forge.channels.import_batch" => {
            let (scope, body) = request_body(params)?;
            let report = store
                .import_channels_batch(scope.as_deref().or(channel), &body)
                .map_err(rpc_error)?;
            emit_updated(store, events)?;
            let creators = crate::creators_radar::store::CreatorsRadarStore::open()
                .and_then(|radar| radar.summary_json(None))
                .map_err(|error| (error.code, error.message))?;
            events.push(PushEvent::new("creators.updated", creators));
            to_json(report)
        }
        "niche_forge.style.get" => {
            Ok(json!({ "style": store.style_get(channel).map_err(rpc_error)? }))
        }
        "niche_forge.style.save" => {
            let (scope, body) = request_body(params)?;
            let style = store
                .save_style(scope.as_deref().or(channel), &body)
                .map_err(rpc_error)?;
            emit_updated(store, events)?;
            emit_workspace_changed(events)?;
            to_json(style)
        }
        "niche_forge.style.golden_list" => {
            let examples = store.golden_examples_list(channel).map_err(rpc_error)?;
            Ok(json!({ "examples": examples }))
        }
        "niche_forge.style.golden_show" => {
            let example_id = optional_string(params, &["exampleId", "example_id"])?
                .filter(|value| !value.trim().is_empty())
                .ok_or(("invalid_params", "Paramètre requis : exampleId.".to_owned()))?;
            let detail = store
                .golden_example_show(channel, &example_id)
                .map_err(rpc_error)?;
            to_json(detail)
        }
        "niche_forge.style.golden_save" => {
            let (scope, body) = request_body(params)?;
            let saved = store
                .golden_example_upsert(scope.as_deref().or(channel), &body)
                .map_err(rpc_error)?;
            emit_updated(store, events)?;
            to_json(saved)
        }
        "niche_forge.style.golden_delete" => {
            let example_id = optional_string(params, &["exampleId", "example_id"])?
                .filter(|value| !value.trim().is_empty())
                .ok_or(("invalid_params", "Paramètre requis : exampleId.".to_owned()))?;
            let deleted = store
                .golden_example_delete(channel, &example_id)
                .map_err(rpc_error)?;
            emit_updated(store, events)?;
            Ok(deleted)
        }
        "niche_forge.skills.list" => {
            let phase = optional_string(params, &["phase"])?;
            let enabled_only = optional_bool(params, &["enabledOnly", "enabled_only"])?;
            let skills = store
                .skills_list(channel, phase.as_deref(), enabled_only)
                .map_err(rpc_error)?;
            Ok(json!({ "skills": skills }))
        }
        "niche_forge.skills.upsert" => {
            let (scope, body) = request_body(params)?;
            let skill = store
                .upsert_skill(scope.as_deref().or(channel), &body)
                .map_err(rpc_error)?;
            emit_updated(store, events)?;
            emit_workspace_changed(events)?;
            to_json(skill)
        }
        "niche_forge.skills.delete" => {
            let skill_id = optional_string(params, &["skillId", "skill_id"])?
                .filter(|value| !value.trim().is_empty())
                .ok_or(("invalid_params", "Paramètre requis : skillId.".to_owned()))?;
            let deleted = store.delete_skill(&skill_id).map_err(rpc_error)?;
            emit_updated(store, events)?;
            emit_workspace_changed(events)?;
            Ok(deleted)
        }
        "niche_forge.template.get" => {
            Ok(json!({ "template": store.template_get(channel).map_err(rpc_error)? }))
        }
        "niche_forge.template.compile" => {
            let (scope, body) = compile_request_body(params)?;
            let template = store
                .compile_template(scope.as_deref().or(channel), body.as_ref())
                .map_err(rpc_error)?;
            emit_updated(store, events)?;
            to_json(template)
        }
        "niche_forge.bootstrap" => {
            let outer_scope = optional_string(params, &["channelId", "channel_id"])?;
            let (scope, body) = request_body(params)?;
            if outer_scope.is_some() || scope.is_some() {
                return Err((
                    "invalid_params",
                    "niche_forge.bootstrap cible la chaîne déclarée dans `channel`.".to_owned(),
                ));
            }
            let report = store.bootstrap_niche(&body).map_err(rpc_error)?;
            let summary = store
                .summary_json(Some(&report.channel_id))
                .map_err(rpc_error)?;
            events.push(PushEvent::new("niche_forge.updated", summary));
            emit_workspace_changed(events)?;
            let creators = crate::creators_radar::store::CreatorsRadarStore::open()
                .and_then(|radar| radar.summary_json(Some(&report.channel_id)))
                .map_err(|error| (error.code, error.message))?;
            events.push(PushEvent::new("creators.updated", creators));
            to_json(report)
        }
        "niche_forge.pack.export" => to_json(store.pack_export(channel).map_err(rpc_error)?),
        "niche_forge.sync_dna" => {
            let report = store.sync_dna(channel).map_err(rpc_error)?;
            emit_updated(store, events)?;
            let workspace = crate::workspace_hub::bootstrap_summary_json()
                .map_err(|error| ("workspace_error", error))?;
            events.push(PushEvent::new("workspace.changed", workspace));
            to_json(report)
        }
        _ => Err((
            "unknown_method",
            format!("Méthode Forge de niche inconnue : {method}"),
        )),
    }
}

/// Tolère `params = null` et `request = null` sur une compilation de gabarit.
fn compile_request_body(params: &Value) -> Result<(Option<String>, Option<Value>), RpcError> {
    if params.is_null() {
        return Ok((None, None));
    }
    if params
        .get("request")
        .or_else(|| params.get("payload"))
        .is_some_and(Value::is_null)
    {
        let scope = optional_string(params, &["channelId", "channel_id"])?;
        return Ok((scope, None));
    }
    let (scope, body) = request_body(params)?;
    Ok((scope, Some(body)))
}

/// Extrait la requête (`request`, `payload` ou les paramètres eux-mêmes) et son `channelId`.
fn request_body(params: &Value) -> Result<(Option<String>, Value), RpcError> {
    let source = params
        .get("request")
        .or_else(|| params.get("payload"))
        .unwrap_or(params);
    split_channel_id(source).map_err(rpc_error)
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

fn optional_usize(params: &Value, names: &[&str]) -> Result<Option<usize>, RpcError> {
    for name in names {
        if let Some(value) = params.get(*name) {
            return value
                .as_u64()
                .map(|value| Some(value as usize))
                .ok_or_else(|| {
                    (
                        "invalid_params",
                        format!("Le paramètre {name} doit être un entier positif."),
                    )
                });
        }
    }
    Ok(None)
}

fn optional_bool(params: &Value, names: &[&str]) -> Result<bool, RpcError> {
    for name in names {
        if let Some(value) = params.get(*name) {
            return value.as_bool().ok_or_else(|| {
                (
                    "invalid_params",
                    format!("Le paramètre {name} doit être un booléen."),
                )
            });
        }
    }
    Ok(false)
}

fn to_json<T: Serialize>(value: T) -> RpcResult {
    serde_json::to_value(value).map_err(|error| {
        (
            "serialization_error",
            format!("Réponse de la Forge de niche invalide : {error}"),
        )
    })
}

fn emit_updated(store: &NicheForgeStore, events: &mut Vec<PushEvent>) -> Result<(), RpcError> {
    let summary = store.summary_json(None).map_err(rpc_error)?;
    events.push(PushEvent::new("niche_forge.updated", summary));
    Ok(())
}

fn emit_workspace_changed(events: &mut Vec<PushEvent>) -> Result<(), RpcError> {
    let workspace = crate::workspace_hub::bootstrap_summary_json()
        .map_err(|error| ("workspace_error", error))?;
    events.push(PushEvent::new("workspace.changed", workspace));
    Ok(())
}

fn rpc_error(error: ForgeError) -> RpcError {
    (error.code, error.message)
}
