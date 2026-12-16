//! Source collection, shot planning and key-frame extraction for the native teaser.
//!
//! The teaser is built from the active `Composition` only. Tracks hidden with the
//! eye are never a source; locked tracks are valid sources but never a destination.
//! Rendering and timeline insertion live in `timeline_recap_render` and
//! `workspace::composition_editor`.

use std::{
    collections::HashSet,
    fs,
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
};

use serde::{Deserialize, Serialize};

use super::composition::safe_path_component;
use super::{Composition, CompositionAssetKind};

/// Durations offered by the teaser panel, in microseconds.
pub const RECAP_DURATIONS_US: [i64; 3] = [2_000_000, 3_000_000, 5_000_000];
/// A two-shot teaser is a cut, not a recap.
pub const RECAP_MIN_SOURCES: usize = 3;
const RECAP_MAX_SOURCES: usize = 512;
/// Half-width of the source window probed for the sharpest frame of a video shot.
const RECAP_FRAME_WINDOW_US: i64 = 300_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecapScope {
    /// Every clip sitting on a visible track.
    AllVisibleTracks,
    /// Only the clips the user selected; hidden tracks stay excluded.
    SelectedClipsOnly,
    /// One track by id, which must exist and be visible.
    SpecificTrack { track_id: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecapStyle {
    FlashZapping,
    FilmstripSlide,
    GridMosaic,
    InvestigationCards,
}

impl RecapStyle {
    pub const ALL: [Self; 4] = [
        Self::FlashZapping,
        Self::FilmstripSlide,
        Self::GridMosaic,
        Self::InvestigationCards,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::FlashZapping => "Flash Zapping",
            Self::FilmstripSlide => "Pellicule",
            Self::GridMosaic => "Mosaïque",
            Self::InvestigationCards => "Cartes d’enquête",
        }
    }

    /// How many shots the layout can hold before it stops reading as one image.
    pub fn shot_limit(self) -> usize {
        match self {
            Self::FlashZapping => 12,
            Self::FilmstripSlide => 8,
            Self::GridMosaic => 9,
            Self::InvestigationCards => 6,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecapPlacement {
    #[default]
    Playhead,
    CompositionStart,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimelineRecapConfig {
    pub scope: RecapScope,
    pub style: RecapStyle,
    pub duration_us: i64,
    pub include_sfx: bool,
    pub placement: RecapPlacement,
}

impl TimelineRecapConfig {
    pub fn validate(&self) -> Result<(), String> {
        if !RECAP_DURATIONS_US.contains(&self.duration_us) {
            return Err("La durée du teaser doit être de 2, 3 ou 5 secondes.".to_owned());
        }
        if let RecapScope::SpecificTrack { track_id } = &self.scope
            && track_id.trim().is_empty() {
                return Err("La piste ciblée par le teaser est manquante.".to_owned());
            }
        Ok(())
    }
}

/// What produced an inserted teaser clip, kept on the composition so the inspector can
/// re-run the same recipe instead of guessing it back from a rendered file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecapRecipe {
    pub config: TimelineRecapConfig,
    /// Detached composition baked to produce the clip.
    pub teaser_composition_id: String,
    /// Content key of the bake inside the teaser cache.
    pub render_key: String,
    /// How many rushes the recipe captured when it was rendered.
    pub shot_count: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecapSourceKind {
    Video,
    Image,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecapSource {
    pub clip_id: String,
    pub asset_id: String,
    pub track_id: String,
    pub kind: RecapSourceKind,
    pub timeline_start_us: i64,
    pub duration_us: i64,
    /// Position inside the source media where the representative frame is taken.
    pub source_probe_us: i64,
    pub source_asset_path: String,
    pub source_duration_us: i64,
    pub source_fps_num: u32,
    pub source_fps_den: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecapShot {
    pub source: RecapSource,
    pub shot_index: usize,
    pub on_screen_us: i64,
}

/// Collects the rushs a teaser may use, oldest frame first.
///
/// `selected_clip_ids` comes from the editor state, which owns the selection; the
/// composition itself does not. Locked tracks are collected, hidden tracks are not.
pub fn collect_recap_sources(
    composition: &Composition,
    scope: &RecapScope,
    selected_clip_ids: &HashSet<String>,
) -> Result<Vec<RecapSource>, String> {
    let mut visible_tracks = Vec::new();
    for track in &composition.tracks {
        if track.visible {
            visible_tracks.push((
                track.track_id.as_str(),
                composition.track_index(&track.track_id),
            ));
        }
    }
    if let RecapScope::SpecificTrack { track_id } = scope {
        let known = composition
            .tracks
            .iter()
            .any(|track| &track.track_id == track_id);
        if !known {
            return Err("La piste ciblée par le teaser n’existe plus.".to_owned());
        }
        if !visible_tracks
            .iter()
            .any(|(visible, _)| *visible == track_id.as_str())
        {
            return Err(
                "La piste ciblée est masquée ; un teaser ne capture pas une piste cachée."
                    .to_owned(),
            );
        }
    }
    let is_visible = |track_id: &str| {
        scope_accepts_track(scope, track_id)
            && visible_tracks
                .iter()
                .any(|(visible, _)| *visible == track_id)
    };
    let is_selected = |clip_id: &str| match scope {
        RecapScope::SelectedClipsOnly => selected_clip_ids.contains(clip_id),
        _ => true,
    };

    let mut sources = Vec::new();
    for clip in &composition.video_clips {
        if !is_visible(&clip.track_id) || !is_selected(&clip.clip_id) {
            continue;
        }
        let Some(asset) = composition.asset(&clip.asset_id) else {
            continue;
        };
        if asset.kind != CompositionAssetKind::Video {
            continue;
        }
        sources.push(RecapSource {
            clip_id: clip.clip_id.clone(),
            asset_id: clip.asset_id.clone(),
            track_id: clip.track_id.clone(),
            kind: RecapSourceKind::Video,
            timeline_start_us: clip.start_us,
            duration_us: clip.duration_us,
            source_probe_us: clip.source_in_us.saturating_add(clip.duration_us / 2),
            source_asset_path: asset.path.clone(),
            source_duration_us: asset.duration_us,
            source_fps_num: asset.fps_num,
            source_fps_den: asset.fps_den,
        });
    }
    for clip in &composition.image_clips {
        if !is_visible(&clip.track_id) || !is_selected(&clip.clip_id) {
            continue;
        }
        let Some(asset) = composition.asset(&clip.asset_id) else {
            continue;
        };
        if asset.kind != CompositionAssetKind::Image {
            continue;
        }
        sources.push(RecapSource {
            clip_id: clip.clip_id.clone(),
            asset_id: clip.asset_id.clone(),
            track_id: clip.track_id.clone(),
            kind: RecapSourceKind::Image,
            timeline_start_us: clip.start_us,
            duration_us: clip.duration_us,
            source_probe_us: 0,
            source_asset_path: asset.path.clone(),
            source_duration_us: asset.duration_us,
            source_fps_num: asset.fps_num,
            source_fps_den: asset.fps_den,
        });
    }

    sources.sort_by(|left, right| {
        left.timeline_start_us
            .cmp(&right.timeline_start_us)
            .then_with(|| {
                let track_order = |track_id: &str| {
                    visible_tracks
                        .iter()
                        .find(|(visible, _)| *visible == track_id)
                        .and_then(|(_, index)| *index)
                        .unwrap_or(usize::MAX)
                };
                track_order(&left.track_id).cmp(&track_order(&right.track_id))
            })
            .then_with(|| left.clip_id.cmp(&right.clip_id))
    });
    if sources.len() > RECAP_MAX_SOURCES {
        return Err(format!(
            "Trop de rushs visibles pour un teaser ({}) ; réduis la portée.",
            sources.len()
        ));
    }
    match scope {
        RecapScope::SelectedClipsOnly if sources.is_empty() => {
            Err("Aucun rush visible dans la sélection.".to_owned())
        }
        _ if sources.is_empty() => Err("Aucun rush visible à compiler en teaser.".to_owned()),
        _ => Ok(sources),
    }
}

fn scope_accepts_track(scope: &RecapScope, track_id: &str) -> bool {
    match scope {
        RecapScope::SpecificTrack { track_id: wanted } => wanted == track_id,
        _ => true,
    }
}

/// Keeps the shots a style can display, sampled evenly across the collected rushs so
/// the teaser still covers the beginning and the end of the requested range.
pub fn plan_recap_shots(
    sources: &[RecapSource],
    style: RecapStyle,
    duration_us: i64,
) -> Result<Vec<RecapShot>, String> {
    if sources.len() < RECAP_MIN_SOURCES {
        return Err(format!(
            "Un teaser demande au moins {RECAP_MIN_SOURCES} rushs visibles ; {} disponible(s).",
            sources.len()
        ));
    }
    let wanted = sources.len().min(style.shot_limit());
    let mut picked = Vec::with_capacity(wanted);
    if wanted == 1 {
        picked.push(0usize);
    } else {
        for index in 0..wanted {
            let position = index * (sources.len() - 1) / (wanted - 1);
            if picked.last() != Some(&position) {
                picked.push(position);
            }
        }
    }
    let on_screen_us = duration_us / picked.len() as i64;
    if on_screen_us <= 0 {
        return Err("La durée du teaser est trop courte pour le nombre de plans.".to_owned());
    }
    Ok(picked
        .into_iter()
        .enumerate()
        .map(|(shot_index, source_index)| RecapShot {
            source: sources[source_index].clone(),
            shot_index,
            on_screen_us,
        })
        .collect())
}

/// Disposable folder holding the extracted frames, the synthesized effects, the
/// generated clip and its render report. It sits under the Desktop profile because the
/// HyperFrames runner only reads media inside its own composition root.
#[derive(Clone, Debug)]
pub struct RecapWorkspace {
    pub project_id: String,
    pub teaser_composition_id: String,
    root: PathBuf,
}

impl RecapWorkspace {
    pub fn create(project_id: &str, teaser_composition_id: &str) -> Result<Self, String> {
        if uuid::Uuid::parse_str(teaser_composition_id).is_err() {
            return Err("L’identifiant du teaser est invalide.".to_owned());
        }
        let desktop_root = crate::desktop_data::root()?;
        let desktop_root = desktop_root
            .canonicalize()
            .map_err(|error| format!("Impossible de résoudre le profil Desktop : {error}"))?;
        let root = desktop_root
            .join("editing-studio")
            .join(safe_path_component(project_id)?)
            .join("compositions")
            .join(safe_path_component(teaser_composition_id)?);
        fs::create_dir_all(&root)
            .map_err(|error| format!("Impossible de préparer le dossier du teaser : {error}"))?;
        let root = root
            .canonicalize()
            .map_err(|error| format!("Impossible de résoudre le dossier du teaser : {error}"))?;
        if !root.starts_with(&desktop_root) {
            return Err("Le dossier du teaser sort du profil Desktop.".to_owned());
        }
        Ok(Self {
            project_id: project_id.to_owned(),
            teaser_composition_id: teaser_composition_id.to_owned(),
            root,
        })
    }

    /// A workspace that is never written to, for the recipes and the inserter tests.
    #[cfg(test)]
    pub(crate) fn for_test(project_id: String, teaser_composition_id: String) -> Self {
        Self {
            project_id,
            teaser_composition_id,
            root: std::env::temp_dir().join(format!(
                "track-content-test-teaser-{}",
                uuid::Uuid::new_v4()
            )),
        }
    }

    pub fn media_dir(&self) -> PathBuf {
        self.root.join("recap-media")
    }

    /// Drops the intermediate media once the teaser clip has been imported, keeping the
    /// manifest and the render report as provenance for the inserted file.
    pub fn discard_intermediate_media(&self) -> std::io::Result<()> {
        match fs::remove_dir_all(self.media_dir()) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error),
        }
    }

    /// Drops the whole teaser folder. The manifest and the report are provenance for a
    /// file that reached the montage, so a render the user abandoned keeps nothing.
    pub fn discard(&self) -> std::io::Result<()> {
        match fs::remove_dir_all(&self.root) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error),
        }
    }
}

/// One still frame of a planned shot, written as a file the renderer can read.
#[derive(Clone, Debug)]
pub struct RecapFrame {
    pub shot: RecapShot,
    pub path: PathBuf,
    pub sha256: String,
    pub width: u32,
    pub height: u32,
}

/// Turns each planned shot into a still image inside the workspace.
///
/// Still images are copied as they are; video shots are decoded once, on the sharpest
/// frame of a short window around the middle of the trimmed range. `cancel` stops the
/// loop before the next shot and is handed to FFmpeg, which kills the decode in flight.
/// Blocking work: call it from a worker thread.
pub fn extract_recap_frames(
    workspace: &RecapWorkspace,
    shots: &[RecapShot],
    cancel: &AtomicBool,
) -> Result<Vec<RecapFrame>, String> {
    let media_dir = workspace.media_dir();
    fs::create_dir_all(&media_dir)
        .map_err(|error| format!("Impossible de préparer les images du teaser : {error}"))?;
    let mut frames = Vec::with_capacity(shots.len());
    for shot in shots {
        if cancel.load(Ordering::SeqCst) {
            return Err("Le teaser a été arrêté pendant la recherche des images.".to_owned());
        }
        let source = &shot.source;
        let path = match source.kind {
            RecapSourceKind::Image => {
                let destination = media_dir.join(format!("shot-{:03}.png", shot.shot_index));
                fs::copy(&source.source_asset_path, &destination).map_err(|error| {
                    format!(
                        "Impossible de copier l’image {} dans le teaser : {error}",
                        source.clip_id
                    )
                })?;
                destination
            }
            RecapSourceKind::Video => {
                let start = (source.source_probe_us - RECAP_FRAME_WINDOW_US).max(0);
                let mut end = source.source_probe_us + RECAP_FRAME_WINDOW_US;
                if source.source_duration_us > 0 {
                    end = end.min(source.source_duration_us);
                }
                if end <= start {
                    return Err(format!(
                        "La source vidéo du clip {} est trop courte pour une image clé.",
                        source.clip_id
                    ));
                }
                let bytes = super::media::extract_sharp_frame_png(
                    std::path::Path::new(&source.source_asset_path),
                    start,
                    end,
                    source.source_fps_num,
                    source.source_fps_den,
                    cancel,
                )?;
                let destination = media_dir.join(format!("shot-{:03}.png", shot.shot_index));
                fs::write(&destination, &bytes).map_err(|error| {
                    format!("Impossible d’enregistrer l’image clé du teaser : {error}")
                })?;
                destination
            }
        };
        let (width, height) = image::image_dimensions(&path)
            .map_err(|error| format!("Image du teaser illisible : {error}"))?;
        frames.push(RecapFrame {
            shot: shot.clone(),
            sha256: super::media::hash_file(&path)?,
            width,
            height,
            path,
        });
    }
    if frames.is_empty() {
        return Err("Aucune image n’a pu être préparée pour le teaser.".to_owned());
    }
    Ok(frames)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::{
        CompositionAsset, ImageClip, VideoClip, composition::CompositionAspectRatio,
    };

    fn asset(asset_id: &str, kind: CompositionAssetKind) -> CompositionAsset {
        CompositionAsset {
            asset_id: asset_id.to_owned(),
            kind,
            name: format!("{asset_id}.bin"),
            path: format!("C:/media/{asset_id}.bin"),
            sha256: "a".repeat(64),
            duration_us: 4_000_000,
            width: 1920,
            height: 1080,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
            source_path: None,
        }
    }

    fn video(clip_id: &str, track_id: &str, start_us: i64) -> VideoClip {
        VideoClip {
            clip_id: clip_id.to_owned(),
            asset_id: format!("asset-{clip_id}"),
            track_id: track_id.to_owned(),
            start_us,
            source_in_us: 1_000_000,
            duration_us: 2_000_000,
        }
    }

    fn image(clip_id: &str, track_id: &str, start_us: i64) -> ImageClip {
        ImageClip {
            clip_id: clip_id.to_owned(),
            asset_id: format!("asset-{clip_id}"),
            track_id: track_id.to_owned(),
            start_us,
            duration_us: 1_500_000,
            design_frame_id: None,
            scene_id: None,
            auto_timing: false,
        }
    }

    /// V1 visible, V2 hidden, V3 visible but locked.
    fn sample() -> Composition {
        let mut composition = Composition::blank("project-recap", "Montage source");
        composition.aspect_ratio = Some(CompositionAspectRatio::Landscape16x9);
        composition.tracks.clear();
        for (id, visible, locked) in [
            ("track-v1", true, false),
            ("track-v2", false, false),
            ("track-v3", true, true),
        ] {
            composition
                .tracks
                .push(crate::editing_studio::CompositionTrack {
                    track_id: id.to_owned(),
                    name: id.to_owned(),
                    locked,
                    visible,
                    muted: false,
                });
        }
        composition.assets = vec![
            asset("asset-shot-1", CompositionAssetKind::Video),
            asset("asset-shot-2", CompositionAssetKind::Video),
            asset("asset-hidden", CompositionAssetKind::Video),
            asset("asset-locked", CompositionAssetKind::Video),
            asset("asset-still-1", CompositionAssetKind::Image),
            asset("asset-still-2", CompositionAssetKind::Image),
        ];
        composition.video_clips = vec![
            video("shot-2", "track-v1", 5_000_000),
            video("shot-1", "track-v1", 1_000_000),
            video("hidden", "track-v2", 2_000_000),
            video("locked", "track-v3", 3_000_000),
        ];
        composition.image_clips = vec![
            image("still-1", "track-v1", 0),
            image("still-2", "track-v1", 8_000_000),
        ];
        composition
    }

    #[test]
    fn hidden_tracks_never_reach_the_teaser() {
        let composition = sample();
        let sources =
            collect_recap_sources(&composition, &RecapScope::AllVisibleTracks, &HashSet::new())
                .unwrap();
        assert!(!sources.iter().any(|source| source.clip_id == "hidden"));
        assert!(sources.iter().any(|source| source.clip_id == "locked"));
        let order: Vec<&str> = sources
            .iter()
            .map(|source| source.clip_id.as_str())
            .collect();
        assert_eq!(order, ["still-1", "shot-1", "locked", "shot-2", "still-2"]);
    }

    #[test]
    fn selected_scope_keeps_only_picked_clips_and_rejects_a_hidden_one() {
        let composition = sample();
        let selected = ["shot-1".to_owned(), "hidden".to_owned()]
            .into_iter()
            .collect::<HashSet<String>>();
        let sources =
            collect_recap_sources(&composition, &RecapScope::SelectedClipsOnly, &selected).unwrap();
        assert_eq!(sources.len(), 1);
        assert_eq!(sources[0].clip_id, "shot-1");

        let selected = HashSet::from(["hidden".to_owned()]);
        let error = collect_recap_sources(&composition, &RecapScope::SelectedClipsOnly, &selected)
            .unwrap_err();
        assert!(error.contains("visible"), "{error}");

        let selected = HashSet::from(["locked".to_owned()]);
        let sources =
            collect_recap_sources(&composition, &RecapScope::SelectedClipsOnly, &selected).unwrap();
        assert_eq!(
            sources.len(),
            1,
            "une piste verrouillée reste une source d’images pour le teaser"
        );
        assert_eq!(sources[0].track_id, "track-v3");
    }

    #[test]
    fn specific_track_must_be_visible() {
        let composition = sample();
        let sources = collect_recap_sources(
            &composition,
            &RecapScope::SpecificTrack {
                track_id: "track-v3".to_owned(),
            },
            &HashSet::new(),
        )
        .unwrap();
        assert_eq!(sources.len(), 1);
        assert_eq!(sources[0].clip_id, "locked");

        let error = collect_recap_sources(
            &composition,
            &RecapScope::SpecificTrack {
                track_id: "track-v2".to_owned(),
            },
            &HashSet::new(),
        )
        .unwrap_err();
        assert!(error.contains("masquée"), "{error}");
    }

    #[test]
    fn mixed_rushs_plan_every_shot_of_the_style() {
        let composition = sample();
        let sources =
            collect_recap_sources(&composition, &RecapScope::AllVisibleTracks, &HashSet::new())
                .unwrap();
        let shots = plan_recap_shots(&sources, RecapStyle::GridMosaic, 3_000_000).unwrap();
        assert_eq!(shots.len(), 5);
        assert_eq!(shots[0].source.clip_id, "still-1");
        assert_eq!(shots[1].source.kind, RecapSourceKind::Video);
        assert_eq!(shots.last().unwrap().source.clip_id, "still-2");
        assert_eq!(shots[0].on_screen_us, 600_000);
        assert!(
            shots
                .windows(2)
                .all(|pair| pair[0].source.timeline_start_us < pair[1].source.timeline_start_us)
        );
    }

    #[test]
    fn flash_zapping_caps_the_shot_count_and_video_probes_are_median() {
        let composition = sample();
        let sources =
            collect_recap_sources(&composition, &RecapScope::AllVisibleTracks, &HashSet::new())
                .unwrap();
        let shots = plan_recap_shots(&sources, RecapStyle::FlashZapping, 2_000_000).unwrap();
        assert_eq!(
            shots.len(),
            sources.len(),
            "sous le plafond du style, chaque rush fourni apparaît"
        );
        let video = shots
            .iter()
            .find(|shot| shot.source.kind == RecapSourceKind::Video)
            .unwrap();
        assert_eq!(video.source.source_probe_us, 2_000_000);
        assert_eq!(video.source.source_asset_path, "C:/media/asset-shot-1.bin");
    }

    #[test]
    fn flash_zapping_samples_evenly_when_rushs_exceed_its_limit() {
        let limit = RecapStyle::FlashZapping.shot_limit();
        let sources = (0..limit + 6)
            .map(|index| {
                video(
                    &format!("shot-{index:02}"),
                    "track-v1",
                    index as i64 * 1_000_000,
                )
                .into_source()
            })
            .collect::<Vec<_>>();
        let shots = plan_recap_shots(&sources, RecapStyle::FlashZapping, 2_000_000).unwrap();
        assert_eq!(
            shots.len(),
            limit,
            "au-delà du plafond du style, le plan s’arrête à ce plafond"
        );
        assert_eq!(
            shots.first().unwrap().source.clip_id,
            sources.first().unwrap().clip_id,
            "le premier rush reste à l’écran"
        );
        assert_eq!(
            shots.last().unwrap().source.clip_id,
            sources.last().unwrap().clip_id,
            "le dernier rush reste à l’écran"
        );
        assert!(
            shots
                .windows(2)
                .all(|pair| pair[0].source.clip_id != pair[1].source.clip_id),
            "un même rush n’apparaît jamais deux fois"
        );
    }

    #[test]
    fn a_teaser_needs_three_shots() {
        let sources = vec![
            video("shot-1", "track-v1", 0).into_source(),
            video("shot-2", "track-v1", 1).into_source(),
        ];
        let error = plan_recap_shots(&sources, RecapStyle::FlashZapping, 2_000_000).unwrap_err();
        assert!(error.contains("au moins 3"), "{error}");
    }

    #[test]
    fn config_only_offers_measured_durations() {
        let base = TimelineRecapConfig {
            scope: RecapScope::AllVisibleTracks,
            style: RecapStyle::FlashZapping,
            duration_us: 3_000_000,
            include_sfx: true,
            placement: RecapPlacement::Playhead,
        };
        assert_eq!(base.validate(), Ok(()));
        for duration_us in [1_000_000, 2_500_000, 4_000_000] {
            let mut config = base.clone();
            config.duration_us = duration_us;
            assert!(config.validate().is_err(), "{duration_us} doit être refusé");
        }
        assert_eq!(RECAP_DURATIONS_US, [2_000_000, 3_000_000, 5_000_000]);
    }

    /// Dossier du teaser, supprimé même quand une assertion échoue.
    struct WorkspaceGuard(RecapWorkspace);

    impl Drop for WorkspaceGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0.root);
        }
    }

    #[test]
    fn an_abandoned_teaser_folder_leaves_nothing_behind() {
        let guard = WorkspaceGuard(RecapWorkspace::for_test(
            "project-recap".to_owned(),
            "teaser-abandoned".to_owned(),
        ));
        let workspace = &guard.0;
        fs::create_dir_all(workspace.media_dir()).unwrap();
        fs::write(workspace.media_dir().join("shot-000.png"), b"png").unwrap();
        fs::write(workspace.root.join("render-report.ndjson"), b"{}\n").unwrap();

        workspace.discard_intermediate_media().unwrap();
        assert!(
            !workspace.media_dir().exists(),
            "les images intermédiaires disparaissent une fois le teaser importé"
        );
        assert!(
            workspace.root.join("render-report.ndjson").exists(),
            "le rapport reste la provenance d’un teaser inséré"
        );

        workspace.discard().unwrap();
        assert!(
            !workspace.root.exists(),
            "un rendu abandonné ne laisse aucun dossier orphelin dans le profil"
        );
    }

    #[test]
    fn frame_extraction_honours_a_cancellation() {
        let guard = WorkspaceGuard(RecapWorkspace::for_test(
            "project-recap".to_owned(),
            "teaser-cancel".to_owned(),
        ));
        let shot = RecapShot {
            source: video("shot-1", "track-v1", 0).into_source(),
            shot_index: 0,
            on_screen_us: 1_000_000,
        };
        let cancel = AtomicBool::new(true);
        let error = extract_recap_frames(&guard.0, &[shot], &cancel).unwrap_err();
        assert!(error.contains("arrêté"), "{error}");
    }

    impl VideoClip {
        fn into_source(&self) -> RecapSource {
            RecapSource {
                clip_id: self.clip_id.clone(),
                asset_id: self.asset_id.clone(),
                track_id: self.track_id.clone(),
                kind: RecapSourceKind::Video,
                timeline_start_us: self.start_us,
                duration_us: self.duration_us,
                source_probe_us: self.source_in_us + self.duration_us / 2,
                source_asset_path: "C:/media/source.mp4".to_owned(),
                source_duration_us: 9_000_000,
                source_fps_num: 30,
                source_fps_den: 1,
            }
        }
    }
}
