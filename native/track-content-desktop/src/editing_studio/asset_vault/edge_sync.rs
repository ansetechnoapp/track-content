//! Index Edge gratuit : lecture du manifeste avec `ETag` et publication vers Cloudflare Workers.
//!
//! Le Worker à déployer se trouve dans `resources/cloud-edge/catalog-worker`.

use std::io::Read;

use reqwest::header::{CONTENT_TYPE, ETAG, IF_NONE_MATCH};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use super::downloader::{
    HTTP_TIMEOUT, assert_allowed_free_vault_host, assert_not_billed_host, build_request,
    http_client, network_error, parse_https_url, status_error,
};
use super::keyring::VaultCredentials;
use super::manifest::{DownloadTarget, MAX_MANIFEST_BYTES, VaultManifest};

const EDGE_SUFFIX: &str = ".workers.dev";
const MANIFEST_ROUTE: &str = "/v1/manifest";
const MAX_ETAG_BYTES: usize = 200;
const MAX_REPLY_BYTES: u64 = 64 * 1024;

/// `ETag` d'un manifeste, valable pour cette adresse seulement.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SavedEtag {
    pub url: String,
    pub value: String,
}

/// Un Worker répond sur `<nom>.<sous-domaine>.workers.dev`.
pub(super) fn is_edge_host(host: &str) -> bool {
    host.strip_suffix(EDGE_SUFFIX)
        .and_then(|name| name.split_once('.'))
        .is_some_and(|(worker, account)| {
            !worker.is_empty() && !account.is_empty() && !account.contains('.')
        })
}

/// Valide l'adresse d'un Index Edge et rend sa base, sans chemin.
pub fn assert_allowed_edge_index_url(raw_url: &str) -> Result<String, String> {
    let (url, host) = parse_https_url(raw_url)?;
    assert_not_billed_host(&host)?;
    if !is_edge_host(&host) {
        return Err(format!(
            "L'Index Edge attend une adresse https://<nom>.<sous-domaine>.workers.dev (reçu : {host})."
        ));
    }
    let path = url.path().trim_end_matches('/');
    if url.query().is_some()
        || url.fragment().is_some()
        || !(path.is_empty() || path == MANIFEST_ROUTE)
    {
        return Err(
            "L'adresse de l'Index Edge ne doit contenir ni chemin ni paramètre.".to_owned(),
        );
    }
    Ok(format!("https://{host}"))
}

pub fn manifest_endpoint(base: &str) -> String {
    format!("{base}{MANIFEST_ROUTE}")
}

fn valid_etag(raw: &str) -> Option<String> {
    let value = raw.trim();
    let printable = value.bytes().all(|b| b.is_ascii_graphic());
    (!value.is_empty() && value.len() <= MAX_ETAG_BYTES && printable).then(|| value.to_owned())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManifestFetch {
    NotModified,
    Fresh {
        bytes: Vec<u8>,
        etag: Option<String>,
    },
}

/// Télécharge un manifeste. Avec un `ETag` connu, le serveur peut répondre `304` sans corps.
pub fn fetch_manifest_with_etag(
    target: &DownloadTarget,
    credentials: &VaultCredentials,
    known_etag: Option<&str>,
) -> Result<ManifestFetch, String> {
    assert_allowed_free_vault_host(&target.url)?;
    let mut request = build_request(&http_client(HTTP_TIMEOUT)?, target, credentials);
    if let Some(etag) = known_etag {
        request = request.header(IF_NONE_MATCH, etag);
    }
    let response = request
        .send()
        .map_err(|error| network_error(error, credentials))?;
    match response.status().as_u16() {
        304 if known_etag.is_some() => return Ok(ManifestFetch::NotModified),
        200 => {}
        status => return Err(status_error(status)),
    }
    let etag = response
        .headers()
        .get(ETAG)
        .and_then(|value| value.to_str().ok())
        .and_then(valid_etag);
    let mut bytes = Vec::new();
    response
        .take(MAX_MANIFEST_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Lecture du manifeste interrompue.".to_owned())?;
    Ok(ManifestFetch::Fresh { bytes, etag })
}

/// Publication prête à partir : tout est validé avant le moindre appel réseau.
pub struct PushPlan {
    pub endpoint: String,
    pub payload: Vec<u8>,
    pub sha256: String,
}

impl PushPlan {
    pub fn new(base: &str, manifest: &VaultManifest) -> Result<Self, String> {
        let payload = serde_json::to_vec(manifest)
            .map_err(|error| format!("Sérialisation du manifeste impossible : {error}"))?;
        if payload.len() as u64 > MAX_MANIFEST_BYTES {
            return Err("Manifeste trop volumineux pour l'Index Edge (8 Mio au plus).".to_owned());
        }
        Ok(Self {
            endpoint: manifest_endpoint(base),
            sha256: format!("{:x}", Sha256::digest(&payload)),
            payload,
        })
    }
}

/// `ETag` rendu par le Worker après publication.
pub fn parse_push_reply(body: &[u8]) -> Result<String, String> {
    serde_json::from_slice::<Value>(body)
        .ok()
        .filter(|reply| reply["ok"] == true)
        .and_then(|reply| reply["etag"].as_str().and_then(valid_etag))
        .ok_or_else(|| {
            "Réponse inattendue de l'Index Edge : vérifiez que le Worker fourni y est déployé."
                .to_owned()
        })
}

fn push_status_error(status: u16) -> String {
    match status {
        400 => "L'Index Edge a refusé ce manifeste (HTTP 400).".to_owned(),
        401 | 403 => format!(
            "Accès refusé par l'Index Edge (HTTP {status}) : le jeton doit être égal au secret EDGE_ADMIN_TOKEN."
        ),
        404 => "Aucun Index Edge à cette adresse (HTTP 404) : déployez le Worker fourni.".to_owned(),
        503 => "Index Edge indisponible (HTTP 503) : EDGE_ADMIN_TOKEN absent, schéma D1 non créé ou quota gratuit du jour atteint."
            .to_owned(),
        _ => status_error(status),
    }
}

pub fn push_manifest_to_edge(
    plan: &PushPlan,
    credentials: &VaultCredentials,
) -> Result<String, String> {
    assert_allowed_edge_index_url(&plan.endpoint)?;
    let (token, _) = credentials.edge_token.as_ref().ok_or_else(|| {
        "Jeton de l'Index Edge absent : ajoutez-le dans Clés Coffre Cloud.".to_owned()
    })?;
    let response = http_client(HTTP_TIMEOUT)?
        .post(&plan.endpoint)
        .bearer_auth(token)
        .header(CONTENT_TYPE, "application/json")
        .body(plan.payload.clone())
        .send()
        .map_err(|error| network_error(error, credentials))?;
    let status = response.status().as_u16();
    if status != 200 {
        return Err(push_status_error(status));
    }
    let mut body = Vec::new();
    response
        .take(MAX_REPLY_BYTES)
        .read_to_end(&mut body)
        .map_err(|_| "Lecture de la réponse de l'Index Edge interrompue.".to_owned())?;
    parse_push_reply(&body)
}
