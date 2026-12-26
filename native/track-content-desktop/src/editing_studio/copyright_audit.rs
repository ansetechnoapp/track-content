//! Audit Droit d'Auteur & Monétisation YouTube hors-ligne (Lot X4 — T16 + Lots AVP L1-L3).

use std::collections::BTreeMap;

use serde::Serialize;

use super::ai_video_pool::provenance_store::load_provenance_map_for_hashes;
use super::ai_video_pool::{
    CommercialStatus, MediaProvenanceV1, OriginKind, WatermarkStatus,
    detect_blacklisted_provider_hint, load_builtin_registry,
};
use super::composition::{AudioClipKind, Composition};
use super::store::StudioStore;

const SYNTHETIC_VIDEO_MARKERS: &[&str] = &[
    "google_flow",
    "flow_",
    "imagen",
    "veo_",
    "ai_gen",
    "loremotion",
    "ltx25",
    "hf_zerogpu",
    "wan22",
    "kandinsky",
    "firefly",
    "taaft",
    "vheer",
    "zsky",
    "agnes",
    "02_generations/ai_videos",
    "02_generations\\ai_videos",
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CopyrightFinding {
    pub code: String,
    pub severity: String,
    pub start_us: i64,
    pub clip_id: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CopyrightAuditReport {
    pub monetization_score: i32,
    pub verdict: String,
    pub blocker_count: usize,
    pub warning_count: usize,
    pub synthetic_disclosure_recommended: bool,
    pub findings: Vec<CopyrightFinding>,
}

pub fn audit_composition_copyright(comp: &Composition) -> CopyrightAuditReport {
    audit_composition_copyright_with_context(comp, &BTreeMap::new(), true)
}

/// Charge la provenance SHA-256 en SQLite (si disponible) puis exécute l'audit complet.
pub fn audit_composition_copyright_from_db(
    comp: &Composition,
    monetized_publication: bool,
) -> CopyrightAuditReport {
    let hashes: Vec<String> = comp
        .assets
        .iter()
        .map(|a| a.sha256.clone())
        .filter(|h| !h.trim().is_empty())
        .collect();
    let prov_map = crate::storage::Database::open()
        .ok()
        .and_then(|db| load_provenance_map_for_hashes(&db.connection, &hashes).ok())
        .unwrap_or_default();
    audit_composition_copyright_with_context(comp, &prov_map, monetized_publication)
}

pub fn audit_composition_copyright_with_context(
    comp: &Composition,
    provenance_by_sha256: &BTreeMap<String, MediaProvenanceV1>,
    monetized_publication: bool,
) -> CopyrightAuditReport {
    let mut findings = Vec::new();
    let mut penalties = 0i32;
    let mut blocker_count = 0usize;
    let mut warning_count = 0usize;
    let mut synthetic_disclosure_recommended = false;
    let registry = load_builtin_registry().ok();

    let push_issue = |findings: &mut Vec<CopyrightFinding>,
                      blocker_count: &mut usize,
                      warning_count: &mut usize,
                      penalties: &mut i32,
                      code: &str,
                      is_blocker: bool,
                      penalty: i32,
                      start_us: i64,
                      clip_id: Option<String>,
                      message: String| {
        if is_blocker {
            *blocker_count += 1;
        } else {
            *warning_count += 1;
        }
        *penalties += penalty;
        findings.push(CopyrightFinding {
            code: code.to_owned(),
            severity: if is_blocker { "blocker" } else { "warning" }.to_owned(),
            start_us,
            clip_id,
            message,
        });
    };

    for clip in &comp.audio_clips {
        let asset = comp.assets.iter().find(|a| a.asset_id == clip.asset_id);
        let asset_meta = asset
            .map(|a| format!("{} {}", a.path, a.name).to_lowercase())
            .unwrap_or_default();

        if asset.is_none() || asset.is_some_and(|a| a.path.trim().is_empty()) {
            push_issue(
                &mut findings,
                &mut blocker_count,
                &mut warning_count,
                &mut penalties,
                "MISSING_AUDIO_SOURCE",
                true,
                30,
                clip.start_us,
                Some(clip.clip_id.clone()),
                "Source audio manquante ou chemin vide.".to_string(),
            );
            continue;
        }

        if asset_meta.contains("sfx_cc0") || asset_meta.contains("sfx_") {
            findings.push(CopyrightFinding {
                code: "CC0_LOCAL_SFX".to_string(),
                severity: "info".to_string(),
                start_us: clip.start_us,
                clip_id: Some(clip.clip_id.clone()),
                message: "CC0 Procédural Local".to_string(),
            });
        }

        if clip.voiceover_generation.is_some() {
            synthetic_disclosure_recommended = true;
            findings.push(CopyrightFinding {
                code: "SYNTHETIC_VOICEOVER".to_string(),
                severity: "info".to_string(),
                start_us: clip.start_us,
                clip_id: Some(clip.clip_id.clone()),
                message: "Voix générée par IA — cocher la déclaration contenu modifié/synthétique dans YouTube Studio.".to_string(),
            });
        } else if clip.kind == AudioClipKind::Voiceover
            && ["elevenlabs", "gemini_tts", "edge_tts", "kokoro", "tts_"]
                .iter()
                .any(|m| asset_meta.contains(m))
        {
            synthetic_disclosure_recommended = true;
            findings.push(CopyrightFinding {
                code: "SYNTHETIC_VOICEOVER".to_string(),
                severity: "info".to_string(),
                start_us: clip.start_us,
                clip_id: Some(clip.clip_id.clone()),
                message: "Voix synthétique détectée par métadonnées — cocher la déclaration contenu modifié/synthétique dans YouTube Studio.".to_string(),
            });
        }

        if clip.kind == AudioClipKind::Music {
            let has_free_marker = ["cc0", "pixabay", "pexels", "royalty_free", "local_sfx"]
                .iter()
                .any(|m| asset_meta.contains(m));
            if !has_free_marker {
                push_issue(
                    &mut findings,
                    &mut blocker_count,
                    &mut warning_count,
                    &mut penalties,
                    "MUSIC_LICENSE_UNVERIFIED",
                    false,
                    18,
                    clip.start_us,
                    Some(clip.clip_id.clone()),
                    "Musique sans métadonnée libre de droits vérifiée — risque Content ID.".to_string(),
                );
            }
        }
    }

    let mut total_visual_us = 0i64;
    let mut static_image_us = 0i64;
    let mut tracked_ai_video_us = 0i64;

    for v in &comp.video_clips {
        if comp.disabled_clip_ids.contains(&v.clip_id) {
            continue;
        }
        total_visual_us += v.duration_us;
        if let Some(asset) = comp.assets.iter().find(|a| a.asset_id == v.asset_id) {
            let p = format!("{} {}", asset.path, asset.name).to_lowercase();
            let sha_key = asset.sha256.trim().to_ascii_lowercase();
            let prov = provenance_by_sha256.get(&sha_key);

            if let Some(prov) = prov {
                if prov.is_ai_generated() {
                    synthetic_disclosure_recommended = true;
                    findings.push(CopyrightFinding {
                        code: "SYNTHETIC_VIDEO_DISCLOSURE".to_string(),
                        severity: "info".to_string(),
                        start_us: v.start_us,
                        clip_id: Some(v.clip_id.clone()),
                        message: format!(
                            "Vidéo IA ({}) — cocher la déclaration contenu modifié/synthétique dans YouTube Studio.",
                            prov.provider_id
                        ),
                    });
                }
                if prov.is_ai_video() {
                    tracked_ai_video_us += v.duration_us;
                }
                if prov.commercial_status == CommercialStatus::NonCommercial {
                    push_issue(
                        &mut findings,
                        &mut blocker_count,
                        &mut warning_count,
                        &mut penalties,
                        "NON_COMMERCIAL_AI_PROVIDER",
                        monetized_publication,
                        if monetized_publication { 100 } else { 20 },
                        v.start_us,
                        Some(v.clip_id.clone()),
                        format!(
                            "Fournisseur ou modèle IA non commercial ({}) interdit sur projet monétisé.",
                            prov.provider_id
                        ),
                    );
                } else if prov.is_ai_video() && prov.commercial_status == CommercialStatus::Unverified {
                    push_issue(
                        &mut findings,
                        &mut blocker_count,
                        &mut warning_count,
                        &mut penalties,
                        "UNVERIFIED_AI_VIDEO_PROVENANCE",
                        false,
                        20,
                        v.start_us,
                        Some(v.clip_id.clone()),
                        format!(
                            "Provenance commerciale non vérifiée pour le clip vidéo IA ({}).",
                            prov.provider_id
                        ),
                    );
                }

                let uncropped_endcard = prov.watermark_status == WatermarkStatus::VisibleEndcard
                    && prov.needs_endcard_trim_ms > 0
                    && asset.duration_us > 0
                    && (v.source_in_us + v.duration_us)
                        > asset
                            .duration_us
                            .saturating_sub(i64::from(prov.needs_endcard_trim_ms) * 1_000);
                if prov.watermark_status == WatermarkStatus::VisibleBurned || uncropped_endcard {
                    push_issue(
                        &mut findings,
                        &mut blocker_count,
                        &mut warning_count,
                        &mut penalties,
                        "VISIBLE_AI_WATERMARK_OR_ENDCARD",
                        monetized_publication,
                        if monetized_publication { 60 } else { 15 },
                        v.start_us,
                        Some(v.clip_id.clone()),
                        format!(
                            "Filigrane visible ou carton de fin non rogné ({}) — interdit en publication monétisée.",
                            prov.provider_id
                        ),
                    );
                }

                if prov.is_ai_video()
                    && prov.has_embedded_ai_audio
                    && !comp.source_audio_muted_clip_ids.contains(&v.clip_id)
                {
                    push_issue(
                        &mut findings,
                        &mut blocker_count,
                        &mut warning_count,
                        &mut penalties,
                        "AI_VIDEO_AUDIO_NOT_MUTED",
                        monetized_publication,
                        if monetized_publication { 40 } else { 10 },
                        v.start_us,
                        Some(v.clip_id.clone()),
                        format!(
                            "Piste son IA non coupée sur le clip '{}' ({}) — couper la piste audio source (risque Content ID).",
                            v.clip_id, prov.provider_id
                        ),
                    );
                }
            } else {
                if let Some(reg) = registry.as_ref()
                    && let Some(blocked_id) = detect_blacklisted_provider_hint(reg, &p)
                {
                    synthetic_disclosure_recommended = true;
                    push_issue(
                        &mut findings,
                        &mut blocker_count,
                        &mut warning_count,
                        &mut penalties,
                        "NON_COMMERCIAL_AI_PROVIDER",
                        monetized_publication,
                        if monetized_publication { 100 } else { 20 },
                        v.start_us,
                        Some(v.clip_id.clone()),
                        format!(
                            "Marqueur fournisseur IA non commercial détecté ({blocked_id}) — bloqué pour monétisation."
                        ),
                    );
                }
                if SYNTHETIC_VIDEO_MARKERS.iter().any(|m| p.contains(m)) {
                    synthetic_disclosure_recommended = true;
                }
                if p.contains("02_generations/ai_videos") || p.contains("02_generations\\ai_videos") {
                    tracked_ai_video_us += v.duration_us;
                }
            }
        }
        let has_effect = comp.clip_effects.get(&v.clip_id).is_some_and(|e| !e.is_empty());
        let has_var = comp.clip_visual_variations.contains_key(&v.clip_id);
        let v_end = v.start_us + v.duration_us;
        let has_text_overlay = comp
            .text_clips
            .iter()
            .any(|t| t.start_us < v_end && (t.start_us + t.duration_us) > v.start_us);

        if v.duration_us > 8_000_000 && !has_effect && !has_var && !has_text_overlay {
            push_issue(
                &mut findings,
                &mut blocker_count,
                &mut warning_count,
                &mut penalties,
                "LONG_UNTRANSFORMED_CLIP",
                false,
                12,
                v.start_us,
                Some(v.clip_id.clone()),
                "Extrait vidéo brut > 8 s sans habillage ni coupe — risque Content ID / Contenu réutilisé.".to_string(),
            );
        }
    }

    for img in &comp.image_clips {
        if comp.disabled_clip_ids.contains(&img.clip_id) {
            continue;
        }
        total_visual_us += img.duration_us;
        let has_kf = comp.keyframes.iter().any(|k| k.clip_id == img.clip_id);
        if !has_kf {
            static_image_us += img.duration_us;
        }
        if let Some(asset) = comp.assets.iter().find(|a| a.asset_id == img.asset_id) {
            let p = asset.path.to_lowercase();
            let sha_key = asset.sha256.trim().to_ascii_lowercase();
            if provenance_by_sha256
                .get(&sha_key)
                .is_some_and(|pr| pr.origin_kind == OriginKind::AiImage || pr.is_ai_generated())
                || SYNTHETIC_VIDEO_MARKERS.iter().any(|m| p.contains(m))
            {
                synthetic_disclosure_recommended = true;
            }
        }
    }

    if total_visual_us > 0 && tracked_ai_video_us > 0 {
        let ai_share_pct = (tracked_ai_video_us as f64) * 100.0 / (total_visual_us as f64);
        if ai_share_pct > 25.0 {
            push_issue(
                &mut findings,
                &mut blocker_count,
                &mut warning_count,
                &mut penalties,
                "EXCESSIVE_AI_VIDEO_SHARE_HARD",
                monetized_publication,
                if monetized_publication { 50 } else { 15 },
                0,
                None,
                format!(
                    "Part vidéo IA excessive ({ai_share_pct:.1}% > 25 %) — risque démonétisation Contenu inauthentique YPP."
                ),
            );
        } else if ai_share_pct > 20.0 {
            push_issue(
                &mut findings,
                &mut blocker_count,
                &mut warning_count,
                &mut penalties,
                "EXCESSIVE_AI_VIDEO_SHARE",
                false,
                18,
                0,
                None,
                format!(
                    "Part vidéo IA au-dessus de la cible ({ai_share_pct:.1}% > 20 %) — limiter à 4-8 clips héros/B-roll."
                ),
            );
        }
    }

    if total_visual_us > 10_000_000 && (static_image_us as f64 / total_visual_us as f64) > 0.60 {
        push_issue(
            &mut findings,
            &mut blocker_count,
            &mut warning_count,
            &mut penalties,
            "STATIC_SLIDESHOW_RISK",
            false,
            20,
            0,
            None,
            "Plus de 60 % de plans fixes non animés — risque de démonétisation YouTube (contenu répétitif).".to_string(),
        );
    }

    let monetization_score = (100 - penalties).clamp(0, 100);
    let verdict = if blocker_count > 0 {
        "blocked"
    } else if warning_count > 0 {
        "review_required"
    } else {
        "pass"
    }
    .to_string();

    CopyrightAuditReport {
        monetization_score,
        verdict,
        blocker_count,
        warning_count,
        synthetic_disclosure_recommended,
        findings,
    }
}

pub fn run_copyright_audit(
    project_id: &str,
    composition_id: Option<&str>,
) -> Result<CopyrightAuditReport, String> {
    let store = StudioStore::open()?;
    let comps = store.list_compositions(project_id)?;
    let comp = if let Some(cid) = composition_id.map(str::trim).filter(|s| !s.is_empty()) {
        comps
            .into_iter()
            .find(|c| c.composition_id == cid)
            .ok_or_else(|| format!("Composition introuvable: {cid}"))?
    } else {
        comps
            .into_iter()
            .next()
            .ok_or_else(|| format!("Aucune composition trouvée pour {project_id}"))?
    };
    Ok(audit_composition_copyright_from_db(&comp, true))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn clean_composition_scores_100_pass() {
        let comp = Composition::blank("proj_1", "Clean");
        let rep = audit_composition_copyright(&comp);
        assert_eq!(rep.monetization_score, 100);
        assert_eq!(rep.verdict, "pass");
    }

    #[test]
    fn unverified_music_and_long_video_trigger_warnings() {
        let mut comp = Composition::blank("proj_1", "Warn");
        comp.assets.push(
            serde_json::from_value(json!({
                "asset_id": "a_mus", "kind": "audio", "name": "track.mp3",
                "path": "C:/music/pop_song.mp3", "sha256": "1", "duration_us": 10000000, "width": 0, "height": 0
            }))
            .unwrap(),
        );
        comp.audio_clips.push(
            serde_json::from_value(json!({
                "clip_id": "ac1", "track_id": "t_a", "asset_id": "a_mus",
                "kind": "music", "start_us": 0, "duration_us": 10000000, "source_in_us": 0, "gain": 1.0, "fade_in_us": 0, "fade_out_us": 0
            }))
            .unwrap(),
        );
        comp.video_clips.push(
            serde_json::from_value(json!({
                "clip_id": "vc1", "track_id": "t_v", "asset_id": "v1",
                "start_us": 0, "duration_us": 12000000, "source_in_us": 0
            }))
            .unwrap(),
        );

        let rep = audit_composition_copyright(&comp);
        assert_eq!(rep.verdict, "review_required");
        assert!(rep.findings.iter().any(|f| f.code == "MUSIC_LICENSE_UNVERIFIED"));
        assert!(rep.findings.iter().any(|f| f.code == "LONG_UNTRANSFORMED_CLIP"));
    }

    #[test]
    fn missing_audio_blocks_monetization() {
        let mut comp = Composition::blank("proj_1", "Block");
        comp.audio_clips.push(
            serde_json::from_value(json!({
                "clip_id": "ac1", "track_id": "t_a", "asset_id": "missing_asset",
                "kind": "voiceover", "start_us": 0, "duration_us": 2000000, "source_in_us": 0, "gain": 1.0, "fade_in_us": 0, "fade_out_us": 0
            }))
            .unwrap(),
        );
        let rep = audit_composition_copyright(&comp);
        assert_eq!(rep.verdict, "blocked");
        assert_eq!(rep.blocker_count, 1);
    }

    #[test]
    fn missing_link_cc0_is_not_blocked_and_veo_video_flags_ai() {
        let mut comp = Composition::blank("proj_1", "Valid");
        comp.assets.push(
            serde_json::from_value(json!({
                "asset_id": "a_ok", "kind": "audio", "name": "the_missing_link_cc0.mp3",
                "path": "C:/music/the_missing_link_cc0.mp3", "sha256": "1", "duration_us": 2000000, "width": 0, "height": 0
            }))
            .unwrap(),
        );
        comp.audio_clips.push(
            serde_json::from_value(json!({
                "clip_id": "ac1", "track_id": "t_a", "asset_id": "a_ok",
                "kind": "music", "start_us": 0, "duration_us": 2000000, "source_in_us": 0, "gain": 1.0, "fade_in_us": 0, "fade_out_us": 0
            }))
            .unwrap(),
        );
        comp.assets.push(
            serde_json::from_value(json!({
                "asset_id": "v_ai", "kind": "video", "name": "veo_clip.mp4",
                "path": "C:/vid/veo_clip.mp4", "sha256": "2", "duration_us": 4000000, "width": 1920, "height": 1080
            }))
            .unwrap(),
        );
        comp.video_clips.push(
            serde_json::from_value(json!({
                "clip_id": "vc1", "track_id": "t_v", "asset_id": "v_ai",
                "start_us": 0, "duration_us": 4000000, "source_in_us": 0
            }))
            .unwrap(),
        );
        comp.image_clips.push(
            serde_json::from_value(json!({
                "clip_id": "im1", "track_id": "t_i", "asset_id": "img1",
                "start_us": 0, "duration_us": 8000000
            }))
            .unwrap(),
        );
        let rep = audit_composition_copyright(&comp);
        assert_eq!(rep.blocker_count, 0);
        assert!(rep.synthetic_disclosure_recommended);
        assert!(rep.findings.iter().any(|f| f.code == "STATIC_SLIDESHOW_RISK"));
    }

    #[test]
    fn gemini_tts_voiceover_metadata_flags_synthetic_without_generation_field() {
        let mut comp = Composition::blank("proj_1", "VoiceAI");
        comp.assets.push(
            serde_json::from_value(json!({
                "asset_id": "a_vo", "kind": "audio", "name": "gemini_tts_intro.wav",
                "path": "C:/audio/gemini_tts_intro.wav", "sha256": "1", "duration_us": 4000000, "width": 0, "height": 0
            }))
            .unwrap(),
        );
        comp.audio_clips.push(
            serde_json::from_value(json!({
                "clip_id": "ac_vo", "track_id": "t_a", "asset_id": "a_vo",
                "kind": "voiceover", "start_us": 0, "duration_us": 4000000, "source_in_us": 0, "gain": 1.0, "fade_in_us": 0, "fade_out_us": 0
            }))
            .unwrap(),
        );
        let rep = audit_composition_copyright(&comp);
        assert_eq!(rep.monetization_score, 100);
        assert_eq!(rep.blocker_count, 0);
        assert!(rep.synthetic_disclosure_recommended);
        assert!(rep.findings.iter().any(|f| f.code == "SYNTHETIC_VOICEOVER"));
    }

    #[test]
    fn provenance_blocks_non_commercial_unmuted_audio_uncropped_endcard_and_excessive_share() {
        let mut comp = Composition::blank("proj_ai", "AI Guards");
        let sha_bad = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let sha_zsky = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
        comp.assets.push(
            serde_json::from_value(json!({
                "asset_id": "a_bad", "kind": "video", "name": "clip1.mp4",
                "path": "medias/00000001/02_generations/ai_videos/clip1.mp4",
                "sha256": sha_bad, "duration_us": 5_000_000, "width": 1280, "height": 720
            }))
            .unwrap(),
        );
        comp.assets.push(
            serde_json::from_value(json!({
                "asset_id": "a_zsky", "kind": "video", "name": "clip2.mp4",
                "path": "medias/00000001/02_generations/ai_videos/clip2.mp4",
                "sha256": sha_zsky, "duration_us": 5_000_000, "width": 1280, "height": 720
            }))
            .unwrap(),
        );
        comp.video_clips.push(
            serde_json::from_value(json!({
                "clip_id": "vc_bad", "track_id": "t_v", "asset_id": "a_bad",
                "start_us": 0, "duration_us": 5_000_000, "source_in_us": 0
            }))
            .unwrap(),
        );
        comp.video_clips.push(
            serde_json::from_value(json!({
                "clip_id": "vc_zsky", "track_id": "t_v", "asset_id": "a_zsky",
                "start_us": 5_000_000, "duration_us": 5_000_000, "source_in_us": 0
            }))
            .unwrap(),
        );
        let mut provs = BTreeMap::new();
        provs.insert(
            sha_bad.to_owned(),
            MediaProvenanceV1 {
                provider_id: "movoa".to_owned(),
                origin_kind: OriginKind::AiVideo,
                commercial_status: CommercialStatus::NonCommercial,
                has_embedded_ai_audio: true,
                watermark_status: WatermarkStatus::Clean,
                ..MediaProvenanceV1::default()
            },
        );
        provs.insert(
            sha_zsky.to_owned(),
            MediaProvenanceV1 {
                provider_id: "zsky".to_owned(),
                origin_kind: OriginKind::AiVideo,
                commercial_status: CommercialStatus::VerifiedCommercial,
                has_embedded_ai_audio: true,
                needs_endcard_trim_ms: 1200,
                watermark_status: WatermarkStatus::VisibleEndcard,
                ..MediaProvenanceV1::default()
            },
        );

        // Mode monétisé -> bloqueurs stricts
        let rep = audit_composition_copyright_with_context(&comp, &provs, true);
        assert_eq!(rep.verdict, "blocked");
        assert!(rep.findings.iter().any(|f| f.code == "NON_COMMERCIAL_AI_PROVIDER" && f.severity == "blocker"));
        assert!(rep.findings.iter().any(|f| f.code == "VISIBLE_AI_WATERMARK_OR_ENDCARD" && f.severity == "blocker"));
        assert!(rep.findings.iter().any(|f| f.code == "AI_VIDEO_AUDIO_NOT_MUTED" && f.severity == "blocker"));
        assert!(rep.findings.iter().any(|f| f.code == "EXCESSIVE_AI_VIDEO_SHARE_HARD" && f.severity == "blocker"));

        // Mode brouillon privé -> downgrade en warnings (0 blocker)
        let rep_draft = audit_composition_copyright_with_context(&comp, &provs, false);
        assert_eq!(rep_draft.blocker_count, 0);
        assert_eq!(rep_draft.verdict, "review_required");
    }

    #[test]
    fn muted_trimmed_commercial_ai_clip_under_20pct_passes_cleanly() {
        let mut comp = Composition::blank("proj_ok", "Clean AI");
        let sha_flow = "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";
        comp.assets.push(
            serde_json::from_value(json!({
                "asset_id": "a_flow", "kind": "video", "name": "hero.mp4",
                "path": "medias/00000001/02_generations/ai_videos/hero.mp4",
                "sha256": sha_flow, "duration_us": 5_000_000, "width": 1280, "height": 720
            }))
            .unwrap(),
        );
        comp.video_clips.push(
            serde_json::from_value(json!({
                "clip_id": "vc_flow", "track_id": "t_v", "asset_id": "a_flow",
                "start_us": 0, "duration_us": 5_000_000, "source_in_us": 0
            }))
            .unwrap(),
        );
        comp.source_audio_muted_clip_ids.insert("vc_flow".to_owned());
        // 30 s de clips natifs non IA -> part IA = 5/35 = 14.3 % <= 20 %
        for i in 0..6 {
            comp.video_clips.push(
                serde_json::from_value(json!({
                    "clip_id": format!("vc_nat_{i}"), "track_id": "t_v", "asset_id": "a_nat",
                    "start_us": 5_000_000 + i * 5_000_000, "duration_us": 5_000_000, "source_in_us": 0
                }))
                .unwrap(),
            );
        }
        let mut provs = BTreeMap::new();
        provs.insert(
            sha_flow.to_owned(),
            MediaProvenanceV1 {
                provider_id: "google_flow".to_owned(),
                origin_kind: OriginKind::AiVideo,
                commercial_status: CommercialStatus::VerifiedCommercial,
                has_embedded_ai_audio: true,
                watermark_status: WatermarkStatus::InvisibleC2paSynthid,
                ..MediaProvenanceV1::default()
            },
        );
        let rep = audit_composition_copyright_with_context(&comp, &provs, true);
        assert_eq!(rep.blocker_count, 0);
        assert_eq!(rep.verdict, "pass");
        assert!(rep.synthetic_disclosure_recommended);
    }
}
