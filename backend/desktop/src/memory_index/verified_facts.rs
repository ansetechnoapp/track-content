//! SSOT JSONL des faits vérifiés (`project/<folderId>/production/verified-facts.jsonl` — Lot 3B)
//! avec quarantaine anti-hallucination stricte :
//! - Exige une URL primaire `http://` ou `https://`, un horodatage `capturedAtMs`,
//!   `extractionKind == "quoted_page"` (interdit `"computed"` ou estimé d'entrer comme fait réutilisable),
//!   et `freshnessPolicy` (`"evergreen"` ou `"expiring_90d"`).

use super::{MemoryCollection, MemoryDocInput, now_ms};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub const EXPIRING_90D_MS: i64 = 90 * 24 * 60 * 60 * 1_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifiedFactRecord {
    pub fact_id: String,
    pub account_id: String,
    pub channel_id: String,
    pub project_id: String,
    pub claim: String,
    pub source_url: String,
    pub source_title: String,
    pub extraction_kind: String, // "quoted_page" | "computed"
    pub freshness_policy: String, // "evergreen" | "expiring_90d"
    pub captured_at_ms: i64,
    #[serde(default)]
    pub tags: Vec<String>,
}

impl VerifiedFactRecord {
    /// Quarantaine anti-hallucination : refuse tout fait calculé/estimé ou sans URL primaire.
    pub fn validate_for_index(&self) -> Result<(), String> {
        let claim = self.claim.trim();
        if claim.len() < 8 || claim.chars().count() > 600 {
            return Err("claim doit compter entre 8 et 600 caractères.".to_owned());
        }
        let url = self.source_url.trim();
        if !(url.starts_with("https://") || url.starts_with("http://")) {
            return Err(
                "Quarantaine anti-hallucination : sourceUrl HTTP(S) primaire obligatoire.".to_owned(),
            );
        }
        if self.extraction_kind.trim() != "quoted_page" {
            return Err(format!(
                "Quarantaine anti-hallucination : extractionKind='{}' refusé (seul 'quoted_page' est indexable comme fait réutilisable).",
                self.extraction_kind
            ));
        }
        if !matches!(self.freshness_policy.as_str(), "evergreen" | "expiring_90d") {
            return Err("freshnessPolicy doit être 'evergreen' ou 'expiring_90d'.".to_owned());
        }
        if self.captured_at_ms <= 0 {
            return Err("capturedAtMs valide obligatoire.".to_owned());
        }
        Ok(())
    }

    pub fn expires_at_ms(&self) -> Option<i64> {
        if self.freshness_policy == "expiring_90d" {
            Some(self.captured_at_ms.saturating_add(EXPIRING_90D_MS))
        } else {
            None
        }
    }

    pub fn to_memory_doc(&self) -> Result<MemoryDocInput, String> {
        self.validate_for_index()?;
        let body = format!(
            "[Fait vérifié | Source: {} | Politique: {}]\n{}\nURL: {}",
            self.source_title, self.freshness_policy, self.claim, self.source_url
        );
        Ok(MemoryDocInput {
            doc_id: format!("fact:{}", self.fact_id),
            collection: MemoryCollection::VerifiedFacts,
            account_id: self.account_id.clone(),
            channel_id: self.channel_id.clone(),
            project_id: self.project_id.clone(),
            entity_id: self.fact_id.clone(),
            title: self.source_title.clone(),
            body,
            tags: self.tags.join(" "),
            commercial_safe: true,
            media_sha256: None,
            expires_at_ms: self.expires_at_ms(),
            metadata_json: json!({
                "sourceUrl": self.source_url,
                "extractionKind": self.extraction_kind,
                "freshnessPolicy": self.freshness_policy,
                "capturedAtMs": self.captured_at_ms,
            }),
        })
    }
}

pub fn facts_jsonl_path(project_dir: &Path) -> PathBuf {
    project_dir.join("production").join("verified-facts.jsonl")
}

pub fn append_verified_fact(
    project_dir: &Path,
    mut record: VerifiedFactRecord,
) -> Result<VerifiedFactRecord, String> {
    if record.fact_id.trim().is_empty() {
        record.fact_id = format!("vf_{}", Uuid::new_v4().simple());
    }
    if record.captured_at_ms <= 0 {
        record.captured_at_ms = now_ms();
    }
    record.validate_for_index()?;

    let path = facts_jsonl_path(project_dir);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Création dossier production impossible : {e}"))?;
    }
    let line = serde_json::to_string(&record)
        .map_err(|e| format!("Sérialisation verified-facts impossible : {e}"))?;
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|e| format!("Ouverture verified-facts.jsonl impossible : {e}"))?;
    writeln!(file, "{line}")
        .map_err(|e| format!("Écriture verified-facts.jsonl impossible : {e}"))?;
    Ok(record)
}

pub fn read_verified_facts(project_dir: &Path) -> Vec<VerifiedFactRecord> {
    let path = facts_jsonl_path(project_dir);
    let Ok(raw) = fs::read_to_string(&path) else {
        return Vec::new();
    };
    raw.lines()
        .filter(|line| !line.trim().is_empty())
        .filter_map(|line| serde_json::from_str::<VerifiedFactRecord>(line).ok())
        .filter(|fact| fact.validate_for_index().is_ok())
        .collect()
}
