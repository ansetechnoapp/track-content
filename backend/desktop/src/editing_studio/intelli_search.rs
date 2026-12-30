use serde::{Deserialize, Serialize};
use std::collections::HashSet;

use super::catalog::{StudioCatalogQuery, search_studio_catalog};
use crate::memory_index::query::search_hybrid;
use crate::memory_index::store::MemoryIndexStore;
use crate::memory_index::{MemoryCollection, MemorySearchRequest};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct IntelliSearchHit {
    pub id: String,
    pub source_kind: String,
    pub title: String,
    pub snippet: String,
    pub score: u32,
    pub project_id: Option<String>,
    pub composition_id: Option<String>,
    pub time_us: Option<i64>,
    pub screen: String,
    pub studio_view: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct IntelliSearchResponse {
    pub ok: bool,
    pub query: String,
    pub total_hits: usize,
    pub hits: Vec<IntelliSearchHit>,
}

#[derive(Clone, Debug)]
pub struct IntelliSearchDoc {
    pub id: String,
    pub source_kind: String,
    pub title: String,
    pub body: String,
    pub project_id: Option<String>,
    pub composition_id: Option<String>,
    pub time_us: Option<i64>,
    pub screen: String,
    pub studio_view: Option<String>,
}

pub fn normalize_search_text(input: &str) -> String {
    crate::text_normalize::normalize_text(input)
}

pub fn expand_query_synonyms(tokens: &[String]) -> Vec<String> {
    const GROUPS: &[&[&str]] = &[
        &["voix", "voiceover", "tts"],
        &["legende", "caption", "sous-titre", "captions"],
        &["bruitage", "sfx", "son"],
        &["transition", "cut", "fondu"],
        &["lut", "filtre", "grade"],
        &["miniature", "thumbnail"],
        &["short", "shorts", "vertical", "9:16"],
        &["sujet", "onnx", "detourage"],
    ];
    let mut set: HashSet<String> = tokens.iter().cloned().collect();
    for tok in tokens {
        for group in GROUPS {
            if group.contains(&tok.as_str()) {
                for g in *group {
                    set.insert((*g).to_string());
                }
            }
        }
    }
    set.into_iter().collect()
}

pub fn search_in_memory_corpus(
    query: &str,
    docs: &[IntelliSearchDoc],
    limit: usize,
) -> Vec<IntelliSearchHit> {
    let norm_q = normalize_search_text(query);
    if norm_q.is_empty() {
        return Vec::new();
    }
    let raw_tokens: Vec<String> = norm_q.split_whitespace().map(str::to_string).collect();
    let expanded = expand_query_synonyms(&raw_tokens);
    let mut hits = Vec::new();

    for doc in docs {
        let title_n = normalize_search_text(&doc.title);
        let body_n = normalize_search_text(&doc.body);
        let mut score = 0u32;

        if title_n.contains(&norm_q) {
            score += 80;
        } else if body_n.contains(&norm_q) {
            score += 45;
        }
        for tok in &raw_tokens {
            if title_n.contains(tok.as_str()) {
                score += 25;
            }
            if body_n.contains(tok.as_str()) {
                score += 12;
            }
        }
        for syn in &expanded {
            if title_n.contains(syn.as_str()) || body_n.contains(syn.as_str()) {
                score += 6;
            }
        }

        if score > 0 {
            hits.push(IntelliSearchHit {
                id: doc.id.clone(),
                source_kind: doc.source_kind.clone(),
                title: doc.title.clone(),
                snippet: doc.body.chars().take(120).collect(),
                score,
                project_id: doc.project_id.clone(),
                composition_id: doc.composition_id.clone(),
                time_us: doc.time_us,
                screen: doc.screen.clone(),
                studio_view: doc.studio_view.clone(),
            });
        }
    }

    hits.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.title.cmp(&b.title)));
    hits.truncate(limit.clamp(1, 30));
    hits
}

/// Recherche transversale propulsée par `memory_index.db` (FTS5 BM25 sur 100 % des projets,
/// fin du plafond codé en dur 15 projets × 2 compositions) + fusion catalogue Studio.
pub fn run_intellisearch(query: &str, limit: usize) -> Result<IntelliSearchResponse, String> {
    let clamped = limit.clamp(1, 30);
    let mut hits: Vec<IntelliSearchHit> = Vec::new();

    if let Ok(mut mem_store) = MemoryIndexStore::open() {
        let is_empty = mem_store
            .status_report()
            .map(|r| r.total_docs == 0)
            .unwrap_or(false);
        if is_empty {
            let _ = crate::memory_index::indexer::rebuild_incremental(&mut mem_store);
        }
        if let Ok(res) = search_hybrid(
            &mem_store,
            &MemorySearchRequest {
                query: query.to_owned(),
                limit: clamped,
                ..Default::default()
            },
            None,
        ) {
            for h in res.hits {
                let (source_kind, screen, studio_view) = match h.collection {
                    MemoryCollection::MediaAssets => (
                        "media".to_owned(),
                        "editing_studio".to_owned(),
                        Some("montage_video".to_owned()),
                    ),
                    MemoryCollection::EditorialEpisodes => (
                        "project".to_owned(),
                        "planner_canvas".to_owned(),
                        None,
                    ),
                    MemoryCollection::LessonsGolden => (
                        "lesson".to_owned(),
                        "skills_hub".to_owned(),
                        None,
                    ),
                    MemoryCollection::ReferencePatterns => (
                        "pattern".to_owned(),
                        "production".to_owned(),
                        None,
                    ),
                    MemoryCollection::VerifiedFacts => (
                        "fact".to_owned(),
                        "editing_studio".to_owned(),
                        Some("text_audio_workshop".to_owned()),
                    ),
                };
                let comp_id = h
                    .metadata_json
                    .get("compositionId")
                    .and_then(|v| v.as_str())
                    .map(str::to_owned);
                hits.push(IntelliSearchHit {
                    id: h.doc_id,
                    source_kind,
                    title: h.title,
                    snippet: h.snippet,
                    score: (h.score * 5000.0).round().clamp(1.0, 1000.0) as u32,
                    project_id: (!h.project_id.is_empty()).then_some(h.project_id),
                    composition_id: comp_id,
                    time_us: None,
                    screen,
                    studio_view,
                });
            }
        }
    }

    if let Ok(cat) = search_studio_catalog(&StudioCatalogQuery {
        query: Some(query.to_string()),
        ..StudioCatalogQuery::default()
    }) {
        let cat_docs: Vec<IntelliSearchDoc> = cat
            .items
            .into_iter()
            .take(20)
            .map(|item| IntelliSearchDoc {
                id: format!("cat:{}", item.id),
                source_kind: "catalog".to_string(),
                title: item.title,
                body: format!("{} {}", item.category, item.subtitle),
                project_id: None,
                composition_id: None,
                time_us: None,
                screen: "editing_studio".to_string(),
                studio_view: Some("montage_video".to_string()),
            })
            .collect();
        hits.extend(search_in_memory_corpus(query, &cat_docs, clamped));
    }

    hits.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.title.cmp(&b.title)));
    hits.truncate(clamped);

    Ok(IntelliSearchResponse {
        ok: true,
        query: query.to_string(),
        total_hits: hits.len(),
        hits,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_and_synonyms_match_french_accents_and_english_terms() {
        assert_eq!(normalize_search_text("Détourage Vidéo Épique"), "detourage video epique");
        let docs = vec![IntelliSearchDoc {
            id: "1".to_string(),
            source_kind: "caption".to_string(),
            title: "Sous-titres Whisper".to_string(),
            body: "Génération automatique de légendes".to_string(),
            project_id: Some("p1".to_string()),
            composition_id: None,
            time_us: Some(1_000_000),
            screen: "editing_studio".to_string(),
            studio_view: Some("montage_video".to_string()),
        }];
        let hits = search_in_memory_corpus("caption", &docs, 5);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].screen, "editing_studio");
    }
}
