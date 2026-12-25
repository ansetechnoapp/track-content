//! Téléchargement vérifié, avec reprise HTTP `Range` et garde-fou 0 €.
//!
//! La machine de reprise reçoit ses réponses par une fonction injectée : elle est testée sans
//! réseau. Seuls [`http_fetcher`] et [`fetch_manifest_bytes`] ouvrent une connexion.

use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use reqwest::blocking::{Client, RequestBuilder};
use reqwest::header::{ACCEPT, AUTHORIZATION, CONTENT_RANGE, RANGE};
use sha2::{Digest, Sha256};

use super::cache::cache_file_name;
use super::keyring::VaultCredentials;
use super::manifest::{DownloadTarget, MAX_MANIFEST_BYTES, MAX_VAULT_ASSET_BYTES, VaultAuth};

const HTTP_TIMEOUT: Duration = Duration::from_secs(120);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
const MAX_REDIRECTS: usize = 5;
const BLOCK_BYTES: usize = 64 * 1024;
/// Tentatives consécutives sans aucun octet gagné avant d'abandonner.
const MAX_STALLED_ATTEMPTS: u32 = 3;

const HF_HOSTS: [&str; 2] = ["huggingface.co", "hf.co"];
const GITHUB_HOSTS: [&str; 5] = [
    "github.com",
    "api.github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
    "raw.githubusercontent.com",
];
/// Stockages payants ou exigeant une carte bancaire.
const BILLED_HOSTS: [&str; 9] = [
    "r2.cloudflarestorage.com",
    "r2.dev",
    "amazonaws.com",
    "storage.googleapis.com",
    "blob.core.windows.net",
    "storjshare.io",
    "wasabisys.com",
    "digitaloceanspaces.com",
    "cloudflarestorage.com",
];

fn is_host_or_subdomain(host: &str, base: &str) -> bool {
    host == base
        || host
            .strip_suffix(base)
            .is_some_and(|prefix| prefix.ends_with('.'))
}

pub(super) fn parse_https_url(raw_url: &str) -> Result<(url::Url, String), String> {
    let url = url::Url::parse(raw_url.trim())
        .map_err(|_| "Adresse du Coffre Cloud invalide.".to_owned())?;
    if url.scheme() != "https" {
        return Err("Le Coffre Cloud exige une adresse https.".to_owned());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("L'adresse ne doit contenir aucun identifiant.".to_owned());
    }
    if url.port().is_some() {
        return Err("L'adresse ne doit pas préciser de port.".to_owned());
    }
    let host = url
        .host_str()
        .map(str::to_ascii_lowercase)
        .ok_or_else(|| "Adresse du Coffre Cloud sans hôte.".to_owned())?;
    Ok((url, host))
}

/// N'accepte que des hôtes gratuits sans carte bancaire.
pub fn assert_allowed_free_vault_host(raw_url: &str) -> Result<url::Url, String> {
    let (url, host) = parse_https_url(raw_url)?;
    if HF_HOSTS
        .iter()
        .any(|base| is_host_or_subdomain(&host, base))
        || GITHUB_HOSTS.contains(&host.as_str())
        || is_host_or_subdomain(&host, "backblazeb2.com")
    {
        return Ok(url);
    }
    if BILLED_HOSTS
        .iter()
        .any(|base| is_host_or_subdomain(&host, base))
    {
        return Err(format!(
            "BILLING_REQUIRED_BLOCKED: Hôte '{host}' non autorisé en mode Coffre Cloud 0 € sans carte. Utilisez Hugging Face, GitHub Releases ou Backblaze B2."
        ));
    }
    Err(format!(
        "Hôte non reconnu pour le Coffre Cloud 0 € : {host}"
    ))
}

/// Jeton adapté à l'hôte d'une adresse saisie. Un jeton n'est jamais envoyé ailleurs.
pub fn manifest_target(raw_url: &str) -> Result<DownloadTarget, String> {
    let url = assert_allowed_free_vault_host(raw_url)?;
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    let (auth, accept) = if HF_HOSTS.contains(&host.as_str()) {
        (VaultAuth::HuggingFace, None)
    } else if host == "api.github.com" {
        (VaultAuth::Github, Some("application/octet-stream"))
    } else if host == "raw.githubusercontent.com" {
        (VaultAuth::Github, None)
    } else {
        (VaultAuth::None, None)
    };
    Ok(DownloadTarget {
        url: url.into(),
        auth,
        accept,
    })
}

/// `reqwest` retire `Authorization` dès que l'hôte change : le CDN ne reçoit jamais le jeton.
/// `referer(false)` évite en plus de lui révéler le chemin privé d'origine.
pub(super) fn http_client(timeout: Duration) -> Result<Client, String> {
    let redirects = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() > MAX_REDIRECTS {
            attempt.error("trop de redirections")
        } else if attempt.url().scheme() != "https" {
            attempt.error("redirection non chiffrée refusée")
        } else {
            attempt.follow()
        }
    });
    Client::builder()
        .timeout(timeout)
        .connect_timeout(CONNECT_TIMEOUT)
        .https_only(true)
        .referer(false)
        .redirect(redirects)
        .user_agent("TrackContentDesktop")
        .build()
        .map_err(|error| format!("Client HTTP indisponible : {error}"))
}

fn build_request(
    client: &Client,
    target: &DownloadTarget,
    credentials: &VaultCredentials,
) -> RequestBuilder {
    let mut request = client.get(&target.url);
    let token = match target.auth {
        VaultAuth::HuggingFace => credentials.hf_token.as_ref(),
        VaultAuth::Github => credentials.github_token.as_ref(),
        VaultAuth::None => None,
    };
    if let Some((token, _)) = token {
        request = request.header(AUTHORIZATION, format!("Bearer {token}"));
    }
    if let Some(accept) = target.accept {
        request = request.header(ACCEPT, accept);
    }
    request
}

fn network_error(error: reqwest::Error, credentials: &VaultCredentials) -> String {
    credentials.redact(&format!("Connexion interrompue : {}", error.without_url()))
}

fn status_error(status: u16) -> String {
    match status {
        401 | 403 => format!(
            "Accès refusé (HTTP {status}) : vérifiez votre jeton dans Clés Coffre Cloud."
        ),
        404 => "Actif introuvable (HTTP 404) : vérifiez le manifeste, ou le jeton si le dépôt est privé."
            .to_owned(),
        429 => "Trop de requêtes (HTTP 429) : réessayez dans quelques minutes.".to_owned(),
        _ => format!("Le fournisseur a répondu HTTP {status}. Réessayez plus tard."),
    }
}

/// Réponse réduite à ce que la machine de reprise utilise.
pub struct RangeResponse {
    pub status: u16,
    pub content_range_start: Option<u64>,
    pub body: Box<dyn Read>,
}

/// Position de départ d'un en-tête `Content-Range: bytes 100-199/200`.
pub fn content_range_start(header: &str) -> Option<u64> {
    let range = header.trim().strip_prefix("bytes")?.trim_start();
    range.split_once('-')?.0.trim().parse().ok()
}

pub fn http_fetcher<'a>(
    target: &'a DownloadTarget,
    credentials: &'a VaultCredentials,
) -> Result<impl FnMut(Option<u64>) -> Result<RangeResponse, String> + 'a, String> {
    assert_allowed_free_vault_host(&target.url)?;
    let client = http_client(HTTP_TIMEOUT)?;
    Ok(move |offset: Option<u64>| {
        let mut request = build_request(&client, target, credentials);
        if let Some(offset) = offset {
            request = request.header(RANGE, format!("bytes={offset}-"));
        }
        let response = request
            .send()
            .map_err(|error| network_error(error, credentials))?;
        Ok(RangeResponse {
            status: response.status().as_u16(),
            content_range_start: response
                .headers()
                .get(CONTENT_RANGE)
                .and_then(|value| value.to_str().ok())
                .and_then(content_range_start),
            body: Box::new(response),
        })
    })
}

pub fn fetch_manifest_bytes(
    target: &DownloadTarget,
    credentials: &VaultCredentials,
) -> Result<Vec<u8>, String> {
    assert_allowed_free_vault_host(&target.url)?;
    let response = build_request(&http_client(HTTP_TIMEOUT)?, target, credentials)
        .send()
        .map_err(|error| network_error(error, credentials))?;
    let status = response.status().as_u16();
    if status != 200 {
        return Err(status_error(status));
    }
    let mut bytes = Vec::new();
    response
        .take(MAX_MANIFEST_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Lecture du manifeste interrompue.".to_owned())?;
    Ok(bytes)
}

/// Ce que l'on fait d'un fichier `.part` trouvé au départ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResumePlan {
    Fresh,
    Resume(u64),
    VerifyExisting,
    Restart,
}

pub fn plan_resume(existing_len: u64, expected_size: u64) -> ResumePlan {
    match existing_len {
        0 => ResumePlan::Fresh,
        len if len == expected_size => ResumePlan::VerifyExisting,
        len if len > expected_size => ResumePlan::Restart,
        len => ResumePlan::Resume(len),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResponseAction {
    Append,
    Rewrite,
    RetryFromZero,
    Fail(String),
}

pub fn classify_response(status: u16, offset: u64, range_start: Option<u64>) -> ResponseAction {
    match status {
        // Une plage qui ne commence pas où l'on s'est arrêté corromprait le fichier.
        206 if range_start.is_some_and(|start| start != offset) => ResponseAction::RetryFromZero,
        206 => ResponseAction::Append,
        200 => ResponseAction::Rewrite,
        416 => ResponseAction::RetryFromZero,
        _ => ResponseAction::Fail(status_error(status)),
    }
}

pub struct DownloadSpec<'a> {
    pub cache_dir: &'a Path,
    pub sha256: &'a str,
    pub extension: &'a str,
    pub size_bytes: u64,
}

/// Ouvre le `.part` sans partage : un second téléchargement du même actif est refusé au lieu
/// d'entremêler ses octets.
fn open_part(path: &Path) -> Result<File, String> {
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(0);
    }
    options.open(path).map_err(|error| {
        // 32 : ERROR_SHARING_VIOLATION.
        if error.raw_os_error() == Some(32) {
            "Cet actif est déjà en cours de téléchargement.".to_owned()
        } else {
            format!("Fichier temporaire du Coffre inaccessible : {error}")
        }
    })
}

fn disk_error(error: std::io::Error) -> String {
    format!("Écriture dans le cache du Coffre impossible : {error}")
}

fn file_len(file: &File) -> Result<u64, String> {
    file.metadata().map(|meta| meta.len()).map_err(disk_error)
}

fn sha256_of(file: &mut File) -> Result<String, String> {
    file.seek(SeekFrom::Start(0)).map_err(disk_error)?;
    let mut hasher = Sha256::new();
    let mut block = vec![0u8; BLOCK_BYTES];
    loop {
        match file.read(&mut block) {
            Ok(0) => return Ok(format!("{:x}", hasher.finalize())),
            Ok(count) => hasher.update(&block[..count]),
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(error) => return Err(disk_error(error)),
        }
    }
}

/// Copie le flux sans jamais dépasser `expected_size`. Une coupure réseau n'est pas une erreur :
/// les octets reçus restent acquis. `Ok(false)` signale un flux trop long.
fn copy_capped(
    body: &mut dyn Read,
    file: &mut File,
    start: u64,
    expected_size: u64,
) -> Result<bool, String> {
    file.set_len(start).map_err(disk_error)?;
    file.seek(SeekFrom::Start(start)).map_err(disk_error)?;
    let mut written = start;
    let mut block = vec![0u8; BLOCK_BYTES];
    loop {
        match body.read(&mut block) {
            Ok(0) => return Ok(true),
            Ok(count) => {
                written += count as u64;
                if written > expected_size {
                    return Ok(false);
                }
                file.write_all(&block[..count]).map_err(disk_error)?;
            }
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(_) => return Ok(true),
        }
    }
}

/// Télécharge, reprend si besoin, vérifie l'empreinte, puis publie `<sha256>.<ext>`.
pub fn download_verified_with_resume(
    spec: &DownloadSpec<'_>,
    fetch: &mut dyn FnMut(Option<u64>) -> Result<RangeResponse, String>,
) -> Result<PathBuf, String> {
    let size = spec.size_bytes;
    if !(1..=MAX_VAULT_ASSET_BYTES).contains(&size) {
        return Err("Taille d'actif hors limites (1 octet à 512 Mio).".to_owned());
    }
    std::fs::create_dir_all(spec.cache_dir).map_err(disk_error)?;
    let part = spec.cache_dir.join(format!("{}.part", spec.sha256));
    let mut file = open_part(&part)?;
    let mut verified = false;
    match plan_resume(file_len(&file)?, size) {
        ResumePlan::Fresh | ResumePlan::Resume(_) => {}
        ResumePlan::Restart => file.set_len(0).map_err(disk_error)?,
        ResumePlan::VerifyExisting => {
            verified = sha256_of(&mut file)? == spec.sha256;
            if !verified {
                file.set_len(0).map_err(disk_error)?;
            }
        }
    }

    let mut best_len = file_len(&file)?;
    let mut stalled = 0;
    let mut restarted = false;
    // Un `.part` déjà vérifié a la taille attendue : la boucle s'arrête avant toute requête.
    loop {
        let offset = file_len(&file)?;
        if offset == size {
            break;
        }
        let mut last_error = None;
        match fetch((offset > 0).then_some(offset)) {
            Ok(mut response) => {
                let start = match classify_response(
                    response.status,
                    offset,
                    response.content_range_start,
                ) {
                    ResponseAction::Append => offset,
                    ResponseAction::Rewrite => 0,
                    ResponseAction::RetryFromZero if !restarted => {
                        restarted = true;
                        best_len = 0;
                        file.set_len(0).map_err(disk_error)?;
                        continue;
                    }
                    ResponseAction::RetryFromZero => {
                        return Err(
                            "Le fournisseur refuse la reprise de ce téléchargement.".to_owned()
                        );
                    }
                    ResponseAction::Fail(message) => return Err(message),
                };
                if !copy_capped(response.body.as_mut(), &mut file, start, size)? {
                    drop(file);
                    let _ = std::fs::remove_file(&part);
                    return Err(
                        "L'actif reçu dépasse la taille annoncée : téléchargement annulé."
                            .to_owned(),
                    );
                }
            }
            Err(message) => last_error = Some(message),
        }
        let received = file_len(&file)?;
        if received > best_len {
            best_len = received;
            stalled = 0;
        } else {
            stalled += 1;
            if stalled >= MAX_STALLED_ATTEMPTS {
                let cause =
                    last_error.unwrap_or_else(|| "Le flux s'arrête avant la fin.".to_owned());
                return Err(format!(
                    "{cause} {received}/{size} octets reçus ; relancez pour reprendre."
                ));
            }
            std::thread::sleep(Duration::from_millis(250 * u64::from(stalled)));
        }
    }

    if !verified && sha256_of(&mut file)? != spec.sha256 {
        drop(file);
        let _ = std::fs::remove_file(&part);
        return Err(
            "Empreinte SHA-256 différente du manifeste : le fichier reçu a été supprimé."
                .to_owned(),
        );
    }
    file.sync_all().map_err(disk_error)?;
    drop(file);
    let destination = spec
        .cache_dir
        .join(cache_file_name(spec.sha256, spec.extension));
    std::fs::rename(&part, &destination).map_err(disk_error)?;
    Ok(destination)
}
