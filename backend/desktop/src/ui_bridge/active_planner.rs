use super::handlers::BridgeContext;
use super::protocol::PushEvent;
use crate::active_planner::PlannerError;
use crate::active_planner::store::ActivePlannerStore;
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
    if !method.starts_with("active_planner.") {
        return None;
    }
    let mut store = match ActivePlannerStore::open() {
        Ok(store) => store,
        Err(error) => return Some(Err(rpc_error(error))),
    };
    Some(handle(method, params, &mut store, events))
}

fn handle(
    method: &str,
    params: &Value,
    store: &mut ActivePlannerStore,
    events: &mut Vec<PushEvent>,
) -> RpcResult {
    let payload = request_payload(method, params);
    match method {
        "active_planner.status" => {
            let project = optional_string(params, &["projectId", "project_id"])?;
            to_json(store.status(project.as_deref()).map_err(rpc_error)?)
        }
        "active_planner.list" => {
            let channel = optional_string(params, &["channelId", "channel_id"])?;
            let status = optional_string(params, &["status"])?;
            let plans = store
                .list_plans(channel.as_deref(), status.as_deref())
                .map_err(rpc_error)?;
            Ok(json!({ "plans": plans }))
        }
        "active_planner.init" => {
            let project = required_string(params, &["projectId", "project_id"])?;
            let detail = store
                .init_plan(&project, Some(&payload))
                .map_err(rpc_error)?;
            emit_active_planner(store, events)?;
            emit_autopilot(store, events)?;
            to_json(detail)
        }
        "active_planner.show" => {
            let project = required_string(params, &["projectId", "project_id"])?;
            let (detail, synced) = store.show_plan_with_sync(&project).map_err(rpc_error)?;
            if synced {
                emit_active_planner(store, events)?;
                emit_autopilot(store, events)?;
            }
            to_json(detail)
        }
        "active_planner.next" => {
            let project = optional_string(params, &["projectId", "project_id"])?;
            let (packet, synced) = store
                .next_mission_with_sync(project.as_deref())
                .map_err(rpc_error)?;
            if synced {
                emit_active_planner(store, events)?;
                emit_autopilot(store, events)?;
            }
            to_json(packet)
        }
        "active_planner.complete" => {
            let project = required_string(params, &["projectId", "project_id"])?;
            let step = required_string(params, &["stepId", "step_id", "stepKey", "step_key"])?;
            let report = store
                .complete_step(&project, &step, Some(&payload))
                .map_err(rpc_error)?;
            emit_active_planner(store, events)?;
            if report.escalated {
                emit_autopilot(store, events)?;
            }
            if report.plan.status == "completed" {
                emit_channel_plan(events);
            }
            to_json(report)
        }
        "active_planner.block" => {
            let project = required_string(params, &["projectId", "project_id"])?;
            let step = required_string(params, &["stepId", "step_id", "stepKey", "step_key"])?;
            let report = store
                .block_step(&project, &step, Some(&payload))
                .map_err(rpc_error)?;
            emit_active_planner(store, events)?;
            emit_autopilot(store, events)?;
            to_json(report)
        }
        "active_planner.insert_step" => {
            let project = required_string(params, &["projectId", "project_id"])?;
            let detail = store
                .insert_step(&project, Some(&payload))
                .map_err(rpc_error)?;
            emit_active_planner(store, events)?;
            to_json(detail)
        }
        "active_planner.skip" => {
            let project = required_string(params, &["projectId", "project_id"])?;
            let step = required_string(params, &["stepId", "step_id", "stepKey", "step_key"])?;
            let reason = optional_string(params, &["reason"])?;
            let detail = store
                .skip_step(&project, &step, reason.as_deref())
                .map_err(rpc_error)?;
            emit_active_planner(store, events)?;
            if detail.plan.status == "waiting_human" {
                emit_autopilot(store, events)?;
            }
            if detail.plan.status == "completed" {
                emit_channel_plan(events);
            }
            to_json(detail)
        }
        "active_planner.receipts" => {
            let project = required_string(params, &["projectId", "project_id"])?;
            let step = optional_string(params, &["stepId", "step_id"])?;
            let limit = optional_usize(params, &["limit"])?.unwrap_or(20);
            let receipts = store
                .list_receipts(&project, step.as_deref(), limit)
                .map_err(rpc_error)?;
            Ok(json!({ "receipts": receipts }))
        }
        "active_planner.project_skills.list" => {
            let project = required_string(params, &["projectId", "project_id"])?;
            let phase = optional_string(params, &["phase"])?;
            let enabled_only = params
                .get("enabledOnly")
                .or_else(|| params.get("enabled_only"))
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let skills = store
                .list_project_skills(&project, phase.as_deref(), enabled_only)
                .map_err(rpc_error)?;
            Ok(json!({ "projectSkills": skills }))
        }
        "active_planner.project_skills.upsert" => {
            let project = required_string(params, &["projectId", "project_id"])?;
            let skill = store
                .upsert_project_skill(&project, &payload)
                .map_err(rpc_error)?;
            emit_active_planner(store, events)?;
            to_json(skill)
        }
        "active_planner.project_skills.delete" => {
            let project = required_string(params, &["projectId", "project_id"])?;
            let skill_ref = required_string(
                params,
                &["projectSkillId", "project_skill_id", "skillId", "skill_id", "slug"],
            )?;
            let deleted = store
                .delete_project_skill(&project, &skill_ref)
                .map_err(rpc_error)?;
            emit_active_planner(store, events)?;
            Ok(deleted)
        }
        "active_planner.project_skills.promote" => {
            let project = required_string(params, &["projectId", "project_id"])?;
            let skill_ref = required_string(
                params,
                &["projectSkillId", "project_skill_id", "skillId", "skill_id", "slug"],
            )?;
            let report = store
                .promote_project_skill_to_niche(&project, &skill_ref, Some(&payload))
                .map_err(rpc_error)?;
            emit_active_planner(store, events)?;
            if let Ok(summary) = store.forge_store().summary_json(None) {
                events.push(PushEvent::new("niche_forge.updated", summary));
            }
            if let Ok(workspace) = crate::workspace_hub::bootstrap_summary_json() {
                events.push(PushEvent::new("workspace.changed", workspace));
            }
            to_json(report)
        }
        "active_planner.effective_skill" => {
            let project = required_string(params, &["projectId", "project_id"])?;
            let step = required_string(params, &["stepId", "step_id", "stepKey", "step_key"])?;
            let effective = store
                .resolve_effective_skill(&project, &step)
                .map_err(rpc_error)?;
            to_json(effective)
        }
        "active_planner.update_step" => {
            let project = required_string(params, &["projectId", "project_id"])?;
            let step = required_string(params, &["stepId", "step_id", "stepKey", "step_key"])?;
            let detail = store
                .update_step(&project, &step, &payload)
                .map_err(rpc_error)?;
            emit_active_planner(store, events)?;
            to_json(detail)
        }
        "active_planner.reopen_step" => {
            let project = required_string(params, &["projectId", "project_id"])?;
            let step = required_string(params, &["stepId", "step_id", "stepKey", "step_key"])?;
            let detail = store
                .reopen_step(&project, &step, &payload)
                .map_err(rpc_error)?;
            emit_active_planner(store, events)?;
            if detail.plan.status == "waiting_human" {
                emit_autopilot(store, events)?;
            }
            emit_channel_plan(events);
            to_json(detail)
        }
        "active_planner.promote_step" => {
            let project = required_string(params, &["projectId", "project_id"])?;
            let step = required_string(params, &["stepId", "step_id", "stepKey", "step_key"])?;
            let report = store
                .promote_step_to_template(&project, &step, Some(&payload))
                .map_err(rpc_error)?;
            emit_active_planner(store, events)?;
            if let Ok(summary) = store.forge_store().summary_json(None) {
                events.push(PushEvent::new("niche_forge.updated", summary));
            }
            to_json(report)
        }
        "active_planner.review_policy.get" => {
            let scope = optional_string(params, &["scope"])?.unwrap_or_else(|| "global".to_owned());
            let pid = optional_string(params, &["projectId", "project_id"])?;
            let cid = optional_string(params, &["channelId", "channel_id"])?;
            let res = store
                .get_review_policy(&scope, pid.as_deref(), cid.as_deref())
                .map_err(rpc_error)?;
            Ok(res)
        }
        "active_planner.review_policy.set" => {
            let scope = optional_string(params, &["scope"])?.unwrap_or_else(|| "global".to_owned());
            let pid = optional_string(params, &["projectId", "project_id"])?;
            let cid = optional_string(params, &["channelId", "channel_id"])?;
            let res = store
                .set_review_policy(&scope, pid.as_deref(), cid.as_deref(), &payload)
                .map_err(rpc_error)?;
            if scope != "global" {
                emit_active_planner(store, events)?;
            }
            Ok(res)
        }
        "active_planner.apply_review_batch" => {
            let project = required_string(params, &["projectId", "project_id"])?;
            let report = store
                .apply_review_batch(&project, &payload)
                .map_err(rpc_error)?;
            let gaps = report.logged_software_gaps;
            emit_active_planner(store, events)?;
            if gaps > 0 {
                events.push(PushEvent::new("capability_lab.updated", serde_json::json!({ "projectId": project })));
            }
            to_json(report)
        }
        _ => Err((
            "unknown_method",
            format!("Méthode du planificateur actif inconnue : {method}"),
        )),
    }
}

/// Charge utile de requête : `request`/`payload` ou les paramètres nettoyés.
fn request_payload(method: &str, params: &Value) -> Value {
    if let Some(payload) = params.get("request").or_else(|| params.get("payload")) {
        return payload.clone();
    }
    let mut payload = params.clone();
    if let Some(object) = payload.as_object_mut() {
        let envelope: &[&str] = match method {
            "active_planner.init" => &[
                "projectId",
                "project_id",
                "channelId",
                "channel_id",
                "accountId",
                "account_id",
                "limit",
                "status",
            ],
            "active_planner.complete" => &[
                "projectId",
                "project_id",
                "stepId",
                "step_id",
                "stepKey",
                "step_key",
                "channelId",
                "channel_id",
                "accountId",
                "account_id",
                "limit",
                "status",
            ],
            "active_planner.block"
            | "active_planner.update_step"
            | "active_planner.reopen_step"
            | "active_planner.promote_step" => &[
                "projectId",
                "project_id",
                "stepId",
                "step_id",
                "stepKey",
                "step_key",
                "channelId",
                "channel_id",
                "accountId",
                "account_id",
                "limit",
                "status",
            ],
            "active_planner.project_skills.promote" => &[
                "projectId",
                "project_id",
                "projectSkillId",
                "project_skill_id",
                "skillId",
                "skill_id",
                "slug",
                "channelId",
                "channel_id",
                "accountId",
                "account_id",
                "limit",
                "status",
            ],
            "active_planner.insert_step" => &[
                "projectId",
                "project_id",
                "channelId",
                "channel_id",
                "accountId",
                "account_id",
                "limit",
                "status",
            ],
            _ => &[
                "projectId",
                "project_id",
                "channelId",
                "channel_id",
                "accountId",
                "account_id",
                "limit",
                "status",
            ],
        };
        for key in envelope {
            object.remove(*key);
        }
    }
    payload
}

fn required_string(params: &Value, names: &[&str]) -> Result<String, RpcError> {
    optional_string(params, names)?
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| {
            (
                "invalid_params",
                format!("Paramètre requis : {}.", names[0]),
            )
        })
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

fn to_json<T: Serialize>(value: T) -> RpcResult {
    serde_json::to_value(value).map_err(|error| {
        (
            "serialization_error",
            format!("Réponse du planificateur actif invalide : {error}"),
        )
    })
}

fn emit_active_planner(
    store: &ActivePlannerStore,
    events: &mut Vec<PushEvent>,
) -> Result<(), RpcError> {
    let summary = store.status(None).map_err(rpc_error)?;
    events.push(PushEvent::new(
        "active_planner.updated",
        serde_json::to_value(summary).map_err(|error| {
            (
                "serialization_error",
                format!("Résumé du planificateur invalide : {error}"),
            )
        })?,
    ));
    Ok(())
}

fn emit_channel_plan(events: &mut Vec<PushEvent>) {
    if let Ok(store) = crate::channel_plan::store::ChannelPlanStore::open()
        && let Ok(summary) = store.summary_json(None)
    {
        events.push(PushEvent::new("channel_plan.updated", summary));
    }
}

fn emit_autopilot(store: &ActivePlannerStore, events: &mut Vec<PushEvent>) -> Result<(), RpcError> {
    let summary = store
        .autopilot_store()
        .status(None)
        .map_err(|error| (error.code, error.message))?;
    events.push(PushEvent::new(
        "autopilot.updated",
        serde_json::to_value(summary).map_err(|error| {
            (
                "serialization_error",
                format!("Résumé autopilote invalide : {error}"),
            )
        })?,
    ));
    Ok(())
}

fn rpc_error(error: PlannerError) -> RpcError {
    (error.code, error.message)
}

#[cfg(test)]
mod tests {
    use super::request_payload;
    use serde_json::json;

    #[test]
    fn flat_rpc_payload_preserves_reason_for_block_and_step_key_for_insert_step() {
        let blocked = request_payload(
            "active_planner.block",
            &json!({ "projectId": "p1", "stepKey": "s1", "reason": "Bloqué" }),
        );
        assert_eq!(blocked.get("reason"), Some(&json!("Bloqué")));
        assert!(blocked.get("projectId").is_none());

        let inserted = request_payload(
            "active_planner.insert_step",
            &json!({
                "projectId": "p1",
                "stepKey": "fix_1",
                "phase": "script",
                "title": "Fix"
            }),
        );
        assert_eq!(inserted.get("stepKey"), Some(&json!("fix_1")));
        assert!(inserted.get("projectId").is_none());

        let completed = request_payload(
            "active_planner.complete",
            &json!({ "projectId": "p1", "stepKey": "s1", "summary": "Fait" }),
        );
        assert!(completed.get("stepKey").is_none());
        assert_eq!(completed.get("summary"), Some(&json!("Fait")));
    }

    #[test]
    fn flat_rpc_payload_strips_envelopes_for_r1_routes_and_preserves_upsert_slug() {
        for method in [
            "active_planner.update_step",
            "active_planner.reopen_step",
            "active_planner.promote_step",
        ] {
            let out = request_payload(
                method,
                &json!({ "projectId": "p1", "stepKey": "s1", "title": "T" }),
            );
            assert!(out.get("projectId").is_none());
            assert!(out.get("stepKey").is_none());
            assert_eq!(out.get("title"), Some(&json!("T")));
        }

        let promoted = request_payload(
            "active_planner.project_skills.promote",
            &json!({ "projectId": "p1", "slug": "sk1", "phase": "script" }),
        );
        assert!(promoted.get("projectId").is_none());
        assert!(promoted.get("slug").is_none());
        assert_eq!(promoted.get("phase"), Some(&json!("script")));

        let upserted = request_payload(
            "active_planner.project_skills.upsert",
            &json!({ "projectId": "p1", "slug": "sk1", "title": "Sk1" }),
        );
        assert!(upserted.get("projectId").is_none());
        assert_eq!(upserted.get("slug"), Some(&json!("sk1")));
    }
}
