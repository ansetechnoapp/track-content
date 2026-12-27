//! Mises à jour des extensions partagées.
//!
//! Chromium ne met pas à jour une extension chargée par `--load-extension`. Le
//! logiciel interroge donc lui-même le service public du Chrome Web Store, publie
//! la nouvelle version à côté de l’ancienne, et elle sert au démarrage suivant.

use super::state::{self, BlockedUpdate};
use super::{
    ExtensionSource, MAX_CRX_BYTES, MAX_MANIFEST_BYTES, catalog_guard, is_newer_version,
    load_catalog, now_ms, parse_crx_header, read_json_bounded, replace_dir_atomically,
    safe_extension_dir, sanitize_version_segment, save_catalog, shared_root, unpack_crx,
    validate_manifest,
};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs;
use std::io::Read;
use std::path::Path;
use std::time::Duration;

const CHROMIUM_VERSION: &str = "154.0.8037.98";
const CHECK_INTERVAL_MS: i64 = 24 * 60 * 60 * 1000;
const RETRY_INTERVAL_MS: i64 = 60 * 60 * 1000;
const MAX_ANSWER_BYTES: u64 = 256 * 1024;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub(crate) struct UpdateReport {
    pub(crate) checked: usize,
    pub(crate) updated: Vec<String>,
    /// Mises à jour en attente d’un accord : elles demandent plus de droits.
    pub(crate) blocked: Vec<String>,
    pub(crate) errors: Vec<String>,
}

#[derive(Debug, PartialEq, Eq)]
struct Offer {
    version: String,
    url: String,
    sha256: Option<String>,
}

pub(crate) fn check_due(profile: &Path) -> bool {
    let last = state::load(&shared_root(profile)).last_update_check_ms;
    let elapsed = now_ms().saturating_sub(last);
    // Une horloge reculée ne doit pas suspendre les mises à jour.
    !(0..CHECK_INTERVAL_MS).contains(&elapsed)
}

fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let start = tag.find(&format!(" {name}=\""))? + name.len() + 3;
    let rest = &tag[start..];
    Some(&rest[..rest.find('"')?])
}

fn trusted_download(url: &str) -> bool {
    url.strip_prefix("https://")
        .and_then(|rest| rest.split('/').next())
        .is_some_and(|host| {
            host.ends_with(".googleusercontent.com") || host.ends_with(".google.com")
        })
}

/// `Ok(None)` : extension déjà à jour selon le service.
fn parse_offer(xml: &str, id: &str) -> Result<Option<Offer>, String> {
    let app = xml
        .split("<app ")
        .skip(1)
        .map(|part| format!(" {part}"))
        .find(|part| attribute(part, "appid") == Some(id))
        .ok_or("réponse du Web Store sans cette extension")?;
    let check = app
        .split("<updatecheck")
        .nth(1)
        .and_then(|part| part.split('>').next())
        .ok_or("extension absente du Web Store")?;
    match attribute(check, "status") {
        Some("noupdate") => return Ok(None),
        Some("ok") => {}
        other => {
            return Err(format!(
                "réponse du Web Store : {}",
                other.unwrap_or("vide")
            ));
        }
    }
    let url = attribute(check, "codebase")
        .ok_or("adresse de téléchargement absente")?
        .replace("&amp;", "&");
    if !trusted_download(&url) {
        return Err("adresse de téléchargement hors des domaines Google".into());
    }
    Ok(Some(Offer {
        version: sanitize_version_segment(
            attribute(check, "version").ok_or("numéro de version absent")?,
        )?,
        url,
        sha256: attribute(check, "hash_sha256").map(str::to_ascii_lowercase),
    }))
}

fn fetch(client: &reqwest::blocking::Client, url: &str, max_bytes: u64) -> Result<Vec<u8>, String> {
    let response = client
        .get(url)
        .send()
        .and_then(reqwest::blocking::Response::error_for_status)
        .map_err(|error| error.without_url().to_string())?;
    if !trusted_download(response.url().as_str()) {
        return Err("redirection hors des domaines Google".into());
    }
    let mut bytes = Vec::new();
    response
        .take(max_bytes + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > max_bytes {
        return Err("réponse trop volumineuse".into());
    }
    Ok(bytes)
}

/// Tout ce que l’extension peut lire ou faire, tel que déclaré.
fn permissions(ext_dir: &Path) -> Result<BTreeSet<String>, String> {
    let manifest = read_json_bounded(&ext_dir.join("manifest.json"), MAX_MANIFEST_BYTES)?;
    let strings = |value: Option<&Value>| -> Vec<String> {
        value
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect()
    };
    let mut all: BTreeSet<String> = strings(manifest.get("permissions")).into_iter().collect();
    all.extend(strings(manifest.get("host_permissions")));
    for script in manifest
        .get("content_scripts")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        all.extend(strings(script.get("matches")));
    }
    Ok(all)
}

enum Installed {
    Updated,
    Blocked(Vec<String>),
}

/// Vérifie puis publie un paquet téléchargé. Ne touche pas à la version en cours.
fn install_package(
    profile: &Path,
    id: &str,
    bytes: &[u8],
    accept_permissions: bool,
) -> Result<Installed, String> {
    let (zip_offset, crx_id) = parse_crx_header(bytes)?;
    if crx_id.as_deref() != Some(id) {
        return Err("le paquet reçu appartient à une autre extension".into());
    }
    let staging = shared_root(profile).join(format!(".staging-{}", uuid::Uuid::new_v4()));
    let result = (|| {
        unpack_crx(bytes, zip_offset, Some(id), &staging)?;
        let manifest = validate_manifest(&staging, id)?;
        if manifest.key_id.as_deref() != Some(id) {
            return Err("la clé du paquet ne correspond pas à l’extension".to_owned());
        }
        let folder = format!("{}_0", sanitize_version_segment(&manifest.version)?);
        let added = {
            let _guard = catalog_guard();
            let mut catalog = load_catalog(profile)?;
            let item = catalog
                .items
                .iter_mut()
                .find(|item| item.id == id)
                .ok_or("extension retirée pendant la mise à jour")?;
            if !is_newer_version(&folder, &item.version) {
                return Err("le paquet reçu n’est pas plus récent".to_owned());
            }
            let current = permissions(&safe_extension_dir(profile, &item.relative_dir)?)?;
            let added: Vec<String> = permissions(&staging)?
                .difference(&current)
                .cloned()
                .collect();
            if added.is_empty() || accept_permissions {
                let relative_dir = format!("store/{id}/{folder}");
                replace_dir_atomically(&staging, &safe_extension_dir(profile, &relative_dir)?)?;
                item.name = manifest.name;
                item.version = folder;
                item.relative_dir = relative_dir;
                item.installed_at_ms = now_ms();
                save_catalog(profile, &catalog)?;
                return Ok(Installed::Updated);
            }
            added
        };
        Ok(Installed::Blocked(added))
    })();
    let _ = fs::remove_dir_all(&staging);
    result
}

/// `only` limite la demande à une extension; `accept_permissions` vaut accord
/// explicite pour ses nouvelles autorisations.
pub(crate) fn update_webstore_extensions(
    profile: &Path,
    only: Option<&str>,
    accept_permissions: bool,
) -> Result<UpdateReport, String> {
    let client = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(120))
        .user_agent(format!("Mozilla/5.0 Chrome/{CHROMIUM_VERSION}"))
        .build()
        .map_err(|error| error.to_string())?;
    let targets: Vec<_> = load_catalog(profile)?
        .items
        .into_iter()
        .filter(|item| item.source == ExtensionSource::WebStore)
        .filter(|item| only.is_none_or(|id| id == item.id))
        .collect();
    if let Some(id) = only
        && targets.is_empty()
    {
        return Err(format!(
            "Extension Web Store introuvable dans le catalogue : {id}."
        ));
    }
    let mut report = UpdateReport::default();
    let mut blocked = Vec::new();
    for item in &targets {
        report.checked += 1;
        let current = item.version.split('_').next().unwrap_or_default();
        let url = format!(
            "https://clients2.google.com/service/update2/crx?response=updatecheck&os=win&arch=x64&prod=chromiumcrx&prodversion={CHROMIUM_VERSION}&acceptformat=crx3&x=id%3D{}%26v%3D{current}%26uc",
            item.id
        );
        let outcome = fetch(&client, &url, MAX_ANSWER_BYTES)
            .and_then(|xml| parse_offer(&String::from_utf8_lossy(&xml), &item.id))
            .and_then(|offer| {
                let Some(offer) = offer.filter(|offer| is_newer_version(&offer.version, current))
                else {
                    return Ok(None);
                };
                let bytes = fetch(&client, &offer.url, MAX_CRX_BYTES)?;
                let digest: String = Sha256::digest(&bytes)
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect();
                if offer.sha256.is_some_and(|expected| expected != digest) {
                    return Err("empreinte du paquet incorrecte".into());
                }
                install_package(profile, &item.id, &bytes, accept_permissions)
                    .map(|done| Some((offer.version, done)))
            });
        match outcome {
            Ok(None) => {}
            Ok(Some((version, Installed::Updated))) => {
                report.updated.push(format!("{} {version}", item.name));
            }
            Ok(Some((version, Installed::Blocked(new_permissions)))) => {
                report.blocked.push(format!(
                    "{} {version} : {}",
                    item.name,
                    new_permissions.join(", ")
                ));
                blocked.push((
                    item.id.clone(),
                    BlockedUpdate {
                        version,
                        new_permissions,
                    },
                ));
            }
            Err(error) => report.errors.push(format!("{} : {error}", item.name)),
        }
    }
    let _guard = catalog_guard();
    let root = shared_root(profile);
    let mut sync_state = state::load(&root);
    for item in &targets {
        sync_state.blocked_updates.remove(&item.id);
    }
    sync_state.blocked_updates.extend(blocked);
    if only.is_none() {
        // Sans réseau, réessayer dans l’heure plutôt que le lendemain.
        let offline = report.checked > 0 && report.errors.len() == report.checked;
        let delay = if offline {
            CHECK_INTERVAL_MS - RETRY_INTERVAL_MS
        } else {
            0
        };
        sync_state.last_update_check_ms = now_ms() - delay;
    }
    state::save(&root, &sync_state)?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "nngceckbapebfimnlniiiahkandclblb";

    #[test]
    fn offers_are_read_and_foreign_hosts_refused() {
        let xml = |check: &str| {
            format!(
                "<?xml version=\"1.0\"?><gupdate><app appid=\"{ID}\" status=\"ok\">{check}</app></gupdate>"
            )
        };
        let offer = parse_offer(
            &xml("<updatecheck status=\"ok\" codebase=\"https://clients2.googleusercontent.com/crx/a?b=1&amp;c=2\" version=\"2026.12.0\" hash_sha256=\"AB\"/>"),
            ID,
        )
        .unwrap()
        .unwrap();
        assert_eq!(offer.version, "2026.12.0");
        assert_eq!(
            offer.url,
            "https://clients2.googleusercontent.com/crx/a?b=1&c=2"
        );
        assert_eq!(offer.sha256.as_deref(), Some("ab"));
        assert_eq!(
            parse_offer(&xml("<updatecheck status=\"noupdate\"/>"), ID),
            Ok(None)
        );
        for host in [
            "https://example.com/a.crx",
            "http://clients2.google.com/a",
            "https://google.com.evil.net/a",
        ] {
            let check = format!("<updatecheck status=\"ok\" codebase=\"{host}\" version=\"2\"/>");
            assert!(parse_offer(&xml(&check), ID).is_err(), "{host}");
        }
        assert!(parse_offer("<gupdate/>", ID).is_err());
    }
}
