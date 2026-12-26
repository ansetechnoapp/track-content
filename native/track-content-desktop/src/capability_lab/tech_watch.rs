use super::{
    LabError, LabResult, SoftwareGapRecord, database_error, now_ms, serialization_error,
    store::CapabilityLabStore,
};
use rusqlite::{OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::Duration;
use uuid::Uuid;

pub const TECH_WATCH_STATUSES: [&str; 4] = ["new", "promoted", "archived", "ignored"];

#[derive(Clone, Copy, Debug)]
pub struct TechWatchRepoSpec {
    pub repo: &'static str,
    pub default_layer: &'static str,
    pub focus: &'static str,
}

pub const TECH_WATCH_DEFAULT_REPOS: [TechWatchRepoSpec; 6] = [
    TechWatchRepoSpec {
        repo: "heygen-com/hyperframes",
        default_layer: "webgl",
        focus: "idées d'animations, audit DOM, blocs motion",
    },
    TechWatchRepoSpec {
        repo: "greensock/GSAP",
        default_layer: "webgl",
        focus: "primitives timeline et easing",
    },
    TechWatchRepoSpec {
        repo: "mrdoob/three.js",
        default_layer: "webgl",
        focus: "scènes 3D paramétriques",
    },
    TechWatchRepoSpec {
        repo: "FFmpeg/FFmpeg",
        default_layer: "rust",
        focus: "filtres, encodage et proxies",
    },
    TechWatchRepoSpec {
        repo: "Wan-Video/Wan2.2",
        default_layer: "cloud",
        focus: "génération vidéo IA open-weight (Apache-2.0)",
    },
    TechWatchRepoSpec {
        repo: "Lightricks/LTX-Video",
        default_layer: "cloud",
        focus: "génération vidéo IA I2V/first-end frame (LTX)",
    },
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TechWatchRecord {
    pub watch_id: String,
    pub source_repo: String,
    pub release_tag: String,
    pub title: String,
    pub published_at: String,
    pub release_url: String,
    pub summary: String,
    pub highlights: Vec<String>,
    pub status: String,
    pub promoted_gap_id: Option<String>,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TechWatchCheckReport {
    pub checked_repos: Vec<String>,
    pub new_count: usize,
    pub skipped_existing_count: usize,
    pub errors: Vec<String>,
    pub items: Vec<TechWatchRecord>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParsedGithubRelease {
    pub source_repo: String,
    pub release_tag: String,
    pub title: String,
    pub published_at: String,
    pub release_url: String,
    pub summary: String,
    pub highlights: Vec<String>,
}

fn layer_for_repo(repo: &str) -> &'static str {
    TECH_WATCH_DEFAULT_REPOS
        .iter()
        .find(|spec| spec.repo.eq_ignore_ascii_case(repo))
        .map(|spec| spec.default_layer)
        .unwrap_or("workflow")
}

fn clean_summary(raw: &str, max_chars: usize) -> String {
    let collapsed = raw
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("<!--"))
        .collect::<Vec<_>>()
        .join(" ");
    let mut chars = collapsed.chars();
    let mut out: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() && max_chars > 0 {
        out.pop();
        out.push('…');
    }
    out
}

fn extract_highlights(raw: &str, max_items: usize) -> Vec<String> {
    let mut items = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        let bullet = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
            .or_else(|| trimmed.strip_prefix("• "));
        if let Some(text) = bullet {
            let cleaned = text.trim();
            if !cleaned.is_empty() {
                let short: String = cleaned.chars().take(160).collect();
                items.push(short);
                if items.len() >= max_items {
                    break;
                }
            }
        }
    }
    items
}

pub fn parse_github_release_json(repo: &str, body: &Value) -> LabResult<ParsedGithubRelease> {
    let tag_name = body
        .get("tag_name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            LabError::new(
                "invalid_release_payload",
                format!("Réponse release GitHub invalide pour {repo} : tag_name manquant."),
            )
        })?;
    let title = body
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(tag_name)
        .to_owned();
    let published_at = body
        .get("published_at")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_owned();
    let release_url = body
        .get("html_url")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_owned();
    let raw_body = body.get("body").and_then(Value::as_str).unwrap_or_default();
    let summary = clean_summary(raw_body, 500);
    let highlights = extract_highlights(raw_body, 5);
    Ok(ParsedGithubRelease {
        source_repo: repo.trim().to_owned(),
        release_tag: tag_name.to_owned(),
        title,
        published_at,
        release_url,
        summary,
        highlights,
    })
}

fn validate_status(status: &str) -> LabResult<&'static str> {
    let trimmed = status.trim();
    TECH_WATCH_STATUSES
        .iter()
        .copied()
        .find(|candidate| *candidate == trimmed)
        .ok_or_else(|| {
            LabError::new(
                "invalid_tech_watch_status",
                format!("Statut de veille invalide : {trimmed}"),
            )
        })
}

const TECH_WATCH_COLUMNS: &str = "watch_id,source_repo,release_tag,title,published_at,\
    release_url,summary,highlights_json,status,promoted_gap_id,created_at_ms,updated_at_ms";

fn record_from_row(row: &Row<'_>) -> rusqlite::Result<TechWatchRecord> {
    let highlights_json: String = row.get(7)?;
    let highlights: Vec<String> = serde_json::from_str(&highlights_json).unwrap_or_default();
    Ok(TechWatchRecord {
        watch_id: row.get(0)?,
        source_repo: row.get(1)?,
        release_tag: row.get(2)?,
        title: row.get(3)?,
        published_at: row.get(4)?,
        release_url: row.get(5)?,
        summary: row.get(6)?,
        highlights,
        status: row.get(8)?,
        promoted_gap_id: row.get(9)?,
        created_at_ms: row.get(10)?,
        updated_at_ms: row.get(11)?,
    })
}

impl CapabilityLabStore {
    pub fn count_new_tech_watch(&self) -> LabResult<usize> {
        let value: i64 = self
            .database
            .connection
            .query_row(
                "SELECT COUNT(*) FROM capability_tech_watch WHERE status='new'",
                [],
                |row| row.get(0),
            )
            .map_err(database_error)?;
        usize::try_from(value).map_err(database_error)
    }

    pub fn list_tech_watch(&self, status_filter: Option<&str>) -> LabResult<Vec<TechWatchRecord>> {
        let filter = status_filter
            .map(str::trim)
            .filter(|v| !v.is_empty() && *v != "all");
        let (sql, bind_status) = match filter {
            Some(status) => {
                let valid = validate_status(status)?;
                (
                    format!(
                        "SELECT {TECH_WATCH_COLUMNS} FROM capability_tech_watch \
                         WHERE status=?1 ORDER BY updated_at_ms DESC, watch_id"
                    ),
                    Some(valid),
                )
            }
            None => (
                format!(
                    "SELECT {TECH_WATCH_COLUMNS} FROM capability_tech_watch \
                     ORDER BY updated_at_ms DESC, watch_id"
                ),
                None,
            ),
        };
        let mut stmt = self
            .database
            .connection
            .prepare(&sql)
            .map_err(database_error)?;
        let rows = match bind_status {
            Some(status) => stmt
                .query_map(params![status], record_from_row)
                .map_err(database_error)?
                .map(|r| r.map_err(database_error))
                .collect::<LabResult<Vec<_>>>()?,
            None => stmt
                .query_map([], record_from_row)
                .map_err(database_error)?
                .map(|r| r.map_err(database_error))
                .collect::<LabResult<Vec<_>>>()?,
        };
        Ok(rows)
    }

    pub fn get_tech_watch(&self, watch_id: &str) -> LabResult<TechWatchRecord> {
        let sql = format!(
            "SELECT {TECH_WATCH_COLUMNS} FROM capability_tech_watch WHERE watch_id=?1"
        );
        self.database
            .connection
            .query_row(&sql, params![watch_id.trim()], record_from_row)
            .optional()
            .map_err(database_error)?
            .ok_or_else(|| {
                LabError::new("tech_watch_not_found", "Fiche de veille introuvable.")
            })
    }

    /// Insère une release uniquement si `(source_repo, release_tag)` n'existe pas encore.
    /// Ne réécrit jamais une release déjà vue (`new`, `promoted`, `archived`, `ignored`).
    pub fn upsert_discovered_release(
        &mut self,
        parsed: &ParsedGithubRelease,
    ) -> LabResult<Option<TechWatchRecord>> {
        let existing: Option<String> = self
            .database
            .connection
            .query_row(
                "SELECT watch_id FROM capability_tech_watch WHERE source_repo=?1 AND release_tag=?2",
                params![parsed.source_repo, parsed.release_tag],
                |row| row.get(0),
            )
            .optional()
            .map_err(database_error)?;
        if existing.is_some() {
            return Ok(None);
        }

        let watch_id = format!("tw-{}", Uuid::new_v4().simple());
        let now = now_ms();
        let highlights_json =
            serde_json::to_string(&parsed.highlights).map_err(serialization_error)?;
        self.database
            .connection
            .execute(
                "INSERT INTO capability_tech_watch (
                    watch_id, source_repo, release_tag, title, published_at,
                    release_url, summary, highlights_json, status, promoted_gap_id,
                    created_at_ms, updated_at_ms
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'new', NULL, ?9, ?9)",
                params![
                    watch_id,
                    parsed.source_repo,
                    parsed.release_tag,
                    parsed.title,
                    parsed.published_at,
                    parsed.release_url,
                    parsed.summary,
                    highlights_json,
                    now
                ],
            )
            .map_err(database_error)?;
        Ok(Some(self.get_tech_watch(&watch_id)?))
    }

    pub fn check_tech_watch(&mut self, repo_filter: Option<&str>) -> LabResult<TechWatchCheckReport> {
        let targets: Vec<String> = match repo_filter.map(str::trim).filter(|v| !v.is_empty()) {
            Some(repo) => vec![repo.to_owned()],
            None => TECH_WATCH_DEFAULT_REPOS
                .iter()
                .map(|spec| spec.repo.to_owned())
                .collect(),
        };

        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(10))
            .user_agent("track-content-desktop")
            .build()
            .map_err(|err| LabError::new("http_client_error", err.to_string()))?;

        let mut report = TechWatchCheckReport {
            checked_repos: targets.clone(),
            new_count: 0,
            skipped_existing_count: 0,
            errors: Vec::new(),
            items: Vec::new(),
        };

        for repo in &targets {
            let url = format!("https://api.github.com/repos/{repo}/releases/latest");
            let resp = client
                .get(&url)
                .header("Accept", "application/vnd.github+json")
                .send();
            let resp = match resp {
                Ok(r) => r,
                Err(err) => {
                    report.errors.push(format!("{repo}: {err}"));
                    continue;
                }
            };
            if !resp.status().is_success() {
                report
                    .errors
                    .push(format!("{repo}: HTTP {}", resp.status().as_u16()));
                continue;
            }
            let body: Value = match resp.json() {
                Ok(v) => v,
                Err(err) => {
                    report.errors.push(format!("{repo}: JSON invalide ({err})"));
                    continue;
                }
            };
            let parsed = match parse_github_release_json(repo, &body) {
                Ok(p) => p,
                Err(err) => {
                    report.errors.push(format!("{repo}: {}", err.message));
                    continue;
                }
            };
            match self.upsert_discovered_release(&parsed)? {
                Some(item) => {
                    report.new_count += 1;
                    report.items.push(item);
                }
                None => {
                    report.skipped_existing_count += 1;
                }
            }
        }
        Ok(report)
    }

    pub fn update_tech_watch_status(
        &mut self,
        watch_id: &str,
        status: &str,
    ) -> LabResult<TechWatchRecord> {
        self.ensure_unlocked()?;
        let valid = validate_status(status)?;
        let _ = self.get_tech_watch(watch_id)?;
        let now = now_ms();
        self.database
            .connection
            .execute(
                "UPDATE capability_tech_watch SET status=?1, updated_at_ms=?2 WHERE watch_id=?3",
                params![valid, now, watch_id.trim()],
            )
            .map_err(database_error)?;
        self.get_tech_watch(watch_id)
    }

    pub fn promote_tech_watch_to_gap(
        &mut self,
        channel_id: Option<&str>,
        watch_id: &str,
    ) -> LabResult<(TechWatchRecord, SoftwareGapRecord)> {
        self.ensure_unlocked()?;
        let record = self.get_tech_watch(watch_id)?;
        if record.promoted_gap_id.is_some() {
            return Err(LabError::new(
                "already_promoted",
                "Cette fiche de veille a déjà été promue en manque logiciel.",
            ));
        }

        let bullets = if record.highlights.is_empty() {
            String::new()
        } else {
            format!(
                "\nPoints clés :\n{}",
                record
                    .highlights
                    .iter()
                    .map(|item| format!("- {item}"))
                    .collect::<Vec<_>>()
                    .join("\n")
            )
        };
        let proposed_solution = format!(
            "Évaluer et intégrer sélectivement la release {} {} dans Track Content.{}\nSource : {}",
            record.source_repo, record.release_tag, bullets, record.release_url
        );
        let gap_payload = json!({
            "title": format!("[Veille Tech] {} {} — {}", record.source_repo, record.release_tag, record.title),
            "layer": layer_for_repo(&record.source_repo),
            "severity": "medium",
            "evidence_path": record.release_url,
            "symptom": if record.summary.is_empty() {
                format!("Nouvelle release détectée : {} {}", record.source_repo, record.release_tag)
            } else {
                record.summary.clone()
            },
            "proposed_solution": proposed_solution,
        });
        let gap = self.create_gap(channel_id, &gap_payload)?;
        let now = now_ms();
        self.database
            .connection
            .execute(
                "UPDATE capability_tech_watch
                 SET status='promoted', promoted_gap_id=?1, updated_at_ms=?2
                 WHERE watch_id=?3",
                params![gap.gap_id, now, record.watch_id],
            )
            .map_err(database_error)?;
        let updated = self.get_tech_watch(&record.watch_id)?;
        Ok((updated, gap))
    }
}
