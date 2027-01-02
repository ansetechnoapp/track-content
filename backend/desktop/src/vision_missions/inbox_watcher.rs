//! Guetteur ciblé `_vision_inbox` (Lot V3b) :
//! - Actif uniquement lorsqu'au moins une mission `in_chat` / `ready_chat` / `partial` attend ;
//! - Ne lance JAMAIS de synchronisation 3-voies complète ;
//! - API Drive v3 avec bascule automatique sur Drive Desktop dès qu'une session OAuth expire ;
//! - Double passe de stabilité (taille + date) côté Drive Desktop ;
//! - Vérification SHA-256 côté API v3 ;
//! - Absorption `.json` + `.zip` bornée ;
//! - Un fichier n'est inscrit au journal qu'une fois son JSON lisible : un fichier encore en
//!   cours d'écriture est relu, puis classé `malformed` après 5 essais.

use super::contract::{MissionState, VisionReportPartPayload};
use super::inbox_zip::extract_json_entries_from_zip;
use super::runner::apply_accepted_report;
use super::store::VisionMissionStore;
use super::{VisionError, VisionResult, sha256_hex};
use crate::google_drive::backend::{DriveSyncBackend, InboxEntry};
use crate::google_drive::desktop_folder::DesktopFolderBackend;
use crate::google_drive::{DriveBackendKind, GoogleDriveConfig, load_config, oauth};
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use url::Url;

pub const VISION_INBOX_FOLDER: &str = "_vision_inbox";
const DRIVE_API_BASE: &str = "https://www.googleapis.com/drive/v3";
const DEFAULT_ROOT_FOLDER: &str = "TrackContent";
const FOLDER_MIME: &str = "application/vnd.google-apps.folder";
const MAX_MALFORMED_ATTEMPTS: u32 = 5;

#[derive(Clone, Debug, Default)]
pub struct InboxStabilityTracker {
    /// Clé = entry_id -> (size_bytes, modified_ms, consecutive_stable_hits, parse_failures)
    seen: HashMap<String, (u64, i64, u32, u32)>,
}

impl InboxStabilityTracker {
    pub fn observe(&mut self, entry: &InboxEntry, require_two_passes: bool) -> bool {
        let state = self
            .seen
            .entry(entry.id.clone())
            .or_insert((entry.size_bytes, entry.modified_ms, 0, 0));
        if state.0 == entry.size_bytes && state.1 == entry.modified_ms {
            state.2 = state.2.saturating_add(1);
        } else {
            state.0 = entry.size_bytes;
            state.1 = entry.modified_ms;
            state.2 = 1;
            // Le fichier a changé : ses anciens échecs de lecture ne comptent plus.
            state.3 = 0;
        }
        !require_two_passes || state.2 >= 2
    }

    pub fn record_parse_failure(&mut self, entry_id: &str) -> u32 {
        let state = self
            .seen
            .entry(entry_id.to_owned())
            .or_insert((0, 0, 0, 0));
        state.3 = state.3.saturating_add(1);
        state.3
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InboxPollReport {
    pub skipped_no_waiting_missions: bool,
    pub backend_used: String,
    pub used_desktop_fallback: bool,
    pub fallback_reason: Option<String>,
    pub drive_disconnected: bool,
    pub entries_scanned: usize,
    /// Fichiers vus pour la première fois : ils seront lus au passage suivant s'ils n'ont pas bougé.
    #[serde(default)]
    pub pending_stability: usize,
    pub reports_ingested: usize,
    /// Missions dont au moins une tranche vient d'arriver.
    #[serde(default)]
    pub updated_mission_ids: Vec<String>,
    pub accepted_mission_ids: Vec<String>,
    pub malformed_files: Vec<String>,
    pub warnings: Vec<String>,
    #[serde(default)]
    pub notes: Vec<String>,
}

#[derive(Deserialize)]
struct DriveListResp {
    #[serde(default)]
    files: Vec<DriveMeta>,
}

#[derive(Deserialize)]
struct DriveMeta {
    id: String,
    name: String,
    #[serde(rename = "mimeType", default)]
    mime_type: String,
    #[serde(default)]
    size: Option<String>,
    #[serde(rename = "sha256Checksum", default)]
    sha256_checksum: Option<String>,
    #[serde(rename = "modifiedTime", default)]
    modified_time: Option<String>,
}

fn api_v3_list_inbox(config: &GoogleDriveConfig) -> Result<(Vec<InboxEntry>, Client, String), String> {
    if config.api_v3_client_id.trim().is_empty() {
        return Err("OAuth Client ID absent.".to_owned());
    }
    let client = Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| format!("Client HTTP Drive impossible : {e}"))?;
    let client_secret = oauth::load_client_secret()?;
    let token = oauth::ensure_valid_access_token(
        &client,
        oauth::GOOGLE_TOKEN_ENDPOINT,
        &config.api_v3_client_id,
        client_secret.as_deref(),
    )?;

    let root_id = if !config.api_v3_root_folder_id.trim().is_empty() {
        config.api_v3_root_folder_id.trim().to_owned()
    } else {
        match find_drive_folder(&client, &token, "root", DEFAULT_ROOT_FOLDER)? {
            Some(id) => id,
            None => return Ok((Vec::new(), client, token)),
        }
    };
    let Some(inbox_id) = find_drive_folder(&client, &token, &root_id, VISION_INBOX_FOLDER)? else {
        return Ok((Vec::new(), client, token));
    };

    let mut url = Url::parse(&format!("{DRIVE_API_BASE}/files"))
        .map_err(|e| format!("URL Drive invalide : {e}"))?;
    url.query_pairs_mut()
        .append_pair("q", &format!("'{inbox_id}' in parents and trashed = false"))
        .append_pair("fields", "files(id,name,mimeType,size,sha256Checksum,modifiedTime)")
        .append_pair("pageSize", "100");
    let resp = client
        .get(url)
        .bearer_auth(&token)
        .send()
        .map_err(|e| format!("Listage `_vision_inbox` API v3 échoué : {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("API Drive v3 HTTP {}", resp.status().as_u16()));
    }
    let parsed: DriveListResp = resp
        .json()
        .map_err(|e| format!("JSON Drive `_vision_inbox` invalide : {e}"))?;

    let mut out = Vec::new();
    for item in parsed.files {
        if item.mime_type == FOLDER_MIME {
            continue;
        }
        let lower = item.name.to_ascii_lowercase();
        if !lower.ends_with(".json") && !lower.ends_with(".zip") {
            continue;
        }
        let modified_ms = item
            .modified_time
            .as_deref()
            .and_then(|raw| {
                time::OffsetDateTime::parse(raw, &time::format_description::well_known::Rfc3339)
                    .ok()
                    .map(|dt| (dt.unix_timestamp_nanos() / 1_000_000) as i64)
            })
            .unwrap_or(0);
        out.push(InboxEntry {
            id: item.id,
            name: item.name,
            size_bytes: item.size.as_deref().and_then(|s| s.parse().ok()).unwrap_or(0),
            sha256: item.sha256_checksum.map(|s| s.to_ascii_lowercase()),
            modified_ms,
        });
    }
    Ok((out, client, token))
}

fn find_drive_folder(
    client: &Client,
    token: &str,
    parent_id: &str,
    name: &str,
) -> Result<Option<String>, String> {
    let mut url = Url::parse(&format!("{DRIVE_API_BASE}/files"))
        .map_err(|e| format!("URL Drive invalide : {e}"))?;
    let q = format!(
        "name = '{name}' and '{parent_id}' in parents and mimeType = '{FOLDER_MIME}' and trashed = false"
    );
    url.query_pairs_mut()
        .append_pair("q", &q)
        .append_pair("fields", "files(id,name)")
        .append_pair("pageSize", "5");
    let resp = client
        .get(url)
        .bearer_auth(token)
        .send()
        .map_err(|e| format!("Recherche dossier `{name}` échouée : {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Recherche dossier `{name}` HTTP {}", resp.status().as_u16()));
    }
    let parsed: DriveListResp = resp
        .json()
        .map_err(|e| format!("JSON dossier Drive invalide : {e}"))?;
    Ok(parsed.files.into_iter().next().map(|f| f.id))
}

fn api_v3_read_inbox(client: &Client, token: &str, file_id: &str) -> Result<Vec<u8>, String> {
    let url = format!("{DRIVE_API_BASE}/files/{file_id}?alt=media");
    let resp = client
        .get(&url)
        .bearer_auth(token)
        .send()
        .map_err(|e| format!("Téléchargement `{file_id}` échoué : {e}"))?;
    if !resp.status().is_success() {
        return Err(format!(
            "Téléchargement `{file_id}` HTTP {}",
            resp.status().as_u16()
        ));
    }
    resp.bytes()
        .map(|b| b.to_vec())
        .map_err(|e| format!("Lecture octets `{file_id}` échouée : {e}"))
}

/// Vérification demandée à la main. Drive Desktop exige deux passages identiques : ils sont faits
/// ici à la suite, sinon un clic isolé ne lirait jamais rien.
pub fn check_vision_inbox_now(
    store: &mut VisionMissionStore,
    output_dir: Option<&Path>,
    force_even_if_idle: bool,
) -> VisionResult<InboxPollReport> {
    let mut tracker = InboxStabilityTracker::default();
    let first = poll_vision_inbox_once(store, &mut tracker, output_dir, force_even_if_idle)?;
    if first.pending_stability == 0 {
        return Ok(first);
    }
    std::thread::sleep(Duration::from_millis(1_500));
    poll_vision_inbox_once(store, &mut tracker, output_dir, force_even_if_idle)
}

/// Suite automatique des rapports complets, selon `vision_policy_v1`,
/// suivie de la purge automatique des binaires lourds `_vision_outbox/<projectId>/`.
fn continue_accepted_missions(store: &mut VisionMissionStore, report: &mut InboxPollReport) {
    let mut purged_projects = std::collections::BTreeSet::new();
    for id in report.accepted_mission_ids.clone() {
        if let Ok(Some(mission)) = store.get_mission(&id)
            && !mission.project_id.trim().is_empty()
            && purged_projects.insert(mission.project_id.clone())
        {
            match super::outbox::purge_project_outbox_binaries(store, &mission.project_id) {
                Ok(purge) if purge.freed_bytes > 0 => {
                    report.notes.push(format!(
                        "Binaires `_vision_outbox/{}` purgés automatiquement ({} o libérés).",
                        mission.project_id, purge.freed_bytes
                    ));
                }
                Ok(_) => {}
                Err(error) => report.warnings.push(format!(
                    "Purge auto `_vision_outbox/{}` ignorée : {}",
                    mission.project_id, error.message
                )),
            }
        }
        match apply_accepted_report(store, &id, false) {
            Ok(outcome) => report.notes.extend(outcome.notes),
            Err(error) => report.warnings.push(format!("Suite de `{id}` : {}", error.message)),
        }
    }
}

/// Exécute un cycle de scrutation ciblé de `_vision_inbox` (API v3 avec repli auto Drive Desktop).
pub fn poll_vision_inbox_once(
    store: &mut VisionMissionStore,
    tracker: &mut InboxStabilityTracker,
    output_dir: Option<&Path>,
    force_even_if_idle: bool,
) -> VisionResult<InboxPollReport> {
    let mut report = InboxPollReport::default();
    let waiting = store.list_missions(None, None, None)?;
    let has_waiting = waiting.iter().any(|m| {
        matches!(
            m.state,
            MissionState::InChat
                | MissionState::ReadyChat
                | MissionState::Partial
                | MissionState::Rejected
        )
    });
    if !has_waiting && !force_even_if_idle {
        report.skipped_no_waiting_missions = true;
        return Ok(report);
    }

    let config = load_config(&store.database)
        .map_err(|e| VisionError::new("drive_config_error", e))?;

    let mut api_client_pair: Option<(Client, String)> = None;
    let mut desktop_backend: Option<DesktopFolderBackend> = None;
    let mut require_two_passes = false;

    let entries: Vec<InboxEntry> = match config.backend {
        DriveBackendKind::ApiV3 => match api_v3_list_inbox(&config) {
            Ok((list, client, token)) => {
                report.backend_used = "api_v3".to_owned();
                api_client_pair = Some((client, token));
                list
            }
            Err(api_err) => {
                if !config.desktop_root_path.trim().is_empty()
                    && let Ok(desktop) = DesktopFolderBackend::new(&config.desktop_root_path)
                    && let Ok(list) = desktop.list_inbox(VISION_INBOX_FOLDER)
                {
                    report.backend_used = "desktop_folder".to_owned();
                    report.used_desktop_fallback = true;
                    report.fallback_reason = Some(format!(
                        "Session API v3 indisponible ({api_err}) : bascule automatique sur Drive Desktop."
                    ));
                    desktop_backend = Some(desktop);
                    require_two_passes = true;
                    list
                } else {
                    report.drive_disconnected = true;
                    report.warnings.push(format!(
                        "Drive déconnecté (API v3: {api_err} ; Drive Desktop indisponible)."
                    ));
                    return Ok(report);
                }
            }
        },
        DriveBackendKind::DesktopFolder => {
            match DesktopFolderBackend::new(&config.desktop_root_path)
                .and_then(|d| d.list_inbox(VISION_INBOX_FOLDER).map(|l| (d, l)))
            {
                Ok((desktop, list)) => {
                    report.backend_used = "desktop_folder".to_owned();
                    desktop_backend = Some(desktop);
                    require_two_passes = true;
                    list
                }
                Err(desktop_err) => match api_v3_list_inbox(&config) {
                    Ok((list, client, token)) => {
                        report.backend_used = "api_v3".to_owned();
                        report.used_desktop_fallback = true;
                        report.fallback_reason = Some(format!(
                            "Drive Desktop indisponible ({desktop_err}) : bascule sur API v3."
                        ));
                        api_client_pair = Some((client, token));
                        list
                    }
                    Err(api_err) => {
                        report.drive_disconnected = true;
                        report.warnings.push(format!(
                            "Drive déconnecté (Desktop: {desktop_err} ; API v3: {api_err})."
                        ));
                        return Ok(report);
                    }
                },
            }
        }
    };

    report.entries_scanned = entries.len();
    for entry in entries {
        if !tracker.observe(&entry, require_two_passes) {
            report.pending_stability += 1;
            continue;
        }
        if let Some(ref known_sha) = entry.sha256
            && store.inbox_file_is_settled(known_sha)?
        {
            continue;
        }
        let raw_bytes = if let Some((ref client, ref token)) = api_client_pair {
            match api_v3_read_inbox(client, token, &entry.id) {
                Ok(b) => b,
                Err(err) => {
                    report.warnings.push(format!("Lecture `{}` : {err}", entry.name));
                    continue;
                }
            }
        } else if let Some(ref desktop) = desktop_backend {
            match desktop.read_inbox(VISION_INBOX_FOLDER, &entry.id) {
                Ok(b) => b,
                Err(err) => {
                    report.warnings.push(format!("Lecture `{}` : {err}", entry.name));
                    continue;
                }
            }
        } else {
            continue;
        };

        let computed_sha = sha256_hex(&raw_bytes);
        if let Some(ref expected_sha) = entry.sha256
            && expected_sha.len() == 64
            && *expected_sha != computed_sha
        {
            report.warnings.push(format!(
                "Empreinte SHA-256 divergente sur `{}` : reprise au passage suivant.",
                entry.name
            ));
            continue;
        }

        ingest_inbox_bytes(
            store,
            tracker,
            &entry.id,
            &entry.name,
            &raw_bytes,
            &computed_sha,
            output_dir,
            &mut report,
        )?;
    }
    continue_accepted_missions(store, &mut report);

    Ok(report)
}

/// Lit un rapport choisi à la main (dépôt de secours quand Drive est coupé), puis enchaîne.
pub fn ingest_dropped_file(
    store: &mut VisionMissionStore,
    file_name: &str,
    raw_bytes: &[u8],
    output_dir: Option<&Path>,
) -> VisionResult<InboxPollReport> {
    let mut report = InboxPollReport::default();
    ingest_inbox_bytes(
        store,
        &mut InboxStabilityTracker::default(),
        file_name,
        file_name,
        raw_bytes,
        &sha256_hex(raw_bytes),
        output_dir,
        &mut report,
    )?;
    continue_accepted_missions(store, &mut report);
    Ok(report)
}

/// Ce qu'un fichier contient : les tranches lisibles, et la raison de refus des autres.
struct ReadableReports {
    documents: Vec<(String, String)>,
    unreadable: Vec<String>,
}

fn read_reports(file_name: &str, raw_bytes: &[u8]) -> Result<ReadableReports, String> {
    let candidates: Vec<(String, String)> = if file_name.to_ascii_lowercase().ends_with(".zip") {
        extract_json_entries_from_zip(raw_bytes)?
            .into_iter()
            .map(|entry| (entry.label, entry.content))
            .collect()
    } else {
        let text = std::str::from_utf8(raw_bytes).map_err(|err| format!("UTF-8 invalide : {err}"))?;
        vec![(file_name.to_owned(), text.to_owned())]
    };
    let mut reports = ReadableReports {
        documents: Vec::new(),
        unreadable: Vec::new(),
    };
    for (label, content) in candidates {
        let json = strip_json_wrapping(&content);
        match serde_json::from_str::<VisionReportPartPayload>(json) {
            Ok(_) => reports.documents.push((label, json.to_owned())),
            Err(err) => reports.unreadable.push(format!("{label}: JSON incomplet ou invalide ({err})")),
        }
    }
    if reports.documents.is_empty() {
        return Err(if reports.unreadable.is_empty() {
            "aucun rapport JSON dans ce fichier".to_owned()
        } else {
            reports.unreadable.join(" ; ")
        });
    }
    Ok(reports)
}

/// Retire la marque d'ordre des octets et l'encadrement Markdown que les modèles ajoutent parfois.
pub(super) fn strip_json_wrapping(text: &str) -> &str {
    text.trim_start_matches('\u{feff}')
        .trim()
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim()
}

/// Ingère les octets bruts d'un fichier `.json` ou `.zip` (utilisé par le guetteur Drive
/// ET par le dépôt de secours lorsque Drive est coupé).
#[allow(clippy::too_many_arguments)]
pub fn ingest_inbox_bytes(
    store: &mut VisionMissionStore,
    tracker: &mut InboxStabilityTracker,
    entry_id: &str,
    file_name: &str,
    raw_bytes: &[u8],
    file_sha256: &str,
    output_dir: Option<&Path>,
    report: &mut InboxPollReport,
) -> VisionResult<()> {
    if store.inbox_file_is_settled(file_sha256)? {
        return Ok(());
    }
    let reports = match read_reports(file_name, raw_bytes) {
        Ok(reports) => reports,
        Err(err) => {
            let fails = tracker.record_parse_failure(entry_id);
            if fails >= MAX_MALFORMED_ATTEMPTS {
                store.settle_inbox_file(file_sha256, file_name, "", "malformed", &err)?;
                report.malformed_files.push(format!("{file_name}: {err}"));
            } else {
                report.warnings.push(format!(
                    "`{file_name}` illisible pour l'instant (essai {fails}/{MAX_MALFORMED_ATTEMPTS}) : {err}"
                ));
            }
            return Ok(());
        }
    };
    if !store.claim_inbox_file(file_sha256, file_name)? {
        return Ok(());
    }

    let mut problems = reports.unreadable;
    let mut mission_ids: Vec<String> = Vec::new();
    for (label, content) in &reports.documents {
        match store.ingest_report_part(content, output_dir) {
            Ok(outcome) => {
                report.reports_ingested += 1;
                let id = outcome.mission.mission_id;
                if outcome.mission.state == MissionState::Accepted
                    && !report.accepted_mission_ids.contains(&id)
                {
                    report.accepted_mission_ids.push(id.clone());
                }
                if !report.updated_mission_ids.contains(&id) {
                    report.updated_mission_ids.push(id.clone());
                }
                if !mission_ids.contains(&id) {
                    mission_ids.push(id);
                }
            }
            Err(err) if matches!(err.code, "database_error" | "io_error") => {
                // Panne passagère de notre côté : le fichier sera relu. Les tranches déjà
                // reçues peuvent l'être deux fois sans effet.
                store.release_inbox_claim(file_sha256)?;
                report.warnings.push(format!("{label}: {} (nouvel essai plus tard)", err.message));
                return Ok(());
            }
            Err(err) => problems.push(format!("{label}: {}", err.message)),
        }
    }
    let status = if mission_ids.is_empty() { "malformed" } else { "ingested" };
    store.settle_inbox_file(
        file_sha256,
        file_name,
        &mission_ids.join(","),
        status,
        &problems.join(" ; "),
    )?;
    report.malformed_files.extend(problems);
    Ok(())
}

/// État partagé du thread de veille `_vision_inbox` démarré par `UiBridgeServer`.
pub type SharedInboxTracker = Arc<Mutex<InboxStabilityTracker>>;
