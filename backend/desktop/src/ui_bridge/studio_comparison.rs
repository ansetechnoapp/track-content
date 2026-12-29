use base64::Engine as _;
use serde_json::{Value, json};

use crate::services::context_share::{ComparisonExampleTarget, ComparisonShareReceipt, share_comparison_bundle_sync};
use crate::editing_studio::{
    CompositionAsset, Composition, ReferenceMediaCandidate, ReferenceMediaOrigin,
    StudioStore, import_reference_file, scan_reference_catalog,
};
use std::path::Path;

fn candidate_json(candidate: &ReferenceMediaCandidate) -> Value {
    json!({
        "id": candidate.id,
        "label": candidate.label,
        "path": candidate.path.to_string_lossy(),
        "sha256": candidate.sha256,
        "durationUs": candidate.duration_us,
        "width": candidate.width,
        "height": candidate.height,
        "fpsNum": candidate.fps_num,
        "fpsDen": candidate.fps_den,
        "origin": match candidate.origin {
            ReferenceMediaOrigin::ProjectReferencesFolder => "project_references",
            ReferenceMediaOrigin::CompositionAssets => "composition_assets",
        },
    })
}

fn composition_assets(project_id: &str, composition_id: Option<&str>) -> Result<(Vec<CompositionAsset>, Option<Composition>), String> {
    let store = StudioStore::open()?;
    let compositions = store.list_compositions(project_id)?;
    let composition = if let Some(id) = composition_id {
        compositions.iter().find(|item| item.composition_id == id).cloned()
    } else {
        compositions.first().cloned()
    };
    let assets = composition
        .as_ref()
        .map(|item| item.assets.clone())
        .unwrap_or_default();
    Ok((assets, composition))
}

fn build_catalog_entries(
    project_id: &str,
    assets: &[crate::editing_studio::CompositionAsset],
) -> Result<(Vec<Value>, Vec<String>), String> {
    let local_candidates = scan_reference_catalog(project_id, assets)?;
    let mut all_candidates: Vec<Value> = Vec::new();
    let mut top3_reference_ids: Vec<String> = Vec::new();

    if let Ok(radar) = crate::creators_radar::store::CreatorsRadarStore::open() {
        let project_channel_id = crate::workspace_hub::store::WorkspaceHubStore::open()
            .ok()
            .and_then(|hub| hub.bootstrap_summary().ok())
            .and_then(|summary| {
                summary
                    .project_channel_map
                    .get(project_id)
                    .map(|binding| binding.channel_id.clone())
            });
        let channel_id = project_channel_id
            .or_else(|| radar.active_context_pub(None).ok().map(|ctx| ctx.channel_id));
        if let Some(channel_id) = channel_id {
            let prefer_faceless =
                crate::creators_radar::resolve_prefer_faceless_for_channel(Some(&channel_id));
            if let Ok(pack) = crate::creators_radar::select_niche_reference_pack_with_options(
                &radar,
                &channel_id,
                6,
                90,
                240,
                prefer_faceless,
            ) {
                for (idx, video) in pack.videos.iter().enumerate() {
                    let id = format!("yt:{}", video.youtube_video_id);
                    let recommended_rank = if idx < 3 {
                        top3_reference_ids.push(id.clone());
                        Some((idx + 1) as u32)
                    } else {
                        None
                    };
                    all_candidates.push(json!({
                        "id": id,
                        "origin": "niche_youtube_references",
                        "sourceType": "youtube",
                        "label": format!("{} — {}", video.creator_title, video.title),
                        "path": video.video_url,
                        "youtubeVideoId": video.youtube_video_id,
                        "embedUrl": video.embed_url,
                        "thumbnailUrl": video.thumbnail_url,
                        "creatorTitle": video.creator_title,
                        "referenceTier": video.reference_tier,
                        "outlierRatio": video.outlier_ratio,
                        "publishedAtMs": video.published_at_ms,
                        "recommendedRank": recommended_rank,
                        "durationUs": if video.duration_sec > 0 {
                            i64::from(video.duration_sec) * 1_000_000
                        } else {
                            600_000_000
                        },
                        "width": 1920,
                        "height": 1080,
                        "fpsNum": 30,
                        "fpsDen": 1,
                    }));
                }
            }
        }
    }

    for item in &local_candidates {
        let mut obj = candidate_json(item);
        if let Some(map) = obj.as_object_mut() {
            map.entry("sourceType".to_owned()).or_insert_with(|| json!("local"));
        }
        all_candidates.push(obj);
    }

    Ok((all_candidates, top3_reference_ids))
}

pub fn handle_comparison_catalog(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = params
        .get("compositionId")
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty());
    let (assets, _) = composition_assets(project_id, composition_id)
        .map_err(|message| ("comparison.catalog", message))?;
    let (all_candidates, top3_reference_ids) = build_catalog_entries(project_id, &assets)
        .map_err(|message| ("comparison.catalog", message))?;

    Ok(json!({
        "candidates": all_candidates,
        "top3ReferenceIds": top3_reference_ids,
    }))
}

pub fn handle_comparison_pick_import(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let slot_number = params
        .get("slotNumber")
        .and_then(Value::as_u64)
        .and_then(|value| usize::try_from(value).ok())
        .filter(|value| (1..=4).contains(value))
        .ok_or(("comparison.pick_import", "Le numéro de lecteur exemple doit être compris entre 1 et 4.".into()))?;
    let selected = rfd::FileDialog::new()
        .set_title("Importer une vidéo exemple")
        .add_filter("Vidéos prises en charge", &["mp4", "mov", "mkv", "webm", "avi", "m4v"])
        .pick_file()
        .ok_or(("comparison.pick_import", "Import annulé.".into()))?;
    let (slot_index, candidate) = import_reference_file(project_id, slot_number - 1, &selected)
        .map_err(|message| ("comparison.pick_import", message))?;
    let composition_id = params.get("compositionId").and_then(Value::as_str);
    let (assets, _) = composition_assets(project_id, composition_id)
        .map_err(|message| ("comparison.pick_import", message))?;
    let (all_candidates, top3_reference_ids) = build_catalog_entries(project_id, &assets)
        .map_err(|message| ("comparison.pick_import", message))?;
    Ok(json!({
        "slotNumber": slot_index + 1,
        "candidate": candidate_json(&candidate),
        "candidates": all_candidates,
        "top3ReferenceIds": top3_reference_ids,
    }))
}

fn decode_montage_png(params: &Value) -> Result<Vec<u8>, String> {
    let encoded = params
        .get("montageFramePngBase64")
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| "L’aperçu Montage PNG est manquant.".to_owned())?;
    let encoded = encoded
        .trim()
        .strip_prefix("data:image/png;base64,")
        .unwrap_or(encoded);
    let png = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .map_err(|error| format!("Le PNG du montage est invalide : {error}"))?;
    if !png.starts_with(&[0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]) {
        return Err("Le montage capturé n’est pas un PNG valide.".into());
    }
    Ok(png)
}

fn parse_share_example(value: &Value) -> Result<ComparisonExampleTarget, String> {
    let slot_number = value
        .get("slotNumber")
        .and_then(Value::as_u64)
        .and_then(|number| usize::try_from(number).ok())
        .filter(|number| (1..=4).contains(number))
        .ok_or_else(|| "Le numéro de lecteur exemple doit être compris entre 1 et 4.".to_owned())?;
    let path = value
        .get("path")
        .and_then(Value::as_str)
        .filter(|path| !path.trim().is_empty())
        .ok_or_else(|| "Le chemin de la vidéo exemple est manquant.".to_owned())?;
    let sha256 = value
        .get("sha256")
        .and_then(Value::as_str)
        .filter(|hash| !hash.trim().is_empty())
        .ok_or_else(|| "L’empreinte de la vidéo exemple est manquante.".to_owned())?;
    let loop_range_us = match (
        value.get("loopInUs").and_then(Value::as_i64),
        value.get("loopOutUs").and_then(Value::as_i64),
    ) {
        (Some(start), Some(end)) if end > start => Some((start, end)),
        _ => None,
    };
    Ok(ComparisonExampleTarget {
        slot_number,
        label: value.get("label").and_then(Value::as_str).unwrap_or("Exemple").to_owned(),
        path: Path::new(path).to_path_buf(),
        sha256: sha256.to_owned(),
        timestamp_us: value.get("timestampUs").and_then(Value::as_i64).unwrap_or(0).max(0),
        duration_us: value.get("durationUs").and_then(Value::as_i64).unwrap_or(0).max(0),
        width: value.get("width").and_then(Value::as_u64).unwrap_or(0) as u32,
        height: value.get("height").and_then(Value::as_u64).unwrap_or(0) as u32,
        fps_num: value.get("fpsNum").and_then(Value::as_u64).unwrap_or(30) as u32,
        fps_den: value.get("fpsDen").and_then(Value::as_u64).unwrap_or(1) as u32,
        loop_range_us,
    })
}

pub fn handle_comparison_share(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let montage_png = decode_montage_png(params)
        .map_err(|message| ("comparison.share", message))?;
    let composition_id = params.get("compositionId").and_then(Value::as_str);
    let (_, composition) = composition_assets(project_id, composition_id)
        .map_err(|message| ("comparison.share", message))?;
    let composition = composition
        .ok_or(("comparison.share", "Aucune composition active ne permet de partager cette comparaison.".into()))?;
    let examples = params
        .get("examples")
        .and_then(Value::as_array)
        .ok_or(("comparison.share", "La liste des vidéos exemples est manquante.".into()))?;
    if examples.is_empty() || examples.len() > 4 {
        return Err(("comparison.share", "Sélectionne entre une et quatre vidéos exemples.".into()));
    }
    let targets = examples
        .iter()
        .map(parse_share_example)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|message| ("comparison.share", message))?;
    let project_title = params
        .get("projectTitle")
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty())
        .unwrap_or("Montage");
    let playhead_us = params.get("playheadUs").and_then(Value::as_i64).unwrap_or(0).max(0);
    let receipt: ComparisonShareReceipt =
        share_comparison_bundle_sync(project_title, &composition, playhead_us, montage_png, &targets)
            .map_err(|message| ("comparison.share", message))?;
    Ok(json!({
        "folder": receipt.folder,
        "manifestPath": receipt.manifest_path,
        "summaryPath": receipt.summary_path,
        "clipboardText": receipt.clipboard_text,
        "targetLabel": receipt.target_label,
        "extraFramePaths": receipt.extra_frame_paths.iter().map(|(label, path)| json!({
            "label": label,
            "path": path,
        })).collect::<Vec<_>>(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_missing_montage_png() {
        let error = decode_montage_png(&json!({})).unwrap_err();
        assert!(error.contains("manquant"));
    }

    #[test]
    fn validates_example_slot_bounds() {
        let error = parse_share_example(&json!({
            "slotNumber": 5,
            "path": "C:\\video.mp4",
            "sha256": "abc",
        }))
        .unwrap_err();
        assert!(error.contains("1 et 4"));
    }

    #[test]
    fn serializes_reference_candidate_origin() {
        let candidate = ReferenceMediaCandidate {
            id: "reference:abc".into(),
            label: "Exemple".into(),
            path: Path::new("C:\\video.mp4").to_path_buf(),
            sha256: "abc".into(),
            duration_us: 1_000_000,
            width: 1920,
            height: 1080,
            fps_num: 30,
            fps_den: 1,
            origin: ReferenceMediaOrigin::ProjectReferencesFolder,
        };
        assert_eq!(candidate_json(&candidate)["origin"], "project_references");
    }

    #[test]
    fn comparison_catalog_includes_niche_youtube_references_without_local_download() {
        let project_id = crate::workspace_hub::store::WorkspaceHubStore::open()
            .ok()
            .and_then(|hub| hub.bootstrap_summary().ok())
            .and_then(|summary| summary.project_channel_map.keys().next().cloned());
        let Some(project_id) = project_id else {
            return;
        };
        let (all_candidates, top3_reference_ids) =
            build_catalog_entries(&project_id, &[])
                .expect("catalog should build without local downloads");
        assert!(top3_reference_ids.len() <= 3);
        for candidate in &all_candidates {
            if candidate.get("origin").and_then(Value::as_str) == Some("niche_youtube_references") {
                assert_eq!(candidate.get("sourceType").and_then(Value::as_str), Some("youtube"));
                assert!(candidate.get("embedUrl").and_then(Value::as_str).is_some());
                assert!(candidate.get("youtubeVideoId").and_then(Value::as_str).is_some());
            }
        }
    }
}
