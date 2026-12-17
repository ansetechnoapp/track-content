use serde::{Deserialize, Serialize};
use std::collections::HashSet;

use super::StudioStore;
use super::catalog::{StudioCatalogQuery, search_studio_catalog};
use crate::storage::Database;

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
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        let mapped = match ch {
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
            'à' | 'â' | 'ä' | 'À' | 'Â' | 'Ä' => 'a',
            'î' | 'ï' | 'Î' | 'Ï' => 'i',
            'ô' | 'ö' | 'Ô' | 'Ö' => 'o',
            'ù' | 'û' | 'ü' | 'Ù' | 'Û' | 'Ü' => 'u',
            'ç' | 'Ç' => 'c',
            other => other,
        };
        for lc in mapped.to_lowercase() {
            if lc.is_alphanumeric() || lc == ':' || lc == '-' || lc == '_' {
                out.push(lc);
            } else if !out.ends_with(' ') {
                out.push(' ');
            }
        }
    }
    out.trim().to_string()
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

pub fn run_intellisearch(query: &str, limit: usize) -> Result<IntelliSearchResponse, String> {
    let mut docs = Vec::new();

    if let Ok(db) = Database::open()
        && let Ok(projects) = db.list_projects()
    {
        for p in projects.iter().take(15) {
            docs.push(IntelliSearchDoc {
                id: format!("proj:{}", p.project_id),
                source_kind: "project".to_string(),
                title: p.title.clone(),
                body: format!("Projet {} {}", p.project_id, p.title),
                project_id: Some(p.project_id.clone()),
                composition_id: None,
                time_us: None,
                screen: "editing_studio".to_string(),
                studio_view: Some("montage_video".to_string()),
            });
        }
        if let Ok(store) = StudioStore::open() {
            for p in projects.iter().take(15) {
                if let Ok(comps) = store.list_compositions(&p.project_id) {
                    for comp in comps.into_iter().take(2) {
                        for tc in &comp.text_clips {
                            docs.push(IntelliSearchDoc {
                                id: format!("cap:{}:{}", comp.composition_id, tc.clip_id),
                                source_kind: "caption".to_string(),
                                title: tc.text.chars().take(48).collect(),
                                body: tc.text.clone(),
                                project_id: Some(p.project_id.clone()),
                                composition_id: Some(comp.composition_id.clone()),
                                time_us: Some(tc.start_us),
                                screen: "editing_studio".to_string(),
                                studio_view: Some("montage_video".to_string()),
                            });
                        }
                        for asset in &comp.assets {
                            let label = asset
                                .source_path
                                .as_deref()
                                .unwrap_or(&asset.path);
                            docs.push(IntelliSearchDoc {
                                id: format!("media:{}:{}", comp.composition_id, asset.asset_id),
                                source_kind: "media".to_string(),
                                title: if asset.name.trim().is_empty() {
                                    asset.asset_id.clone()
                                } else {
                                    asset.name.clone()
                                },
                                body: label.to_string(),
                                project_id: Some(p.project_id.clone()),
                                composition_id: Some(comp.composition_id.clone()),
                                time_us: None,
                                screen: "editing_studio".to_string(),
                                studio_view: Some("montage_video".to_string()),
                            });
                        }
                    }
                }
            }
        }
    }

    if let Ok(cat) = search_studio_catalog(&StudioCatalogQuery {
        query: Some(query.to_string()),
        ..StudioCatalogQuery::default()
    }) {
        for item in cat.items.into_iter().take(20) {
            docs.push(IntelliSearchDoc {
                id: format!("cat:{}", item.id),
                source_kind: "catalog".to_string(),
                title: item.title,
                body: format!("{} {}", item.category, item.subtitle),
                project_id: None,
                composition_id: None,
                time_us: None,
                screen: "editing_studio".to_string(),
                studio_view: Some("montage_video".to_string()),
            });
        }
    }

    let hits = search_in_memory_corpus(query, &docs, limit);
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
