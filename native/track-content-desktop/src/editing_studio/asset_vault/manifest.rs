//! Manifeste léger `catalog-index.v1.json` et adresses distantes gratuites.
//!
//! Le manifeste décrit les actifs, jamais leur contenu. Tout y est validé avant usage : un nom,
//! une empreinte ou un chemin douteux fait rejeter le fichier entier.

use std::collections::HashSet;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::editing_studio::catalog::CatalogDomain;

pub const MANIFEST_SCHEMA_VERSION: u32 = 1;
pub const MAX_VAULT_ASSET_BYTES: u64 = 512 * 1024 * 1024;
/// Plafond du fichier JSON lui-même.
pub const MAX_MANIFEST_BYTES: u64 = 8 * 1024 * 1024;

const CATALOG_DOMAINS: [CatalogDomain; 8] = [
    CatalogDomain::TextStyles,
    CatalogDomain::Effects,
    CatalogDomain::Transitions,
    CatalogDomain::FiltersWorlds,
    CatalogDomain::Templates,
    CatalogDomain::TemplateBricks,
    CatalogDomain::Subprojects,
    CatalogDomain::AudioSfx,
];

fn default_revision() -> String {
    "main".to_owned()
}

fn default_license() -> String {
    "cc0_vault".to_owned()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "provider", rename_all = "snake_case")]
pub enum VaultAssetSource {
    /// `https://huggingface.co/buckets/{owner}/{bucket}/resolve/{path}`
    HfBucket {
        owner: String,
        bucket: String,
        path: String,
    },
    /// `https://huggingface.co/datasets/{owner}/{repo}/resolve/{revision}/{path}`
    HfDataset {
        owner: String,
        repo: String,
        #[serde(default = "default_revision")]
        revision: String,
        path: String,
    },
    /// GitHub Releases : lien public direct, ou API avec jeton si `asset_id` est connu.
    GithubRelease {
        owner: String,
        repo: String,
        tag: String,
        #[serde(alias = "assetName")]
        asset_name: String,
        #[serde(default, alias = "assetId")]
        asset_id: Option<u64>,
    },
}

impl VaultAssetSource {
    pub fn provider_slug(&self) -> &'static str {
        match self {
            Self::HfBucket { .. } => "hf_bucket",
            Self::HfDataset { .. } => "hf_dataset",
            Self::GithubRelease { .. } => "github_release",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultAssetEntry {
    /// `[a-z0-9_-]{2,80}` ; identifiant catalogue `vault:{slug}`.
    pub slug: String,
    pub domain: String,
    pub category: String,
    pub title: String,
    pub subtitle: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub aspect_ratio: Option<String>,
    #[serde(default)]
    pub duration_sec: Option<f64>,
    #[serde(default = "default_license")]
    pub license: String,
    pub sha256: String,
    pub size_bytes: u64,
    pub extension: String,
    pub source: VaultAssetSource,
    #[serde(default)]
    pub preview_style: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultManifest {
    pub schema_version: u32,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default)]
    pub assets: Vec<VaultAssetEntry>,
}

impl VaultManifest {
    pub fn find(&self, slug: &str) -> Option<&VaultAssetEntry> {
        self.assets.iter().find(|entry| entry.slug == slug)
    }
}

/// Jeton à joindre à la requête, choisi d'après le fournisseur et jamais d'après le manifeste.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultAuth {
    HuggingFace,
    Github,
    EdgeIndex,
    None,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadTarget {
    pub url: String,
    pub auth: VaultAuth,
    pub accept: Option<&'static str>,
}

pub fn is_valid_slug(slug: &str) -> bool {
    (2..=80).contains(&slug.len())
        && slug
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'))
}

pub fn is_valid_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub fn is_valid_extension(value: &str) -> bool {
    (1..=10).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// Un segment d'adresse : ni vide, ni `.`/`..`, ni séparateur, ni caractère de contrôle.
fn check_segment(slug: &str, label: &str, value: &str) -> Result<(), String> {
    let bad = value.is_empty()
        || value.len() > 255
        || value == "."
        || value == ".."
        || value.contains(['/', '\\'])
        || value.chars().any(char::is_control);
    if bad {
        Err(format!("Actif « {slug} » : {label} invalide."))
    } else {
        Ok(())
    }
}

/// Un chemin relatif : chaque segment séparé par `/` doit être valide.
fn check_path(slug: &str, label: &str, value: &str) -> Result<(), String> {
    if value.len() > 1_024 {
        return Err(format!("Actif « {slug} » : {label} trop long."));
    }
    value
        .split('/')
        .try_for_each(|segment| check_segment(slug, label, segment))
}

fn check_source(slug: &str, source: &VaultAssetSource) -> Result<(), String> {
    match source {
        VaultAssetSource::HfBucket {
            owner,
            bucket,
            path,
        } => {
            check_segment(slug, "owner", owner)?;
            check_segment(slug, "bucket", bucket)?;
            check_path(slug, "path", path)
        }
        VaultAssetSource::HfDataset {
            owner,
            repo,
            revision,
            path,
        } => {
            check_segment(slug, "owner", owner)?;
            check_segment(slug, "repo", repo)?;
            check_segment(slug, "revision", revision)?;
            check_path(slug, "path", path)
        }
        VaultAssetSource::GithubRelease {
            owner,
            repo,
            tag,
            asset_name,
            ..
        } => {
            check_segment(slug, "owner", owner)?;
            check_segment(slug, "repo", repo)?;
            check_path(slug, "tag", tag)?;
            check_segment(slug, "asset_name", asset_name)
        }
    }
}

pub fn validate_manifest(manifest: &VaultManifest) -> Result<(), String> {
    if manifest.schema_version != MANIFEST_SCHEMA_VERSION {
        return Err(format!(
            "Version de manifeste non prise en charge : {} (attendu : {MANIFEST_SCHEMA_VERSION}).",
            manifest.schema_version
        ));
    }
    let mut slugs = HashSet::with_capacity(manifest.assets.len());
    for entry in &manifest.assets {
        let slug = entry.slug.as_str();
        if !is_valid_slug(slug) {
            return Err(
                "Un slug du manifeste est invalide (attendu : 2 à 80 caractères a-z, 0-9, _ ou -)."
                    .to_owned(),
            );
        }
        if !slugs.insert(slug) {
            return Err(format!("Slug en double dans le manifeste : {slug}"));
        }
        if !is_valid_sha256(&entry.sha256) {
            return Err(format!(
                "Actif « {slug} » : sha256 invalide (64 hexadécimaux minuscules attendus)."
            ));
        }
        if !(1..=MAX_VAULT_ASSET_BYTES).contains(&entry.size_bytes) {
            return Err(format!(
                "Actif « {slug} » : taille hors limites (1 octet à 512 Mio)."
            ));
        }
        if !is_valid_extension(&entry.extension) {
            return Err(format!("Actif « {slug} » : extension invalide."));
        }
        if !CATALOG_DOMAINS
            .iter()
            .any(|domain| domain.as_str() == entry.domain)
        {
            return Err(format!(
                "Actif « {slug} » : domaine de catalogue inconnu ({}).",
                entry.domain
            ));
        }
        if entry.title.trim().is_empty() {
            return Err(format!("Actif « {slug} » : titre vide."));
        }
        if entry
            .duration_sec
            .is_some_and(|seconds| !seconds.is_finite() || seconds <= 0.0)
        {
            return Err(format!("Actif « {slug} » : durée invalide."));
        }
        check_source(slug, &entry.source)?;
    }
    Ok(())
}

/// Encodage RFC 3986 d'un chemin : seuls les caractères non réservés et `/` passent tels quels.
pub fn percent_encode_path(path: &str) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(path.len());
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~' | b'/') {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

pub fn resolve_download_target(
    source: &VaultAssetSource,
    has_github_token: bool,
) -> Result<DownloadTarget, String> {
    check_source("source", source)?;
    let enc = percent_encode_path;
    let (url, auth, accept) = match source {
        VaultAssetSource::HfBucket {
            owner,
            bucket,
            path,
        } => (
            format!(
                "https://huggingface.co/buckets/{}/{}/resolve/{}",
                enc(owner),
                enc(bucket),
                enc(path)
            ),
            VaultAuth::HuggingFace,
            None,
        ),
        VaultAssetSource::HfDataset {
            owner,
            repo,
            revision,
            path,
        } => (
            format!(
                "https://huggingface.co/datasets/{}/{}/resolve/{}/{}",
                enc(owner),
                enc(repo),
                enc(revision),
                enc(path)
            ),
            VaultAuth::HuggingFace,
            None,
        ),
        VaultAssetSource::GithubRelease {
            owner,
            repo,
            asset_id: Some(asset_id),
            ..
        } if has_github_token => (
            format!(
                "https://api.github.com/repos/{}/{}/releases/assets/{asset_id}",
                enc(owner),
                enc(repo)
            ),
            VaultAuth::Github,
            Some("application/octet-stream"),
        ),
        VaultAssetSource::GithubRelease {
            owner,
            repo,
            tag,
            asset_name,
            ..
        } => (
            format!(
                "https://github.com/{}/{}/releases/download/{}/{}",
                enc(owner),
                enc(repo),
                enc(tag),
                enc(asset_name)
            ),
            VaultAuth::None,
            None,
        ),
    };
    Ok(DownloadTarget { url, auth, accept })
}

/// Lit et valide un manifeste. L'erreur ne recopie jamais le contenu lu.
pub fn parse_manifest(bytes: &[u8]) -> Result<VaultManifest, String> {
    if bytes.len() as u64 > MAX_MANIFEST_BYTES {
        return Err("Le manifeste dépasse 8 Mio.".to_owned());
    }
    let manifest: VaultManifest = serde_json::from_slice(bytes).map_err(|error| {
        format!(
            "Manifeste illisible (ligne {}, colonne {}).",
            error.line(),
            error.column()
        )
    })?;
    validate_manifest(&manifest)?;
    Ok(manifest)
}

pub fn read_manifest_file(path: &Path) -> Result<VaultManifest, String> {
    let size = std::fs::metadata(path)
        .map_err(|error| format!("Manifeste inaccessible : {error}"))?
        .len();
    if size > MAX_MANIFEST_BYTES {
        return Err("Le manifeste dépasse 8 Mio.".to_owned());
    }
    let bytes = std::fs::read(path).map_err(|error| format!("Manifeste illisible : {error}"))?;
    parse_manifest(&bytes)
}

/// `Ok(None)` si aucun manifeste n'a encore été synchronisé.
pub fn load_local_manifest(path: &Path) -> Result<Option<VaultManifest>, String> {
    if path.is_file() {
        read_manifest_file(path).map(Some)
    } else {
        Ok(None)
    }
}

pub fn save_local_manifest(path: &Path, manifest: &VaultManifest) -> Result<(), String> {
    validate_manifest(manifest)?;
    write_json_atomic(path, manifest)
}

/// Écrit à côté puis renomme : un lecteur ne voit jamais un fichier à moitié écrit.
pub(crate) fn write_json_atomic(path: &Path, value: &impl Serialize) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| "Emplacement local invalide.".to_owned())?;
    std::fs::create_dir_all(parent)
        .map_err(|error| format!("Dossier local inaccessible : {error}"))?;
    let bytes = serde_json::to_vec_pretty(value)
        .map_err(|error| format!("Sérialisation locale impossible : {error}"))?;
    let staging = path.with_extension(format!("{}.tmp", uuid::Uuid::new_v4().simple()));
    std::fs::write(&staging, bytes)
        .and_then(|()| std::fs::rename(&staging, path))
        .map_err(|error| {
            let _ = std::fs::remove_file(&staging);
            format!("Écriture locale impossible : {error}")
        })
}
