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
        "creators.references.top3" => optional_string(params, &["channelId", "channel_id"])
            .and_then(|channel_id| {
                let count = params
                    .get("count")
                    .and_then(Value::as_u64)
                    .map(|v| v as usize)
                    .unwrap_or(3);
                let window_days = params
                    .get("windowDays")
                    .or_else(|| params.get("window_days"))
                    .and_then(Value::as_u64)
                    .map(|v| v as u32)
                    .unwrap_or(90);
                let explicit_faceless =
                    optional_bool(params, &["preferFaceless", "prefer_faceless"])?;
                let prefer_faceless = explicit_faceless.unwrap_or_else(|| {
                    crate::niche_forge::store::NicheForgeStore::open()
                        .ok()
                        .and_then(|nf| nf.style_get(channel_id.as_deref()).ok().flatten())
                        .map(|style| style.visual_grammar.design_tokens.prefer_faceless_references)
                        .unwrap_or(false)
                });
                crate::creators_radar::select_niche_reference_pack_with_options(
                    &store,
                    channel_id.as_deref().unwrap_or(""),
                    count,
                    window_days,
                    240,
                    prefer_faceless,
                )
                .map_err(rpc_error)
                .and_then(to_json)
            }),
        "creators.set_faceless" => optional_string(params, &["channelId", "channel_id"]).and_then(
            |channel_id| {
                required_string(params, &["creatorId", "creator_id"]).and_then(|creator_id| {
                    optional_bool(params, &["isFaceless", "is_faceless", "faceless"]).and_then(
                        |flag| {
                            store
                                .set_creator_faceless(
                                    channel_id.as_deref(),
                                    &creator_id,
                                    flag.unwrap_or(true),
                                )
                                .map_err(rpc_error)
                                .and_then(to_json)
                                .and_then(|creator| {
                                    emit_updated(&store, events)?;
                                    Ok(creator)
                                })
                        },
                    )
                })
            },
        ),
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
        "creators.update" => optional_string(params, &["channelId", "channel_id"]).and_then(
            |channel_id| {
                required_string(params, &["creatorId", "creator_id"]).and_then(|creator_id| {
                    store
                        .update_creator(
                            channel_id.as_deref(),
                            &creator_id,
                            &request_payload(method, params),
                        )
                        .map_err(rpc_error)
                        .and_then(to_json)
                        .and_then(|creator| {
                            emit_updated(&store, events)?;
                            Ok(creator)
                        })
                })
            },
        ),
        "creators.health" => optional_string(params, &["channelId", "channel_id"])
            .and_then(|channel_id| store.health_report_json(channel_id.as_deref()).map_err(rpc_error)),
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
                                        let reference_tier = optional_string(
                                            params,
                                            &["referenceTier", "reference_tier", "tier"],
                                        )?;
                                        let published_within_days = optional_usize(
                                            params,
                                            &["publishedWithinDays", "published_within_days"],
                                        )?
                                        .map(|v| u32::try_from(v).unwrap_or(u32::MAX));
                                        store
                                            .list_videos(
                                                channel_id.as_deref(),
                                                tab.as_deref().unwrap_or("followed"),
                                                creator_id.as_deref(),
                                                include_shorts.unwrap_or(false),
                                                limit.unwrap_or(50),
                                                reference_tier.as_deref(),
                                                published_within_days,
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
        "creators.pin_tiktok_url" => pin_tiktok_url(&store, params, events),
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
                        let tier = optional_string(params, &["tier", "referenceTier", "reference_tier"])?;
                        let lang = optional_string(params, &["lang", "marketLang", "market_lang"])?;
                        let max_subs = optional_usize(params, &["maxSubs", "max_subs"])?
                            .map(|v| i64::try_from(v).unwrap_or(i64::MAX));
                        let published_within_days = optional_usize(
                            params,
                            &["publishedWithinDays", "published_within_days"],
                        )?
                        .map(|v| u32::try_from(v).unwrap_or(u32::MAX));
                        store
                            .discover_with_options(
                                channel_id.as_deref(),
                                &query,
                                crate::creators_radar::store::store_discovery::DiscoverOptions {
                                    max_results: max_results.unwrap_or(20),
                                    tier,
                                    lang,
                                    max_subs,
                                    published_within_days,
                                },
                            )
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
        "creators.sponsors.summary" => optional_string(params, &["channelId", "channel_id"])
            .and_then(|channel_id| {
                let limit = params
                    .get("limit")
                    .and_then(Value::as_u64)
                    .and_then(|v| usize::try_from(v).ok())
                    .unwrap_or(20);
                store
                    .sponsors_summary(channel_id.as_deref(), limit)
                    .map_err(rpc_error)
                    .and_then(to_json)
            }),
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
            "creators.update" => &[
                "channelId",
                "channel_id",
                "accountId",
                "account_id",
                "creatorId",
                "creator_id",
            ][..],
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

fn pin_tiktok_url(
    store: &CreatorsRadarStore,
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> RpcResult {
    let channel_id = optional_string(params, &["channelId", "channel_id"])?;
    let url = required_string(params, &["url"])?;
    let status = optional_string(params, &["status"])?;
    let title = optional_string(params, &["title"])?;
    let video = store
        .pin_tiktok_url(
            channel_id.as_deref(),
            &url,
            status.as_deref().unwrap_or("to_study"),
            title.as_deref(),
        )
        .map_err(rpc_error)?;
    emit_updated(store, events)?;
    to_json(video)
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
