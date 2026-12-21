//! Audit déterministe du packaging YouTube (titre, miniature, badge, anti-répétition).
//! `audit_packaging` est pure ; `audit_packaging_from_db` résout niche et historique SQLite.

use std::collections::BTreeSet;

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde_json::Value;

pub const DEFAULT_MAX_THUMBNAIL_WORDS: usize = 4;
pub const PACKAGING_READY_DEFAULT_THRESHOLD: f64 = 75.0;
const OK_MIN_SCORE: i32 = 70;
const EXCELLENT_SCORE: i32 = 85;
const TITLE_MOBILE_MAX_CHARS: usize = 65;
const TITLE_YOUTUBE_MAX_CHARS: usize = 100;
const WORD_OVERFLOW_TOLERANCE: usize = 2;
const DUPLICATE_RATIO: f64 = 0.75;
const REPETITION_RATIO: f64 = 0.65;
const RECENT_ITEMS_LIMIT: i64 = 12;

/// Entrée pure de l'audit.
#[derive(Clone, Debug)]
pub struct PackagingAuditInput {
    pub title: String,
    pub thumbnail_headline: String,
    pub badge: String,
    pub max_thumbnail_words: usize,
    pub recent_titles: Vec<String>,
    pub recent_thumbnail_concepts: Vec<String>,
}

/// Saisie brute (CLI, RPC, contrôle d'étape) avant résolution SQLite.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PackagingDraft {
    pub title: String,
    pub thumbnail_headline: String,
    pub badge: String,
    pub max_words: Option<usize>,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PackagingFinding {
    pub code: String,
    pub severity: String,
    pub message: String,
    pub suggestion: String,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PackagingAuditReport {
    pub ok: bool,
    pub packaging_score: u8,
    pub verdict: String,
    pub title_char_count: usize,
    pub thumbnail_word_count: usize,
    pub max_thumbnail_words: usize,
    pub title_thumbnail_overlap_pct: u8,
    pub max_recent_title_similarity_pct: u8,
    pub blocker_count: usize,
    pub warning_count: usize,
    pub findings: Vec<PackagingFinding>,
}

struct Scoring {
    findings: Vec<PackagingFinding>,
    penalty: i32,
}

impl Scoring {
    fn flag(&mut self, code: &str, severity: &str, cost: i32, message: String, suggestion: &str) {
        self.penalty += cost;
        self.findings.push(PackagingFinding {
            code: code.to_owned(),
            severity: severity.to_owned(),
            message,
            suggestion: suggestion.to_owned(),
        });
    }
}

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// Mots significatifs (plus de 2 caractères) : écarte les mots-outils courts.
fn significant(words: &[String]) -> BTreeSet<String> {
    words.iter().filter(|w| w.chars().count() > 2).cloned().collect()
}

fn jaccard(a: &BTreeSet<String>, b: &BTreeSet<String>) -> f64 {
    let union = a.union(b).count();
    if union == 0 {
        return 0.0;
    }
    a.intersection(b).count() as f64 / union as f64
}

fn inclusion(part: &BTreeSet<String>, whole: &BTreeSet<String>) -> f64 {
    if part.is_empty() {
        return 0.0;
    }
    part.intersection(whole).count() as f64 / part.len() as f64
}

fn percent(ratio: f64) -> u8 {
    (ratio * 100.0).round().clamp(0.0, 100.0) as u8
}

pub fn audit_packaging(input: &PackagingAuditInput) -> PackagingAuditReport {
    let title = input.title.trim();
    let headline = input.thumbnail_headline.trim();
    let title_words = words(title);
    let headline_words = words(headline);
    let title_sig = significant(&title_words);
    let headline_sig = significant(&headline_words);
    let badge_sig = significant(&words(input.badge.trim()));
    let mut s = Scoring { findings: Vec::new(), penalty: 0 };

    let title_chars = title.chars().count();
    if title.is_empty() {
        s.flag("TITLE_EMPTY", "blocker", 45, "Le titre de la vidéo est vide.".to_owned(), "Écrire une promesse claire et spécifique.");
    } else if title_chars > TITLE_YOUTUBE_MAX_CHARS {
        s.flag("TITLE_EXCEEDS_YOUTUBE_LIMIT", "blocker", 35, format!("Titre de {title_chars} caractères : au-delà de la limite YouTube ({TITLE_YOUTUBE_MAX_CHARS})."), "Raccourcir le titre en gardant la promesse en tête.");
    } else if title_chars > TITLE_MOBILE_MAX_CHARS {
        s.flag("TITLE_TRUNCATED_ON_MOBILE", "warning", 12, format!("Titre de {title_chars} caractères : tronqué sur mobile après environ 60."), "Placer la promesse clé avant le 60e caractère.");
    }

    let thumb_words = headline_words.len();
    let max_words = input.max_thumbnail_words;
    if thumb_words > max_words + WORD_OVERFLOW_TOLERANCE {
        s.flag("THUMBNAIL_TOO_MANY_WORDS", "blocker", 25, format!("Miniature de {thumb_words} mots pour un maximum de {max_words} dans cette niche."), "Réduire le texte incrusté à 3 ou 4 mots très gros.");
    } else if thumb_words > max_words {
        s.flag("THUMBNAIL_ABOVE_NICHE_MAX_WORDS", "warning", 12, format!("Miniature de {thumb_words} mots : au-dessus du maximum de {max_words}."), "Retirer un mot pour garder une lecture immédiate.");
    }

    let overlap = inclusion(&headline_sig, &title_sig);
    if thumb_words >= 2 && overlap >= DUPLICATE_RATIO {
        s.flag("TITLE_THUMBNAIL_DUPLICATE", "warning", 15, "La miniature répète le titre au lieu de le compléter ; créez une tension complémentaire.".to_owned(), "Garder dans la miniature un angle absent du titre.");
    }

    let mut max_sim = 0.0_f64;
    let mut opening_repeated = false;
    for recent in &input.recent_titles {
        let recent_words = words(recent);
        if recent_words == title_words {
            continue;
        }
        max_sim = max_sim.max(jaccard(&title_sig, &significant(&recent_words)));
        if title_words.len() >= 3 && recent_words.len() >= 3 && recent_words[..3] == title_words[..3] {
            opening_repeated = true;
        }
    }
    let similarity_pct = percent(max_sim);
    if max_sim >= REPETITION_RATIO {
        s.flag("CHANNEL_TITLE_REPETITION", "warning", 18, format!("Titre proche d'un sujet récent de la chaîne ({similarity_pct}% de mots communs)."), "Changer d'angle ou de promesse.");
    }
    if opening_repeated {
        s.flag("REPEATED_TITLE_OPENING_PATTERN", "warning", 10, "Les trois premiers mots reprennent ceux d'un titre récent.".to_owned(), "Ouvrir le titre sur un autre mot-clé.");
    }

    let concept_repeated = input.recent_thumbnail_concepts.iter().any(|concept| {
        let concept_words = words(concept);
        concept_words != headline_words
            && jaccard(&headline_sig, &significant(&concept_words)) >= REPETITION_RATIO
    });
    if concept_repeated {
        s.flag("CHANNEL_THUMBNAIL_REPETITION", "warning", 10, "La miniature reprend un concept déjà utilisé récemment sur la chaîne.".to_owned(), "Changer l'accroche visuelle ou le texte incrusté.");
    }

    if !badge_sig.is_empty() && badge_sig.iter().all(|w| headline_sig.contains(w) || title_sig.contains(w)) {
        s.flag("BADGE_REDUNDANT", "warning", 5, "Le badge répète un mot déjà présent dans la miniature ou le titre.".to_owned(), "Utiliser le badge pour une catégorie ou une preuve.");
    }

    let score = (100 - s.penalty).clamp(0, 100);
    let blocker_count = s.findings.iter().filter(|f| f.severity == "blocker").count();
    let warning_count = s.findings.iter().filter(|f| f.severity == "warning").count();
    let ok = blocker_count == 0 && score >= OK_MIN_SCORE;
    let verdict = if blocker_count > 0 {
        "Bloqué — corriger les blocages avant publication"
    } else if score >= EXCELLENT_SCORE {
        "Prêt pour publication"
    } else if ok {
        "Correct, optimisations recommandées"
    } else {
        "Packaging fragile — corriger les avertissements"
    };

    PackagingAuditReport {
        ok,
        packaging_score: score as u8,
        verdict: verdict.to_owned(),
        title_char_count: title_chars,
        thumbnail_word_count: thumb_words,
        max_thumbnail_words: max_words,
        title_thumbnail_overlap_pct: percent(overlap),
        max_recent_title_similarity_pct: percent(max_sim),
        blocker_count,
        warning_count,
        findings: s.findings,
    }
}

fn sql_err(error: rusqlite::Error) -> String {
    format!("SQLite (packaging) : {error}")
}

/// Une table absente signifie « aucun historique » (base antérieure aux migrations).
fn table_exists(conn: &Connection, table: &str) -> Result<bool, String> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1)",
        params![table],
        |row| row.get::<_, bool>(0),
    )
    .map_err(sql_err)
}

/// Compte et chaîne du plan actif, complétés par l'indice explicite.
fn resolve_channel_scope(conn: &Connection, project_id: Option<&str>, channel_hint: Option<&str>) -> Result<(Option<String>, Option<String>), String> {
    let mut plan: Option<(String, String)> = None;
    if let Some(pid) = project_id
        && table_exists(conn, "active_plans")?
    {
        plan = conn
            .query_row(
                "SELECT account_id, channel_id FROM active_plans WHERE project_id=?1 LIMIT 1",
                params![pid],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
            )
            .optional()
            .map_err(sql_err)?;
    }
    let account_id = match (&plan, channel_hint) {
        (Some((account, channel)), Some(hint)) if channel == hint => Some(account.clone()),
        (Some((account, _)), None) => Some(account.clone()),
        _ => None,
    };
    let channel_id = channel_hint
        .map(str::to_owned)
        .or_else(|| plan.as_ref().map(|(_, channel)| channel.clone()));
    Ok((account_id, channel_id))
}

fn niche_max_words(conn: &Connection, channel_id: &str) -> Result<usize, String> {
    if !table_exists(conn, "niche_style_profiles")? {
        return Ok(DEFAULT_MAX_THUMBNAIL_WORDS);
    }
    let raw: Option<String> = conn
        .query_row(
            "SELECT thumbnail_formula_json FROM niche_style_profiles WHERE channel_id=?1 LIMIT 1",
            params![channel_id],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(sql_err)?;
    let max_words = raw
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|value| value.get("maxWords").and_then(Value::as_u64));
    Ok(max_words.map_or(DEFAULT_MAX_THUMBNAIL_WORDS, |n| n.clamp(1, 10) as usize))
}

fn recent_channel_items(conn: &Connection, channel_id: &str, account_id: Option<&str>, project_id: Option<&str>) -> Result<(Vec<String>, Vec<String>), String> {
    if !table_exists(conn, "channel_plan_items")? {
        return Ok((Vec::new(), Vec::new()));
    }
    let mut stmt = conn
        .prepare(
            "SELECT title, thumbnail_concept FROM channel_plan_items \
             WHERE channel_id=?1 AND (?2 IS NULL OR account_id=?2) \
               AND (?3 IS NULL OR linked_project_id IS NULL OR linked_project_id<>?3) \
             ORDER BY updated_at_ms DESC LIMIT ?4",
        )
        .map_err(sql_err)?;
    let rows = stmt
        .query_map(params![channel_id, account_id, project_id, RECENT_ITEMS_LIMIT], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(sql_err)?;
    let mut titles = Vec::new();
    let mut concepts = Vec::new();
    for row in rows {
        let (title, concept) = row.map_err(sql_err)?;
        titles.push(title);
        if !concept.trim().is_empty() {
            concepts.push(concept);
        }
    }
    Ok((titles, concepts))
}

/// Titre de repli : élément de planning lié au projet, sinon `projects.title`.
fn resolve_project_title(conn: &Connection, project_id: Option<&str>) -> Result<Option<String>, String> {
    let Some(pid) = project_id else {
        return Ok(None);
    };
    if table_exists(conn, "channel_plan_items")? {
        let planned: Option<String> = conn
            .query_row("SELECT title FROM channel_plan_items WHERE linked_project_id=?1 LIMIT 1", params![pid], |row| row.get::<_, String>(0))
            .optional()
            .map_err(sql_err)?;
        if planned.is_some() {
            return Ok(planned);
        }
    }
    conn.query_row("SELECT title FROM projects WHERE project_id=?1 LIMIT 1", params![pid], |row| row.get::<_, String>(0))
        .optional()
        .map_err(sql_err)
}

pub fn audit_packaging_from_db(conn: &Connection, project_id: Option<&str>, channel_hint: Option<&str>, draft: &PackagingDraft) -> Result<PackagingAuditReport, String> {
    let (account_id, channel_id) = resolve_channel_scope(conn, project_id, channel_hint)?;
    let title = if draft.title.trim().is_empty() {
        resolve_project_title(conn, project_id)?.unwrap_or_default()
    } else {
        draft.title.clone()
    };
    let max_thumbnail_words = match (draft.max_words, channel_id.as_deref()) {
        (Some(n), _) => n,
        (None, Some(channel)) => niche_max_words(conn, channel)?,
        (None, None) => DEFAULT_MAX_THUMBNAIL_WORDS,
    };
    let (recent_titles, recent_thumbnail_concepts) = match channel_id.as_deref() {
        Some(channel) => recent_channel_items(conn, channel, account_id.as_deref(), project_id)?,
        None => (Vec::new(), Vec::new()),
    };
    Ok(audit_packaging(&PackagingAuditInput {
        title,
        thumbnail_headline: draft.thumbnail_headline.clone(),
        badge: draft.badge.clone(),
        max_thumbnail_words,
        recent_titles,
        recent_thumbnail_concepts,
    }))
}

/// Point d'entrée CLI et RPC : ouvre le profil Desktop partagé puis audite.
pub fn audit_packaging_request(project_id: Option<&str>, channel_hint: Option<&str>, draft: &PackagingDraft) -> Result<PackagingAuditReport, String> {
    let db = crate::storage::Database::open()?;
    audit_packaging_from_db(&db.connection, project_id, channel_hint, draft)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(title: &str, headline: &str) -> PackagingAuditInput {
        PackagingAuditInput {
            title: title.to_owned(),
            thumbnail_headline: headline.to_owned(),
            badge: String::new(),
            max_thumbnail_words: DEFAULT_MAX_THUMBNAIL_WORDS,
            recent_titles: Vec::new(),
            recent_thumbnail_concepts: Vec::new(),
        }
    }

    fn codes(report: &PackagingAuditReport) -> Vec<&str> {
        report.findings.iter().map(|f| f.code.as_str()).collect()
    }
    #[test]
    fn packaging_audit_passes_clean_complementary_title_and_thumbnail() {
        let report = audit_packaging(&input("n8n vs Make vs Zapier : le test sur 10 000 taches", "10x MOINS CHER"));
        assert!(report.ok);
        assert_eq!(report.packaging_score, 100);
        assert!(report.findings.is_empty());
        assert_eq!(report.title_thumbnail_overlap_pct, 0);
    }

    #[test]
    fn packaging_audit_flags_word_overflow_mobile_truncation_and_title_thumbnail_duplicate() {
        // 8 mots de miniature pour un plafond de 4 : au-delà de la tolérance de 2.
        let report = audit_packaging(&input(
            "Pourquoi cette automatisation ruine votre budget marketing en 2026 pour toutes les PME",
            "budget marketing ruine automatisation PME toutes ici maintenant",
        ));
        let found = codes(&report);
        assert!(found.contains(&"TITLE_TRUNCATED_ON_MOBILE"), "{found:?}");
        assert!(found.contains(&"THUMBNAIL_TOO_MANY_WORDS"), "{found:?}");
        assert!(found.contains(&"TITLE_THUMBNAIL_DUPLICATE"), "{found:?}");
        assert!(!report.ok);
        assert!(report.packaging_score < 70);
    }

    #[test]
    fn packaging_audit_detects_channel_title_repetition_and_repeated_opening() {
        let mut recent = input("Comment automatiser TikTok avec Make en 2026", "");
        recent.recent_titles = vec!["Comment automatiser TikTok avec Make en 2025".to_owned()];
        let report = audit_packaging(&recent);
        let found = codes(&report);
        assert!(found.contains(&"CHANNEL_TITLE_REPETITION"), "{found:?}");
        assert!(found.contains(&"REPEATED_TITLE_OPENING_PATTERN"), "{found:?}");
        assert!(report.max_recent_title_similarity_pct >= 65);
        assert!(report.ok, "deux avertissements restent publiables : {report:?}");
    }
}
