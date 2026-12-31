//! Coffre d'actifs cloud 0 € : manifeste, cache local LRU et sauvegarde SQLite.
//!
//! Le manifeste peut être publié sur un Index Edge gratuit (Cloudflare Workers et D1).
//!
//! Le catalogue lit le manifeste local sans réseau. Un actif n'est téléchargé qu'au premier usage,
//! contrôlé par SHA-256, puis partagé entre tous les projets.

pub mod b2_backup;
pub mod cache;
pub mod downloader;
pub mod edge_sync;
pub mod keyring;
pub mod manifest;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use self::cache::{DEFAULT_MAX_CACHE_BYTES, VaultCacheStore, collect_pinned_sha256s};
use self::downloader::{DownloadSpec, download_verified_with_resume};
use self::edge_sync::{ManifestFetch, PushPlan, SavedEtag};
use self::keyring::SecretInput;
use self::manifest::{DownloadTarget, VaultAssetEntry, VaultAuth, VaultManifest};
use super::cloud_stt::chunker::TempDirCleanup;
use super::composition::{
    AudioClip, AudioClipKind, Composition, CompositionAsset, CompositionAssetKind,
    CompositionTrack, inspect_composition_asset_media,
};

pub const CATALOG_PREFIX: &str = "vault:";
const MIB: u64 = 1024 * 1024;
const CACHE_MB_RANGE: std::ops::RangeInclusive<u64> = 64..=51_200;

/// Protège la lecture-modification-écriture de l'index entre les appels du même processus.
static CACHE_INDEX_LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultProvider {
    HuggingFace,
    Github,
    BackblazeB2,
    EdgeIndex,
}

impl VaultProvider {
    pub const ALL: [Self; 4] = [
        Self::HuggingFace,
        Self::Github,
        Self::BackblazeB2,
        Self::EdgeIndex,
    ];

    pub fn parse(raw: &str) -> Result<Self, String> {
        Self::ALL
            .into_iter()
            .find(|provider| provider.id() == raw.trim())
            .ok_or_else(|| "Fournisseur inconnu (attendu : hf, github, b2 ou edge).".to_owned())
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::HuggingFace => "hf",
            Self::Github => "github",
            Self::BackblazeB2 => "b2",
            Self::EdgeIndex => "edge",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::HuggingFace => "Hugging Face",
            Self::Github => "GitHub Releases",
            Self::BackblazeB2 => "Backblaze B2",
            Self::EdgeIndex => "Index Edge (Cloudflare D1)",
        }
    }
}

/// Emplacements du Coffre sous `<desktop_data>/editing-studio/asset-vault`.
#[derive(Debug, Clone)]
pub struct VaultPaths {
    root: PathBuf,
}

impl VaultPaths {
    pub fn desktop() -> Result<Self, String> {
        Ok(Self::at(
            crate::desktop_data::root()?
                .join("editing-studio")
                .join("asset-vault"),
        ))
    }

    pub fn at(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn manifest(&self) -> PathBuf {
        self.root.join("catalog-index.v1.json")
    }

    fn cache_dir(&self) -> PathBuf {
        self.root.join("cache")
    }

    fn settings(&self) -> PathBuf {
        self.root.join("vault-settings.json")
    }

    fn with_cache<T>(&self, action: impl FnOnce(&mut VaultCacheStore) -> T) -> T {
        let _guard = CACHE_INDEX_LOCK
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        action(&mut VaultCacheStore::open_at(&self.root))
    }
}

/// Préférences non secrètes.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct VaultSettings {
    pub manifest_url: Option<String>,
    pub max_cache_bytes: u64,
    /// Adresse de base de l'Index Edge, sans `/v1/manifest`.
    pub edge_index_url: Option<String>,
    /// Version du manifeste local, telle que l'a nommée le serveur d'où il vient.
    pub edge_manifest_etag: Option<SavedEtag>,
}

impl Default for VaultSettings {
    fn default() -> Self {
        Self {
            manifest_url: None,
            max_cache_bytes: DEFAULT_MAX_CACHE_BYTES,
            edge_index_url: None,
            edge_manifest_etag: None,
        }
    }
}

impl VaultSettings {
    pub fn load(paths: &VaultPaths) -> Self {
        std::fs::read(paths.settings())
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, paths: &VaultPaths) -> Result<(), String> {
        manifest::write_json_atomic(&paths.settings(), self)
    }
}

#[derive(Default)]
pub struct VaultConfigRequest {
    pub provider: Option<String>,
    pub token: Option<String>,
    pub key_id: Option<String>,
    pub app_key: Option<String>,
    pub bucket_id: Option<String>,
    pub manifest_url: Option<String>,
    pub max_cache_mb: Option<u64>,
    pub edge_url: Option<String>,
    pub delete: bool,
}

fn now_epoch_sec() -> i64 {
    time::OffsetDateTime::now_utc().unix_timestamp()
}

fn cache_mb_to_bytes(max_cache_mb: u64) -> Result<u64, String> {
    if CACHE_MB_RANGE.contains(&max_cache_mb) {
        Ok(max_cache_mb * MIB)
    } else {
        Err(format!(
            "La limite du cache doit être comprise entre {} et {} Mo.",
            CACHE_MB_RANGE.start(),
            CACHE_MB_RANGE.end()
        ))
    }
}

fn pinned_sha256s(project_id: Option<&str>) -> Result<BTreeSet<String>, String> {
    let database = crate::storage::Database::open()?;
    collect_pinned_sha256s(&database.connection, project_id)
}

pub fn slug_of(item_id: &str) -> Result<&str, String> {
    let slug = item_id.trim();
    let slug = slug.strip_prefix(CATALOG_PREFIX).unwrap_or(slug);
    if manifest::is_valid_slug(slug) {
        Ok(slug)
    } else {
        Err("Identifiant du Coffre invalide (attendu : vault:<slug>).".to_owned())
    }
}

fn find_entry(paths: &VaultPaths, item_id: &str) -> Result<VaultAssetEntry, String> {
    let slug = slug_of(item_id)?;
    manifest::load_local_manifest(&paths.manifest())?
        .ok_or_else(|| {
            "Aucun manifeste local : lancez d'abord « editing-studio vault sync ».".to_owned()
        })?
        .find(slug)
        .cloned()
        .ok_or_else(|| format!("Actif absent du manifeste : {slug}"))
}

/// État du cache, du manifeste et des fournisseurs. Aucun secret brut, aucun réseau.
pub fn vault_status(project_id: Option<&str>) -> Result<Value, String> {
    let paths = VaultPaths::desktop()?;
    let settings = VaultSettings::load(&paths);
    let pinned = pinned_sha256s(None)?;
    let (manifest, manifest_error) = match manifest::load_local_manifest(&paths.manifest()) {
        Ok(manifest) => (manifest, None),
        Err(message) => (None, Some(message)),
    };
    let project_pinned = project_id.map(|id| pinned_sha256s(Some(id))).transpose()?;
    Ok(paths.with_cache(|store| {
        let project = project_id.zip(project_pinned).map(|(id, used)| {
            let missing: Vec<&str> = used
                .iter()
                .filter(|sha256| !store.contains_sha256(sha256))
                .filter_map(|sha256| {
                    let assets = &manifest.as_ref()?.assets;
                    let entry = assets.iter().find(|entry| entry.sha256 == *sha256)?;
                    Some(entry.slug.as_str())
                })
                .collect();
            json!({ "projectId": id, "usedCount": used.len(), "missingSlugs": missing })
        });
        json!({
            "ok": true,
            "cache": {
                "totalBytes": store.total_bytes(),
                "maxBytes": settings.max_cache_bytes,
                "assetCount": store.entries().count(),
                "pinnedCount": store
                    .entries()
                    .filter(|entry| pinned.contains(&entry.sha256))
                    .count(),
            },
            "manifest": {
                "present": manifest.is_some(),
                "url": settings.manifest_url,
                "updatedAt": manifest.as_ref().map(|m| m.updated_at.as_str()),
                "assetCount": manifest.as_ref().map_or(0, |m| m.assets.len()),
                "error": manifest_error,
            },
            "edge": { "url": settings.edge_index_url },
            "providers": keyring::build_provider_probes(&keyring::resolve_credentials()),
            "project": project,
        })
    }))
}

/// Enregistre ou supprime une clé, l'adresse du manifeste et la limite du cache. Tout est validé
/// avant la première écriture. Sans argument, renvoie simplement l'état.
pub fn vault_apply_config(request: &VaultConfigRequest) -> Result<Value, String> {
    let provider = request
        .provider
        .as_deref()
        .map(VaultProvider::parse)
        .transpose()?;
    let input = SecretInput {
        token: request.token.as_deref(),
        key_id: request.key_id.as_deref(),
        app_key: request.app_key.as_deref(),
        bucket_id: request.bucket_id.as_deref(),
    };
    let has_secret = [input.token, input.key_id, input.app_key, input.bucket_id]
        .iter()
        .any(Option::is_some);
    match provider {
        None if has_secret || request.delete => {
            return Err("Précisez le fournisseur : hf, github, b2 ou edge.".to_owned());
        }
        Some(_) if request.delete && has_secret => {
            return Err("Choisissez : enregistrer une clé ou la supprimer.".to_owned());
        }
        Some(provider) if !request.delete => keyring::check_secret_input(provider, &input)?,
        _ => {}
    }
    let paths = VaultPaths::desktop()?;
    let mut settings = VaultSettings::load(&paths);
    if let Some(url) = request.manifest_url.as_deref() {
        settings.manifest_url = Some(downloader::assert_allowed_free_vault_host(url)?.into());
    }
    if let Some(url) = request.edge_url.as_deref() {
        settings.edge_index_url = Some(edge_sync::assert_allowed_edge_index_url(url)?);
    }
    if let Some(max_cache_mb) = request.max_cache_mb {
        settings.max_cache_bytes = cache_mb_to_bytes(max_cache_mb)?;
    }
    if settings != VaultSettings::load(&paths) {
        settings.save(&paths)?;
    }
    match provider {
        Some(provider) if request.delete => keyring::delete_provider(provider)?,
        Some(provider) => keyring::save_provider(provider, &input)?,
        None => {}
    }
    vault_status(None)
}

fn store_manifest(paths: &VaultPaths, manifest: &VaultManifest) -> Result<Value, String> {
    manifest::save_local_manifest(&paths.manifest(), manifest)?;
    Ok(manifest_report(paths, manifest))
}

fn manifest_report(paths: &VaultPaths, manifest: &VaultManifest) -> Value {
    let cached = cache::cached_file_names(paths.root());
    let cached_count = manifest
        .assets
        .iter()
        .filter(|e| cached.contains(&cache::cache_file_name(&e.sha256, &e.extension)))
        .count();
    json!({
        "ok": true,
        "assetCount": manifest.assets.len(),
        "cachedCount": cached_count,
        "updatedAt": manifest.updated_at,
    })
}

fn remember_etag(paths: &VaultPaths, etag: Option<SavedEtag>) -> Result<(), String> {
    let mut settings = VaultSettings::load(paths);
    if settings.edge_manifest_etag == etag {
        return Ok(());
    }
    settings.edge_manifest_etag = etag;
    settings.save(paths)
}

/// `workers.dev` est partagé par tous les clients Cloudflare : le jeton Edge ne part que vers une
/// adresse enregistrée par l'utilisateur, jamais vers une adresse donnée au passage.
fn restrict_edge_token(settings: &VaultSettings, mut target: DownloadTarget) -> DownloadTarget {
    let is_saved = [&settings.edge_index_url, &settings.manifest_url]
        .into_iter()
        .flatten()
        .filter_map(|url| downloader::manifest_target(url).ok())
        .any(|saved| saved.url == target.url);
    if target.auth == VaultAuth::EdgeIndex && !is_saved {
        target.auth = VaultAuth::None;
    }
    target
}

/// Cœur testable : `fetch` reçoit l'`ETag` connu si le manifeste local en provient encore.
fn sync_from_remote(
    paths: &VaultPaths,
    url: &str,
    fetch: impl FnOnce(Option<&str>) -> Result<ManifestFetch, String>,
) -> Result<Value, String> {
    let local = manifest::load_local_manifest(&paths.manifest())
        .ok()
        .flatten();
    let known = VaultSettings::load(paths)
        .edge_manifest_etag
        .filter(|saved| saved.url == url && local.is_some());
    match fetch(known.as_ref().map(|saved| saved.value.as_str()))? {
        ManifestFetch::NotModified => {
            let (manifest, etag) = local.zip(known).ok_or_else(|| {
                "Le serveur annonce un manifeste inchangé, mais aucun n'est enregistré ici."
                    .to_owned()
            })?;
            let mut report = manifest_report(paths, &manifest);
            report["notModified"] = true.into();
            report["etag"] = etag.value.into();
            Ok(report)
        }
        ManifestFetch::Fresh { bytes, etag } => {
            let mut report = store_manifest(paths, &manifest::parse_manifest(&bytes)?)?;
            report["notModified"] = false.into();
            report["etag"] = etag.clone().into();
            remember_etag(
                paths,
                etag.map(|value| SavedEtag {
                    url: url.to_owned(),
                    value,
                }),
            )?;
            Ok(report)
        }
    }
}

/// Remplace le manifeste local depuis un fichier, une adresse, ou l'adresse enregistrée (à défaut,
/// l'Index Edge).
pub fn vault_sync_manifest(
    manifest_url: Option<&str>,
    manifest_path: Option<&str>,
) -> Result<Value, String> {
    let paths = VaultPaths::desktop()?;
    if let Some(path) = manifest_path {
        if manifest_url.is_some() {
            return Err("Choisissez une adresse ou un fichier, pas les deux.".to_owned());
        }
        let report = store_manifest(&paths, &manifest::read_manifest_file(Path::new(path))?)?;
        remember_etag(&paths, None)?;
        return Ok(report);
    }
    let settings = VaultSettings::load(&paths);
    let url = manifest_url
        .or(settings.manifest_url.as_deref())
        .or(settings.edge_index_url.as_deref())
        .ok_or_else(|| {
            "Aucune adresse de manifeste : précisez-la ou enregistrez-la dans Clés Coffre Cloud."
                .to_owned()
        })?;
    let target = restrict_edge_token(&settings, downloader::manifest_target(url)?);
    let credentials = keyring::resolve_credentials();
    sync_from_remote(&paths, &target.url, |etag| {
        edge_sync::fetch_manifest_with_etag(&target, &credentials, etag)
    })
}

/// Cœur testable : `send` publie et rend le nouvel `ETag`. Il n'est jamais appelé en `dry_run`.
fn push_manifest_from(
    paths: &VaultPaths,
    edge_url: Option<&str>,
    manifest_path: Option<&str>,
    dry_run: bool,
    edge_token_configured: bool,
    send: impl FnOnce(&PushPlan) -> Result<String, String>,
) -> Result<Value, String> {
    let settings = VaultSettings::load(paths);
    let base = edge_url
        .or(settings.edge_index_url.as_deref())
        .ok_or_else(|| {
            "Aucune adresse d'Index Edge : précisez --edge-url ou enregistrez-la dans Clés Coffre Cloud."
                .to_owned()
        })
        .and_then(edge_sync::assert_allowed_edge_index_url)?;
    let manifest = match manifest_path {
        Some(path) => manifest::read_manifest_file(Path::new(path))?,
        None => manifest::load_local_manifest(&paths.manifest())?.ok_or_else(|| {
            "Aucun manifeste local à publier : lancez d'abord « editing-studio vault sync » ou précisez --manifest-path."
                .to_owned()
        })?,
    };
    let plan = PushPlan::new(&base, &manifest)?;
    let mut report = json!({
        "ok": true,
        "dryRun": dry_run,
        "endpoint": plan.endpoint,
        "assetCount": manifest.assets.len(),
        "payloadBytes": plan.payload.len(),
        "sha256": plan.sha256,
        "edgeTokenConfigured": edge_token_configured,
    });
    if dry_run {
        return Ok(report);
    }
    let etag = send(&plan)?;
    // L'ETag ne vaut que si le manifeste local est celui publié. Sinon, la prochaine
    // synchronisation doit le retélécharger.
    if manifest_path.is_none() {
        remember_etag(
            paths,
            Some(SavedEtag {
                url: plan.endpoint.clone(),
                value: etag.clone(),
            }),
        )?;
    } else if settings
        .edge_manifest_etag
        .is_some_and(|saved| saved.url == plan.endpoint)
    {
        remember_etag(paths, None)?;
    }
    report["etag"] = etag.into();
    Ok(report)
}

/// Publie le manifeste sur l'Index Edge. `dry_run` contrôle tout sans réseau.
pub fn vault_push_manifest(
    edge_url: Option<&str>,
    manifest_path: Option<&str>,
    dry_run: bool,
) -> Result<Value, String> {
    let credentials = keyring::resolve_credentials();
    push_manifest_from(
        &VaultPaths::desktop()?,
        edge_url,
        manifest_path,
        dry_run,
        credentials.edge_token.is_some(),
        |plan| edge_sync::push_manifest_to_edge(plan, &credentials),
    )
}

/// Actif présent sur disque, prêt à être utilisé.
#[derive(Debug, Clone)]
pub struct MaterializedAsset {
    pub entry: VaultAssetEntry,
    pub path: PathBuf,
    pub downloaded: bool,
}

/// Cœur testable : `download` n'est appelé que si l'actif manque ou n'a pas la bonne taille.
pub fn materialize_entry(
    paths: &VaultPaths,
    entry: VaultAssetEntry,
    download: impl FnOnce(&DownloadSpec<'_>) -> Result<PathBuf, String>,
) -> Result<MaterializedAsset, String> {
    let cached = paths.with_cache(|store| {
        store.get_cached_path(&entry.sha256, &entry.extension, now_epoch_sec())
    })?;
    if let Some(path) = cached
        && std::fs::metadata(&path).is_ok_and(|meta| meta.len() == entry.size_bytes)
    {
        return Ok(MaterializedAsset {
            entry,
            path,
            downloaded: false,
        });
    }
    let path = download(&DownloadSpec {
        cache_dir: &paths.cache_dir(),
        sha256: &entry.sha256,
        extension: &entry.extension,
        size_bytes: entry.size_bytes,
    })?;
    paths.with_cache(|store| {
        store.register(
            &entry.sha256,
            &entry.extension,
            &entry.slug,
            now_epoch_sec(),
        )
    })?;
    Ok(MaterializedAsset {
        entry,
        path,
        downloaded: true,
    })
}

/// Rend un actif disponible localement : cache d'abord, téléchargement vérifié sinon.
pub fn vault_materialize_asset(item_id: &str) -> Result<MaterializedAsset, String> {
    let paths = VaultPaths::desktop()?;
    let entry = find_entry(&paths, item_id)?;
    let source = entry.source.clone();
    let asset = materialize_entry(&paths, entry, |spec| {
        let credentials = keyring::resolve_credentials();
        let target =
            manifest::resolve_download_target(&source, credentials.github_token.is_some())?;
        let mut fetch = downloader::http_fetcher(&target, &credentials)?;
        download_verified_with_resume(spec, &mut fetch)
    })?;
    // Le budget s'applique après chaque ajout. Si les épingles sont illisibles, on ne purge rien.
    if asset.downloaded
        && let Ok(mut pinned) = pinned_sha256s(None)
    {
        pinned.insert(asset.entry.sha256.clone());
        let max_bytes = VaultSettings::load(&paths).max_cache_bytes;
        let _ = paths
            .with_cache(|store| store.prune(max_bytes, &pinned, false, false, now_epoch_sec()));
    }
    Ok(asset)
}

pub fn vault_prefetch_asset(item_id: &str, project_id: Option<&str>) -> Result<Value, String> {
    let asset = vault_materialize_asset(item_id)?;
    let used_by_project = project_id
        .map(|id| pinned_sha256s(Some(id)))
        .transpose()?
        .map(|used| used.contains(&asset.entry.sha256));
    Ok(json!({
        "ok": true,
        "itemId": format!("{CATALOG_PREFIX}{}", asset.entry.slug),
        "path": asset.path.to_string_lossy(),
        "sha256": asset.entry.sha256,
        "sizeBytes": asset.entry.size_bytes,
        "downloaded": asset.downloaded,
        "usedByProject": used_by_project,
    }))
}

pub fn vault_prune_cache(
    max_cache_mb: Option<u64>,
    include_pinned: bool,
    dry_run: bool,
) -> Result<Value, String> {
    let paths = VaultPaths::desktop()?;
    let max_bytes = match max_cache_mb {
        Some(value) => cache_mb_to_bytes(value)?,
        None => VaultSettings::load(&paths).max_cache_bytes,
    };
    let pinned = pinned_sha256s(None)?;
    let result = paths.with_cache(|store| {
        store.prune(max_bytes, &pinned, include_pinned, dry_run, now_epoch_sec())
    })?;
    let mut value =
        serde_json::to_value(result).map_err(|error| format!("Résultat illisible : {error}"))?;
    value["ok"] = json!(true);
    value["maxBytes"] = json!(max_bytes);
    Ok(value)
}

pub fn vault_backup_sqlite(dry_run: bool) -> Result<Value, String> {
    let credentials = keyring::resolve_credentials();
    if !dry_run && credentials.b2.is_none() {
        return Err(
            "Backblaze B2 n'est pas configuré : ajoutez keyId, appKey et bucketId dans Clés Coffre Cloud."
                .to_owned(),
        );
    }
    let encryption_key = keyring::resolve_b2_backup_key()
        .map(|(raw, _)| keyring::decode_b2_backup_key(&raw))
        .transpose()?;
    let workspace = TempDirCleanup::create("tc_vault_backup")?;
    let snapshot = {
        let database = crate::storage::Database::open()?;
        b2_backup::backup_sqlite_from_conn_with_key(
            &database.connection,
            workspace.path(),
            now_epoch_sec(),
            encryption_key.as_ref(),
        )?
    };
    let file_id = match &credentials.b2 {
        Some((b2, _)) if !dry_run => Some(
            b2_backup::upload_snapshot(&snapshot, b2)
                .map_err(|message| credentials.redact(&message))?,
        ),
        _ => None,
    };
    Ok(json!({
        "ok": true,
        "dryRun": dry_run,
        "encrypted": encryption_key.is_some(),
        "fileName": snapshot.file_name,
        "sizeBytes": snapshot.size_bytes,
        "sha256": snapshot.sha256,
        "sha1": snapshot.sha1,
        "b2Configured": credentials.b2.is_some(),
        "fileId": file_id,
    }))
}

fn media_kind(extension: &str) -> Option<CompositionAssetKind> {
    match extension.to_ascii_lowercase().as_str() {
        "wav" | "mp3" | "ogg" | "opus" | "m4a" | "aac" | "flac" => {
            Some(CompositionAssetKind::Audio)
        }
        "png" | "jpg" | "jpeg" | "webp" => Some(CompositionAssetKind::Image),
        "mp4" | "webm" => Some(CompositionAssetKind::Video),
        _ => None,
    }
}

/// Ajoute l'actif à la composition : un son `audio_sfx` devient un clip sur la piste SFX, une image
/// ou une vidéo rejoint la médiathèque. `Ok(false)` : format sans place dans la composition (LUT,
/// JSON…), le fichier local reste prêt à l'emploi.
pub fn insert_asset_in_composition(
    comp: &mut Composition,
    asset: &MaterializedAsset,
    start_us: i64,
) -> Result<bool, String> {
    let entry = &asset.entry;
    let is_sfx = entry.domain == "audio_sfx";
    let kind = match media_kind(&entry.extension) {
        Some(CompositionAssetKind::Audio) if !is_sfx => return Ok(false),
        Some(kind) => kind,
        None if !is_sfx => return Ok(false),
        None => {
            return Err(format!(
                "Format audio non pris en charge : {}",
                entry.extension
            ));
        }
    };
    if is_sfx && kind != CompositionAssetKind::Audio {
        return Err(format!(
            "Format audio non pris en charge : {}",
            entry.extension
        ));
    }
    let path = asset.path.to_string_lossy().into_owned();
    let existing = comp
        .assets
        .iter()
        .find(|candidate| candidate.path == path)
        .map(|candidate| (candidate.asset_id.clone(), candidate.duration_us));
    let (asset_id, duration_us) = match existing {
        Some(found) => found,
        None => {
            let media = inspect_composition_asset_media(&asset.path, kind)?;
            let asset_id = format!("asset_vault_{}_{}", entry.slug, &entry.sha256[..8]);
            comp.assets.push(CompositionAsset {
                asset_id: asset_id.clone(),
                kind,
                name: format!("{}.{}", entry.slug, entry.extension),
                path,
                sha256: entry.sha256.clone(),
                duration_us: media.duration_us,
                width: media.width,
                height: media.height,
                fps_num: media.fps_num,
                fps_den: media.fps_den,
                waveform_path: None,
                source_path: None,
            });
            (asset_id, media.duration_us)
        }
    };
    if !is_sfx {
        return Ok(true);
    }
    let sfx_track = comp
        .tracks
        .iter()
        .find(|track| track.name.eq_ignore_ascii_case("SFX"))
        .map(|track| track.track_id.clone());
    let track_id = sfx_track.unwrap_or_else(|| {
        let track_id = format!("track_{}", uuid::Uuid::new_v4().simple());
        comp.tracks.push(CompositionTrack {
            track_id: track_id.clone(),
            name: "SFX".to_owned(),
            locked: false,
            visible: true,
            muted: false,
        });
        track_id
    });
    comp.audio_clips.push(AudioClip {
        clip_id: format!("clip_{}", uuid::Uuid::new_v4().simple()),
        asset_id,
        track_id,
        kind: AudioClipKind::Effect,
        start_us: start_us.max(0),
        source_in_us: 0,
        duration_us,
        gain: 0.72,
        fade_in_us: 0,
        fade_out_us: duration_us.min(15_000),
        narration_text: String::new(),
        voiceover_generation: None,
    });
    Ok(true)
}
