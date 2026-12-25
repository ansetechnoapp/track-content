//! Dispatcher JSON-RPC `studio.frame_studio.*` pour UI v2 (`Frame & Design`).

use crate::editing_studio::frame_studio::{
    components, creative_cloud, decompose, ephemeral_media, inspect, materialize, ops, store,
};
use crate::ui_bridge::protocol::PushEvent;
use serde_json::{Value, json};

fn to_rpc_err(msg: String) -> (&'static str, String) {
    if msg.starts_with("BILLING_REQUIRED_BLOCKED") {
        ("billing_required_blocked", msg)
    } else {
        ("frame_studio_error", msg)
    }
}

pub fn dispatch(
    method: &str,
    pid: &str,
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> Option<Result<Value, (&'static str, String)>> {
    let res = match method {
        "studio.frame_studio.probe" => {
            let probe = decompose::probe_frame_studio_runtime();
            Ok(json!({ "ok": true, "probe": probe }))
        }
        "studio.frame_studio.components" => {
            let items = components::editorial_components_catalog();
            Ok(json!({ "ok": true, "count": items.len(), "components": items }))
        }
        "studio.frame_studio.list" => {
            let project = params
                .get("projectId")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .or_else(|| if pid.trim().is_empty() { None } else { Some(pid) });
            store::list_documents(project)
                .map(|documents| json!({ "ok": true, "count": documents.len(), "documents": documents }))
                .map_err(to_rpc_err)
        }
        "studio.frame_studio.get" => {
            let doc_id = params
                .get("docId")
                .or_else(|| params.get("doc_id"))
                .and_then(Value::as_str)
                .unwrap_or_default();
            store::load_document(doc_id)
                .map(|document| json!({ "ok": true, "document": document }))
                .map_err(to_rpc_err)
        }
        "studio.frame_studio.open" => {
            let req = ops::OpenFrameRequest {
                project_id: params
                    .get("projectId")
                    .and_then(Value::as_str)
                    .unwrap_or(pid)
                    .to_owned(),
                composition_id: params
                    .get("compositionId")
                    .and_then(Value::as_str)
                    .unwrap_or("main")
                    .to_owned(),
                timecode_sec: params
                    .get("timecodeSec")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0),
                source_path: params
                    .get("sourcePath")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                title: params
                    .get("title")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
            };
            match ops::open_frame_document_at(&req) {
                Ok(doc) => {
                    events.push(PushEvent::new(
                        "studio.frame_studio.updated",
                        json!({ "projectId": doc.project_id, "docId": doc.doc_id, "document": doc }),
                    ));
                    Ok(json!({ "ok": true, "document": doc }))
                }
                Err(e) => Err(to_rpc_err(e)),
            }
        }
        "studio.frame_studio.decompose" => {
            let req: Result<decompose::DecomposeRequest, _> = serde_json::from_value(params.clone());
            match req {
                Ok(r) => match decompose::decompose_frame_document(&r) {
                    Ok(out) => {
                        events.push(PushEvent::new(
                            "studio.frame_studio.updated",
                            json!({ "projectId": out.document.project_id, "docId": out.document.doc_id, "document": out.document }),
                        ));
                        serde_json::to_value(out).map_err(|e| ("frame_studio_error", e.to_string()))
                    }
                    Err(e) => Err(to_rpc_err(e)),
                },
                Err(e) => Err(("invalid_params", format!("Requête decompose invalide : {e}"))),
            }
        }
        "studio.frame_studio.import_layers" => {
            let req: Result<decompose::ImportLayersRequest, _> = serde_json::from_value(params.clone());
            match req {
                Ok(r) => match decompose::import_layers_into_document(&r) {
                    Ok(doc) => {
                        events.push(PushEvent::new(
                            "studio.frame_studio.updated",
                            json!({ "projectId": doc.project_id, "docId": doc.doc_id, "document": doc }),
                        ));
                        Ok(json!({ "ok": true, "document": doc }))
                    }
                    Err(e) => Err(to_rpc_err(e)),
                },
                Err(e) => Err(("invalid_params", format!("Requête import_layers invalide : {e}"))),
            }
        }
        "studio.frame_studio.patch" => {
            let req: Result<ops::FramePatchRequest, _> = serde_json::from_value(params.clone());
            match req {
                Ok(r) => match ops::apply_frame_patch(&r) {
                    Ok(out) => {
                        if !out.dry_run {
                            events.push(PushEvent::new(
                                "studio.frame_studio.updated",
                                json!({ "projectId": out.document.project_id, "docId": out.document.doc_id, "document": out.document }),
                            ));
                        }
                        serde_json::to_value(out).map_err(|e| ("frame_studio_error", e.to_string()))
                    }
                    Err(e) => Err(to_rpc_err(e)),
                },
                Err(e) => Err(("invalid_params", format!("Requête patch invalide : {e}"))),
            }
        }
        "studio.frame_studio.inspect" => {
            let doc_id = params
                .get("docId")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let grid = params
                .get("parallaxTestGrid")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let out = params.get("outPath").and_then(Value::as_str);
            let width = params
                .get("width")
                .and_then(Value::as_u64)
                .unwrap_or(1280) as u32;
            match inspect::inspect_frame_document(doc_id, grid, out, width) {
                Ok(report) => serde_json::to_value(report).map_err(|e| ("frame_studio_error", e.to_string())),
                Err(e) => Err(to_rpc_err(e)),
            }
        }
        "studio.frame_studio.materialize" => {
            let req: Result<materialize::MaterializeRequest, _> = serde_json::from_value(params.clone());
            match req {
                Ok(r) => match materialize::materialize_frame_document(&r) {
                    Ok(out) => {
                        if !out.dry_run {
                            events.push(PushEvent::new(
                                "studio.composition.updated",
                                json!({ "projectId": out.project_id, "compositionId": out.composition_id, "source": "frame_studio" }),
                            ));
                        }
                        serde_json::to_value(out).map_err(|e| ("frame_studio_error", e.to_string()))
                    }
                    Err(e) => Err(to_rpc_err(e)),
                },
                Err(e) => Err(("invalid_params", format!("Requête materialize invalide : {e}"))),
            }
        }
        "studio.frame_studio.generate_bg" => {
            let req: Result<creative_cloud::GenerateBgRequest, _> = serde_json::from_value(params.clone());
            match req {
                Ok(r) => match creative_cloud::generate_background_with_cf_flux(&r) {
                    Ok(out) => {
                        if let Some(document) = out.get("document") {
                            events.push(PushEvent::new(
                                "studio.frame_studio.updated",
                                json!({ "projectId": document["projectId"], "docId": document["docId"], "document": document }),
                            ));
                        }
                        Ok(out)
                    }
                    Err(e) => Err(to_rpc_err(e)),
                },
                Err(e) => Err(("invalid_params", format!("Requête generate_bg invalide : {e}"))),
            }
        }
        "studio.frame_studio.enhance" => {
            let req: Result<ephemeral_media::EnhanceFrameRequest, _> = serde_json::from_value(params.clone());
            match req {
                Ok(r) => match ephemeral_media::enhance_frame_document(&r) {
                    Ok(out) => {
                        // Absent en simulation.
                        if let Some(document) = out.get("document") {
                            events.push(PushEvent::new(
                                "studio.frame_studio.updated",
                                json!({ "projectId": document["projectId"], "docId": document["docId"], "document": document }),
                            ));
                        }
                        Ok(out)
                    }
                    Err(e) => Err(to_rpc_err(e)),
                },
                Err(e) => Err(("invalid_params", format!("Requête enhance invalide : {e}"))),
            }
        }
        "studio.frame_studio.cloud_config" => {
            // Le message de serde pourrait citer la valeur reçue : il n'est pas renvoyé.
            let req = if params.is_null() {
                Ok(creative_cloud::CreativeCloudConfigRequest::default())
            } else {
                serde_json::from_value(params.clone())
            };
            match req {
                Ok(r) => creative_cloud::cloud_config(&r).map_err(to_rpc_err),
                Err(_) => Err((
                    "invalid_params",
                    "Requête cloud_config invalide (attendu : provider, apiKey, cloudName, apiSecret, privateKey, urlEndpoint, delete).".to_owned(),
                )),
            }
        }
        _ => return None,
    };
    Some(res)
}
