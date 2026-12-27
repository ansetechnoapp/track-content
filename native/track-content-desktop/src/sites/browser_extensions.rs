//! Catalogue des extensions partagées du profil CEF (`shared-extensions/`).
//!
//! Seul le code immuable des extensions (paquets Chrome Web Store copiés en
//! miroir dans `store/` ou dossiers/`.crx` importés dans `local/`) est partagé
//! entre les sessions. Les cookies, le stockage local, IndexedDB et les
//! préférences privées ne sont jamais lus ni copiés. Seule exception : l’état
//! d’installation, lu sans être copié par `browser_extension_state`.

use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{HashSet, hash_map::DefaultHasher};
use std::fs::{self, File, OpenOptions};
use std::hash::{Hash, Hasher};
use std::io::{Cursor, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[path = "browser_extension_state.rs"]
pub(crate) mod state;
#[path = "browser_extension_updates.rs"]
pub(crate) mod updates;
use state::{NativeState, SessionView};

pub(crate) const SHARED_EXTENSIONS_DIR: &str = "shared-extensions";
const CATALOG_FILE: &str = "catalog.json";
const CATALOG_SCHEMA_VERSION: u32 = 1;
const MAX_CATALOG_BYTES: u64 = 256 * 1024;
const MAX_CRX_BYTES: u64 = 64 * 1024 * 1024;
const MAX_EXTRACTED_BYTES: u64 = 256 * 1024 * 1024;
const MAX_EXTENSION_ENTRIES: usize = 4_096;
const MAX_TOMBSTONES: usize = 256;
const MAX_ENABLED_EXTENSIONS: usize = 32;
const MAX_MANIFEST_BYTES: u64 = 1024 * 1024;
const MAX_LOCALE_BYTES: u64 = 2 * 1024 * 1024;

/// Noms de fichiers/dossiers privés Chromium : ne sont jamais lus ni copiés.
const FORBIDDEN_PRIVATE_NAMES: &[&str] = &[
    "cookies",
    "cookies-journal",
    "network",
    "local storage",
    "indexeddb",
    "local extension settings",
    "sync extension settings",
    "secure preferences",
];

/// Extensions par défaut de Chromium déjà présentes dans chaque session.
const CHROMIUM_BUILTIN_EXTENSION_IDS: &[&str] = &["lmjegmlicamnimmfhcmpkclmigmmcbeh"];

fn is_chromium_builtin_extension(id: &str) -> bool {
    CHROMIUM_BUILTIN_EXTENSION_IDS.contains(&id)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ExtensionSource {
    #[serde(rename = "webstore")]
    WebStore,
    LocalDir,
    LocalCrx,
}

impl ExtensionSource {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::WebStore => "webstore",
            Self::LocalDir => "local_dir",
            Self::LocalCrx => "local_crx",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ExtensionRecord {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) version: String,
    pub(crate) source: ExtensionSource,
    pub(crate) enabled: bool,
    pub(crate) relative_dir: String,
    #[serde(default)]
    pub(crate) discovered_from_session: Option<String>,
    pub(crate) installed_at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Catalog {
    pub(crate) schema_version: u32,
    #[serde(default)]
    pub(crate) items: Vec<ExtensionRecord>,
    #[serde(default)]
    pub(crate) tombstones: Vec<String>,
}

impl Default for Catalog {
    fn default() -> Self {
        Self {
            schema_version: CATALOG_SCHEMA_VERSION,
            items: Vec::new(),
            tombstones: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SyncReport {
    pub(crate) changed: bool,
    pub(crate) synced_count: usize,
    pub(crate) removed_count: usize,
    pub(crate) catalog: Catalog,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or(0)
}

pub(crate) fn shared_root(profile: &Path) -> PathBuf {
    profile.join(SHARED_EXTENSIONS_DIR)
}

fn catalog_path(profile: &Path) -> PathBuf {
    shared_root(profile).join(CATALOG_FILE)
}

/// Un identifiant d’extension Chrome comporte exactement 32 lettres `a..=p`.
pub(crate) fn is_chrome_extension_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|byte| (b'a'..=b'p').contains(&byte))
}

fn is_valid_local_id(id: &str) -> bool {
    id.strip_prefix("local-").is_some_and(|hex| {
        hex.len() == 16
            && hex
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    })
}

fn is_valid_extension_id(id: &str) -> bool {
    is_chrome_extension_id(id) || is_valid_local_id(id)
}

fn is_valid_relative_dir(relative: &str) -> bool {
    if relative.is_empty() || relative.contains('\\') || relative.contains(':') {
        return false;
    }
    let path = Path::new(relative);
    if path.is_absolute() {
        return false;
    }
    let mut parts = Vec::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => {
                let text = part.to_string_lossy();
                if text.is_empty() || text == "." || text == ".." || is_forbidden_private_name(&text)
                {
                    return false;
                }
                parts.push(text.into_owned());
            }
            _ => return false,
        }
    }
    match parts.as_slice() {
        [root, id, _version] if root == "store" && is_chrome_extension_id(id) => true,
        [root, id] if root == "local" && is_valid_extension_id(id) => true,
        _ => false,
    }
}

fn is_forbidden_private_name(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    FORBIDDEN_PRIVATE_NAMES.iter().any(|entry| *entry == lower)
}

fn safe_extension_dir(profile: &Path, relative_dir: &str) -> Result<PathBuf, String> {
    if !is_valid_relative_dir(relative_dir) {
        return Err(format!("Chemin d’extension partagée invalide : {relative_dir}."));
    }
    let mut path = shared_root(profile);
    for segment in relative_dir.split('/') {
        path.push(segment);
    }
    Ok(path)
}

fn chrome_id_from_digest(digest: &[u8]) -> String {
    let mut out = String::with_capacity(32);
    for byte in &digest[..16] {
        out.push((b'a' + (byte >> 4)) as char);
        out.push((b'a' + (byte & 0x0f)) as char);
    }
    out
}

/// Identifiant que Chromium donne à l’extension. Sans clé publique, il le tire du
/// chemin du dossier, encodé en UTF-16 sous Windows.
fn chromium_id(profile: &Path, item: &ExtensionRecord) -> String {
    if !item.id.starts_with("local-") {
        return item.id.clone();
    }
    let Ok(dir) = safe_extension_dir(profile, &item.relative_dir) else {
        return item.id.clone();
    };
    let mut path: Vec<u16> = dir.to_string_lossy().encode_utf16().collect();
    if path.get(1) == Some(&u16::from(b':'))
        && let Some(drive) = path.first_mut()
        && let Ok(letter) = u8::try_from(*drive)
    {
        *drive = u16::from(letter.to_ascii_uppercase());
    }
    let bytes: Vec<u8> = path.iter().flat_map(|unit| unit.to_le_bytes()).collect();
    chrome_id_from_digest(&Sha256::digest(bytes))
}

fn local_id_from_seed(seed: &str) -> String {
    let hash = Sha256::digest(seed.as_bytes());
    let mut hex = String::with_capacity(16);
    for byte in &hash[..8] {
        hex.push_str(&format!("{byte:02x}"));
    }
    format!("local-{hex}")
}

fn id_from_manifest_key(manifest: &Value) -> Option<String> {
    let key_b64 = manifest.get("key")?.as_str()?.trim();
    if key_b64.is_empty() {
        return None;
    }
    let der = base64::engine::general_purpose::STANDARD
        .decode(key_b64)
        .ok()?;
    let hash = Sha256::digest(&der);
    Some(chrome_id_from_digest(&hash))
}

fn sanitize_version_segment(version: &str) -> Result<String, String> {
    let trimmed = version.trim();
    if trimmed.is_empty()
        || trimmed.len() > 64
        || !trimmed
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
        || trimmed.contains("..")
    {
        return Err(format!("Numéro de version d’extension invalide : {trimmed}."));
    }
    Ok(trimmed.to_owned())
}

fn parse_version_key(name: &str) -> Vec<u64> {
    // Les dossiers Chromium peuvent porter un suffixe `_0`, `_1`, etc.
    let mut parts = Vec::new();
    for segment in name.split(['.', '_']) {
        if let Ok(value) = segment.parse::<u64>() {
            parts.push(value);
        } else {
            parts.push(0);
        }
    }
    parts
}

fn is_newer_version(candidate: &str, current: &str) -> bool {
    let a = parse_version_key(candidate);
    let b = parse_version_key(current);
    let max_len = a.len().max(b.len());
    for i in 0..max_len {
        let av = a.get(i).copied().unwrap_or(0);
        let bv = b.get(i).copied().unwrap_or(0);
        if av != bv {
            return av > bv;
        }
    }
    candidate > current
}

pub(crate) fn load_catalog(profile: &Path) -> Result<Catalog, String> {
    let path = catalog_path(profile);
    let file = match File::open(&path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Catalog::default());
        }
        Err(error) => {
            return Err(format!(
                "Catalogue des extensions illisible ({}) : {error}",
                path.display()
            ));
        }
    };
    let mut bytes = Vec::new();
    file.take(MAX_CATALOG_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Lecture du catalogue des extensions impossible : {error}"))?;
    if bytes.len() as u64 > MAX_CATALOG_BYTES {
        return Err("Catalogue des extensions trop volumineux (> 256 Kio); fichier conservé.".into());
    }
    let catalog: Catalog = serde_json::from_slice(&bytes)
        .map_err(|error| format!("Catalogue des extensions invalide : {error}"))?;
    if catalog.schema_version != CATALOG_SCHEMA_VERSION {
        return Err(format!(
            "Version du catalogue des extensions inconnue : {}.",
            catalog.schema_version
        ));
    }
    for item in &catalog.items {
        if !is_valid_extension_id(&item.id) || !is_valid_relative_dir(&item.relative_dir) {
            return Err(format!(
                "Entrée du catalogue des extensions invalide : {}.",
                item.id
            ));
        }
    }
    Ok(catalog)
}

pub(crate) fn save_catalog(profile: &Path, catalog: &Catalog) -> Result<(), String> {
    let root = shared_root(profile);
    fs::create_dir_all(&root)
        .map_err(|error| format!("Création de shared-extensions impossible : {error}"))?;
    let target = catalog_path(profile);
    let temporary = root.join(format!("catalog-{}.tmp", uuid::Uuid::new_v4()));
    let write_result = (|| -> Result<(), String> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
            .map_err(|error| error.to_string())?;
        serde_json::to_writer_pretty(&mut file, catalog).map_err(|error| error.to_string())?;
        file.write_all(b"\n").map_err(|error| error.to_string())?;
        file.sync_all().map_err(|error| error.to_string())?;
        drop(file);
        fs::rename(&temporary, &target).map_err(|error| error.to_string())?;
        Ok(())
    })();
    if let Err(error) = write_result {
        let _ = fs::remove_file(&temporary);
        return Err(format!("Sauvegarde du catalogue des extensions échouée : {error}"));
    }
    Ok(())
}

fn read_json_bounded(path: &Path, max_bytes: u64) -> Result<Value, String> {
    let meta = fs::symlink_metadata(path).map_err(|error| error.to_string())?;
    if !meta.file_type().is_file() || meta.len() > max_bytes {
        return Err(format!("Fichier JSON invalide ou trop volumineux : {}", path.display()));
    }
    let mut bytes = Vec::new();
    File::open(path)
        .map_err(|error| error.to_string())?
        .take(max_bytes + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > max_bytes {
        return Err(format!("Fichier JSON trop volumineux : {}", path.display()));
    }
    serde_json::from_slice(&bytes).map_err(|error| error.to_string())
}

fn resolve_localized_message(ext_dir: &Path, manifest: &Value, raw: &str) -> String {
    let trimmed = raw.trim();
    let Some(inner) = trimmed.strip_prefix("__MSG_").and_then(|s| s.strip_suffix("__")) else {
        return trimmed.to_owned();
    };
    let mut candidate_locales = vec!["fr".to_owned(), "en".to_owned()];
    if let Some(default_locale) = manifest.get("default_locale").and_then(Value::as_str) {
        let cleaned = default_locale.trim();
        if !cleaned.is_empty()
            && !cleaned.contains(['/', '\\'])
            && !cleaned.contains("..")
            && !candidate_locales.iter().any(|l| l.eq_ignore_ascii_case(cleaned))
        {
            candidate_locales.push(cleaned.to_owned());
        }
    }
    let key_lower = inner.to_ascii_lowercase();
    for locale in candidate_locales {
        let messages_path = ext_dir.join("_locales").join(&locale).join("messages.json");
        let Ok(messages) = read_json_bounded(&messages_path, MAX_LOCALE_BYTES) else {
            continue;
        };
        let Some(map) = messages.as_object() else {
            continue;
        };
        if let Some(entry) = map
            .get(inner)
            .or_else(|| map.iter().find(|(k, _)| k.eq_ignore_ascii_case(&key_lower)).map(|(_, v)| v))
            && let Some(msg) = entry.get("message").and_then(Value::as_str)
        {
            let resolved = msg.trim();
            if !resolved.is_empty() {
                return resolved.to_owned();
            }
        }
    }
    trimmed.to_owned()
}

struct ValidatedManifest {
    name: String,
    version: String,
    key_id: Option<String>,
}

fn validate_manifest(ext_dir: &Path, fallback_name: &str) -> Result<ValidatedManifest, String> {
    let manifest_path = ext_dir.join("manifest.json");
    let manifest = read_json_bounded(&manifest_path, MAX_MANIFEST_BYTES)
        .map_err(|error| format!("manifest.json absent ou illisible : {error}"))?;
    let manifest_version = manifest
        .get("manifest_version")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    if !matches!(manifest_version, 2 | 3) {
        return Err(format!(
            "manifest_version non pris en charge ({manifest_version}); 2 ou 3 requis."
        ));
    }
    let raw_name = manifest
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or("Champ `name` manquant dans manifest.json.")?;
    let version = manifest
        .get("version")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or("Champ `version` manquant dans manifest.json.")?
        .to_owned();
    let resolved_name = resolve_localized_message(ext_dir, &manifest, raw_name);
    let name = if resolved_name.starts_with("__MSG_") && !fallback_name.trim().is_empty() {
        fallback_name.trim().to_owned()
    } else {
        resolved_name
    };
    let key_id = id_from_manifest_key(&manifest);
    Ok(ValidatedManifest {
        name,
        version,
        key_id,
    })
}

fn copy_dir_bounded(
    src: &Path,
    dst: &Path,
    total_bytes: &mut u64,
    total_entries: &mut usize,
) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|error| error.to_string())?;
    let entries = fs::read_dir(src).map_err(|error| error.to_string())?;
    for entry in entries {
        let entry = entry.map_err(|error| error.to_string())?;
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if is_forbidden_private_name(&name_str) {
            continue;
        }
        let file_type = entry.file_type().map_err(|error| error.to_string())?;
        if file_type.is_symlink() {
            return Err(format!("Lien symbolique refusé dans l’extension : {name_str}."));
        }
        *total_entries += 1;
        if *total_entries > MAX_EXTENSION_ENTRIES {
            return Err("Extension trop volumineuse (plus de 4 096 fichiers).".into());
        }
        let src_path = entry.path();
        let dst_path = dst.join(&name);
        if file_type.is_dir() {
            copy_dir_bounded(&src_path, &dst_path, total_bytes, total_entries)?;
        } else if file_type.is_file() {
            let meta = entry.metadata().map_err(|error| error.to_string())?;
            *total_bytes = total_bytes.saturating_add(meta.len());
            if *total_bytes > MAX_EXTRACTED_BYTES {
                return Err("Extension trop volumineuse (plus de 256 Mio).".into());
            }
            fs::copy(&src_path, &dst_path).map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

/// Remplace atomiquement `target_dir` à partir de `staging_dir`.
fn replace_dir_atomically(staging_dir: &Path, target_dir: &Path) -> Result<(), String> {
    let parent = target_dir
        .parent()
        .ok_or("Dossier parent d’extension introuvable.")?;
    fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    let backup = if target_dir.exists() {
        let bak = parent.join(format!(".bak-{}", uuid::Uuid::new_v4()));
        fs::rename(target_dir, &bak).map_err(|error| error.to_string())?;
        Some(bak)
    } else {
        None
    };
    if let Err(error) = fs::rename(staging_dir, target_dir) {
        if let Some(bak) = backup {
            let _ = fs::rename(&bak, target_dir);
        }
        return Err(format!("Publication du dossier d’extension échouée : {error}"));
    }
    if let Some(bak) = backup {
        let _ = fs::remove_dir_all(&bak);
    }
    Ok(())
}

/// Supprime les copies que le catalogue ne cite plus. À n’appeler qu’avec le
/// moteur arrêté : une session ouverte lit encore les fichiers de son extension.
fn purge_unreferenced_dirs(profile: &Path) {
    let Ok(catalog) = load_catalog(profile) else {
        return;
    };
    let root = shared_root(profile);
    let keep: HashSet<PathBuf> = catalog
        .items
        .iter()
        .filter_map(|item| safe_extension_dir(profile, &item.relative_dir).ok())
        .collect();
    let children = |dir: &Path| -> Vec<PathBuf> {
        fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .collect()
    };
    for entry in children(&root) {
        let staging = entry
            .file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with(".staging-"));
        if staging && entry.is_dir() {
            let _ = fs::remove_dir_all(&entry);
        } else if staging {
            let _ = fs::remove_file(&entry);
        }
    }
    for local in children(&root.join("local")) {
        if !keep.contains(&local) {
            let _ = fs::remove_dir_all(&local);
        }
    }
    for extension in children(&root.join("store")) {
        for version in children(&extension) {
            if !keep.contains(&version) {
                let _ = fs::remove_dir_all(&version);
            }
        }
        // Échoue sans effet tant qu’une version reste référencée.
        let _ = fs::remove_dir(&extension);
    }
}

/// Lit un varint protobuf non signé (utilisé pour CRX3 `signed_header_data`).
fn read_varint(buf: &[u8], pos: &mut usize) -> Option<u64> {
    let mut result: u64 = 0;
    let mut shift = 0u32;
    while *pos < buf.len() && shift < 64 {
        let byte = buf[*pos];
        *pos += 1;
        result |= u64::from(byte & 0x7f) << shift;
        if (byte & 0x80) == 0 {
            return Some(result);
        }
        shift += 7;
    }
    None
}

/// Clé publique (DER) d’un en-tête CRX3 dont l’empreinte donne `crx_id`. Les
/// champs 2 (RSA) et 3 (ECDSA) portent chacun une preuve `{1: clé, 2: signature}`.
fn crx3_public_key(header: &[u8], crx_id: &str) -> Option<Vec<u8>> {
    let mut pos = 0;
    while pos < header.len() {
        let tag = read_varint(header, &mut pos)?;
        if tag & 0x07 != 2 {
            return None;
        }
        let len = usize::try_from(read_varint(header, &mut pos)?).ok()?;
        let field = header.get(pos..pos.checked_add(len)?)?;
        pos += len;
        if !matches!(tag >> 3, 2 | 3) {
            continue;
        }
        let mut inner = 0;
        while inner < field.len() {
            let inner_tag = read_varint(field, &mut inner)?;
            if inner_tag & 0x07 != 2 {
                return None;
            }
            let inner_len = usize::try_from(read_varint(field, &mut inner)?).ok()?;
            let value = field.get(inner..inner.checked_add(inner_len)?)?;
            inner += inner_len;
            if inner_tag >> 3 == 1 && chrome_id_from_digest(&Sha256::digest(value)) == crx_id {
                return Some(value.to_vec());
            }
        }
    }
    None
}

fn crx_public_key(bytes: &[u8], zip_offset: usize, crx_id: &str) -> Option<Vec<u8>> {
    match bytes.get(4)? {
        2 => {
            let len = u32::from_le_bytes(bytes.get(8..12)?.try_into().ok()?) as usize;
            Some(bytes.get(16..16usize.checked_add(len)?)?.to_vec())
        }
        3 => crx3_public_key(bytes.get(12..zip_offset)?, crx_id),
        _ => None,
    }
}

/// Un paquet du Web Store ne porte pas toujours sa clé dans `manifest.json`.
/// Sans elle, Chromium dérive un autre identifiant du chemin et l’extension
/// perd ses données : la clé est donc écrite, comme le fait Chromium.
fn ensure_manifest_key(ext_dir: &Path, public_key: &[u8]) -> Result<(), String> {
    let path = ext_dir.join("manifest.json");
    let mut manifest = read_json_bounded(&path, MAX_MANIFEST_BYTES)?;
    if id_from_manifest_key(&manifest).is_some() {
        return Ok(());
    }
    manifest
        .as_object_mut()
        .ok_or("manifest.json invalide.")?
        .insert(
            "key".into(),
            Value::String(base64::engine::general_purpose::STANDARD.encode(public_key)),
        );
    let bytes = serde_json::to_vec_pretty(&manifest).map_err(|error| error.to_string())?;
    fs::write(&path, bytes).map_err(|error| error.to_string())
}

fn extract_crx3_id_from_header(header: &[u8]) -> Option<String> {
    let mut pos = 0;
    while pos < header.len() {
        let tag = read_varint(header, &mut pos)?;
        let field_num = tag >> 3;
        let wire_type = tag & 0x07;
        if wire_type == 2 {
            let len = usize::try_from(read_varint(header, &mut pos)?).ok()?;
            let end = pos.checked_add(len)?;
            if end > header.len() {
                return None;
            }
            let slice = &header[pos..end];
            pos = end;
            // CrxFileHeader.signed_header_data = champ 10000
            if field_num == 10000 {
                let mut inner_pos = 0;
                while inner_pos < slice.len() {
                    let inner_tag = read_varint(slice, &mut inner_pos)?;
                    let inner_field = inner_tag >> 3;
                    let inner_wire = inner_tag & 0x07;
                    if inner_wire == 2 {
                        let inner_len = usize::try_from(read_varint(slice, &mut inner_pos)?).ok()?;
                        let inner_end = inner_pos.checked_add(inner_len)?;
                        if inner_end > slice.len() {
                            return None;
                        }
                        let data = &slice[inner_pos..inner_end];
                        inner_pos = inner_end;
                        // SignedData.crx_id = champ 1 (16 octets)
                        if inner_field == 1 && data.len() == 16 {
                            return Some(chrome_id_from_digest(data));
                        }
                    } else if inner_wire == 0 {
                        read_varint(slice, &mut inner_pos)?;
                    } else {
                        return None;
                    }
                }
            }
        } else if wire_type == 0 {
            read_varint(header, &mut pos)?;
        } else if wire_type == 5 {
            pos = pos.checked_add(4)?;
        } else if wire_type == 1 {
            pos = pos.checked_add(8)?;
        } else {
            return None;
        }
    }
    None
}

/// Parse un en-tête CRX2 ou CRX3 et renvoie `(offset_zip, id_chrome_optionnel)`.
fn parse_crx_header(bytes: &[u8]) -> Result<(usize, Option<String>), String> {
    if bytes.len() < 12 || &bytes[0..4] != b"Cr24" {
        return Err("En-tête CRX invalide (signature Cr24 absente).".into());
    }
    let version = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    match version {
        2 => {
            if bytes.len() < 16 {
                return Err("En-tête CRX2 tronqué.".into());
            }
            let pubkey_len = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
            let sig_len = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]) as usize;
            let pubkey_end = 16usize
                .checked_add(pubkey_len)
                .ok_or("Taille de clé publique CRX2 invalide.")?;
            let zip_offset = pubkey_end
                .checked_add(sig_len)
                .ok_or("Taille de signature CRX2 invalide.")?;
            if zip_offset > bytes.len() {
                return Err("Paquet CRX2 tronqué.".into());
            }
            let id = if pubkey_len > 0 {
                let hash = Sha256::digest(&bytes[16..pubkey_end]);
                Some(chrome_id_from_digest(&hash))
            } else {
                None
            };
            Ok((zip_offset, id))
        }
        3 => {
            let header_size = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
            let zip_offset = 12usize
                .checked_add(header_size)
                .ok_or("Taille d’en-tête CRX3 invalide.")?;
            if zip_offset > bytes.len() {
                return Err("Paquet CRX3 tronqué.".into());
            }
            let id = extract_crx3_id_from_header(&bytes[12..zip_offset]);
            Ok((zip_offset, id))
        }
        other => Err(format!("Version CRX non prise en charge : {other} (2 ou 3 requis).")),
    }
}

fn extract_zip_bounded(zip_bytes: &[u8], dst: &Path) -> Result<(), String> {
    let reader = Cursor::new(zip_bytes);
    let mut archive =
        zip::ZipArchive::new(reader).map_err(|error| format!("Archive CRX illisible : {error}"))?;
    if archive.len() > MAX_EXTENSION_ENTRIES {
        return Err("Archive CRX trop grande (plus de 4 096 entrées).".into());
    }
    fs::create_dir_all(dst).map_err(|error| error.to_string())?;
    let mut total_written: u64 = 0;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| format!("Entrée CRX illisible : {error}"))?;
        let raw_name = entry
            .name()
            .map_err(|error| format!("Nom d’entrée CRX illisible : {error}"))?
            .into_owned();
        if raw_name.contains('\0') {
            return Err("Chemin nul refusé dans l’archive CRX.".into());
        }
        if entry
            .unix_mode()
            .is_some_and(|mode| mode & 0o170000 == 0o120000)
        {
            return Err(format!("Lien symbolique refusé dans l’archive CRX : {raw_name}."));
        }
        let Some(enclosed) = entry.enclosed_name() else {
            return Err(format!("Chemin dangereux refusé dans l’archive CRX : {raw_name}."));
        };
        if enclosed
            .components()
            .any(|c| matches!(c, Component::Normal(part) if is_forbidden_private_name(&part.to_string_lossy())))
        {
            continue;
        }
        let out_path = dst.join(enclosed);
        if entry.is_dir() {
            fs::create_dir_all(&out_path).map_err(|error| error.to_string())?;
            continue;
        }
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let remaining = MAX_EXTRACTED_BYTES.saturating_sub(total_written);
        let mut limited = (&mut entry).take(remaining + 1);
        let mut out = File::create(&out_path).map_err(|error| error.to_string())?;
        let copied = std::io::copy(&mut limited, &mut out).map_err(|error| error.to_string())?;
        total_written = total_written.saturating_add(copied);
        if total_written > MAX_EXTRACTED_BYTES {
            return Err("Archive CRX trop volumineuse après décompression (> 256 Mio).".into());
        }
    }
    Ok(())
}

fn unpack_crx(
    bytes: &[u8],
    zip_offset: usize,
    crx_id: Option<&str>,
    staging: &Path,
) -> Result<(), String> {
    extract_zip_bounded(&bytes[zip_offset..], staging)?;
    match crx_id.and_then(|id| crx_public_key(bytes, zip_offset, id)) {
        Some(key) => ensure_manifest_key(staging, &key),
        None => Ok(()),
    }
}

fn push_tombstone(catalog: &mut Catalog, id: &str) {
    if !is_chrome_extension_id(id) {
        return;
    }
    if catalog.tombstones.iter().any(|entry| entry == id) {
        return;
    }
    catalog.tombstones.push(id.to_owned());
    if catalog.tombstones.len() > MAX_TOMBSTONES {
        let excess = catalog.tombstones.len() - MAX_TOMBSTONES;
        catalog.tombstones.drain(..excess);
    }
}

fn session_root(profile: &Path, session_id: &str) -> PathBuf {
    profile.join(if session_id == "default" { "Default" } else { session_id })
}

fn session_extensions_dir(profile: &Path, session_id: &str) -> PathBuf {
    session_root(profile, session_id).join("Extensions")
}

fn newest_valid_version_dir(ext_dir: &Path) -> Option<(String, PathBuf)> {
    let mut best: Option<(String, PathBuf)> = None;
    let entries = fs::read_dir(ext_dir).ok()?;
    for entry in entries.flatten() {
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if !ft.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if sanitize_version_segment(&name).is_err() {
            continue;
        }
        let candidate = entry.path();
        if !candidate.join("manifest.json").is_file() {
            continue;
        }
        match &best {
            None => best = Some((name, candidate)),
            Some((current, _)) if is_newer_version(&name, current) => {
                best = Some((name, candidate));
            }
            Some(_) => {}
        }
    }
    best
}

/// Empreinte légère des dossiers `Extensions/` pour détecter une installation ou suppression CWS.
pub(crate) fn compute_extensions_dir_fingerprint(profile: &Path, session_ids: &[String]) -> u64 {
    let mut hasher = DefaultHasher::new();
    let mut visited = HashSet::new();
    let mut ordered_sessions = vec!["default".to_owned()];
    for sid in session_ids {
        if sid != "default" {
            ordered_sessions.push(sid.clone());
        }
    }
    for sid in ordered_sessions {
        if !visited.insert(sid.clone()) {
            continue;
        }
        let root = session_extensions_dir(profile, &sid);
        state::read_session(&session_root(profile, &sid))
            .map(|view| view.states)
            .hash(&mut hasher);
        let Ok(entries) = fs::read_dir(&root) else {
            continue;
        };
        let mut ext_entries: Vec<_> = entries
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                if !is_chrome_extension_id(&name) {
                    return None;
                }
                let mut versions: Vec<_> = fs::read_dir(entry.path())
                    .ok()
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|ver| {
                        let vname = ver.file_name().to_string_lossy().into_owned();
                        let mtime = ver
                            .metadata()
                            .ok()
                            .and_then(|m| m.modified().ok())
                            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                            .map(|d| d.as_secs())
                            .unwrap_or(0);
                        (vname, mtime)
                    })
                    .collect();
                versions.sort();
                Some((name, versions))
            })
            .collect();
        ext_entries.sort();
        sid.hash(&mut hasher);
        ext_entries.hash(&mut hasher);
    }
    hasher.finish()
}

/// Le catalogue est modifié par le fil principal et par des tâches de fond.
fn catalog_guard() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

type Sessions = Vec<(String, Option<SessionView>)>;

fn sessions_in<'a>(
    sessions: &'a [(String, Option<SessionView>)],
    id: &'a str,
    wanted: NativeState,
) -> impl Iterator<Item = &'a str> {
    sessions.iter().filter_map(move |(session, view)| {
        (view.as_ref()?.states.get(id) == Some(&wanted)).then_some(session.as_str())
    })
}

/// Supprimer l’extension dans une session la retire de toutes.
fn apply_native_removals(
    profile: &Path,
    catalog: &mut Catalog,
    sync_state: &mut state::SyncState,
    sessions: &[(String, Option<SessionView>)],
) -> usize {
    let owned = |id: &str, wanted| -> std::collections::BTreeSet<String> {
        sessions_in(sessions, id, wanted).map(str::to_owned).collect()
    };
    let removed_ids: Vec<(String, ExtensionSource)> = catalog
        .items
        .iter()
        .filter(|item| {
            sync_state.loaded_since_ms.get(&item.id).is_some_and(|since| {
                let id = chromium_id(profile, item);
                sessions.iter().filter_map(|(_, view)| view.as_ref()).any(|view| {
                    view.modified_ms > *since
                        && view.states.get(&id) == Some(&NativeState::Removed)
                })
            })
        })
        .map(|item| (item.id.clone(), item.source))
        .collect();
    for (id, source) in &removed_ids {
        catalog.items.retain(|item| &item.id != id);
        sync_state.loaded_since_ms.remove(id);
        if *source == ExtensionSource::WebStore {
            push_tombstone(catalog, id);
            sync_state
                .removed_while_in
                .insert(id.clone(), owned(id, NativeState::Store));
        }
    }
    // Une nouvelle installation native annule un retrait plus ancien.
    catalog.tombstones.retain(|id| {
        let installed = owned(id, NativeState::Store);
        let known = sync_state
            .removed_while_in
            .entry(id.clone())
            .or_insert_with(|| installed.clone());
        let reinstalled = !installed.is_subset(known);
        known.retain(|session| installed.contains(session));
        !reinstalled
    });
    removed_ids.len()
}

/// Découvre, réplique et nettoie dans `shared-extensions/store/` le code immuable
/// des extensions Chrome Web Store installées ou désinstallées dans `Default` ou
/// dans une session UUID.
pub(crate) fn sync_webstore_extensions(
    profile: &Path,
    session_ids: &[String],
) -> Result<SyncReport, String> {
    let _guard = catalog_guard();
    let mut catalog = load_catalog(profile)?;
    let tombstones_at_load = catalog.tombstones.clone();
    let mut synced_count = 0usize;
    let mut removed_count = 0usize;

    let mut ordered_sessions = vec!["default".to_owned()];
    for sid in session_ids {
        if sid != "default" && !ordered_sessions.iter().any(|existing| existing == sid) {
            ordered_sessions.push(sid.clone());
        }
    }
    for item in &catalog.items {
        if let Some(origin) = item.discovered_from_session.as_deref()
            && !origin.is_empty()
            && !origin.contains(['/', '\\'])
            && origin != "."
            && origin != ".."
            && !ordered_sessions.iter().any(|existing| existing == origin)
        {
            ordered_sessions.push(origin.to_owned());
        }
    }

    let sessions: Sessions = ordered_sessions
        .iter()
        .map(|sid| (sid.clone(), state::read_session(&session_root(profile, sid))))
        .collect();
    let mut sync_state = state::load(&shared_root(profile));
    let state_before = sync_state.clone();
    removed_count += apply_native_removals(profile, &mut catalog, &mut sync_state, &sessions);

    let mut observed_on_disk_ids = HashSet::new();
    let mut observed_webstore_ids = HashSet::new();

    for (session_id, native) in &sessions {
        let ext_root = session_extensions_dir(profile, session_id);
        let Ok(entries) = fs::read_dir(&ext_root) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if !ft.is_dir() {
                continue;
            }
            let ext_id = entry.file_name().to_string_lossy().into_owned();
            if !is_chrome_extension_id(&ext_id) {
                continue;
            }
            let Some((version_dir_name, version_path)) = newest_valid_version_dir(&entry.path())
            else {
                continue;
            };
            let native_state = native.as_ref().and_then(|view| view.states.get(&ext_id));
            if is_chromium_builtin_extension(&ext_id)
                || native_state == Some(&NativeState::Component)
            {
                continue;
            }
            observed_on_disk_ids.insert(ext_id.clone());
            if native_state == Some(&NativeState::Removed)
                || catalog.tombstones.iter().any(|dead| dead == &ext_id)
            {
                continue;
            }
            observed_webstore_ids.insert(ext_id.clone());
            let existing_idx = catalog.items.iter().position(|item| item.id == ext_id);
            if let Some(idx) = existing_idx {
                let existing = &catalog.items[idx];
                if existing.source != ExtensionSource::WebStore {
                    continue;
                }
                if !is_newer_version(&version_dir_name, &existing.version)
                    && safe_extension_dir(profile, &existing.relative_dir)
                        .is_ok_and(|dir| dir.join("manifest.json").is_file())
                {
                    continue;
                }
            }
            let Ok(manifest) = validate_manifest(&version_path, &ext_id) else {
                continue;
            };
            let safe_ver = match sanitize_version_segment(&version_dir_name) {
                Ok(v) => v,
                Err(_) => continue,
            };
            let relative_dir = format!("store/{ext_id}/{safe_ver}");
            let target_dir = safe_extension_dir(profile, &relative_dir)?;
            let staging = shared_root(profile).join(format!(".staging-{}", uuid::Uuid::new_v4()));
            let mut bytes = 0u64;
            let mut count = 0usize;
            let copy_res = copy_dir_bounded(&version_path, &staging, &mut bytes, &mut count);
            if let Err(error) = copy_res {
                let _ = fs::remove_dir_all(&staging);
                eprintln!("[browser-extensions] skip mirror {ext_id}/{safe_ver}: {error}");
                continue;
            }
            if let Err(error) = replace_dir_atomically(&staging, &target_dir) {
                let _ = fs::remove_dir_all(&staging);
                eprintln!("[browser-extensions] failed publish {ext_id}/{safe_ver}: {error}");
                continue;
            }
            let enabled = existing_idx
                .map(|idx| catalog.items[idx].enabled)
                .unwrap_or(true);
            let record = ExtensionRecord {
                id: ext_id.clone(),
                name: manifest.name,
                version: safe_ver,
                source: ExtensionSource::WebStore,
                enabled,
                relative_dir,
                discovered_from_session: Some(session_id.clone()),
                installed_at_ms: now_ms(),
            };
            if let Some(idx) = existing_idx {
                catalog.items[idx] = record;
            } else {
                catalog.items.push(record);
            }
            synced_count += 1;
        }
    }

    // Sans dossier natif, l’extension ne survit que si une session la charge
    // encore depuis la copie partagée, par exemple après le nettoyage de Chromium.
    // Les extensions par défaut de Chromium sont toujours purgées du catalogue.
    let items_before = catalog.items.len();
    catalog.items.retain(|item| {
        if item.source == ExtensionSource::WebStore && is_chromium_builtin_extension(&item.id) {
            return false;
        }
        item.source != ExtensionSource::WebStore
            || observed_webstore_ids.contains(&item.id)
            || (sessions_in(&sessions, &item.id, NativeState::Shared).next().is_some()
                && safe_extension_dir(profile, &item.relative_dir)
                    .is_ok_and(|dir| dir.join("manifest.json").is_file()))
    });
    removed_count += items_before - catalog.items.len();
    // Libère les tombstones une fois le dossier natif supprimé pour autoriser une réinstallation ultérieure.
    let tombstones_before = catalog.tombstones.len();
    catalog
        .tombstones
        .retain(|dead| observed_on_disk_ids.contains(dead));
    sync_state
        .removed_while_in
        .retain(|id, _| catalog.tombstones.contains(id));
    let tombstones_changed = catalog.tombstones.len() != tombstones_before
        || catalog.tombstones != tombstones_at_load;

    let changed = synced_count > 0 || removed_count > 0;
    if changed || tombstones_changed {
        save_catalog(profile, &catalog)?;
    }
    if sync_state != state_before {
        state::save(&shared_root(profile), &sync_state)?;
    }
    Ok(SyncReport {
        changed,
        synced_count,
        removed_count,
        catalog,
    })
}

/// Installe un dossier local décompressé ou un fichier `.crx` dans `shared-extensions/local/`.
pub(crate) fn install_local_path(profile: &Path, input: &Path) -> Result<ExtensionRecord, String> {
    let meta = fs::symlink_metadata(input)
        .map_err(|error| format!("Chemin local inaccessible ({}) : {error}", input.display()))?;
    if meta.file_type().is_symlink() {
        return Err("Les liens symboliques ne sont pas acceptés pour une extension locale.".into());
    }
    let root = shared_root(profile);
    fs::create_dir_all(&root).map_err(|error| error.to_string())?;
    let staging = root.join(format!(".staging-{}", uuid::Uuid::new_v4()));

    let (source, crx_id, fallback_name) = if meta.is_dir() {
        let mut bytes = 0u64;
        let mut count = 0usize;
        if let Err(error) = copy_dir_bounded(input, &staging, &mut bytes, &mut count) {
            let _ = fs::remove_dir_all(&staging);
            return Err(error);
        }
        let fallback = input
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        (ExtensionSource::LocalDir, None, fallback)
    } else if meta.is_file() {
        if meta.len() > MAX_CRX_BYTES {
            return Err("Paquet .crx trop volumineux (limite 64 Mio).".into());
        }
        let ext = input
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();
        if ext != "crx" {
            return Err("Format non pris en charge : sélectionne un dossier d’extension ou un fichier .crx.".into());
        }
        let bytes = fs::read(input).map_err(|error| error.to_string())?;
        let (zip_offset, crx_id) = parse_crx_header(&bytes)?;
        if let Err(error) = unpack_crx(&bytes, zip_offset, crx_id.as_deref(), &staging) {
            let _ = fs::remove_dir_all(&staging);
            return Err(error);
        }
        let fallback = input
            .file_stem()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        (ExtensionSource::LocalCrx, crx_id, fallback)
    } else {
        return Err("Le chemin sélectionné n’est ni un dossier ni un fichier .crx.".into());
    };

    let manifest = match validate_manifest(&staging, &fallback_name) {
        Ok(m) => m,
        Err(error) => {
            let _ = fs::remove_dir_all(&staging);
            return Err(error);
        }
    };
    let canonical_hint = input.to_string_lossy().to_ascii_lowercase();
    let id = crx_id
        .or(manifest.key_id)
        .unwrap_or_else(|| local_id_from_seed(&canonical_hint));
    let relative_dir = format!("local/{id}");
    let target_dir = match safe_extension_dir(profile, &relative_dir) {
        Ok(p) => p,
        Err(error) => {
            let _ = fs::remove_dir_all(&staging);
            return Err(error);
        }
    };
    if let Err(error) = replace_dir_atomically(&staging, &target_dir) {
        let _ = fs::remove_dir_all(&staging);
        return Err(error);
    }

    let _guard = catalog_guard();
    let mut catalog = load_catalog(profile)?;
    catalog.tombstones.retain(|dead| dead != &id);
    let record = ExtensionRecord {
        id: id.clone(),
        name: manifest.name,
        version: manifest.version,
        source,
        enabled: true,
        relative_dir,
        discovered_from_session: None,
        installed_at_ms: now_ms(),
    };
    if let Some(existing) = catalog.items.iter_mut().find(|item| item.id == id) {
        *existing = record.clone();
    } else {
        catalog.items.push(record.clone());
    }
    save_catalog(profile, &catalog)?;
    Ok(record)
}

pub(crate) fn set_enabled(profile: &Path, id: &str, enabled: bool) -> Result<Catalog, String> {
    let _guard = catalog_guard();
    let mut catalog = load_catalog(profile)?;
    let Some(item) = catalog.items.iter_mut().find(|entry| entry.id == id) else {
        return Err(format!("Extension introuvable : {id}."));
    };
    item.enabled = enabled;
    save_catalog(profile, &catalog)?;
    Ok(catalog)
}

pub(crate) fn remove_extension(profile: &Path, id: &str) -> Result<Catalog, String> {
    let _guard = catalog_guard();
    let mut catalog = load_catalog(profile)?;
    let Some(index) = catalog.items.iter().position(|entry| entry.id == id) else {
        return Err(format!("Extension introuvable : {id}."));
    };
    let removed = catalog.items.remove(index);
    if removed.source == ExtensionSource::WebStore {
        push_tombstone(&mut catalog, &removed.id);
    }
    // Les fichiers restent jusqu’au prochain démarrage du moteur
    // (`purge_unreferenced_dirs`) : une session ouverte peut encore les lire.
    save_catalog(profile, &catalog)?;
    Ok(catalog)
}

/// À appeler juste avant de lancer le moteur, avec le profil verrouillé.
pub(crate) fn prepare_launch(profile: &Path) -> (Vec<PathBuf>, HashSet<String>) {
    let _guard = catalog_guard();
    purge_unreferenced_dirs(profile);
    let (dirs, ids) = enabled_extension_dirs(profile);
    let root = shared_root(profile);
    let mut sync_state = state::load(&root);
    let before = sync_state.clone();
    sync_state.loaded_since_ms.retain(|id, _| ids.contains(id));
    for id in &ids {
        sync_state.loaded_since_ms.entry(id.clone()).or_insert_with(now_ms);
    }
    if sync_state != before
        && let Err(error) = state::save(&root, &sync_state)
    {
        eprintln!("[browser-extensions] {error}");
    }
    (dirs, ids)
}

pub(crate) fn enabled_extension_dirs(profile: &Path) -> (Vec<PathBuf>, HashSet<String>) {
    let Ok(catalog) = load_catalog(profile) else {
        return (Vec::new(), HashSet::new());
    };
    let mut dirs = Vec::new();
    let mut ids = HashSet::new();
    for item in catalog.items {
        if !item.enabled || dirs.len() >= MAX_ENABLED_EXTENSIONS {
            continue;
        }
        let Ok(dir) = safe_extension_dir(profile, &item.relative_dir) else {
            continue;
        };
        if dir.join("manifest.json").is_file() {
            ids.insert(item.id);
            dirs.push(dir);
        }
    }
    (dirs, ids)
}

pub(crate) fn has_pending_changes(catalog: &Catalog, loaded_ids: &HashSet<String>) -> bool {
    let enabled_ids: HashSet<&str> = catalog
        .items
        .iter()
        .filter(|item| item.enabled)
        .map(|item| item.id.as_str())
        .collect();
    if enabled_ids.len() != loaded_ids.len() {
        return true;
    }
    !enabled_ids.iter().all(|id| loaded_ids.contains(*id))
}

/// Rapport de diagnostic : ce que le catalogue veut, et ce que chaque session a.
pub(crate) fn report(profile: &Path, sessions: &[(String, String)]) -> Result<Value, String> {
    let catalog = load_catalog(profile)?;
    let sync_state = state::load(&shared_root(profile));
    let views: Vec<_> = sessions
        .iter()
        .map(|(id, name)| (id, name, state::read_session(&session_root(profile, id))))
        .collect();
    let extensions: Vec<Value> = catalog
        .items
        .iter()
        .map(|item| {
            let chromium_id = chromium_id(profile, item);
            let in_sessions: Vec<Value> = views
                .iter()
                .map(|(id, name, view)| {
                    json!({
                        "session_id": id,
                        "session": name,
                        "state": view.as_ref().and_then(|view| view.states.get(&chromium_id)),
                    })
                })
                .collect();
            json!({
                "id": item.id,
                "chromium_id": chromium_id,
                "name": item.name,
                "version": item.version,
                "source": item.source.as_str(),
                "enabled": item.enabled,
                "files_present": safe_extension_dir(profile, &item.relative_dir)
                    .is_ok_and(|dir| dir.join("manifest.json").is_file()),
                "blocked_update": sync_state.blocked_updates.get(&item.id),
                "sessions": in_sessions,
            })
        })
        .collect();
    Ok(json!({
        "schema_version": 1,
        "extensions": extensions,
        "removed_ids": catalog.tombstones,
        "last_update_check_ms": sync_state.last_update_check_ms,
        "states": {
            "shared": "chargée depuis la copie partagée",
            "store": "installée par Chromium dans cette session seulement",
            "removed": "supprimée par l’utilisateur dans cette session",
            "null": "absente, ou session jamais ouverte depuis",
        },
    }))
}

pub(crate) fn extensions_snapshot(
    catalog: &Catalog,
    loaded_ids: &HashSet<String>,
    busy: bool,
    last_error: Option<&str>,
) -> Value {
    let items: Vec<Value> = catalog
        .items
        .iter()
        .map(|item| {
            json!({
                "id": item.id,
                "name": item.name,
                "version": item.version,
                "source": item.source.as_str(),
                "enabled": item.enabled,
                "loaded": loaded_ids.contains(&item.id),
            })
        })
        .collect();
    let pending_restart = has_pending_changes(catalog, loaded_ids);
    json!({
        "items": items,
        "pendingRestart": pending_restart,
        "busy": busy,
        "lastError": last_error,
    })
}

#[cfg(test)]
#[path = "browser_extensions_tests.rs"]
mod tests;
