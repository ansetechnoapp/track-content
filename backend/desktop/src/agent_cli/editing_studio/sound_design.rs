//! Macro native `editing-studio pipeline sound-design` :
//! En une seule transaction atomique (1 point d'annulation), applique le ducking
//! musique sous la voix off, les fondus d'entrée/sortie musique et des accents
//! SFX procéduraux CC0 espacés sur les entrées de LiveScenes, graphiques, titres et coupes.

use std::collections::HashSet;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::json;

use super::timeline::find_composition;
use super::{MAX_REQUEST_BYTES, SCHEMA_VERSION, print_json, read_json};
use crate::editing_studio::retention_audit::{
    RetentionAuditConfig, audit_composition_retention_with_config,
};
use crate::editing_studio::sfx_pack::apply_sfx_to_composition_in_dir;
#[cfg(not(test))]
use crate::editing_studio::write_guard::begin_timeline_write;
use crate::editing_studio::write_guard::notify_agent_write;
use crate::editing_studio::motion_craft_recipes::is_motion_craft_video_clip;
use crate::editing_studio::{
    AudioClipKind, Composition, StudioStore, build_track_ducking_edits,
    proxies::resolve_canonical_project_dir,
};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SoundDesignRequest {
    pub project_id: String,
    pub composition_id: String,
    pub expected_revision: u64,
    #[serde(default = "default_true")]
    pub enable_music_ducking: bool,
    #[serde(default = "default_duck_gain")]
    pub duck_target_gain: f32,
    #[serde(default = "default_fade_in_ms")]
    pub music_fade_in_ms: u64,
    #[serde(default = "default_fade_out_ms")]
    pub music_fade_out_ms: u64,
    #[serde(default = "default_true")]
    pub add_sfx_accents: bool,
    #[serde(default = "default_sfx_density")]
    pub sfx_density: String,
    #[serde(default = "default_sfx_gain")]
    pub sfx_gain: f32,
    #[serde(default = "default_max_sfx_count")]
    pub max_sfx_count: usize,
    #[serde(default)]
    pub overwrite_existing_sfx: bool,
    #[serde(default)]
    pub dry_run: bool,
}

fn default_true() -> bool {
    true
}
fn default_duck_gain() -> f32 {
    0.22
}
fn default_fade_in_ms() -> u64 {
    800
}
fn default_fade_out_ms() -> u64 {
    1200
}
fn default_sfx_density() -> String {
    "balanced".to_owned()
}
fn default_sfx_gain() -> f32 {
    0.62
}
fn default_max_sfx_count() -> usize {
    24
}

#[derive(Clone, Debug, Serialize)]
pub struct PlannedSfxCue {
    pub start_us: i64,
    pub slug: &'static str,
    pub reason: &'static str,
    pub clip_id: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct SoundDesignOutcome {
    pub dry_run: bool,
    pub previous_revision: u64,
    pub saved_revision: u64,
    pub ducking_edits_applied: usize,
    pub music_fades_updated: usize,
    pub sfx_cues_planned: usize,
    pub sfx_clips_inserted: usize,
    pub before_audio_score: u8,
    pub after_audio_score: u8,
    pub cues: Vec<PlannedSfxCue>,
}

fn min_spacing_for_density(density: &str) -> Result<i64, String> {
    match density.trim().to_ascii_lowercase().as_str() {
        "minimal" => Ok(8_000_000),
        "balanced" => Ok(4_500_000),
        "dynamic" => Ok(2_500_000),
        other => Err(format!(
            "sfx_density invalide : « {other} ». Attendu : minimal, balanced ou dynamic."
        )),
    }
}

fn validate_request(req: &SoundDesignRequest) -> Result<i64, String> {
    if !req.duck_target_gain.is_finite() || !(0.05..=0.95).contains(&req.duck_target_gain) {
        return Err("duck_target_gain doit être compris entre 0.05 et 0.95.".to_owned());
    }
    if !req.sfx_gain.is_finite() || !(0.05..=1.0).contains(&req.sfx_gain) {
        return Err("sfx_gain doit être compris entre 0.05 et 1.0.".to_owned());
    }
    if !(1..=80).contains(&req.max_sfx_count) {
        return Err("max_sfx_count doit être compris entre 1 et 80.".to_owned());
    }
    min_spacing_for_density(&req.sfx_density)
}

fn is_caption_track(comp: &Composition, track_id: &str) -> bool {
    if track_id.to_ascii_lowercase().contains("caption") {
        return true;
    }
    comp.tracks
        .iter()
        .find(|t| t.track_id == track_id)
        .is_some_and(|t| {
            let name = t.name.to_ascii_lowercase();
            name.contains("caption") || name.contains("légende") || name.contains("legende")
        })
}

pub fn plan_and_apply_sound_design(
    comp: &mut Composition,
    sfx_cache_dir: &Path,
    request: &SoundDesignRequest,
    force_dry_run: bool,
) -> Result<SoundDesignOutcome, String> {
    let min_spacing_us = validate_request(request)?;
    let dry_run = force_dry_run || request.dry_run;
    let previous_revision = comp.revision;
    let before_audio_score =
        audit_composition_retention_with_config(comp, &RetentionAuditConfig::default()).audio_score;

    let mut working = comp.clone();
    let mut ducking_edits_applied = 0usize;
    let mut music_fades_updated = 0usize;

    if request.enable_music_ducking {
        let has_voice = working
            .audio_clips
            .iter()
            .any(|a| a.kind == AudioClipKind::Voiceover && !working.clip_is_disabled(&a.clip_id));
        let has_music = working
            .audio_clips
            .iter()
            .any(|a| a.kind == AudioClipKind::Music && !working.clip_is_disabled(&a.clip_id));
        if has_voice && has_music {
            let edits = build_track_ducking_edits(
                &working,
                AudioClipKind::Music,
                true,
                request.duck_target_gain,
            );
            ducking_edits_applied = edits.len();
            if !edits.is_empty() {
                working.apply_text_audio_edits(&edits)?;
            }
        }
        let fade_in_target = (request.music_fade_in_ms as i64).saturating_mul(1_000);
        let fade_out_target = (request.music_fade_out_ms as i64).saturating_mul(1_000);
        let disabled = working.disabled_clip_ids.clone();
        for clip in &mut working.audio_clips {
            if clip.kind != AudioClipKind::Music || disabled.contains(&clip.clip_id) {
                continue;
            }
            let max_fade = (clip.duration_us / 4).max(0);
            let mut updated = false;
            if clip.fade_in_us == 0 && fade_in_target > 0 {
                clip.fade_in_us = fade_in_target.min(max_fade);
                updated = true;
            }
            if clip.fade_out_us == 0 && fade_out_target > 0 {
                clip.fade_out_us = fade_out_target.min(max_fade);
                updated = true;
            }
            if updated {
                music_fades_updated += 1;
            }
        }
    }

    let mut cues: Vec<PlannedSfxCue> = Vec::new();
    if request.add_sfx_accents {
        let visible_tracks: HashSet<&str> = working
            .tracks
            .iter()
            .filter(|t| t.visible)
            .map(|t| t.track_id.as_str())
            .collect();
        let existing_sfx_us: Vec<i64> = working
            .audio_clips
            .iter()
            .filter(|a| a.kind == AudioClipKind::Effect && !working.clip_is_disabled(&a.clip_id))
            .map(|a| a.start_us)
            .collect();

        // (start_us, priority, slug, reason)
        let mut candidates: Vec<(i64, u8, &'static str, &'static str)> = Vec::new();
        for v in &working.video_clips {
            if v.start_us < 0
                || !visible_tracks.contains(v.track_id.as_str())
                || working.clip_is_disabled(&v.clip_id)
            {
                continue;
            }
            if is_motion_craft_video_clip(&working, &v.clip_id) {
                candidates.push((v.start_us, 1, "whoosh_soft", "live_scene_entry"));
            } else if v.start_us > 0 {
                candidates.push((v.start_us, 3, "whoosh_fast", "scene_cut"));
            }
        }
        for g in &working.graphic_clips {
            if g.start_us >= 0
                && visible_tracks.contains(g.track_id.as_str())
                && !working.clip_is_disabled(&g.clip_id)
            {
                candidates.push((g.start_us, 1, "pop_badge", "graphic_entry"));
            }
        }
        for t in &working.text_clips {
            if t.start_us >= 0
                && visible_tracks.contains(t.track_id.as_str())
                && !working.clip_is_disabled(&t.clip_id)
                && !is_caption_track(&working, &t.track_id)
            {
                candidates.push((t.start_us, 2, "hit_editorial", "title_entry"));
            }
        }
        for im in &working.image_clips {
            if im.start_us > 0
                && visible_tracks.contains(im.track_id.as_str())
                && !working.clip_is_disabled(&im.clip_id)
            {
                candidates.push((im.start_us, 3, "paper_flip", "scene_cut"));
            }
        }

        candidates.sort_by_key(|(start, prio, _, _)| (*start, *prio));
        let mut chosen_us: Vec<i64> = Vec::new();
        let mut cut_toggle = false;
        for (start_us, _prio, mut slug, reason) in candidates {
            if cues.len() >= request.max_sfx_count {
                break;
            }
            if chosen_us.iter().any(|&t| (t - start_us).abs() < min_spacing_us) {
                continue;
            }
            if !request.overwrite_existing_sfx
                && existing_sfx_us
                    .iter()
                    .any(|&t| (t - start_us).abs() < min_spacing_us)
            {
                continue;
            }
            if reason == "scene_cut" {
                slug = if cut_toggle { "paper_flip" } else { "whoosh_fast" };
                cut_toggle = !cut_toggle;
            }
            chosen_us.push(start_us);
            cues.push(PlannedSfxCue {
                start_us,
                slug,
                reason,
                clip_id: None,
            });
        }
    }

    let mut sfx_clips_inserted = 0usize;
    if !dry_run {
        for cue in &mut cues {
            let clip_id = apply_sfx_to_composition_in_dir(
                &mut working,
                sfx_cache_dir,
                cue.slug,
                cue.start_us,
            )?;
            if let Some(audio) = working.audio_clips.iter_mut().find(|a| a.clip_id == clip_id) {
                audio.gain = request.sfx_gain;
            }
            cue.clip_id = Some(clip_id);
            sfx_clips_inserted += 1;
        }
    }

    working.validate()?;
    let after_audio_score =
        audit_composition_retention_with_config(&working, &RetentionAuditConfig::default())
            .audio_score;

    if !dry_run {
        *comp = working;
    }

    Ok(SoundDesignOutcome {
        dry_run,
        previous_revision,
        saved_revision: previous_revision,
        ducking_edits_applied,
        music_fades_updated,
        sfx_cues_planned: cues.len(),
        sfx_clips_inserted,
        before_audio_score,
        after_audio_score,
        cues,
    })
}

pub fn cmd_sound_design(args: &[String]) -> Result<(), String> {
    let request_path = args
        .first()
        .filter(|v| !v.trim().is_empty() && !v.starts_with("--"))
        .ok_or("Usage: editing-studio pipeline sound-design <request.json> [--dry-run]")?;
    let mut force_dry_run = false;
    for arg in &args[1..] {
        if arg == "--dry-run" {
            force_dry_run = true;
        } else {
            return Err(format!("Option inconnue pour pipeline sound-design : {arg}"));
        }
    }

    let request: SoundDesignRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    let mut store = StudioStore::open()?;
    let mut comp = find_composition(&store, &request.project_id, &request.composition_id)?;
    if comp.revision != request.expected_revision {
        return Err(format!(
            "Révision périmée : attendue {}, actuelle {}. Recharge la composition avant sound-design.",
            request.expected_revision, comp.revision
        ));
    }

    let cache_dir = resolve_canonical_project_dir(&request.project_id)
        .map(|d| d.join("media").join("sfx_cc0"))
        .unwrap_or_else(|_| std::env::temp_dir().join("tc_sfx_cc0"));

    let before = comp.clone();
    let mut outcome = plan_and_apply_sound_design(&mut comp, &cache_dir, &request, force_dry_run)?;
    if !outcome.dry_run {
        #[cfg(not(test))]
        let write_guard = begin_timeline_write(
            &request.project_id,
            &before,
            "Habillage sonore automatique",
        )?;
        let saved = store.save_composition(&comp)?;
        #[cfg(not(test))]
        write_guard.finish(&saved);
        outcome.saved_revision = saved.revision;
        notify_agent_write(
            Some(&before),
            &saved,
            &format!(
                "Sound design appliqué ({} SFX, {} ducking)",
                outcome.sfx_clips_inserted, outcome.ducking_edits_applied
            ),
            None,
        );
    }

    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": request.project_id,
        "composition_id": request.composition_id,
        "outcome": outcome,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::{
        AudioClip, CompositionAsset, CompositionAssetKind, CompositionTrack, ImageClip,
    };

    fn sample_composition() -> Composition {
        let mut comp = Composition::blank("proj-1", "Mix Demo");
        comp.tracks = vec![
            CompositionTrack {
                track_id: "track-v1".to_owned(),
                name: "V1".to_owned(),
                locked: false,
                visible: true,
                muted: false,
            },
            CompositionTrack {
                track_id: "track-a1".to_owned(),
                name: "Voix".to_owned(),
                locked: false,
                visible: true,
                muted: false,
            },
            CompositionTrack {
                track_id: "track-a2".to_owned(),
                name: "Musique".to_owned(),
                locked: false,
                visible: true,
                muted: false,
            },
        ];
        comp.assets = vec![
            CompositionAsset {
                asset_id: "img-1".to_owned(),
                kind: CompositionAssetKind::Image,
                name: "a.png".to_owned(),
                path: "a.png".to_owned(),
                sha256: "0".repeat(64),
                duration_us: 5_000_000,
                width: 1920,
                height: 1080,
                fps_num: 30,
                fps_den: 1,
                waveform_path: None,
                source_path: None,
            },
            CompositionAsset {
                asset_id: "aud-v".to_owned(),
                kind: CompositionAssetKind::Audio,
                name: "v.wav".to_owned(),
                path: "v.wav".to_owned(),
                sha256: "1".repeat(64),
                duration_us: 12_000_000,
                width: 0,
                height: 0,
                fps_num: 48_000,
                fps_den: 1,
                waveform_path: None,
                source_path: None,
            },
            CompositionAsset {
                asset_id: "aud-m".to_owned(),
                kind: CompositionAssetKind::Audio,
                name: "m.wav".to_owned(),
                path: "m.wav".to_owned(),
                sha256: "2".repeat(64),
                duration_us: 12_000_000,
                width: 0,
                height: 0,
                fps_num: 48_000,
                fps_den: 1,
                waveform_path: None,
                source_path: None,
            },
        ];
        comp.image_clips = vec![
            ImageClip {
                clip_id: "ic-1".to_owned(),
                asset_id: "img-1".to_owned(),
                track_id: "track-v1".to_owned(),
                start_us: 0,
                duration_us: 5_000_000,
                design_frame_id: None,
                scene_id: None,
                auto_timing: false,
            },
            ImageClip {
                clip_id: "ic-2".to_owned(),
                asset_id: "img-1".to_owned(),
                track_id: "track-v1".to_owned(),
                start_us: 5_000_000,
                duration_us: 5_000_000,
                design_frame_id: None,
                scene_id: None,
                auto_timing: false,
            },
            ImageClip {
                clip_id: "ic-3".to_owned(),
                asset_id: "img-1".to_owned(),
                track_id: "track-v1".to_owned(),
                start_us: 10_000_000,
                duration_us: 2_000_000,
                design_frame_id: None,
                scene_id: None,
                auto_timing: false,
            },
        ];
        comp.audio_clips = vec![
            AudioClip {
                clip_id: "vo-1".to_owned(),
                asset_id: "aud-v".to_owned(),
                track_id: "track-a1".to_owned(),
                kind: AudioClipKind::Voiceover,
                start_us: 0,
                source_in_us: 0,
                duration_us: 12_000_000,
                gain: 1.0,
                fade_in_us: 0,
                fade_out_us: 0,
                narration_text: "Voix".to_owned(),
                voiceover_generation: None,
            },
            AudioClip {
                clip_id: "mu-1".to_owned(),
                asset_id: "aud-m".to_owned(),
                track_id: "track-a2".to_owned(),
                kind: AudioClipKind::Music,
                start_us: 0,
                source_in_us: 0,
                duration_us: 12_000_000,
                gain: 0.7,
                fade_in_us: 0,
                fade_out_us: 0,
                narration_text: String::new(),
                voiceover_generation: None,
            },
        ];
        comp
    }

    fn base_req(dry_run: bool) -> SoundDesignRequest {
        SoundDesignRequest {
            project_id: "proj-1".to_owned(),
            composition_id: "comp-1".to_owned(),
            expected_revision: 0,
            enable_music_ducking: true,
            duck_target_gain: 0.22,
            music_fade_in_ms: 800,
            music_fade_out_ms: 1200,
            add_sfx_accents: true,
            sfx_density: "balanced".to_owned(),
            sfx_gain: 0.62,
            max_sfx_count: 24,
            overwrite_existing_sfx: false,
            dry_run,
        }
    }

    #[test]
    fn applies_music_ducking_fades_and_spaced_sfx_accents() {
        let dir = std::env::temp_dir().join(format!("tc_sd_test_{}", uuid::Uuid::new_v4().simple()));
        let mut comp = sample_composition();
        let out = plan_and_apply_sound_design(&mut comp, &dir, &base_req(false), false)
            .expect("sound-design should succeed");
        assert_eq!(out.ducking_edits_applied, 1);
        assert_eq!(out.music_fades_updated, 1);
        assert_eq!(out.sfx_clips_inserted, 2);
        let mu = comp.audio_clips.iter().find(|a| a.clip_id == "mu-1").unwrap();
        assert_eq!(mu.fade_in_us, 800_000);
        assert_eq!(mu.fade_out_us, 1_200_000);
        assert!(comp.audio_clips.iter().filter(|a| a.kind == AudioClipKind::Effect).all(|a| (a.gain - 0.62).abs() < 0.001));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sound_design_is_idempotent_without_overwrite() {
        let dir = std::env::temp_dir().join(format!("tc_sd_idem_{}", uuid::Uuid::new_v4().simple()));
        let mut comp = sample_composition();
        let first = plan_and_apply_sound_design(&mut comp, &dir, &base_req(false), false).unwrap();
        assert!(first.sfx_clips_inserted > 0);
        let second = plan_and_apply_sound_design(&mut comp, &dir, &base_req(false), false).unwrap();
        assert_eq!(second.sfx_clips_inserted, 0);
        assert_eq!(second.music_fades_updated, 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sound_design_dry_run_does_not_mutate_composition_or_write_files() {
        let dir = std::env::temp_dir().join(format!("tc_sd_dry_{}", uuid::Uuid::new_v4().simple()));
        let mut comp = sample_composition();
        let before_audio = comp.audio_clips.len();
        let out = plan_and_apply_sound_design(&mut comp, &dir, &base_req(true), false).unwrap();
        assert!(out.dry_run);
        assert_eq!(out.sfx_cues_planned, 2);
        assert_eq!(out.sfx_clips_inserted, 0);
        assert_eq!(comp.audio_clips.len(), before_audio);
        assert!(!dir.exists());
    }
}
