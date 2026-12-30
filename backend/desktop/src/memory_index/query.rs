//! Moteur de recherche hybride FTS5 BM25 + Cosinus Rust pur + Fusion RRF (`k = 60`).
//!
//! - Filtrage dur SQL *avant* scoring (`account_id`, `channel_id`, `collection`, `status`,
//!   `commercial_safe`, `expires_at_ms`).
//! - Repli 100 % transparent sur FTS5 BM25 lorsqu'aucun vecteur n'est disponible.
//! - Pénalité / drapeau anti-répétition 30 jours sur `media_sha256` pour la même chaîne.
//! - Formatage de prompt borné strictement à `<= 2 000` octets (`MAX_PROMPT_INJECTION_BYTES`).

use super::embeddings::{CF_BGE_M3_DIM, CF_BGE_M3_MODEL, cosine_similarity, decode_f32_vec, l2_norm};
use super::store::{MemoryIndexStore, doc_from_row};
use super::{
    MAX_PROMPT_INJECTION_BYTES, MemoryCollection, MemoryDocRecord, MemorySearchHit,
    MemorySearchRequest, MemorySearchResponse, now_ms,
};
use crate::text_normalize::tokenize;
use rusqlite::params;
use std::collections::HashMap;

const RRF_K: f64 = 60.0;

fn build_fts_query(tokens: &[String], use_or: bool) -> String {
    let sep = if use_or { " OR " } else { " AND " };
    tokens
        .iter()
        .filter(|t| !t.is_empty())
        .map(|t| format!("\"{}\"*", t.replace('"', "")))
        .collect::<Vec<_>>()
        .join(sep)
}

fn doc_matches_filters(doc: &MemoryDocRecord, req: &MemorySearchRequest, now: i64) -> bool {
    if !req.include_superseded && doc.status != "active" {
        return false;
    }
    if let Some(exp) = doc.expires_at_ms
        && exp <= now
    {
        return false;
    }
    if req.commercial_safe_only && !doc.commercial_safe {
        return false;
    }
    if !req.collections.is_empty() && !req.collections.contains(&doc.collection) {
        return false;
    }
    if let Some(acc) = req.account_id.as_deref().map(str::trim).filter(|s| !s.is_empty())
        && !doc.account_id.is_empty()
        && doc.account_id != acc
    {
        return false;
    }
    // Cloisonnement strict par chaîne pour editorial_episodes / lessons_golden / verified_facts ;
    // media_assets & reference_patterns peuvent être partagés cross-chaînes si `commercial_safe`.
    if let Some(ch) = req.channel_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let strict_channel_scoped = matches!(
            doc.collection,
            MemoryCollection::EditorialEpisodes
                | MemoryCollection::LessonsGolden
                | MemoryCollection::VerifiedFacts
        );
        if strict_channel_scoped && !doc.channel_id.is_empty() && doc.channel_id != ch {
            return false;
        }
    }
    true
}

/// Recherche hybride (FTS5 BM25 + optionnel `query_vector` pour RRF).
pub fn search_hybrid(
    store: &MemoryIndexStore,
    req: &MemorySearchRequest,
    query_vector: Option<(&str, &[f32])>,
) -> Result<MemorySearchResponse, String> {
    let now = now_ms();
    let limit = if req.limit == 0 { 10 } else { req.limit.clamp(1, 50) };
    let tokens = tokenize(&req.query);
    if tokens.is_empty() && query_vector.is_none() {
        return Ok(MemorySearchResponse {
            query: req.query.clone(),
            mode: "empty".to_owned(),
            total_hits: 0,
            hits: Vec::new(),
        });
    }

    let mut fts_ranks: HashMap<String, usize> = HashMap::new();
    let mut docs_by_id: HashMap<String, MemoryDocRecord> = HashMap::new();

    if !tokens.is_empty() {
        let run_fts = |fts_expr: &str| -> Result<Vec<MemoryDocRecord>, String> {
            let mut stmt = store
                .connection()
                .prepare(
                    "SELECT d.doc_id,d.collection,d.account_id,d.channel_id,d.project_id,d.entity_id,
                            d.title,d.body,d.tags,d.status,d.pinned,d.commercial_safe,d.media_sha256,
                            d.content_sha256,d.expires_at_ms,d.metadata_json,d.created_at_ms,d.updated_at_ms
                     FROM memory_docs_fts f
                     JOIN memory_docs d ON d.doc_id = f.doc_id
                     WHERE memory_docs_fts MATCH ?1
                     ORDER BY bm25(memory_docs_fts) ASC
                     LIMIT 80",
                )
                .map_err(|e| format!("Préparation FTS5 memory_index impossible : {e}"))?;
            let rows = stmt
                .query_map([fts_expr], doc_from_row)
                .map_err(|e| format!("Requête FTS5 memory_index impossible : {e}"))?;
            let mut out = Vec::new();
            for row in rows.flatten() {
                if doc_matches_filters(&row, req, now) {
                    out.push(row);
                }
            }
            Ok(out)
        };

        let and_q = build_fts_query(&tokens, false);
        let mut fts_docs = run_fts(&and_q).unwrap_or_default();
        if fts_docs.len() < limit && tokens.len() > 1 {
            let or_q = build_fts_query(&tokens, true);
            for doc in run_fts(&or_q).unwrap_or_default() {
                if !fts_docs.iter().any(|d| d.doc_id == doc.doc_id) {
                    fts_docs.push(doc);
                }
            }
        }
        for (idx, doc) in fts_docs.into_iter().enumerate() {
            fts_ranks.insert(doc.doc_id.clone(), idx + 1);
            docs_by_id.insert(doc.doc_id.clone(), doc);
        }
    }

    // Phase 2 : scan cosinus exact en Rust pur verrouillé sur `(model_id, dim)`.
    let mut vec_ranks: HashMap<String, usize> = HashMap::new();
    let mut used_vector_mode = false;
    if let Some((model_id, q_vec)) = query_vector {
        let q_norm = l2_norm(q_vec);
        let q_dim = q_vec.len() as i64;
        if q_norm > 1e-8 && q_dim > 0 {
            let mut stmt = store
                .connection()
                .prepare(
                    "SELECT v.doc_id, v.norm, v.vec_blob
                     FROM memory_vectors v
                     JOIN memory_docs d ON d.doc_id = v.doc_id
                     WHERE v.model_id = ?1 AND v.dim = ?2 AND (?3 = 1 OR d.status = 'active')",
                )
                .map_err(|e| format!("Lecture memory_vectors impossible : {e}"))?;
            let rows = stmt
                .query_map(
                    params![model_id, q_dim, i64::from(req.include_superseded)],
                    |r| Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)? as f32, r.get::<_, Vec<u8>>(2)?)),
                )
                .map_err(|e| format!("Scan memory_vectors impossible : {e}"))?;

            let mut scored: Vec<(String, f32)> = Vec::new();
            for row in rows.flatten() {
                let (doc_id, d_norm, blob) = row;
                if let Some(d_vec) = decode_f32_vec(&blob) {
                    let sim = cosine_similarity(q_vec, q_norm, &d_vec, d_norm);
                    if sim > 0.15 {
                        scored.push((doc_id, sim));
                    }
                }
            }
            if !scored.is_empty() {
                used_vector_mode = true;
                scored.sort_by(|a, b| b.1.total_cmp(&a.1));
                scored.truncate(80);
                for (idx, (doc_id, _)) in scored.into_iter().enumerate() {
                    if !docs_by_id.contains_key(&doc_id)
                        && let Ok(Some(doc)) = store.get_doc(&doc_id)
                        && doc_matches_filters(&doc, req, now)
                    {
                        docs_by_id.insert(doc_id.clone(), doc);
                    }
                    if docs_by_id.contains_key(&doc_id) {
                        vec_ranks.insert(doc_id, idx + 1);
                    }
                }
            }
        }
    }

    // Fusion RRF + bonus épinglage/projet actif + pénalité anti-répétition 30 j sur même chaîne.
    let target_channel = req.channel_id.as_deref().unwrap_or("");
    let active_project = req.active_project_id.as_deref().unwrap_or("");
    let mut hits = Vec::new();

    for (doc_id, doc) in docs_by_id {
        let f_rank = fts_ranks.get(&doc_id).copied();
        let v_rank = vec_ranks.get(&doc_id).copied();
        if f_rank.is_none() && v_rank.is_none() {
            continue;
        }
        let mut score = 0.0_f64;
        if let Some(r) = f_rank {
            score += 1.0 / (RRF_K + r as f64);
        }
        if let Some(r) = v_rank {
            score += 1.0 / (RRF_K + r as f64);
        }
        if doc.pinned {
            score *= 1.35;
        }
        if !active_project.is_empty() && doc.project_id == active_project {
            score *= 1.15;
        }

        let used_recently_on_channel = doc.collection == MemoryCollection::MediaAssets
            && !target_channel.is_empty()
            && doc
                .media_sha256
                .as_deref()
                .is_some_and(|sha| store.is_media_in_cooldown(target_channel, sha, now));
        if used_recently_on_channel {
            if req.exclude_recent_media_on_channel {
                continue;
            }
            score *= 0.25;
        }

        let snippet = doc
            .body
            .replace('\n', " ")
            .chars()
            .take(180)
            .collect::<String>();

        hits.push(MemorySearchHit {
            doc_id,
            collection: doc.collection,
            channel_id: doc.channel_id,
            project_id: doc.project_id,
            entity_id: doc.entity_id,
            title: doc.title,
            snippet,
            score: (score * 10_000.0).round() / 10_000.0,
            fts_rank: f_rank,
            vector_rank: v_rank,
            pinned: doc.pinned,
            status: doc.status,
            commercial_safe: doc.commercial_safe,
            media_sha256: doc.media_sha256,
            used_recently_on_channel,
            metadata_json: doc.metadata_json,
            updated_at_ms: doc.updated_at_ms,
        });
    }

    hits.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| b.updated_at_ms.cmp(&a.updated_at_ms))
    });
    let total_hits = hits.len();
    hits.truncate(limit);

    let mode = if used_vector_mode {
        format!("hybrid_rrf:{CF_BGE_M3_MODEL}:{CF_BGE_M3_DIM}")
    } else {
        "fts5_bm25".to_owned()
    };

    Ok(MemorySearchResponse {
        query: req.query.clone(),
        mode,
        total_hits,
        hits,
    })
}

/// Formate les 3 à 5 meilleurs résultats mémoire en un bloc texte strictement borné `<= 2 000` o
/// pour injection dans les workers éphémères sans concurrencer `active-planner next` (<= 6 000 o).
pub fn format_hits_for_prompt(hits: &[MemorySearchHit]) -> String {
    let mut out = String::new();
    for hit in hits.iter().take(5) {
        let line = format!(
            "- [{}] {} ({}) : {}\n",
            hit.collection.as_str(),
            hit.title,
            hit.project_id,
            hit.snippet
        );
        if out.len() + line.len() > MAX_PROMPT_INJECTION_BYTES {
            break;
        }
        out.push_str(&line);
    }
    out
}
