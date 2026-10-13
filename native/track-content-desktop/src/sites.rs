use crate::storage::{ArtifactRecord, Database, OperationRecord};
use crate::webview_host::{EmbeddedWebViewHost, Surface};
use eframe::egui;
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
#[cfg(windows)]
use wry::WebViewBuilderExtWindows;

#[path = "sites/agent_control.rs"]
mod agent_control;
#[cfg(test)]
#[path = "sites/dock_ui_tests.rs"]
mod dock_ui_tests;
#[path = "sites/favorites.rs"]
mod favorites;
use favorites::{FavoritesManager, FavoritesOutcome, normalize_navigation_url};
#[cfg(windows)]
#[path = "sites/flow_browser.rs"]
mod flow_browser;

const MAX_REQUEST_BYTES: u64 = 1024 * 1024;
const MAX_DOWNLOAD_BYTES: u64 = 1024 * 1024 * 1024;
const TOOL_ID: &str = "sites";
const KEYRING_SERVICE: &str = "TrackContentDesktop";

fn flow_media_controls_inline(flow_mode: bool, available_width: f32) -> bool {
    flow_mode && available_width >= 520.0
}

fn navigation_controls_enabled(navigation_locked: bool) -> bool {
    !navigation_locked
}

fn combine_secondary_error(primary: &str, context: &str, secondary: &str) -> String {
    format!("{primary} {context} : {secondary}")
}

fn cleanup_after_failure(primary: String, context: &str, cleanup: std::io::Result<()>) -> String {
    match cleanup {
        Ok(()) => primary,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => primary,
        Err(error) => combine_secondary_error(&primary, context, &error.to_string()),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SiteJobFailureCode {
    QuotaExhausted,
    CredentialInvalid,
    ProviderError,
    UnavailableAdapterNotVerified,
    DownloadInterrupted,
    DownloadFailed,
    GenerationFailed,
}

impl SiteJobFailureCode {
    const fn as_str(self) -> &'static str {
        match self {
            Self::QuotaExhausted => "quota_exhausted",
            Self::CredentialInvalid => "credential_invalid",
            Self::ProviderError => "provider_error",
            Self::UnavailableAdapterNotVerified => "unavailable_adapter_not_verified",
            Self::DownloadInterrupted => "download_interrupted",
            Self::DownloadFailed => "download_failed",
            Self::GenerationFailed => "generation_failed",
        }
    }

    fn from_error_message(error: &str) -> Self {
        let Some((prefix, _)) = error.split_once(':') else {
            return Self::GenerationFailed;
        };

        match prefix {
            "quota_exhausted" => Self::QuotaExhausted,
            "credential_invalid" => Self::CredentialInvalid,
            "provider_error" => Self::ProviderError,
            "unavailable_adapter_not_verified" => Self::UnavailableAdapterNotVerified,
            "download_interrupted" => Self::DownloadInterrupted,
            "download_failed" => Self::DownloadFailed,
            _ => Self::GenerationFailed,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Provider {
    pub id: &'static str,
    pub title: &'static str,
    pub url: &'static str,
    pub capabilities: &'static [&'static str],
}

pub const PROVIDERS: &[Provider] = &[
    Provider {
        id: "meta-ai",
        title: "Meta AI",
        url: "https://www.meta.ai/",
        capabilities: &["images.generate"],
    },
    Provider {
        id: "google-flow",
        title: "Google Flow",
        url: "https://flow.google.com/",
        capabilities: &["videos.generate"],
    },
    Provider {
        id: "google-vids",
        title: "Google Vids",
        url: "https://docs.google.com/videos/",
        capabilities: &["videos.prepare-export"],
    },
    Provider {
        id: "pexels",
        title: "Pexels",
        url: "https://www.pexels.com/videos/",
        capabilities: &["media.search", "media.download"],
    },
    Provider {
        id: "pixabay",
        title: "Pixabay",
        url: "https://pixabay.com/fr/",
        capabilities: &["media.search", "media.download"],
    },
];

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SiteRequest {
    pub schema_version: u32,
    pub request_id: String,
    pub project_id: String,
    pub provider: String,
    pub action: String,
    #[serde(default)]
    pub params: Value,
}

#[derive(Clone, Debug, Serialize)]
pub struct SiteJob {
    pub job_id: String,
    pub request_id: String,
    pub project_id: String,
    pub provider: String,
    pub action: String,
    pub status: String,
    pub status_message: String,
    pub failure_code: Option<String>,
    pub outputs: Option<Value>,
    pub submission_uncertain: bool,
    pub created_at_ms: i64,
    pub started_at_ms: Option<i64>,
    pub completed_at_ms: Option<i64>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SearchParams {
    media_type: String,
    query: String,
    #[serde(default)]
    per_page: Option<u8>,
    #[serde(default)]
    page: Option<u16>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DownloadParams {
    source_request_id: String,
    media_id: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PromptParams {
    prompt: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct BriefParams {
    brief: String,
}

#[derive(Clone, Debug)]
enum ValidatedAction {
    Search(SearchParams),
    Download(DownloadParams),
    Unsupported,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or_default()
}

pub fn chrome_browser_status() -> Value {
    #[cfg(windows)]
    {
        flow_browser::cdp_status()
    }
    #[cfg(not(windows))]
    {
        json!({"id":"chrome_sites","connection_status":"unsupported_platform","endpoint":Value::Null})
    }
}

pub fn catalog() -> Value {
    json!({
        "schema_version": 1,
        "module": {"id": "sites", "title": "Sites et médias", "historical_module_count": 18},
        "browser": {"embedded": true, "engine": "CEF Chrome style", "window_mode":"cef_set_as_child", "embedding_live_verified":false, "embedding_diagnostic":"browser cdp: chrome_sites.embedding.verified", "profile": "Track Content Desktop separate persistent CEF profile", "browser_extension_required": false, "browser_extensions":"chrome_runtime_support_unverified", "user_navigation": {"schemes": ["http", "https"], "host_restriction": "none", "page_automation": "cdp_in_media_mode"}, "media": {"selection":"click_multiple_displayed_media", "project_import":true,"site_download_capture":true,"zip_media_import":true,"live_verified":false}, "cdp_access": crate::browser_cdp::catalog(), "google_flow": {"manual_sign_in_mode":"no_cdp", "media_mode":"cdp", "google_sign_in_verified": false}, "favorites": {"initial_sites": ["meta-ai", "google-flow", "google-vids", "pexels", "pixabay"], "editable": true, "persistent": true}},
        "providers": PROVIDERS.iter().map(|provider| {
            let actions = provider.capabilities.iter().map(|action| {
                let ready = matches!((provider.id, *action),
                    ("pexels", "media.search" | "media.download") |
                    ("pixabay", "media.search" | "media.download"));
                json!({"id": action, "ready": ready, "status": if ready {"available_with_api_key"} else {"unavailable_adapter_not_verified"}})
            }).collect::<Vec<_>>();
            json!({"id": provider.id, "title": provider.title, "url": provider.url,
                   "authentication": match provider.id { "pexels" | "pixabay" => "windows_credential_manager_api_key", "google-flow" | "google-vids" => "user_google_sign_in_cef_manual_mode_live_unverified", _ => "user_sign_in_cef_component" },
                   "actions": actions})
        }).collect::<Vec<_>>(),
        "commands": ["browser cdp", "sites catalog", "sites runtime", "sites open <provider>", "sites preflight <request.json>", "sites submit <request.json>", "sites task <request_id>", "sites pause <request_id>", "sites resume <request_id>", "sites cancel <request_id>"],
        "request": {"schema_version": 1, "required": ["schema_version", "request_id", "project_id", "provider", "action", "params"]},
        "constraints": ["Sites JSON requests retain their verified media adapters. Native Sites uses the installed browser; media mode is controlled through CDP without an extension.", "Manual Google sign-in uses the same dedicated profile without CDP. Live sign-in, window placement and imports still require qualification.", "Direct selection imports displayed sources; use the site's own download for originals, blob media or segmented videos.", "Generation adapters remain unavailable until their signed-in workflows are verified.", "No quota purchase or paid tier is initiated."]
    })
}

#[cfg(windows)]
fn check_webview_runtime() -> Result<String, String> {
    wry::webview_version().map_err(|error| {
        format!("Runtime Microsoft Edge WebView2 absent ou indisponible : {error}. Installe le runtime séparément; Track Content ne le télécharge pas automatiquement.")
    })
}

#[cfg(not(windows))]
fn check_webview_runtime() -> Result<String, String> {
    Err(
        "La vue intégrée WebView2 n’est disponible que dans la cible Windows du logiciel."
            .to_owned(),
    )
}

pub fn runtime_status() -> Value {
    let mut status = match check_webview_runtime() {
        Ok(version) => {
            json!({"schema_version":1,"available":true,"version":version,"automatic_download":false})
        }
        Err(message) => {
            json!({"schema_version":1,"available":false,"message":message,"automatic_download":false})
        }
    };
    #[cfg(windows)]
    {
        status["sites_browser"] = flow_browser::runtime_status();
    }
    status
}

pub fn provider(provider_id: &str) -> Result<&'static Provider, String> {
    PROVIDERS
        .iter()
        .find(|provider| provider.id == provider_id)
        .ok_or_else(|| format!("Fournisseur Sites inconnu : {provider_id}."))
}

fn blocked_navigation_message(url: &str) -> String {
    format!("Navigation bloquée vers {url} : seules les adresses web HTTP et HTTPS sont acceptées.")
}

fn parse_request(path: &str) -> Result<SiteRequest, String> {
    let path = Path::new(path);
    let metadata = fs::metadata(path).map_err(|error| {
        format!(
            "Impossible de lire la demande Sites {} : {error}",
            path.display()
        )
    })?;
    if !metadata.is_file() || metadata.len() > MAX_REQUEST_BYTES {
        return Err(
            "La demande Sites doit être un fichier JSON standard de 1 Mio maximum.".to_owned(),
        );
    }
    let bytes =
        fs::read(path).map_err(|error| format!("Impossible de lire la demande Sites : {error}"))?;
    serde_json::from_slice(&bytes).map_err(|error| format!("Demande Sites JSON invalide : {error}"))
}

fn validate_id(value: &str, label: &str, max_chars: usize) -> Result<(), String> {
    let valid = !value.is_empty()
        && value.len() <= max_chars
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._:-".contains(&byte));
    if !valid {
        return Err(format!(
            "{label} doit contenir de 1 à {max_chars} caractères ASCII alphanumériques, point, tiret ou deux-points."
        ));
    }
    Ok(())
}

fn validate_action(request: &SiteRequest) -> Result<ValidatedAction, String> {
    if request.schema_version != 1 {
        return Err(format!(
            "schema_version Sites non pris en charge : {}.",
            request.schema_version
        ));
    }
    validate_id(&request.request_id, "request_id", 128)?;
    validate_id(&request.project_id, "project_id", 160)?;
    let provider = provider(&request.provider)?;
    if !provider.capabilities.contains(&request.action.as_str()) {
        return Err(format!(
            "L’action {} n’appartient pas au catalogue du fournisseur {}.",
            request.action, provider.id
        ));
    }
    match (request.provider.as_str(), request.action.as_str()) {
        ("pexels" | "pixabay", "media.search") => {
            let params: SearchParams = serde_json::from_value(request.params.clone())
                .map_err(|error| format!("Paramètres de recherche Sites invalides : {error}"))?;
            if !matches!(params.media_type.as_str(), "photos" | "videos") {
                return Err("media_type doit valoir photos ou videos.".to_owned());
            }
            if params.query.trim().is_empty()
                || params.query.len() > 200
                || params.query.chars().any(char::is_control)
            {
                return Err(
                    "query doit contenir de 1 à 200 caractères sans caractères de contrôle."
                        .to_owned(),
                );
            }
            if params
                .per_page
                .is_some_and(|count| !(1..=20).contains(&count))
            {
                return Err("per_page doit être compris entre 1 et 20.".to_owned());
            }
            if params.page.is_some_and(|page| !(1..=1000).contains(&page)) {
                return Err("page doit être comprise entre 1 et 1000.".to_owned());
            }
            Ok(ValidatedAction::Search(params))
        }
        ("pexels" | "pixabay", "media.download") => {
            let params: DownloadParams =
                serde_json::from_value(request.params.clone()).map_err(|error| {
                    format!("Paramètres de téléchargement Sites invalides : {error}")
                })?;
            validate_id(&params.source_request_id, "source_request_id", 128)?;
            validate_id(&params.media_id, "media_id", 80)?;
            Ok(ValidatedAction::Download(params))
        }
        ("meta-ai", "images.generate") => {
            let params: PromptParams = serde_json::from_value(request.params.clone())
                .map_err(|error| format!("Paramètres Meta AI invalides : {error}"))?;
            if params.prompt.trim().is_empty() || params.prompt.len() > 8_000 {
                return Err("prompt doit contenir de 1 à 8 000 caractères.".to_owned());
            }
            Ok(ValidatedAction::Unsupported)
        }
        ("google-flow", "videos.generate") => {
            let params: PromptParams = serde_json::from_value(request.params.clone())
                .map_err(|error| format!("Paramètres Flow invalides : {error}"))?;
            if params.prompt.trim().is_empty() || params.prompt.len() > 8_000 {
                return Err("prompt doit contenir de 1 à 8 000 caractères.".to_owned());
            }
            Ok(ValidatedAction::Unsupported)
        }
        ("google-vids", "videos.prepare-export") => {
            let params: BriefParams = serde_json::from_value(request.params.clone())
                .map_err(|error| format!("Paramètres Google Vids invalides : {error}"))?;
            if params.brief.trim().is_empty() || params.brief.len() > 12_000 {
                return Err("brief doit contenir de 1 à 12 000 caractères.".to_owned());
            }
            Ok(ValidatedAction::Unsupported)
        }
        _ => Err("La combinaison fournisseur/action n’est pas prise en charge.".to_owned()),
    }
}

#[cfg(windows)]
fn credential_entry(provider_id: &str) -> Result<keyring::Entry, String> {
    let account = match provider_id {
        "pexels" => "pexels-api-key",
        "pixabay" => "pixabay-api-key",
        _ => return Err("Ce fournisseur n’utilise pas de clé API.".to_owned()),
    };
    keyring::Entry::new(KEYRING_SERVICE, account).map_err(|error| {
        format!("Gestionnaire d’informations d’identification Windows indisponible : {error}")
    })
}

#[cfg(windows)]
fn load_api_key(provider_id: &str) -> Result<Option<String>, String> {
    match credential_entry(provider_id)?.get_password() {
        Ok(value) if !value.trim().is_empty() => Ok(Some(value)),
        Ok(_) => Ok(None),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => Err(format!(
            "Lecture de la clé API {provider_id} depuis le Gestionnaire d’informations d’identification Windows impossible : {error}"
        )),
    }
}

#[cfg(not(windows))]
fn load_api_key(_provider_id: &str) -> Result<Option<String>, String> {
    Err("Les clés API Sites sont stockées dans le Gestionnaire d’informations d’identification Windows; cette cible n’est pas Windows.".to_owned())
}

pub fn api_key_saved(provider_id: &str) -> Result<bool, String> {
    Ok(load_api_key(provider_id)?.is_some())
}

pub fn save_api_key(provider_id: &str, key: &str) -> Result<(), String> {
    if !matches!(provider_id, "pexels" | "pixabay") {
        return Err("Les clés API ne sont prises en charge que pour Pexels et Pixabay.".to_owned());
    }
    let key = key.trim();
    if key.len() < 8 || key.len() > 4096 || key.chars().any(char::is_control) {
        return Err("La clé API semble vide ou invalide.".to_owned());
    }
    #[cfg(windows)]
    {
        credential_entry(provider_id)?.set_password(key)
            .map_err(|error| format!("Enregistrement dans le Gestionnaire d’informations d’identification Windows impossible : {error}"))
    }
    #[cfg(not(windows))]
    {
        let _ = key;
        Err("L’enregistrement des clés Sites requiert le Gestionnaire d’informations d’identification Windows.".to_owned())
    }
}

pub fn delete_api_key(provider_id: &str) -> Result<(), String> {
    if !matches!(provider_id, "pexels" | "pixabay") {
        return Err("Les clés API ne sont prises en charge que pour Pexels et Pixabay.".to_owned());
    }
    #[cfg(windows)]
    {
        match credential_entry(provider_id)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(format!(
                "Suppression de la clé API depuis le Gestionnaire d’informations d’identification Windows impossible : {error}"
            )),
        }
    }
    #[cfg(not(windows))]
    Err("La gestion des clés Sites requiert Windows.".to_owned())
}

fn site_project_exists(database: &Database, project_id: &str) -> Result<bool, String> {
    if database
        .list_projects()?
        .iter()
        .any(|project| project.project_id == project_id)
    {
        return Ok(true);
    }
    Ok(database
        .list_project_registry(false)?
        .iter()
        .any(|project| project.project_id == project_id))
}

fn preflight(request: &SiteRequest, database: &Database) -> Result<Value, String> {
    let action = validate_action(request)?;
    let project_exists = site_project_exists(database, &request.project_id)?;
    let provider_info = provider(&request.provider)?;
    let mut blockers = Vec::<String>::new();
    if !project_exists {
        blockers.push(format!(
            "project_id {} n’existe pas dans la bibliothèque Desktop.",
            request.project_id
        ));
    }
    if let ValidatedAction::Download(params) = &action {
        if let Err(error) = read_search_result(
            database,
            &request.project_id,
            &request.provider,
            &params.source_request_id,
            &params.media_id,
        ) {
            blockers.push(error);
        }
        if let Err(error) = check_download_destination(&request.project_id) {
            blockers.push(error);
        }
    }
    match (&action, request.provider.as_str()) {
        (ValidatedAction::Search(_) | ValidatedAction::Download(_), "pexels" | "pixabay") => {
            match load_api_key(&request.provider) {
                Ok(Some(_)) => {}
                Ok(None) => blockers.push(format!("Clé API {0} absente; elle doit être enregistrée dans les réglages Sites.", provider_info.title)),
                Err(error) => blockers.push(error),
            }
        }
        (ValidatedAction::Unsupported, _) => blockers.push(format!("Parcours {} désactivé : l’adaptateur de page n’a pas encore été vérifié avec la session intégrée.", request.action)),
        _ => {}
    }
    let ready = blockers.is_empty();
    Ok(
        json!({"schema_version":1,"request_id":request.request_id,"project_id":request.project_id,"provider":request.provider,"action":request.action,"ready":ready,"status":if ready {"ready"} else {"blocked"},"blockers":blockers,"checks":{"project_exists":project_exists,"site_session":"not_assumed_from_chrome","generation_entitlement":"not_tested_without_user_account"}}),
    )
}

pub fn preflight_file(path: &str) -> Result<Value, String> {
    let request = parse_request(path)?;
    preflight(&request, &Database::open()?)
}

pub fn submit_file(path: &str) -> Result<Value, String> {
    submit_request(parse_request(path)?)
}

pub fn submit_request(request: SiteRequest) -> Result<Value, String> {
    let action = validate_action(&request)?;
    if matches!(action, ValidatedAction::Unsupported) {
        return Err(
            "Une action de génération sans adaptateur vérifié ne peut pas être mise en file."
                .to_owned(),
        );
    }
    let mut database = Database::open()?;
    if let Some(existing) = existing_request_response(&database, &request)? {
        return Ok(existing);
    }
    let checked = preflight(&request, &database)?;
    if !checked["ready"].as_bool().unwrap_or(false) {
        return Err(format!(
            "Précontrôle Sites bloqué : {}",
            checked["blockers"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(" ")
        ));
    }
    enqueue_validated(&mut database, request)
}

fn existing_request_response(
    database: &Database,
    request: &SiteRequest,
) -> Result<Option<Value>, String> {
    let Some(job) = get_job(database, &request.request_id)? else {
        return Ok(None);
    };
    let stored_request: String = database
        .connection
        .query_row(
            "SELECT request_json FROM site_jobs WHERE request_id=?1",
            [&request.request_id],
            |row| row.get(0),
        )
        .map_err(|error| format!("Demande stockée Sites illisible : {error}"))?;
    let serialized = serde_json::to_string(request)
        .map_err(|error| format!("Demande Sites non sérialisable : {error}"))?;
    if stored_request != serialized {
        return Err("Ce request_id existe déjà avec un contenu différent.".to_owned());
    }
    Ok(Some(json!({"schema_version":1,"existing":true,"job":job})))
}

fn enqueue_validated(database: &mut Database, request: SiteRequest) -> Result<Value, String> {
    let action = validate_action(&request)?;
    if matches!(action, ValidatedAction::Unsupported) {
        return Err(
            "Une action de génération sans adaptateur vérifié ne peut pas être mise en file."
                .to_owned(),
        );
    }
    let request_json = serde_json::to_string(&request)
        .map_err(|error| format!("Demande Sites non sérialisable : {error}"))?;
    let now = now_ms();
    let tx = database
        .connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| {
            format!("Impossible de réserver l’idempotence de la demande Sites : {error}")
        })?;
    let existing: Option<(String, String)> = tx
        .query_row(
            "SELECT job_id,request_json FROM site_jobs WHERE request_id=?1",
            [&request.request_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|error| format!("Impossible de rechercher request_id : {error}"))?;
    if let Some((job_id, existing_json)) = existing {
        if existing_json != request_json {
            return Err("Ce request_id existe déjà avec un contenu différent.".to_owned());
        }
        let row = tx.query_row("SELECT job_id,request_id,project_id,provider,action,status,status_message,failure_code,outputs_json,submission_uncertain,created_at_ms,started_at_ms,completed_at_ms FROM site_jobs WHERE job_id=?1", [&job_id], row_to_site_job)
            .map_err(|error| format!("Tâche Sites existante illisible : {error}"))?;
        tx.commit()
            .map_err(|error| format!("Lecture idempotente Sites non validée : {error}"))?;
        return Ok(json!({"schema_version":1,"existing":true,"job":row}));
    }
    if let Some(cached_job) = cached_search_job(&tx, &request, now)? {
        let cached_from_request_id = cached_job.request_id.clone();
        tx.commit()
            .map_err(|error| format!("Cache de recherche Sites non validé : {error}"))?;
        return Ok(json!({
            "schema_version": 1,
            "existing": true,
            "cache_hit": true,
            "requested_request_id": request.request_id,
            "cached_from_request_id": cached_from_request_id,
            "job": cached_job
        }));
    }
    let job_id = uuid::Uuid::new_v4().to_string();
    tx.execute(
        "INSERT INTO site_jobs(job_id,request_id,project_id,provider,action,request_json,status,status_message,created_at_ms,updated_at_ms)
         VALUES(?1,?2,?3,?4,?5,?6,'queued','En attente du logiciel de bureau.',?7,?7)",
        params![job_id,request.request_id,request.project_id,request.provider,request.action,request_json,now],
    ).map_err(|error| format!("Impossible de mettre la tâche Sites en file : {error}"))?;
    tx.commit()
        .map_err(|error| format!("Mise en file de la tâche Sites non validée : {error}"))?;
    let job = get_job(database, &request.request_id)?
        .ok_or_else(|| "La tâche Sites nouvellement créée n’a pas pu être relue.".to_owned())?;
    Ok(json!({"schema_version":1,"existing":false,"job":job}))
}

const MEDIA_SEARCH_CACHE_TTL_MS: i64 = 24 * 60 * 60 * 1000;

#[derive(Debug, PartialEq, Eq)]
struct SearchCacheKey {
    media_type: String,
    query: String,
    per_page: u8,
    page: u16,
}

fn search_cache_key(request: &SiteRequest) -> Option<SearchCacheKey> {
    if request.action != "media.search"
        || !matches!(request.provider.as_str(), "pexels" | "pixabay")
    {
        return None;
    }
    let params: SearchParams = serde_json::from_value(request.params.clone()).ok()?;
    Some(SearchCacheKey {
        media_type: params.media_type,
        query: params.query,
        per_page: params.per_page.unwrap_or(20).min(20),
        page: params.page.unwrap_or(1),
    })
}

fn cached_search_job(
    transaction: &rusqlite::Transaction<'_>,
    request: &SiteRequest,
    now: i64,
) -> Result<Option<SiteJob>, String> {
    let Some(wanted_key) = search_cache_key(request) else {
        return Ok(None);
    };
    let completed_after = now.saturating_sub(MEDIA_SEARCH_CACHE_TTL_MS);
    let mut statement = transaction
        .prepare(
            "SELECT job_id,request_id,project_id,provider,action,status,status_message,failure_code,outputs_json,submission_uncertain,created_at_ms,started_at_ms,completed_at_ms,request_json
             FROM site_jobs
             WHERE project_id=?1 AND provider=?2 AND action='media.search' AND status='completed'
               AND outputs_json IS NOT NULL AND completed_at_ms>=?3 AND completed_at_ms<=?4
             ORDER BY completed_at_ms DESC LIMIT 250",
        )
        .map_err(|error| format!("Impossible de préparer le cache de recherches Sites : {error}"))?;
    let candidates = statement
        .query_map(
            params![request.project_id, request.provider, completed_after, now],
            |row| Ok((row_to_site_job(row)?, row.get::<_, String>(13)?)),
        )
        .map_err(|error| format!("Impossible de lire le cache de recherches Sites : {error}"))?;
    for candidate in candidates {
        let (job, stored_request) = candidate
            .map_err(|error| format!("Entrée du cache de recherches Sites illisible : {error}"))?;
        let Ok(stored_request) = serde_json::from_str::<SiteRequest>(&stored_request) else {
            continue;
        };
        if search_cache_key(&stored_request).as_ref() == Some(&wanted_key) {
            return Ok(Some(job));
        }
    }
    Ok(None)
}

fn row_to_site_job(row: &rusqlite::Row<'_>) -> rusqlite::Result<SiteJob> {
    let outputs_json: Option<String> = row.get(8)?;
    let outputs = outputs_json
        .map(|raw| {
            serde_json::from_str::<Value>(&raw).map_err(|error| {
                rusqlite::Error::FromSqlConversionFailure(
                    8,
                    rusqlite::types::Type::Text,
                    Box::new(error),
                )
            })
        })
        .transpose()?;
    Ok(SiteJob {
        job_id: row.get(0)?,
        request_id: row.get(1)?,
        project_id: row.get(2)?,
        provider: row.get(3)?,
        action: row.get(4)?,
        status: row.get(5)?,
        status_message: row.get(6)?,
        failure_code: row.get(7)?,
        outputs,
        submission_uncertain: row.get::<_, i64>(9)? != 0,
        created_at_ms: row.get(10)?,
        started_at_ms: row.get(11)?,
        completed_at_ms: row.get(12)?,
    })
}

pub fn get_job(database: &Database, request_id: &str) -> Result<Option<SiteJob>, String> {
    let job = database.connection.query_row(
        "SELECT job_id,request_id,project_id,provider,action,status,status_message,failure_code,outputs_json,submission_uncertain,created_at_ms,started_at_ms,completed_at_ms FROM site_jobs WHERE request_id=?1",
        [request_id], row_to_site_job,
    ).optional().map_err(|error| format!("Impossible de lire la tâche Sites {request_id} : {error}"))?;
    Ok(job)
}

fn list_jobs(database: &Database, project_id: &str) -> Result<Vec<SiteJob>, String> {
    let mut statement = database.connection.prepare(
        "SELECT job_id,request_id,project_id,provider,action,status,status_message,failure_code,outputs_json,submission_uncertain,created_at_ms,started_at_ms,completed_at_ms FROM site_jobs WHERE project_id=?1 ORDER BY created_at_ms DESC,job_id DESC LIMIT 30",
    ).map_err(|error| format!("Impossible de préparer l’historique Sites : {error}"))?;
    let rows = statement
        .query_map([project_id], row_to_site_job)
        .map_err(|error| format!("Impossible de lire l’historique Sites : {error}"))?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|error| format!("Une tâche Sites est illisible : {error}"))
}

fn fail_supervisor_job(job_id: &str, error: &str) -> Result<(), String> {
    let database = Database::open()?;
    database.connection.execute(
        "UPDATE site_jobs SET status='failed',status_message=?2,failure_code='scheduler_unavailable',completed_at_ms=?3,updated_at_ms=?3 WHERE job_id=?1 AND status IN ('running','pause_requested','cancel_requested')",
        params![job_id,error,now_ms()],
    ).map_err(|error| format!("Impossible d’inscrire l’échec du superviseur Sites : {error}"))?;
    Ok(())
}

pub fn show_job(request_id: &str) -> Result<Value, String> {
    validate_id(request_id, "request_id", 128)?;
    let database = Database::open()?;
    let job = get_job(&database, request_id)?
        .ok_or_else(|| format!("request_id Sites inconnu : {request_id}."))?;
    Ok(json!({"schema_version":1,"job":job}))
}

pub fn transition_job(request_id: &str, action: &str) -> Result<Value, String> {
    validate_id(request_id, "request_id", 128)?;
    if !matches!(action, "pause" | "resume" | "cancel") {
        return Err("Transition Sites invalide.".to_owned());
    }
    let mut database = Database::open()?;
    transition_job_in_database(&mut database, request_id, action)
}

fn transition_job_in_database(
    database: &mut Database,
    request_id: &str,
    action: &str,
) -> Result<Value, String> {
    let tx = database
        .connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("Impossible de réserver la transition Sites : {error}"))?;
    let (status, uncertain): (String, i64) = tx
        .query_row(
            "SELECT status,submission_uncertain FROM site_jobs WHERE request_id=?1",
            [request_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|error| format!("Impossible de lire la tâche Sites : {error}"))?
        .ok_or_else(|| format!("request_id Sites inconnu : {request_id}."))?;
    let now = now_ms();
    let (next, message, pause_flag, cancel_flag) = match action {
        "pause" if status == "queued" => ("paused", "Mise en pause avant démarrage.", 0, 0),
        "pause" if status == "running" => (
            "pause_requested",
            "Pause demandée; l’opération réseau courante se termine.",
            1,
            0,
        ),
        "pause" if status == "pause_requested" || status == "paused" => (
            status.as_str(),
            "La tâche est déjà en pause ou en cours de pause.",
            1,
            0,
        ),
        "resume" if status == "paused" || status == "interrupted" => {
            if uncertain != 0 {
                return Err("Reprise bloquée : le système ne peut pas confirmer si l’envoi distant a été accepté; aucun nouvel envoi automatique ne sera fait.".to_owned());
            }
            ("queued", "Reprise mise en file.", 0, 0)
        }
        "cancel" if matches!(status.as_str(), "queued" | "paused" | "interrupted") => {
            ("cancelled", "Tâche annulée.", 0, 1)
        }
        "cancel" if matches!(status.as_str(), "running" | "pause_requested") => (
            "cancel_requested",
            "Annulation demandée; le bloc réseau courant termine.",
            0,
            1,
        ),
        _ => {
            return Err(format!(
                "Transition {action} impossible depuis le statut {status}."
            ));
        }
    };
    tx.execute("UPDATE site_jobs SET status=?2,status_message=?3,pause_requested=?4,cancel_requested=?5,updated_at_ms=?6,completed_at_ms=CASE WHEN ?2 IN ('cancelled') THEN ?6 ELSE completed_at_ms END WHERE request_id=?1", params![request_id,next,message,pause_flag,cancel_flag,now])
        .map_err(|error| format!("Impossible d’enregistrer la transition Sites : {error}"))?;
    tx.commit()
        .map_err(|error| format!("Transition Sites non validée : {error}"))?;
    let job = get_job(database, request_id)?
        .ok_or_else(|| format!("Tâche Sites disparue après transition : {request_id}."))?;
    Ok(json!({"schema_version":1,"job":job}))
}

pub fn open_provider(provider_id: &str) -> Result<Value, String> {
    let provider = provider(provider_id)?;
    if let Some(receipt) = agent_control::open_provider_live(provider)? {
        return Ok(receipt);
    }
    let database = Database::open()?;
    let request_id = format!("open-{}", uuid::Uuid::new_v4().simple());
    database
        .connection
        .execute(
            "INSERT INTO site_ui_requests(request_id,provider,created_at_ms) VALUES(?1,?2,?3)",
            params![request_id, provider.id, now_ms()],
        )
        .map_err(|error| format!("Impossible de déposer la demande d’ouverture Sites : {error}"))?;
    Ok(
        json!({"schema_version":1,"provider":provider.id,"status":"waiting_for_desktop","request_id":request_id}),
    )
}

pub fn take_open_request(database: &mut Database) -> Result<Option<String>, String> {
    let tx = database
        .connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("Impossible de lire la file de navigation Sites : {error}"))?;
    let pending: Option<(String, String)> = tx.query_row(
        "SELECT request_id,provider FROM site_ui_requests WHERE consumed_at_ms IS NULL ORDER BY created_at_ms,request_id LIMIT 1",
        [], |row| Ok((row.get(0)?, row.get(1)?)),
    ).optional().map_err(|error| format!("File de navigation Sites illisible : {error}"))?;
    if let Some((request_id, provider)) = pending {
        tx.execute("UPDATE site_ui_requests SET consumed_at_ms=?2 WHERE request_id=?1 AND consumed_at_ms IS NULL", params![request_id,now_ms()])
            .map_err(|error| format!("Impossible de réclamer la navigation Sites : {error}"))?;
        tx.commit()
            .map_err(|error| format!("Réclamation de la navigation Sites non validée : {error}"))?;
        return Ok(Some(provider));
    }
    tx.commit()
        .map_err(|error| format!("Lecture de la navigation Sites non validée : {error}"))?;
    Ok(None)
}

pub fn claim_next_job(database: &mut Database) -> Result<Option<SiteJob>, String> {
    let tx = database
        .connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("Impossible de réserver une tâche Sites : {error}"))?;
    let job_id: Option<String> = tx.query_row(
        "SELECT job_id FROM site_jobs WHERE status='queued' ORDER BY created_at_ms,job_id LIMIT 1", [], |row| row.get(0),
    ).optional().map_err(|error| format!("File de tâches Sites illisible : {error}"))?;
    let Some(job_id) = job_id else {
        tx.commit()
            .map_err(|error| format!("Lecture de la file Sites non validée : {error}"))?;
        return Ok(None);
    };
    let now = now_ms();
    let changed = tx.execute("UPDATE site_jobs SET status='running',status_message='Démarrage du parcours Sites.',started_at_ms=?2,updated_at_ms=?2 WHERE job_id=?1 AND status='queued'", params![job_id,now])
        .map_err(|error| format!("Impossible de réclamer atomiquement la tâche Sites : {error}"))?;
    if changed != 1 {
        return Err("La tâche Sites a déjà été réclamée par un autre worker.".to_owned());
    }
    let job = tx.query_row(
        "SELECT job_id,request_id,project_id,provider,action,status,status_message,failure_code,outputs_json,submission_uncertain,created_at_ms,started_at_ms,completed_at_ms FROM site_jobs WHERE job_id=?1", [&job_id], row_to_site_job,
    ).map_err(|error| format!("Tâche Sites réclamée illisible : {error}"))?;
    tx.commit()
        .map_err(|error| format!("Réservation de la tâche Sites non validée : {error}"))?;
    Ok(Some(job))
}

fn load_job_request(database: &Database, job_id: &str) -> Result<SiteRequest, String> {
    let raw: String = database
        .connection
        .query_row(
            "SELECT request_json FROM site_jobs WHERE job_id=?1",
            [job_id],
            |row| row.get(0),
        )
        .map_err(|error| format!("Demande de la tâche Sites illisible : {error}"))?;
    serde_json::from_str(&raw)
        .map_err(|error| format!("Demande enregistrée pour la tâche Sites invalide : {error}"))
}

fn request_flags(database: &Database, job_id: &str) -> Result<(bool, bool), String> {
    database
        .connection
        .query_row(
            "SELECT pause_requested,cancel_requested FROM site_jobs WHERE job_id=?1",
            [job_id],
            |row| Ok((row.get::<_, i64>(0)? != 0, row.get::<_, i64>(1)? != 0)),
        )
        .map_err(|error| format!("État de contrôle de la tâche Sites illisible : {error}"))
}

fn stop_job(
    database: &mut Database,
    job_id: &str,
    status: &str,
    message: &str,
) -> Result<(), String> {
    database.connection.execute("UPDATE site_jobs SET status=?2,status_message=?3,updated_at_ms=?4,completed_at_ms=CASE WHEN ?2 IN ('cancelled','failed') THEN ?4 ELSE NULL END,pause_requested=0,cancel_requested=0 WHERE job_id=?1 AND status IN ('running','pause_requested','cancel_requested')", params![job_id,status,message,now_ms()])
        .map_err(|error| format!("Impossible de terminer la tâche Sites : {error}"))?;
    Ok(())
}

pub fn recover_interrupted(database: &mut Database) -> Result<usize, String> {
    let now = now_ms();
    database.connection.execute(
        "UPDATE site_jobs SET status=CASE WHEN status='cancel_requested' THEN 'cancelled' WHEN provider IN ('pexels','pixabay') AND action IN ('media.search','media.download') THEN 'queued' ELSE 'interrupted' END,
         status_message=CASE WHEN status='cancel_requested' THEN 'Annulation confirmée lors de la récupération après fermeture.' WHEN provider IN ('pexels','pixabay') AND action IN ('media.search','media.download') THEN 'Reprise sûre après fermeture; cette requête API est idempotente.' ELSE 'Interruption après soumission distante; vérification requise avant toute reprise.' END,
         submission_uncertain=CASE WHEN status='cancel_requested' OR (provider IN ('pexels','pixabay') AND action IN ('media.search','media.download')) THEN 0 ELSE 1 END,
         completed_at_ms=CASE WHEN status='cancel_requested' THEN ?1 ELSE NULL END,
         pause_requested=0,cancel_requested=0,updated_at_ms=?1
         WHERE status IN ('running','pause_requested','cancel_requested')",
        [now],
    ).map_err(|error| format!("Impossible de récupérer les tâches Sites interrompues : {error}"))
}

fn client() -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(90))
        .connect_timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("TrackContentDesktop/0.1 SitesMedia/1")
        .build()
        .map_err(|error| format!("Client réseau Sites impossible à initialiser : {error}"))
}

fn api_key(provider_id: &str) -> Result<String, String> {
    load_api_key(provider_id)?.ok_or_else(|| {
        format!(
            "Clé API {provider_id} absente du Gestionnaire d’informations d’identification Windows."
        )
    })
}

fn check_response(
    response: reqwest::blocking::Response,
) -> Result<reqwest::blocking::Response, String> {
    match response.status().as_u16() {
        200..=299 => Ok(response),
        401 | 403 => Err("credential_invalid: le fournisseur a refusé la clé API; vérifie-la dans les réglages Sites.".to_owned()),
        402 => Err("quota_exhausted: le compte ou l’API n’a plus de quota gratuit disponible; aucun achat ne sera lancé.".to_owned()),
        429 => Err("quota_exhausted: limite de requêtes atteinte; réessaie après le délai du fournisseur, sans achat.".to_owned()),
        status => Err(format!("provider_error: l’API a répondu HTTP {status}.")),
    }
}

fn check_media_response(
    response: reqwest::blocking::Response,
) -> Result<reqwest::blocking::Response, String> {
    match response.status().as_u16() {
        200..=299 => Ok(response),
        401 | 403 => Err("download_failed: le serveur média a refusé le fichier retourné par l’API.".to_owned()),
        408 | 425 | 429 | 500..=599 => Err("download_interrupted: le serveur média n’a pas terminé le téléchargement; aucun fichier partiel ne sera conservé.".to_owned()),
        status => Err(format!("download_failed: le serveur média a répondu HTTP {status}.")),
    }
}

fn api_request(
    request: reqwest::blocking::RequestBuilder,
) -> Result<reqwest::blocking::Response, String> {
    let response = request.send().map_err(|error| {
        format!(
            "Échec réseau pendant l’appel à l’API du fournisseur : {}",
            error.without_url()
        )
    })?;
    check_response(response)
}

fn search_media(provider_id: &str, params: &SearchParams) -> Result<Value, String> {
    let key = api_key(provider_id)?;
    let client = client()?;
    let per_page = params.per_page.unwrap_or(20).min(20);
    let page = params.page.unwrap_or(1);
    let response = match (provider_id, params.media_type.as_str()) {
        ("pexels", "photos") => api_request(
            client
                .get("https://api.pexels.com/v1/search")
                .header("Authorization", key)
                .query(&[
                    ("query", &params.query),
                    ("per_page", &per_page.to_string()),
                    ("page", &page.to_string()),
                ]),
        )?,
        ("pexels", "videos") => api_request(
            client
                .get("https://api.pexels.com/v1/videos/search")
                .header("Authorization", key)
                .query(&[
                    ("query", &params.query),
                    ("per_page", &per_page.to_string()),
                    ("page", &page.to_string()),
                ]),
        )?,
        ("pixabay", "photos") => api_request(client.get("https://pixabay.com/api/").query(&[
            ("key", key),
            ("q", params.query.clone()),
            ("per_page", per_page.to_string()),
            ("page", page.to_string()),
            ("safesearch", "true".to_owned()),
        ]))?,
        ("pixabay", "videos") => {
            api_request(client.get("https://pixabay.com/api/videos/").query(&[
                ("key", key),
                ("q", params.query.clone()),
                ("per_page", per_page.to_string()),
                ("page", page.to_string()),
                ("safesearch", "true".to_owned()),
            ]))?
        }
        _ => return Err("Recherche média impossible pour cette combinaison.".to_owned()),
    };
    let payload: Value = response
        .json()
        .map_err(|error| format!("Réponse JSON de recherche illisible : {error}"))?;
    let normalized = if provider_id == "pexels" {
        normalize_pexels(&payload, &params.media_type)
    } else {
        normalize_pixabay(&payload, &params.media_type)
    };
    Ok(
        json!({"schema_version":1,"provider":provider_id,"media_type":params.media_type,"query":params.query,"page":page,"items":normalized,"count":normalized.len()}),
    )
}

fn normalize_pexels(payload: &Value, media_type: &str) -> Vec<Value> {
    payload.get(if media_type == "photos" {"photos"} else {"videos"}).and_then(Value::as_array).into_iter().flatten().filter_map(|entry| {
        let id = entry.get("id")?.as_i64()?.to_string();
        let source_url = entry.get("url")?.as_str()?;
        if media_type == "photos" {
            let original = entry.get("src")?.get("original")?.as_str()?;
            let preview = entry.get("src")?.get("medium").and_then(Value::as_str).unwrap_or(original);
            Some(json!({"id":id,"media_type":"photos","title":format!("Photo Pexels {id}"),"source_url":source_url,"download_url":original,"download_quality":"original","preview_url":preview,"mime_type":"image/jpeg","creator":entry.get("photographer").and_then(Value::as_str)}))
        } else {
            let files = entry.get("video_files")?.as_array()?;
            let selected = files.iter().filter(|file| file.get("file_type").and_then(Value::as_str).is_some_and(|kind| kind.starts_with("video/")))
                .max_by_key(|file| (quality_rank(file.get("quality").and_then(Value::as_str).unwrap_or("")), file.get("width").and_then(Value::as_u64).unwrap_or_default()))?;
            let url = selected.get("link")?.as_str()?;
            let mime = selected.get("file_type").and_then(Value::as_str).unwrap_or("video/mp4");
            Some(json!({"id":id,"media_type":"videos","title":format!("Vidéo Pexels {id}"),"source_url":source_url,"download_url":url,"download_quality":"best_available","preview_url":entry.get("image").and_then(Value::as_str),"mime_type":mime,"duration_seconds":entry.get("duration").and_then(Value::as_u64),"creator":entry.get("user").and_then(|user| user.get("name")).and_then(Value::as_str)}))
        }
    }).collect()
}

fn normalize_pixabay(payload: &Value, media_type: &str) -> Vec<Value> {
    payload.get("hits").and_then(Value::as_array).into_iter().flatten().filter_map(|entry| {
        let id = entry.get("id")?.as_u64()?.to_string();
        let source_url = entry.get("pageURL")?.as_str()?;
        if media_type == "photos" {
            let original = entry.get("largeImageURL")?.as_str()?;
            let preview = entry.get("webformatURL").and_then(Value::as_str).unwrap_or(original);
            Some(json!({"id":id,"media_type":"photos","title":format!("Image Pixabay {id}"),"source_url":source_url,"download_url":original,"download_quality":"best_available","preview_url":preview,"mime_type":"image/jpeg","creator":entry.get("user").and_then(Value::as_str)}))
        } else {
            let variants = entry.get("videos")?;
            let best = ["large", "medium", "small", "tiny"].iter().find_map(|quality| variants.get(*quality).and_then(|variant| variant.get("url")).and_then(Value::as_str))?;
            let preview = variants.get("small").and_then(|value| value.get("url")).and_then(Value::as_str).unwrap_or(best);
            Some(json!({"id":id,"media_type":"videos","title":format!("Vidéo Pixabay {id}"),"source_url":source_url,"download_url":best,"download_quality":"best_available","preview_url":preview,"mime_type":"video/mp4","duration_seconds":entry.get("duration").and_then(Value::as_u64),"creator":entry.get("user").and_then(Value::as_str)}))
        }
    }).collect()
}

fn quality_rank(quality: &str) -> u8 {
    match quality.to_ascii_lowercase().as_str() {
        "uhd" => 5,
        "4k" => 4,
        "hd" => 3,
        "sd" => 2,
        "medium" => 1,
        _ => 0,
    }
}

fn host_allowed(provider_id: &str, host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    match provider_id {
        "pexels" => ["images.pexels.com", "videos.pexels.com"].contains(&host.as_str()),
        "pixabay" => host == "pixabay.com" || host.ends_with(".pixabay.com"),
        _ => false,
    }
}

fn safe_media_url(provider_id: &str, raw: &str) -> Result<url::Url, String> {
    let parsed =
        url::Url::parse(raw).map_err(|_| "URL média retournée par l’API invalide.".to_owned())?;
    let host = parsed.host_str().unwrap_or_default();
    if parsed.scheme() != "https"
        || parsed.port().is_some_and(|port| port != 443)
        || parsed.username() != ""
        || parsed.password().is_some()
        || !host_allowed(provider_id, host)
    {
        return Err("URL de média refusée : l’hôte ne fait pas partie des domaines officiels de téléchargement.".to_owned());
    }
    Ok(parsed)
}

fn safe_url_label(raw: &str) -> String {
    url::Url::parse(raw)
        .ok()
        .filter(|url| url.scheme() == "https")
        .and_then(|url| url.host_str().map(|host| format!("https://{host}/…")))
        .unwrap_or_else(|| "source HTTPS".to_owned())
}

fn read_search_result(
    database: &Database,
    project_id: &str,
    provider_id: &str,
    source_request_id: &str,
    media_id: &str,
) -> Result<Value, String> {
    let (source_project, source_provider, source_action, outputs): (
        String,
        String,
        String,
        Option<String>,
    ) = database
        .connection
        .query_row(
            "SELECT project_id,provider,action,outputs_json FROM site_jobs WHERE request_id=?1",
            [source_request_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .map_err(|error| {
            format!("Résultat de recherche {source_request_id} introuvable : {error}")
        })?;
    if source_project != project_id
        || source_provider != provider_id
        || source_action != "media.search"
    {
        return Err("Le résultat source doit provenir d’une recherche du même fournisseur et du même project_id.".to_owned());
    }
    let outputs: Value = serde_json::from_str(
        &outputs.ok_or_else(|| "La recherche source n’a pas encore de résultats.".to_owned())?,
    )
    .map_err(|error| format!("Résultat de recherche enregistré invalide : {error}"))?;
    outputs
        .get("items")
        .and_then(Value::as_array)
        .and_then(|items| {
            items
                .iter()
                .find(|item| item.get("id").and_then(Value::as_str) == Some(media_id))
        })
        .cloned()
        .ok_or_else(|| {
            format!("media_id {media_id} n’appartient pas aux résultats de cette recherche.")
        })
}

fn safe_filename(raw: &str, extension: &str) -> String {
    let safe = raw
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.') {
                character
            } else {
                '-'
            }
        })
        .take(100)
        .collect::<String>()
        .trim_matches(['.', '-'])
        .to_owned();
    let stem = if safe.is_empty() { "media" } else { &safe };
    format!("{stem}.{extension}")
}

fn extension_for(mime: &str) -> Result<&'static str, String> {
    match mime
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "image/jpeg" => Ok("jpg"),
        "image/png" => Ok("png"),
        "image/webp" => Ok("webp"),
        "image/avif" => Ok("avif"),
        "video/mp4" => Ok("mp4"),
        "video/webm" => Ok("webm"),
        "video/quicktime" => Ok("mov"),
        _ => Err(format!(
            "download_failed: type MIME média refusé : {}.",
            mime.split(';').next().unwrap_or("inconnu")
        )),
    }
}

fn response_for_media(
    client: &reqwest::blocking::Client,
    provider_id: &str,
    url: url::Url,
) -> Result<reqwest::blocking::Response, String> {
    let mut current = url;
    for redirect_count in 0..=5 {
        let response = client.get(current.clone()).send().map_err(|error| {
            format!(
                "download_interrupted: le téléchargement réseau du média a échoué : {}",
                error.without_url()
            )
        })?;
        if response.status().is_redirection() {
            if redirect_count == 5 {
                return Err("Trop de redirections pendant le téléchargement média.".to_owned());
            }
            let location = response
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|value| value.to_str().ok())
                .ok_or_else(|| "Redirection média sans destination HTTP valide.".to_owned())?;
            current = safe_media_url(
                provider_id,
                current
                    .join(location)
                    .map_err(|_| "Destination de redirection média invalide.".to_owned())?
                    .as_str(),
            )?;
            continue;
        }
        return check_media_response(response);
    }
    Err("Téléchargement média interrompu après les redirections.".to_owned())
}

fn download_to_staging(
    provider_id: &str,
    url: &str,
    staging: &Path,
    check_control: impl FnMut(u64, u64) -> Result<(), String>,
) -> Result<(u64, String, String), String> {
    let validated_url = safe_media_url(provider_id, url)?;
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(180))
        .connect_timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("TrackContentDesktop/0.1 SitesMedia/1")
        .build()
        .map_err(|error| {
            format!("Client de téléchargement média impossible à initialiser : {error}")
        })?;
    let response = response_for_media(&client, provider_id, validated_url)?;
    let declared_size = response.content_length().unwrap_or_default();
    if declared_size > MAX_DOWNLOAD_BYTES {
        return Err("Le média dépasse la limite de téléchargement de 1 Gio.".to_owned());
    }
    let mime = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .to_owned();
    extension_for(&mime)?;
    let (count, sha256) = write_stream_to_staging(response, declared_size, staging, check_control)?;
    Ok((count, sha256, mime))
}

fn write_stream_to_staging<R: Read>(
    mut reader: R,
    declared_size: u64,
    staging: &Path,
    mut check_control: impl FnMut(u64, u64) -> Result<(), String>,
) -> Result<(u64, String), String> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(staging)
        .map_err(|error| format!("Impossible de créer le fichier temporaire du média : {error}"))?;
    let mut sha = Sha256::new();
    let mut count = 0_u64;
    let mut buffer = vec![0_u8; 1024 * 1024];
    let result = (|| -> Result<(), String> {
        loop {
            check_control(count, declared_size)?;
            let read = reader.read(&mut buffer).map_err(|error| {
                format!(
                    "download_interrupted: le téléchargement du média a été interrompu pendant la lecture : {error}"
                )
            })?;
            if read == 0 {
                break;
            }
            count = count.saturating_add(read as u64);
            if count > MAX_DOWNLOAD_BYTES {
                return Err(
                    "download_failed: le média dépasse la limite de téléchargement de 1 Gio."
                        .to_owned(),
                );
            }
            file.write_all(&buffer[..read]).map_err(|error| {
                format!(
                    "download_interrupted: écriture du téléchargement média interrompue : {error}"
                )
            })?;
            sha.update(&buffer[..read]);
            check_control(count, declared_size)?;
        }
        file.sync_all().map_err(|error| {
            format!(
                "download_interrupted: synchronisation du fichier temporaire média impossible : {error}"
            )
        })?;
        if count == 0 || (declared_size > 0 && count != declared_size) {
            return Err(
                "download_interrupted: la taille reçue ne correspond pas à l’en-tête HTTP."
                    .to_owned(),
            );
        }
        Ok(())
    })();
    if let Err(error) = result {
        drop(file);
        return Err(cleanup_after_failure(
            error,
            "Nettoyage du fichier temporaire impossible.",
            fs::remove_file(staging),
        ));
    }
    Ok((count, format!("{:x}", sha.finalize())))
}

fn cleanup_partial_downloads(root: &Path) -> Result<usize, String> {
    let mut removed = 0;
    let entries = fs::read_dir(root).map_err(|error| {
        format!("Impossible de parcourir les téléchargements temporaires Sites : {error}")
    })?;
    for entry in entries {
        let entry = entry.map_err(|error| {
            format!("Entrée de téléchargement temporaire Sites illisible : {error}")
        })?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !name.starts_with(".download-") || !name.ends_with(".part") {
            continue;
        }
        if entry
            .file_type()
            .map_err(|error| format!("Type de fichier temporaire Sites illisible : {error}"))?
            .is_file()
        {
            fs::remove_file(entry.path()).map_err(|error| {
                format!("Nettoyage du téléchargement partiel Sites impossible : {error}")
            })?;
            removed += 1;
        }
    }
    Ok(removed)
}

fn hash_existing_download(path: &Path) -> Result<(u64, String), String> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| format!("Fichier média précédemment finalisé introuvable : {error}"))?;
    if !metadata.file_type().is_file() || metadata.len() == 0 || metadata.len() > MAX_DOWNLOAD_BYTES
    {
        return Err("download_failed: le fichier finalisé existant n’est pas un fichier média régulier de taille acceptable.".to_owned());
    }
    let mut file = fs::File::open(path)
        .map_err(|error| format!("Lecture du média finalisé existant impossible : {error}"))?;
    let mut sha = Sha256::new();
    let mut count = 0_u64;
    let mut buffer = vec![0_u8; 1024 * 1024];
    loop {
        let read = file.read(&mut buffer).map_err(|error| {
            format!("download_failed: relecture du média finalisé interrompue : {error}")
        })?;
        if read == 0 {
            break;
        }
        count = count.saturating_add(read as u64);
        if count > MAX_DOWNLOAD_BYTES {
            return Err(
                "download_failed: le média finalisé dépasse la limite de 1 Gio.".to_owned(),
            );
        }
        sha.update(&buffer[..read]);
    }
    if count != metadata.len() {
        return Err(
            "download_failed: le média finalisé a changé pendant sa vérification.".to_owned(),
        );
    }
    Ok((count, format!("{:x}", sha.finalize())))
}

fn result_root(project_id: &str, job_id: &str) -> Result<PathBuf, String> {
    let local_app_data = crate::desktop_data::local_root_os()
        .map(PathBuf::from)
        .ok_or_else(|| {
            "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); impossible d’enregistrer le résultat Sites.".to_owned()
        })?;
    let project_hash = format!("{:x}", Sha256::digest(project_id.as_bytes()));
    let root = local_app_data
        .join("TrackContent")
        .join("Desktop")
        .join("artifacts")
        .join("sites")
        .join(&project_hash[..24])
        .join(job_id);
    fs::create_dir_all(&root).map_err(|error| {
        format!("Impossible de préparer le dossier de résultats Sites : {error}")
    })?;
    Ok(root)
}

fn check_download_destination(project_id: &str) -> Result<(), String> {
    let local_app_data = crate::desktop_data::local_root_os()
        .map(PathBuf::from)
        .ok_or_else(|| {
            "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); le dossier de résultats Sites n’est pas disponible.".to_owned()
        })?;
    let project_hash = format!("{:x}", Sha256::digest(project_id.as_bytes()));
    let parent = local_app_data
        .join("TrackContent")
        .join("Desktop")
        .join("artifacts")
        .join("sites")
        .join(&project_hash[..24]);
    fs::create_dir_all(&parent)
        .map_err(|error| format!("Destination de résultats Sites indisponible : {error}"))?;
    let probe = parent.join(format!(".preflight-{}.tmp", uuid::Uuid::new_v4().simple()));
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
        .and_then(|file| {
            drop(file);
            fs::remove_file(&probe)
        })
        .map_err(|error| format!("La destination du média n’est pas inscriptible : {error}"))
}

fn operation_for_job(
    job: &SiteJob,
    request: &SiteRequest,
    outputs: &Value,
    status: &str,
    error: Option<String>,
    completed_at: i64,
) -> OperationRecord {
    OperationRecord {
        operation_id: format!("sites-{}", job.job_id.replace('-', "")),
        project_id: job.project_id.clone(),
        draft_id: None,
        tool_id: TOOL_ID.to_owned(),
        status: status.to_owned(),
        settings: json!({"provider":job.provider,"action":job.action}),
        inputs: request.params.clone(),
        outputs: outputs.clone(),
        error,
        created_at_ms: job.created_at_ms,
        started_at_ms: job.started_at_ms,
        completed_at_ms: Some(completed_at),
        duration_ms: job
            .started_at_ms
            .map(|started| completed_at.saturating_sub(started)),
    }
}

fn execute_search(
    database: &mut Database,
    job: &SiteJob,
    request: &SiteRequest,
    params: SearchParams,
) -> Result<(), String> {
    let outputs = search_media(&request.provider, &params)?;
    let (pause, cancel) = request_flags(database, &job.job_id)?;
    if cancel {
        return Err("control_cancelled: annulation demandée.".to_owned());
    }
    if pause {
        return Err("control_paused: pause demandée.".to_owned());
    }
    let job_now = now_ms();
    let mut operation = operation_for_job(job, request, &outputs, "completed", None, job_now);
    operation.outputs = json!({"requestId":job.request_id,"provider":job.provider,"action":job.action,"count":outputs["count"],"sourceRequestId":job.request_id});
    database.finish_site_job(
        &job.job_id,
        &operation,
        &[],
        &outputs,
        "completed",
        "Recherche terminée; les originaux peuvent être téléchargés par media_id.",
        None,
    )
}

fn execute_download(
    database: &mut Database,
    job: &SiteJob,
    request: &SiteRequest,
    params: DownloadParams,
) -> Result<(), String> {
    let item = read_search_result(
        database,
        &request.project_id,
        &request.provider,
        &params.source_request_id,
        &params.media_id,
    )?;
    let download_url = item
        .get("download_url")
        .and_then(Value::as_str)
        .ok_or_else(|| "URL du média absente des résultats officiels.".to_owned())?;
    let mime_hint = item.get("mime_type").and_then(Value::as_str).unwrap_or("");
    let ext_hint = extension_for(mime_hint)?;
    let root = result_root(&request.project_id, &job.job_id)?;
    let file_name = safe_filename(
        &format!("{}-{}", request.provider, params.media_id),
        ext_hint,
    );
    let destination = root.join(&file_name);
    cleanup_partial_downloads(&root)?;
    let resumed_verified_file = destination.exists();
    let (size, sha256, mime) = if resumed_verified_file {
        let (size, sha256) = hash_existing_download(&destination)?;
        (size, sha256, mime_hint.to_owned())
    } else {
        let staging = root.join(format!(".download-{}.part", uuid::Uuid::new_v4().simple()));
        let mut last_progress_bytes = 0_u64;
        let mut last_progress_at = std::time::Instant::now();
        let (size, sha256, mime) = download_to_staging(
            &request.provider,
            download_url,
            &staging,
            |received, total| {
                let (pause, cancel) = request_flags(database, &job.job_id)?;
                if cancel {
                    return Err("control_cancelled: annulation demandée.".to_owned());
                }
                if pause {
                    return Err("control_paused: pause demandée.".to_owned());
                }
                if received > 0
                    && (received.saturating_sub(last_progress_bytes) >= 8 * 1024 * 1024
                        || last_progress_at.elapsed() >= Duration::from_secs(1))
                {
                    let message = if total > 0 {
                        format!(
                            "Téléchargement média : {:.1} Mio sur {:.1} Mio reçus.",
                            received as f64 / (1024.0 * 1024.0),
                            total as f64 / (1024.0 * 1024.0)
                        )
                    } else {
                        format!(
                            "Téléchargement média : {:.1} Mio reçus.",
                            received as f64 / (1024.0 * 1024.0)
                        )
                    };
                    database.connection.execute(
                        "UPDATE site_jobs SET status_message=?2,updated_at_ms=?3 WHERE job_id=?1 AND status IN ('running','pause_requested')",
                        params![job.job_id, message, now_ms()],
                    ).map_err(|error| format!("Impossible d’actualiser la progression Sites : {error}"))?;
                    last_progress_bytes = received;
                    last_progress_at = std::time::Instant::now();
                }
                Ok(())
            },
        )?;
        let extension = extension_for(&mime)?;
        if extension != ext_hint {
            return Err(cleanup_after_failure(
                "download_failed: type MIME reçu différent du type annoncé dans le résultat de recherche.".to_owned(),
                "Nettoyage du téléchargement temporaire impossible.",
                fs::remove_file(&staging),
            ));
        }
        fs::rename(&staging, &destination).map_err(|error| {
            cleanup_after_failure(
                format!("Finalisation du téléchargement média impossible : {error}"),
                "Nettoyage du téléchargement temporaire impossible.",
                fs::remove_file(&staging),
            )
        })?;
        (size, sha256, mime)
    };
    let completed_at = now_ms();
    let download_quality = item
        .get("download_quality")
        .and_then(Value::as_str)
        .unwrap_or("best_available");
    let outputs = json!({"schema_version":1,"request_id":job.request_id,"project_id":job.project_id,"provider":job.provider,"source_request_id":params.source_request_id,"media_id":params.media_id,"download_quality":download_quality,"resumed_verified_file":resumed_verified_file,"file_name":file_name,"path":destination.display().to_string(),"size_bytes":size,"sha256":sha256,"source_url":item["source_url"],"mime_type":mime});
    let operation = operation_for_job(job, request, &outputs, "completed", None, completed_at);
    let artifact = ArtifactRecord {
        artifact_id: format!("sites-{}-media", job.job_id.replace('-', "")),
        project_id: job.project_id.clone(),
        tool_id: TOOL_ID.to_owned(),
        kind: if mime.starts_with("video/") {
            "video"
        } else {
            "image"
        }
        .to_owned(),
        name: file_name,
        mime_type: mime,
        storage_ref: destination.display().to_string(),
        sha256: sha256.clone(),
        prompt: None,
        metadata: json!({"operationId":operation.operation_id,"provider":job.provider,"sourceRequestId":params.source_request_id,"mediaId":params.media_id,"sourceUrl":item["source_url"],"sizeBytes":size,"downloadQuality":download_quality,"original":download_quality == "original"}),
        created_at_ms: completed_at,
        updated_at_ms: completed_at,
    };
    if let Err(error) = database.finish_site_job(
        &job.job_id,
        &operation,
        std::slice::from_ref(&artifact),
        &outputs,
        "completed",
        "Fichier original vérifié et inscrit aux artefacts du projet.",
        None,
    ) {
        return Err(cleanup_after_failure(
            error,
            "Retrait du fichier média non inscrit impossible.",
            fs::remove_file(&destination),
        ));
    }
    Ok(())
}

pub fn run_job(job_id: &str) -> Result<(), String> {
    let mut database = Database::open()?;
    let job = database.connection.query_row(
        "SELECT job_id,request_id,project_id,provider,action,status,status_message,failure_code,outputs_json,submission_uncertain,created_at_ms,started_at_ms,completed_at_ms FROM site_jobs WHERE job_id=?1", [job_id], row_to_site_job,
    ).map_err(|error| format!("Tâche Sites à exécuter introuvable : {error}"))?;
    if job.status != "running" {
        return Err(format!(
            "La tâche Sites {} n’est pas au statut running.",
            job.request_id
        ));
    }
    let request = load_job_request(&database, job_id)?;
    let action = validate_action(&request)?;
    let execution = match action {
        ValidatedAction::Search(params) => execute_search(&mut database, &job, &request, params),
        ValidatedAction::Download(params) => {
            execute_download(&mut database, &job, &request, params)
        }
        ValidatedAction::Unsupported => {
            Err("unavailable_adapter_not_verified: ce parcours n’est pas activé.".to_owned())
        }
    };
    match execution {
        Ok(()) => Ok(()),
        Err(error) => {
            let (pause, cancel) = request_flags(&database, job_id).map_err(|secondary| {
                combine_secondary_error(
                    &error,
                    "Lecture des indicateurs pause/annulation impossible.",
                    &secondary,
                )
            })?;
            if cancel {
                stop_job(
                    &mut database,
                    job_id,
                    "cancelled",
                    "Tâche annulée après la fin du bloc réseau courant.",
                )
                .map_err(|secondary| {
                    combine_secondary_error(
                        &error,
                        "Enregistrement de l’annulation impossible.",
                        &secondary,
                    )
                })?;
                return Ok(());
            }
            if pause {
                stop_job(
                    &mut database,
                    job_id,
                    "paused",
                    "Tâche mise en pause après la fin du bloc réseau courant; elle peut reprendre sans double soumission.",
                )
                .map_err(|secondary| {
                    combine_secondary_error(
                        &error,
                        "Enregistrement de la pause impossible.",
                        &secondary,
                    )
                })?;
                return Ok(());
            }
            let code = SiteJobFailureCode::from_error_message(&error);
            let completed = now_ms();
            let outputs = json!({"schema_version":1,"failure_code":code.as_str(),"message":error});
            let operation = operation_for_job(
                &job,
                &request,
                &outputs,
                "failed",
                Some(error.clone()),
                completed,
            );
            let save = database.finish_site_job(
                job_id,
                &operation,
                &[],
                &outputs,
                "failed",
                &error,
                Some(code.as_str()),
            );
            save.map_err(|save_error| {
                format!("{error} Enregistrement du statut en échec impossible : {save_error}")
            })
        }
    }
}

pub fn run_job_under_shared_scheduler(job_id: &str) -> Result<(), String> {
    validate_id(job_id, "job_id", 80)?;
    let executable = std::env::current_exe()
        .map_err(|error| format!("Binaire Desktop introuvable pour le worker Sites : {error}"))?;
    let root = executable
        .ancestors()
        .find(|candidate| {
            candidate.join("tools/resource-scheduler.mjs").is_file()
                && candidate
                    .join("native/track-content-desktop/sites-resource-supervisor.mjs")
                    .is_file()
        })
        .ok_or_else(|| {
            format!(
                "Le scheduler partagé ou son superviseur Sites manque près de {}.",
                executable.display()
            )
        })?;
    let node = root.join("runtime/node.exe");
    let mut command = if node.is_file() {
        std::process::Command::new(node)
    } else if cfg!(debug_assertions) {
        std::process::Command::new("node")
    } else {
        return Err(format!(
            "Runtime Desktop incomplet : Node.js embarqué absent de {}.",
            node.display()
        ));
    };
    let output = command
        .arg(root.join("native/track-content-desktop/sites-resource-supervisor.mjs"))
        .arg("--binary")
        .arg(executable.as_os_str())
        .arg("--job-id")
        .arg(job_id)
        .current_dir(root)
        .output()
        .map_err(|error| format!("Impossible de démarrer le scheduler partagé Sites : {error}"))?;
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if message.is_empty() {
            format!(
                "Le worker Sites supervisé a échoué avec le code {}.",
                output.status
            )
        } else {
            message
        });
    }
    Ok(())
}

pub struct Workspace {
    pub selected_provider: String,
    favorites: FavoritesManager,
    address: String,
    address_edited: bool,
    search_query: String,
    search_media_type: String,
    api_key_input: String,
    open_requested: bool,
    pending_navigation: Option<String>,
    jobs: Vec<SiteJob>,
    jobs_project_id: String,
    worker: Option<(String, std::sync::mpsc::Receiver<Result<(), String>>)>,
    last_poll: std::time::Instant,
    last_job_refresh: std::time::Instant,
    last_database_error: Option<(String, String, std::time::Instant)>,
    last_notice: Option<String>,
    last_error: Option<String>,
    database_error_message: Option<String>,
    #[cfg(windows)]
    browser: EmbeddedBrowser,
    #[cfg(windows)]
    flow_browser: flow_browser::FlowBrowser,
    #[cfg(windows)]
    flow_mode: bool,
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            selected_provider: "meta-ai".to_owned(),
            favorites: FavoritesManager::default(),
            address: String::new(),
            address_edited: false,
            search_query: String::new(),
            search_media_type: "videos".to_owned(),
            api_key_input: String::new(),
            open_requested: false,
            pending_navigation: None,
            jobs: Vec::new(),
            jobs_project_id: String::new(),
            worker: None,
            last_poll: std::time::Instant::now(),
            last_job_refresh: std::time::Instant::now(),
            last_database_error: None,
            last_notice: None,
            last_error: None,
            database_error_message: None,
            #[cfg(windows)]
            browser: EmbeddedBrowser::default(),
            #[cfg(windows)]
            flow_browser: flow_browser::FlowBrowser::default(),
            #[cfg(windows)]
            flow_mode: false,
        }
    }
}

impl Workspace {
    fn navigation_controls_enabled(&self) -> bool {
        #[cfg(windows)]
        {
            navigation_controls_enabled(self.flow_browser.navigation_locked())
        }
        #[cfg(not(windows))]
        {
            true
        }
    }

    fn request_browser_open(&mut self) {
        if self.address.trim().is_empty() {
            self.address = self.favorites.selected_url().unwrap_or_default();
        }
        #[cfg(windows)]
        if !self.address_edited
            && normalize_navigation_url(&self.address)
                .ok()
                .is_some_and(|url| url.host_str() == Some("accounts.google.com"))
            && let Some(favorite) = self.favorites.selected_url()
            && let Some(destination) = flow_browser::destination(&favorite)
        {
            self.address = destination;
        }
        self.open_requested = true;
    }

    #[cfg(windows)]
    fn browser_navigation_ui(
        &mut self,
        ui: &mut egui::Ui,
        host: &mut EmbeddedWebViewHost,
        compact: bool,
    ) {
        for (label, tooltip) in [("←", "Retour"), ("→", "Avancer"), ("↻", "Recharger")] {
            let button = egui::Button::new(label);
            let button = if compact { button.small() } else { button };
            let response = ui.add_enabled(
                !self.flow_mode || self.flow_browser.navigation_ready(),
                button,
            );
            let response = response.on_hover_text(if self.flow_mode { tooltip } else { tooltip });
            if response.clicked() {
                let result = match label {
                    "←" if self.flow_mode => self.flow_browser.navigation("back"),
                    "→" if self.flow_mode => self.flow_browser.navigation("forward"),
                    _ if self.flow_mode => self.flow_browser.navigation("reload"),
                    "←" => self.browser.back(host),
                    "→" => self.browser.forward(host),
                    _ => self.browser.reload(host),
                };
                if let Err(error) = result {
                    self.last_error = Some(error);
                }
            }
        }
    }

    #[cfg(feature = "gui-diagnostics")]
    pub fn prepare_diagnostic_favorites_manager_open(&mut self) {
        self.favorites.prepare_diagnostic_manager_open();
    }

    #[cfg(feature = "gui-diagnostics")]
    pub fn prepare_diagnostic_favorites_unavailable(&mut self) {
        self.favorites.prepare_diagnostic_unavailable();
    }

    #[cfg(all(windows, feature = "gui-diagnostics"))]
    pub fn prepare_diagnostic_flow_toolbar(&mut self) {
        self.flow_browser.prepare_diagnostic_flow_toolbar();
        self.flow_mode = true;
        self.address = "https://flow.google.com/".to_owned();
    }

    #[cfg(all(windows, feature = "gui-diagnostics"))]
    pub fn prepare_diagnostic_browser(&mut self, url: &str) {
        self.flow_browser.prepare_diagnostic_controlled();
        self.address = url.to_owned();
        self.request_browser_open();
    }

    #[cfg(all(windows, feature = "gui-diagnostics"))]
    pub fn diagnostic_browser_placement(&self) -> Result<Option<Value>, String> {
        self.flow_browser.diagnostic_placement()
    }

    #[cfg(all(windows, feature = "gui-diagnostics"))]
    pub fn diagnostic_flow_browser_state(&self) -> Value {
        serde_json::json!({
            "flow": self.flow_browser.diagnostic_state(),
            "last_error": self.last_error
        })
    }

    fn ensure_favorites_loaded(&mut self) {
        match self.favorites.ensure_loaded() {
            Ok(()) => self.clear_database_error("favorites-load"),
            Err(error) => self.report_database_error("favorites-load", error),
        }
    }

    fn apply_favorites_outcome(&mut self, outcome: FavoritesOutcome) {
        if outcome.changed {
            match self.favorites.persist() {
                Ok(()) => {
                    self.clear_database_error("favorites-save");
                    self.last_notice = Some("Favoris enregistrés sur cet appareil.".to_owned());
                }
                Err(error) => self.report_database_error("favorites-save", error),
            }
        }
        if let Some(message) = outcome.message {
            self.last_notice = Some(message);
        }
        if let Some(url) = outcome.open_url {
            self.address = url;
            self.address_edited = false;
            self.open_requested = true;
            self.last_error = None;
        }
    }

    fn report_database_error(&mut self, category: &str, error: impl std::fmt::Display) {
        let detail = error.to_string();
        let message = format!("Base Sites · {category} : {detail}");
        self.database_error_message = Some(message.clone());
        let should_report = self.last_database_error.as_ref().is_none_or(
            |(last_category, last_detail, last_reported)| {
                last_category != category
                    || last_detail != &detail
                    || last_reported.elapsed() >= Duration::from_secs(15)
            },
        );
        if should_report {
            self.last_error = Some(message);
            self.last_database_error =
                Some((category.to_owned(), detail, std::time::Instant::now()));
        }
    }

    fn clear_database_error(&mut self, category: &str) {
        if self
            .last_database_error
            .as_ref()
            .is_some_and(|(last_category, _, _)| last_category == category)
        {
            self.database_error_message = None;
            if let Some((last_category, last_detail, _)) = self.last_database_error.take() {
                let message = format!("Base Sites · {last_category} : {last_detail}");
                if self.last_error.as_deref() == Some(message.as_str()) {
                    self.last_error = None;
                }
            }
        }
    }

    pub fn poll(&mut self, ctx: &egui::Context, project_id: &str) -> Option<String> {
        #[cfg(windows)]
        if let Err(error) = self.flow_browser.poll(project_id) {
            self.last_error = Some(error);
        }
        #[cfg(windows)]
        if !self.address_edited
            && self.pending_navigation.is_none()
            && !self.open_requested
            && let Some(page) = self.flow_browser.current_page()
        {
            self.address = page.to_owned();
        }
        if let Some((job_id, receiver)) = &self.worker {
            match receiver.try_recv() {
                Ok(Ok(())) => {
                    self.last_notice = Some(format!("Tâche Sites {job_id} terminée."));
                    let task_error_prefix = format!("Tâche Sites {job_id} ·");
                    if self
                        .last_error
                        .as_deref()
                        .is_some_and(|message| message.starts_with(&task_error_prefix))
                    {
                        self.last_error = None;
                    }
                    self.worker = None;
                }
                Ok(Err(error)) => {
                    self.last_error = Some(match fail_supervisor_job(job_id, &error) {
                        Ok(()) => format!("Tâche Sites {job_id} · {error}"),
                        Err(persist_error) => format!(
                            "Tâche Sites {job_id} · {error} · statut durable incertain : l’échec du job n’a pas pu être enregistré dans SQLite ({persist_error})."
                        ),
                    });
                    self.worker = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.last_error =
                        Some("Le worker Sites s’est arrêté sans reçu de fin.".to_owned());
                    self.worker = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        let mut opened_provider = None;
        if self.last_poll.elapsed() >= Duration::from_millis(800) {
            self.last_poll = std::time::Instant::now();
            match Database::open() {
                Ok(mut database) => {
                    self.clear_database_error("open");
                    match take_open_request(&mut database) {
                        Ok(Some(provider_id)) => {
                            self.clear_database_error("open-request");
                            self.selected_provider = provider_id.clone();
                            self.address = provider(&provider_id)
                                .map(|entry| entry.url.to_owned())
                                .unwrap_or_default();
                            self.address_edited = false;
                            self.open_requested = true;
                            opened_provider = Some(provider_id);
                        }
                        Ok(None) => self.clear_database_error("open-request"),
                        Err(error) => self.report_database_error("open-request", error),
                    }
                    if self.worker.is_none() {
                        match claim_next_job(&mut database) {
                            Ok(Some(job)) => {
                                self.clear_database_error("claim-job");
                                let job_id = job.job_id.clone();
                                let worker_job_id = job_id.clone();
                                let (tx, rx) = std::sync::mpsc::channel();
                                std::thread::spawn(move || {
                                    let _ = tx.send(run_job_under_shared_scheduler(&worker_job_id));
                                });
                                self.worker = Some((job_id, rx));
                            }
                            Ok(None) => self.clear_database_error("claim-job"),
                            Err(error) => self.report_database_error("claim-job", error),
                        }
                    }
                }
                Err(error) => self.report_database_error("open", error),
            }
        }
        if self.jobs_project_id != project_id
            || self.last_job_refresh.elapsed() >= Duration::from_millis(1200)
        {
            self.last_job_refresh = std::time::Instant::now();
            self.jobs_project_id = project_id.to_owned();
            if project_id.trim().is_empty() {
                self.jobs = Vec::new();
            } else {
                let result = match Database::open() {
                    Ok(database) => {
                        self.clear_database_error("open");
                        match list_jobs(&database, project_id) {
                            Ok(jobs) => {
                                self.clear_database_error("list-jobs");
                                Ok(jobs)
                            }
                            Err(error) => Err(("list-jobs", error)),
                        }
                    }
                    Err(error) => Err(("open", error)),
                };
                match result {
                    Ok(jobs) => self.jobs = jobs,
                    Err((category, error)) => self.report_database_error(category, error),
                }
            }
        }
        ctx.request_repaint_after(Duration::from_millis(350));
        opened_provider
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, project_id: &str) {
        egui::ScrollArea::vertical()
            .id_salt("sites-media-workspace")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.heading("Sites et médias");
                ui.label("Recherche de vidéos et d’images pour le projet actif.");
                ui.small("Navigateur, favoris et sélection Flow : panneau droit → Navigateur.");
                ui.add_space(8.0);
                if project_id.trim().is_empty() {
                    ui.colored_label(
                        crate::ui_theme::warning(ui),
                        "Sélectionne un projet natif avant de rechercher ou d’enregistrer des médias.",
                    );
                    ui.add_space(6.0);
                }

                if ui.available_width() >= 960.0 {
                    ui.columns(2, |columns| {
                        crate::ui_theme::workspace_panel(&mut columns[0], |panel| {
                            self.search_panel(panel, project_id)
                        });
                        crate::ui_theme::workspace_panel(&mut columns[1], |panel| {
                            self.tasks_panel(panel, project_id)
                        });
                    });
                } else {
                    crate::ui_theme::workspace_panel(ui, |panel| {
                        self.search_panel(panel, project_id)
                    });
                    ui.add_space(10.0);
                    crate::ui_theme::workspace_panel(ui, |panel| {
                        self.tasks_panel(panel, project_id)
                    });
                }
            });
    }

    /// Renders Sites favorites and the owned Chromium component in the right dock.
    pub fn compact_browser_ui(
        &mut self,
        ui: &mut egui::Ui,
        host: &mut EmbeddedWebViewHost,
        reserve_resize_grip: Option<crate::layout::DockPosition>,
    ) -> Option<egui::Rect> {
        self.ensure_favorites_loaded();
        let navigation_enabled = self.navigation_controls_enabled();
        let mut favorites_outcome = FavoritesOutcome::default();
        ui.add_enabled_ui(navigation_enabled, |ui| {
            ui.horizontal_wrapped(|ui| {
                favorites_outcome = self.favorites.render_toolbar(ui, &self.address);
                if ui.button("Ouvrir").clicked() {
                    self.request_browser_open();
                }
                #[cfg(windows)]
                self.browser_navigation_ui(ui, host, true);
            });
        });
        self.apply_favorites_outcome(favorites_outcome);
        let mut favorites_outcome = FavoritesOutcome::default();
        ui.add_enabled_ui(navigation_enabled, |ui| {
            favorites_outcome = self.favorites.render_manager(ui.ctx(), &self.address);
        });
        self.apply_favorites_outcome(favorites_outcome);
        #[cfg(windows)]
        let media_controls_inline =
            flow_media_controls_inline(self.flow_mode, ui.available_width());
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                #[cfg(windows)]
                if media_controls_inline {
                    self.flow_browser.media_toolbar_buttons_rtl_ui(ui);
                }

                // Allocate the actual buttons before the TextEdit. The address
                // uses whatever width remains, keeping the dock stable while its
                // resize handle is dragged.
                let go = ui
                    .add_enabled(navigation_enabled, egui::Button::new("Aller"))
                    .clicked();
                let response = ui.add_sized(
                    egui::vec2(ui.available_width().max(0.0), ui.spacing().interact_size.y),
                    egui::TextEdit::singleline(&mut self.address)
                        .hint_text("Adresse de destination · https://exemple.com")
                        .interactive(navigation_enabled),
                );
                self.address_edited |= response.changed();
                if go
                    || (response.lost_focus()
                        && ui.input(|input| input.key_pressed(egui::Key::Enter)))
                {
                    self.pending_navigation = Some(self.address.clone());
                }
            });
        });
        ui.small("Navigation sur tous les domaines en HTTP ou HTTPS.");
        #[cfg(windows)]
        if self.flow_mode {
            if media_controls_inline {
                self.flow_browser.controls_status_ui(ui);
            } else {
                self.flow_browser.controls_ui(ui);
            }
        } else {
            ui.small(&self.browser.status);
            if self.browser.automation_suspended {
                ui.colored_label(
                    crate::ui_theme::warning(ui),
                    "Navigation de page détectée; le contrôle automatisé est suspendu.",
                );
            }
        }
        if let Some(error) = self.last_error.as_deref() {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        ui.add_space(6.0);

        let available = ui.available_size_before_wrap().max(egui::Vec2::ZERO);
        let response = ui.allocate_response(available, egui::Sense::hover());
        #[cfg(windows)]
        if !host.has_view(Surface::Sites) || !self.browser.was_opened {
            let painter = ui.painter_at(response.rect);
            painter.rect_filled(response.rect, 5.0, ui.visuals().faint_bg_color);
            painter.rect_stroke(
                response.rect,
                5.0,
                ui.visuals().widgets.noninteractive.bg_stroke,
                egui::StrokeKind::Inside,
            );
            painter.text(
                response.rect.center(),
                egui::Align2::CENTER_CENTER,
                if self.flow_mode {
                    self.flow_browser.status()
                } else {
                    "Choisis un favori ou saisis une adresse Web."
                },
                egui::FontId::proportional(14.0),
                ui.visuals().text_color(),
            );
        }
        #[cfg(not(windows))]
        {
            ui.painter().text(
                response.rect.center(),
                egui::Align2::CENTER_CENTER,
                "La vue WebView2 est disponible dans la cible Windows.",
                egui::FontId::proportional(14.0),
                ui.visuals().text_color(),
            );
        }
        #[cfg(windows)]
        {
            // The CEF child HWND receives native pointer input above egui.
            // Keep the SidePanel's drag target clear when this browser is docked.
            let mut browser_rect = response.rect;
            if let Some(dock) = reserve_resize_grip {
                let inset = ui.style().interaction.resize_grab_radius_side + 2.0;
                match dock {
                    crate::layout::DockPosition::Right => {
                        browser_rect.min.x = (browser_rect.min.x + inset).min(browser_rect.max.x);
                    }
                    crate::layout::DockPosition::Bottom => {
                        browser_rect.min.y = (browser_rect.min.y + inset).min(browser_rect.max.y);
                    }
                }
            }
            Some(browser_rect)
        }
        #[cfg(not(windows))]
        {
            None
        }
    }

    fn search_panel(&mut self, ui: &mut egui::Ui, project_id: &str) {
        ui.heading("Recherche de médias");
        ui.label("Trouve des vidéos ou des images avec le fournisseur sélectionné.");
        let mut selected_provider = self.selected_provider.clone();
        ui.horizontal(|ui| {
            ui.label("Fournisseur d’agent");
            egui::ComboBox::from_id_salt("sites-agent-provider")
                .selected_text(
                    provider(&selected_provider)
                        .map(|item| item.title)
                        .unwrap_or("Choisir"),
                )
                .show_ui(ui, |ui| {
                    for item in PROVIDERS {
                        ui.selectable_value(&mut selected_provider, item.id.to_owned(), item.title);
                    }
                });
        });
        if selected_provider != self.selected_provider {
            self.selected_provider = selected_provider;
            self.api_key_input.clear();
        }
        ui.small("La navigation Web et les favoris sont dans le panneau droit, onglet Navigateur.");
        match self.selected_provider.as_str() {
            "pexels" | "pixabay" => {
                let key_status = api_key_saved(&self.selected_provider)
                    .map(|saved| {
                        if saved {
                            "clé enregistrée dans Windows"
                        } else {
                            "clé API absente"
                        }
                    })
                    .unwrap_or("Gestionnaire Windows indisponible");
                ui.small(key_status);
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.api_key_input).password(true).hint_text("clé API").desired_width((ui.available_width() - 100.0).max(80.0)));
                    if ui.button("Enregistrer").clicked() {
                        match save_api_key(&self.selected_provider, &self.api_key_input) {
                            Ok(()) => { self.api_key_input.clear(); self.last_notice = Some("Clé stockée dans le Gestionnaire d’informations d’identification Windows.".to_owned()); self.last_error = None; }
                            Err(error) => self.last_error = Some(error),
                        }
                    }
                });
                if ui.small_button("Supprimer la clé enregistrée").clicked() {
                    match delete_api_key(&self.selected_provider) {
                        Ok(()) => {
                            self.last_notice =
                                Some("Clé API supprimée du Gestionnaire Windows.".to_owned())
                        }
                        Err(error) => self.last_error = Some(error),
                    }
                }
                ui.separator();
                ui.label("Recherche média par API officielle");
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("sites-media-type")
                        .selected_text(if self.search_media_type == "photos" {
                            "Images"
                        } else {
                            "Vidéos"
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut self.search_media_type,
                                "videos".to_owned(),
                                "Vidéos",
                            );
                            ui.selectable_value(
                                &mut self.search_media_type,
                                "photos".to_owned(),
                                "Images",
                            );
                        });
                });
                ui.add(
                    egui::TextEdit::singleline(&mut self.search_query)
                        .hint_text("termes de recherche")
                        .desired_width(ui.available_width()),
                );
                if ui
                    .add_enabled(
                        !project_id.is_empty() && !self.search_query.trim().is_empty(),
                        egui::Button::new("Rechercher via l’API"),
                    )
                    .clicked()
                {
                    let request = SiteRequest {
                        schema_version: 1,
                        request_id: format!("desktop-{}", uuid::Uuid::new_v4().simple()),
                        project_id: project_id.to_owned(),
                        provider: self.selected_provider.clone(),
                        action: "media.search".to_owned(),
                        params: json!({"media_type":self.search_media_type,"query":self.search_query,"per_page":20}),
                    };
                    match submit_request(request) {
                        Ok(result) if result["cache_hit"] == true => {
                            self.last_notice = Some(format!(
                                "Résultats récents réutilisés ({}) sans nouvel appel API.",
                                result["cached_from_request_id"].as_str().unwrap_or("cache")
                            ));
                            self.last_error = None;
                        }
                        Ok(_) => {
                            self.last_notice = Some(
                                "Recherche mise en file; le scheduler partagé la lancera."
                                    .to_owned(),
                            );
                            self.last_error = None;
                        }
                        Err(error) => self.last_error = Some(error),
                    }
                }
            }
            "meta-ai" => {
                ui.label("Connecte-toi dans le Navigateur du panneau droit. L’envoi de prompts et la récupération des originaux restent désactivés jusqu’à la validation du parcours connecté.");
            }
            "google-flow" => {
                ui.label("Ouvre le favori Google Flow dans le Navigateur du panneau droit. La génération par agent reste désactivée jusqu’à validation du projet, du quota gratuit et du téléchargement MP4.");
            }
            "google-vids" => {
                ui.label("Connecte-toi à Google Vids dans le Navigateur du panneau droit. La préparation et l’export par l’agent restent à valider avant activation.");
            }
            _ => {}
        }
        if let Some(error) = &self.last_error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(error) = &self.database_error_message {
            if self.last_error.as_deref() != Some(error.as_str()) {
                ui.colored_label(crate::ui_theme::error(ui), error);
            }
        }
        if let Some(notice) = &self.last_notice {
            ui.small(notice);
        }
        ui.separator();
    }

    fn tasks_panel(&mut self, ui: &mut egui::Ui, project_id: &str) {
        ui.horizontal(|ui| {
            ui.label("Tâches");
            if self.worker.is_some() {
                ui.spinner();
            }
        });
        egui::ScrollArea::vertical().id_salt("sites-recent-jobs").auto_shrink([false, false]).show(ui, |ui| {
            if self.jobs.is_empty() { ui.small("Aucune tâche pour ce projet."); }
            for job in self.jobs.clone() {
                crate::ui_theme::workspace_panel(ui, |ui| {
                    ui.label(format!("{} · {}", job.provider, job.action));
                    ui.label(format!("{} · {}", job.status, job.request_id));
                    ui.small(&job.status_message);
                    ui.horizontal_wrapped(|ui| {
                        match job.status.as_str() {
                            "queued" | "running" => {
                                if ui.small_button("Pause").clicked() {
                                    match transition_job(&job.request_id, "pause") {
                                        Ok(_) => self.last_notice = Some("Pause demandée.".to_owned()),
                                        Err(error) => self.last_error = Some(error),
                                    }
                                }
                            }
                            "paused" | "interrupted" => { if ui.small_button("Reprendre").clicked() { match transition_job(&job.request_id, "resume") { Ok(_) => self.last_notice = Some("Reprise demandée.".to_owned()), Err(error) => self.last_error = Some(error) } } }
                            _ => {}
                        }
                        if matches!(job.status.as_str(), "queued" | "running" | "paused" | "pause_requested" | "interrupted") {
                            if ui.small_button("Annuler").clicked() { match transition_job(&job.request_id, "cancel") { Ok(_) => self.last_notice = Some("Annulation demandée.".to_owned()), Err(error) => self.last_error = Some(error) } }
                        }
                    });
                    if job.action == "media.search" && job.status == "completed" {
                        if let Some(items) = job.outputs.as_ref().and_then(|outputs| outputs.get("items")).and_then(Value::as_array) {
                            ui.small(format!("{} résultat(s)", items.len()));
                            for item in items.iter().take(6) {
                                let media_id = item.get("id").and_then(Value::as_str).unwrap_or_default();
                                let title = item.get("title").and_then(Value::as_str).unwrap_or(media_id);
                                ui.horizontal(|ui| {
                                    ui.label(title);
                                    if ui.small_button("Télécharger l’original").clicked() && !project_id.is_empty() {
                                        let download = SiteRequest {
                                            schema_version: 1,
                                            request_id: format!("desktop-{}", uuid::Uuid::new_v4().simple()),
                                            project_id: project_id.to_owned(), provider: job.provider.clone(), action: "media.download".to_owned(),
                                            params: json!({"source_request_id":job.request_id,"media_id":media_id}),
                                        };
                                        match submit_request(download) { Ok(_) => self.last_notice = Some("Téléchargement original mis en file.".to_owned()), Err(error) => self.last_error = Some(error) }
                                    }
                                });
                            }
                        }
                    }
                });
            }
        });
    }

    pub fn take_imported_project(&mut self) -> Option<String> {
        #[cfg(windows)]
        {
            return self.flow_browser.take_imported_project();
        }
        #[cfg(not(windows))]
        {
            None
        }
    }

    pub fn media_import_busy(&self) -> bool {
        #[cfg(windows)]
        {
            return self.flow_browser.import_busy();
        }
        #[cfg(not(windows))]
        {
            false
        }
    }

    pub fn take_project_media_request(&mut self) -> Option<(String, Option<String>)> {
        #[cfg(windows)]
        {
            return self.flow_browser.take_project_media_request();
        }
        #[cfg(not(windows))]
        {
            None
        }
    }

    pub fn take_project_selection_request(&mut self) -> bool {
        #[cfg(windows)]
        {
            return self.flow_browser.take_project_selection_request();
        }
        #[cfg(not(windows))]
        {
            false
        }
    }

    #[cfg(windows)]
    pub fn sync_browser(
        &mut self,
        ctx: &egui::Context,
        frame: &eframe::Frame,
        visible: bool,
        rect: Option<egui::Rect>,
        host: &mut EmbeddedWebViewHost,
    ) {
        if !visible {
            self.browser.sync(false, None, host);
            if let Err(error) = self.flow_browser.sync(ctx, frame, false, None) {
                self.last_error = Some(error);
            }
            return;
        }
        let previous_error = self.last_error.clone();
        let request = self
            .pending_navigation
            .as_deref()
            .or_else(|| self.open_requested.then_some(self.address.as_str()));
        if let Some(request) = request {
            if let Some(destination) = flow_browser::destination(request) {
                self.pending_navigation = None;
                self.open_requested = false;
                self.flow_mode = true;
                self.address = destination;
                self.address_edited = false;
                host.suspend(Surface::Sites);
                self.last_error = self.flow_browser.open(&self.address).err();
            } else {
                if self.flow_mode
                    && let Err(error) = normalize_navigation_url(request)
                {
                    self.pending_navigation = None;
                    self.open_requested = false;
                    self.last_error = Some(error);
                    ctx.request_repaint();
                    return;
                }
                self.flow_mode = false;
            }
        }
        let popup_open = egui::Popup::is_any_open(ctx)
            || ctx.memory(|memory| memory.top_modal_layer().is_some())
            || self.favorites.manager_is_open();
        if let Err(error) = self
            .flow_browser
            .sync(ctx, frame, self.flow_mode && !popup_open, rect)
        {
            self.last_error = Some(error);
        }
        if self.flow_mode {
            self.browser.sync(false, None, host);
            if self.last_error != previous_error {
                ctx.request_repaint();
            }
            return;
        }
        if self.browser.was_opened
            && !host.has_view(Surface::Sites)
            && !self.open_requested
            && self.pending_navigation.is_none()
        {
            self.address = if self.browser.current_url.is_empty() {
                provider(&self.selected_provider)
                    .map(|entry| entry.url.to_owned())
                    .unwrap_or_default()
            } else {
                self.browser.current_url.clone()
            };
            self.address_edited = false;
            self.open_requested = true;
        }
        if let Some(url) = self.pending_navigation.take() {
            let result = if host.has_view(Surface::Sites) {
                self.browser.navigate(&url, host)
            } else if let Some(rect) = rect {
                self.browser.open(frame, &url, rect, host)
            } else {
                Err("La zone de la vue intégrée n’a pas pu être calculée.".to_owned())
            };
            match result {
                Ok(()) => {
                    self.address_edited = false;
                    self.last_error = None;
                }
                Err(error) => self.last_error = Some(error),
            }
        }
        if self.open_requested {
            self.open_requested = false;
            if let Some(rect) = rect {
                let result = if host.has_view(Surface::Sites) {
                    self.browser.navigate(&self.address, host)
                } else {
                    self.browser.open(frame, &self.address, rect, host)
                };
                if let Err(error) = result {
                    self.last_error = Some(error);
                } else {
                    self.last_error = None;
                }
            } else {
                self.last_error =
                    Some("La zone de la vue intégrée n’a pas pu être calculée.".to_owned());
            }
        }
        self.browser.sync(true, rect, host);
        if !self.address_edited && !self.browser.current_url.is_empty() {
            self.address = self.browser.current_url.clone();
        }
        if self.last_error != previous_error {
            ctx.request_repaint();
        }
    }

    #[cfg(not(windows))]
    pub fn sync_browser(
        &mut self,
        _ctx: &egui::Context,
        _frame: &eframe::Frame,
        _visible: bool,
        _rect: Option<egui::Rect>,
        _host: &mut EmbeddedWebViewHost,
    ) {
    }
}

#[cfg(windows)]
pub struct EmbeddedBrowser {
    context: Option<wry::WebContext>,
    event_tx: std::sync::mpsc::Sender<BrowserEvent>,
    event_rx: std::sync::mpsc::Receiver<BrowserEvent>,
    pub current_url: String,
    pub status: String,
    pub automation_suspended: bool,
    last_programmatic_url: Option<String>,
    was_opened: bool,
}

#[cfg(windows)]
enum BrowserEvent {
    Navigated(String),
    NavigationBlocked(String),
    Popup(String),
    DownloadStarted(String),
    DownloadBlocked(String),
    Download(String, Option<String>, bool),
}

#[cfg(windows)]
impl Default for EmbeddedBrowser {
    fn default() -> Self {
        let (event_tx, event_rx) = std::sync::mpsc::channel();
        Self {
            context: None,
            event_tx,
            event_rx,
            current_url: String::new(),
            status: "WebView2 n’est pas encore initialisé.".to_owned(),
            automation_suspended: false,
            last_programmatic_url: None,
            was_opened: false,
        }
    }
}

#[cfg(windows)]
impl EmbeddedBrowser {
    pub fn navigate(&mut self, url: &str, host: &EmbeddedWebViewHost) -> Result<(), String> {
        let parsed = normalize_navigation_url(url)?;
        let view = host
            .view(Surface::Sites)
            .ok_or_else(|| "Ouvre d’abord un site dans la vue intégrée.".to_owned())?;
        view.load_url(parsed.as_str())
            .map_err(|error| format!("Navigation intégrée refusée par WebView2 : {error}"))?;
        self.last_programmatic_url = Some(parsed.to_string());
        self.status = format!(
            "Navigation vers {} demandée.",
            parsed.host_str().unwrap_or("site")
        );
        Ok(())
    }

    pub fn open(
        &mut self,
        frame: &eframe::Frame,
        initial_url: &str,
        rect: egui::Rect,
        host: &mut EmbeddedWebViewHost,
    ) -> Result<(), String> {
        let runtime_version = check_webview_runtime()?;
        let initial_url = normalize_navigation_url(initial_url)?;
        let local_app_data = crate::desktop_data::local_root_os()
            .map(PathBuf::from)
            .ok_or_else(|| {
                "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR) : le profil WebView2 local ne peut pas être créé.".to_owned()
            })?;
        let profile = local_app_data
            .join("TrackContent")
            .join("Desktop")
            .join("sites-profile");
        let profile_label = profile.display().to_string();
        fs::create_dir_all(&profile).map_err(|error| {
            format!(
                "Impossible de créer le profil WebView2 {} : {error}",
                profile.display()
            )
        })?;
        let mut context = self
            .context
            .take()
            .unwrap_or_else(|| wry::WebContext::new(Some(profile)));
        let nav_tx = self.event_tx.clone();
        let blocked_tx = self.event_tx.clone();
        let popup_tx = self.event_tx.clone();
        let download_started_tx = self.event_tx.clone();
        let download_completed_tx = self.event_tx.clone();
        let downloads = local_app_data
            .join("TrackContent")
            .join("Desktop")
            .join("site-downloads");
        fs::create_dir_all(&downloads).map_err(|error| {
            format!("Dossier temporaire de téléchargement WebView2 indisponible : {error}")
        })?;
        let builder = wry::WebViewBuilder::new_with_web_context(&mut context)
            .with_additional_browser_args(crate::browser_cdp::WEBVIEW2_BROWSER_ARGUMENTS)
            .with_url(initial_url.as_str())
            .with_bounds(crate::webview_host::browser_bounds(rect))
            .with_focused(true)
            .with_navigation_handler(move |target| {
                if normalize_navigation_url(&target).is_ok() {
                    true
                } else {
                    let _ =
                        blocked_tx.send(BrowserEvent::NavigationBlocked(safe_url_label(&target)));
                    false
                }
            })
            .with_on_page_load_handler(move |_event, target| {
                let _ = nav_tx.send(BrowserEvent::Navigated(target));
            })
            .with_new_window_req_handler(move |target, _features| {
                if normalize_navigation_url(&target).is_ok() {
                    let _ = popup_tx.send(BrowserEvent::Popup(safe_url_label(&target)));
                } else {
                    let _ = popup_tx.send(BrowserEvent::NavigationBlocked(safe_url_label(&target)));
                }
                wry::NewWindowResponse::Deny
            })
            .with_download_started_handler(move |target, suggested| {
                let basename = suggested
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("download.bin");
                let extension = Path::new(basename)
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if !matches!(
                    extension.as_str(),
                    "jpg" | "jpeg" | "png" | "webp" | "avif" | "mp4" | "webm" | "mov"
                ) {
                    let _ = download_started_tx
                        .send(BrowserEvent::DownloadBlocked(safe_url_label(&target)));
                    return false;
                }
                let stem = Path::new(basename)
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .unwrap_or("media");
                let sanitized = safe_filename(stem, &extension);
                *suggested =
                    downloads.join(format!("{}-{sanitized}", uuid::Uuid::new_v4().simple()));
                let _ = download_started_tx
                    .send(BrowserEvent::DownloadStarted(safe_url_label(&target)));
                true
            })
            .with_download_completed_handler(move |target, path, success| {
                let _ = self_dummy_browser_event(
                    &download_completed_tx,
                    safe_url_label(&target),
                    path,
                    success,
                );
            });
        let built = builder.build_as_child(frame);
        self.context = Some(context);
        let view = built.map_err(|error| format!("WebView2 ne peut pas ouvrir la page dans le profil Sites {}. Vérifie le runtime Microsoft Edge WebView2. Détail : {error}", profile_label))?;
        host.install(Surface::Sites, view);
        self.current_url = initial_url.to_string();
        self.last_programmatic_url = Some(initial_url.to_string());
        self.was_opened = true;
        self.status = format!(
            "Site ouvert dans le profil privé du logiciel (WebView2 {runtime_version}). CDP access toujours activé; endpoint disponible avec `browser cdp`.",
        );
        self.automation_suspended = false;
        Ok(())
    }

    pub fn sync(
        &mut self,
        visible: bool,
        rect: Option<egui::Rect>,
        host: &mut EmbeddedWebViewHost,
    ) {
        if !visible {
            if let Some(view) = host.view(Surface::Sites) {
                match view.url() {
                    Ok(url) => self.current_url = url,
                    Err(error) => {
                        self.status = format!(
                            "Impossible de conserver l’adresse Sites avant le changement d’écran : {error}"
                        )
                    }
                }
                host.suspend(Surface::Sites);
                self.automation_suspended = true;
            }
        } else if let Some(view) = host.view(Surface::Sites) {
            let geometry_ready = if let Some(rect) = rect {
                match view.set_bounds(crate::webview_host::browser_bounds(rect)) {
                    Ok(()) => true,
                    Err(error) => {
                        self.status =
                            format!("Impossible d’ajuster la taille de la WebView Sites : {error}");
                        false
                    }
                }
            } else {
                self.status = "La géométrie de la vue Sites est indisponible; la WebView reste masquée jusqu’au prochain rendu.".to_owned();
                false
            };
            if let Err(error) = view.set_visible(geometry_ready) {
                self.status = if geometry_ready {
                    format!("Impossible d’afficher la WebView Sites : {error}")
                } else {
                    format!("Impossible de masquer la WebView Sites sans géométrie : {error}")
                };
            }
            match view.url() {
                Ok(url) => self.current_url = url,
                Err(error) => {
                    self.status =
                        format!("Impossible de lire l’URL courante de la WebView Sites : {error}")
                }
            }
        }
        while let Ok(event) = self.event_rx.try_recv() {
            match event {
                BrowserEvent::Navigated(url) => {
                    if self.last_programmatic_url.as_deref() == Some(url.as_str()) {
                        self.last_programmatic_url = None;
                    } else {
                        self.automation_suspended = true;
                        self.status = "Navigation détectée; CDP reste actif et garde le contrôle direct de cette page.".to_owned();
                    }
                    self.current_url = url;
                }
                BrowserEvent::NavigationBlocked(url) => {
                    self.status = blocked_navigation_message(&url);
                }
                BrowserEvent::Popup(url) => {
                    self.automation_suspended = true;
                    self.status = format!(
                        "La page a demandé une fenêtre séparée ({url}); cette version conserve une seule vue et a bloqué la fenêtre. Termine la connexion dans le Navigateur du panneau droit si possible."
                    );
                }
                BrowserEvent::DownloadBlocked(url) => {
                    self.status = format!(
                        "Téléchargement bloqué depuis {url} : seuls les fichiers image et vidéo usuels sont acceptés."
                    );
                }
                BrowserEvent::DownloadStarted(url) => {
                    self.status = format!("Téléchargement WebView2 démarré depuis {url}.");
                }
                BrowserEvent::Download(url, path, success) => {
                    self.status = format!(
                        "Téléchargement WebView2 {} : {}{}",
                        if success { "terminé" } else { "interrompu" },
                        url,
                        path.map(|path| format!(
                            " · {}",
                            Path::new(&path)
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                        ))
                        .unwrap_or_default()
                    );
                }
            }
        }
    }

    pub fn back(&mut self, host: &EmbeddedWebViewHost) -> Result<(), String> {
        let view = host
            .view(Surface::Sites)
            .ok_or_else(|| "Aucune WebView Sites active pour revenir en arrière.".to_owned())?;
        view.go_back().map_err(|error| {
            format!("WebView2 n’a pas pu revenir à la page Sites précédente : {error}")
        })?;
        self.automation_suspended = true;
        Ok(())
    }
    pub fn forward(&mut self, host: &EmbeddedWebViewHost) -> Result<(), String> {
        let view = host
            .view(Surface::Sites)
            .ok_or_else(|| "Aucune WebView Sites active pour avancer.".to_owned())?;
        view.go_forward().map_err(|error| {
            format!("WebView2 n’a pas pu avancer dans l’historique Sites : {error}")
        })?;
        self.automation_suspended = true;
        Ok(())
    }
    pub fn reload(&mut self, host: &EmbeddedWebViewHost) -> Result<(), String> {
        let view = host
            .view(Surface::Sites)
            .ok_or_else(|| "Aucune WebView Sites active à recharger.".to_owned())?;
        view.reload().map_err(|error| {
            format!("WebView2 n’a pas pu recharger le fournisseur Sites : {error}")
        })?;
        self.automation_suspended = true;
        Ok(())
    }
}

#[cfg(windows)]
fn self_dummy_browser_event(
    tx: &std::sync::mpsc::Sender<BrowserEvent>,
    url: String,
    path: Option<PathBuf>,
    success: bool,
) -> Result<(), ()> {
    tx.send(BrowserEvent::Download(
        url,
        path.map(|path| path.display().to_string()),
        success,
    ))
    .map_err(|_| ())
}

#[cfg(test)]
mod tests {
    use super::{
        SiteJobFailureCode, SiteRequest, ValidatedAction, blocked_navigation_message,
        claim_next_job, cleanup_after_failure, cleanup_partial_downloads, combine_secondary_error,
        enqueue_validated, existing_request_response, get_job, hash_existing_download,
        host_allowed, normalize_navigation_url, read_search_result, recover_interrupted,
        row_to_site_job, runtime_status, safe_media_url, safe_url_label, site_project_exists,
        transition_job_in_database, validate_action, write_stream_to_staging,
    };
    use crate::storage::Database;
    use serde_json::json;
    use sha2::{Digest, Sha256};
    use std::io::{Cursor, Read};
    use std::sync::{Arc, Barrier};
    use std::time::{SystemTime, UNIX_EPOCH};

    struct FailingReader;

    impl Read for FailingReader {
        fn read(&mut self, _buffer: &mut [u8]) -> std::io::Result<usize> {
            Err(std::io::Error::new(
                std::io::ErrorKind::Other,
                "injected read failure",
            ))
        }
    }

    #[test]
    fn site_job_failure_codes_preserve_known_prefixes_and_fallback() {
        let cases = [
            ("quota_exhausted: details", "quota_exhausted"),
            ("credential_invalid: details", "credential_invalid"),
            ("provider_error: details", "provider_error"),
            (
                "unavailable_adapter_not_verified: details",
                "unavailable_adapter_not_verified",
            ),
            ("download_interrupted: details", "download_interrupted"),
            ("download_failed: details", "download_failed"),
            ("an unprefixed failure", "generation_failed"),
            ("unknown_code: details", "generation_failed"),
        ];

        for (message, expected_code) in cases {
            assert_eq!(
                SiteJobFailureCode::from_error_message(message).as_str(),
                expected_code,
                "message: {message}"
            );
        }
    }

    #[test]
    fn secondary_error_details_are_appended_without_replacing_the_primary_failure() {
        assert_eq!(
            combine_secondary_error(
                "download_interrupted: réseau arrêté",
                "Nettoyage du fichier temporaire impossible.",
                "accès refusé"
            ),
            "download_interrupted: réseau arrêté Nettoyage du fichier temporaire impossible. : accès refusé"
        );

        let missing_is_already_clean = cleanup_after_failure(
            "échec primaire".to_owned(),
            "nettoyage impossible",
            Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "déjà supprimé",
            )),
        );
        assert_eq!(missing_is_already_clean, "échec primaire");

        let cleanup_failure = cleanup_after_failure(
            "échec primaire".to_owned(),
            "nettoyage impossible",
            Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "accès refusé",
            )),
        );
        assert_eq!(
            cleanup_failure,
            "échec primaire nettoyage impossible : accès refusé"
        );
    }

    #[test]
    fn failed_download_read_keeps_the_io_cause_and_removes_its_partial_file() {
        let root = test_root();
        std::fs::create_dir_all(&root).unwrap();
        let staging = root.join("media.part");

        let error = write_stream_to_staging(FailingReader, 0, &staging, |_, _| Ok(())).unwrap_err();

        assert!(error.contains("download_interrupted"));
        assert!(error.contains("injected read failure"));
        assert!(!staging.exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    fn request(provider: &str, action: &str, params: serde_json::Value) -> SiteRequest {
        SiteRequest {
            schema_version: 1,
            request_id: "req-1".into(),
            project_id: "project-1".into(),
            provider: provider.into(),
            action: action.into(),
            params,
        }
    }

    #[test]
    fn search_requests_are_versioned_bounded_and_closed_to_unknown_fields() {
        assert!(matches!(
            validate_action(&request(
                "pexels",
                "media.search",
                json!({"media_type":"videos","query":"ocean"})
            ))
            .unwrap(),
            ValidatedAction::Search(_)
        ));
        assert!(
            validate_action(&request(
                "pexels",
                "media.search",
                json!({"media_type":"videos","query":"ocean","shell":"cmd.exe"})
            ))
            .is_err()
        );
        assert!(
            validate_action(&request(
                "pixabay",
                "media.search",
                json!({"media_type":"anything","query":"ocean"})
            ))
            .is_err()
        );
        assert!(
            validate_action(&request(
                "pixabay",
                "media.search",
                json!({"media_type":"photos","query":" "})
            ))
            .is_err()
        );
    }

    #[test]
    fn unverified_generation_requests_parse_but_remain_unavailable() {
        assert!(matches!(
            validate_action(&request(
                "meta-ai",
                "images.generate",
                json!({"prompt":"A quiet forest"})
            ))
            .unwrap(),
            ValidatedAction::Unsupported
        ));
        assert!(matches!(
            validate_action(&request(
                "google-flow",
                "videos.generate",
                json!({"prompt":"A slow camera move"})
            ))
            .unwrap(),
            ValidatedAction::Unsupported
        ));
        assert!(matches!(
            validate_action(&request(
                "google-vids",
                "videos.prepare-export",
                json!({"brief":"A short explainer"})
            ))
            .unwrap(),
            ValidatedAction::Unsupported
        ));
    }

    #[test]
    fn download_hosts_are_allowlisted_and_https_only() {
        assert!(host_allowed("pexels", "images.pexels.com"));
        assert!(!host_allowed("pexels", "evil.example"));
        assert!(safe_media_url("pixabay", "https://cdn.pixabay.com/photo/example.jpg").is_ok());
        assert!(safe_media_url("pixabay", "http://cdn.pixabay.com/photo/example.jpg").is_err());
        assert!(
            safe_media_url("pixabay", "https://cdn.pixabay.com:444/photo/example.jpg").is_err()
        );
        assert!(safe_media_url("pixabay", "https://127.0.0.1/private").is_err());
        assert_eq!(
            safe_url_label("https://cdn.pixabay.com/get?token=secret"),
            "https://cdn.pixabay.com/…"
        );
    }

    #[test]
    fn integrated_navigation_allows_web_domains_and_rejects_unsafe_schemes() {
        for url in [
            "https://www.meta.ai/",
            "https://flow.google.com/",
            "https://docs.google.com/document/d/example",
            "https://www.pexels.com/videos/",
            "https://pixabay.com/fr/",
            "https://example.com/",
            "https://accounts.google.com/",
            "http://example.org:8080/path",
            "example.net/path",
            "example.net:8080/path",
        ] {
            assert!(normalize_navigation_url(url).is_ok(), "{url}");
        }
        for url in [
            "javascript:alert(1)",
            "file:///C:/private.txt",
            "data:text/html,example",
            "ftp://example.com/file",
            "https://user:secret@example.com/",
        ] {
            assert!(normalize_navigation_url(url).is_err(), "{url}");
        }
        let diagnostic = blocked_navigation_message("https://accounts.google.com/…");
        assert!(diagnostic.contains("Navigation bloquée"));
        assert!(diagnostic.contains("HTTP et HTTPS"));
    }

    #[test]
    fn webview_runtime_probe_reports_status_without_offer_to_download() {
        let status = runtime_status();
        assert_eq!(status["schema_version"], 1);
        assert!(status["available"].is_boolean());
        assert_eq!(status["automatic_download"], false);
    }

    fn test_root() -> std::path::PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "track-content-sites-{stamp}-{}",
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    fn add_project(database: &Database, project_id: &str) {
        database.connection.execute(
            "INSERT INTO projects(project_id,title,current_revision,source,created_at_ms,updated_at_ms) VALUES(?1,?2,1,'native',1,1)",
            rusqlite::params![project_id, project_id],
        ).unwrap();
    }

    #[test]
    fn site_job_row_keeps_a_sql_null_as_missing_outputs() {
        let connection = rusqlite::Connection::open_in_memory().unwrap();
        let job = connection
            .query_row(
                "SELECT 'job','request','project','pexels','media.search','completed','done',NULL,NULL,0,1,NULL,NULL",
                [],
                row_to_site_job,
            )
            .unwrap();

        assert_eq!(job.outputs, None);
    }

    #[test]
    fn site_job_row_parses_valid_outputs_json() {
        let connection = rusqlite::Connection::open_in_memory().unwrap();
        let job = connection
            .query_row(
                "SELECT 'job','request','project','pexels','media.search','completed','done',NULL,?1,0,1,NULL,NULL",
                [r#"{"items":[]}"#],
                row_to_site_job,
            )
            .unwrap();

        assert_eq!(job.outputs, Some(serde_json::json!({"items": []})));
    }

    #[test]
    fn site_job_row_reports_corrupt_outputs_as_a_conversion_error() {
        let connection = rusqlite::Connection::open_in_memory().unwrap();
        let error = connection
            .query_row(
                "SELECT 'job','request','project','pexels','media.search','completed','done',NULL,?1,0,1,NULL,NULL",
                ["{ invalid"],
                row_to_site_job,
            )
            .unwrap_err();

        match error {
            rusqlite::Error::FromSqlConversionFailure(8, rusqlite::types::Type::Text, cause) => {
                assert!(cause.to_string().contains("line 1 column"));
            }
            other => panic!("expected outputs_json conversion error, got {other}"),
        }
    }

    #[test]
    fn request_id_is_idempotent_and_cannot_be_reused_with_other_parameters() {
        let root = test_root();
        let mut database = Database::open_at(&root).unwrap();
        add_project(&database, "project-1");
        let request = request(
            "pexels",
            "media.search",
            json!({"media_type":"photos","query":"forest"}),
        );
        let first = enqueue_validated(&mut database, request.clone()).unwrap();
        let repeated = enqueue_validated(&mut database, request.clone()).unwrap();
        assert_eq!(first["job"]["job_id"], repeated["job"]["job_id"]);
        let submitted_again = existing_request_response(&database, &request)
            .unwrap()
            .unwrap();
        assert_eq!(submitted_again["job"]["job_id"], first["job"]["job_id"]);
        let changed = SiteRequest {
            params: json!({"media_type":"photos","query":"ocean"}),
            ..request
        };
        assert!(existing_request_response(&database, &changed).is_err());
        assert!(enqueue_validated(&mut database, changed).is_err());
        let count: i64 = database
            .connection
            .query_row("SELECT COUNT(*) FROM site_jobs", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 1);
        drop(database);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn completed_pixabay_searches_are_reused_for_24_hours_by_exact_request_scope() {
        let root = test_root();
        let mut database = Database::open_at(&root).unwrap();
        add_project(&database, "project-1");
        add_project(&database, "project-2");
        let original_request = request(
            "pixabay",
            "media.search",
            json!({"media_type":"videos","query":"deep forest","per_page":20,"page":1}),
        );
        enqueue_validated(&mut database, original_request.clone()).unwrap();
        let completed_at_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        database.connection.execute(
            "UPDATE site_jobs SET status='completed',outputs_json=?1,completed_at_ms=?2,updated_at_ms=?2 WHERE request_id=?3",
            rusqlite::params![json!({"items":[]}).to_string(), completed_at_ms, original_request.request_id],
        ).unwrap();

        let repeated_request = SiteRequest {
            request_id: "req-2".into(),
            ..original_request.clone()
        };
        let reused = enqueue_validated(&mut database, repeated_request).unwrap();
        assert_eq!(reused["cache_hit"], true);
        assert_eq!(reused["requested_request_id"], "req-2");
        assert_eq!(reused["cached_from_request_id"], "req-1");
        assert_eq!(reused["job"]["request_id"], "req-1");

        let changed_query = SiteRequest {
            request_id: "req-3".into(),
            params: json!({"media_type":"videos","query":"forest at sunrise","per_page":20,"page":1}),
            ..original_request.clone()
        };
        assert_eq!(
            enqueue_validated(&mut database, changed_query).unwrap()["existing"],
            false
        );

        let other_project = SiteRequest {
            request_id: "req-4".into(),
            project_id: "project-2".into(),
            ..original_request.clone()
        };
        assert_eq!(
            enqueue_validated(&mut database, other_project).unwrap()["existing"],
            false
        );

        let expired_at_ms = completed_at_ms - super::MEDIA_SEARCH_CACHE_TTL_MS - 1;
        database
            .connection
            .execute(
                "UPDATE site_jobs SET completed_at_ms=?1 WHERE request_id='req-1'",
                [expired_at_ms],
            )
            .unwrap();
        let expired_request = SiteRequest {
            request_id: "req-5".into(),
            ..original_request
        };
        let expired = enqueue_validated(&mut database, expired_request).unwrap();
        assert_eq!(expired["existing"], false);
        assert_ne!(expired["job"]["request_id"], "req-1");

        let count: i64 = database
            .connection
            .query_row("SELECT COUNT(*) FROM site_jobs", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 4);
        drop(database);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn media_preflight_accepts_active_canonical_registry_projects() {
        let root = test_root();
        let database = Database::open_at(&root).unwrap();
        add_project(&database, "legacy-native-project");
        database.connection.execute(
            "INSERT INTO project_registry(folder_id,project_id,title,draft_id,archived,link_status,source_fingerprint,updated_at_ms)
             VALUES('00000099','canonical-registry-project','Canonical registry project','draft-99',0,'verified',?1,1)",
            ["a".repeat(64)],
        ).unwrap();
        database.connection.execute(
            "INSERT INTO project_registry(folder_id,project_id,title,draft_id,archived,link_status,source_fingerprint,updated_at_ms)
             VALUES('00000100','archived-registry-project','Archived registry project','draft-100',1,'verified',?1,1)",
            ["b".repeat(64)],
        ).unwrap();

        assert!(site_project_exists(&database, "legacy-native-project").unwrap());
        assert!(site_project_exists(&database, "canonical-registry-project").unwrap());
        assert!(!site_project_exists(&database, "archived-registry-project").unwrap());
        assert!(!site_project_exists(&database, "unknown-project").unwrap());

        drop(database);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_queued_site_job_can_be_claimed_only_once_across_connections() {
        let root = test_root();
        let mut database = Database::open_at(&root).unwrap();
        add_project(&database, "project-1");
        enqueue_validated(
            &mut database,
            request(
                "pexels",
                "media.search",
                json!({"media_type":"videos","query":"river"}),
            ),
        )
        .unwrap();
        drop(database);
        let barrier = Arc::new(Barrier::new(3));
        let mut workers = Vec::new();
        for _ in 0..2 {
            let root = root.clone();
            let barrier = barrier.clone();
            workers.push(std::thread::spawn(move || {
                let mut database = Database::open_at(&root).unwrap();
                barrier.wait();
                claim_next_job(&mut database).unwrap()
            }));
        }
        barrier.wait();
        let claimed = workers
            .into_iter()
            .map(|worker| worker.join().unwrap())
            .filter(Option::is_some)
            .count();
        assert_eq!(claimed, 1);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn pause_resume_cancel_and_project_isolation_are_enforced() {
        let root = test_root();
        let mut database = Database::open_at(&root).unwrap();
        add_project(&database, "project-1");
        add_project(&database, "project-2");
        enqueue_validated(
            &mut database,
            request(
                "pexels",
                "media.search",
                json!({"media_type":"photos","query":"forest"}),
            ),
        )
        .unwrap();
        let paused = transition_job_in_database(&mut database, "req-1", "pause").unwrap();
        assert_eq!(paused["job"]["status"], "paused");
        let resumed = transition_job_in_database(&mut database, "req-1", "resume").unwrap();
        assert_eq!(resumed["job"]["status"], "queued");
        let cancelled = transition_job_in_database(&mut database, "req-1", "cancel").unwrap();
        assert_eq!(cancelled["job"]["status"], "cancelled");

        let outputs = json!({"items":[{"id":"44","download_url":"https://images.pexels.com/photo.jpg","source_url":"https://pexels.com/photo"}]});
        database.connection.execute(
            "INSERT INTO site_jobs(job_id,request_id,project_id,provider,action,request_json,status,outputs_json,created_at_ms,updated_at_ms) VALUES('source-job','source-search','project-1','pexels','media.search','{}','completed',?1,1,1)",
            [outputs.to_string()],
        ).unwrap();
        assert!(
            read_search_result(&database, "project-1", "pexels", "source-search", "44").is_ok()
        );
        assert!(
            read_search_result(&database, "project-2", "pexels", "source-search", "44").is_err()
        );
        drop(database);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn interrupted_safe_jobs_requeue_but_cancelled_and_uncertain_jobs_do_not_resubmit() {
        let root = test_root();
        let mut database = Database::open_at(&root).unwrap();
        add_project(&database, "project-1");
        enqueue_validated(
            &mut database,
            request(
                "pexels",
                "media.search",
                json!({"media_type":"photos","query":"forest"}),
            ),
        )
        .unwrap();
        let claimed = claim_next_job(&mut database).unwrap().unwrap();
        database
            .connection
            .execute(
                "UPDATE site_jobs SET status='cancel_requested',cancel_requested=1 WHERE job_id=?1",
                [&claimed.job_id],
            )
            .unwrap();
        database
            .connection
            .execute(
                "INSERT INTO site_jobs(job_id,request_id,project_id,provider,action,request_json,status,created_at_ms,updated_at_ms) VALUES('uncertain-job','uncertain-request','project-1','meta-ai','images.generate','{}','running',1,1)",
                [],
            )
            .unwrap();

        assert_eq!(recover_interrupted(&mut database).unwrap(), 2);
        assert_eq!(
            get_job(&database, "req-1").unwrap().unwrap().status,
            "cancelled"
        );
        let uncertain = get_job(&database, "uncertain-request").unwrap().unwrap();
        assert_eq!(uncertain.status, "interrupted");
        assert!(uncertain.submission_uncertain);
        assert!(transition_job_in_database(&mut database, "uncertain-request", "resume").is_err());
        drop(database);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn interrupted_partial_download_removes_the_staging_file() {
        let root = test_root();
        let staging = root.join("media.part");
        let mut checks = 0;
        let result =
            write_stream_to_staging(Cursor::new(b"partially-read"), 0, &staging, |_, _| {
                checks += 1;
                if checks > 1 {
                    Err("control_cancelled: test".to_owned())
                } else {
                    Ok(())
                }
            });
        assert!(result.is_err());
        assert!(!staging.exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn recovery_reuses_a_hash_checked_final_file_and_removes_crash_partials() {
        let root = test_root();
        let completed = root.join("pexels-44.jpg");
        std::fs::write(&completed, b"verified-media").unwrap();
        let (size, sha256) = hash_existing_download(&completed).unwrap();
        assert_eq!(size, b"verified-media".len() as u64);
        assert_eq!(sha256, format!("{:x}", Sha256::digest(b"verified-media")));

        let partial = root.join(".download-crash.part");
        std::fs::write(&partial, b"partial").unwrap();
        assert_eq!(cleanup_partial_downloads(&root).unwrap(), 1);
        assert!(!partial.exists());
        assert!(completed.exists());
        let _ = std::fs::remove_dir_all(root);
    }
}
