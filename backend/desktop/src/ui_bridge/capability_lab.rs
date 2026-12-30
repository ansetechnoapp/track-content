use super::handlers::BridgeContext;
use super::protocol::PushEvent;
use crate::agent_runtime::store::Store as AgentRuntimeStore;
use crate::capability_lab::{LabError, store::CapabilityLabStore};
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
    if !method.starts_with("capability_lab.") {
        return None;
    }
    let mut store = match CapabilityLabStore::open() {
        Ok(store) => store,
        Err(error) => return Some(Err(rpc_error(error))),
    };
    let result = match method {
        "capability_lab.summary" => optional_string(params, &["channelId", "channel_id"])
            .and_then(|channel| store.summary(channel.as_deref()).map_err(rpc_error))
            .and_then(to_json),
        "capability_lab.blueprint.list" => {
            optional_string(params, &["channelId", "channel_id"]).and_then(|channel| {
                store
                    .list_blueprints(channel.as_deref())
                    .map_err(rpc_error)
                    .and_then(to_json)
                    .map(|blueprints| json!({ "blueprints": blueprints }))
            })
        }
        "capability_lab.blueprint.upsert" => optional_string(params, &["channelId", "channel_id"])
            .and_then(|channel| {
                store
                    .upsert_blueprint(channel.as_deref(), &request_payload(params))
                    .map_err(rpc_error)
                    .and_then(to_json)
                    .and_then(|blueprint| {
                        emit_updated(&store, events)?;
                        Ok(blueprint)
                    })
            }),
        "capability_lab.blueprint.get" => optional_string(params, &["channelId", "channel_id"])
            .and_then(|channel| {
                required_string(params, &["videoId", "video_id"]).and_then(|video_id| {
                    store
                        .get_blueprint(channel.as_deref(), &video_id)
                        .map_err(rpc_error)
                        .and_then(to_json)
                })
            }),
        "capability_lab.benchmark.list" => optional_string(params, &["channelId", "channel_id"])
            .and_then(|channel| {
                optional_string(params, &["verdict"]).and_then(|verdict| {
                    optional_string(params, &["projectId", "project_id"]).and_then(|project| {
                        optional_usize(params, &["limit"]).and_then(|limit| {
                            store
                                .list_benchmarks(
                                    channel.as_deref(),
                                    verdict.as_deref(),
                                    project.as_deref(),
                                    limit.unwrap_or(100),
                                )
                                .map_err(rpc_error)
                                .and_then(to_json)
                                .map(|benchmarks| json!({ "benchmarks": benchmarks }))
                        })
                    })
                })
            }),
        "capability_lab.benchmark.create" => {
            optional_string(params, &["channelId", "channel_id"]).and_then(|channel| {
                store
                    .create_benchmark(channel.as_deref(), &request_payload(params))
                    .map_err(rpc_error)
                    .and_then(to_json)
                    .and_then(|benchmark| {
                        emit_updated(&store, events)?;
                        Ok(benchmark)
                    })
            })
        }
        "capability_lab.benchmark.evaluate" => optional_string(params, &["channelId", "channel_id"])
            .and_then(|channel| {
                required_string(params, &["benchmarkId", "benchmark_id"]).and_then(|id| {
                    store
                        .evaluate_benchmark(channel.as_deref(), &id, &request_payload(params))
                        .map_err(rpc_error)
                        .and_then(to_json)
                        .and_then(|benchmark| {
                            emit_updated(&store, events)?;
                            Ok(benchmark)
                        })
                })
            }),
        "capability_lab.benchmark.delete" => optional_string(params, &["channelId", "channel_id"])
            .and_then(|channel| {
                required_string(params, &["benchmarkId", "benchmark_id"]).and_then(|id| {
                    store
                        .delete_benchmark(channel.as_deref(), &id)
                        .map_err(rpc_error)
                        .and_then(|()| {
                            emit_updated(&store, events)?;
                            Ok(json!({ "deleted": true, "benchmarkId": id }))
                        })
                })
            }),
        "capability_lab.gaps.list" => optional_string(params, &["channelId", "channel_id"])
            .and_then(|channel| {
                optional_string(params, &["status"]).and_then(|status| {
                    optional_string(params, &["layer"]).and_then(|layer| {
                        optional_string(params, &["severity"]).and_then(|severity| {
                            store
                                .list_gaps(
                                    channel.as_deref(),
                                    status.as_deref(),
                                    layer.as_deref(),
                                    severity.as_deref(),
                                )
                                .map_err(rpc_error)
                                .and_then(to_json)
                                .map(|gaps| json!({ "gaps": gaps }))
                        })
                    })
                })
            }),
        "capability_lab.gaps.create" => optional_string(params, &["channelId", "channel_id"])
            .and_then(|channel| {
                store
                    .create_gap(channel.as_deref(), &request_payload(params))
                    .map_err(rpc_error)
                    .and_then(to_json)
                    .and_then(|gap| {
                        emit_updated(&store, events)?;
                        Ok(gap)
                    })
            }),
        "capability_lab.gaps.update" => optional_string(params, &["channelId", "channel_id"])
            .and_then(|channel| {
                required_string(params, &["gapId", "gap_id"]).and_then(|id| {
                    store
                        .update_gap(channel.as_deref(), &id, &request_payload(params))
                        .map_err(rpc_error)
                        .and_then(to_json)
                        .and_then(|gap| {
                            emit_updated(&store, events)?;
                            Ok(gap)
                        })
                })
            }),
        "capability_lab.gaps.export" => optional_string(params, &["channelId", "channel_id"])
            .and_then(|channel| {
                optional_string(params, &["status"]).and_then(|status| {
                    optional_string(params, &["layer"]).and_then(|layer| {
                        optional_string(params, &["severity"]).and_then(|severity| {
                            store
                                .export_gaps_backlog(
                                    channel.as_deref(),
                                    status.as_deref(),
                                    layer.as_deref(),
                                    severity.as_deref(),
                                )
                                .map_err(rpc_error)
                                .and_then(to_json)
                        })
                    })
                })
            }),
        "capability_lab.tech_watch.list" => optional_string(params, &["status"]).and_then(|status| {
            store
                .list_tech_watch(status.as_deref())
                .map_err(rpc_error)
                .and_then(to_json)
                .map(|items| json!({ "items": items }))
        }),
        "capability_lab.tech_watch.check" => optional_string(params, &["repo"]).and_then(|repo| {
            store
                .check_tech_watch(repo.as_deref())
                .map_err(rpc_error)
                .and_then(|report| {
                    if report.new_count > 0 {
                        emit_updated(&store, events)?;
                    }
                    to_json(report)
                })
        }),
        "capability_lab.tech_watch.update_status" => {
            required_string(params, &["watchId", "watch_id"]).and_then(|watch_id| {
                required_string(params, &["status"]).and_then(|status| {
                    store
                        .update_tech_watch_status(&watch_id, &status)
                        .map_err(rpc_error)
                        .and_then(to_json)
                        .and_then(|item| {
                            emit_updated(&store, events)?;
                            Ok(item)
                        })
                })
            })
        }
        "capability_lab.tech_watch.promote" => {
            optional_string(params, &["channelId", "channel_id"]).and_then(|channel| {
                required_string(params, &["watchId", "watch_id"]).and_then(|watch_id| {
                    store
                        .promote_tech_watch_to_gap(channel.as_deref(), &watch_id)
                        .map_err(rpc_error)
                        .and_then(|(item, gap)| {
                            emit_updated(&store, events)?;
                            Ok(json!({
                                "item": to_json(item)?,
                                "gap": to_json(gap)?,
                            }))
                        })
                })
            })
        }
        "capability_lab.skill_proposals.list" => {
            optional_string(params, &["channelId", "channel_id"]).and_then(|channel| {
                optional_string(params, &["status"]).and_then(|status| {
                    store
                        .list_skill_proposals(channel.as_deref(), status.as_deref())
                        .map_err(rpc_error)
                        .and_then(to_json)
                        .map(|proposals| json!({ "proposals": proposals }))
                })
            })
        }
        "capability_lab.skill_proposals.create" => {
            optional_string(params, &["channelId", "channel_id"]).and_then(|channel| {
                store
                    .create_skill_proposal(channel.as_deref(), &request_payload(params))
                    .map_err(rpc_error)
                    .and_then(to_json)
                    .and_then(|proposal| {
                        emit_updated(&store, events)?;
                        Ok(proposal)
                    })
            })
        }
        "capability_lab.skill_proposals.decide" => {
            optional_string(params, &["channelId", "channel_id"]).and_then(|channel| {
                required_string(params, &["proposalId", "proposal_id"]).and_then(|proposal_id| {
                    required_string(params, &["status"]).and_then(|status| {
                        optional_string(params, &["reviewerNote", "reviewer_note"]).and_then(
                            |note| {
                                store
                                    .decide_skill_proposal(
                                        channel.as_deref(),
                                        &proposal_id,
                                        &status,
                                        note.as_deref(),
                                    )
                                    .map_err(rpc_error)
                                    .and_then(to_json)
                                    .and_then(|proposal| {
                                        emit_updated(&store, events)?;
                                        Ok(proposal)
                                    })
                            },
                        )
                    })
                })
            })
        }
        "capability_lab.skill_proposals.apply" => {
            optional_string(params, &["channelId", "channel_id"]).and_then(|channel| {
                required_string(params, &["proposalId", "proposal_id"]).and_then(|proposal_id| {
                    optional_string(params, &["reviewerNote", "reviewer_note"]).and_then(|note| {
                        store
                            .apply_skill_proposal(
                                channel.as_deref(),
                                &proposal_id,
                                note.as_deref(),
                            )
                            .map_err(rpc_error)
                            .and_then(|report| {
                                emit_updated(&store, events)?;
                                if report.proposal.target_level == "niche"
                                    && let Ok(forge) =
                                        crate::niche_forge::store::NicheForgeStore::open()
                                    && let Ok(summary) =
                                        forge.summary_json(Some(&report.proposal.channel_id))
                                {
                                    events.push(PushEvent::new("niche_forge.updated", summary));
                                }
                                to_json(report)
                            })
                    })
                })
            })
        }
        "capability_lab.skill_telemetry" => optional_usize(params, &["limit"]).and_then(|limit| {
            let runtime_store =
                AgentRuntimeStore::open().map_err(|err| ("database_error", err))?;
            runtime_store
                .skill_telemetry_summary(limit.unwrap_or(100))
                .map_err(|err| ("database_error", err))
                .and_then(to_json)
        }),
        _ => Err((
            "unknown_method",
            format!("Méthode Capability Lab inconnue : {method}"),
        )),
    };
    Some(result)
}

fn request_payload(params: &Value) -> Value {
    if let Some(payload) = params.get("request").or_else(|| params.get("payload")) {
        return payload.clone();
    }
    let mut payload = params.clone();
    if let Some(object) = payload.as_object_mut() {
        for key in [
            "channelId",
            "channel_id",
            "accountId",
            "account_id",
            "benchmarkId",
            "benchmark_id",
            "gapId",
            "gap_id",
            "proposalId",
            "proposal_id",
        ] {
            object.remove(key);
        }
    }
    payload
}

fn required_string(params: &Value, names: &[&str]) -> Result<String, RpcError> {
    optional_string(params, names)?
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| ("invalid_params", format!("Paramètre requis : {}.", names[0])))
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
                .and_then(|value| usize::try_from(value).ok())
                .map(Some)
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

fn emit_updated(
    store: &CapabilityLabStore,
    events: &mut Vec<PushEvent>,
) -> Result<(), RpcError> {
    let summary = store.summary(None).map_err(rpc_error)?;
    events.push(PushEvent::new("capability_lab.updated", to_json(summary)?));
    Ok(())
}

fn to_json<T: Serialize>(value: T) -> Result<Value, RpcError> {
    serde_json::to_value(value).map_err(|error| {
        (
            "serialization_error",
            format!("Réponse Capability Lab invalide : {error}"),
        )
    })
}

fn rpc_error(error: LabError) -> RpcError {
    (error.code, error.message)
}

#[cfg(test)]
mod tests {
    use super::request_payload;
    use serde_json::json;

    #[test]
    fn flat_request_payload_removes_benchmark_and_gap_envelope_keys() {
        assert_eq!(
            request_payload(&json!({
                "channelId": "ch_1",
                "account_id": "acc_1",
                "benchmarkId": "bm_1",
                "benchmark_id": "bm_2",
                "gapId": "gap_1",
                "gap_id": "gap_2",
                "proposalId": "sp_1",
                "verdict": "mastered"
            })),
            json!({ "verdict": "mastered" })
        );
    }
}
