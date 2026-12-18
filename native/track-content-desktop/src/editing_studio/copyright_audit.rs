//! Audit Droit d'Auteur & Monétisation YouTube hors-ligne (Lot X4 — T16).

use serde::Serialize;

use super::composition::{AudioClipKind, Composition};
use super::store::StudioStore;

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
    let mut findings = Vec::new();
    let mut penalties = 0i32;
    let mut blocker_count = 0usize;
    let mut warning_count = 0usize;
    let mut synthetic_disclosure_recommended = false;

    for clip in &comp.audio_clips {
        let asset = comp.assets.iter().find(|a| a.asset_id == clip.asset_id);
        let asset_meta = asset
            .map(|a| format!("{} {}", a.path, a.name).to_lowercase())
            .unwrap_or_default();

        if asset.is_none() || asset.is_some_and(|a| a.path.trim().is_empty()) {
            blocker_count += 1;
            penalties += 30;
            findings.push(CopyrightFinding {
                code: "MISSING_AUDIO_SOURCE".to_string(),
                severity: "blocker".to_string(),
                start_us: clip.start_us,
                clip_id: Some(clip.clip_id.clone()),
                message: "Source audio manquante ou chemin vide.".to_string(),
            });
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
                warning_count += 1;
                penalties += 18;
                findings.push(CopyrightFinding {
                    code: "MUSIC_LICENSE_UNVERIFIED".to_string(),
                    severity: "warning".to_string(),
                    start_us: clip.start_us,
                    clip_id: Some(clip.clip_id.clone()),
                    message: "Musique sans métadonnée libre de droits vérifiée — risque Content ID.".to_string(),
                });
            }
        }
    }

    let mut total_visual_us = 0i64;
    let mut static_image_us = 0i64;

    for v in &comp.video_clips {
        total_visual_us += v.duration_us;
        if let Some(asset) = comp.assets.iter().find(|a| a.asset_id == v.asset_id) {
            let p = format!("{} {}", asset.path, asset.name).to_lowercase();
            if ["google_flow", "flow_", "imagen", "veo_", "ai_gen"].iter().any(|m| p.contains(m)) {
                synthetic_disclosure_recommended = true;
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
            warning_count += 1;
            penalties += 12;
            findings.push(CopyrightFinding {
                code: "LONG_UNTRANSFORMED_CLIP".to_string(),
                severity: "warning".to_string(),
                start_us: v.start_us,
                clip_id: Some(v.clip_id.clone()),
                message: "Extrait vidéo brut > 8 s sans habillage ni coupe — risque Content ID / Contenu réutilisé.".to_string(),
            });
        }
    }

    for img in &comp.image_clips {
        total_visual_us += img.duration_us;
        let has_kf = comp.keyframes.iter().any(|k| k.clip_id == img.clip_id);
        if !has_kf {
            static_image_us += img.duration_us;
        }
        if let Some(asset) = comp.assets.iter().find(|a| a.asset_id == img.asset_id) {
            let p = asset.path.to_lowercase();
            if ["google_flow", "flow_", "imagen", "ai_gen"].iter().any(|m| p.contains(m)) {
                synthetic_disclosure_recommended = true;
            }
        }
    }

    if total_visual_us > 10_000_000 && (static_image_us as f64 / total_visual_us as f64) > 0.60 {
        warning_count += 1;
        penalties += 20;
        findings.push(CopyrightFinding {
            code: "STATIC_SLIDESHOW_RISK".to_string(),
            severity: "warning".to_string(),
            start_us: 0,
            clip_id: None,
            message: "Plus de 60 % de plans fixes non animés — risque de démonétisation YouTube (contenu répétitif).".to_string(),
        });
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
        comps.into_iter().find(|c| c.composition_id == cid).ok_or_else(|| format!("Composition introuvable: {cid}"))?
    } else {
        comps.into_iter().next().ok_or_else(|| format!("Aucune composition trouvée pour {project_id}"))?
    };
    Ok(audit_composition_copyright(&comp))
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
        comp.assets.push(serde_json::from_value(json!({
            "asset_id": "a_mus", "kind": "audio", "name": "track.mp3",
            "path": "C:/music/pop_song.mp3", "sha256": "1", "duration_us": 10000000, "width": 0, "height": 0
        })).unwrap());
        comp.audio_clips.push(serde_json::from_value(json!({
            "clip_id": "ac1", "track_id": "t_a", "asset_id": "a_mus",
            "kind": "music", "start_us": 0, "duration_us": 10000000, "source_in_us": 0, "gain": 1.0, "fade_in_us": 0, "fade_out_us": 0
        })).unwrap());
        comp.video_clips.push(serde_json::from_value(json!({
            "clip_id": "vc1", "track_id": "t_v", "asset_id": "v1",
            "start_us": 0, "duration_us": 12000000, "source_in_us": 0
        })).unwrap());

        let rep = audit_composition_copyright(&comp);
        assert_eq!(rep.verdict, "review_required");
        assert!(rep.findings.iter().any(|f| f.code == "MUSIC_LICENSE_UNVERIFIED"));
        assert!(rep.findings.iter().any(|f| f.code == "LONG_UNTRANSFORMED_CLIP"));
    }

    #[test]
    fn missing_audio_blocks_monetization() {
        let mut comp = Composition::blank("proj_1", "Block");
        comp.audio_clips.push(serde_json::from_value(json!({
            "clip_id": "ac1", "track_id": "t_a", "asset_id": "missing_asset",
            "kind": "voiceover", "start_us": 0, "duration_us": 2000000, "source_in_us": 0, "gain": 1.0, "fade_in_us": 0, "fade_out_us": 0
        })).unwrap());
        let rep = audit_composition_copyright(&comp);
        assert_eq!(rep.verdict, "blocked");
        assert_eq!(rep.blocker_count, 1);
    }

    #[test]
    fn missing_link_cc0_is_not_blocked_and_veo_video_flags_ai() {
        let mut comp = Composition::blank("proj_1", "Valid");
        comp.assets.push(serde_json::from_value(json!({
            "asset_id": "a_ok", "kind": "audio", "name": "the_missing_link_cc0.mp3",
            "path": "C:/music/the_missing_link_cc0.mp3", "sha256": "1", "duration_us": 2000000, "width": 0, "height": 0
        })).unwrap());
        comp.audio_clips.push(serde_json::from_value(json!({
            "clip_id": "ac1", "track_id": "t_a", "asset_id": "a_ok",
            "kind": "music", "start_us": 0, "duration_us": 2000000, "source_in_us": 0, "gain": 1.0, "fade_in_us": 0, "fade_out_us": 0
        })).unwrap());
        comp.assets.push(serde_json::from_value(json!({
            "asset_id": "v_ai", "kind": "video", "name": "veo_clip.mp4",
            "path": "C:/vid/veo_clip.mp4", "sha256": "2", "duration_us": 4000000, "width": 1920, "height": 1080
        })).unwrap());
        comp.video_clips.push(serde_json::from_value(json!({
            "clip_id": "vc1", "track_id": "t_v", "asset_id": "v_ai",
            "start_us": 0, "duration_us": 4000000, "source_in_us": 0
        })).unwrap());
        comp.image_clips.push(serde_json::from_value(json!({
            "clip_id": "im1", "track_id": "t_i", "asset_id": "img1",
            "start_us": 0, "duration_us": 8000000
        })).unwrap());
        let rep = audit_composition_copyright(&comp);
        assert_eq!(rep.blocker_count, 0);
        assert!(rep.synthetic_disclosure_recommended);
        assert!(rep.findings.iter().any(|f| f.code == "STATIC_SLIDESHOW_RISK"));
    }

    #[test]
    fn gemini_tts_voiceover_metadata_flags_synthetic_without_generation_field() {
        let mut comp = Composition::blank("proj_1", "VoiceAI");
        comp.assets.push(serde_json::from_value(json!({
            "asset_id": "a_vo", "kind": "audio", "name": "gemini_tts_intro.wav",
            "path": "C:/audio/gemini_tts_intro.wav", "sha256": "1", "duration_us": 4000000, "width": 0, "height": 0
        })).unwrap());
        comp.audio_clips.push(serde_json::from_value(json!({
            "clip_id": "ac_vo", "track_id": "t_a", "asset_id": "a_vo",
            "kind": "voiceover", "start_us": 0, "duration_us": 4000000, "source_in_us": 0, "gain": 1.0, "fade_in_us": 0, "fade_out_us": 0
        })).unwrap());
        let rep = audit_composition_copyright(&comp);
        assert_eq!(rep.monetization_score, 100);
        assert_eq!(rep.blocker_count, 0);
        assert!(rep.synthetic_disclosure_recommended);
        assert!(rep.findings.iter().any(|f| f.code == "SYNTHETIC_VOICEOVER"));
    }
}
