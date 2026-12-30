//! Mémoire Hybride Locale reconstructible (`memory_index.db`, sans Obsidian — Lots 3A & 3B).
//!
//! - Base SQLite WAL isolée et 100 % reconstructible (`memory_index.db`, `busy_timeout = 10 s`).
//! - Phase 1 (Lot 3A, 0 dépendance, 0 quota) : FTS5 BM25 (`unicode61 remove_diacritics 2`)
//!   incrémental par `content_sha256` sur 4 collections SSOT (`media_assets`, `editorial_episodes`,
//!   `lessons_golden`, `reference_patterns`) + cooldown 30 j sur `media_sha256` par chaîne.
//! - Phase 2 (Lot 3B, 0 € HTTP) : embeddings Cloudflare `@cf/baai/bge-m3` (`100 Neurons/j` max)
//!   en `BLOB f32` `(model_id, dim)` + scan cosinus & fusion RRF (`1/(60+rank)`) en Rust pur
//!   avec repli silencieux 100 % FTS5 + 5e collection SSOT `verified-facts.jsonl` sous quarantaine.

pub mod embeddings;
pub mod indexer;
pub mod query;
pub mod store;
#[cfg(test)]
mod tests;
pub mod verified_facts;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::{SystemTime, UNIX_EPOCH};

pub const MEMORY_INDEX_DB_FILE: &str = "memory_index.db";
pub const MAX_PROMPT_INJECTION_BYTES: usize = 2_000;
pub const MEDIA_COOLDOWN_DAYS: i64 = 30;
pub const MEDIA_COOLDOWN_MS: i64 = MEDIA_COOLDOWN_DAYS * 24 * 60 * 60 * 1_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryCollection {
    MediaAssets,
    EditorialEpisodes,
    LessonsGolden,
    ReferencePatterns,
    VerifiedFacts,
}

impl MemoryCollection {
    pub const ALL: [Self; 5] = [
        Self::MediaAssets,
        Self::EditorialEpisodes,
        Self::LessonsGolden,
        Self::ReferencePatterns,
        Self::VerifiedFacts,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::MediaAssets => "media_assets",
            Self::EditorialEpisodes => "editorial_episodes",
            Self::LessonsGolden => "lessons_golden",
            Self::ReferencePatterns => "reference_patterns",
            Self::VerifiedFacts => "verified_facts",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "media_assets" | "media" => Ok(Self::MediaAssets),
            "editorial_episodes" | "episodes" | "editorial" => Ok(Self::EditorialEpisodes),
            "lessons_golden" | "lessons" | "golden" => Ok(Self::LessonsGolden),
            "reference_patterns" | "patterns" | "references" => Ok(Self::ReferencePatterns),
            "verified_facts" | "facts" => Ok(Self::VerifiedFacts),
            other => Err(format!("Collection mémoire inconnue : '{other}'.")),
        }
    }

    pub fn label_fr(self) -> &'static str {
        match self {
            Self::MediaAssets => "Médias & B-roll",
            Self::EditorialEpisodes => "Épisodes & Sujets",
            Self::LessonsGolden => "Leçons & Exemples d'or",
            Self::ReferencePatterns => "Motifs Créateurs",
            Self::VerifiedFacts => "Faits vérifiés",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryDocInput {
    pub doc_id: String,
    pub collection: MemoryCollection,
    pub account_id: String,
    pub channel_id: String,
    pub project_id: String,
    pub entity_id: String,
    pub title: String,
    pub body: String,
    pub tags: String,
    pub commercial_safe: bool,
    pub media_sha256: Option<String>,
    pub expires_at_ms: Option<i64>,
    pub metadata_json: Value,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryDocRecord {
    pub doc_id: String,
    pub collection: MemoryCollection,
    pub account_id: String,
    pub channel_id: String,
    pub project_id: String,
    pub entity_id: String,
    pub title: String,
    pub body: String,
    pub tags: String,
    pub status: String,
    pub pinned: bool,
    pub commercial_safe: bool,
    pub media_sha256: Option<String>,
    pub content_sha256: String,
    pub expires_at_ms: Option<i64>,
    pub metadata_json: Value,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MemorySearchRequest {
    pub query: String,
    pub collections: Vec<MemoryCollection>,
    pub account_id: Option<String>,
    pub channel_id: Option<String>,
    pub active_project_id: Option<String>,
    pub commercial_safe_only: bool,
    pub include_superseded: bool,
    pub exclude_recent_media_on_channel: bool,
    pub limit: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemorySearchHit {
    pub doc_id: String,
    pub collection: MemoryCollection,
    pub channel_id: String,
    pub project_id: String,
    pub entity_id: String,
    pub title: String,
    pub snippet: String,
    pub score: f64,
    pub fts_rank: Option<usize>,
    pub vector_rank: Option<usize>,
    pub pinned: bool,
    pub status: String,
    pub commercial_safe: bool,
    pub media_sha256: Option<String>,
    pub used_recently_on_channel: bool,
    pub metadata_json: Value,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemorySearchResponse {
    pub query: String,
    pub mode: String,
    pub total_hits: usize,
    pub hits: Vec<MemorySearchHit>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectionCount {
    pub collection: MemoryCollection,
    pub label_fr: String,
    pub active_docs: usize,
    pub superseded_docs: usize,
    pub pinned_docs: usize,
    pub vectors_count: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryStatusReport {
    pub db_path: String,
    pub db_size_bytes: u64,
    pub total_docs: usize,
    pub total_vectors: usize,
    pub embedding_model_id: String,
    pub embedding_neurons_used_today: f64,
    pub embedding_neurons_daily_cap: f64,
    pub collections: Vec<CollectionCount>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryRebuildReport {
    pub indexed: usize,
    pub unchanged: usize,
    pub pruned: usize,
    pub media_assets: usize,
    pub editorial_episodes: usize,
    pub lessons_golden: usize,
    pub reference_patterns: usize,
    pub verified_facts: usize,
    pub duration_ms: u64,
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(i64::MAX as u128) as i64
}
