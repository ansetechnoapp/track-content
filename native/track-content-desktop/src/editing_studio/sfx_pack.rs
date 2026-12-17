//! Pack Local SFX Documentaire CC0 Procédural (Lot X4 — T14).

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use sha2::{Digest, Sha256};

use super::composition::{
    AudioClip, Composition, CompositionAsset, CompositionAssetKind, CompositionTrack,
};

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SfxPresetInfo {
    pub slug: &'static str,
    pub category: &'static str,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub duration_sec: f64,
    pub tags: &'static [&'static str],
    pub pill: &'static str,
}

const SFX_CATALOG: &[SfxPresetInfo] = &[
    SfxPresetInfo { slug: "whoosh_soft", category: "Transitions", title: "Whoosh Doux", subtitle: "Transition fluide documentaire", duration_sec: 0.55, tags: &["transition", "whoosh", "doux"], pill: "WHOOSH" },
    SfxPresetInfo { slug: "whoosh_fast", category: "Transitions", title: "Whoosh Rapide", subtitle: "Passage vif entre plans", duration_sec: 0.35, tags: &["transition", "whoosh", "rapide"], pill: "SWISH" },
    SfxPresetInfo { slug: "riser_tension", category: "Transitions", title: "Riser Tension", subtitle: "Montée progressive avant révélation", duration_sec: 2.20, tags: &["transition", "riser", "tension"], pill: "RISER" },
    SfxPresetInfo { slug: "boom_sub", category: "Impacts & Tension", title: "Impact Sub-Bass", subtitle: "Impact grave cinématique", duration_sec: 1.10, tags: &["impact", "boom", "sub"], pill: "BOOM" },
    SfxPresetInfo { slug: "hit_editorial", category: "Impacts & Tension", title: "Hit Éditorial", subtitle: "Accent sec sur titre clé", duration_sec: 0.45, tags: &["impact", "hit", "titre"], pill: "HIT" },
    SfxPresetInfo { slug: "glitch_micro", category: "Impacts & Tension", title: "Micro-Glitch Data", subtitle: "Artefact numérique court", duration_sec: 0.28, tags: &["glitch", "data", "tech"], pill: "GLITCH" },
    SfxPresetInfo { slug: "pop_badge", category: "UI & Data", title: "Pop Badge", subtitle: "Apparition pastille ou bulle", duration_sec: 0.18, tags: &["ui", "pop", "badge"], pill: "POP" },
    SfxPresetInfo { slug: "click_ui", category: "UI & Data", title: "Clic Interface", subtitle: "Clic sec minimaliste", duration_sec: 0.09, tags: &["ui", "clic", "interface"], pill: "CLIC" },
    SfxPresetInfo { slug: "typewriter_burst", category: "UI & Data", title: "Frappe Terminal", subtitle: "Rafale clavier mécanique", duration_sec: 0.65, tags: &["ui", "clavier", "terminal"], pill: "TYPE" },
    SfxPresetInfo { slug: "paper_flip", category: "UI & Data", title: "Feuilletage Dossier", subtitle: "Page tournée ou archive", duration_sec: 0.42, tags: &["ui", "papier", "archive"], pill: "PAPER" },
    SfxPresetInfo { slug: "camera_shutter", category: "UI & Data", title: "Déclencheur Photo", subtitle: "Capture instantanée", duration_sec: 0.25, tags: &["ui", "photo", "capture"], pill: "SNAP" },
    SfxPresetInfo { slug: "chime_insight", category: "UI & Data", title: "Note Insight", subtitle: "Signal harmonique positif", duration_sec: 0.75, tags: &["ui", "note", "insight"], pill: "CHIME" },
    SfxPresetInfo { slug: "room_tone_doc", category: "Ambiances", title: "Room Tone Studio", subtitle: "Souffle neutre de raccord", duration_sec: 4.00, tags: &["ambiance", "room", "studio"], pill: "ROOM" },
    SfxPresetInfo { slug: "drone_pulse", category: "Ambiances", title: "Nappe Grave Pulsée", subtitle: "Fond tension documentaire", duration_sec: 4.00, tags: &["ambiance", "drone", "nappe"], pill: "DRONE" },
];

pub fn sfx_catalog() -> &'static [SfxPresetInfo] {
    SFX_CATALOG
}

pub fn find_sfx_preset(slug: &str) -> Option<&'static SfxPresetInfo> {
    SFX_CATALOG.iter().find(|p| p.slug == slug.trim())
}

pub fn synthesize_sfx_wav_bytes(slug: &str) -> Result<Vec<u8>, String> {
    let preset = find_sfx_preset(slug).ok_or_else(|| format!("SFX inconnu: {slug}"))?;
    let sample_rate: u32 = 48_000;
    let num_samples = ((preset.duration_sec * sample_rate as f64).round() as usize).max(480);
    let data_bytes = (num_samples * 2) as u32;
    let mut buf = Vec::with_capacity(44 + data_bytes as usize);

    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&sample_rate.to_le_bytes());
    buf.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    buf.extend_from_slice(&2u16.to_le_bytes());
    buf.extend_from_slice(&16u16.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());

    let mut seed: u64 = 0x9E37_79B9_7F4A_7C15 ^ (slug.bytes().fold(0u64, |a, b| a.wrapping_mul(31).wrapping_add(b as u64)));
    let mut lp = 0.0f64;
    let tau = std::f64::consts::TAU;
    let max_amp = 0.707f64; // <= -3 dBFS

    for i in 0..num_samples {
        let t = i as f64 / sample_rate as f64;
        let p = i as f64 / num_samples as f64;
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let noise = ((seed >> 33) as f64 / (u32::MAX as f64)) * 2.0 - 1.0;

        let raw = match slug {
            "whoosh_soft" | "whoosh_fast" | "paper_flip" => {
                let env = (std::f64::consts::PI * p).sin().powf(1.4);
                let cutoff = if slug == "paper_flip" { 0.25 } else { 0.08 + 0.15 * (1.0 - (p - 0.5).abs() * 2.0) };
                lp += cutoff * (noise - lp);
                lp * env * 0.85
            }
            "riser_tension" => {
                let freq = 65.0 + 380.0 * p * p;
                (tau * freq * t).sin() * p.powf(1.3) * 0.65
            }
            "boom_sub" | "hit_editorial" => {
                let freq = if slug == "boom_sub" { 110.0 * (-3.5 * t).exp() + 36.0 } else { 180.0 * (-12.0 * t).exp() + 55.0 };
                let env = (-4.0 * p).exp();
                ((tau * freq * t).sin() + 0.2 * noise * (-18.0 * p).exp()) * env * 0.9
            }
            "glitch_micro" | "click_ui" | "camera_shutter" | "typewriter_burst" => {
                let burst = if slug == "typewriter_burst" {
                    let slot = (t * 14.0).fract();
                    if slot < 0.18 { (-25.0 * slot).exp() } else { 0.0 }
                } else {
                    (-16.0 * p).exp()
                };
                (noise * 0.6 + (tau * 1400.0 * t).sin() * 0.4) * burst * 0.8
            }
            "pop_badge" | "chime_insight" => {
                let f1 = if slug == "pop_badge" { 520.0 + 260.0 * p } else { 660.0 };
                let f2 = if slug == "chime_insight" { 990.0 } else { f1 * 1.5 };
                let env = (-5.5 * p).exp();
                ((tau * f1 * t).sin() * 0.7 + (tau * f2 * t).sin() * 0.3) * env * 0.75
            }
            "room_tone_doc" => {
                lp += 0.04 * (noise - lp);
                lp * 0.0125 // ~ -38 dBFS
            }
            "drone_pulse" => {
                let pulse = 0.5 + 0.5 * (tau * 1.25 * t).sin();
                ((tau * 55.0 * t).sin() * 0.6 + (tau * 110.0 * t).sin() * 0.25) * (0.35 + 0.45 * pulse) * 0.5
            }
            _ => 0.0,
        };

        let fade_in = (i as f64 / 240.0).min(1.0);
        let fade_out = ((num_samples - 1 - i) as f64 / 240.0).min(1.0);
        let sample = (raw * fade_in * fade_out * max_amp).clamp(-0.707, 0.707);
        let pcm = (sample * i16::MAX as f64).round() as i16;
        buf.extend_from_slice(&pcm.to_le_bytes());
    }

    Ok(buf)
}

pub fn materialize_sfx_in_dir(dir: &Path, slug: &str) -> Result<PathBuf, String> {
    fs::create_dir_all(dir).map_err(|e| format!("create sfx dir: {e}"))?;
    let path = dir.join(format!("{slug}.wav"));
    let needs_write = fs::metadata(&path).map(|m| m.len() < 44).unwrap_or(true);
    if needs_write {
        let bytes = synthesize_sfx_wav_bytes(slug)?;
        fs::write(&path, bytes).map_err(|e| format!("write sfx wav: {e}"))?;
    }
    Ok(path)
}

pub fn materialize_sfx_file(project_id: &str, slug: &str) -> Result<PathBuf, String> {
    let dir = match crate::editing_studio::proxies::resolve_canonical_project_dir(project_id) {
        Ok(proj_dir) => proj_dir.join("media").join("sfx_cc0"),
        Err(_) => std::env::temp_dir().join("tc_sfx_cc0"),
    };
    materialize_sfx_in_dir(&dir, slug)
}

pub fn apply_sfx_to_composition_in_dir(
    comp: &mut Composition,
    cache_dir: &Path,
    slug: &str,
    playhead_us: i64,
) -> Result<String, String> {
    let preset = find_sfx_preset(slug).ok_or_else(|| format!("SFX inconnu: {slug}"))?;
    let path = materialize_sfx_in_dir(cache_dir, slug)?;
    let bytes = fs::read(&path).map_err(|e| format!("read sfx: {e}"))?;
    let sha = format!("{:x}", Sha256::digest(&bytes));
    let dur_us = (preset.duration_sec * 1_000_000.0).round() as i64;
    let path_str = path.to_string_lossy().to_string();

    let asset_id = if let Some(existing) = comp.assets.iter().find(|a| a.path == path_str) {
        existing.asset_id.clone()
    } else {
        let aid = format!("asset_sfx_{}", slug);
        comp.assets.push(CompositionAsset {
            asset_id: aid.clone(),
            kind: CompositionAssetKind::Audio,
            name: format!("sfx_{}.wav", slug),
            path: path_str,
            sha256: sha,
            duration_us: dur_us,
            width: 0,
            height: 0,
            fps_num: 48_000,
            fps_den: 1,
            waveform_path: None,
            source_path: None,
        });
        aid
    };

    let track_id = if let Some(t) = comp.tracks.iter().find(|t| t.name.eq_ignore_ascii_case("SFX")) {
        t.track_id.clone()
    } else {
        let tid = format!("track_{}", uuid::Uuid::new_v4().simple());
        comp.tracks.push(CompositionTrack {
            track_id: tid.clone(),
            name: "SFX".to_string(),
            locked: false,
            visible: true,
            muted: false,
        });
        tid
    };

    let clip_id = format!("clip_{}", uuid::Uuid::new_v4().simple());
    let audio: AudioClip = serde_json::from_value(serde_json::json!({
        "clip_id": clip_id,
        "track_id": track_id,
        "asset_id": asset_id,
        "kind": "effect",
        "start_us": playhead_us.max(0),
        "duration_us": dur_us,
        "source_in_us": 0,
        "gain": 0.85,
        "fade_in_us": 10_000,
        "fade_out_us": 30_000
    }))
    .map_err(|e| format!("build sfx audio clip: {e}"))?;
    comp.audio_clips.push(audio);
    Ok(clip_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_has_14_entries_and_wav_header_is_valid() {
        assert_eq!(sfx_catalog().len(), 14);
        let wav = synthesize_sfx_wav_bytes("whoosh_soft").expect("wav");
        assert!(wav.len() > 44);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
    }

    #[test]
    fn unknown_slug_returns_error() {
        assert!(synthesize_sfx_wav_bytes("unknown_sfx_xyz").is_err());
    }

    #[test]
    fn apply_sfx_adds_asset_and_clip_on_sfx_track() {
        let dir = std::env::temp_dir().join(format!("tc_sfx_test_{}", uuid::Uuid::new_v4().simple()));
        let mut comp = Composition::blank("proj_1", "Demo");
        let cid = apply_sfx_to_composition_in_dir(&mut comp, &dir, "pop_badge", 2_000_000)
            .expect("apply sfx");
        assert!(!cid.is_empty());
        assert_eq!(comp.audio_clips.len(), 1);
        assert_eq!(comp.audio_clips[0].start_us, 2_000_000);
        assert!(comp.tracks.iter().any(|t| t.name == "SFX"));
        let _ = fs::remove_dir_all(&dir);
    }
}
