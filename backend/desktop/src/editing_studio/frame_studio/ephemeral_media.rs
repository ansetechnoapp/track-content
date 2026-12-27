//! Moteurs IA image éphémères 0 € : Cloudinary et ImageKit.
//!
//! Chaque image est envoyée sous un nom `tc_tmp_<uuid>`, transformée par URL, rapatriée en PNG,
//! puis supprimée du cloud par [`EphemeralRemoteGuard`], y compris en cas d'erreur.
//! Les structures de clés n'implémentent ni `Debug` ni `Serialize`.

use std::path::Path;
use std::sync::PoisonError;
use std::time::Duration;

use image::RgbaImage;
use serde_json::{Value, json};

use super::cloud_http::{
    EphemeralTransport, HttpTransport, JPEG_MAGIC, PNG_MAGIC, RemoteFile, SPEND_LOCK,
    build_multipart_body, sign_cloudinary_fields, status_error,
};
use super::creative_cloud::subject_mask;
use super::creative_quota::{
    CreativePaths, assert_allowed_cloudinary_transform, assert_allowed_imagekit_transform,
};
pub use super::ephemeral_enhance::{EnhanceFrameRequest, enhance_frame_document};
use crate::editing_studio::asset_vault::keyring::{SecretSlot, validate_ascii_secret};
use crate::editing_studio::cloud_stt::quota::now_epoch_sec;
use crate::editing_studio::voice_studio::keyring_store::mask_api_key;

const TEMP_PREFIX: &str = "tc_tmp_";
const CLOUDINARY_MAX_BYTES: usize = 10 * 1024 * 1024;
const IMAGEKIT_MAX_BYTES: usize = 20 * 1024 * 1024;
const IMAGEKIT_AI_MAX_PIXELS: u64 = 16_000_000;
/// Attentes entre deux sondages, en secondes (6 tentatives, 19 s au total).
const CLOUDINARY_WAITS: [u64; 5] = [2, 3, 4, 5, 5];
/// ImageKit annonce « quelques secondes à une minute » (7 tentatives, 58 s au total).
const IMAGEKIT_WAITS: [u64; 6] = [3, 5, 8, 12, 15, 15];

// --- Clés -----------------------------------------------------------------------------------

macro_rules! slot {
    ($name:ident, $entry:literal, $env:literal, $validate:ident) => {
        pub(super) static $name: SecretSlot = SecretSlot {
            entry: $entry,
            env: &[$env],
            validate: $validate,
        };
    };
}
slot!(
    CLOUDINARY_NAME,
    "cloudinary-cloud-name:default",
    "CLOUDINARY_CLOUD_NAME",
    validate_cloudinary_cloud_name
);
slot!(
    CLOUDINARY_KEY,
    "cloudinary-api-key:default",
    "CLOUDINARY_API_KEY",
    validate_cloudinary_api_key
);
slot!(
    CLOUDINARY_SECRET,
    "cloudinary-api-secret:default",
    "CLOUDINARY_API_SECRET",
    validate_cloudinary_api_secret
);
slot!(
    IMAGEKIT_KEY,
    "imagekit-private-key:default",
    "IMAGEKIT_PRIVATE_KEY",
    validate_imagekit_private_key
);
slot!(
    IMAGEKIT_ENDPOINT,
    "imagekit-url-endpoint:default",
    "IMAGEKIT_URL_ENDPOINT",
    validate_imagekit_url_endpoint
);

pub struct CloudinaryCredentials {
    pub cloud_name: String,
    pub api_key: String,
    pub api_secret: String,
}

pub struct ImageKitCredentials {
    pub private_key: String,
    pub url_endpoint: String,
}

fn is_slug(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
}

pub fn validate_cloudinary_cloud_name(raw: &str) -> Result<String, String> {
    let name = validate_ascii_secret(raw, "Le Cloud Name Cloudinary", 1..=64)?;
    if is_slug(&name) && !name.bytes().any(|b| b.is_ascii_uppercase()) {
        Ok(name)
    } else {
        Err("Le Cloud Name Cloudinary n'accepte que a-z, 0-9, « _ » et « - ».".to_owned())
    }
}

pub fn validate_cloudinary_api_key(raw: &str) -> Result<String, String> {
    validate_ascii_secret(raw, "L'API Key Cloudinary", 6..=64)
}

pub fn validate_cloudinary_api_secret(raw: &str) -> Result<String, String> {
    validate_ascii_secret(raw, "L'API Secret Cloudinary", 12..=128)
}

pub fn validate_imagekit_private_key(raw: &str) -> Result<String, String> {
    validate_ascii_secret(raw, "La Private Key ImageKit", 16..=200)
}

/// Rend `https://ik.imagekit.io/<id>` sans barre finale. Tout autre hôte est refusé.
pub fn validate_imagekit_url_endpoint(raw: &str) -> Result<String, String> {
    let raw = raw.trim();
    let id = url::Url::parse(raw).ok().and_then(|url| {
        let trusted = url.scheme() == "https"
            && url.host_str() == Some("ik.imagekit.io")
            && url.port().is_none()
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none()
            && !raw.contains("..");
        let id = url.path().trim_matches('/').to_owned();
        (trusted && id.len() <= 64 && is_slug(&id)).then_some(id)
    });
    id.map(|id| format!("https://ik.imagekit.io/{id}"))
        .ok_or_else(|| {
            "L'URL-endpoint ImageKit doit être de la forme https://ik.imagekit.io/<id>.".to_owned()
        })
}

fn value_of(slot: &SecretSlot) -> Option<String> {
    slot.resolve().map(|(value, _)| value)
}

pub fn resolve_cloudinary() -> Option<CloudinaryCredentials> {
    Some(CloudinaryCredentials {
        cloud_name: value_of(&CLOUDINARY_NAME)?,
        api_key: value_of(&CLOUDINARY_KEY)?,
        api_secret: value_of(&CLOUDINARY_SECRET)?,
    })
}

pub fn resolve_imagekit() -> Option<ImageKitCredentials> {
    Some(ImageKitCredentials {
        private_key: value_of(&IMAGEKIT_KEY)?,
        url_endpoint: value_of(&IMAGEKIT_ENDPOINT)?,
    })
}

/// Statut masqué (fonction pure). La première valeur sert d'indice ; `stored` signale une saisie
/// présente dans Windows Keyring, même incomplète, afin qu'elle reste effaçable.
pub fn ephemeral_probe(id: &str, label: &str, slots: &[Option<(String, &'static str)>]) -> Value {
    let configured = slots.iter().all(Option::is_some);
    let first = slots
        .first()
        .and_then(Option::as_ref)
        .filter(|_| configured);
    json!({
        "id": id,
        "label": label,
        "configured": configured,
        "stored": slots.iter().flatten().any(|(_, source)| *source == "keyring"),
        "source": first.map_or("none", |(_, source)| *source),
        "maskedHint": first.map(|(value, _)| mask_api_key(value)),
    })
}

pub fn probe_cloudinary_status() -> Value {
    let slots = [&CLOUDINARY_KEY, &CLOUDINARY_SECRET, &CLOUDINARY_NAME];
    ephemeral_probe("cloudinary", "Cloudinary", &slots.map(SecretSlot::resolve))
}

pub fn probe_imagekit_status() -> Value {
    let slots = [&IMAGEKIT_KEY, &IMAGEKIT_ENDPOINT];
    ephemeral_probe("imagekit", "ImageKit", &slots.map(SecretSlot::resolve))
}

// --- Nettoyage garanti ----------------------------------------------------------------------

/// Supprime le fichier distant en sortie de portée, quelle que soit l'issue du traitement.
pub struct EphemeralRemoteGuard<'a> {
    transport: &'a dyn EphemeralTransport,
    file: Option<RemoteFile>,
}

impl<'a> EphemeralRemoteGuard<'a> {
    pub fn new(transport: &'a dyn EphemeralTransport, file: RemoteFile) -> Self {
        Self {
            transport,
            file: Some(file),
        }
    }

    /// Supprime maintenant et indique si le fournisseur l'a confirmé.
    pub fn finish(mut self) -> bool {
        self.release()
    }

    /// Une seconde tentative couvre une coupure passagère.
    fn release(&mut self) -> bool {
        self.file
            .take()
            .is_none_or(|file| (0..2).any(|_| self.transport.remove(&file).is_ok()))
    }
}

impl Drop for EphemeralRemoteGuard<'_> {
    fn drop(&mut self) {
        self.release();
    }
}

// --- Protocoles (fonctions pures) -----------------------------------------------------------

fn cloudinary_api(cloud_name: &str, action: &str) -> String {
    format!("https://api.cloudinary.com/v1_1/{cloud_name}/image/{action}")
}

pub fn parse_cloudinary_upload_response(reply: &Value) -> Result<String, String> {
    reply["public_id"]
        .as_str()
        .filter(|id| id.starts_with(TEMP_PREFIX) && is_slug(id))
        .map(str::to_owned)
        .ok_or_else(|| "identifiant temporaire Cloudinary absent ou inattendu".to_owned())
}

fn imagekit_file_id(reply: &Value) -> Result<String, String> {
    reply["fileId"]
        .as_str()
        .filter(|id| is_slug(id))
        .map(str::to_owned)
        .ok_or_else(|| "identifiant de fichier ImageKit absent".to_owned())
}

impl CloudinaryCredentials {
    pub(super) fn upload_fields(
        &self,
        public_id: &str,
        timestamp: i64,
    ) -> Vec<(&'static str, String)> {
        let params = [("overwrite", "true"), ("public_id", public_id)];
        sign_cloudinary_fields(&params, timestamp, &self.api_key, &self.api_secret)
    }
}

impl RemoteFile {
    /// Signée d'avance : Cloudinary accepte une signature pendant une heure.
    pub(super) fn cloudinary(
        creds: &CloudinaryCredentials,
        public_id: &str,
        timestamp: i64,
    ) -> Self {
        let params = [("invalidate", "true"), ("public_id", public_id)];
        Self {
            url: cloudinary_api(&creds.cloud_name, "destroy"),
            auth: None,
            form: sign_cloudinary_fields(&params, timestamp, &creds.api_key, &creds.api_secret),
        }
    }

    fn imagekit(creds: &ImageKitCredentials, file_id: &str) -> Self {
        Self {
            url: format!("https://api.imagekit.io/v1/files/{file_id}"),
            auth: Some((creds.private_key.clone(), String::new())),
            form: Vec::new(),
        }
    }
}

/// Rend `(file_id, url)`. L'URL doit appartenir au compte configuré.
pub fn parse_imagekit_upload_response(
    reply: &Value,
    url_endpoint: &str,
) -> Result<(String, String), String> {
    let file_id = imagekit_file_id(reply)?;
    reply["url"]
        .as_str()
        .filter(|url| {
            url.strip_prefix(url_endpoint)
                .is_some_and(|rest| rest.starts_with('/'))
        })
        .map(|url| (file_id, url.to_owned()))
        .ok_or_else(|| {
            "l'URL rendue par ImageKit ne correspond pas à l'URL-endpoint configuré".to_owned()
        })
}

pub fn build_cloudinary_transform_url(
    cloud_name: &str,
    public_id: &str,
    transform: &str,
) -> Result<String, String> {
    assert_allowed_cloudinary_transform(transform)?;
    let cloud_name = validate_cloudinary_cloud_name(cloud_name)?;
    if !public_id.starts_with(TEMP_PREFIX) || !is_slug(public_id) {
        return Err("identifiant temporaire Cloudinary invalide".to_owned());
    }
    Ok(format!(
        "https://res.cloudinary.com/{cloud_name}/image/upload/{transform}/f_png/{public_id}.png"
    ))
}

pub fn build_imagekit_transform_url(uploaded_url: &str, transform: &str) -> Result<String, String> {
    assert_allowed_imagekit_transform(transform)?;
    if !uploaded_url.starts_with("https://ik.imagekit.io/") {
        return Err("URL ImageKit invalide".to_owned());
    }
    let separator = if uploaded_url.contains('?') { '&' } else { '?' };
    Ok(format!("{uploaded_url}{separator}tr={transform},f-png"))
}

/// Télécharge le PNG en attendant la fin du calcul : HTTP 423/420 ou page d'attente ImageKit.
pub fn poll_transformed_png(
    transport: &dyn EphemeralTransport,
    url: &str,
    waits: &[u64],
) -> Result<Vec<u8>, String> {
    for attempt in 0..=waits.len() {
        let reply = transport.fetch(url)?;
        match reply.status {
            200 if !reply.pending && reply.body.starts_with(PNG_MAGIC) => return Ok(reply.body),
            200 if !reply.pending => {
                return Err("le fournisseur n'a pas renvoyé d'image PNG".to_owned());
            }
            200 | 420 | 423 => {}
            status => return Err(status_error(status, reply.detail.as_deref())),
        }
        if let Some(seconds) = waits.get(attempt) {
            transport.wait(Duration::from_secs(*seconds));
        }
    }
    Err(format!(
        "traitement toujours en cours après {} tentatives, réessayez dans une minute",
        waits.len() + 1
    ))
}

// --- Exécution ------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EphemeralProvider {
    Cloudinary,
    ImageKit,
}

pub struct EngineStep {
    pub(super) provider: EphemeralProvider,
    transform: String,
}

pub(super) fn step(provider: EphemeralProvider, transform: &str) -> EngineStep {
    EngineStep {
        provider,
        transform: transform.to_owned(),
    }
}

impl EngineStep {
    pub(super) fn label(&self) -> &'static str {
        match self.provider {
            EphemeralProvider::Cloudinary => "Cloudinary",
            EphemeralProvider::ImageKit => "ImageKit",
        }
    }

    /// Le code de blocage reste en tête : l'interface et la CLI s'y fient.
    pub(super) fn explain(&self, error: String) -> String {
        if error.starts_with("BILLING_REQUIRED_BLOCKED") {
            error
        } else {
            format!("{} : {error}", self.label())
        }
    }
}

pub struct EphemeralImage {
    pub png: Vec<u8>,
    pub cleaned_remote: bool,
}

pub struct EphemeralEngines<'a> {
    pub transport: &'a dyn EphemeralTransport,
    pub paths: CreativePaths,
    pub cloudinary: Option<CloudinaryCredentials>,
    pub imagekit: Option<ImageKitCredentials>,
    pub now: i64,
}

impl<'a> EphemeralEngines<'a> {
    pub fn desktop(transport: &'a dyn EphemeralTransport) -> Result<Self, String> {
        Ok(Self {
            transport,
            paths: CreativePaths::desktop()?,
            cloudinary: resolve_cloudinary(),
            imagekit: resolve_imagekit(),
            now: now_epoch_sec(),
        })
    }

    pub(super) fn configured(&self, step: &EngineStep) -> bool {
        match step.provider {
            EphemeralProvider::Cloudinary => self.cloudinary.is_some(),
            EphemeralProvider::ImageKit => self.imagekit.is_some(),
        }
    }

    /// Liste blanche, image et quota, sans réseau. Rend `(coût, solde après l'appel)`.
    pub(super) fn check(&self, step: &EngineStep, image: &[u8]) -> Result<(u32, u32), String> {
        let quota = self.paths.quota();
        let (cost, max_bytes, remaining) = match step.provider {
            EphemeralProvider::Cloudinary => {
                let cost = assert_allowed_cloudinary_transform(&step.transform)?;
                quota.check_cloudinary(cost, self.now)?;
                (
                    cost,
                    CLOUDINARY_MAX_BYTES,
                    quota.cloudinary_tx_remaining(self.now),
                )
            }
            EphemeralProvider::ImageKit => {
                let cost = assert_allowed_imagekit_transform(&step.transform)?;
                quota.check_imagekit(cost, self.now)?;
                (
                    cost,
                    IMAGEKIT_MAX_BYTES,
                    quota.imagekit_units_remaining(self.now),
                )
            }
        };
        if !image.starts_with(PNG_MAGIC) && !image.starts_with(JPEG_MAGIC) {
            return Err("l'image source doit être un PNG ou un JPEG".to_owned());
        }
        if image.len() > max_bytes {
            return Err(format!(
                "image source trop lourde ({} Mio au plus)",
                max_bytes >> 20
            ));
        }
        if matches!(step.transform.as_str(), "e-upscale" | "e-retouch") {
            let (width, height) = image::ImageReader::new(std::io::Cursor::new(image))
                .with_guessed_format()
                .ok()
                .and_then(|reader| reader.into_dimensions().ok())
                .ok_or("image source illisible")?;
            if u64::from(width) * u64::from(height) >= IMAGEKIT_AI_MAX_PIXELS {
                return Err(format!(
                    "image de {width}×{height} : la limite est de 16 mégapixels"
                ));
            }
        }
        Ok((cost, remaining - cost))
    }

    /// Envoi, transformation, rapatriement, décompte, suppression.
    pub fn run(&self, step: &EngineStep, image: &[u8]) -> Result<EphemeralImage, String> {
        const MISSING: &str = "non configuré dans Paramètres → Connexions & Clés API";
        let _spending = SPEND_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
        let (cost, _) = self.check(step, image)?;
        let name = format!("{TEMP_PREFIX}{}", uuid::Uuid::new_v4().simple());
        let extension = if image.starts_with(PNG_MAGIC) {
            "png"
        } else {
            "jpg"
        };
        let filename = format!("{name}.{extension}");
        let boundary = format!("tc-{}", uuid::Uuid::new_v4().simple());
        let mut quota = self.paths.quota();
        let (png, guard) = match step.provider {
            EphemeralProvider::Cloudinary => {
                let creds = self.cloudinary.as_ref().ok_or(MISSING)?;
                let signed = creds.upload_fields(&name, self.now);
                let fields: Vec<(&str, &str)> =
                    signed.iter().map(|(key, value)| (*key, value.as_str())).collect();
                let body = build_multipart_body(&boundary, &fields, "file", &filename, image);
                // Le nom est choisi ici : la garde couvre aussi un envoi dont la réponse se perd.
                let file = RemoteFile::cloudinary(creds, &name, self.now);
                let guard = EphemeralRemoteGuard::new(self.transport, file);
                let reply = self.transport.upload(
                    &cloudinary_api(&creds.cloud_name, "upload"),
                    None,
                    &boundary,
                    body,
                )?;
                if parse_cloudinary_upload_response(&reply)? != name {
                    return Err("Cloudinary a renommé l'image temporaire".to_owned());
                }
                let url =
                    build_cloudinary_transform_url(&creds.cloud_name, &name, &step.transform)?;
                let png = poll_transformed_png(self.transport, &url, &CLOUDINARY_WAITS)?;
                quota.record_cloudinary(cost, self.now)?;
                (png, guard)
            }
            EphemeralProvider::ImageKit => {
                let creds = self.imagekit.as_ref().ok_or(MISSING)?;
                let fields = [
                    ("fileName", filename.as_str()),
                    ("folder", "/tc_tmp"),
                    ("useUniqueFileName", "true"),
                ];
                let body = build_multipart_body(&boundary, &fields, "file", &filename, image);
                let endpoint = "https://upload.imagekit.io/api/v1/files/upload";
                let reply = self.transport.upload(
                    endpoint,
                    Some((creds.private_key.as_str(), "")),
                    &boundary,
                    body,
                )?;
                // Garde posée avant de contrôler l'URL : une URL refusée ne laisse aucun fichier.
                let guard = EphemeralRemoteGuard::new(
                    self.transport,
                    RemoteFile::imagekit(creds, &imagekit_file_id(&reply)?),
                );
                let (_, uploaded_url) =
                    parse_imagekit_upload_response(&reply, &creds.url_endpoint)?;
                let url = build_imagekit_transform_url(&uploaded_url, &step.transform)?;
                let png = poll_transformed_png(self.transport, &url, &IMAGEKIT_WAITS)?;
                quota.record_imagekit(cost, self.now)?;
                (png, guard)
            }
        };
        Ok(EphemeralImage {
            png,
            cleaned_remote: guard.finish(),
        })
    }
}

// --- Cascade de détourage -------------------------------------------------------------------

pub struct CloudCutout {
    /// `None` en simulation.
    pub image: Option<RgbaImage>,
    pub strategy: &'static str,
    /// Moteurs essayés avant celui qui a répondu.
    pub skipped: Option<String>,
}

/// Cœur testable. `poof` n'est appelé que par `auto_cloud_cutout`, en dernier.
pub fn cutout_cascade_at(
    engines: &EphemeralEngines<'_>,
    source: &Path,
    strategy: &str,
    dry_run: bool,
    poof: impl FnOnce() -> Result<Option<RgbaImage>, String>,
) -> Result<CloudCutout, String> {
    let bytes =
        std::fs::read(source).map_err(|error| format!("Image source illisible : {error}"))?;
    let auto = strategy == "auto_cloud_cutout";
    let mut reasons: Vec<String> = Vec::new();
    for (id, step) in [
        (
            "cloudinary_cutout_free",
            step(EphemeralProvider::Cloudinary, "e_background_removal"),
        ),
        (
            "imagekit_cutout_free",
            step(EphemeralProvider::ImageKit, "e-bgremove"),
        ),
    ] {
        if !auto && strategy != id {
            continue;
        }
        let attempt = if !engines.configured(&step) {
            Err("non configuré".to_owned())
        } else if dry_run {
            engines.check(&step, &bytes).map(|_| None)
        } else {
            engines.run(&step, &bytes).and_then(|result| {
                let cutout = image::load_from_memory(&result.png)
                    .map_err(|error| format!("image rendue illisible ({error})"))?
                    .to_rgba8();
                if subject_mask(&cutout).contains(&true) {
                    Ok(Some(cutout))
                } else {
                    Err("aucun sujet trouvé".to_owned())
                }
            })
        };
        match attempt {
            Ok(image) => {
                let skipped = (!reasons.is_empty()).then(|| reasons.join(" · "));
                return Ok(CloudCutout {
                    image,
                    strategy: id,
                    skipped,
                });
            }
            Err(error) => reasons.push(step.explain(error)),
        }
    }
    if auto {
        match poof() {
            Ok(image) => {
                return Ok(CloudCutout {
                    image,
                    strategy: "poof_cutout_free",
                    skipped: Some(reasons.join(" · ")),
                });
            }
            Err(error) => reasons.push(error),
        }
    }
    Err(reasons.join(" · "))
}

/// Détourage par les moteurs configurés, sur le profil Desktop. `poof` ferme la cascade automatique.
pub fn cutout_with_ephemeral_cascade(
    source: &Path,
    strategy: &str,
    dry_run: bool,
    poof: impl FnOnce() -> Result<Option<RgbaImage>, String>,
) -> Result<CloudCutout, String> {
    let transport = HttpTransport::new()?;
    cutout_cascade_at(
        &EphemeralEngines::desktop(&transport)?,
        source,
        strategy,
        dry_run,
        poof,
    )
}
