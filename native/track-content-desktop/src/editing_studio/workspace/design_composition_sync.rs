use std::{
    path::Path,
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::{Duration, Instant},
};

use eframe::egui;

use crate::editing_studio::{
    AudioClipKind, Composition, CompositionAssetKind, CompositionTrack, DesignBoard,
    DesignRevision, ImageClip, import_composition_asset,
};

const FRAME_TRACK_ID: &str = "track-v1";
const DEFAULT_FRAME_DURATION_US: i64 = 1_850_000;
const MIN_FRAME_DURATION_US: i64 = 10_000;
const MAX_WAVEFORM_BYTES: u64 = 8 * 1024 * 1024;
const SILENCE_THRESHOLD_DB: f64 = -30.0;
const MIN_SILENCE_DURATION_US: i64 = 80_000;
const SNAP_TOLERANCE_FRACTION: f64 = 0.25;
const SYNC_RETRY_DELAY: Duration = Duration::from_secs(30);

#[derive(Clone, Debug, PartialEq, Eq)]
struct SyncKey {
    project_id: String,
    composition_id: String,
    composition_revision: u64,
    board_revision: i64,
}

struct SyncMessage {
    key: SyncKey,
    result: Result<Option<Composition>, String>,
}

#[derive(Default)]
pub struct DesignCompositionSyncState {
    receiver: Option<Receiver<SyncMessage>>,
    completed_key: Option<SyncKey>,
    retry_after: Option<Instant>,
}

impl DesignCompositionSyncState {
    pub fn poll(
        &mut self,
        workspace: &mut super::Workspace,
        ctx: &egui::Context,
        design_timeline_trim_active: bool,
    ) {
        let Some(receiver) = &self.receiver else {
            return;
        };
        match receiver.try_recv() {
            Ok(message) => {
                self.receiver = None;
                let same_board = workspace.design.board.as_ref().is_some_and(|board| {
                    board.project_id == message.key.project_id
                        && board.revision == message.key.board_revision
                });
                let same_composition =
                    workspace.composition.active.as_ref().is_some_and(|active| {
                        active.project_id == message.key.project_id
                            && active.composition_id == message.key.composition_id
                            && active.revision == message.key.composition_revision
                    });
                if workspace.project_id != message.key.project_id
                    || !same_board
                    || !same_composition
                {
                    ctx.request_repaint();
                    return;
                }
                match message.result {
                    Ok(Some(updated)) => {
                        if workspace.composition_can_accept_sync(design_timeline_trim_active) {
                            if workspace.composition.active.as_ref() != Some(&updated) {
                                workspace.composition.snapshot_undo();
                                workspace.composition.active = Some(updated.clone());
                                if let Some(saved) = workspace
                                    .composition
                                    .compositions
                                    .iter_mut()
                                    .find(|item| item.composition_id == updated.composition_id)
                                {
                                    *saved = updated;
                                }
                                workspace.composition.mark_changed();
                                self.completed_key = None;
                                self.retry_after = None;
                            } else {
                                self.completed_key = Some(message.key);
                            }
                        } else {
                            // A manual edit or save raced this worker. Keep the key retryable;
                            // `start` will resume as soon as Composition can accept the update.
                            self.completed_key = None;
                            self.retry_after = None;
                            ctx.request_repaint_after(Duration::from_millis(150));
                        }
                    }
                    Ok(None) => {
                        self.completed_key = Some(message.key);
                        self.retry_after = None;
                    }
                    Err(error) => {
                        workspace.composition.notice = Some(format!(
                            "Synchronisation automatique des frames suspendue : {error}"
                        ));
                        self.completed_key = Some(message.key);
                        self.retry_after = Some(Instant::now() + SYNC_RETRY_DELAY);
                    }
                }
                ctx.request_repaint();
            }
            Err(TryRecvError::Disconnected) => {
                self.receiver = None;
                self.completed_key = None;
                self.retry_after = Some(Instant::now() + SYNC_RETRY_DELAY);
                ctx.request_repaint();
            }
            Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(150)),
        }
    }

    pub fn start(
        &mut self,
        workspace: &mut super::Workspace,
        ctx: &egui::Context,
        design_timeline_trim_active: bool,
    ) {
        if self.receiver.is_some()
            || workspace.project_id.trim().is_empty()
            || workspace.design.stale_cache
            || workspace.design.loading
            || workspace.composition.loading
            || workspace.composition.saving
            || workspace.composition.dirty
            || workspace.composition.read_only()
            || workspace.composition.media_import_pending()
            || design_timeline_trim_active
        {
            return;
        }

        let Some(board) = workspace
            .design
            .board
            .as_ref()
            .filter(|board| board.project_id == workspace.project_id)
            .cloned()
        else {
            return;
        };
        if !board
            .scenes
            .iter()
            .flat_map(|scene| &scene.frames)
            .any(|frame| frame.current.image_available)
        {
            return;
        }

        if workspace.composition.active.is_none() {
            if let Some(composition) = workspace.composition.compositions.first().cloned() {
                let _ = workspace
                    .composition
                    .select_composition(&composition.composition_id);
                return;
            }
            let mut composition = Composition::blank(&workspace.project_id, "Montage principal");
            if !composition
                .tracks
                .iter()
                .any(|track| track.track_id == FRAME_TRACK_ID)
            {
                composition.tracks.push(frame_track());
            }
            workspace.composition.set_active(composition, true);
            return;
        }

        let Some(composition) = workspace.composition.active.as_ref().cloned() else {
            return;
        };
        let key = SyncKey {
            project_id: workspace.project_id.clone(),
            composition_id: composition.composition_id.clone(),
            composition_revision: composition.revision,
            board_revision: board.revision,
        };
        if self.completed_key.as_ref() == Some(&key)
            && self
                .retry_after
                .is_none_or(|retry_after| retry_after > Instant::now())
        {
            return;
        }
        self.completed_key = None;
        self.retry_after = None;

        let (tx, rx) = mpsc::channel();
        self.receiver = Some(rx);
        let ctx = ctx.clone();
        let worker_key = key.clone();
        if let Err(error) = thread::Builder::new()
            .name("studio-design-composition-sync".into())
            .spawn(move || {
                let result = synchronize_board(composition, &board);
                let _ = tx.send(SyncMessage {
                    key: worker_key,
                    result,
                });
                ctx.request_repaint();
            })
        {
            self.receiver = None;
            self.retry_after = Some(Instant::now() + SYNC_RETRY_DELAY);
            workspace.composition.notice = Some(format!(
                "Impossible de lancer la synchronisation automatique : {error}"
            ));
        }
    }
}

impl super::Workspace {
    pub(crate) fn composition_can_accept_sync(&self, design_timeline_trim_active: bool) -> bool {
        !self.composition.read_only()
            && !self.composition.loading
            && !self.composition.saving
            && !self.composition.dirty
            && !self.composition.media_import_pending()
            && !design_timeline_trim_active
    }
}

fn frame_track() -> CompositionTrack {
    CompositionTrack {
        track_id: FRAME_TRACK_ID.into(),
        name: "V1 · Frames".into(),
        locked: false,
        visible: true,
        muted: false,
    }
}

fn next_scene_frame_start_us(
    composition: &Composition,
    scene_id: &str,
    frame_ids: &[&str],
    linked_clip_ids: &[&str],
) -> i64 {
    composition
        .image_clips
        .iter()
        .filter(|clip| clip_belongs_to_scene(clip, scene_id, frame_ids, linked_clip_ids))
        .map(|clip| clip.start_us.saturating_add(clip.duration_us))
        .max()
        .unwrap_or(0)
        .max(0)
}

fn scene_timing_is_automatic(
    composition: &Composition,
    scene_id: &str,
    frame_ids: &[&str],
    linked_clip_ids: &[&str],
) -> bool {
    composition
        .image_clips
        .iter()
        .filter(|clip| clip_belongs_to_scene(clip, scene_id, frame_ids, linked_clip_ids))
        .all(|clip| clip.auto_timing)
}

fn clip_belongs_to_scene(
    clip: &ImageClip,
    scene_id: &str,
    frame_ids: &[&str],
    linked_clip_ids: &[&str],
) -> bool {
    clip.scene_id.as_deref() == Some(scene_id)
        || clip
            .design_frame_id
            .as_deref()
            .is_some_and(|frame_id| frame_ids.contains(&frame_id))
        || linked_clip_ids.contains(&clip.clip_id.as_str())
}

pub(crate) fn synchronize_board(
    mut composition: Composition,
    board: &DesignBoard,
) -> Result<Option<Composition>, String> {
    if composition.project_id != board.project_id {
        return Err("La composition et la planche appartiennent à des projets différents.".into());
    }
    let before = composition.clone();
    if !composition
        .tracks
        .iter()
        .any(|track| track.track_id == FRAME_TRACK_ID)
    {
        if composition.tracks.len() >= crate::editing_studio::MAX_COMPOSITION_TRACKS {
            return Err("La composition ne peut pas accueillir la piste V1 · Frames.".into());
        }
        composition.tracks.push(frame_track());
    }
    if composition.track_is_locked(FRAME_TRACK_ID) {
        return Err(
            "La piste V1 · Frames est verrouillée; la synchronisation est suspendue.".into(),
        );
    }

    for scene in &board.scenes {
        for frame in &scene.frames {
            let revision = &frame.current;
            if !revision.image_available {
                continue;
            }
            let linked_index = composition.image_clips.iter().position(|clip| {
                clip.design_frame_id.as_deref() == Some(frame.frame_id.as_str())
                    || frame.clip_id.as_deref() == Some(clip.clip_id.as_str())
            });
            if let Some(index) = linked_index {
                let previous_asset_id = composition.image_clips[index].asset_id.clone();
                let asset_matches = composition
                    .asset(&previous_asset_id)
                    .is_some_and(|asset| asset.sha256.eq_ignore_ascii_case(&revision.sha256));
                if !asset_matches {
                    let imported = import_revision_asset(&composition, revision)?;
                    composition.assets.push(imported.clone());
                    composition.image_clips[index].asset_id = imported.asset_id;
                }
                let clip = &mut composition.image_clips[index];
                clip.design_frame_id = Some(frame.frame_id.clone());
                clip.scene_id = Some(scene.scene_id.clone());
                continue;
            }

            let asset = composition
                .assets
                .iter()
                .find(|asset| {
                    asset.kind == CompositionAssetKind::Image
                        && asset.sha256.eq_ignore_ascii_case(&revision.sha256)
                })
                .cloned()
                .map(Ok)
                .unwrap_or_else(|| import_revision_asset(&composition, revision))?;
            if !composition
                .assets
                .iter()
                .any(|existing| existing.asset_id == asset.asset_id)
            {
                composition.assets.push(asset.clone());
            }
            let frame_ids = scene
                .frames
                .iter()
                .map(|frame| frame.frame_id.as_str())
                .collect::<Vec<_>>();
            let linked_clip_ids = scene
                .frames
                .iter()
                .filter_map(|frame| frame.clip_id.as_deref())
                .collect::<Vec<_>>();
            let start_us = next_scene_frame_start_us(
                &composition,
                &scene.scene_id,
                &frame_ids,
                &linked_clip_ids,
            );
            let auto_timing = scene_timing_is_automatic(
                &composition,
                &scene.scene_id,
                &frame_ids,
                &linked_clip_ids,
            );
            let clip_id = frame
                .clip_id
                .as_ref()
                .filter(|candidate| !composition.clip_exists(candidate))
                .cloned()
                .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
            composition.image_clips.push(ImageClip {
                clip_id: clip_id.clone(),
                asset_id: asset.asset_id,
                track_id: FRAME_TRACK_ID.into(),
                // Automatic layout will replace this provisional position for an
                // untouched scene. In a manually edited scene, it prevents a newly
                // imported frame from falling back to t=0 and covering existing clips.
                start_us,
                duration_us: DEFAULT_FRAME_DURATION_US,
                design_frame_id: Some(frame.frame_id.clone()),
                scene_id: Some(scene.scene_id.clone()),
                auto_timing,
            });
        }
    }

    synchronize_automatic_layout(&mut composition, board);
    composition.validate()?;
    if composition == before {
        Ok(None)
    } else {
        Ok(Some(composition))
    }
}

/// Deterministic, revision-checked Design → Composition synchronization shared
/// by the CLI and the live command. Returns the saved composition and whether
/// anything changed (an unchanged board is idempotent).
pub fn sync_composition_with_design_board(
    store: &mut crate::editing_studio::StudioStore,
    project_id: &str,
    composition_id: &str,
    expected_revision: u64,
) -> Result<(Composition, bool), String> {
    store.active_project(project_id)?;
    let composition = store
        .list_compositions(project_id)?
        .into_iter()
        .find(|composition| composition.composition_id == composition_id)
        .ok_or("Le montage demandé n’existe pas dans ce projet.")?;
    if composition.revision != expected_revision {
        return Err(format!(
            "Révision périmée : attendue {expected_revision}, actuelle {}.",
            composition.revision
        ));
    }
    let board = crate::editing_studio::DesignStore::open()?.board(project_id)?;
    if board.project_id != project_id {
        return Err("La planche design appartient à un autre projet.".into());
    }
    match synchronize_board(composition.clone(), &board)? {
        Some(updated) => {
            let saved = store.save_composition(&updated)?;
            Ok((saved, true))
        }
        None => Ok((composition, false)),
    }
}

fn import_revision_asset(
    composition: &Composition,
    revision: &DesignRevision,
) -> Result<crate::editing_studio::CompositionAsset, String> {
    import_composition_asset(
        &composition.project_id,
        &composition.composition_id,
        Path::new(&revision.source_path),
        CompositionAssetKind::Image,
    )
}

#[derive(Clone, Copy)]
struct SceneInterval {
    start_us: i64,
    end_us: i64,
}

struct VoiceClipTimeline {
    start_us: i64,
    end_us: i64,
    silence_centers_us: Vec<i64>,
}

fn synchronize_automatic_layout(composition: &mut Composition, board: &DesignBoard) {
    let voice_clips = composition
        .audio_clips
        .iter()
        .filter(|clip| clip.kind == AudioClipKind::Voiceover)
        .filter_map(|clip| {
            let asset = composition.asset(&clip.asset_id)?;
            let start_us = composition.effective_audio_clip_start_us(&clip.clip_id, clip.start_us);
            let source_end_us = clip.source_in_us.saturating_add(clip.duration_us);
            Some(VoiceClipTimeline {
                start_us,
                end_us: start_us.saturating_add(clip.duration_us),
                silence_centers_us: waveform_silence_centers(
                    &asset.waveform_path,
                    asset.duration_us,
                )
                .into_iter()
                .filter(|source_us| *source_us >= clip.source_in_us && *source_us <= source_end_us)
                .map(|source_us| {
                    start_us.saturating_add(source_us.saturating_sub(clip.source_in_us))
                })
                .collect(),
            })
        })
        .collect::<Vec<_>>();
    let scene_frame_counts = board
        .scenes
        .iter()
        .map(|scene| scene.frames.len().max(1))
        .collect::<Vec<_>>();
    let scene_intervals = scene_audio_intervals(&voice_clips, &scene_frame_counts);
    let silence_centers = voice_clips
        .iter()
        .flat_map(|voice| voice.silence_centers_us.iter().copied())
        .collect::<Vec<_>>();

    let mut cursor_us = 0_i64;
    for (scene_index, scene) in board.scenes.iter().enumerate() {
        let mut clips = scene
            .frames
            .iter()
            .filter_map(|frame| {
                composition
                    .image_clips
                    .iter()
                    .position(|clip| {
                        clip.design_frame_id.as_deref() == Some(frame.frame_id.as_str())
                    })
                    .map(|index| (frame.sequence, index))
            })
            .collect::<Vec<_>>();
        clips.sort_by_key(|(sequence, _)| *sequence);
        if clips.is_empty() {
            continue;
        }
        let fully_automatic = clips
            .iter()
            .all(|(_, index)| composition.image_clips[*index].auto_timing);
        if !fully_automatic {
            cursor_us = cursor_us.max(
                clips
                    .iter()
                    .map(|(_, index)| {
                        let clip = &composition.image_clips[*index];
                        clip.start_us.saturating_add(clip.duration_us)
                    })
                    .max()
                    .unwrap_or(cursor_us),
            );
            continue;
        }

        let interval = scene_intervals.get(scene_index).copied().flatten();
        let (mut start_us, mut end_us) = interval
            .map(|interval| (interval.start_us, interval.end_us))
            .unwrap_or((
                cursor_us,
                cursor_us.saturating_add(DEFAULT_FRAME_DURATION_US * clips.len() as i64),
            ));
        start_us = start_us.max(cursor_us).max(0);
        if end_us <= start_us {
            end_us = start_us.saturating_add(DEFAULT_FRAME_DURATION_US * clips.len() as i64);
        }
        let minimum_total = MIN_FRAME_DURATION_US.saturating_mul(clips.len() as i64);
        if end_us.saturating_sub(start_us) < minimum_total {
            end_us = start_us.saturating_add(minimum_total);
        }
        let boundaries = frame_boundaries(start_us, end_us, clips.len(), &silence_centers);
        for (position, (_, index)) in clips.iter().enumerate() {
            let clip = &mut composition.image_clips[*index];
            clip.start_us = boundaries[position];
            clip.duration_us = boundaries[position + 1].saturating_sub(boundaries[position]);
            clip.track_id = FRAME_TRACK_ID.into();
        }
        cursor_us = *boundaries.last().unwrap_or(&cursor_us);
    }
}

fn scene_audio_intervals(
    voice_clips: &[VoiceClipTimeline],
    scene_frame_counts: &[usize],
) -> Vec<Option<SceneInterval>> {
    if scene_frame_counts.is_empty() {
        return Vec::new();
    }
    let mut intervals = vec![None; scene_frame_counts.len()];
    if voice_clips.is_empty() {
        return intervals;
    }
    let mut ordered_voice = voice_clips.iter().collect::<Vec<_>>();
    ordered_voice.sort_by_key(|voice| (voice.start_us, voice.end_us));
    // `AudioClip` has no scene identity. Time order can only be treated as a
    // provisional pairing when counts match; it cannot disambiguate repeated or
    // silent scenes, which remains a model limitation.
    if ordered_voice.len() != scene_frame_counts.len() {
        // Audio clips have no explicit scene identity. A global proportional
        // split invents scene boundaries and can assign pauses or other scenes'
        // narration to the wrong frames, so leave these intervals unresolved.
        return intervals;
    }
    for (slot, voice) in intervals.iter_mut().zip(ordered_voice) {
        *slot = Some(SceneInterval {
            start_us: voice.start_us,
            end_us: voice.end_us,
        });
    }
    intervals
}

fn frame_boundaries(
    start_us: i64,
    end_us: i64,
    frame_count: usize,
    silence_centers_us: &[i64],
) -> Vec<i64> {
    if frame_count == 0 {
        return vec![start_us, end_us.max(start_us)];
    }
    let duration_us = end_us
        .saturating_sub(start_us)
        .max(MIN_FRAME_DURATION_US * frame_count as i64);
    let nominal_frame_us = duration_us / frame_count as i64;
    let mut boundaries = Vec::with_capacity(frame_count + 1);
    boundaries.push(start_us);
    for index in 1..frame_count {
        let nominal =
            start_us.saturating_add(duration_us.saturating_mul(index as i64) / frame_count as i64);
        let tolerance_us = ((nominal_frame_us as f64) * SNAP_TOLERANCE_FRACTION).round() as i64;
        let lower = nominal
            .saturating_sub(tolerance_us)
            .max(*boundaries.last().unwrap_or(&start_us) + MIN_FRAME_DURATION_US);
        let upper = nominal
            .saturating_add(tolerance_us)
            .min(end_us.saturating_sub(MIN_FRAME_DURATION_US));
        let snapped = silence_centers_us
            .iter()
            .copied()
            .filter(|candidate| *candidate >= lower && *candidate <= upper)
            .min_by_key(|candidate| candidate.abs_diff(nominal))
            .unwrap_or(nominal.clamp(lower, upper));
        boundaries.push(snapped);
    }
    boundaries.push(end_us.max(*boundaries.last().unwrap_or(&start_us) + MIN_FRAME_DURATION_US));
    boundaries
}

fn waveform_silence_centers(path: &Option<String>, source_duration_us: i64) -> Vec<i64> {
    let Some(path) = path else { return Vec::new() };
    if source_duration_us <= 0 {
        return Vec::new();
    }
    let Ok(path) = Path::new(path).canonicalize() else {
        return Vec::new();
    };
    let Ok(studio_root) = crate::desktop_data::root()
        .map(|root| root.join("editing-studio"))
        .and_then(|root| root.canonicalize().map_err(|error| error.to_string()))
    else {
        return Vec::new();
    };
    if !path.is_file() || !path.starts_with(studio_root) {
        return Vec::new();
    }
    let Ok(metadata) = std::fs::metadata(&path) else {
        return Vec::new();
    };
    if metadata.len() == 0 || metadata.len() > MAX_WAVEFORM_BYTES {
        return Vec::new();
    }
    let Ok(bytes) = std::fs::read(path) else {
        return Vec::new();
    };
    let Ok(image) = image::load_from_memory(&bytes) else {
        return Vec::new();
    };
    let waveform = image.to_rgba8();
    let (width, height) = waveform.dimensions();
    if width == 0 || height < 4 || width > 20_000 || height > 2_000 {
        return Vec::new();
    }
    let baseline = height / 2;
    let silence_threshold_amplitude = 10_f64.powf(SILENCE_THRESHOLD_DB / 20.0);
    let max_vertical_silence =
        (f64::from(height) * silence_threshold_amplitude / 2.0).ceil() as u32;
    let mut quiet_columns = vec![true; width as usize];
    for x in 0..width {
        let mut furthest = 0_u32;
        for y in 0..height {
            let pixel = waveform.get_pixel(x, y).0;
            let visible = pixel[3] > 16
                && u16::from(pixel[0]) + u16::from(pixel[1]) + u16::from(pixel[2]) > 90;
            if visible {
                furthest = furthest.max(y.abs_diff(baseline));
            }
        }
        quiet_columns[x as usize] = furthest <= max_vertical_silence;
    }

    let minimum_columns = ((MIN_SILENCE_DURATION_US as u128 * width as u128)
        .div_ceil(source_duration_us as u128))
    .max(1) as usize;
    let mut centers = Vec::new();
    let mut index = 0;
    while index < quiet_columns.len() {
        if !quiet_columns[index] {
            index += 1;
            continue;
        }
        let start = index;
        while index < quiet_columns.len() && quiet_columns[index] {
            index += 1;
        }
        let length = index - start;
        if length >= minimum_columns {
            let center_x = start + length / 2;
            centers.push((source_duration_us as i128 * center_x as i128 / width as i128) as i64);
        }
    }
    centers
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_frames_are_distributed_over_one_voice_interval_without_gaps() {
        let boundaries = frame_boundaries(1_000_000, 7_000_000, 3, &[]);
        assert_eq!(boundaries, vec![1_000_000, 3_000_000, 5_000_000, 7_000_000]);
    }

    #[test]
    fn nearest_pause_inside_quarter_frame_window_is_snapped() {
        let boundaries = frame_boundaries(0, 6_000_000, 3, &[2_300_000, 4_100_000]);
        assert_eq!(boundaries, vec![0, 2_300_000, 4_100_000, 6_000_000]);
    }

    #[test]
    fn pauses_outside_tolerance_do_not_change_equal_distribution() {
        let boundaries = frame_boundaries(0, 6_000_000, 3, &[1_400_000, 4_600_000]);
        assert_eq!(boundaries, vec![0, 2_000_000, 4_000_000, 6_000_000]);
    }

    #[test]
    fn scenes_are_not_assigned_guessed_voice_intervals_when_counts_differ() {
        let voice = [VoiceClipTimeline {
            start_us: 1_000_000,
            end_us: 9_000_000,
            silence_centers_us: Vec::new(),
        }];
        let intervals = scene_audio_intervals(&voice, &[2, 2]);
        assert!(intervals.iter().all(Option::is_none));
    }

    #[test]
    fn one_voice_clip_per_scene_uses_the_scene_voice_bounds() {
        let voice = [
            VoiceClipTimeline {
                start_us: 1_000_000,
                end_us: 4_000_000,
                silence_centers_us: Vec::new(),
            },
            VoiceClipTimeline {
                start_us: 5_000_000,
                end_us: 9_000_000,
                silence_centers_us: Vec::new(),
            },
        ];
        let intervals = scene_audio_intervals(&voice, &[2, 3]);
        assert_eq!(intervals[0].unwrap().start_us, 1_000_000);
        assert_eq!(intervals[0].unwrap().end_us, 4_000_000);
        assert_eq!(intervals[1].unwrap().start_us, 5_000_000);
        assert_eq!(intervals[1].unwrap().end_us, 9_000_000);
    }

    #[test]
    fn new_scene_frame_starts_after_existing_manual_frame_clips() {
        let mut composition = Composition::blank("project-1", "Montage principal");
        composition.image_clips.push(ImageClip {
            clip_id: "manual-clip".into(),
            asset_id: "asset-1".into(),
            track_id: FRAME_TRACK_ID.into(),
            start_us: 2_000_000,
            duration_us: 1_500_000,
            design_frame_id: Some("frame-existing".into()),
            scene_id: Some("scene-1".into()),
            auto_timing: false,
        });

        let start_us = next_scene_frame_start_us(
            &composition,
            "scene-1",
            &["frame-existing", "frame-new"],
            &["manual-clip"],
        );
        assert_eq!(start_us, 3_500_000);
        assert!(!scene_timing_is_automatic(
            &composition,
            "scene-1",
            &["frame-existing", "frame-new"],
            &["manual-clip"],
        ));
    }
}
