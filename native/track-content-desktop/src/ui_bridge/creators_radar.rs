use super::handlers::BridgeContext;
use super::protocol::PushEvent;
use crate::creators_radar::{RadarError, store::CreatorsRadarStore};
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
    if !method.starts_with("creators.") {
        return None;
    }
    let store = match CreatorsRadarStore::open() {
        Ok(store) => store,
        Err(error) => return Some(Err(rpc_error(error))),
    };
    let result = match method {
        "creators.summary" => optional_string(params, &["channelId", "channel_id"])
            .and_then(|channel_id| {
                store
                    .summary_json(channel_id.as_deref())
                    .map_err(rpc_error)
            }),
        "creators.list" => optional_string(params, &["channelId", "channel_id"]).and_then(
            |channel_id| {
                store
                    .list_creators(channel_id.as_deref())
                    .map_err(rpc_error)
                    .and_then(to_json)
                    .map(|creators| json!({ "creators": creators }))
            },
        ),
        "creators.add" => optional_string(params, &["channelId", "channel_id"]).and_then(
            |channel_id| {
                store
                    .add_creator(channel_id.as_deref(), &request_payload(method, params))
                    .map_err(rpc_error)
                    .and_then(to_json)
                    .and_then(|creator| {
                        emit_updated(&store, events)?;
                        Ok(creator)
                    })
            },
        ),
        "creators.remove" => optional_string(params, &["channelId", "channel_id"]).and_then(
            |channel_id| {
                required_string(params, &["creatorId", "creator_id"]).and_then(|creator_id| {
                    store
                        .remove_creator(channel_id.as_deref(), &creator_id)
                        .map_err(rpc_error)
                        .and_then(|()| emit_updated(&store, events).map(|()| json!({
                            "removed": true,
                            "creatorId": creator_id,
                        })))
                })
            },
        ),
        "creators.sync" => optional_string(params, &["channelId", "channel_id"]).and_then(
            |channel_id| {
                optional_string(params, &["creatorId", "creator_id"]).and_then(|creator_id| {
                    optional_bool(params, &["includeShorts", "include_shorts"]).and_then(
                        |include_shorts| {
                            store
                                .sync(
                                    channel_id.as_deref(),
                                    creator_id.as_deref(),
                                    include_shorts.unwrap_or(false),
                                )
                                .map_err(rpc_error)
                                .and_then(to_json)
                                .and_then(|report| {
                                    emit_updated(&store, events)?;
                                    Ok(report)
                                })
                        },
                    )
                })
            },
        ),
        "creators.videos.list" => optional_string(params, &["channelId", "channel_id"]).and_then(
            |channel_id| {
                optional_string(params, &["tab"]).and_then(|tab| {
                    optional_string(params, &["creatorId", "creator_id"]).and_then(
                        |creator_id| {
                            optional_bool(params, &["includeShorts", "include_shorts"]).and_then(
                                |include_shorts| {
                                    optional_usize(params, &["limit"]).and_then(|limit| {
                                        store
                                            .list_videos(
                                                channel_id.as_deref(),
                                                tab.as_deref().unwrap_or("followed"),
                                                creator_id.as_deref(),
                                                include_shorts.unwrap_or(false),
                                                limit.unwrap_or(50),
                                            )
                                            .map_err(rpc_error)
                                            .and_then(to_json)
                                            .map(|videos| json!({ "videos": videos }))
                                    })
                                },
                            )
                        },
                    )
                })
            },
        ),
        "creators.videos.add_url" => optional_string(params, &["channelId", "channel_id"])
            .and_then(|channel_id| {
                required_string(params, &["url"]).and_then(|url| {
                    optional_string(params, &["status"]).and_then(|status| {
                        optional_string(params, &["title"]).and_then(|title| {
                            optional_string(params, &["creatorTitle", "creator_title"]).and_then(
                                |creator_title| {
                                    store
                                        .add_video_by_url(
                                            channel_id.as_deref(),
                                            &url,
                                            status.as_deref().unwrap_or("to_study"),
                                            title.as_deref(),
                                            creator_title.as_deref(),
                                        )
                                        .map_err(rpc_error)
                                        .and_then(to_json)
                                        .and_then(|video| {
                                            emit_updated(&store, events)?;
                                            Ok(video)
                                        })
                                },
                            )
                        })
                    })
                })
            }),
        "creators.videos.update" => optional_string(params, &["channelId", "channel_id"])
            .and_then(|channel_id| {
                required_string(params, &["videoId", "video_id"]).and_then(|video_id| {
                    optional_string(params, &["status"]).and_then(|status| {
                        optional_bool(params, &["watched"]).and_then(|watched| {
                            optional_string(params, &["notes", "userNotes", "user_notes"]).and_then(
                                |notes| {
                                    store
                                        .update_video(
                                            channel_id.as_deref(),
                                            &video_id,
                                            status.as_deref(),
                                            watched,
                                            notes.as_deref(),
                                        )
                                        .map_err(rpc_error)
                                        .and_then(to_json)
                                        .and_then(|video| {
                                            emit_updated(&store, events)?;
                                            Ok(video)
                                        })
                                },
                            )
                        })
                    })
                })
            }),
        "creators.discover" => optional_string(params, &["channelId", "channel_id"]).and_then(
            |channel_id| {
                required_string(params, &["query"]).and_then(|query| {
                    optional_usize(params, &["maxResults", "max_results"]).and_then(|max_results| {
                        store
                            .discover(channel_id.as_deref(), &query, max_results.unwrap_or(20))
                            .map_err(rpc_error)
                            .and_then(to_json)
                            .and_then(|videos| {
                                emit_updated(&store, events)?;
                                Ok(json!({ "videos": videos }))
                            })
                    })
                })
            },
        ),
        "creators.patterns.list" => optional_string(params, &["channelId", "channel_id"])
            .and_then(|channel_id| {
                required_string(params, &["videoId", "video_id"]).and_then(|video_id| {
                    store
                        .list_patterns(channel_id.as_deref(), &video_id)
                        .map_err(rpc_error)
                        .and_then(to_json)
                        .map(|patterns| json!({ "patterns": patterns }))
                })
            }),
        "creators.patterns.add" => optional_string(params, &["channelId", "channel_id"])
            .and_then(|channel_id| {
                required_string(params, &["videoId", "video_id"]).and_then(|video_id| {
                    store
                        .add_pattern(
                            channel_id.as_deref(),
                            &video_id,
                            &request_payload(method, params),
                        )
                        .map_err(rpc_error)
                        .and_then(to_json)
                        .and_then(|pattern| {
                            emit_updated(&store, events)?;
                            Ok(pattern)
                        })
                })
            }),
        "creators.patterns.delete" => optional_string(params, &["channelId", "channel_id"])
            .and_then(|channel_id| {
                required_string(params, &["patternId", "pattern_id"]).and_then(|pattern_id| {
                    store
                        .delete_pattern(channel_id.as_deref(), &pattern_id)
                        .map_err(rpc_error)
                        .and_then(|()| emit_updated(&store, events).map(|()| json!({
                            "deleted": true,
                            "patternId": pattern_id,
                        })))
                })
            }),
        "creators.api_key.status" => store.api_key_status().map_err(rpc_error),
        "creators.api_key.save" => required_string(params, &["apiKey", "api_key", "key"])
            .and_then(|key| {
                store
                    .save_api_key(&key)
                    .map_err(rpc_error)
                    .and_then(|status| emit_updated(&store, events).map(|()| status))
            }),
        "creators.api_key.delete" => store
            .delete_api_key()
            .map_err(rpc_error)
            .and_then(|status| emit_updated(&store, events).map(|()| status)),
        _ => Err((
            "unknown_method",
            format!("Méthode creators inconnue : {method}"),
        )),
    };
    Some(result)
}

fn request_payload(method: &str, params: &Value) -> Value {
    if let Some(payload) = params.get("request").or_else(|| params.get("payload")) {
        return payload.clone();
    }
    let mut payload = params.clone();
    if let Some(object) = payload.as_object_mut() {
        let fields = match method {
            "creators.add" => &["channelId", "channel_id", "accountId", "account_id"][..],
            "creators.patterns.add" => &["channelId", "channel_id", "videoId", "video_id"][..],
            _ => &[][..],
        };
        for field in fields {
            object.remove(*field);
        }
    }
    payload
}

fn required_string(params: &Value, names: &[&str]) -> Result<String, RpcError> {
    optional_string(params, names)?.filter(|value| !value.trim().is_empty()).ok_or_else(|| {
        ("invalid_params", format!("Paramètre requis : {}.", names[0]))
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

fn optional_bool(params: &Value, names: &[&str]) -> Result<Option<bool>, RpcError> {
    for name in names {
        if let Some(value) = params.get(*name) {
            return value.as_bool().map(Some).ok_or_else(|| {
                (
                    "invalid_params",
                    format!("Le paramètre {name} doit être booléen."),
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

fn to_json<T: Serialize>(value: T) -> Result<Value, RpcError> {
    serde_json::to_value(value).map_err(|error| {
        (
            "serialization_error",
            format!("Réponse du hub créateurs invalide : {error}"),
        )
    })
}

fn emit_updated(
    store: &CreatorsRadarStore,
    events: &mut Vec<PushEvent>,
) -> Result<(), RpcError> {
    let summary = store.summary_json(None).map_err(rpc_error)?;
    events.push(PushEvent::new("creators.updated", summary));
    Ok(())
}

fn rpc_error(error: RadarError) -> RpcError {
    (error.code, error.message)
}
