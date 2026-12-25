//! Connecteurs créatifs 0 € facultatifs : détourage Poof et fonds Cloudflare Flux-1-schnell.
//! Porte aussi la configuration commune des clés, dont celles de [`super::ephemeral_media`].
//!
//! Tout est contrôlé avant l'appel : modèle gratuit, saisie, quota. Cloudflare partage 10 000
//! Neurons par jour entre les images et la transcription ; 3 000 restent réservés à cette dernière.

use std::path::Path;
use std::sync::PoisonError;

use base64::Engine;
use image::RgbaImage;
use image::imageops::FilterType;
use serde::Deserialize;
use serde_json::{Value, json};

use super::cloud_http::{
    JPEG_MAGIC, PNG_MAGIC, SPEND_LOCK, build_multipart_body, http_client, read_body,
};
use super::creative_quota::{
    CF_IMAGE_MAX_COMBINED, CF_STT_RESERVED_NEURONS, CLOUDINARY_SAFE_TX_LIMIT, CreativePaths,
    FREE_CF_FLUX_MODEL, IMAGEKIT_SAFE_UNITS_LIMIT, POOF_MONTHLY_LIMIT, assert_free_cf_image_model,
    estimate_flux_neurons, round2,
};
use super::{
    FrameCanvasDocument, FrameLayer, FrameLayerGrade, FrameLayerKind, StageSemanticRole, decompose,
    ephemeral_media, new_layer_id, store,
};
use crate::editing_studio::asset_vault::keyring::{SecretSlot, validate_ascii_secret};
use crate::editing_studio::cloud_stt::CloudSttProviderKind;
use crate::editing_studio::cloud_stt::keyring::{
    CloudSttCredentials, probe_providers, resolve_credentials,
};
use crate::editing_studio::cloud_stt::quota::now_epoch_sec;
use crate::editing_studio::voice_studio::keyring_store::mask_api_key;

/// Flux-1-schnell n'accepte ni largeur ni hauteur : il rend toujours un carré de ce côté.
const FLUX_NATIVE_SIDE: u32 = 1024;
const DEFAULT_STEPS: u32 = 4;
const ALLOWED_SIDES: [u32; 3] = [512, 768, 1024];

const POOF_ENDPOINT: &str = "https://api.poof.bg/v1/remove";
const MAX_POOF_INPUT_BYTES: u64 = 10 * 1024 * 1024;
/// Au-delà de cette opacité, un pixel appartient au sujet détouré.
const SUBJECT_ALPHA: u8 = 24;

static POOF_KEY: SecretSlot = SecretSlot {
    entry: "poof-api-key:default",
    env: &["POOF_API_KEY"],
    validate: validate_poof_key,
};

pub fn validate_poof_key(raw: &str) -> Result<String, String> {
    validate_ascii_secret(raw, "La clé API Poof", 16..=200)
}

fn cloudflare_credentials() -> Option<(String, String)> {
    match resolve_credentials(CloudSttProviderKind::CloudflareWhisperTurbo)? {
        CloudSttCredentials::Cloudflare {
            account_id,
            api_token,
        } => Some((account_id, api_token)),
        _ => None,
    }
}

// --- Poof -----------------------------------------------------------------------------------

pub fn build_poof_multipart_body(boundary: &str, filename: &str, image_bytes: &[u8]) -> Vec<u8> {
    let fields = [("format", "png"), ("channels", "rgba")];
    build_multipart_body(boundary, &fields, "image_file", filename, image_bytes)
}

pub fn validate_poof_png(bytes: &[u8]) -> Result<(), String> {
    if bytes.starts_with(PNG_MAGIC) {
        Ok(())
    } else {
        Err("Poof n'a pas renvoyé d'image PNG.".to_owned())
    }
}

fn poof_status_error(status: u16) -> String {
    match status {
        401 => "Clé Poof refusée (HTTP 401) : vérifiez-la dans Clés 0 €.".to_owned(),
        402 => "Crédits Poof du mois épuisés (HTTP 402).".to_owned(),
        413 => "Image trop lourde pour Poof (HTTP 413).".to_owned(),
        429 => "Trop de requêtes Poof (HTTP 429) : réessayez dans une minute.".to_owned(),
        _ => format!("Poof a répondu HTTP {status}."),
    }
}

fn call_poof(api_key: &str, image_bytes: &[u8]) -> Result<Vec<u8>, String> {
    let boundary = format!("tc-{}", uuid::Uuid::new_v4().simple());
    let response = http_client()?
        .post(POOF_ENDPOINT)
        .header("x-api-key", api_key)
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(build_poof_multipart_body(
            &boundary,
            "frame.png",
            image_bytes,
        ))
        .send()
        .map_err(|error| format!("Connexion à Poof impossible : {}", error.without_url()))?;
    match response.status().as_u16() {
        200 => read_body(response),
        status => Err(poof_status_error(status)),
    }
}

/// Cœur testable du détourage. Un crédit n'est décompté que si Poof a rendu une image.
pub fn remove_background_at(
    paths: &CreativePaths,
    source: &Path,
    api_key: Option<&str>,
    now: i64,
    call: impl FnOnce(&str, &[u8]) -> Result<Vec<u8>, String>,
) -> Result<RgbaImage, String> {
    let api_key = api_key.ok_or("Clé Poof absente : ajoutez-la dans Clés 0 €.")?;
    let _guard = SPEND_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let mut quota = paths.quota();
    quota.check_poof(now)?;
    let size = std::fs::metadata(source)
        .map_err(|error| format!("Image source illisible : {error}"))?
        .len();
    if size > MAX_POOF_INPUT_BYTES {
        return Err("Image source trop lourde pour Poof (10 Mio au plus).".to_owned());
    }
    let bytes =
        std::fs::read(source).map_err(|error| format!("Image source illisible : {error}"))?;
    let png = call(api_key, &bytes)?;
    validate_poof_png(&png)?;
    quota.record_poof(now)?;
    image::load_from_memory(&png)
        .map(|cutout| cutout.to_rgba8())
        .map_err(|error| format!("Image Poof illisible : {error}"))
}

pub fn remove_background_with_poof(source: &Path) -> Result<RgbaImage, String> {
    let key = POOF_KEY.resolve();
    let key = key.as_ref().map(|(value, _)| value.as_str());
    remove_background_at(
        &CreativePaths::desktop()?,
        source,
        key,
        now_epoch_sec(),
        call_poof,
    )
}

/// Contrôle sans réseau ni dépense : clé présente et quota disponible.
pub fn check_poof_ready() -> Result<(), String> {
    POOF_KEY
        .resolve()
        .ok_or("Clé Poof absente : ajoutez-la dans Clés 0 €.")?;
    CreativePaths::desktop()?
        .quota()
        .check_poof(now_epoch_sec())
}

/// Masque du sujet, d'après l'opacité rendue par Poof.
pub fn subject_mask(cutout: &RgbaImage) -> Vec<bool> {
    cutout
        .pixels()
        .map(|pixel| pixel[3] > SUBJECT_ALPHA)
        .collect()
}

/// Reconstruit le fond derrière le sujet par diffusion, sans IA.
pub fn clean_plate_from_alpha_mask(source: &RgbaImage, cutout: &RgbaImage) -> RgbaImage {
    decompose::inpaint_zone_native_rust(source, &subject_mask(cutout), 4, 6)
}

// --- Cloudflare Flux ------------------------------------------------------------------------

fn default_side() -> u32 {
    FLUX_NATIVE_SIDE
}
fn default_steps() -> u32 {
    DEFAULT_STEPS
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GenerateBgRequest {
    #[serde(default)]
    pub doc_id: Option<String>,
    pub prompt: String,
    #[serde(default = "default_side")]
    pub width: u32,
    #[serde(default = "default_side")]
    pub height: u32,
    #[serde(default = "default_steps")]
    pub steps: u32,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub layer_name: Option<String>,
    #[serde(default)]
    pub dry_run: bool,
}

fn validate_bg_request(req: &GenerateBgRequest) -> Result<(), String> {
    assert_free_cf_image_model(req.model.as_deref().unwrap_or(FREE_CF_FLUX_MODEL))?;
    if !(3..=600).contains(&req.prompt.trim().chars().count()) {
        return Err("La description doit contenir entre 3 et 600 caractères.".to_owned());
    }
    if !ALLOWED_SIDES.contains(&req.width) || !ALLOWED_SIDES.contains(&req.height) {
        return Err("Largeur et hauteur acceptées : 512, 768 ou 1024.".to_owned());
    }
    if !(1..=8).contains(&req.steps) {
        return Err("Le nombre d'étapes doit être compris entre 1 et 8.".to_owned());
    }
    Ok(())
}

/// Accepte le JSON documenté (`result.image` en base64) et une image binaire directe.
pub fn parse_cf_flux_image_bytes(body: &[u8]) -> Result<Vec<u8>, String> {
    let is_image = |bytes: &[u8]| bytes.starts_with(PNG_MAGIC) || bytes.starts_with(JPEG_MAGIC);
    if is_image(body) {
        return Ok(body.to_vec());
    }
    serde_json::from_slice::<Value>(body)
        .ok()
        .and_then(|reply| {
            let encoded = reply["result"]["image"].as_str()?;
            let encoded = encoded.rsplit("base64,").next()?;
            base64::engine::general_purpose::STANDARD
                .decode(encoded.trim())
                .ok()
        })
        .filter(|bytes| is_image(bytes))
        .ok_or_else(|| "Cloudflare n'a pas renvoyé d'image exploitable.".to_owned())
}

fn flux_status_error(status: u16, body: &[u8]) -> String {
    let reply: Value = serde_json::from_slice(body).unwrap_or_default();
    match (status, reply["errors"][0]["code"].as_i64()) {
        (_, Some(3036)) => {
            "Allocation gratuite Cloudflare du jour épuisée : elle revient à minuit UTC.".to_owned()
        }
        (401 | 403, _) => {
            format!("Jeton Cloudflare refusé (HTTP {status}) : il doit autoriser Workers AI.")
        }
        (429, _) => "Cloudflare est saturé (HTTP 429) : réessayez dans une minute.".to_owned(),
        _ => format!("Cloudflare a répondu HTTP {status}."),
    }
}

fn call_flux(prompt: &str, steps: u32) -> Result<Vec<u8>, String> {
    let (account_id, api_token) = cloudflare_credentials().ok_or(
        "Cloudflare n'est pas configuré : ajoutez vos clés dans Légendes → Clés Cloud 0 €.",
    )?;
    // Le schéma officiel refuse tout autre champ que `prompt` et `steps`.
    let response = http_client()?
        .post(format!(
            "https://api.cloudflare.com/client/v4/accounts/{account_id}/ai/run/{FREE_CF_FLUX_MODEL}"
        ))
        .bearer_auth(api_token)
        .json(&json!({ "prompt": prompt, "steps": steps }))
        .send()
        .map_err(|error| {
            format!(
                "Connexion à Cloudflare impossible : {}",
                error.without_url()
            )
        })?;
    let status = response.status().as_u16();
    let body = read_body(response)?;
    if status == 200 {
        Ok(body)
    } else {
        Err(flux_status_error(status, &body))
    }
}

/// Plus grand cadre au format du document qui tient dans la taille demandée.
fn crop_size(width: u32, height: u32, doc: Option<&FrameCanvasDocument>) -> (u32, u32) {
    let Some(doc) = doc.filter(|doc| doc.width > 0 && doc.height > 0) else {
        return (width, height);
    };
    let ratio = f64::from(doc.width) / f64::from(doc.height);
    let fitted_height = (f64::from(width) / ratio).round() as u32;
    if fitted_height <= height {
        (width, fitted_height.max(1))
    } else {
        (((f64::from(height) * ratio).round() as u32).max(1), height)
    }
}

/// Ajoute l'image au-dessus des fonds existants et sous le sujet. Rend l'identifiant du calque.
pub fn insert_generated_background(
    doc: &mut FrameCanvasDocument,
    asset_path: &str,
    layer_name: Option<&str>,
) -> String {
    let has_background = doc
        .layers
        .iter()
        .any(|layer| layer.kind == FrameLayerKind::BackgroundCleanPlate);
    let position = doc
        .layers
        .iter()
        .rposition(|layer| layer.role == StageSemanticRole::Background)
        .map_or(0, |index| index + 1);
    let scale = doc.overscan.required_scale.max(1.12);
    let layer_id = new_layer_id("flux");
    let name = layer_name.map(str::trim).filter(|name| !name.is_empty());
    doc.layers.insert(
        position,
        FrameLayer {
            layer_id: layer_id.clone(),
            name: name.unwrap_or("Fond Flux (0 €)").to_owned(),
            kind: if has_background {
                FrameLayerKind::ImageLayer
            } else {
                FrameLayerKind::BackgroundCleanPlate
            },
            role: StageSemanticRole::Background,
            z_depth: -0.6,
            visible: true,
            locked: false,
            opacity: 1.0,
            blend_mode: "normal".to_owned(),
            clip_to_below: false,
            behind_characters: true,
            x_norm: 0.0,
            y_norm: 0.0,
            w_norm: 1.0,
            h_norm: 1.0,
            scale_x: scale,
            scale_y: scale,
            rotation_deg: 0.0,
            asset_path: Some(asset_path.to_owned()),
            mask_path: None,
            text: None,
            vector: None,
            component: None,
            grade: FrameLayerGrade::default(),
        },
    );
    doc.touch_mutation(true);
    layer_id
}

/// Cœur testable : `call` n'est jamais appelé en `dry_run`, ni si un contrôle échoue.
pub fn generate_background_at(
    paths: &CreativePaths,
    req: &GenerateBgRequest,
    cloudflare_configured: bool,
    now: i64,
    call: impl FnOnce(&str, u32) -> Result<Vec<u8>, String>,
) -> Result<Value, String> {
    validate_bg_request(req)?;
    let _guard = SPEND_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let doc_id = req.doc_id.as_deref().filter(|id| !id.trim().is_empty());
    let doc = doc_id.map(store::load_document).transpose()?;
    let estimated = estimate_flux_neurons(FLUX_NATIVE_SIDE, FLUX_NATIVE_SIDE, req.steps);
    let remaining = paths.remaining_neurons(now);
    if estimated > remaining {
        return Err("Quota journalier Cloudflare Images atteint : 3 000 Neurons restent réservés en priorité au STT audio.".to_owned());
    }
    let mut report = json!({
        "ok": true,
        "dryRun": req.dry_run,
        "model": FREE_CF_FLUX_MODEL,
        "width": req.width,
        "height": req.height,
        "steps": req.steps,
        "estimatedNeurons": estimated,
        "remainingForImagesAfter": round2(remaining - estimated),
        "sttReservedNeurons": CF_STT_RESERVED_NEURONS,
        "cloudflareConfigured": cloudflare_configured,
    });
    if req.dry_run {
        return Ok(report);
    }

    let bytes = parse_cf_flux_image_bytes(&call(req.prompt.trim(), req.steps)?)?;
    paths.quota().record_flux(estimated, now)?;
    let (width, height) = crop_size(req.width, req.height, doc.as_ref());
    let picture = image::load_from_memory(&bytes)
        .map_err(|error| format!("Image Cloudflare illisible : {error}"))?
        .resize_to_fill(width, height, FilterType::Lanczos3)
        .to_rgba8();
    let dir = match &doc {
        Some(doc) => store::frame_doc_media_dir(&doc.project_id, &doc.doc_id)?,
        None => paths.root.join("frame-studio-generated"),
    };
    std::fs::create_dir_all(&dir)
        .map_err(|error| format!("Dossier image inaccessible : {error}"))?;
    let output = dir.join(format!("flux_{}.png", uuid::Uuid::new_v4().simple()));
    picture
        .save(&output)
        .map_err(|error| format!("Sauvegarde du fond impossible : {error}"))?;
    let output = output.to_string_lossy().into_owned();
    if let Some(doc_id) = doc_id {
        // Relu après l'appel : une retouche faite pendant la génération n'est pas écrasée.
        let mut doc = store::load_document(doc_id)?;
        report["layerId"] =
            insert_generated_background(&mut doc, &output, req.layer_name.as_deref()).into();
        store::save_document(&doc)?;
        report["document"] = serde_json::to_value(&doc).map_err(|error| error.to_string())?;
    }
    report["width"] = width.into();
    report["height"] = height.into();
    report["outputPath"] = output.into();
    Ok(report)
}

pub fn generate_background_with_cf_flux(req: &GenerateBgRequest) -> Result<Value, String> {
    generate_background_at(
        &CreativePaths::desktop()?,
        req,
        cloudflare_credentials().is_some(),
        now_epoch_sec(),
        call_flux,
    )
}

// --- Statut et configuration ----------------------------------------------------------------

/// État utilisé par `frame-studio probe`. Aucun réseau.
pub struct CreativeReadiness {
    pub poof_cutout_ready: bool,
    pub cf_flux_ready: bool,
    pub neurons_remaining_for_images: f64,
    pub cloudinary_ready: bool,
    pub imagekit_ready: bool,
    pub cloudinary_tx_remaining: u32,
    pub imagekit_units_remaining: u32,
}

pub fn creative_readiness() -> CreativeReadiness {
    let now = now_epoch_sec();
    let paths = CreativePaths::desktop().ok();
    let remaining = paths
        .as_ref()
        .map_or(0.0, |paths| paths.remaining_neurons(now));
    let quota = paths.map(|paths| paths.quota());
    let cloudinary = quota
        .as_ref()
        .map_or(0, |quota| quota.cloudinary_tx_remaining(now));
    let imagekit = quota.map_or(0, |quota| quota.imagekit_units_remaining(now));
    let one_image = estimate_flux_neurons(FLUX_NATIVE_SIDE, FLUX_NATIVE_SIDE, DEFAULT_STEPS);
    CreativeReadiness {
        poof_cutout_ready: check_poof_ready().is_ok(),
        cf_flux_ready: remaining >= one_image && cloudflare_credentials().is_some(),
        neurons_remaining_for_images: remaining,
        // Prêt : clés présentes et solde suffisant pour un détourage (75 et 10).
        cloudinary_ready: cloudinary >= 75 && ephemeral_media::resolve_cloudinary().is_some(),
        imagekit_ready: imagekit >= 10 && ephemeral_media::resolve_imagekit().is_some(),
        cloudinary_tx_remaining: cloudinary,
        imagekit_units_remaining: imagekit,
    }
}

#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub struct CreativeCloudConfigRequest {
    pub provider: Option<String>,
    pub api_key: Option<String>,
    pub cloud_name: Option<String>,
    pub api_secret: Option<String>,
    pub private_key: Option<String>,
    pub url_endpoint: Option<String>,
    pub delete: bool,
}

/// Statut masqué de Poof (fonction pure).
pub fn poof_probe(resolved: Option<(&str, &str)>) -> Value {
    json!({
        "id": "poof",
        "label": "Poof",
        "configured": resolved.is_some(),
        "source": resolved.map_or("none", |(_, source)| source),
        "maskedHint": resolved.map(|(key, _)| mask_api_key(key)),
    })
}

/// Statut masqué courant de la clé Poof dans Windows Keyring / environnement (0 appel réseau).
pub fn probe_poof_status() -> Value {
    let poof = POOF_KEY.resolve();
    poof_probe(poof.as_ref().map(|(key, source)| (key.as_str(), *source)))
}

type SlotInput<'a> = (&'static SecretSlot, Option<&'a str>);

/// Entrées Keyring du fournisseur, avec la valeur proposée pour chacune.
fn config_slots(req: &CreativeCloudConfigRequest) -> Result<Vec<SlotInput<'_>>, String> {
    let api_key = req.api_key.as_deref();
    match req.provider.as_deref().map(str::trim) {
        None => Ok(Vec::new()),
        Some("poof") => Ok(vec![(&POOF_KEY, api_key)]),
        Some("cloudinary") => Ok(vec![
            (&ephemeral_media::CLOUDINARY_NAME, req.cloud_name.as_deref()),
            (&ephemeral_media::CLOUDINARY_KEY, api_key),
            (
                &ephemeral_media::CLOUDINARY_SECRET,
                req.api_secret.as_deref(),
            ),
        ]),
        Some("imagekit") => Ok(vec![
            (&ephemeral_media::IMAGEKIT_KEY, req.private_key.as_deref()),
            (
                &ephemeral_media::IMAGEKIT_ENDPOINT,
                req.url_endpoint.as_deref(),
            ),
        ]),
        Some("cloudflare") => Err(
            "Cloudflare réutilise les clés enregistrées dans Légendes → Clés Cloud 0 €.".to_owned(),
        ),
        Some(_) => Err("Fournisseur inconnu (attendu : poof, cloudinary ou imagekit).".to_owned()),
    }
}

/// Contrôle toute la demande sans rien écrire. Rend `true` si une clé doit être modifiée.
pub fn check_config_request(req: &CreativeCloudConfigRequest) -> Result<bool, String> {
    let given = [
        &req.api_key,
        &req.cloud_name,
        &req.api_secret,
        &req.private_key,
        &req.url_endpoint,
    ]
    .into_iter()
    .flatten()
    .count();
    if req.provider.is_none() && (given > 0 || req.delete) {
        return Err("Précisez le fournisseur : poof, cloudinary ou imagekit.".to_owned());
    }
    let slots = config_slots(req)?;
    if given > 0 && req.delete {
        return Err("Choisissez : enregistrer une clé ou la supprimer.".to_owned());
    }
    if slots.iter().filter(|(_, value)| value.is_some()).count() != given {
        return Err("Un des champs ne concerne pas ce fournisseur.".to_owned());
    }
    for (slot, value) in &slots {
        value.map(slot.validate).transpose()?;
    }
    Ok(given > 0 || req.delete)
}

/// Enregistre ou supprime les clés d'un fournisseur, puis rend l'état masqué. Sans argument : état seul.
pub fn cloud_config(req: &CreativeCloudConfigRequest) -> Result<Value, String> {
    if check_config_request(req)? {
        for (slot, value) in config_slots(req)? {
            match value {
                Some(value) => slot.save(value)?,
                None if req.delete => slot.delete()?,
                None => {}
            }
        }
    }
    let now = now_epoch_sec();
    let paths = CreativePaths::desktop()?;
    let quota = paths.quota();
    let poof = POOF_KEY.resolve();
    let shared = probe_providers(None, now);
    let mut providers = vec![poof_probe(
        poof.as_ref().map(|(key, source)| (key.as_str(), *source)),
    )];
    providers.push(ephemeral_media::probe_cloudinary_status());
    providers.push(ephemeral_media::probe_imagekit_status());
    // Clés partagées avec les légendes et Voice Studio : lues ici, jamais recopiées.
    for (id, label) in [("cloudflare", "Cloudflare"), ("gemini", "Gemini")] {
        if let Some(probe) = shared.iter().find(|probe| probe.id == id) {
            providers.push(json!({
                "id": id,
                "label": label,
                "configured": probe.configured,
                "source": probe.source,
                "maskedHint": probe.masked_hint,
            }));
        }
    }
    Ok(json!({
        "ok": true,
        "providers": providers,
        "quotas": {
            "cfNeuronsRemainingForImages": paths.remaining_neurons(now),
            "cfFluxNeuronsUsedToday": round2(quota.flux_neurons_used(now)),
            "cfSttNeuronsUsedToday": round2(paths.stt_neurons(now)),
            "cfImageMaxNeurons": CF_IMAGE_MAX_COMBINED,
            "cfSttReservedNeurons": CF_STT_RESERVED_NEURONS,
            "poofCutoutsUsedThisMonth": quota.poof_used(now),
            "poofMonthlyLimit": POOF_MONTHLY_LIMIT,
            "cloudinaryTxRemaining": quota.cloudinary_tx_remaining(now),
            "cloudinarySafeTxLimit": CLOUDINARY_SAFE_TX_LIMIT,
            "imagekitUnitsRemaining": quota.imagekit_units_remaining(now),
            "imagekitSafeUnitsLimit": IMAGEKIT_SAFE_UNITS_LIMIT,
        },
    }))
}
