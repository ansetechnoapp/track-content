use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use super::animation::{CompositionKeyframe, validate_keyframes};
use super::store::Version;

pub const COMPOSITION_SCHEMA_VERSION: u32 = 6;
pub const MAX_COMPOSITION_DURATION_US: i64 = 6 * 60 * 60 * 1_000_000;
pub const MIN_VIDEO_PLAYBACK_RATE: f64 = 0.25;
pub const MAX_VIDEO_PLAYBACK_RATE: f64 = 4.0;
const MAX_CLIPS: usize = 10_000;
pub const MAX_COMPOSITION_TRACKS: usize = 32;
pub const DEFAULT_TRACK_ID: &str = "track-1";

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CompositionAssetKind {
    Image,
    Video,
    Audio,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct CompositionTrack {
    pub track_id: String,
    pub name: String,
    #[serde(default)]
    pub locked: bool,
    #[serde(default = "track_visible_by_default")]
    pub visible: bool,
    #[serde(default)]
    pub muted: bool,
}

fn track_visible_by_default() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct CompositionAsset {
    pub asset_id: String,
    pub kind: CompositionAssetKind,
    pub name: String,
    pub path: String,
    pub sha256: String,
    pub duration_us: i64,
    #[serde(default)]
    pub width: u32,
    #[serde(default)]
    pub height: u32,
    #[serde(default)]
    pub fps_num: u32,
    #[serde(default = "one")]
    pub fps_den: u32,
    #[serde(default)]
    pub waveform_path: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct VideoClip {
    pub clip_id: String,
    pub asset_id: String,
    #[serde(default)]
    pub track_id: String,
    pub start_us: i64,
    pub source_in_us: i64,
    pub duration_us: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ImageClip {
    pub clip_id: String,
    pub asset_id: String,
    #[serde(default)]
    pub track_id: String,
    pub start_us: i64,
    pub duration_us: i64,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TextAlignment {
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TextClip {
    pub clip_id: String,
    #[serde(default)]
    pub track_id: String,
    pub start_us: i64,
    pub duration_us: i64,
    pub text: String,
    pub font_size_px: f32,
    pub color_hex: String,
    pub x_percent: f32,
    pub y_percent: f32,
    pub alignment: TextAlignment,
    pub bold: bool,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AudioClipKind {
    Voiceover,
    Music,
    Effect,
}

impl AudioClipKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Voiceover => "Voix off",
            Self::Music => "Musique",
            Self::Effect => "Effet sonore",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AudioClip {
    pub clip_id: String,
    pub asset_id: String,
    #[serde(default)]
    pub track_id: String,
    pub kind: AudioClipKind,
    pub start_us: i64,
    pub source_in_us: i64,
    pub duration_us: i64,
    pub gain: f32,
    pub fade_in_us: i64,
    pub fade_out_us: i64,
    #[serde(default)]
    pub narration_text: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Composition {
    pub schema_version: u32,
    pub composition_id: String,
    pub project_id: String,
    pub revision: u64,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub fps_num: u32,
    pub fps_den: u32,
    pub assets: Vec<CompositionAsset>,
    #[serde(default)]
    pub tracks: Vec<CompositionTrack>,
    #[serde(default)]
    pub linked_clip_groups: Vec<Vec<String>>,
    #[serde(default)]
    pub video_playback_rates: BTreeMap<String, f64>,
    pub video_clips: Vec<VideoClip>,
    #[serde(default)]
    pub image_clips: Vec<ImageClip>,
    pub text_clips: Vec<TextClip>,
    pub audio_clips: Vec<AudioClip>,
    #[serde(default)]
    pub keyframes: Vec<CompositionKeyframe>,
    #[serde(default)]
    pub text_audio: super::TextAudioStudio,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

impl Composition {
    pub fn clip_exists(&self, clip_id: &str) -> bool {
        self.video_clips.iter().any(|clip| clip.clip_id == clip_id)
            || self.image_clips.iter().any(|clip| clip.clip_id == clip_id)
            || self.text_clips.iter().any(|clip| clip.clip_id == clip_id)
            || self.audio_clips.iter().any(|clip| clip.clip_id == clip_id)
    }

    pub fn linked_clip_group(&self, clip_id: &str) -> Option<&[String]> {
        self.linked_clip_groups
            .iter()
            .find(|group| group.iter().any(|member| member == clip_id))
            .map(Vec::as_slice)
    }

    pub fn link_clips(&mut self, first_id: &str, second_id: &str) -> Result<(), String> {
        if first_id == second_id {
            return Err("Choisis deux clips différents pour les lier.".into());
        }
        if !self.clip_exists(first_id) || !self.clip_exists(second_id) {
            return Err("Un des clips à lier n’existe plus dans ce montage.".into());
        }
        let mut combined = HashSet::from([first_id.to_owned(), second_id.to_owned()]);
        self.linked_clip_groups.retain(|group| {
            if group.iter().any(|member| combined.contains(member)) {
                combined.extend(group.iter().cloned());
                false
            } else {
                true
            }
        });
        let mut group = combined.into_iter().collect::<Vec<_>>();
        group.sort();
        self.linked_clip_groups.push(group);
        self.normalize_linked_clip_groups();
        Ok(())
    }

    pub fn unlink_clip(&mut self, clip_id: &str) -> bool {
        let Some(group) = self
            .linked_clip_groups
            .iter_mut()
            .find(|group| group.iter().any(|member| member == clip_id))
        else {
            return false;
        };
        group.retain(|member| member != clip_id);
        self.normalize_linked_clip_groups();
        true
    }

    pub fn attach_split_clip_to_linked_group(&mut self, original_id: &str, split_id: &str) {
        if let Some(group) = self
            .linked_clip_groups
            .iter_mut()
            .find(|group| group.iter().any(|member| member == original_id))
        {
            group.push(split_id.to_owned());
        }
        self.normalize_linked_clip_groups();
    }

    pub fn normalize_linked_clip_groups(&mut self) {
        let mut groups: Vec<HashSet<String>> = Vec::new();
        for members in std::mem::take(&mut self.linked_clip_groups) {
            let mut merged = members
                .into_iter()
                .filter(|member| self.clip_exists(member))
                .collect::<HashSet<_>>();
            if merged.len() < 2 {
                continue;
            }
            let mut index = 0;
            while index < groups.len() {
                if groups[index].iter().any(|member| merged.contains(member)) {
                    merged.extend(groups.remove(index));
                } else {
                    index += 1;
                }
            }
            groups.push(merged);
        }
        self.linked_clip_groups = groups
            .into_iter()
            .map(|group| {
                let mut members = group.into_iter().collect::<Vec<_>>();
                members.sort();
                members
            })
            .collect();
        self.linked_clip_groups
            .sort_by(|left, right| left[0].cmp(&right[0]));
    }

    pub fn blank(project_id: &str, name: &str) -> Self {
        let now = now_ms();
        Self {
            schema_version: COMPOSITION_SCHEMA_VERSION,
            composition_id: uuid::Uuid::new_v4().to_string(),
            project_id: project_id.to_owned(),
            revision: 0,
            name: name.to_owned(),
            width: 1920,
            height: 1080,
            fps_num: 30,
            fps_den: 1,
            assets: Vec::new(),
            tracks: vec![CompositionTrack {
                track_id: DEFAULT_TRACK_ID.into(),
                name: "Piste 1".into(),
                locked: false,
                visible: true,
                muted: false,
            }],
            linked_clip_groups: Vec::new(),
            video_playback_rates: BTreeMap::new(),
            video_clips: Vec::new(),
            image_clips: Vec::new(),
            text_clips: Vec::new(),
            audio_clips: Vec::new(),
            keyframes: Vec::new(),
            text_audio: super::TextAudioStudio::default(),
            created_at_ms: now,
            updated_at_ms: now,
        }
    }

    pub fn from_version(project_id: &str, version: &Version) -> Self {
        let mut composition = Self::blank(project_id, "Montage principal");
        let (width, height) = composition_canvas_size(version.width, version.height);
        let (fps_num, fps_den) = composition_frame_rate(version.fps_num, version.fps_den);
        let asset_id = uuid::Uuid::new_v4().to_string();
        composition.width = width;
        composition.height = height;
        composition.fps_num = fps_num;
        composition.fps_den = fps_den;
        composition.assets.push(CompositionAsset {
            asset_id: asset_id.clone(),
            kind: CompositionAssetKind::Video,
            name: format!("Rendu source · v{}", version.version_number),
            path: version.storage_path.clone(),
            sha256: version.sha256.clone(),
            duration_us: version.duration_us,
            width: version.width,
            height: version.height,
            fps_num: version.fps_num,
            fps_den: version.fps_den.max(1),
            waveform_path: None,
        });
        composition.video_clips.push(VideoClip {
            clip_id: uuid::Uuid::new_v4().to_string(),
            asset_id,
            track_id: DEFAULT_TRACK_ID.into(),
            start_us: 0,
            source_in_us: 0,
            duration_us: version.duration_us.max(1),
        });
        composition
    }

    pub fn migrate_legacy_schema(&mut self) -> Result<(), String> {
        match self.schema_version {
            1 => {
                let mut tracks = Vec::new();
                let mut next_track_number = 1_usize;
                let mut add_legacy_track = |has_clips: bool| {
                    if !has_clips {
                        return None;
                    }
                    let track_id = format!("track-{next_track_number}");
                    tracks.push(CompositionTrack {
                        track_id: track_id.clone(),
                        name: format!("Piste {next_track_number}"),
                        locked: false,
                        visible: true,
                        muted: false,
                    });
                    next_track_number += 1;
                    Some(track_id)
                };
                let video_track = add_legacy_track(!self.video_clips.is_empty());
                let text_track = add_legacy_track(!self.text_clips.is_empty());
                let audio_track = add_legacy_track(!self.audio_clips.is_empty());
                drop(add_legacy_track);
                if tracks.is_empty() {
                    tracks.push(CompositionTrack {
                        track_id: DEFAULT_TRACK_ID.into(),
                        name: "Piste 1".into(),
                        locked: false,
                        visible: true,
                        muted: false,
                    });
                }
                if let Some(track_id) = video_track {
                    for clip in &mut self.video_clips {
                        clip.track_id = track_id.clone();
                    }
                }
                if let Some(track_id) = text_track {
                    for clip in &mut self.text_clips {
                        clip.track_id = track_id.clone();
                    }
                }
                if let Some(track_id) = audio_track {
                    for clip in &mut self.audio_clips {
                        clip.track_id = track_id.clone();
                    }
                }
                self.tracks = tracks;
                self.schema_version = COMPOSITION_SCHEMA_VERSION;
            }
            2 | 3 | 4 | 5 => self.schema_version = COMPOSITION_SCHEMA_VERSION,
            COMPOSITION_SCHEMA_VERSION => {}
            _ => return Err("La version de cette composition n’est pas prise en charge.".into()),
        }
        Ok(())
    }

    pub fn add_track(&mut self) -> Option<String> {
        if self.tracks.len() >= MAX_COMPOSITION_TRACKS {
            return None;
        }
        let track_id = format!("track-{}", uuid::Uuid::new_v4());
        self.tracks.push(CompositionTrack {
            track_id: track_id.clone(),
            name: format!("Piste {}", self.tracks.len() + 1),
            locked: false,
            visible: true,
            muted: false,
        });
        Some(track_id)
    }

    pub fn track_index(&self, track_id: &str) -> Option<usize> {
        self.tracks
            .iter()
            .position(|track| track.track_id == track_id)
    }

    pub fn track_is_locked(&self, track_id: &str) -> bool {
        self.tracks
            .iter()
            .find(|track| track.track_id == track_id)
            .is_some_and(|track| track.locked)
    }

    pub fn track_is_visible(&self, track_id: &str) -> bool {
        self.tracks
            .iter()
            .find(|track| track.track_id == track_id)
            .is_none_or(|track| track.visible)
    }

    pub fn track_is_muted(&self, track_id: &str) -> bool {
        self.tracks
            .iter()
            .find(|track| track.track_id == track_id)
            .is_some_and(|track| track.muted)
    }

    pub fn track_has_clips(&self, track_id: &str) -> bool {
        self.video_clips
            .iter()
            .any(|clip| clip.track_id == track_id)
            || self
                .image_clips
                .iter()
                .any(|clip| clip.track_id == track_id)
            || self.text_clips.iter().any(|clip| clip.track_id == track_id)
            || self
                .audio_clips
                .iter()
                .any(|clip| clip.track_id == track_id)
    }

    pub fn track_id_for_clip(&self, clip_id: &str) -> Option<&str> {
        self.video_clips
            .iter()
            .find(|clip| clip.clip_id == clip_id)
            .map(|clip| clip.track_id.as_str())
            .or_else(|| {
                self.image_clips
                    .iter()
                    .find(|clip| clip.clip_id == clip_id)
                    .map(|clip| clip.track_id.as_str())
            })
            .or_else(|| {
                self.text_clips
                    .iter()
                    .find(|clip| clip.clip_id == clip_id)
                    .map(|clip| clip.track_id.as_str())
            })
            .or_else(|| {
                self.audio_clips
                    .iter()
                    .find(|clip| clip.clip_id == clip_id)
                    .map(|clip| clip.track_id.as_str())
            })
    }

    pub fn duration_us(&self) -> i64 {
        self.video_clips
            .iter()
            .map(|clip| clip.start_us.saturating_add(clip.duration_us))
            .chain(
                self.image_clips
                    .iter()
                    .map(|clip| clip.start_us.saturating_add(clip.duration_us)),
            )
            .chain(
                self.text_clips
                    .iter()
                    .map(|clip| clip.start_us.saturating_add(clip.duration_us)),
            )
            .chain(self.audio_clips.iter().map(|clip| {
                self.effective_audio_clip_start_us(&clip.clip_id, clip.start_us)
                    .saturating_add(clip.duration_us)
            }))
            .max()
            .unwrap_or(0)
    }

    pub fn video_playback_rate(&self, clip_id: &str) -> f64 {
        self.video_playback_rates
            .get(clip_id)
            .copied()
            .unwrap_or(1.0)
    }

    pub fn asset(&self, asset_id: &str) -> Option<&CompositionAsset> {
        self.assets.iter().find(|asset| asset.asset_id == asset_id)
    }

    pub fn video_clip_at(&self, time_us: i64) -> Option<(&VideoClip, &CompositionAsset)> {
        self.video_clips
            .iter()
            .filter(|clip| {
                time_us >= clip.start_us && time_us < clip.start_us.saturating_add(clip.duration_us)
            })
            .max_by_key(|clip| self.track_index(&clip.track_id).unwrap_or_default())
            .and_then(|clip| self.asset(&clip.asset_id).map(|asset| (clip, asset)))
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != COMPOSITION_SCHEMA_VERSION {
            return Err("La version de cette composition n’est pas prise en charge.".into());
        }
        if self.project_id.trim().is_empty() || self.composition_id.trim().is_empty() {
            return Err(
                "L’identifiant du projet et celui de la composition sont obligatoires.".into(),
            );
        }
        if self.name.trim().is_empty() || self.name.len() > 200 {
            return Err("Le nom de composition doit contenir de 1 à 200 caractères.".into());
        }
        if self.width == 0 || self.height == 0 || self.width > 8192 || self.height > 8192 {
            return Err(
                "La composition doit utiliser une résolution comprise entre 1 et 8192 px.".into(),
            );
        }
        if self.fps_num == 0 || self.fps_den == 0 || self.fps_num > self.fps_den.saturating_mul(120)
        {
            return Err("La cadence de la composition est invalide ou dépasse 120 i/s.".into());
        }
        if self.tracks.is_empty() || self.tracks.len() > MAX_COMPOSITION_TRACKS {
            return Err("La composition doit contenir entre une et 32 pistes.".into());
        }
        if self.assets.len() > MAX_CLIPS
            || self.video_clips.len()
                + self.image_clips.len()
                + self.text_clips.len()
                + self.audio_clips.len()
                > MAX_CLIPS
        {
            return Err("La composition dépasse la limite de 10 000 éléments.".into());
        }

        let mut track_ids = HashSet::with_capacity(self.tracks.len());
        for track in &self.tracks {
            if track.track_id.trim().is_empty() || !track_ids.insert(track.track_id.as_str()) {
                return Err("Chaque piste doit conserver un identifiant unique.".into());
            }
            if track.name.trim().is_empty() || track.name.len() > 80 {
                return Err("Le nom d’une piste doit contenir de 1 à 80 caractères.".into());
            }
        }

        let mut asset_ids = HashSet::with_capacity(self.assets.len());
        for asset in &self.assets {
            if asset.asset_id.trim().is_empty() || !asset_ids.insert(asset.asset_id.as_str()) {
                return Err(
                    "Chaque média de la composition doit avoir un identifiant unique.".into(),
                );
            }
            if asset.name.trim().is_empty() || asset.path.trim().is_empty() {
                return Err("Chaque média doit conserver son nom et son chemin source.".into());
            }
            if asset.sha256.len() != 64
                || !asset.sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
            {
                return Err(format!(
                    "L’empreinte du média « {} » est invalide.",
                    asset.name
                ));
            }
            if asset.duration_us <= 0 || asset.duration_us > MAX_COMPOSITION_DURATION_US {
                return Err(format!(
                    "La durée du média « {} » est invalide.",
                    asset.name
                ));
            }
            if asset.kind == CompositionAssetKind::Video
                && (asset.width == 0
                    || asset.height == 0
                    || asset.fps_num == 0
                    || asset.fps_den == 0)
            {
                return Err(format!(
                    "Les caractéristiques vidéo de « {} » sont incomplètes.",
                    asset.name
                ));
            }
            if asset.kind == CompositionAssetKind::Image && (asset.width == 0 || asset.height == 0)
            {
                return Err(format!(
                    "Les dimensions de l’image « {} » sont incomplètes.",
                    asset.name
                ));
            }
        }

        let mut clip_ids = HashSet::new();
        for (clip_id, rate) in &self.video_playback_rates {
            if !self.video_clips.iter().any(|clip| &clip.clip_id == clip_id) {
                return Err("Une vitesse de lecture pointe vers un clip vidéo absent.".into());
            }
            validate_video_playback_rate(*rate)?;
        }
        for clip in &self.video_clips {
            check_clip_id(&mut clip_ids, &clip.clip_id)?;
            check_track(&track_ids, &clip.track_id)?;
            check_range(clip.start_us, clip.source_in_us, clip.duration_us)?;
            let source_duration_us =
                scale_video_time_us(clip.duration_us, self.video_playback_rate(&clip.clip_id));
            check_asset(
                &self.assets,
                &clip.asset_id,
                CompositionAssetKind::Video,
                clip.source_in_us,
                source_duration_us,
            )?;
        }
        for clip in &self.image_clips {
            check_clip_id(&mut clip_ids, &clip.clip_id)?;
            check_track(&track_ids, &clip.track_id)?;
            if clip.start_us < 0
                || clip.duration_us <= 0
                || clip.start_us.saturating_add(clip.duration_us) > MAX_COMPOSITION_DURATION_US
            {
                return Err("Les bornes de durée de l’image sont invalides.".into());
            }
            check_asset(
                &self.assets,
                &clip.asset_id,
                CompositionAssetKind::Image,
                0,
                clip.duration_us,
            )?;
        }
        for clip in &self.text_clips {
            check_clip_id(&mut clip_ids, &clip.clip_id)?;
            check_track(&track_ids, &clip.track_id)?;
            if clip.start_us < 0
                || clip.duration_us <= 0
                || clip.start_us.saturating_add(clip.duration_us) > MAX_COMPOSITION_DURATION_US
            {
                return Err("Les bornes de durée du texte sont invalides.".into());
            }
            if clip.text.len() > 20_000 {
                return Err("Un texte de montage ne peut pas dépasser 20 000 caractères.".into());
            }
            if !clip.font_size_px.is_finite() || !(8.0..=512.0).contains(&clip.font_size_px) {
                return Err("La taille du texte doit être comprise entre 8 et 512 px.".into());
            }
            if !parse_color(&clip.color_hex).is_some() {
                return Err("La couleur du texte doit utiliser le format #RRGGBB.".into());
            }
            if !clip.x_percent.is_finite()
                || !clip.y_percent.is_finite()
                || !(0.0..=100.0).contains(&clip.x_percent)
                || !(0.0..=100.0).contains(&clip.y_percent)
            {
                return Err("La position du texte doit rester dans l’image.".into());
            }
        }
        for clip in &self.audio_clips {
            check_clip_id(&mut clip_ids, &clip.clip_id)?;
            check_track(&track_ids, &clip.track_id)?;
            check_range(clip.start_us, clip.source_in_us, clip.duration_us)?;
            check_asset(
                &self.assets,
                &clip.asset_id,
                CompositionAssetKind::Audio,
                clip.source_in_us,
                clip.duration_us,
            )?;
            if !clip.gain.is_finite() || !(0.0..=4.0).contains(&clip.gain) {
                return Err("Le gain audio doit être compris entre 0 et 4.".into());
            }
            if clip.fade_in_us < 0
                || clip.fade_out_us < 0
                || clip.fade_in_us > clip.duration_us
                || clip.fade_out_us > clip.duration_us
            {
                return Err("La durée des fondus audio dépasse celle du clip.".into());
            }
        }
        validate_keyframes(self)?;
        if self.duration_us() > MAX_COMPOSITION_DURATION_US {
            return Err("La durée de la composition dépasse six heures.".into());
        }
        self.validate_text_audio()?;
        Ok(())
    }
}

pub fn validate_video_playback_rate(rate: f64) -> Result<(), String> {
    if !rate.is_finite() || !(MIN_VIDEO_PLAYBACK_RATE..=MAX_VIDEO_PLAYBACK_RATE).contains(&rate) {
        return Err(format!(
            "La vitesse vidéo doit être comprise entre {MIN_VIDEO_PLAYBACK_RATE} et {MAX_VIDEO_PLAYBACK_RATE}×."
        ));
    }
    Ok(())
}

pub fn scale_video_time_us(timeline_us: i64, rate: f64) -> i64 {
    (timeline_us as f64 * rate).round() as i64
}

pub fn composition_canvas_size(source_width: u32, source_height: u32) -> (u32, u32) {
    const MIN_DIMENSION: u32 = 360;
    const MAX_DIMENSION: u32 = 3840;

    let width = source_width.max(1) as f64;
    let height = source_height.max(1) as f64;
    let minimum_scale = (f64::from(MIN_DIMENSION) / width).max(f64::from(MIN_DIMENSION) / height);
    let maximum_scale = (f64::from(MAX_DIMENSION) / width).min(f64::from(MAX_DIMENSION) / height);
    let (width, height) = if minimum_scale <= maximum_scale {
        let scale = 1.0_f64.clamp(minimum_scale, maximum_scale);
        (width * scale, height * scale)
    } else {
        (
            width.clamp(f64::from(MIN_DIMENSION), f64::from(MAX_DIMENSION)),
            height.clamp(f64::from(MIN_DIMENSION), f64::from(MAX_DIMENSION)),
        )
    };

    let even_dimension = |value: f64| {
        let rounded = value
            .round()
            .clamp(f64::from(MIN_DIMENSION), f64::from(MAX_DIMENSION)) as u32;
        (rounded & !1).max(MIN_DIMENSION)
    };
    (even_dimension(width), even_dimension(height))
}

pub fn composition_frame_rate(source_num: u32, source_den: u32) -> (u32, u32) {
    if source_num == 0 || source_den == 0 {
        return (30, 1);
    }
    let frame_rate = f64::from(source_num) / f64::from(source_den);
    if frame_rate < 1.0 {
        (1, 1)
    } else if frame_rate > 60.0 {
        (60, 1)
    } else {
        (source_num, source_den)
    }
}

#[derive(Deserialize)]
struct AssetProbe {
    streams: Vec<AssetProbeStream>,
    format: AssetProbeFormat,
}

#[derive(Deserialize)]
struct AssetProbeStream {
    codec_type: String,
    codec_name: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    avg_frame_rate: Option<String>,
    sample_rate: Option<String>,
}

#[derive(Deserialize)]
struct AssetProbeFormat {
    format_name: Option<String>,
    duration: Option<String>,
}

pub fn import_composition_asset(
    project_id: &str,
    composition_id: &str,
    source_path: &Path,
    kind: CompositionAssetKind,
) -> Result<CompositionAsset, String> {
    if uuid::Uuid::parse_str(composition_id).is_err() {
        return Err("L’identifiant du montage est invalide.".into());
    }
    let store = super::StudioStore::open()?;
    let project = store.active_project(project_id)?;
    if project.archived {
        return Err("Un média ne peut pas être ajouté à un projet archivé.".into());
    }
    let source_path = source_path
        .canonicalize()
        .map_err(|error| format!("Le média sélectionné est inaccessible : {error}"))?;
    if !source_path.is_file() {
        return Err("Le média sélectionné doit être un fichier.".into());
    }
    let metadata = std::fs::metadata(&source_path)
        .map_err(|error| format!("Impossible de lire la taille du média : {error}"))?;
    if metadata.len() == 0 || metadata.len() > 8 * 1024 * 1024 * 1024 {
        return Err("La taille du média doit être comprise entre 1 octet et 8 Gio.".into());
    }

    let extension = source_path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    match kind {
        CompositionAssetKind::Image
            if !matches!(extension.as_str(), "jpg" | "jpeg" | "png" | "webp") =>
        {
            return Err("Formats d’image pris en charge : JPG, PNG et WEBP.".into());
        }
        CompositionAssetKind::Video if extension != "mp4" => {
            return Err("Le montage accepte actuellement les sources vidéo MP4 H.264.".into());
        }
        CompositionAssetKind::Audio
            if !matches!(
                extension.as_str(),
                "aac" | "flac" | "m4a" | "mp3" | "ogg" | "opus" | "wav"
            ) =>
        {
            return Err(
                "Formats audio pris en charge : AAC, FLAC, M4A, MP3, OGG, OPUS et WAV.".into(),
            );
        }
        _ => {}
    }

    let probe = probe_asset(&source_path)?;
    let duration_us = if kind == CompositionAssetKind::Image {
        1_000_000
    } else {
        probe
            .format
            .duration
            .as_deref()
            .and_then(|value| value.parse::<f64>().ok())
            .filter(|duration| duration.is_finite() && *duration > 0.0)
            .map(|duration| (duration * 1_000_000.0).round() as i64)
            .ok_or("FFprobe n’a pas fourni de durée exploitable pour ce média.")?
    };
    if duration_us > MAX_COMPOSITION_DURATION_US {
        return Err("Le média dépasse la limite de six heures par élément.".into());
    }

    let (width, height, fps_num, fps_den) = match kind {
        CompositionAssetKind::Image => {
            let image = probe
                .streams
                .iter()
                .find(|stream| stream.codec_type == "video")
                .ok_or("Le fichier sélectionné ne contient pas d’image exploitable.")?;
            let supported_codec =
                matches!(image.codec_name.as_deref(), Some("mjpeg" | "png" | "webp"));
            if !supported_codec {
                return Err(format!(
                    "Le codec image {} n’est pas pris en charge.",
                    image.codec_name.as_deref().unwrap_or("inconnu")
                ));
            }
            let width = image
                .width
                .filter(|value| *value > 0)
                .ok_or("La largeur de l’image est absente.")?;
            let height = image
                .height
                .filter(|value| *value > 0)
                .ok_or("La hauteur de l’image est absente.")?;
            (width, height, 0, 1)
        }
        CompositionAssetKind::Video => {
            let video = probe
                .streams
                .iter()
                .find(|stream| stream.codec_type == "video")
                .ok_or("Le MP4 sélectionné ne contient pas de piste vidéo.")?;
            if video.codec_name.as_deref() != Some("h264") {
                return Err(
                    "La source vidéo doit utiliser H.264 pour la prévisualisation du Studio."
                        .into(),
                );
            }
            if probe
                .streams
                .iter()
                .filter(|stream| stream.codec_type == "audio")
                .any(|stream| stream.codec_name.as_deref() != Some("aac"))
            {
                return Err("La piste son intégrée à la vidéo doit utiliser AAC.".into());
            }
            let format_names = probe.format.format_name.as_deref().unwrap_or_default();
            if !format_names.split(',').any(|name| name == "mp4") {
                return Err("La source vidéo doit utiliser le conteneur MP4.".into());
            }
            let width = video
                .width
                .filter(|value| *value > 0)
                .ok_or("La largeur vidéo est absente.")?;
            let height = video
                .height
                .filter(|value| *value > 0)
                .ok_or("La hauteur vidéo est absente.")?;
            let (fps_num, fps_den) = parse_ratio(video.avg_frame_rate.as_deref())
                .filter(|(num, den)| *num > 0 && *den > 0)
                .ok_or("La cadence de la source vidéo est absente.")?;
            (width, height, fps_num, fps_den)
        }
        CompositionAssetKind::Audio => {
            let audio = probe
                .streams
                .iter()
                .find(|stream| stream.codec_type == "audio")
                .ok_or("Le média sélectionné ne contient pas de piste audio.")?;
            let supported = matches!(
                audio.codec_name.as_deref(),
                Some(
                    "aac"
                        | "mp3"
                        | "flac"
                        | "opus"
                        | "vorbis"
                        | "pcm_s16le"
                        | "pcm_s24le"
                        | "pcm_f32le"
                )
            );
            if !supported {
                return Err(format!(
                    "Le codec audio {} n’est pas pris en charge.",
                    audio.codec_name.as_deref().unwrap_or("inconnu")
                ));
            }
            if audio
                .sample_rate
                .as_deref()
                .and_then(|value| value.parse::<u32>().ok())
                .unwrap_or(0)
                == 0
            {
                return Err(
                    "La fréquence d’échantillonnage de la source audio est absente.".into(),
                );
            }
            (0, 0, 0, 1)
        }
    };

    let desktop_root = store.desktop_root.join("editing-studio");
    let project_dir = desktop_root.join(safe_path_component(project_id)?);
    let composition_dir = project_dir
        .join("compositions")
        .join(safe_path_component(composition_id)?);
    let assets_dir = composition_dir.join("assets");
    std::fs::create_dir_all(&assets_dir)
        .map_err(|error| format!("Impossible de préparer la bibliothèque du montage : {error}"))?;

    let asset_id = uuid::Uuid::new_v4().to_string();
    let file_name = source_path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("media")
        .to_owned();
    let destination = assets_dir.join(format!("{asset_id}.{extension}"));
    let staging = assets_dir.join(format!(".{asset_id}.staging"));
    let source_hash = super::media::hash_file(&source_path)?;
    std::fs::copy(&source_path, &staging)
        .map_err(|error| format!("Impossible de copier le média dans le montage : {error}"))?;
    let copy_hash = super::media::hash_file(&staging)?;
    if !copy_hash.eq_ignore_ascii_case(&source_hash)
        || !super::media::hash_file(&source_path)?.eq_ignore_ascii_case(&source_hash)
    {
        let _ = std::fs::remove_file(&staging);
        return Err("Le média source a changé pendant son import; la copie a été annulée.".into());
    }
    std::fs::rename(&staging, &destination)
        .map_err(|error| format!("Impossible de finaliser la copie du média : {error}"))?;

    let waveform_path = if kind == CompositionAssetKind::Audio {
        generate_waveform(&destination, &assets_dir, &asset_id).ok()
    } else {
        None
    };
    Ok(CompositionAsset {
        asset_id,
        kind,
        name: file_name,
        path: destination.to_string_lossy().into_owned(),
        sha256: copy_hash,
        duration_us,
        width,
        height,
        fps_num,
        fps_den,
        waveform_path,
    })
}

fn probe_asset(path: &Path) -> Result<AssetProbe, String> {
    const MAX_PROBE_BYTES: usize = 2 * 1024 * 1024;
    let args = vec![
        "-v".to_owned(),
        "error".to_owned(),
        "-show_streams".to_owned(),
        "-show_format".to_owned(),
        "-of".to_owned(),
        "json".to_owned(),
        path.to_string_lossy().into_owned(),
    ];
    let output = crate::worker::run_scheduled_media_command("ffprobe", &args, MAX_PROBE_BYTES)?;
    if output.status != 0 {
        return Err(format!(
            "FFprobe n’a pas pu lire le média : {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("Les caractéristiques du média sont illisibles : {error}"))
}

fn generate_waveform(path: &Path, directory: &Path, asset_id: &str) -> Result<String, String> {
    let output_path: PathBuf = directory.join(format!("{asset_id}-waveform.png"));
    let filter = "showwavespic=s=1400x96:colors=#a98bee";
    let args = vec![
        "-hide_banner".to_owned(),
        "-loglevel".to_owned(),
        "error".to_owned(),
        "-y".to_owned(),
        "-i".to_owned(),
        path.to_string_lossy().into_owned(),
        "-filter_complex".to_owned(),
        filter.to_owned(),
        "-frames:v".to_owned(),
        "1".to_owned(),
        output_path.to_string_lossy().into_owned(),
    ];
    let output = crate::worker::run_scheduled_media_command("ffmpeg", &args, 256 * 1024)?;
    if output.status != 0 || !output_path.is_file() {
        let _ = std::fs::remove_file(&output_path);
        return Err(format!(
            "Impossible de calculer la forme d’onde : {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(output_path.to_string_lossy().into_owned())
}

fn safe_path_component(value: &str) -> Result<String, String> {
    if value.is_empty()
        || value.len() > 120
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(
            "L’identifiant du projet ou du montage ne peut pas former un chemin sûr.".into(),
        );
    }
    Ok(value.to_owned())
}

fn parse_ratio(value: Option<&str>) -> Option<(u32, u32)> {
    let (num, den) = value?.split_once('/')?;
    Some((num.parse().ok()?, den.parse().ok()?))
}

fn one() -> u32 {
    1
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(i64::MAX as u128) as i64
}

fn check_clip_id(ids: &mut HashSet<String>, id: &str) -> Result<(), String> {
    if id.trim().is_empty() || !ids.insert(id.to_owned()) {
        return Err("Chaque clip de la composition doit avoir un identifiant unique.".into());
    }
    Ok(())
}

fn check_range(start_us: i64, source_in_us: i64, duration_us: i64) -> Result<(), String> {
    if start_us < 0
        || source_in_us < 0
        || duration_us <= 0
        || start_us.saturating_add(duration_us) > MAX_COMPOSITION_DURATION_US
    {
        return Err("Les bornes temporelles d’un clip sont invalides.".into());
    }
    Ok(())
}

fn check_asset(
    assets: &[CompositionAsset],
    asset_id: &str,
    expected_kind: CompositionAssetKind,
    source_in_us: i64,
    duration_us: i64,
) -> Result<(), String> {
    let asset = assets
        .iter()
        .find(|asset| asset.asset_id == asset_id)
        .ok_or("Un clip pointe vers un média absent de la composition.")?;
    if asset.kind != expected_kind {
        return Err("Le type de média ne correspond pas à la piste du clip.".into());
    }
    if expected_kind != CompositionAssetKind::Image
        && source_in_us.saturating_add(duration_us) > asset.duration_us
    {
        return Err(format!(
            "Un clip dépasse la durée de sa source « {} ».",
            asset.name
        ));
    }
    Ok(())
}

fn check_track(track_ids: &HashSet<&str>, track_id: &str) -> Result<(), String> {
    if track_id.trim().is_empty() || !track_ids.contains(track_id) {
        return Err("Un clip pointe vers une piste absente de la composition.".into());
    }
    Ok(())
}

pub fn parse_color(hex: &str) -> Option<[u8; 3]> {
    let hex = hex.strip_prefix('#').unwrap_or(hex);
    if hex.len() != 6 {
        return None;
    }
    Some([
        u8::from_str_radix(&hex[0..2], 16).ok()?,
        u8::from_str_radix(&hex[2..4], 16).ok()?,
        u8::from_str_radix(&hex[4..6], 16).ok()?,
    ])
}

#[cfg(test)]
mod tests {
    use super::{
        AudioClip, AudioClipKind, Composition, CompositionAsset, CompositionAssetKind, ImageClip,
        TextAlignment, TextClip, VideoClip, composition_canvas_size, composition_frame_rate,
    };

    #[test]
    fn canvas_size_downscales_dci_4k_with_even_dimensions() {
        assert_eq!(composition_canvas_size(4096, 2160), (3840, 2024));
    }

    #[test]
    fn canvas_size_upscales_small_sources_to_renderable_dimensions() {
        assert_eq!(composition_canvas_size(320, 240), (480, 360));
    }

    #[test]
    fn composition_frame_rate_caps_unsupported_source_rates() {
        assert_eq!(composition_frame_rate(120, 1), (60, 1));
        assert_eq!(composition_frame_rate(60000, 1001), (60000, 1001));
        assert_eq!(composition_frame_rate(0, 0), (30, 1));
    }

    #[test]
    fn a_generic_track_accepts_video_image_text_and_audio_clips() {
        let mut composition = Composition::blank("project", "Timeline mixte");
        let asset = |asset_id: &str, kind, duration_us| CompositionAsset {
            asset_id: asset_id.into(),
            kind,
            name: format!("{asset_id}.media"),
            path: format!("C:/fixture/{asset_id}.media"),
            sha256: "a".repeat(64),
            duration_us,
            width: 1280,
            height: 720,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
        };
        composition.assets = vec![
            asset("video", CompositionAssetKind::Video, 3_000_000),
            asset("image", CompositionAssetKind::Image, 1_000_000),
            asset("audio", CompositionAssetKind::Audio, 3_000_000),
        ];
        composition.video_clips.push(VideoClip {
            clip_id: "video-clip".into(),
            asset_id: "video".into(),
            track_id: "track-1".into(),
            start_us: 0,
            source_in_us: 0,
            duration_us: 3_000_000,
        });
        composition.image_clips.push(ImageClip {
            clip_id: "image-clip".into(),
            asset_id: "image".into(),
            track_id: "track-1".into(),
            start_us: 3_000_000,
            duration_us: 3_000_000,
        });
        composition.text_clips.push(TextClip {
            clip_id: "text-clip".into(),
            track_id: "track-1".into(),
            start_us: 6_000_000,
            duration_us: 3_000_000,
            text: "Titre".into(),
            font_size_px: 48.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: false,
        });
        composition.audio_clips.push(AudioClip {
            clip_id: "audio-clip".into(),
            asset_id: "audio".into(),
            track_id: "track-1".into(),
            kind: AudioClipKind::Voiceover,
            start_us: 9_000_000,
            source_in_us: 0,
            duration_us: 3_000_000,
            gain: 1.0,
            fade_in_us: 0,
            fade_out_us: 0,
            narration_text: String::new(),
        });

        assert!(composition.validate().is_ok());
        assert_eq!(composition.tracks.len(), 1);
        assert_eq!(composition.video_clips[0].track_id, "track-1");
        assert_eq!(composition.image_clips[0].track_id, "track-1");
        assert_eq!(composition.text_clips[0].track_id, "track-1");
        assert_eq!(composition.audio_clips[0].track_id, "track-1");
    }

    #[test]
    fn linked_groups_merge_mixed_clip_types_and_unlink_members() {
        let mut composition = Composition::blank("project", "Timeline");
        composition.video_clips.push(VideoClip {
            clip_id: "video".into(),
            asset_id: "video-asset".into(),
            track_id: "track-1".into(),
            start_us: 0,
            source_in_us: 0,
            duration_us: 1_000_000,
        });
        composition.text_clips.push(TextClip {
            clip_id: "title".into(),
            track_id: "track-1".into(),
            start_us: 2_000_000,
            duration_us: 1_000_000,
            text: "Titre".into(),
            font_size_px: 48.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: false,
        });

        composition.link_clips("video", "title").unwrap();
        assert_eq!(composition.linked_clip_group("video").unwrap().len(), 2);
        assert!(composition.unlink_clip("video"));
        assert!(composition.linked_clip_group("title").is_none());
    }

    #[test]
    fn older_composition_json_defaults_to_no_linked_groups() {
        let composition = Composition::blank("project", "Timeline");
        let mut value = serde_json::to_value(composition).unwrap();
        value.as_object_mut().unwrap().remove("linked_clip_groups");
        value.as_object_mut().unwrap().remove("text_audio");
        value["tracks"][0].as_object_mut().unwrap().remove("locked");
        value["tracks"][0]
            .as_object_mut()
            .unwrap()
            .remove("visible");
        value["tracks"][0].as_object_mut().unwrap().remove("muted");

        let mut restored: Composition = serde_json::from_value(value).unwrap();
        assert!(restored.linked_clip_groups.is_empty());
        assert!(restored.text_audio.script.is_empty());
        restored.schema_version = 5;
        restored.migrate_legacy_schema().unwrap();
        assert_eq!(restored.schema_version, super::COMPOSITION_SCHEMA_VERSION);
        assert!(!restored.tracks[0].locked);
        assert!(restored.tracks[0].visible);
        assert!(!restored.tracks[0].muted);
        assert!(restored.validate().is_ok());
    }
}
