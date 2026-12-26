//! Adaptateur YouTube Reporting API v1 (Lot C2b — Impressions miniatures & CTR).
//!
//! Le job `channel_reach_basic_a1` se crée une fois par chaîne. Google livre ensuite un
//! fichier par jour, 24 à 48 h plus tard, plus les 30 jours précédant la création du job.

use super::{
    AnalyticsError, AnalyticsResult,
    google_api::{GoogleApi, ensure_google_host},
    now_ms,
    store::{ChannelAnalyticsStore, ReportingJobRecord},
};
use serde_json::{Value, json};
use url::Url;

pub const YOUTUBE_REPORTING_JOBS_URL: &str = "https://youtubereporting.googleapis.com/v1/jobs";
pub const REACH_BASIC_REPORT_TYPE: &str = "channel_reach_basic_a1";
/// 60 jours conservés par Google, corrections comprises, tiennent largement dans ces pages.
const MAX_REPORT_PAGES: usize = 20;

/// Une ligne du rapport : une vidéo, un jour. Le CTR garde l’échelle du fichier.
#[derive(Clone, Debug, PartialEq)]
pub struct ReachMetricRow {
    pub day: String,
    pub external_channel_id: String,
    /// Vide pour une vidéo supprimée : Google garde la ligne pour que le total de la chaîne reste juste.
    pub external_video_id: String,
    pub impressions: u64,
    pub ctr_raw: f64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReportFile {
    pub report_id: String,
    pub download_url: String,
    pub start_time: String,
    pub create_time: String,
}

pub struct YouTubeReportingV1Client {
    api: GoogleApi,
    access_token: String,
}

impl YouTubeReportingV1Client {
    pub fn new(access_token: impl Into<String>) -> AnalyticsResult<Self> {
        Ok(Self {
            api: GoogleApi::new("YouTube Reporting API")?,
            access_token: access_token.into(),
        })
    }

    /// Réutilise le job connu ici ou chez Google, sinon le crée. Le booléen dit s’il est nouveau.
    pub fn ensure_reach_job(
        &self,
        store: &ChannelAnalyticsStore,
        channel_id: &str,
    ) -> AnalyticsResult<(ReportingJobRecord, bool)> {
        if let Some(existing) = store.get_reporting_job(channel_id, REACH_BASIC_REPORT_TYPE)? {
            return Ok((existing, false));
        }
        let jobs = parse_url(YOUTUBE_REPORTING_JOBS_URL)?;
        let remote = parse_existing_job_id(
            &self.api.get(&jobs, &self.access_token)?,
            REACH_BASIC_REPORT_TYPE,
        )?;
        let created = remote.is_none();
        let job_id = match remote {
            Some(id) => id,
            None => {
                let body = self.api.post_json(
                    &jobs,
                    &self.access_token,
                    &json!({ "reportTypeId": REACH_BASIC_REPORT_TYPE, "name": "Track Content" }),
                )?;
                text(&parse_json(&body)?, "id")
                    .ok_or_else(|| AnalyticsError::new("missing_job_id", "Google n’a renvoyé aucun identifiant de job."))?
            }
        };
        let record = ReportingJobRecord {
            channel_id: channel_id.to_owned(),
            report_type_id: REACH_BASIC_REPORT_TYPE.to_owned(),
            job_id,
            last_synced_at_ms: None,
            created_at_ms: now_ms(),
        };
        store.upsert_reporting_job(&record)?;
        Ok((record, created))
    }

    /// Tous les rapports disponibles, du plus ancien au plus récent.
    pub fn list_reports(&self, job_id: &str) -> AnalyticsResult<Vec<ReportFile>> {
        let mut reports = Vec::new();
        let mut page_token: Option<String> = None;
        for _ in 0..MAX_REPORT_PAGES {
            let mut url = parse_url(YOUTUBE_REPORTING_JOBS_URL)?;
            url.path_segments_mut()
                .map_err(|()| AnalyticsError::new("invalid_url", "Adresse YouTube Reporting invalide."))?
                .extend([job_id, "reports"]);
            if let Some(token) = &page_token {
                url.query_pairs_mut().append_pair("pageToken", token);
            }
            let (page, next) = parse_reports_list(&self.api.get(&url, &self.access_token)?)?;
            reports.extend(page);
            page_token = next;
            if page_token.is_none() {
                break;
            }
        }
        reports.sort_by(|a, b| a.create_time.cmp(&b.create_time));
        Ok(reports)
    }

    pub fn download_report_csv(&self, report: &ReportFile) -> AnalyticsResult<String> {
        self.api.get(&parse_url(&report.download_url)?, &self.access_token)
    }
}

pub fn parse_existing_job_id(body: &str, report_type_id: &str) -> AnalyticsResult<Option<String>> {
    Ok(parse_json(body)?
        .get("jobs")
        .and_then(Value::as_array)
        .and_then(|jobs| {
            jobs.iter()
                .find(|job| text(job, "reportTypeId").as_deref() == Some(report_type_id))
        })
        .and_then(|job| text(job, "id")))
}

/// Rapports d’une page et jeton de la suivante.
pub fn parse_reports_list(body: &str) -> AnalyticsResult<(Vec<ReportFile>, Option<String>)> {
    let payload = parse_json(body)?;
    let reports = payload
        .get("reports")
        .and_then(Value::as_array)
        .map(|reports| {
            reports
                .iter()
                .filter_map(|item| {
                    Some(ReportFile {
                        report_id: text(item, "id")?,
                        download_url: text(item, "downloadUrl")?,
                        start_time: text(item, "startTime")?,
                        create_time: text(item, "createTime")?,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok((reports, text(&payload, "nextPageToken")))
}

/// Lit un fichier `channel_reach_basic_a1`. Un fichier réduit à son en-tête est un jour sans impression.
pub fn parse_reach_basic_csv(csv_text: &str) -> AnalyticsResult<Vec<ReachMetricRow>> {
    let mut lines = csv_text
        .trim_start_matches('\u{FEFF}')
        .lines()
        .filter(|line| !line.trim().is_empty());
    let headers: Vec<&str> = lines.next().unwrap_or_default().split(',').map(str::trim).collect();
    let column = |name: &str| headers.iter().position(|header| header.eq_ignore_ascii_case(name));
    let (Some(day), Some(channel), Some(video), Some(impressions), Some(ctr)) = (
        column("date"),
        column("channel_id"),
        column("video_id"),
        column("video_thumbnail_impressions"),
        column("video_thumbnail_impressions_ctr"),
    ) else {
        return Err(AnalyticsError::new(
            "invalid_reach_csv",
            format!("Rapport channel_reach_basic_a1 inattendu. Colonnes reçues : {}.", headers.join(", ")),
        ));
    };
    lines
        .map(|line| {
            let cells: Vec<&str> = line.split(',').map(str::trim).collect();
            let cell = |index: usize| cells.get(index).copied().unwrap_or_default();
            reach_row(cell(day), cell(channel), cell(video), cell(impressions), cell(ctr)).ok_or_else(|| {
                AnalyticsError::new(
                    "invalid_reach_csv",
                    format!("Ligne illisible dans un rapport de portée YouTube : {line}"),
                )
            })
        })
        .collect()
}

/// `None` : ligne illisible. La compter comme zéro fausserait le total.
fn reach_row(day: &str, channel: &str, video: &str, impressions: &str, ctr: &str) -> Option<ReachMetricRow> {
    let digits: String = day.chars().filter(char::is_ascii_digit).collect();
    if digits.len() != 8 {
        return None;
    }
    Some(ReachMetricRow {
        day: format!("{}-{}-{}", &digits[..4], &digits[4..6], &digits[6..]),
        external_channel_id: channel.to_owned(),
        external_video_id: video.to_owned(),
        impressions: impressions.parse().ok()?,
        // Sans impression, le fichier peut laisser le CTR vide.
        ctr_raw: if ctr.is_empty() { 0.0 } else { ctr.parse().ok().filter(|value: &f64| value.is_finite())? },
    })
}

fn parse_url(raw: &str) -> AnalyticsResult<Url> {
    let url = Url::parse(raw)
        .map_err(|error| AnalyticsError::new("invalid_url", format!("Adresse YouTube Reporting invalide : {error}")))?;
    ensure_google_host(&url)?;
    Ok(url)
}

fn parse_json(body: &str) -> AnalyticsResult<Value> {
    serde_json::from_str(body).map_err(|error| {
        AnalyticsError::new("invalid_json", format!("Réponse YouTube Reporting illisible : {error}"))
    })
}

fn text(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_of_reports_keeps_its_continuation() {
        let (reports, next) = parse_reports_list(
            r#"{"reports":[
                {"id":"r1","jobId":"j","startTime":"2026-12-24T08:00:00Z","endTime":"2026-12-25T08:00:00Z",
                 "createTime":"2026-12-26T09:00:00Z","downloadUrl":"https://youtubereporting.googleapis.com/v1/media/x"},
                {"id":"sans-adresse"}],"nextPageToken":"suite"}"#,
        )
        .unwrap();
        assert_eq!(reports.len(), 1);
        assert_eq!(reports[0].report_id, "r1");
        assert_eq!(next.as_deref(), Some("suite"));
        assert_eq!(parse_reports_list("{}").unwrap(), (Vec::new(), None));
    }

    #[test]
    fn an_existing_job_is_found_by_its_type() {
        let body = r#"{"jobs":[{"id":"a","reportTypeId":"channel_basic_a3"},{"id":"b","reportTypeId":"channel_reach_basic_a1"}]}"#;
        assert_eq!(parse_existing_job_id(body, REACH_BASIC_REPORT_TYPE).unwrap().as_deref(), Some("b"));
        assert_eq!(parse_existing_job_id("{}", REACH_BASIC_REPORT_TYPE).unwrap(), None);
    }

    #[test]
    fn an_unreadable_line_is_reported_instead_of_counted_as_zero() {
        let header = "date,channel_id,video_id,video_thumbnail_impressions,video_thumbnail_impressions_ctr\n";
        assert!(parse_reach_basic_csv(header).unwrap().is_empty());
        let rows = parse_reach_basic_csv(&format!("{header}20261224,UC1,abc12345678,1000,0.05\n")).unwrap();
        assert_eq!(rows[0].day, "2026-12-24");
        assert_eq!((rows[0].impressions, rows[0].ctr_raw), (1_000, 0.05));
        for bad in ["20261224,UC1,abc12345678,beaucoup,0.05", "hier,UC1,abc12345678,1000,0.05", "20261224,UC1", "20261224,UC1,,,"] {
            assert_eq!(parse_reach_basic_csv(&format!("{header}{bad}\n")).unwrap_err().code, "invalid_reach_csv");
        }
        assert_eq!(parse_reach_basic_csv("date,video_id\n").unwrap_err().code, "invalid_reach_csv");
    }
}
