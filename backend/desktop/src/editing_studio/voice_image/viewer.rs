//! Regard indépendant gratuit : Gemini décrit les vignettes, puis juge l'accord avec la phrase.
//!
//! Même accord préalable et mêmes quotas que les missions de visionnage. Aucun modèle payant.

use std::collections::HashMap;
use std::io::Cursor;

use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use image::{DynamicImage, ImageFormat};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::observation::{FitVerdict, Observation, SeenTile};
use super::sheet::BlindTile;
use crate::editing_studio::ScriptVisualDocument;
use crate::vision_missions::engine_gemini::generate_free_json;
use crate::vision_missions::policy::VisionPolicy;
use crate::vision_missions::quota::VisionQuotaState;

const TILES_PER_CALL: usize = 10;
const VERDICTS_PER_CALL: usize = 40;

const DESCRIBE: &str = "Tu vois des images fixes, chacune précédée de son code ; une image contient jusqu'à quatre moments d'un même plan, dans l'ordre de lecture : décris tout ce qui est visible dans l'un ou l'autre. Décris seulement ce qui est visible, en français, sans deviner le sujet de la vidéo. Réponds par un tableau JSON, un objet par image : {\"code\":\"V001\",\"objects\":[\"objets, personnes, animaux, lieux reconnus\"],\"action\":\"ce qui se passe, ou vide\",\"logos\":[\"marques dont le logo ou l'interface est dessiné, pas seulement écrites\"],\"text\":[\"textes lisibles, recopiés\"]}. Une image noire ou vide : objects=[\"image vide\"].";

const JUDGE: &str = "Pour chaque entrée, `voice` est une phrase dite dans une vidéo et `seen` est ce qui était à l'écran à ce moment. L'image illustre-t-elle la phrase ? `yes` : elle montre la chose, l'action, la marque ou le chiffre dont on parle. `partial` : le thème est bon mais pas l'idée précise. `no` : elle parle d'autre chose. Réponds par un tableau JSON : {\"code\":\"…\",\"fits\":\"yes|partial|no\",\"why\":\"raison courte en français\"}.";

#[derive(Deserialize)]
struct JudgedTile {
    code: String,
    #[serde(flatten)]
    verdict: FitVerdict,
}

fn parse_array<T: DeserializeOwned>(raw: &str) -> Result<Vec<T>, String> {
    serde_json::from_str(raw).map_err(|e| format!("Réponse du regard illisible : {e}"))
}

fn jpeg_part(tile: &BlindTile) -> Result<Value, String> {
    let mut bytes = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(tile.image.clone())
        .to_rgb8()
        .write_to(&mut bytes, ImageFormat::Jpeg)
        .map_err(|e| format!("Vignette {} impossible à encoder : {e}", tile.code))?;
    Ok(json!({ "inlineData": { "mimeType": "image/jpeg", "data": BASE64.encode(bytes.into_inner()) } }))
}

/// Décrit toutes les vignettes. Les phrases ne sont pas envoyées à cette étape.
pub fn describe(
    tiles: &[BlindTile],
    policy: &VisionPolicy,
    quota: &mut VisionQuotaState,
) -> Result<(Vec<SeenTile>, String), String> {
    let mut seen = Vec::with_capacity(tiles.len());
    let mut model = String::new();
    for batch in tiles.chunks(TILES_PER_CALL) {
        let mut parts = vec![json!({ "text": DESCRIBE })];
        for tile in batch {
            parts.push(json!({ "text": tile.code }));
            parts.push(jpeg_part(tile)?);
        }
        let (raw, used) = generate_free_json(parts, policy, quota).map_err(|e| e.message)?;
        seen.extend(parse_array::<SeenTile>(&raw)?);
        model = used;
    }
    Ok((seen, model))
}

/// Ajoute l'avis « l'image illustre la phrase » aux descriptions déjà figées.
pub fn judge(
    document: &ScriptVisualDocument,
    observations: &mut [Observation],
    policy: &VisionPolicy,
    quota: &mut VisionQuotaState,
) -> Result<(), String> {
    let voices: HashMap<&str, &str> = document
        .passages
        .iter()
        .map(|passage| (passage.passage_id.as_str(), passage.text.as_str()))
        .collect();
    for batch in observations.chunks_mut(VERDICTS_PER_CALL) {
        let entries: Vec<Value> = batch
            .iter()
            .map(|observation| {
                json!({
                    "code": observation.seen.code,
                    "voice": voices.get(observation.passage_id.as_str()),
                    "seen": observation.seen,
                })
            })
            .collect();
        let parts = vec![json!({ "text": JUDGE }), json!({ "text": Value::Array(entries).to_string() })];
        let (raw, _) = generate_free_json(parts, policy, quota).map_err(|e| e.message)?;
        let mut verdicts: HashMap<String, FitVerdict> = parse_array::<JudgedTile>(&raw)?
            .into_iter()
            .map(|judged| (judged.code, judged.verdict))
            .collect();
        for observation in batch {
            let verdict = verdicts
                .remove(&observation.seen.code)
                .filter(|verdict| matches!(verdict.fits.as_str(), "yes" | "partial" | "no"))
                .ok_or_else(|| format!("Avis manquant pour la vignette {}.", observation.seen.code))?;
            observation.verdict = Some(verdict);
        }
    }
    Ok(())
}
