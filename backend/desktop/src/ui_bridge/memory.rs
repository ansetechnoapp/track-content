//! Pont RPC UI v2 de la Mémoire Hybride (`memory.*` — Lots 3A & 3B).

use super::handlers::BridgeContext;
use super::protocol::PushEvent;
use crate::memory_index::embeddings::{CF_BGE_M3_MODEL, embed_texts_cloudflare, sync_missing_vectors_batch};
use crate::memory_index::indexer::rebuild_incremental;
use crate::memory_index::query::search_hybrid;
use crate::memory_index::store::MemoryIndexStore;
use crate::memory_index::{MemoryCollection, MemorySearchRequest};
use serde_json::{Value, json};

pub fn dispatch(
    method: &str,
    params: &Value,
    _context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> Option<Result<Value, (&'static str, String)>> {
    match method {
        "memory.status" => Some(handle_status()),
        "memory.search" => Some(handle_search(params)),
        "memory.list" => Some(handle_list(params)),
        "memory.rebuild" => Some(handle_rebuild(events)),
        "memory.doc.set_status" => Some(handle_set_status(params, events)),
        "memory.doc.set_pinned" => Some(handle_set_pinned(params, events)),
        "memory.embeddings.sync" => Some(handle_sync_embeddings(params, events)),
        _ => None,
    }
}

fn handle_status() -> Result<Value, (&'static str, String)> {
    let store = MemoryIndexStore::open().map_err(|e| ("memory_store_error", e))?;
    let report = store.status_report().map_err(|e| ("memory_store_error", e))?;
    Ok(json!({ "status": report }))
}

fn handle_search(params: &Value) -> Result<Value, (&'static str, String)> {
    let raw_req = params.get("request").unwrap_or(params);
    let mut req: MemorySearchRequest = serde_json::from_value(raw_req.clone())
        .map_err(|e| ("invalid_params", format!("Requête memory.search invalide : {e}")))?;
    if req.limit == 0 {
        req.limit = 15;
    }
    let store = MemoryIndexStore::open().map_err(|e| ("memory_store_error", e))?;
    let use_vectors = params
        .get("useVectors")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let query_vec_owned = if use_vectors && !req.query.trim().is_empty() {
        embed_texts_cloudflare(&[req.query.clone()])
            .ok()
            .and_then(|mut list| list.pop())
    } else {
        None
    };
    let res = search_hybrid(
        &store,
        &req,
        query_vec_owned
            .as_deref()
            .map(|v| (CF_BGE_M3_MODEL, v)),
    )
    .map_err(|e| ("memory_search_error", e))?;
    Ok(serde_json::to_value(res).unwrap_or_else(|_| json!({})))
}

fn handle_list(params: &Value) -> Result<Value, (&'static str, String)> {
    let channel_id = params
        .get("channelId")
        .and_then(Value::as_str)
        .unwrap_or("");
    let collection = match params.get("collection").and_then(Value::as_str) {
        Some(raw) if !raw.trim().is_empty() => {
            Some(MemoryCollection::parse(raw).map_err(|e| ("invalid_params", e))?)
        }
        _ => None,
    };
    let include_superseded = params
        .get("includeSuperseded")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let limit = params
        .get("limit")
        .and_then(Value::as_u64)
        .map(|v| v as usize)
        .unwrap_or(60);
    let store = MemoryIndexStore::open().map_err(|e| ("memory_store_error", e))?;
    let docs = store
        .list_channel_memory_docs(channel_id, collection, include_superseded, limit)
        .map_err(|e| ("memory_store_error", e))?;
    Ok(json!({ "docs": docs }))
}

fn handle_rebuild(events: &mut Vec<PushEvent>) -> Result<Value, (&'static str, String)> {
    let mut store = MemoryIndexStore::open().map_err(|e| ("memory_store_error", e))?;
    let report = rebuild_incremental(&mut store).map_err(|e| ("memory_rebuild_error", e))?;
    let status = store.status_report().map_err(|e| ("memory_store_error", e))?;
    events.push(PushEvent::new(
        "memory.index.updated",
        json!({ "status": status }),
    ));
    Ok(json!({ "report": report, "status": status }))
}

fn handle_set_status(
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> Result<Value, (&'static str, String)> {
    let doc_id = params
        .get("docId")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or(("invalid_params", "Paramètre docId requis.".to_owned()))?;
    let status = params
        .get("status")
        .and_then(Value::as_str)
        .ok_or(("invalid_params", "Paramètre status requis (active | superseded).".to_owned()))?;
    let mut store = MemoryIndexStore::open().map_err(|e| ("memory_store_error", e))?;
    let updated = store
        .set_doc_status(doc_id, status)
        .map_err(|e| ("invalid_params", e))?;
    events.push(PushEvent::new(
        "memory.index.updated",
        json!({ "docId": doc_id, "status": status }),
    ));
    Ok(json!({ "updated": updated, "docId": doc_id, "status": status }))
}

fn handle_set_pinned(
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> Result<Value, (&'static str, String)> {
    let doc_id = params
        .get("docId")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or(("invalid_params", "Paramètre docId requis.".to_owned()))?;
    let pinned = params
        .get("pinned")
        .and_then(Value::as_bool)
        .ok_or(("invalid_params", "Paramètre pinned booléen requis.".to_owned()))?;
    let mut store = MemoryIndexStore::open().map_err(|e| ("memory_store_error", e))?;
    let updated = store
        .set_doc_pinned(doc_id, pinned)
        .map_err(|e| ("memory_store_error", e))?;
    events.push(PushEvent::new(
        "memory.index.updated",
        json!({ "docId": doc_id, "pinned": pinned }),
    ));
    Ok(json!({ "updated": updated, "docId": doc_id, "pinned": pinned }))
}

fn handle_sync_embeddings(
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> Result<Value, (&'static str, String)> {
    let limit = params
        .get("limit")
        .and_then(Value::as_u64)
        .map(|v| v as usize)
        .unwrap_or(24);
    let mut store = MemoryIndexStore::open().map_err(|e| ("memory_store_error", e))?;
    let embedded = sync_missing_vectors_batch(&mut store, limit)
        .map_err(|e| ("memory_embed_error", e))?;
    let status = store.status_report().map_err(|e| ("memory_store_error", e))?;
    events.push(PushEvent::new(
        "memory.index.updated",
        json!({ "status": status }),
    ));
    Ok(json!({ "embedded": embedded, "status": status }))
}
