//! Restauration, retouche et remplacement de fond IA (`frame-studio enhance`), par les moteurs
//! éphémères de [`super::ephemeral_media`].

use serde::Deserialize;
use serde_json::{Value, json};

use super::cloud_http::HttpTransport;
use super::creative_cloud::insert_generated_background;
use super::ephemeral_media::{EngineStep, EphemeralEngines, EphemeralProvider, step};
use super::{FrameCanvasDocument, FrameLayer, FrameLayerKind, store};

/// Remplacement de fond : ponctuation de syntaxe retirée, puis encodage RFC 3986.
pub fn cloudinary_bg_replace_transform(prompt: &str) -> Result<String, String> {
    let kept: String = prompt
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || "-_.'".contains(c) {
                c
            } else {
                ' '
            }
        })
        .collect();
    let clean = kept.split_whitespace().collect::<Vec<_>>().join(" ");
    if !(3..=240).contains(&clean.chars().count()) {
        return Err("La description du fond doit contenir entre 3 et 240 caractères.".to_owned());
    }
    let encoded: String = clean
        .bytes()
        .map(|b| match b {
            b if b.is_ascii_alphanumeric() || b"-._~".contains(&b) => char::from(b).to_string(),
            b => format!("%{b:02X}"),
        })
        .collect();
    Ok(format!("e_gen_background_replace:prompt_{encoded}"))
}

fn default_enhance_mode() -> String {
    "auto_upscale".to_owned()
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnhanceFrameRequest {
    pub doc_id: String,
    #[serde(default = "default_enhance_mode")]
    pub mode: String,
    #[serde(default)]
    pub target_layer_id: Option<String>,
    #[serde(default)]
    pub prompt: Option<String>,
    #[serde(default)]
    pub dry_run: bool,
}

fn enhance_steps(req: &EnhanceFrameRequest) -> Result<Vec<EngineStep>, String> {
    use EphemeralProvider::{Cloudinary, ImageKit};
    let prompt = req
        .prompt
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty());
    if prompt.is_some() && req.mode != "cloudinary_bg_replace" {
        return Err("La description ne sert qu'au mode cloudinary_bg_replace.".to_owned());
    }
    Ok(match req.mode.as_str() {
        "auto_upscale" => vec![step(ImageKit, "e-upscale"), step(Cloudinary, "e_enhance")],
        "imagekit_upscale" => vec![step(ImageKit, "e-upscale")],
        "imagekit_retouch" => vec![step(ImageKit, "e-retouch")],
        "cloudinary_enhance" => vec![step(Cloudinary, "e_enhance")],
        "cloudinary_bg_replace" => {
            vec![step(
                Cloudinary,
                &cloudinary_bg_replace_transform(prompt.unwrap_or_default())?,
            )]
        }
        // Refusé par la liste blanche avec BILLING_REQUIRED_BLOCKED.
        mode if mode.contains("removedotbg") => vec![step(ImageKit, "e-removedotbg")],
        mode => return Err(format!("Mode enhance inconnu : {mode}.")),
    })
}

/// Calque à restaurer : celui demandé, sinon le fond (reconstruit d'abord, puis d'origine).
fn enhance_target<'d>(
    doc: &'d FrameCanvasDocument,
    requested: Option<&str>,
) -> Result<Option<&'d FrameLayer>, String> {
    let find = |id: &str| doc.layers.iter().find(|layer| layer.layer_id == id);
    let Some(id) = requested else {
        return Ok(["layer_bg_clean", "layer_base"]
            .into_iter()
            .filter_map(find)
            .find(|layer| layer.asset_path.is_some()));
    };
    let layer = find(id).ok_or_else(|| format!("Calque introuvable : {id}"))?;
    if layer.asset_path.is_none() {
        return Err(format!("Le calque {id} ne contient pas d'image."));
    }
    Ok(Some(layer))
}

/// Remplace l'image du calque, ou ajoute un calque image s'il n'existe pas.
pub fn apply_enhanced_image(
    doc: &mut FrameCanvasDocument,
    layer_id: Option<&str>,
    path: &str,
) -> String {
    let found = doc
        .layers
        .iter_mut()
        .find(|layer| Some(layer.layer_id.as_str()) == layer_id);
    if let Some(layer) = found {
        layer.asset_path = Some(path.to_owned());
        let id = layer.layer_id.clone();
        if id == "layer_bg_clean" {
            doc.clean_plate_path = Some(path.to_owned());
        }
        doc.touch_mutation(true);
        return id;
    }
    let id = insert_generated_background(doc, path, Some("Image restaurée (0 €)"));
    if let Some(layer) = doc.layers.iter_mut().find(|layer| layer.layer_id == id) {
        layer.kind = FrameLayerKind::ImageLayer;
    }
    id
}

/// Cœur testable : aucun appel au transport en `dry_run`.
pub fn enhance_frame_document_at(
    engines: &EphemeralEngines<'_>,
    req: &EnhanceFrameRequest,
) -> Result<Value, String> {
    let steps = enhance_steps(req)?;
    let doc = store::load_document(&req.doc_id)?;
    let requested = req
        .target_layer_id
        .as_deref()
        .filter(|id| !id.trim().is_empty());
    let target = enhance_target(&doc, requested)?;
    let layer_id = target.map(|layer| layer.layer_id.clone());
    let source = target
        .and_then(|layer| layer.asset_path.as_deref())
        .unwrap_or(&doc.source_frame_path);
    let bytes =
        std::fs::read(source).map_err(|error| format!("Image source illisible : {error}"))?;

    if req.dry_run {
        let mut planned: Option<(&EngineStep, u32, u32)> = None;
        let mut reasons = Vec::new();
        for step in &steps {
            match engines.check(step, &bytes) {
                Ok((cost, after)) if planned.is_none() || engines.configured(step) => {
                    planned = Some((step, cost, after));
                }
                Ok(_) => {}
                Err(error) => reasons.push(step.explain(error)),
            }
            if engines.configured(step) && planned.is_some() {
                break;
            }
        }
        let (step, cost, after) = planned.ok_or_else(|| reasons.join(" · "))?;
        let unit = match step.provider {
            EphemeralProvider::Cloudinary => "transformations",
            EphemeralProvider::ImageKit => "Extension Units",
        };
        return Ok(json!({
            "ok": true,
            "dryRun": true,
            "mode": req.mode,
            "providerPlanned": step.label().to_lowercase(),
            "providerConfigured": engines.configured(step),
            "estimatedCost": cost,
            "estimatedCostLabel": format!("{cost} {unit} {}", step.label()),
            "remainingQuotaAfter": after,
            "targetLayerId": layer_id,
        }));
    }

    let mut reasons = Vec::new();
    for step in &steps {
        let result = match engines.run(step, &bytes) {
            Ok(result) => result,
            Err(error) => {
                reasons.push(step.explain(error));
                continue;
            }
        };
        let (width, height) = image::load_from_memory(&result.png)
            .map(|picture| (picture.width(), picture.height()))
            .map_err(|error| step.explain(format!("image rendue illisible ({error})")))?;
        // Relu après l'appel : une retouche faite pendant le traitement n'est pas écrasée.
        let mut doc = store::load_document(&req.doc_id)?;
        let output = store::frame_doc_media_dir(&doc.project_id, &doc.doc_id)?.join(format!(
            "enhanced_{}_v{}.png",
            req.mode,
            doc.revision + 1
        ));
        std::fs::write(&output, &result.png)
            .map_err(|error| format!("Sauvegarde de l'image restaurée impossible : {error}"))?;
        let output = output.to_string_lossy().into_owned();
        let layer_id = apply_enhanced_image(&mut doc, layer_id.as_deref(), &output);
        store::save_document(&doc)?;
        return Ok(json!({
            "ok": true,
            "dryRun": false,
            "mode": req.mode,
            "providerUsed": step.label().to_lowercase(),
            "fallbackReason": (!reasons.is_empty()).then(|| reasons.join(" · ")),
            "outputPath": output,
            "width": width,
            "height": height,
            "layerId": layer_id,
            "cleanedRemote": result.cleaned_remote,
            "document": doc,
        }));
    }
    Err(reasons.join(" · "))
}

pub fn enhance_frame_document(req: &EnhanceFrameRequest) -> Result<Value, String> {
    let transport = HttpTransport::new()?;
    enhance_frame_document_at(&EphemeralEngines::desktop(&transport)?, req)
}
