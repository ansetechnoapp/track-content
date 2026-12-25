//! Verrou 0 € des images et compteur local des quotas créatifs
//! (Cloudflare Flux, Poof, Cloudinary, ImageKit).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::editing_studio::asset_vault::manifest::write_json_atomic;
use crate::editing_studio::cloud_stt::quota::utc_day;

pub const FREE_CF_FLUX_MODEL: &str = "@cf/black-forest-labs/flux-1-schnell";
pub const CF_DAILY_NEURONS_BUDGET: f64 = 10_000.0;
pub const CF_STT_RESERVED_NEURONS: f64 = 3_000.0;
pub const CF_IMAGE_MAX_COMBINED: f64 = CF_DAILY_NEURONS_BUDGET - CF_STT_RESERVED_NEURONS;
const CF_STT_NEURONS_PER_MINUTE: f64 = 46.63;

pub const POOF_MONTHLY_LIMIT: u32 = 100;
/// Bascule préventive : les derniers crédits du mois ne sont jamais consommés.
pub const POOF_SAFE_LIMIT: u32 = 95;

/// 25 crédits Cloudinary = 25 000 transformations, sur 30 jours glissants.
pub const CLOUDINARY_MONTHLY_TX_BUDGET: u32 = 25_000;
pub const CLOUDINARY_SAFE_TX_LIMIT: u32 = 22_000;
const CLOUDINARY_WINDOW_SEC: i64 = 30 * 86_400;

pub const IMAGEKIT_MONTHLY_UNITS_LIMIT: u32 = 650;
pub const IMAGEKIT_SAFE_UNITS_LIMIT: u32 = 620;

/// Listes blanches : transformation et coût exact pour une image.
const CLOUDINARY_TRANSFORMS: [(&str, u32); 3] = [
    ("e_background_removal", 75),
    ("e_enhance", 100),
    ("e_gen_background_replace", 230),
];
const IMAGEKIT_TRANSFORMS: [(&str, u32); 3] =
    [("e-upscale", 5), ("e-retouch", 5), ("e-bgremove", 10)];

fn whitelisted_cost(provider: &str, list: &[(&str, u32)], transform: &str) -> Result<u32, String> {
    list.iter()
        .find(|(name, _)| *name == transform)
        .map(|(_, cost)| *cost)
        .ok_or_else(|| {
            let allowed: Vec<&str> = list.iter().map(|(name, _)| *name).collect();
            format!(
                "BILLING_REQUIRED_BLOCKED: Transformation {provider} '{transform}' non autorisée en mode 0 €. Autorisées : {}.",
                allowed.join(", ")
            )
        })
}

/// Coût en transformations. Seul le remplacement de fond accepte un argument : `:prompt_<encodé>`.
pub fn assert_allowed_cloudinary_transform(transform: &str) -> Result<u32, String> {
    let name = match transform.split_once(":prompt_") {
        Some((name @ "e_gen_background_replace", prompt))
            if !prompt.is_empty()
                && prompt
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-._~%".contains(&b)) =>
        {
            name
        }
        _ => transform,
    };
    whitelisted_cost("Cloudinary", &CLOUDINARY_TRANSFORMS, name)
}

/// Coût en Extension Units. `e-removedotbg` (130 unités par image) est toujours refusé.
pub fn assert_allowed_imagekit_transform(transform: &str) -> Result<u32, String> {
    whitelisted_cost("ImageKit", &IMAGEKIT_TRANSFORMS, transform)
}

pub fn assert_free_cf_image_model(model: &str) -> Result<(), String> {
    if model == FREE_CF_FLUX_MODEL {
        Ok(())
    } else {
        Err(format!(
            "BILLING_REQUIRED_BLOCKED: Modèle image '{model}' non autorisé en mode 0 € gratuit. Seul {FREE_CF_FLUX_MODEL} est autorisé."
        ))
    }
}

pub(super) fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

/// Tarif Cloudflare : 4,80 Neurons par tuile de 512×512 et 9,60 par étape.
pub fn estimate_flux_neurons(width: u32, height: u32, steps: u32) -> f64 {
    let tiles = f64::from(width.div_ceil(512)) * f64::from(height.div_ceil(512));
    round2(tiles * 4.80 + f64::from(steps) * 9.60)
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
struct CloudinaryTxEvent {
    at: i64,
    tx: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
struct CreativeUsage {
    utc_day: String,
    cf_flux_neurons_used: f64,
    cf_flux_images_count: u32,
    utc_month: String,
    poof_cutouts_used: u32,
    imagekit_units_used: u32,
    cloudinary_events: Vec<CloudinaryTxEvent>,
}

impl CreativeUsage {
    fn rolled_to(mut self, now: i64) -> Self {
        let today = utc_day(now);
        let month = today[..7].to_owned();
        if self.utc_day != today {
            self.utc_day = today;
            self.cf_flux_neurons_used = 0.0;
            self.cf_flux_images_count = 0;
        }
        if self.utc_month != month {
            self.utc_month = month;
            self.poof_cutouts_used = 0;
            self.imagekit_units_used = 0;
        }
        self.cloudinary_events
            .retain(|event| event.at > now - CLOUDINARY_WINDOW_SEC);
        self
    }
}

/// Compteur local. Il ne voit que les appels de ce logiciel : les fournisseurs gardent l'autorité.
pub struct CreativeQuotaStore {
    path: PathBuf,
    usage: CreativeUsage,
}

impl CreativeQuotaStore {
    pub fn load_from(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let usage = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self { path, usage }
    }

    pub fn poof_used(&self, now: i64) -> u32 {
        self.usage.clone().rolled_to(now).poof_cutouts_used
    }

    pub fn flux_neurons_used(&self, now: i64) -> f64 {
        self.usage.clone().rolled_to(now).cf_flux_neurons_used
    }

    pub fn remaining_neurons_for_images(&self, stt_used_today: f64, now: i64) -> f64 {
        round2((CF_IMAGE_MAX_COMBINED - stt_used_today - self.flux_neurons_used(now)).max(0.0))
    }

    pub fn check_poof(&self, now: i64) -> Result<(), String> {
        let used = self.poof_used(now);
        if used < POOF_SAFE_LIMIT {
            return Ok(());
        }
        Err(format!(
            "Quota mensuel Poof atteint ({used}/{POOF_MONTHLY_LIMIT}, arrêt préventif à {POOF_SAFE_LIMIT})."
        ))
    }

    pub fn record_poof(&mut self, now: i64) -> Result<(), String> {
        self.update(now, |usage| usage.poof_cutouts_used += 1)
    }

    pub fn record_flux(&mut self, neurons: f64, now: i64) -> Result<(), String> {
        self.update(now, |usage| {
            usage.cf_flux_neurons_used += neurons;
            usage.cf_flux_images_count += 1;
        })
    }

    pub fn cloudinary_tx_used(&self, now: i64) -> u32 {
        let usage = self.usage.clone().rolled_to(now);
        usage
            .cloudinary_events
            .iter()
            .fold(0, |total, event| total.saturating_add(event.tx))
    }

    /// Solde avant l'arrêt préventif, sur 30 jours glissants.
    pub fn cloudinary_tx_remaining(&self, now: i64) -> u32 {
        CLOUDINARY_SAFE_TX_LIMIT.saturating_sub(self.cloudinary_tx_used(now))
    }

    pub fn check_cloudinary(&self, cost: u32, now: i64) -> Result<(), String> {
        if cost <= self.cloudinary_tx_remaining(now) {
            return Ok(());
        }
        Err(format!(
            "Quota Cloudinary sur 30 jours atteint ({}/{CLOUDINARY_MONTHLY_TX_BUDGET} transformations, arrêt préventif à {CLOUDINARY_SAFE_TX_LIMIT}).",
            self.cloudinary_tx_used(now)
        ))
    }

    pub fn record_cloudinary(&mut self, tx: u32, now: i64) -> Result<(), String> {
        self.update(now, |usage| {
            usage
                .cloudinary_events
                .push(CloudinaryTxEvent { at: now, tx });
        })
    }

    pub fn imagekit_units_used(&self, now: i64) -> u32 {
        self.usage.clone().rolled_to(now).imagekit_units_used
    }

    /// Solde du mois UTC avant l'arrêt préventif.
    pub fn imagekit_units_remaining(&self, now: i64) -> u32 {
        IMAGEKIT_SAFE_UNITS_LIMIT.saturating_sub(self.imagekit_units_used(now))
    }

    pub fn check_imagekit(&self, cost: u32, now: i64) -> Result<(), String> {
        if cost <= self.imagekit_units_remaining(now) {
            return Ok(());
        }
        Err(format!(
            "Quota mensuel ImageKit atteint ({}/{IMAGEKIT_MONTHLY_UNITS_LIMIT} unités, arrêt préventif à {IMAGEKIT_SAFE_UNITS_LIMIT}).",
            self.imagekit_units_used(now)
        ))
    }

    pub fn record_imagekit(&mut self, units: u32, now: i64) -> Result<(), String> {
        self.update(now, |usage| usage.imagekit_units_used += units)
    }

    fn update(&mut self, now: i64, change: impl FnOnce(&mut CreativeUsage)) -> Result<(), String> {
        let mut usage = Self::load_from(&self.path).usage.rolled_to(now);
        change(&mut usage);
        write_json_atomic(&self.path, &usage)?;
        self.usage = usage;
        Ok(())
    }
}

/// Neurons déjà consommés aujourd'hui par la transcription, lus sans jamais écrire son fichier.
pub fn read_stt_neurons_used_today(stt_quota_path: &Path, now_epoch_sec: i64) -> f64 {
    let state: Value = std::fs::read(stt_quota_path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    if state["utcDay"].as_str() != Some(utc_day(now_epoch_sec).as_str()) {
        return 0.0;
    }
    let seconds = state["cloudflare"]["audioSeconds"].as_f64().unwrap_or(0.0);
    seconds.max(0.0) / 60.0 * CF_STT_NEURONS_PER_MINUTE
}

/// Emplacements sous `<desktop_data>/editing-studio`.
pub struct CreativePaths {
    pub(super) root: PathBuf,
}

impl CreativePaths {
    pub fn desktop() -> Result<Self, String> {
        Ok(Self::at(
            crate::desktop_data::root()?.join("editing-studio"),
        ))
    }

    pub fn at(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn quota(&self) -> CreativeQuotaStore {
        CreativeQuotaStore::load_from(self.root.join("frame-studio-creative-quotas.json"))
    }

    pub(super) fn stt_neurons(&self, now: i64) -> f64 {
        read_stt_neurons_used_today(&self.root.join("cloud-stt-quotas.json"), now)
    }

    pub fn remaining_neurons(&self, now: i64) -> f64 {
        self.quota()
            .remaining_neurons_for_images(self.stt_neurons(now), now)
    }
}
