//! Phase 2 backend: native Google Drive API v3 implementation of
//! `DriveSyncBackend` with OAuth 2.0 PKCE tokens from Windows Credential
//! Manager, resumable uploads (>4 MiB), and automatic Google Docs -> Markdown export.

use super::backend::{DriveSyncBackend, RemoteListing};
use super::oauth;
use super::scope::{GEMINI_INDEX_FILE, sha256_bytes, validate_mirror_relative_path};
use super::types::{DriveBackendKind, FileSnapshot, SkippedFile};
use reqwest::blocking::Client;
use serde::Deserialize;
use serde_json::json;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;
use url::Url;

const DEFAULT_API_BASE_URL: &str = "https://www.googleapis.com/drive/v3";
const DEFAULT_UPLOAD_BASE_URL: &str = "https://www.googleapis.com/upload/drive/v3";
const DEFAULT_ROOT_FOLDER_NAME: &str = "TrackContent";

const FOLDER_MIME: &str = "application/vnd.google-apps.folder";
const GOOGLE_DOC_MIME: &str = "application/vnd.google-apps.document";
const GOOGLE_WORKSPACE_MIME_PREFIX: &str = "application/vnd.google-apps.";
const MAX_DOC_EXPORT_BYTES: usize = 10 * 1024 * 1024;
/// Google Drive API v3 caps `uploadType=multipart` at 5 MB. Use resumable
/// uploads above 4 MiB so previews, audio, and video assets upload reliably.
const RESUMABLE_UPLOAD_THRESHOLD_BYTES: usize = 4 * 1024 * 1024;

#[derive(Clone, Debug)]
enum TokenSource {
    Keyring {
        client_id: String,
        token_endpoint: String,
    },
    #[cfg(test)]
    Static(String),
}

#[derive(Clone, Debug)]
struct CachedRemoteFile {
    id: String,
    mime_type: String,
    cached_bytes: Option<Vec<u8>>,
}

#[derive(Default)]
struct DriveApiCache {
    resolved_root_id: Option<String>,
    project_folder_ids: HashMap<String, String>,
    files_by_project: HashMap<String, HashMap<String, CachedRemoteFile>>,
}

pub struct GoogleDriveApiV3Backend {
    http: Client,
    api_base_url: String,
    upload_base_url: String,
    token_source: TokenSource,
    configured_root_folder_id: String,
    convert_google_docs: bool,
    cache: Mutex<DriveApiCache>,
}

#[derive(Deserialize)]
struct AboutResponse {
    #[serde(default)]
    user: Option<AboutUser>,
    #[serde(rename = "storageQuota", default)]
    storage_quota: Option<AboutStorageQuota>,
}

#[derive(Deserialize)]
struct AboutUser {
    #[serde(rename = "emailAddress", default)]
    email_address: Option<String>,
    #[serde(rename = "displayName", default)]
    display_name: Option<String>,
}

#[derive(Deserialize)]
struct AboutStorageQuota {
    #[serde(default)]
    usage: Option<String>,
    #[serde(default)]
    limit: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
struct DriveFileMeta {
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
    #[serde(default)]
    trashed: Option<bool>,
}

#[derive(Deserialize)]
struct DriveFileListResponse {
    #[serde(rename = "nextPageToken", default)]
    next_page_token: Option<String>,
    #[serde(default)]
    files: Vec<DriveFileMeta>,
}

#[derive(Deserialize)]
struct DriveErrorEnvelope {
    #[serde(default)]
    error: Option<DriveErrorBody>,
}

#[derive(Deserialize)]
struct DriveErrorBody {
    #[serde(default)]
    code: Option<u16>,
    #[serde(default)]
    message: Option<String>,
}

impl GoogleDriveApiV3Backend {
    pub fn new(client_id: &str, root_folder_id: &str, convert_google_docs: bool) -> Self {
        let http = Client::builder()
            .timeout(Duration::from_secs(120))
            .build()
            .unwrap_or_else(|_| Client::new());
        Self {
            http,
            api_base_url: DEFAULT_API_BASE_URL.to_owned(),
            upload_base_url: DEFAULT_UPLOAD_BASE_URL.to_owned(),
            token_source: TokenSource::Keyring {
                client_id: client_id.trim().to_owned(),
                token_endpoint: oauth::GOOGLE_TOKEN_ENDPOINT.to_owned(),
            },
            configured_root_folder_id: root_folder_id.trim().to_owned(),
            convert_google_docs,
            cache: Mutex::new(DriveApiCache::default()),
        }
    }

    #[cfg(test)]
    pub(crate) fn new_for_test(
        api_base_url: &str,
        upload_base_url: &str,
        access_token: &str,
        root_folder_id: &str,
        convert_google_docs: bool,
    ) -> Self {
        let http = Client::builder()
            .timeout(Duration::from_secs(15))
            .build()
            .unwrap();
        Self {
            http,
            api_base_url: api_base_url.trim_end_matches('/').to_owned(),
            upload_base_url: upload_base_url.trim_end_matches('/').to_owned(),
            token_source: TokenSource::Static(access_token.to_owned()),
            configured_root_folder_id: root_folder_id.trim().to_owned(),
            convert_google_docs,
            cache: Mutex::new(DriveApiCache::default()),
        }
    }

    fn access_token(&self) -> Result<String, String> {
        match &self.token_source {
            TokenSource::Keyring {
                client_id,
                token_endpoint,
            } => {
                if client_id.trim().is_empty() {
                    return Err(
                        "OAuth Client ID absent : importe le fichier `client_secret_*.json` (Application de bureau) dans Paramètres → Google Drive."
                            .to_owned(),
                    );
                }
                let client_secret = oauth::load_client_secret()?;
                oauth::ensure_valid_access_token(
                    &self.http,
                    token_endpoint,
                    client_id,
                    client_secret.as_deref(),
                )
            }
            #[cfg(test)]
            TokenSource::Static(token) => Ok(token.clone()),
        }
    }

    fn parse_api_error(status: reqwest::StatusCode, body: &str, context: &str) -> String {
        let detail = serde_json::from_str::<DriveErrorEnvelope>(body)
            .ok()
            .and_then(|env| env.error)
            .map(|err| match (err.code, err.message) {
                (Some(code), Some(msg)) => format!("HTTP {code} · {msg}"),
                (None, Some(msg)) => msg,
                (Some(code), None) => format!("HTTP {code}"),
                (None, None) => format!("HTTP {}", status.as_u16()),
            })
            .unwrap_or_else(|| format!("HTTP {}", status.as_u16()));
        if status.as_u16() == 401 {
            return format!(
                "{context} : session Google Drive expirée ou non autorisée ({detail}). Reconnecte ton compte dans Paramètres → Google Drive."
            );
        }
        format!("{context} : {detail}")
    }

    fn find_child_folder(
        &self,
        token: &str,
        parent_id: &str,
        name: &str,
    ) -> Result<Option<String>, String> {
        let query = format!(
            "name = '{}' and '{}' in parents and mimeType = '{}' and trashed = false",
            escape_drive_query_literal(name),
            escape_drive_query_literal(parent_id),
            FOLDER_MIME
        );
        let mut url = Url::parse(&format!("{}/files", self.api_base_url))
            .map_err(|error| format!("URL Drive invalide : {error}"))?;
        url.query_pairs_mut()
            .append_pair("q", &query)
            .append_pair("fields", "files(id,name,mimeType)")
            .append_pair("pageSize", "10");

        let response = self
            .http
            .get(url)
            .bearer_auth(token)
            .send()
            .map_err(|error| format!("Recherche du dossier Drive « {name} » échouée : {error}"))?;
        let status = response.status();
        let body = response
            .text()
            .map_err(|error| format!("Réponse Drive illisible : {error}"))?;
        if !status.is_success() {
            return Err(Self::parse_api_error(
                status,
                &body,
                &format!("Recherche dossier Drive « {name} »"),
            ));
        }
        let parsed: DriveFileListResponse = serde_json::from_str(&body)
            .map_err(|error| format!("JSON Drive `files.list` invalide : {error}"))?;
        Ok(parsed.files.into_iter().next().map(|file| file.id))
    }

    fn create_child_folder(
        &self,
        token: &str,
        parent_id: &str,
        name: &str,
    ) -> Result<String, String> {
        let url = format!("{}/files?fields=id,name,mimeType", self.api_base_url);
        let payload = json!({
            "name": name,
            "mimeType": FOLDER_MIME,
            "parents": [parent_id],
        });
        let response = self
            .http
            .post(&url)
            .bearer_auth(token)
            .json(&payload)
            .send()
            .map_err(|error| format!("Création du dossier Drive « {name} » échouée : {error}"))?;
        let status = response.status();
        let body = response
            .text()
            .map_err(|error| format!("Réponse création dossier Drive illisible : {error}"))?;
        if !status.is_success() {
            return Err(Self::parse_api_error(
                status,
                &body,
                &format!("Création dossier Drive « {name} »"),
            ));
        }
        let created: DriveFileMeta = serde_json::from_str(&body)
            .map_err(|error| format!("JSON création dossier Drive invalide : {error}"))?;
        Ok(created.id)
    }

    fn resolve_root_folder_id(
        &self,
        token: &str,
        create_if_missing: bool,
    ) -> Result<Option<String>, String> {
        if !self.configured_root_folder_id.is_empty() {
            return Ok(Some(self.configured_root_folder_id.clone()));
        }
        if let Ok(cache) = self.cache.lock()
            && let Some(id) = &cache.resolved_root_id
        {
            return Ok(Some(id.clone()));
        }
        if let Some(existing) = self.find_child_folder(token, "root", DEFAULT_ROOT_FOLDER_NAME)? {
            if let Ok(mut cache) = self.cache.lock() {
                cache.resolved_root_id = Some(existing.clone());
            }
            return Ok(Some(existing));
        }
        if !create_if_missing {
            return Ok(None);
        }
        let created = self.create_child_folder(token, "root", DEFAULT_ROOT_FOLDER_NAME)?;
        if let Ok(mut cache) = self.cache.lock() {
            cache.resolved_root_id = Some(created.clone());
        }
        Ok(Some(created))
    }

    fn resolve_project_folder_id(
        &self,
        token: &str,
        folder_name: &str,
        create_if_missing: bool,
    ) -> Result<Option<String>, String> {
        if let Ok(cache) = self.cache.lock()
            && let Some(id) = cache.project_folder_ids.get(folder_name)
        {
            return Ok(Some(id.clone()));
        }
        let Some(root_id) = self.resolve_root_folder_id(token, create_if_missing)? else {
            return Ok(None);
        };
        if let Some(existing) = self.find_child_folder(token, &root_id, folder_name)? {
            if let Ok(mut cache) = self.cache.lock() {
                cache
                    .project_folder_ids
                    .insert(folder_name.to_owned(), existing.clone());
            }
            return Ok(Some(existing));
        }
        if !create_if_missing {
            return Ok(None);
        }
        let created = self.create_child_folder(token, &root_id, folder_name)?;
        if let Ok(mut cache) = self.cache.lock() {
            cache
                .project_folder_ids
                .insert(folder_name.to_owned(), created.clone());
        }
        Ok(Some(created))
    }

    fn list_children(&self, token: &str, parent_id: &str) -> Result<Vec<DriveFileMeta>, String> {
        let mut all = Vec::new();
        let mut page_token: Option<String> = None;
        loop {
            let mut url = Url::parse(&format!("{}/files", self.api_base_url))
                .map_err(|error| format!("URL Drive `files.list` invalide : {error}"))?;
            let query = format!(
                "'{}' in parents and trashed = false",
                escape_drive_query_literal(parent_id)
            );
            {
                let mut pairs = url.query_pairs_mut();
                pairs
                    .append_pair("q", &query)
                    .append_pair(
                        "fields",
                        "nextPageToken,files(id,name,mimeType,size,sha256Checksum,modifiedTime)",
                    )
                    .append_pair("pageSize", "100");
                if let Some(ref pt) = page_token {
                    pairs.append_pair("pageToken", pt);
                }
            }
            let response = self
                .http
                .get(url)
                .bearer_auth(token)
                .send()
                .map_err(|error| format!("Listage Drive échoué : {error}"))?;
            let status = response.status();
            let body = response
                .text()
                .map_err(|error| format!("Réponse Drive `files.list` illisible : {error}"))?;
            if !status.is_success() {
                return Err(Self::parse_api_error(status, &body, "Listage Google Drive"));
            }
            let parsed: DriveFileListResponse = serde_json::from_str(&body)
                .map_err(|error| format!("JSON Drive `files.list` invalide : {error}"))?;
            all.extend(parsed.files);
            match parsed.next_page_token {
                Some(next) if !next.is_empty() => page_token = Some(next),
                _ => break,
            }
        }
        Ok(all)
    }

    fn download_regular_file(&self, token: &str, file_id: &str) -> Result<Vec<u8>, String> {
        let url = format!("{}/files/{file_id}?alt=media", self.api_base_url);
        let response = self
            .http
            .get(&url)
            .bearer_auth(token)
            .send()
            .map_err(|error| format!("Téléchargement Drive ({file_id}) échoué : {error}"))?;
        let status = response.status();
        if !status.is_success() {
            let body = response.text().unwrap_or_default();
            return Err(Self::parse_api_error(
                status,
                &body,
                &format!("Téléchargement fichier Drive {file_id}"),
            ));
        }
        response
            .bytes()
            .map(|bytes| bytes.to_vec())
            .map_err(|error| format!("Lecture des octets Drive ({file_id}) échouée : {error}"))
    }

    fn export_google_doc_as_markdown(&self, token: &str, file_id: &str) -> Result<Vec<u8>, String> {
        let mut md_url = Url::parse(&format!("{}/files/{file_id}/export", self.api_base_url))
            .map_err(|error| format!("URL export Google Docs invalide : {error}"))?;
        md_url
            .query_pairs_mut()
            .append_pair("mimeType", "text/markdown");

        let response = self
            .http
            .get(md_url)
            .bearer_auth(token)
            .send()
            .map_err(|error| {
                format!("Export Markdown du Google Doc ({file_id}) échoué : {error}")
            })?;
        let status = response.status();
        if status.is_success() {
            let bytes = response.bytes().map(|b| b.to_vec()).map_err(|error| {
                format!("Lecture export Markdown ({file_id}) échouée : {error}")
            })?;
            if bytes.len() > MAX_DOC_EXPORT_BYTES {
                return Err(format!(
                    "Google Doc exporté trop volumineux ({} octets > 10 Mo).",
                    bytes.len()
                ));
            }
            return Ok(bytes);
        }

        // Fallback to plain text if text/markdown export is unavailable on a given document.
        if status.as_u16() == 400 {
            let mut txt_url = Url::parse(&format!("{}/files/{file_id}/export", self.api_base_url))
                .map_err(|error| format!("URL export texte Google Docs invalide : {error}"))?;
            txt_url
                .query_pairs_mut()
                .append_pair("mimeType", "text/plain");
            let fallback = self
                .http
                .get(txt_url)
                .bearer_auth(token)
                .send()
                .map_err(|error| {
                    format!("Export texte du Google Doc ({file_id}) échoué : {error}")
                })?;
            if fallback.status().is_success() {
                return fallback.bytes().map(|b| b.to_vec()).map_err(|error| {
                    format!("Lecture export texte ({file_id}) échouée : {error}")
                });
            }
        }

        let body = response.text().unwrap_or_default();
        Err(Self::parse_api_error(
            status,
            &body,
            &format!("Export Google Doc {file_id} en Markdown"),
        ))
    }

    #[allow(clippy::too_many_arguments)]
    fn collect_remote_tree(
        &self,
        token: &str,
        parent_id: &str,
        prefix: &str,
        max_media_bytes: u64,
        listing: &mut RemoteListing,
        cached_entries: &mut HashMap<String, CachedRemoteFile>,
    ) -> Result<(), String> {
        let children = self.list_children(token, parent_id)?;
        for child in children {
            if child.name.starts_with('.')
                || child.name.ends_with(".tmp")
                || child.name.ends_with(".lock")
                || child.name.eq_ignore_ascii_case(GEMINI_INDEX_FILE)
            {
                continue;
            }
            if child.name.contains('/') || child.name.contains('\\') {
                continue;
            }
            let rel_raw = if prefix.is_empty() {
                child.name.clone()
            } else {
                format!("{prefix}/{}", child.name)
            };

            if child.mime_type == FOLDER_MIME {
                self.collect_remote_tree(
                    token,
                    &child.id,
                    &rel_raw,
                    max_media_bytes,
                    listing,
                    cached_entries,
                )?;
                continue;
            }

            // Native Google Workspace files (Docs, Sheets, Slides...)
            if child.mime_type.starts_with(GOOGLE_WORKSPACE_MIME_PREFIX) {
                if child.mime_type == GOOGLE_DOC_MIME && self.convert_google_docs {
                    let mirror_rel = if rel_raw.to_ascii_lowercase().ends_with(".md") {
                        rel_raw.clone()
                    } else {
                        format!("{rel_raw}.md")
                    };
                    if !mirror_rel.starts_with("docs/") {
                        listing.skipped_remote.push(SkippedFile {
                            relative_path: mirror_rel,
                            reason: "Google Doc hors dossier docs/ (déplace-le dans docs/ pour l’import Markdown)".to_owned(),
                            size_bytes: 0,
                        });
                        continue;
                    }
                    let exported = self.export_google_doc_as_markdown(token, &child.id)?;
                    let sha = sha256_bytes(&exported);
                    let size_bytes = exported.len() as u64;
                    let modified_ms = child
                        .modified_time
                        .as_deref()
                        .and_then(parse_rfc3339_ms)
                        .unwrap_or(0);
                    listing.files.insert(
                        mirror_rel.clone(),
                        FileSnapshot {
                            relative_path: mirror_rel.clone(),
                            sha256: sha,
                            size_bytes,
                            modified_ms,
                        },
                    );
                    cached_entries.insert(
                        mirror_rel,
                        CachedRemoteFile {
                            id: child.id,
                            mime_type: child.mime_type,
                            cached_bytes: Some(exported),
                        },
                    );
                } else {
                    listing.gdoc_shortcuts.push(rel_raw);
                }
                continue;
            }

            if !rel_raw.starts_with("docs/") && !rel_raw.starts_with("medias/") {
                listing.skipped_remote.push(SkippedFile {
                    relative_path: rel_raw,
                    reason: "Hors dossiers docs/ et medias/ (place les retours Gemini dans docs/)"
                        .to_owned(),
                    size_bytes: child
                        .size
                        .as_deref()
                        .and_then(|s| s.parse::<u64>().ok())
                        .unwrap_or(0),
                });
                continue;
            }

            let size_bytes = child
                .size
                .as_deref()
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0);
            if rel_raw.starts_with("medias/") && size_bytes > max_media_bytes {
                listing.skipped_remote.push(SkippedFile {
                    relative_path: rel_raw,
                    reason: format!(
                        "Fichier Drive > {} Mo ignoré selon la limite configurée",
                        max_media_bytes / (1024 * 1024)
                    ),
                    size_bytes,
                });
                continue;
            }

            let (sha256, cached_bytes) =
                if let Some(checksum) = child.sha256_checksum.filter(|s| s.len() == 64) {
                    (checksum.to_ascii_lowercase(), None)
                } else {
                    let bytes = self.download_regular_file(token, &child.id)?;
                    let sha = sha256_bytes(&bytes);
                    (sha, Some(bytes))
                };
            let modified_ms = child
                .modified_time
                .as_deref()
                .and_then(parse_rfc3339_ms)
                .unwrap_or(0);

            listing.files.insert(
                rel_raw.clone(),
                FileSnapshot {
                    relative_path: rel_raw.clone(),
                    sha256,
                    size_bytes,
                    modified_ms,
                },
            );
            cached_entries.insert(
                rel_raw,
                CachedRemoteFile {
                    id: child.id,
                    mime_type: child.mime_type,
                    cached_bytes,
                },
            );
        }
        Ok(())
    }

    fn ensure_nested_parent_folder(
        &self,
        token: &str,
        project_folder_id: &str,
        segments: &[&str],
    ) -> Result<String, String> {
        let mut current = project_folder_id.to_owned();
        for segment in segments {
            if let Some(existing) = self.find_child_folder(token, &current, segment)? {
                current = existing;
            } else {
                current = self.create_child_folder(token, &current, segment)?;
            }
        }
        Ok(current)
    }

    fn find_existing_file_in_parent(
        &self,
        token: &str,
        parent_id: &str,
        file_name: &str,
    ) -> Result<Option<DriveFileMeta>, String> {
        let query = format!(
            "name = '{}' and '{}' in parents and mimeType != '{}' and trashed = false",
            escape_drive_query_literal(file_name),
            escape_drive_query_literal(parent_id),
            FOLDER_MIME
        );
        let mut url = Url::parse(&format!("{}/files", self.api_base_url))
            .map_err(|error| format!("URL recherche fichier Drive invalide : {error}"))?;
        url.query_pairs_mut()
            .append_pair("q", &query)
            .append_pair("fields", "files(id,name,mimeType)")
            .append_pair("pageSize", "5");
        let response = self
            .http
            .get(url)
            .bearer_auth(token)
            .send()
            .map_err(|error| {
                format!("Recherche fichier Drive « {file_name} » échouée : {error}")
            })?;
        let status = response.status();
        let body = response.text().unwrap_or_default();
        if !status.is_success() {
            return Err(Self::parse_api_error(
                status,
                &body,
                &format!("Recherche fichier Drive « {file_name} »"),
            ));
        }
        let parsed: DriveFileListResponse = serde_json::from_str(&body)
            .map_err(|error| format!("JSON Drive invalide : {error}"))?;
        Ok(parsed.files.into_iter().next())
    }

    fn update_file_media(
        &self,
        token: &str,
        file_id: &str,
        content_type: &str,
        bytes: &[u8],
    ) -> Result<(), String> {
        let url = format!("{}/files/{file_id}?uploadType=media", self.upload_base_url);
        let response = self
            .http
            .patch(&url)
            .bearer_auth(token)
            .header(reqwest::header::CONTENT_TYPE, content_type)
            .body(bytes.to_vec())
            .send()
            .map_err(|error| format!("Mise à jour fichier Drive ({file_id}) échouée : {error}"))?;
        let status = response.status();
        if !status.is_success() {
            let body = response.text().unwrap_or_default();
            return Err(Self::parse_api_error(
                status,
                &body,
                &format!("Mise à jour fichier Drive {file_id}"),
            ));
        }
        Ok(())
    }

    fn update_file_resumable(
        &self,
        token: &str,
        file_id: &str,
        content_type: &str,
        bytes: &[u8],
    ) -> Result<(), String> {
        let init_url = format!(
            "{}/files/{file_id}?uploadType=resumable&fields=id,name,mimeType",
            self.upload_base_url
        );
        let init_resp = self
            .http
            .patch(&init_url)
            .bearer_auth(token)
            .header(reqwest::header::CONTENT_TYPE, "application/json; charset=UTF-8")
            .header("X-Upload-Content-Type", content_type)
            .header("X-Upload-Content-Length", bytes.len().to_string())
            .body("{}")
            .send()
            .map_err(|error| {
                format!("Initialisation upload résumable Drive ({file_id}) échouée : {error}")
            })?;
        let init_status = init_resp.status();
        if !init_status.is_success() {
            let body = init_resp.text().unwrap_or_default();
            return Err(Self::parse_api_error(
                init_status,
                &body,
                &format!("Initialisation mise à jour résumable Drive {file_id}"),
            ));
        }
        let upload_uri = init_resp
            .headers()
            .get(reqwest::header::LOCATION)
            .and_then(|val| val.to_str().ok())
            .map(str::to_owned)
            .ok_or_else(|| {
                format!("En-tête Location absent pour l’upload résumable Drive ({file_id}).")
            })?;

        let put_resp = self
            .http
            .put(&upload_uri)
            .header(reqwest::header::CONTENT_TYPE, content_type)
            .body(bytes.to_vec())
            .send()
            .map_err(|error| {
                format!("Transfert résumable Drive ({file_id}) échoué : {error}")
            })?;
        let put_status = put_resp.status();
        if !put_status.is_success() {
            let body = put_resp.text().unwrap_or_default();
            return Err(Self::parse_api_error(
                put_status,
                &body,
                &format!("Transfert résumable Drive {file_id}"),
            ));
        }
        Ok(())
    }

    fn create_file_multipart(
        &self,
        token: &str,
        parent_id: &str,
        file_name: &str,
        content_type: &str,
        bytes: &[u8],
    ) -> Result<String, String> {
        let boundary = format!("track_content_boundary_{}", uuid::Uuid::new_v4().simple());
        let metadata = json!({
            "name": file_name,
            "parents": [parent_id],
        })
        .to_string();

        let mut body = Vec::with_capacity(metadata.len() + bytes.len() + 256);
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        body.extend_from_slice(b"Content-Type: application/json; charset=UTF-8\r\n\r\n");
        body.extend_from_slice(metadata.as_bytes());
        body.extend_from_slice(format!("\r\n--{boundary}\r\n").as_bytes());
        body.extend_from_slice(format!("Content-Type: {content_type}\r\n\r\n").as_bytes());
        body.extend_from_slice(bytes);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

        let url = format!(
            "{}/files?uploadType=multipart&fields=id,name,mimeType",
            self.upload_base_url
        );
        let response = self
            .http
            .post(&url)
            .bearer_auth(token)
            .header(
                reqwest::header::CONTENT_TYPE,
                format!("multipart/related; boundary={boundary}"),
            )
            .body(body)
            .send()
            .map_err(|error| format!("Envoi multipart Drive (« {file_name} ») échoué : {error}"))?;
        let status = response.status();
        let text = response.text().unwrap_or_default();
        if !status.is_success() {
            return Err(Self::parse_api_error(
                status,
                &text,
                &format!("Envoi fichier Drive « {file_name} »"),
            ));
        }
        let created: DriveFileMeta = serde_json::from_str(&text)
            .map_err(|error| format!("JSON retour upload Drive invalide : {error}"))?;
        Ok(created.id)
    }

    fn create_file_resumable(
        &self,
        token: &str,
        parent_id: &str,
        file_name: &str,
        content_type: &str,
        bytes: &[u8],
    ) -> Result<String, String> {
        let init_url = format!(
            "{}/files?uploadType=resumable&fields=id,name,mimeType",
            self.upload_base_url
        );
        let metadata = json!({
            "name": file_name,
            "parents": [parent_id],
        })
        .to_string();

        let init_resp = self
            .http
            .post(&init_url)
            .bearer_auth(token)
            .header(reqwest::header::CONTENT_TYPE, "application/json; charset=UTF-8")
            .header("X-Upload-Content-Type", content_type)
            .header("X-Upload-Content-Length", bytes.len().to_string())
            .body(metadata)
            .send()
            .map_err(|error| {
                format!("Initialisation upload résumable Drive (« {file_name} ») échouée : {error}")
            })?;
        let init_status = init_resp.status();
        if !init_status.is_success() {
            let body = init_resp.text().unwrap_or_default();
            return Err(Self::parse_api_error(
                init_status,
                &body,
                &format!("Initialisation envoi résumable Drive « {file_name} »"),
            ));
        }
        let upload_uri = init_resp
            .headers()
            .get(reqwest::header::LOCATION)
            .and_then(|val| val.to_str().ok())
            .map(str::to_owned)
            .ok_or_else(|| {
                format!("En-tête Location absent pour l’envoi résumable Drive (« {file_name} »).")
            })?;

        let put_resp = self
            .http
            .put(&upload_uri)
            .header(reqwest::header::CONTENT_TYPE, content_type)
            .body(bytes.to_vec())
            .send()
            .map_err(|error| {
                format!("Transfert résumable Drive (« {file_name} ») échoué : {error}")
            })?;
        let put_status = put_resp.status();
        let text = put_resp.text().unwrap_or_default();
        if !put_status.is_success() {
            return Err(Self::parse_api_error(
                put_status,
                &text,
                &format!("Transfert résumable Drive « {file_name} »"),
            ));
        }
        let created: DriveFileMeta = serde_json::from_str(&text)
            .map_err(|error| format!("JSON retour upload résumable Drive invalide : {error}"))?;
        Ok(created.id)
    }

    fn update_existing_file(
        &self,
        token: &str,
        file_id: &str,
        content_type: &str,
        bytes: &[u8],
    ) -> Result<(), String> {
        if bytes.len() > RESUMABLE_UPLOAD_THRESHOLD_BYTES {
            self.update_file_resumable(token, file_id, content_type, bytes)
        } else {
            self.update_file_media(token, file_id, content_type, bytes)
        }
    }

    fn create_new_file(
        &self,
        token: &str,
        parent_id: &str,
        file_name: &str,
        content_type: &str,
        bytes: &[u8],
    ) -> Result<String, String> {
        if bytes.len() > RESUMABLE_UPLOAD_THRESHOLD_BYTES {
            self.create_file_resumable(token, parent_id, file_name, content_type, bytes)
        } else {
            self.create_file_multipart(token, parent_id, file_name, content_type, bytes)
        }
    }
}

impl DriveSyncBackend for GoogleDriveApiV3Backend {
    fn kind(&self) -> DriveBackendKind {
        DriveBackendKind::ApiV3
    }

    fn probe(&self) -> Result<String, String> {
        let token = self.access_token()?;
        let url = format!(
            "{}/about?fields=user(emailAddress,displayName),storageQuota(usage,limit)",
            self.api_base_url
        );
        let response = self
            .http
            .get(&url)
            .bearer_auth(&token)
            .send()
            .map_err(|error| format!("Test de connexion Google Drive API v3 échoué : {error}"))?;
        let status = response.status();
        let body = response
            .text()
            .map_err(|error| format!("Réponse `/about` Google Drive illisible : {error}"))?;
        if !status.is_success() {
            return Err(Self::parse_api_error(
                status,
                &body,
                "Test de connexion Google Drive API v3",
            ));
        }
        let about: AboutResponse = serde_json::from_str(&body)
            .map_err(|error| format!("JSON `/about` Google Drive invalide : {error}"))?;

        if !self.configured_root_folder_id.is_empty() {
            let folder_url = format!(
                "{}/files/{}?fields=id,name,mimeType,trashed",
                self.api_base_url, self.configured_root_folder_id
            );
            let folder_resp = self
                .http
                .get(&folder_url)
                .bearer_auth(&token)
                .send()
                .map_err(|error| {
                    format!("Vérification du dossier racine Drive échouée : {error}")
                })?;
            let folder_status = folder_resp.status();
            let folder_body = folder_resp.text().unwrap_or_default();
            if !folder_status.is_success() {
                return Err(Self::parse_api_error(
                    folder_status,
                    &folder_body,
                    "Vérification du dossier racine Drive configuré",
                ));
            }
            let meta: DriveFileMeta = serde_json::from_str(&folder_body).map_err(|error| {
                format!("Métadonnées du dossier racine Drive invalides : {error}")
            })?;
            if meta.mime_type != FOLDER_MIME || meta.trashed.unwrap_or(false) {
                return Err(format!(
                    "L’ID configuré ({}) ne pointe pas vers un dossier Google Drive actif.",
                    self.configured_root_folder_id
                ));
            }
        }

        let identity = about
            .user
            .and_then(|u| u.email_address.or(u.display_name))
            .unwrap_or_else(|| "compte Google".to_owned());
        let quota_suffix = about
            .storage_quota
            .and_then(|q| {
                let usage = q.usage?.parse::<u64>().ok()?;
                let limit = q.limit?.parse::<u64>().ok()?;
                Some(format!(
                    " ({:.1} Go / {:.1} Go utilisés)",
                    usage as f64 / (1024.0 * 1024.0 * 1024.0),
                    limit as f64 / (1024.0 * 1024.0 * 1024.0)
                ))
            })
            .unwrap_or_default();

        Ok(format!(
            "API Google Drive v3 connectée : {identity}{quota_suffix}"
        ))
    }

    fn ensure_project_folder(&self, folder_name: &str) -> Result<String, String> {
        let token = self.access_token()?;
        let folder_id = self
            .resolve_project_folder_id(&token, folder_name, true)?
            .ok_or_else(|| "Impossible de créer le dossier projet sur Google Drive.".to_owned())?;
        Ok(format!(
            "https://drive.google.com/drive/folders/{folder_id}"
        ))
    }

    fn list_project_files(
        &self,
        folder_name: &str,
        max_media_bytes: u64,
    ) -> Result<RemoteListing, String> {
        let token = self.access_token()?;
        let Some(project_folder_id) = self.resolve_project_folder_id(&token, folder_name, false)?
        else {
            return Ok(RemoteListing {
                files: BTreeMap::new(),
                skipped_remote: Vec::new(),
                gdoc_shortcuts: Vec::new(),
                remote_folder_display: format!(
                    "Google Drive / {DEFAULT_ROOT_FOLDER_NAME} / {folder_name} (sera créé au premier envoi)"
                ),
            });
        };

        let mut listing = RemoteListing {
            files: BTreeMap::new(),
            skipped_remote: Vec::new(),
            gdoc_shortcuts: Vec::new(),
            remote_folder_display: format!(
                "https://drive.google.com/drive/folders/{project_folder_id}"
            ),
        };
        let mut cached_entries = HashMap::new();
        self.collect_remote_tree(
            &token,
            &project_folder_id,
            "",
            max_media_bytes,
            &mut listing,
            &mut cached_entries,
        )?;
        if let Ok(mut cache) = self.cache.lock() {
            cache
                .files_by_project
                .insert(folder_name.to_owned(), cached_entries);
        }
        Ok(listing)
    }

    fn read_file(&self, folder_name: &str, relative_path: &str) -> Result<Vec<u8>, String> {
        validate_mirror_relative_path(relative_path)?;
        let cached = self.cache.lock().ok().and_then(|cache| {
            cache
                .files_by_project
                .get(folder_name)
                .and_then(|map| map.get(relative_path))
                .cloned()
        });
        let entry = cached.ok_or_else(|| {
            format!("Fichier Google Drive introuvable dans le dernier inventaire : {relative_path}")
        })?;
        if let Some(bytes) = entry.cached_bytes {
            return Ok(bytes);
        }
        let token = self.access_token()?;
        if entry.mime_type == GOOGLE_DOC_MIME {
            self.export_google_doc_as_markdown(&token, &entry.id)
        } else {
            self.download_regular_file(&token, &entry.id)
        }
    }

    fn write_file(
        &self,
        folder_name: &str,
        relative_path: &str,
        bytes: &[u8],
    ) -> Result<(), String> {
        if relative_path != GEMINI_INDEX_FILE {
            validate_mirror_relative_path(relative_path)?;
        }
        let token = self.access_token()?;
        let project_folder_id = self
            .resolve_project_folder_id(&token, folder_name, true)?
            .ok_or_else(|| "Dossier projet Google Drive introuvable.".to_owned())?;

        // Check cached file first so updates keep the exact same Drive fileId (even for Google Docs).
        let cached_entry = self.cache.lock().ok().and_then(|cache| {
            cache
                .files_by_project
                .get(folder_name)
                .and_then(|map| map.get(relative_path))
                .cloned()
        });
        if let Some(existing) = cached_entry {
            let content_type = if existing.mime_type == GOOGLE_DOC_MIME {
                "text/markdown"
            } else {
                guess_mime_type(relative_path)
            };
            self.update_existing_file(&token, &existing.id, content_type, bytes)?;
            return Ok(());
        }

        let segments: Vec<&str> = relative_path.split('/').collect();
        let (parent_segments, file_name) = match segments.split_last() {
            Some((last, init)) => (init, *last),
            None => return Err(format!("Chemin Drive vide : {relative_path}")),
        };
        let parent_id =
            self.ensure_nested_parent_folder(&token, &project_folder_id, parent_segments)?;
        let content_type = guess_mime_type(relative_path);

        if let Some(existing) = self.find_existing_file_in_parent(&token, &parent_id, file_name)? {
            let update_mime = if existing.mime_type == GOOGLE_DOC_MIME {
                "text/markdown"
            } else {
                content_type
            };
            self.update_existing_file(&token, &existing.id, update_mime, bytes)?;
            if let Ok(mut cache) = self.cache.lock() {
                cache
                    .files_by_project
                    .entry(folder_name.to_owned())
                    .or_default()
                    .insert(
                        relative_path.to_owned(),
                        CachedRemoteFile {
                            id: existing.id,
                            mime_type: existing.mime_type,
                            cached_bytes: None,
                        },
                    );
            }
            return Ok(());
        }

        let created_id =
            self.create_new_file(&token, &parent_id, file_name, content_type, bytes)?;
        if let Ok(mut cache) = self.cache.lock() {
            cache
                .files_by_project
                .entry(folder_name.to_owned())
                .or_default()
                .insert(
                    relative_path.to_owned(),
                    CachedRemoteFile {
                        id: created_id,
                        mime_type: content_type.to_owned(),
                        cached_bytes: None,
                    },
                );
        }
        Ok(())
    }

    fn read_mailbox_file(
        &self,
        folder_name: &str,
        relative_path: &str,
    ) -> Result<Option<Vec<u8>>, String> {
        let segments = parse_mailbox_segments(relative_path)?;
        let (file_name, parent_segments) = segments
            .split_last()
            .ok_or_else(|| format!("Chemin boîte aux lettres vide : {relative_path}"))?;
        let token = self.access_token()?;
        let Some(mailbox_folder_id) =
            self.resolve_project_folder_id(&token, folder_name, false)?
        else {
            return Ok(None);
        };
        let mut parent_id = mailbox_folder_id;
        for segment in parent_segments {
            let Some(next_id) = self.find_child_folder(&token, &parent_id, segment)? else {
                return Ok(None);
            };
            parent_id = next_id;
        }
        let Some(existing) = self.find_existing_file_in_parent(&token, &parent_id, file_name)?
        else {
            return Ok(None);
        };
        let bytes = self.download_regular_file(&token, &existing.id)?;
        Ok(Some(bytes))
    }

    fn write_mailbox_file(
        &self,
        folder_name: &str,
        relative_path: &str,
        bytes: &[u8],
    ) -> Result<(), String> {
        let segments = parse_mailbox_segments(relative_path)?;
        let (file_name, parent_segments) = segments
            .split_last()
            .ok_or_else(|| format!("Chemin boîte aux lettres vide : {relative_path}"))?;
        let token = self.access_token()?;
        let mailbox_folder_id = self
            .resolve_project_folder_id(&token, folder_name, true)?
            .ok_or_else(|| format!("Dossier boîte Drive `{folder_name}` introuvable."))?;
        let parent_id =
            self.ensure_nested_parent_folder(&token, &mailbox_folder_id, parent_segments)?;
        let content_type = guess_mime_type(relative_path);

        if let Some(existing) = self.find_existing_file_in_parent(&token, &parent_id, file_name)? {
            self.update_existing_file(&token, &existing.id, content_type, bytes)?;
            return Ok(());
        }
        let _ = self.create_new_file(&token, &parent_id, file_name, content_type, bytes)?;
        Ok(())
    }

    fn delete_mailbox_file(
        &self,
        folder_name: &str,
        relative_path: &str,
    ) -> Result<bool, String> {
        let segments = parse_mailbox_segments(relative_path)?;
        let (file_name, parent_segments) = segments
            .split_last()
            .ok_or_else(|| format!("Chemin boîte aux lettres vide : {relative_path}"))?;
        let token = self.access_token()?;
        let Some(mailbox_folder_id) =
            self.resolve_project_folder_id(&token, folder_name, false)?
        else {
            return Ok(false);
        };
        let mut parent_id = mailbox_folder_id;
        for segment in parent_segments {
            let Some(next_id) = self.find_child_folder(&token, &parent_id, segment)? else {
                return Ok(false);
            };
            parent_id = next_id;
        }
        let Some(existing) = self.find_existing_file_in_parent(&token, &parent_id, file_name)?
        else {
            return Ok(false);
        };
        let url = format!("{}/files/{}", self.api_base_url, existing.id);
        let response = self
            .http
            .delete(&url)
            .bearer_auth(&token)
            .send()
            .map_err(|error| {
                format!("Suppression définitive Drive ({relative_path}) échouée : {error}")
            })?;
        let status = response.status();
        if status == reqwest::StatusCode::NOT_FOUND {
            return Ok(false);
        }
        if !status.is_success() {
            let body = response.text().unwrap_or_default();
            return Err(Self::parse_api_error(
                status,
                &body,
                &format!("Suppression définitive Drive « {relative_path} »"),
            ));
        }
        if let Ok(mut cache) = self.cache.lock()
            && let Some(project_map) = cache.files_by_project.get_mut(folder_name)
        {
            project_map.remove(relative_path);
        }
        Ok(true)
    }
}

fn parse_mailbox_segments(relative_path: &str) -> Result<Vec<&str>, String> {
    let trimmed = relative_path.trim();
    if trimmed.is_empty() || trimmed.starts_with('/') || trimmed.contains('\\') {
        return Err(format!("Chemin boîte aux lettres Drive invalide : {relative_path}"));
    }
    let segments: Vec<&str> = trimmed.split('/').collect();
    if segments
        .iter()
        .any(|seg| seg.is_empty() || *seg == "." || *seg == "..")
    {
        return Err(format!("Chemin boîte aux lettres Drive invalide : {relative_path}"));
    }
    Ok(segments)
}

fn escape_drive_query_literal(value: &str) -> String {
    value.replace('\\', "\\\\").replace('\'', "\\'")
}

fn guess_mime_type(relative_path: &str) -> &'static str {
    let ext = Path::new(relative_path)
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    match ext.as_str() {
        "md" => "text/markdown",
        "txt" | "srt" | "vtt" => "text/plain",
        "json" => "application/json",
        "csv" => "text/csv",
        "html" => "text/html",
        "svg" => "image/svg+xml",
        "yaml" | "yml" => "text/yaml",
        "pdf" => "application/pdf",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "flac" => "audio/flac",
        "m4a" => "audio/mp4",
        "ogg" => "audio/ogg",
        "mp4" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        _ => "application/octet-stream",
    }
}

fn parse_rfc3339_ms(raw: &str) -> Option<i64> {
    time::OffsetDateTime::parse(raw, &time::format_description::well_known::Rfc3339)
        .ok()
        .map(|dt| (dt.unix_timestamp_nanos() / 1_000_000) as i64)
}

#[cfg(test)]
mod tests {
    use super::{
        FOLDER_MIME, GOOGLE_DOC_MIME, GoogleDriveApiV3Backend, RESUMABLE_UPLOAD_THRESHOLD_BYTES,
    };
    use crate::google_drive::backend::DriveSyncBackend;
    use crate::google_drive::engine::{apply_sync_plan, build_sync_plan};
    use crate::google_drive::scope::{ProjectLocalRoots, sha256_bytes};
    use crate::google_drive::types::{ConflictPolicy, GoogleDriveConfig, SyncDirection};
    use serde_json::json;
    use std::collections::HashMap;
    use std::fs;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    };
    use std::thread;
    use std::time::Duration;

    #[derive(Clone)]
    struct MockDriveEntry {
        id: String,
        name: String,
        parent_id: String,
        mime_type: String,
        content: Vec<u8>,
    }

    struct MockDriveServer {
        base_url: String,
        entries: Arc<Mutex<HashMap<String, MockDriveEntry>>>,
        stop: Arc<AtomicBool>,
        handle: Option<thread::JoinHandle<()>>,
    }

    impl MockDriveServer {
        fn start() -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let port = listener.local_addr().unwrap().port();
            listener.set_nonblocking(true).unwrap();
            let base_url = format!("http://127.0.0.1:{port}");

            let entries = Arc::new(Mutex::new(HashMap::<String, MockDriveEntry>::new()));
            let stop = Arc::new(AtomicBool::new(false));
            let entries_bg = Arc::clone(&entries);
            let stop_bg = Arc::clone(&stop);
            let base_url_bg = base_url.clone();

            let handle = thread::spawn(move || {
                let mut next_id = 100u64;
                while !stop_bg.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            let _ = stream.set_nonblocking(false);
                            let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                            let req = read_http_request(&mut stream);
                            let (status, content_type, extra_headers, resp_body) =
                                handle_mock_drive_request(
                                    &req,
                                    &base_url_bg,
                                    &entries_bg,
                                    &mut next_id,
                                );
                            let header = format!(
                                "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\n{extra_headers}Content-Length: {}\r\nConnection: close\r\n\r\n",
                                resp_body.len()
                            );
                            let _ = stream.write_all(header.as_bytes());
                            let _ = stream.write_all(&resp_body);
                            let _ = stream.flush();
                        }
                        Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(10));
                        }
                        Err(_) => break,
                    }
                }
            });

            Self {
                base_url,
                entries,
                stop,
                handle: Some(handle),
            }
        }
    }

    impl Drop for MockDriveServer {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Relaxed);
            if let Some(handle) = self.handle.take() {
                let _ = handle.join();
            }
        }
    }

    struct RawHttpReq {
        method: String,
        target: String,
        headers: HashMap<String, String>,
        body: Vec<u8>,
    }

    fn read_http_request(stream: &mut std::net::TcpStream) -> RawHttpReq {
        let mut buf = Vec::new();
        let mut chunk = [0u8; 65536];
        let mut header_end = None;
        let mut content_length = 0usize;

        while let Ok(n) = stream.read(&mut chunk) {
            if n == 0 {
                break;
            }
            buf.extend_from_slice(&chunk[..n]);
            if header_end.is_none()
                && let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n")
            {
                header_end = Some(pos + 4);
                let header_str = String::from_utf8_lossy(&buf[..pos]);
                for line in header_str.lines().skip(1) {
                    if let Some((k, v)) = line.split_once(':')
                        && k.eq_ignore_ascii_case("content-length")
                    {
                        content_length = v.trim().parse().unwrap_or(0);
                    }
                }
            }
            if let Some(end) = header_end
                && buf.len() >= end + content_length
            {
                break;
            }
        }

        let end = header_end.unwrap_or(buf.len());
        let header_str = String::from_utf8_lossy(&buf[..end]);
        let mut lines = header_str.lines();
        let first = lines.next().unwrap_or("GET / HTTP/1.1");
        let mut parts = first.split_whitespace();
        let method = parts.next().unwrap_or("GET").to_owned();
        let target = parts.next().unwrap_or("/").to_owned();
        let mut headers = HashMap::new();
        for line in lines {
            if let Some((k, v)) = line.split_once(':') {
                headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_owned());
            }
        }
        let body = if end < buf.len() {
            buf[end..].to_vec()
        } else {
            Vec::new()
        };
        RawHttpReq {
            method,
            target,
            headers,
            body,
        }
    }

    fn handle_mock_drive_request(
        req: &RawHttpReq,
        base_url: &str,
        entries: &Arc<Mutex<HashMap<String, MockDriveEntry>>>,
        next_id: &mut u64,
    ) -> (&'static str, &'static str, String, Vec<u8>) {
        let parsed = url::Url::parse(&format!("http://localhost{}", req.target)).unwrap();
        let path = parsed.path().to_owned();
        let params: HashMap<String, String> = parsed.query_pairs().into_owned().collect();

        if req.method == "GET" && path == "/drive/v3/about" {
            let body = json!({
                "user": { "emailAddress": "creator@example.com", "displayName": "Creator" },
                "storageQuota": { "usage": "2147483648", "limit": "16106127360" }
            })
            .to_string()
            .into_bytes();
            return ("200 OK", "application/json", String::new(), body);
        }

        if req.method == "GET" && path == "/drive/v3/files" {
            let q = params.get("q").cloned().unwrap_or_default();
            let store = entries.lock().unwrap();
            let mut matched = Vec::new();
            for entry in store.values() {
                if !q.contains(&format!("'{}' in parents", entry.parent_id)) {
                    continue;
                }
                if let Some(after_name) = q.split("name = '").nth(1)
                    && let Some(expected_name) = after_name.split('\'').next()
                    && entry.name != expected_name
                {
                    continue;
                }
                if q.contains(&format!("mimeType = '{FOLDER_MIME}'"))
                    && entry.mime_type != FOLDER_MIME
                {
                    continue;
                }
                if q.contains(&format!("mimeType != '{FOLDER_MIME}'"))
                    && entry.mime_type == FOLDER_MIME
                {
                    continue;
                }
                let sha = if entry.mime_type == FOLDER_MIME || entry.mime_type == GOOGLE_DOC_MIME {
                    None
                } else {
                    Some(sha256_bytes(&entry.content))
                };
                matched.push(json!({
                    "id": entry.id,
                    "name": entry.name,
                    "mimeType": entry.mime_type,
                    "size": entry.content.len().to_string(),
                    "sha256Checksum": sha,
                    "modifiedTime": "2026-12-01T16:00:00Z"
                }));
            }
            let body = json!({ "files": matched }).to_string().into_bytes();
            return ("200 OK", "application/json", String::new(), body);
        }

        if req.method == "POST" && path == "/drive/v3/files" {
            let payload: serde_json::Value = serde_json::from_slice(&req.body).unwrap();
            *next_id += 1;
            let id = format!("id-{next_id}");
            let name = payload["name"].as_str().unwrap().to_owned();
            let mime = payload["mimeType"].as_str().unwrap().to_owned();
            let parent = payload["parents"][0].as_str().unwrap().to_owned();
            entries.lock().unwrap().insert(
                id.clone(),
                MockDriveEntry {
                    id: id.clone(),
                    name: name.clone(),
                    parent_id: parent,
                    mime_type: mime.clone(),
                    content: Vec::new(),
                },
            );
            let body = json!({ "id": id, "name": name, "mimeType": mime })
                .to_string()
                .into_bytes();
            return ("200 OK", "application/json", String::new(), body);
        }

        if req.method == "POST"
            && path == "/upload/drive/v3/files"
            && params.get("uploadType").map(String::as_str) == Some("resumable")
        {
            let payload: serde_json::Value = serde_json::from_slice(&req.body).unwrap();
            *next_id += 1;
            let id = format!("resumable-{next_id}");
            let name = payload["name"].as_str().unwrap().to_owned();
            let parent = payload["parents"][0].as_str().unwrap().to_owned();
            let mime = req
                .headers
                .get("x-upload-content-type")
                .cloned()
                .unwrap_or_else(|| "application/octet-stream".to_owned());
            entries.lock().unwrap().insert(
                id.clone(),
                MockDriveEntry {
                    id: id.clone(),
                    name,
                    parent_id: parent,
                    mime_type: mime,
                    content: Vec::new(),
                },
            );
            let location = format!("Location: {base_url}/resumable/{id}\r\n");
            return ("200 OK", "application/json", location, Vec::new());
        }

        if req.method == "POST" && path == "/upload/drive/v3/files" {
            let ct = req.headers.get("content-type").cloned().unwrap_or_default();
            let boundary = ct.split("boundary=").nth(1).unwrap_or("b");
            let raw = String::from_utf8_lossy(&req.body);
            let parts: Vec<&str> = raw.split(&format!("--{boundary}")).collect();
            let meta_part = parts.get(1).copied().unwrap_or("");
            let file_part = parts.get(2).copied().unwrap_or("");
            let meta_json = meta_part.split("\r\n\r\n").nth(1).unwrap_or("{}").trim();
            let content_raw = file_part
                .split("\r\n\r\n")
                .nth(1)
                .unwrap_or("")
                .trim_end_matches("\r\n");
            let payload: serde_json::Value = serde_json::from_str(meta_json).unwrap();
            *next_id += 1;
            let id = format!("file-{next_id}");
            let name = payload["name"].as_str().unwrap().to_owned();
            let parent = payload["parents"][0].as_str().unwrap().to_owned();
            entries.lock().unwrap().insert(
                id.clone(),
                MockDriveEntry {
                    id: id.clone(),
                    name: name.clone(),
                    parent_id: parent,
                    mime_type: "text/markdown".to_owned(),
                    content: content_raw.as_bytes().to_vec(),
                },
            );
            let body = json!({ "id": id, "name": name, "mimeType": "text/markdown" })
                .to_string()
                .into_bytes();
            return ("200 OK", "application/json", String::new(), body);
        }

        if req.method == "PATCH"
            && path.starts_with("/upload/drive/v3/files/")
            && params.get("uploadType").map(String::as_str) == Some("resumable")
        {
            let file_id = path.trim_start_matches("/upload/drive/v3/files/");
            if entries.lock().unwrap().contains_key(file_id) {
                let location = format!("Location: {base_url}/resumable/{file_id}\r\n");
                return ("200 OK", "application/json", location, Vec::new());
            }
            return ("404 Not Found", "application/json", String::new(), b"{}".to_vec());
        }

        if req.method == "PUT" && path.starts_with("/resumable/") {
            let file_id = path.trim_start_matches("/resumable/");
            if let Some(entry) = entries.lock().unwrap().get_mut(file_id) {
                entry.content = req.body.clone();
                let body =
                    json!({ "id": entry.id, "name": entry.name, "mimeType": entry.mime_type })
                        .to_string()
                        .into_bytes();
                return ("200 OK", "application/json", String::new(), body);
            }
            return ("404 Not Found", "application/json", String::new(), b"{}".to_vec());
        }

        if req.method == "PATCH" && path.starts_with("/upload/drive/v3/files/") {
            let file_id = path.trim_start_matches("/upload/drive/v3/files/");
            if let Some(entry) = entries.lock().unwrap().get_mut(file_id) {
                entry.content = req.body.clone();
                let body =
                    json!({ "id": entry.id, "name": entry.name, "mimeType": entry.mime_type })
                        .to_string()
                        .into_bytes();
                return ("200 OK", "application/json", String::new(), body);
            }
            return ("404 Not Found", "application/json", String::new(), b"{}".to_vec());
        }

        if req.method == "GET" && path.starts_with("/drive/v3/files/") && path.ends_with("/export")
        {
            let file_id = path
                .trim_start_matches("/drive/v3/files/")
                .trim_end_matches("/export");
            if let Some(entry) = entries.lock().unwrap().get(file_id) {
                return ("200 OK", "text/markdown", String::new(), entry.content.clone());
            }
            return ("404 Not Found", "application/json", String::new(), b"{}".to_vec());
        }

        if req.method == "GET" && path.starts_with("/drive/v3/files/") {
            let file_id = path.trim_start_matches("/drive/v3/files/");
            if let Some(entry) = entries.lock().unwrap().get(file_id) {
                if params.get("alt").map(String::as_str) == Some("media") {
                    return (
                        "200 OK",
                        "application/octet-stream",
                        String::new(),
                        entry.content.clone(),
                    );
                }
                let body = json!({
                    "id": entry.id,
                    "name": entry.name,
                    "mimeType": entry.mime_type,
                    "trashed": false
                })
                .to_string()
                .into_bytes();
                return ("200 OK", "application/json", String::new(), body);
            }
            return ("404 Not Found", "application/json", String::new(), b"{}".to_vec());
        }

        ("404 Not Found", "application/json", String::new(), b"{}".to_vec())
    }

    #[test]
    fn api_v3_end_to_end_probe_push_and_pull_google_doc_as_markdown() {
        let server = MockDriveServer::start();
        let backend = GoogleDriveApiV3Backend::new_for_test(
            &format!("{}/drive/v3", server.base_url),
            &format!("{}/upload/drive/v3", server.base_url),
            "mock-token",
            "",
            true,
        );

        let probe = backend.probe().unwrap();
        assert!(probe.contains("creator@example.com"));
        assert!(probe.contains("2.0 Go / 15.0 Go"));

        let temp_root = std::env::temp_dir().join(format!(
            "track-gdrive-apiv3-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let project_dir = temp_root.join("project").join("00000016");
        fs::create_dir_all(&project_dir).unwrap();
        fs::write(
            project_dir.join("Info.md"),
            "- Identifiant Studio (`projectId`) : `projet-16`\n",
        )
        .unwrap();
        fs::write(project_dir.join("plan.md"), "# Plan initial\n").unwrap();

        let roots = ProjectLocalRoots {
            folder_id: "00000016".to_owned(),
            project_id: "projet-16".to_owned(),
            project_title: "Chevaline".to_owned(),
            project_dir: project_dir.clone(),
            media_dir: None,
        };
        let config = GoogleDriveConfig::default();

        // 1. Push local docs to Drive API v3.
        let plan = build_sync_plan(
            &roots,
            &backend,
            &config,
            None,
            SyncDirection::Bidirectional,
        )
        .unwrap();
        assert_eq!(plan.push_count, 2);
        let (report, state) = apply_sync_plan(
            &roots,
            &backend,
            &config,
            None,
            Some(&plan.plan_digest),
            SyncDirection::Bidirectional,
            ConflictPolicy::Skip,
        )
        .unwrap();
        assert_eq!(report.pushed_files.len(), 2);
        assert!(report.gemini_index_written);
        assert!(state.remote_folder_id.is_some());

        // 2. Simulate Gemini creating a native Google Doc inside `docs/` on Drive.
        let docs_folder_id = server
            .entries
            .lock()
            .unwrap()
            .values()
            .find(|e| e.name == "docs" && e.mime_type == FOLDER_MIME)
            .unwrap()
            .id
            .clone();
        server.entries.lock().unwrap().insert(
            "gdoc-gemini-1".to_owned(),
            MockDriveEntry {
                id: "gdoc-gemini-1".to_owned(),
                name: "proposition_gemini".to_owned(),
                parent_id: docs_folder_id,
                mime_type: GOOGLE_DOC_MIME.to_owned(),
                content: b"# Script propose par Gemini\n\nHook 3 secondes.\n".to_vec(),
            },
        );

        // 3. Plan & Pull -> Google Doc must be exported as `docs/proposition_gemini.md`!
        let pull_plan = build_sync_plan(
            &roots,
            &backend,
            &config,
            Some(&state),
            SyncDirection::Bidirectional,
        )
        .unwrap();
        assert_eq!(pull_plan.pull_count, 1);
        assert_eq!(
            pull_plan.actions[0].relative_path,
            "docs/proposition_gemini.md"
        );
        let (pull_report, _) = apply_sync_plan(
            &roots,
            &backend,
            &config,
            Some(&state),
            Some(&pull_plan.plan_digest),
            SyncDirection::Bidirectional,
            ConflictPolicy::Skip,
        )
        .unwrap();
        assert_eq!(pull_report.pulled_files, vec!["docs/proposition_gemini.md"]);
        assert_eq!(
            fs::read_to_string(project_dir.join("proposition_gemini.md")).unwrap(),
            "# Script propose par Gemini\n\nHook 3 secondes.\n"
        );

        let _ = fs::remove_dir_all(&temp_root);
    }

    #[test]
    fn api_v3_uses_resumable_upload_for_large_media_files() {
        let server = MockDriveServer::start();
        let backend = GoogleDriveApiV3Backend::new_for_test(
            &format!("{}/drive/v3", server.base_url),
            &format!("{}/upload/drive/v3", server.base_url),
            "mock-token",
            "",
            true,
        );

        let large_bytes = vec![0x5Au8; RESUMABLE_UPLOAD_THRESHOLD_BYTES + 1024];
        backend
            .write_file(
                "00000016 - Test",
                "medias/04_rendus/previews_360p/preview.mp4",
                &large_bytes,
            )
            .unwrap();

        let created = server
            .entries
            .lock()
            .unwrap()
            .values()
            .find(|entry| entry.name == "preview.mp4")
            .cloned()
            .expect("resumable file created");
        assert!(created.id.starts_with("resumable-"));
        assert_eq!(created.content.len(), large_bytes.len());

        // Updating an existing large file also uses resumable upload.
        let updated_bytes = vec![0xA5u8; RESUMABLE_UPLOAD_THRESHOLD_BYTES + 2048];
        backend
            .write_file(
                "00000016 - Test",
                "medias/04_rendus/previews_360p/preview.mp4",
                &updated_bytes,
            )
            .unwrap();
        let updated = server
            .entries
            .lock()
            .unwrap()
            .get(&created.id)
            .cloned()
            .unwrap();
        assert_eq!(updated.content.len(), updated_bytes.len());
    }
}
