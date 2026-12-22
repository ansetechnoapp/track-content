//! Pack Local SFX Documentaire CC0 Procédural — v2 Tactile Multi-Couches (Lot X4 + Lot MC2).

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use sha2::{Digest, Sha256};

use super::composition::{
    AudioClip, Composition, CompositionAsset, CompositionAssetKind, CompositionTrack,
};

pub const SFX_PACK_VERSION: &str = "sfx-v2";
const SFX_VERSION_MARKER: &str = ".sfx-version";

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

struct BiquadState {
    x1: f64,
    x2: f64,
    y1: f64,
    y2: f64,
}

impl BiquadState {
    fn new() -> Self {
        Self { x1: 0.0, x2: 0.0, y1: 0.0, y2: 0.0 }
    }

    fn process_bandpass(&mut self, input: f64, freq_hz: f64, q: f64, sr: f64) -> f64 {
        let w0 = std::f64::consts::TAU * (freq_hz.clamp(30.0, sr * 0.44) / sr);
        let alpha = w0.sin() / (2.0 * q.max(0.25));
        let cos_w0 = w0.cos();
        let b0 = alpha;
        let b1 = 0.0;
        let b2 = -alpha;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha;
        let y = (b0 * input + b1 * self.x1 + b2 * self.x2 - a1 * self.y1 - a2 * self.y2) / a0;
        self.x2 = self.x1;
        self.x1 = input;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }

    fn process_highpass(&mut self, input: f64, freq_hz: f64, q: f64, sr: f64) -> f64 {
        let w0 = std::f64::consts::TAU * (freq_hz.clamp(40.0, sr * 0.44) / sr);
        let alpha = w0.sin() / (2.0 * q.max(0.3));
        let cos_w0 = w0.cos();
        let b0 = (1.0 + cos_w0) * 0.5;
        let b1 = -(1.0 + cos_w0);
        let b2 = (1.0 + cos_w0) * 0.5;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha;
        let y = (b0 * input + b1 * self.x1 + b2 * self.x2 - a1 * self.y1 - a2 * self.y2) / a0;
        self.x2 = self.x1;
        self.x1 = input;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

pub fn synthesize_sfx_wav_bytes(slug: &str) -> Result<Vec<u8>, String> {
    let preset = find_sfx_preset(slug).ok_or_else(|| format!("SFX inconnu: {slug}"))?;
    let sample_rate: u32 = 48_000;
    let sr = sample_rate as f64;
    let num_samples = ((preset.duration_sec * sr).round() as usize).max(480);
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

    let mut seed: u64 = 0x9E37_79B9_7F4A_7C15
        ^ slug
            .bytes()
            .fold(0u64, |a, b| a.wrapping_mul(31).wrapping_add(b as u64));
    let tau = std::f64::consts::TAU;
    let mut samples = vec![0.0f64; num_samples];

    let mut bp1 = BiquadState::new();
    let mut bp2 = BiquadState::new();
    let mut hp1 = BiquadState::new();
    let mut phase1 = 0.0f64;
    let mut phase2 = 0.0f64;
    let mut phase3 = 0.0f64;
    // Pink noise Paul Kellet state (for warm room_tone_doc)
    let mut pk = [0.0f64; 7];

    for (i, slot_out) in samples.iter_mut().enumerate() {
        let t = i as f64 / sr;
        let p = i as f64 / num_samples as f64;
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let white = ((seed >> 33) as f64 / (u32::MAX as f64)) * 2.0 - 1.0;

        let raw = match slug {
            "pop_badge" => {
                // Crisp CodeHead-style organic wooden/bubble pop: fast upward pitch snap + tactile click
                let f = 210.0 + 560.0 * (1.0 - (-t * 48.0).exp());
                phase1 += tau * f / sr;
                phase2 += tau * (f * 2.04) / sr;
                let body = (phase1.sin() * 0.78 + phase2.sin() * 0.22) * (-t * 28.0).exp();
                let click = hp1.process_highpass(white, 2400.0, 0.9, sr) * (-t * 190.0).exp() * 0.55;
                (body * 1.15 + click).tanh()
            }
            "click_ui" => {
                // Tight mechanical UI switch click: sharp 3.6 kHz transient + short 1.6 kHz wood resonance
                let snap = hp1.process_highpass(white, 3400.0, 1.1, sr) * (-t * 260.0).exp();
                let body = bp1.process_bandpass(white, 1650.0, 4.0, sr) * (-t * 95.0).exp() * 2.2;
                phase1 += tau * (1850.0 * (-t * 35.0).exp() + 420.0) / sr;
                let thump = phase1.sin() * (-t * 110.0).exp() * 0.45;
                ((snap * 1.4 + body + thump) * 1.25).tanh()
            }
            "whoosh_soft" | "whoosh_fast" => {
                let bell = (std::f64::consts::PI * p).sin().powf(1.35);
                let sweep = if slug == "whoosh_fast" {
                    320.0 + 2800.0 * (std::f64::consts::PI * p).sin().powf(1.5)
                } else {
                    220.0 + 1850.0 * (std::f64::consts::PI * p).sin().powf(1.8)
                };
                let air = bp1.process_bandpass(white, sweep, 1.6, sr) * 2.6;
                let low = bp2.process_bandpass(white, 160.0 + 180.0 * bell, 1.1, sr) * 1.6;
                ((air + low * 0.55) * bell).tanh()
            }
            "paper_flip" => {
                let f1 = (std::f64::consts::PI * p).sin().powf(1.1);
                let flutter = 0.65 + 0.35 * (tau * 26.0 * t).sin().abs();
                let crisp = bp1.process_bandpass(white, 2400.0 + 900.0 * p, 1.4, sr) * 2.4;
                let body = bp2.process_bandpass(white, 680.0, 1.2, sr) * 1.2;
                ((crisp + body * 0.45) * f1 * flutter).tanh()
            }
            "hit_editorial" => {
                let f_sub = 165.0 * (-t * 24.0).exp() + 52.0;
                phase1 += tau * f_sub / sr;
                phase2 += tau * (f_sub * 2.0) / sr;
                let sub = (phase1.sin() * 0.8 + phase2.sin() * 0.25) * (-t * 7.5).exp();
                let punch = bp1.process_bandpass(white, 1750.0, 1.2, sr) * (-t * 65.0).exp() * 2.4;
                let crack = hp1.process_highpass(white, 3800.0, 0.8, sr) * (-t * 160.0).exp() * 0.8;
                ((sub + punch + crack) * 1.3).tanh()
            }
            "boom_sub" => {
                let f_sub = 98.0 * (-t * 5.2).exp() + 34.0;
                phase1 += tau * f_sub / sr;
                phase2 += tau * (f_sub * 2.0) / sr;
                let sub = (phase1.sin() * 0.85 + phase2.sin() * 0.22) * (-t * 2.9).exp();
                let impact = bp1.process_bandpass(white, 420.0, 0.9, sr) * (-t * 22.0).exp() * 1.8;
                ((sub + impact) * 1.25).tanh()
            }
            "camera_shutter" => {
                // Realistic 2-impulse mechanical shutter: mirror lift (0 ms) + curtain snap (52 ms)
                let e1 = (-t * 150.0).exp();
                let t2 = (t - 0.052).max(0.0);
                let e2 = if t >= 0.052 { (-t2 * 130.0).exp() } else { 0.0 };
                let s1 = bp1.process_bandpass(white, 2900.0, 1.8, sr) * e1 * 2.6;
                let s2 = bp2.process_bandpass(white, 1950.0, 2.2, sr) * e2 * 2.2;
                let metallic = (tau * 4100.0 * t).sin() * (e1 * 0.25 + e2 * 0.2);
                ((s1 + s2 + metallic) * 1.2).tanh()
            }
            "typewriter_burst" => {
                let hits = [0.005, 0.105, 0.195, 0.305, 0.410, 0.515];
                let mut acc = 0.0;
                for (k, &h_t) in hits.iter().enumerate() {
                    if t >= h_t {
                        let dt = t - h_t;
                        let env = (-dt * 125.0).exp();
                        let pitch = 1500.0 + (k as f64) * 140.0;
                        acc += (white * 0.7 + (tau * pitch * dt).sin() * 0.3) * env;
                    }
                }
                let shaped = bp1.process_bandpass(acc, 2300.0, 1.1, sr) * 2.2 + acc * 0.45;
                (shaped * 1.15).tanh()
            }
            "glitch_micro" => {
                let gate = if ((t * 42.0).floor() as i64) % 2 == 0 { 1.0 } else { 0.25 };
                let fm = (tau * (420.0 + 1800.0 * (tau * 68.0 * t).sin()) * t).sin();
                let grit = hp1.process_highpass(white, 2600.0, 1.2, sr);
                let env = (-t * 14.0).exp();
                ((fm * 0.55 + grit * 0.65) * gate * env * 1.3).tanh()
            }
            "chime_insight" => {
                // Warm glassy triad (C6 + G6 + E7) with gentle shimmer
                phase1 += tau * 1046.5 / sr;
                phase2 += tau * 1567.98 / sr;
                phase3 += tau * 2637.02 / sr;
                let c1 = phase1.sin() * (-t * 4.2).exp();
                let c2 = if t > 0.04 {
                    phase2.sin() * (-(t - 0.04) * 5.2).exp()
                } else {
                    0.0
                };
                let c3 = if t > 0.08 {
                    phase3.sin() * (-(t - 0.08) * 7.5).exp()
                } else {
                    0.0
                };
                (c1 * 0.55 + c2 * 0.35 + c3 * 0.18).tanh()
            }
            "riser_tension" => {
                let rise = p.powf(1.55);
                let f = 75.0 + 460.0 * p * p;
                phase1 += tau * f / sr;
                phase2 += tau * (f * 1.5) / sr;
                let air = bp1.process_bandpass(white, 300.0 + 3600.0 * rise, 2.2, sr) * 2.0;
                let tone = phase1.sin() * 0.5 + phase2.sin() * 0.25;
                ((tone * 0.55 + air * 0.65) * rise).tanh()
            }
            "room_tone_doc" => {
                pk[0] = 0.99886 * pk[0] + white * 0.0555179;
                pk[1] = 0.99332 * pk[1] + white * 0.0750759;
                pk[2] = 0.96900 * pk[2] + white * 0.1538520;
                pk[3] = 0.86650 * pk[3] + white * 0.3104856;
                pk[4] = 0.55000 * pk[4] + white * 0.5329522;
                pk[5] = -0.7616 * pk[5] - white * 0.0168980;
                let pink = (pk[0] + pk[1] + pk[2] + pk[3] + pk[4] + pk[5] + pk[6] + white * 0.5362) * 0.11;
                pk[6] = white * 0.115926;
                pink * 0.032 // ~ -30 dBFS warm studio bed
            }
            "drone_pulse" => {
                let lfo = 0.45 + 0.55 * (0.5 + 0.5 * (tau * 0.75 * t).sin());
                phase1 += tau * 55.0 / sr;
                phase2 += tau * 82.41 / sr;
                phase3 += tau * 110.2 / sr;
                (phase1.sin() * 0.55 + phase2.sin() * 0.28 + phase3.sin() * 0.18) * lfo * 0.22
            }
            _ => 0.0,
        };

        // Fast 0.3 ms attack on percussive/UI hits so transients stay crisp and audible
        let fast_transient = matches!(
            slug,
            "pop_badge" | "click_ui" | "hit_editorial" | "camera_shutter" | "typewriter_burst" | "glitch_micro"
        );
        let fade_in_samples = if fast_transient { 14.0 } else { 240.0 };
        let fade_out_samples = if fast_transient { 120.0 } else { 480.0 };
        let fade_in = (i as f64 / fade_in_samples).min(1.0);
        let fade_out = ((num_samples - 1 - i) as f64 / fade_out_samples).min(1.0);
        *slot_out = raw * fade_in * fade_out;
    }

    // Peak-normalize transient/UI/impact/transition SFX to -1.5 dBFS (0.84) for consistent punch
    let is_ambient = matches!(slug, "room_tone_doc" | "drone_pulse");
    let peak = samples
        .iter()
        .fold(0.0f64, |m, &x| m.max(x.abs()));
    let gain = if !is_ambient && peak > 1e-6 {
        0.84 / peak
    } else {
        1.0
    };

    for s in samples {
        let clamped = (s * gain).clamp(-0.95, 0.95);
        let pcm = (clamped * i16::MAX as f64).round() as i16;
        buf.extend_from_slice(&pcm.to_le_bytes());
    }

    Ok(buf)
}

pub fn materialize_sfx_in_dir(dir: &Path, slug: &str) -> Result<PathBuf, String> {
    fs::create_dir_all(dir).map_err(|e| format!("create sfx dir: {e}"))?;
    let version_file = dir.join(SFX_VERSION_MARKER);
    let version_matches = fs::read_to_string(&version_file)
        .map(|s| s.trim() == SFX_PACK_VERSION)
        .unwrap_or(false);
    if !version_matches {
        // Invalidate stale v1 sine WAVs so all presets upgrade cleanly to v2 tactile audio
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.extension().and_then(|e| e.to_str()) == Some("wav") {
                    let _ = fs::remove_file(p);
                }
            }
        }
        let _ = fs::write(&version_file, SFX_PACK_VERSION.as_bytes());
    }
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
        "gain": 0.72,
        "fade_in_us": 0,
        "fade_out_us": 15_000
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

    #[test]
    fn v2_tactile_sfx_has_audible_peak_and_upgrades_legacy_cache() {
        for slug in ["pop_badge", "click_ui", "hit_editorial", "camera_shutter", "whoosh_soft"] {
            let wav = synthesize_sfx_wav_bytes(slug).expect("synth v2");
            let mut max_abs: i32 = 0;
            for chunk in wav[44..].chunks_exact(2) {
                let sample = i16::from_le_bytes([chunk[0], chunk[1]]) as i32;
                max_abs = max_abs.max(sample.abs());
            }
            // Normalized near -1.5 dBFS (~27500 / 32767)
            assert!(
                max_abs > 22_000,
                "SFX {slug} should have crisp audible peak (>22000), got {max_abs}"
            );
        }

        let dir = std::env::temp_dir().join(format!("tc_sfx_v2_mig_{}", uuid::Uuid::new_v4().simple()));
        fs::create_dir_all(&dir).unwrap();
        let legacy_path = dir.join("pop_badge.wav");
        fs::write(&legacy_path, vec![0u8; 100]).unwrap();
        let upgraded = materialize_sfx_in_dir(&dir, "pop_badge").expect("upgrade v2");
        assert!(fs::metadata(&upgraded).unwrap().len() > 10_000);
        assert_eq!(
            fs::read_to_string(dir.join(SFX_VERSION_MARKER)).unwrap().trim(),
            SFX_PACK_VERSION
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
