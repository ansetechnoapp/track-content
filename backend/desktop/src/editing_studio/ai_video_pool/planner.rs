//! Planification déterministe des lots A-roll/B-roll IA (Étape 09 -> 10),
//! projection lecture seule `shot-list.v1.json` et ingestion L3 des reçus Google Drive Colab.
//!
//! Lot B : active le repli contrôlé `b_roll_insert -> taaft (text_to_video, 100/j, background_batch)`
//! quand les moteurs 720p+ I2V sont indisponibles/épuisés ou sans ancre, expose `needsUpscale`,
//! `recommendedUpscaler` (`upsampler`) et `dispatchStrategy`, tout en gardant intacts les plafonds
//! anti-100 %-IA (`<= 20 %`, hard-block `> 25 %`, max `8` clips).

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::editing_studio::script_visuals::{
    ScriptVisualDocument, ScriptVisualPassage, VisualBeatRole, VisualCandidateKind,
    VisualTargetMedium,
};
use crate::google_drive::scope::{sha256_file, write_bytes_atomic};

use super::provenance_store::{
    get_provenance, merge_upscale_provenance, upsert_provenance,
};
use super::quota::AiVideoQuotaStore;
use super::{
    AiVideoBeatSpec, AiVideoBeatState, AiVideoMode, AiVideoRegistry, AiVideoRole,
    CommercialStatus, EpisodeAiCaps, MediaProvenanceV1, OriginKind, WatermarkStatus,
};

fn default_dispatch_strategy() -> String {
    "on_demand".to_owned()
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PlannedAiVideoBeat {
    pub passage_id: String,
    pub start_us: i64,
    pub end_us: i64,
    pub duration_ms: i64,
    pub role: AiVideoRole,
    pub mode: AiVideoMode,
    pub state: AiVideoBeatState,
    pub recommended_provider: Option<String>,
    pub execution_lane: String,
    #[serde(default)]
    pub needs_upscale: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recommended_upscaler: Option<String>,
    #[serde(default = "default_dispatch_strategy")]
    pub dispatch_strategy: String,
    pub anchor_image_path: Option<String>,
    pub prompt: String,
    pub mute_ai_audio: bool,
    pub notes: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AiVideoBatchPlan {
    pub schema_version: u32,
    pub project_id: String,
    pub aspect_ratio: String,
    pub total_visual_duration_sec: f64,
    pub ai_video_duration_sec: f64,
    pub ai_video_share_pct: f64,
    pub cap_max_share_pct: u8,
    pub cap_max_clips: u8,
    pub within_monetization_caps: bool,
    pub violations: Vec<String>,
    pub beats: Vec<PlannedAiVideoBeat>,
}

fn infer_role(passage: &ScriptVisualPassage, spec: Option<&AiVideoBeatSpec>) -> AiVideoRole {
    if let Some(role) = spec.and_then(|s| s.role) {
        return role;
    }
    match passage.visual_role {
        VisualBeatRole::ARoll => AiVideoRole::ARollHero,
        _ => AiVideoRole::BRollInsert,
    }
}

fn is_ai_video_passage(passage: &ScriptVisualPassage, spec: Option<&AiVideoBeatSpec>) -> bool {
    spec.is_some()
        || passage.target_medium == VisualTargetMedium::AiVideoClip
        || passage.recommended_skill.contains("ai_video")
        || passage.visual_brief.to_ascii_lowercase().contains("[ai_video]")
        || matches!(passage.target_medium, VisualTargetMedium::VideoClip)
            && passage.visual_role == VisualBeatRole::FlowIllustration
}

fn is_low_res_480p(registry: &AiVideoRegistry, provider_id: &str) -> bool {
    registry
        .providers
        .iter()
        .find(|p| p.id == provider_id)
        .is_some_and(|p| p.max_resolution.eq_ignore_ascii_case("480p"))
}

/// Planifie les beats vidéo IA d'un épisode à partir du `ScriptVisualDocument` SSOT
/// et des specs compagnons, en calculant l'état de chaque beat sans jamais dupliquer de champ `status`.
pub fn plan_ai_video_batch(
    doc: &ScriptVisualDocument,
    specs: &BTreeMap<String, AiVideoBeatSpec>,
    transferred_passage_ids: &HashSet<String>,
    registry: &AiVideoRegistry,
    quota: &AiVideoQuotaStore,
    caps: &EpisodeAiCaps,
    aspect_ratio: &str,
    now_sec: i64,
) -> AiVideoBatchPlan {
    let mut total_us = 0i64;
    let mut ai_us = 0i64;
    let mut a_roll_count = 0usize;
    let mut b_roll_count = 0usize;
    let mut beats = Vec::new();

    for passage in &doc.passages {
        let dur = match (passage.start_us, passage.end_us) {
            (Some(s), Some(e)) if e > s => e - s,
            _ => 0,
        };
        total_us = total_us.saturating_add(dur);

        let spec = specs.get(&passage.passage_id);
        if !is_ai_video_passage(passage, spec) {
            continue;
        }
        ai_us = ai_us.saturating_add(dur);
        let role = infer_role(passage, spec);
        match role {
            AiVideoRole::ARollHero => a_roll_count += 1,
            AiVideoRole::BRollInsert => b_roll_count += 1,
        }

        let preferred = spec.and_then(|s| s.preferred_provider.as_deref());

        // Résout l'image ancre (First-Frame I2V) depuis les candidats du passage.
        let linked_candidates: Vec<_> = doc
            .placements
            .iter()
            .filter(|p| p.passage_ids.contains(&passage.passage_id))
            .filter_map(|p| doc.candidates.iter().find(|c| c.candidate_id == p.candidate_id))
            .collect();

        let anchor_image_path = spec
            .and_then(|s| s.start_frame_candidate_id.as_deref())
            .and_then(|cid| doc.candidates.iter().find(|c| c.candidate_id == cid))
            .or_else(|| {
                linked_candidates
                    .iter()
                    .copied()
                    .find(|c| c.kind == VisualCandidateKind::Image && !c.media_path.is_empty())
            })
            .map(|c| c.media_path.clone())
            .filter(|p| !p.trim().is_empty());

        let has_imported_video = linked_candidates
            .iter()
            .any(|c| c.kind == VisualCandidateKind::Video && !c.media_path.trim().is_empty());

        // Sélection du mode & fournisseur :
        // - `ARollHero` reste strictement `FirstFrameI2v` (sauf spec explicite), jamais dégradé en 480p.
        // - `BRollInsert` sans spec explicite privilégie d'abord un fournisseur I2V 720p+ ;
        //   si indisponible (ex. pause pointe Flow 15h-18h WAT + quotas 720p épuisés) OU sans image ancre
        //   alors que seul un I2V 480p reste, bascule proprement en `TextToVideo` (`taaft`, 100/j).
        let (mode, recommended_provider) = if let Some(s) = spec {
            let rec = quota.recommend_provider(
                registry,
                role,
                s.mode,
                aspect_ratio,
                preferred,
                now_sec,
            );
            (s.mode, rec)
        } else if role == AiVideoRole::ARollHero {
            let rec = quota.recommend_provider(
                registry,
                role,
                AiVideoMode::FirstFrameI2v,
                aspect_ratio,
                preferred,
                now_sec,
            );
            (AiVideoMode::FirstFrameI2v, rec)
        } else {
            let i2v_rec = quota.recommend_provider(
                registry,
                role,
                AiVideoMode::FirstFrameI2v,
                aspect_ratio,
                preferred,
                now_sec,
            );
            let i2v_is_720p_plus = i2v_rec
                .as_deref()
                .is_some_and(|id| !is_low_res_480p(registry, id));
            if i2v_is_720p_plus || (anchor_image_path.is_some() && i2v_rec.is_some()) {
                (AiVideoMode::FirstFrameI2v, i2v_rec)
            } else {
                let t2v_rec = quota.recommend_provider(
                    registry,
                    role,
                    AiVideoMode::TextToVideo,
                    aspect_ratio,
                    preferred,
                    now_sec,
                );
                if t2v_rec.is_some() {
                    (AiVideoMode::TextToVideo, t2v_rec)
                } else {
                    (AiVideoMode::FirstFrameI2v, i2v_rec)
                }
            }
        };

        let state = if transferred_passage_ids.contains(&passage.passage_id) {
            AiVideoBeatState::Transferred
        } else if has_imported_video {
            AiVideoBeatState::Imported
        } else if anchor_image_path.is_some() || mode == AiVideoMode::TextToVideo {
            AiVideoBeatState::AnchorReady
        } else {
            AiVideoBeatState::Planned
        };

        let provider_spec = recommended_provider
            .as_deref()
            .and_then(|id| registry.providers.iter().find(|p| p.id == id));
        let execution_lane = provider_spec
            .map(|p| p.execution_lane.clone())
            .unwrap_or_else(|| "none_available".to_owned());
        let needs_upscale =
            provider_spec.is_some_and(|p| p.max_resolution.eq_ignore_ascii_case("480p"));
        let recommended_upscaler = if needs_upscale {
            quota.recommend_upscaler(registry, now_sec)
        } else {
            None
        };
        let dispatch_strategy = match recommended_provider.as_deref() {
            Some("taaft" | "colab_gpu_notebook") => "background_batch".to_owned(),
            _ => "on_demand".to_owned(),
        };

        let prompt = spec
            .map(|s| s.motion_prompt.trim())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                if !passage.visual_brief.trim().is_empty() {
                    passage.visual_brief.trim()
                } else {
                    passage.text.trim()
                }
            })
            .chars()
            .take(1_000)
            .collect::<String>();

        let notes = if state == AiVideoBeatState::Planned && mode != AiVideoMode::TextToVideo {
            Some("Préparer d'abord l'image clé 16:9 dans Frame & Design (Previs 0 crédit) avant tir I2V.".to_owned())
        } else if recommended_provider.is_none() {
            Some("Aucun fournisseur commercial disponible à cette heure (vérifier pause Flow 15h-18h WAT ou replier sur FlowImage/MotionGraphic).".to_owned())
        } else if recommended_provider.as_deref() == Some("taaft") {
            Some(match recommended_upscaler.as_deref() {
                Some(up) => format!(
                    "Lot anticipé (file 18-20 min) : clip 480p TAAFT à rehausser via {up} (ou fond flouté/incrusté)."
                ),
                None => "Lot anticipé (file 18-20 min) : réserver ce clip 480p TAAFT aux fonds floutés ou écrans incrustés.".to_owned(),
            })
        } else if needs_upscale {
            Some(match recommended_upscaler.as_deref() {
                Some(up) => format!("Clip 480p : rehaussement 1080p recommandé via {up} pour plein écran."),
                None => "Clip 480p : privilégier incrustation/floutage si aucun crédit Upsampler disponible.".to_owned(),
            })
        } else {
            None
        };

        beats.push(PlannedAiVideoBeat {
            passage_id: passage.passage_id.clone(),
            start_us: passage.start_us.unwrap_or(0),
            end_us: passage.end_us.unwrap_or(0),
            duration_ms: dur / 1_000,
            role,
            mode,
            state,
            recommended_provider,
            execution_lane,
            needs_upscale,
            recommended_upscaler,
            dispatch_strategy,
            anchor_image_path,
            prompt,
            mute_ai_audio: caps.mute_ai_audio_by_default,
            notes,
        });
    }

    let total_sec = (total_us as f64) / 1_000_000.0;
    let ai_sec = (ai_us as f64) / 1_000_000.0;
    let share_pct = if total_us > 0 {
        ((ai_us as f64) * 100.0 / (total_us as f64) * 10.0).round() / 10.0
    } else {
        0.0
    };

    let mut violations = Vec::new();
    if beats.len() > usize::from(caps.max_ai_video_clips) {
        violations.push(format!(
            "Trop de clips vidéo IA planifiés ({} > plafond niche {}).",
            beats.len(),
            caps.max_ai_video_clips
        ));
    }
    if share_pct > f64::from(caps.max_ai_video_share_pct) {
        violations.push(format!(
            "Part durée vidéo IA trop élevée ({share_pct:.1}% > plafond {}%).",
            caps.max_ai_video_share_pct
        ));
    }
    if a_roll_count > usize::from(caps.max_a_roll_hero_clips) {
        violations.push(format!(
            "Trop de plans A-roll IA ({a_roll_count} > max {}).",
            caps.max_a_roll_hero_clips
        ));
    }
    if b_roll_count > usize::from(caps.max_b_roll_insert_clips) {
        violations.push(format!(
            "Trop de plans B-roll IA ({b_roll_count} > max {}).",
            caps.max_b_roll_insert_clips
        ));
    }

    AiVideoBatchPlan {
        schema_version: 1,
        project_id: doc.project_id.clone(),
        aspect_ratio: aspect_ratio.to_owned(),
        total_visual_duration_sec: (total_sec * 10.0).round() / 10.0,
        ai_video_duration_sec: (ai_sec * 10.0).round() / 10.0,
        ai_video_share_pct: share_pct,
        cap_max_share_pct: caps.max_ai_video_share_pct,
        cap_max_clips: caps.max_ai_video_clips,
        within_monetization_caps: violations.is_empty(),
        violations,
        beats,
    }
}

fn default_format_and_method(
    passage: &ScriptVisualPassage,
    spec: Option<&AiVideoBeatSpec>,
) -> (String, &'static str) {
    if let Some(fmt) = spec.and_then(|s| s.format_id.as_deref()).filter(|s| !s.is_empty()) {
        return (fmt.to_owned(), "ai_generative");
    }
    if is_ai_video_passage(passage, spec) {
        return ("cinematic_ai_hero_shot".to_owned(), "ai_generative");
    }
    match passage.target_medium {
        VisualTargetMedium::FlowImage | VisualTargetMedium::AiVideoClip => {
            ("cinematic_ai_hero_shot".to_owned(), "ai_generative")
        }
        VisualTargetMedium::MotionGraphic => ("animated_chart_graph".to_owned(), "template_svg_html"),
        VisualTargetMedium::TextGraphic => ("press_clipping_highlight".to_owned(), "template_svg_html"),
        VisualTargetMedium::VideoClip => ("broll_atmospheric_real".to_owned(), "video_broll"),
        VisualTargetMedium::LocalImage => ("parallax_25d_photo".to_owned(), "frame_parallax"),
        VisualTargetMedium::AudioOnly | VisualTargetMedium::Unspecified => {
            ("real_archive_clip".to_owned(), "reuse_archive")
        }
    }
}

fn normalize_scene_intent(raw: &str) -> &'static str {
    match raw.trim() {
        "hook_attention" => "hook_attention",
        "prove_fact_source" => "prove_fact_source",
        "show_data_metric" => "show_data_metric",
        "compare_evaluate" => "compare_evaluate",
        "demonstrate_howto" => "demonstrate_howto",
        "locate_journey" => "locate_journey",
        "tell_story_character" => "tell_story_character",
        "entertain_gamify" => "entertain_gamify",
        "showcase_product_object" => "showcase_product_object",
        "evoke_emotion_breathe" => "evoke_emotion_breathe",
        "transition_cta_chapter" => "transition_cta_chapter",
        _ => "explain_mechanism",
    }
}

/// Projette `ScriptVisualDocument` (unique SSOT) vers `shot-list.v1.json` en lecture seule.
pub fn build_shot_list_v1(
    doc: &ScriptVisualDocument,
    specs: &BTreeMap<String, AiVideoBeatSpec>,
    domain_archetype: &str,
    aspect_ratio: &str,
) -> Value {
    let mut scenes = Vec::with_capacity(doc.passages.len());
    for (idx, passage) in doc.passages.iter().enumerate() {
        let spec = specs.get(&passage.passage_id);
        let (format_id, generation_method) = default_format_and_method(passage, spec);
        let start_us = passage.start_us.unwrap_or((idx as i64) * 3_000_000).max(0);
        let raw_end = passage.end_us.unwrap_or(start_us + 3_000_000);
        let end_us = if raw_end > start_us {
            raw_end
        } else {
            start_us + 1_000_000
        };
        let excerpt: String = passage.text.trim().chars().take(280).collect();
        let justification = if !passage.visual_brief.trim().is_empty() {
            passage.visual_brief.trim().chars().take(200).collect::<String>()
        } else if !passage.meaning.trim().is_empty() {
            passage.meaning.trim().chars().take(200).collect::<String>()
        } else {
            format!("Projection SSOT du beat {}.", passage.passage_id)
        };
        scenes.push(json!({
            "sceneId": passage.passage_id,
            "startUs": start_us,
            "endUs": end_us,
            "narrationExcerpt": if excerpt.is_empty() { "Narration" } else { excerpt.as_str() },
            "sceneIntent": normalize_scene_intent(&passage.intent),
            "formatId": format_id,
            "generationMethod": generation_method,
            "assetCount": 1,
            "oneLineJustification": justification
        }));
    }
    json!({
        "schemaVersion": 1,
        "projectId": doc.project_id,
        "domainArchetype": domain_archetype,
        "aspectRatio": aspect_ratio,
        "scenes": scenes
    })
}

pub fn export_shot_list_to_canonical_path(
    project_dir: &Path,
    doc: &ScriptVisualDocument,
    specs: &BTreeMap<String, AiVideoBeatSpec>,
    domain_archetype: &str,
    aspect_ratio: &str,
) -> Result<PathBuf, String> {
    let payload = build_shot_list_v1(doc, specs, domain_archetype, aspect_ratio);
    let bytes = serde_json::to_vec_pretty(&payload)
        .map_err(|err| format!("Sérialisation shot-list.v1.json impossible : {err}"))?;
    let target = project_dir
        .join("production")
        .join("visuals")
        .join("shot-list.v1.json");
    write_bytes_atomic(&target, &bytes)?;
    Ok(target)
}

/// Reçu externe Google Drive déposé par le worker Colab GPU / Upscaler (Lot L3).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalJobReceiptV1 {
    pub schema_version: u32,
    pub provider_id: String,
    pub model_id: String,
    pub license_spdx: String,
    pub commercial_status: CommercialStatus,
    pub generation_method: String,
    pub output_relative_media_path: String,
    pub output_sha256: String,
    #[serde(default)]
    pub input_sha256: Option<String>,
    #[serde(default)]
    pub passage_id: Option<String>,
    #[serde(default)]
    pub ai_role: Option<AiVideoRole>,
    #[serde(default)]
    pub has_embedded_ai_audio: bool,
    #[serde(default)]
    pub notes: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ExternalIngestReport {
    pub scanned: usize,
    pub ingested: usize,
    pub rejected: Vec<String>,
    pub inherited_non_commercial: usize,
}

/// Vérifie et ingère les paires `.mp4` + `.provenance.json` synchronisées depuis Google Drive (L3).
/// Applique la vérification SHA-256 stricte et la garde anti-blanchiment sur les upscales.
pub fn ingest_external_drive_receipts(
    conn: &rusqlite::Connection,
    project_id: &str,
    project_dir: &Path,
    media_dir: &Path,
) -> Result<ExternalIngestReport, String> {
    let receipts_dir = project_dir.join("production").join("ai-video-jobs");
    let mut report = ExternalIngestReport {
        scanned: 0,
        ingested: 0,
        rejected: Vec::new(),
        inherited_non_commercial: 0,
    };
    if !receipts_dir.is_dir() {
        return Ok(report);
    }
    let entries = fs::read_dir(&receipts_dir)
        .map_err(|err| format!("Lecture {} impossible : {err}", receipts_dir.display()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.ends_with(".provenance.json") || !path.is_file() {
            continue;
        }
        report.scanned += 1;
        let raw = match fs::read_to_string(&path) {
            Ok(r) => r,
            Err(err) => {
                report.rejected.push(format!("{name}: lecture impossible ({err})"));
                continue;
            }
        };
        let receipt: ExternalJobReceiptV1 = match serde_json::from_str(&raw) {
            Ok(r) => r,
            Err(err) => {
                report.rejected.push(format!("{name}: JSON invalide ({err})"));
                continue;
            }
        };
        if receipt.schema_version != 1 {
            report.rejected.push(format!("{name}: schemaVersion != 1"));
            continue;
        }
        let rel = receipt.output_relative_media_path.replace('\\', "/");
        if rel.is_empty()
            || rel.starts_with('/')
            || rel.contains("..")
            || !rel.starts_with("02_generations/ai_videos/")
        {
            report.rejected.push(format!(
                "{name}: outputRelativeMediaPath doit résider sous 02_generations/ai_videos/."
            ));
            continue;
        }
        let media_path = media_dir.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
        if !media_path.is_file() {
            report.rejected.push(format!("{name}: média absent ({rel})"));
            continue;
        }
        let actual_sha = match sha256_file(&media_path) {
            Ok(s) => s,
            Err(err) => {
                report.rejected.push(format!("{name}: hash impossible ({err})"));
                continue;
            }
        };
        if !actual_sha.eq_ignore_ascii_case(receipt.output_sha256.trim()) {
            report.rejected.push(format!(
                "{name}: SHA-256 divergent (attendu {}, observé {actual_sha}).",
                receipt.output_sha256
            ));
            continue;
        }

        let input_prov = match receipt.input_sha256.as_deref() {
            Some(in_sha) if !in_sha.trim().is_empty() => get_provenance(conn, in_sha)?,
            _ => None,
        };
        let base_output = MediaProvenanceV1 {
            schema_version: 1,
            provider_id: receipt.provider_id,
            model_id: receipt.model_id,
            origin_kind: OriginKind::AiVideo,
            commercial_status: receipt.commercial_status,
            license_spdx: receipt.license_spdx,
            ai_role: receipt.ai_role,
            generation_method: receipt.generation_method,
            has_embedded_ai_audio: receipt.has_embedded_ai_audio,
            needs_endcard_trim_ms: 0,
            watermark_status: WatermarkStatus::Clean,
            source_url: format!("drive-receipt://{name}"),
            anchor_frame_sha256: None,
            input_sha256: receipt.input_sha256,
            output_sha256: Some(actual_sha.clone()),
            passage_id: receipt.passage_id,
            notes: receipt.notes,
        };
        let merged = merge_upscale_provenance(input_prov.as_ref(), base_output);
        if merged.commercial_status == CommercialStatus::NonCommercial {
            report.inherited_non_commercial += 1;
        }
        upsert_provenance(conn, &actual_sha, project_id, &merged)?;
        report.ingested += 1;
    }
    Ok(report)
}
