//! Side-by-side reference video players used by the Editing Studio.
//!
//! This module owns reference-player state and the asynchronous catalog/import
//! work. The UI still owns each player's viewport and calls `sync_slot_player`
//! only for cards it actually renders; this keeps native decoders bounded by
//! the visible slot count.

use std::{
    collections::HashMap,
    fs::{self, File, OpenOptions},
    path::{Path, PathBuf},
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
    time::{SystemTime, UNIX_EPOCH},
};

use eframe::egui;

use super::{
    Composition, CompositionAsset, CompositionAssetKind, Player, PlayerEvent, PlayerMedia,
    composition_frame_rate, hash_file, inspect_composition_asset_media,
};
use crate::project_media_paths::{ProjectMediaCategory, ProjectMediaPaths};

pub const MAX_REFERENCE_SLOTS: usize = 4;
pub const DEFAULT_REFERENCE_SLOTS: usize = 1;

const VIDEO_EXTENSIONS: &[&str] = &["mp4", "mov", "mkv", "webm", "avi", "m4v"];
const MAX_FFPROBE_JSON_BYTES: usize = 2 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReferenceMediaOrigin {
    ProjectReferencesFolder,
    CompositionAssets,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReferenceMediaCandidate {
    pub id: String,
    pub label: String,
    pub path: PathBuf,
    pub sha256: String,
    pub duration_us: i64,
    pub width: u32,
    pub height: u32,
    pub fps_num: u32,
    pub fps_den: u32,
    pub origin: ReferenceMediaOrigin,
}

pub struct ReferencePlayerSlot {
    pub slot_index: usize,
    pub player: Player,
    pub source: Option<ReferenceMediaCandidate>,
    pub playhead_us: i64,
    pub playing: bool,
    pub armed_for_group: bool,
    pub muted: bool,
    pub loop_in_us: Option<i64>,
    pub loop_out_us: Option<i64>,
    pub loop_enabled: bool,
    pub error: Option<String>,
}

impl ReferencePlayerSlot {
    fn new(slot_index: usize) -> Self {
        let mut player = Player::default();
        player.set_listen_muted(true);
        player.set_listen_level(1.0);
        Self {
            slot_index,
            player,
            source: None,
            playhead_us: 0,
            playing: false,
            armed_for_group: false,
            muted: true,
            loop_in_us: None,
            loop_out_us: None,
            loop_enabled: false,
            error: None,
        }
    }
}

pub struct ReferencePlayersState {
    pub project_id: String,
    pub visible_count: usize,
    pub focused_slot: Option<usize>,
    pub montage_armed: bool,
    montage_mute_before_solo: Option<bool>,
    pub slots: [ReferencePlayerSlot; MAX_REFERENCE_SLOTS],
    pub catalog: Vec<ReferenceMediaCandidate>,
    pub catalog_loading: bool,
    pub catalog_error: Option<String>,
    pub catalog_loaded_project_id: String,
    catalog_rx: Option<Receiver<Result<Vec<ReferenceMediaCandidate>, String>>>,
    catalog_refresh_pending: bool,
    import_rx: Option<Receiver<Result<(usize, ReferenceMediaCandidate), String>>>,
    pub importing_slot: Option<usize>,
    file_dialog_rx: Option<Receiver<(usize, Option<PathBuf>)>>,
    catalog_request_project_id: Option<String>,
    import_project_id: Option<String>,
    file_dialog_project_id: Option<String>,
}

impl ReferencePlayersState {
    pub fn new(project_id: impl Into<String>) -> Self {
        Self {
            project_id: project_id.into(),
            visible_count: DEFAULT_REFERENCE_SLOTS,
            focused_slot: None,
            montage_armed: false,
            montage_mute_before_solo: None,
            slots: std::array::from_fn(ReferencePlayerSlot::new),
            catalog: Vec::new(),
            catalog_loading: false,
            catalog_error: None,
            catalog_loaded_project_id: String::new(),
            catalog_rx: None,
            catalog_refresh_pending: false,
            import_rx: None,
            importing_slot: None,
            file_dialog_rx: None,
            catalog_request_project_id: None,
            import_project_id: None,
            file_dialog_project_id: None,
        }
    }

    pub fn visible_slots(&self) -> impl Iterator<Item = &ReferencePlayerSlot> {
        self.slots
            .iter()
            .take(self.visible_count.clamp(1, MAX_REFERENCE_SLOTS))
    }

    pub fn visible_slots_mut(&mut self) -> impl Iterator<Item = &mut ReferencePlayerSlot> {
        self.slots
            .iter_mut()
            .take(self.visible_count.clamp(1, MAX_REFERENCE_SLOTS))
    }

    pub fn active_slots(&self) -> impl Iterator<Item = &ReferencePlayerSlot> {
        let focused_slot = self.focused_slot;
        self.visible_slots()
            .filter(move |slot| focused_slot.is_none_or(|index| slot.slot_index == index))
    }

    fn active_slots_mut(&mut self) -> impl Iterator<Item = &mut ReferencePlayerSlot> {
        let focused_slot = self.focused_slot;
        self.visible_slots_mut()
            .filter(move |slot| focused_slot.is_none_or(|index| slot.slot_index == index))
    }

    pub fn set_visible_count(&mut self, count: usize) {
        self.visible_count = count.clamp(1, MAX_REFERENCE_SLOTS);
        for slot in self.slots.iter_mut().skip(self.visible_count) {
            if slot.playing {
                let _ = slot.player.command("pause", None);
            }
            slot.playing = false;
            slot.armed_for_group = false;
        }
        if self
            .focused_slot
            .is_some_and(|index| index >= self.visible_count)
        {
            self.focused_slot = None;
        }
    }

    pub fn set_focused_slot(&mut self, focused_slot: Option<usize>) {
        let focused_slot = focused_slot.filter(|index| *index < self.visible_count);
        self.focused_slot = focused_slot;
        if let Some(focused_slot) = focused_slot {
            for slot in self.slots.iter_mut().take(self.visible_count) {
                if slot.slot_index == focused_slot {
                    continue;
                }
                if slot.playing {
                    let _ = slot.player.command("pause", None);
                }
                slot.playing = false;
                slot.armed_for_group = false;
            }
        }
    }

    pub fn has_cached_state(&self) -> bool {
        self.visible_count != DEFAULT_REFERENCE_SLOTS
            || self.focused_slot.is_some()
            || self.montage_mute_before_solo.is_some()
            || !self.catalog.is_empty()
            || !self.catalog_loaded_project_id.is_empty()
            || self.slots.iter().any(|slot| {
                slot.source.is_some()
                    || slot.playhead_us != 0
                    || slot.armed_for_group
                    || !slot.muted
                    || slot.loop_enabled
                    || slot.loop_in_us.is_some()
                    || slot.loop_out_us.is_some()
            })
    }

    pub fn refresh_catalog(&mut self) {
        self.catalog_loaded_project_id.clear();
        self.catalog_error = None;
        self.catalog_refresh_pending = self.catalog_rx.is_some();
    }

    /// Toggles a single reference source as the audible solo. The montage's
    /// mute state is kept here and applied to its Player by `apply_audio_state`
    /// because the montage Player is owned by Workspace.
    pub fn toggle_slot_audio_solo(&mut self, slot_index: usize) {
        if slot_index >= self.slots.len() {
            return;
        }
        if self.slots[slot_index].muted {
            for (index, other) in self.slots.iter_mut().enumerate() {
                other.muted = index != slot_index;
                other.player.set_listen_muted(other.muted);
            }
        } else {
            let slot = &mut self.slots[slot_index];
            slot.muted = true;
            slot.player.set_listen_muted(true);
        }
    }

    pub fn apply_audio_state(
        &mut self,
        workspace_player: &mut Player,
        mute_montage_on_example_audio: bool,
    ) {
        for slot in &mut self.slots {
            slot.player.set_listen_muted(slot.muted);
        }
        let solo_example_active = self
            .active_slots()
            .any(|slot| slot.source.is_some() && !slot.muted);
        if mute_montage_on_example_audio && solo_example_active {
            self.montage_mute_before_solo
                .get_or_insert_with(|| workspace_player.listen_muted());
            workspace_player.set_listen_muted(true);
        } else {
            self.restore_montage_mute_override(workspace_player);
        }
    }

    pub fn restore_montage_mute_override(&mut self, workspace_player: &mut Player) {
        if let Some(muted_before_solo) = self.montage_mute_before_solo.take() {
            workspace_player.set_listen_muted(muted_before_solo);
        }
    }

    pub fn any_armed(&self) -> bool {
        self.montage_armed
            || self
                .active_slots()
                .any(|slot| slot.armed_for_group && slot.source.is_some())
    }

    pub fn any_armed_playing(&self, montage_playing: bool) -> bool {
        (self.montage_armed && montage_playing)
            || self
                .active_slots()
                .any(|slot| slot.armed_for_group && slot.source.is_some() && slot.playing)
    }

    pub fn play_pause_armed(&mut self, workspace_player: &mut Player, montage_playing: &mut bool) {
        let pause = self.any_armed_playing(*montage_playing);
        if self.montage_armed {
            *montage_playing = !pause;
            let _ = workspace_player.command(if pause { "pause" } else { "play" }, None);
        }
        for slot in self.active_slots_mut() {
            if slot.armed_for_group && slot.source.is_some() {
                slot.playing = !pause;
                let _ = slot
                    .player
                    .command(if pause { "pause" } else { "play" }, None);
            }
        }
    }

    pub fn play_all_loaded(&mut self, workspace_player: &mut Player, montage_playing: &mut bool) {
        *montage_playing = true;
        let _ = workspace_player.command("play", None);
        for slot in self.active_slots_mut() {
            if slot.source.is_some() {
                slot.playing = true;
                let _ = slot.player.command("play", None);
            }
        }
    }

    pub fn pause_all(&mut self, workspace_player: &mut Player, montage_playing: &mut bool) {
        *montage_playing = false;
        let _ = workspace_player.command("pause", None);
        for slot in self.active_slots_mut() {
            slot.playing = false;
            let _ = slot.player.command("pause", None);
        }
    }

    pub fn pause_all_slots(&mut self) {
        for slot in &mut self.slots {
            if slot.playing {
                let _ = slot.player.command("pause", None);
            }
            slot.playing = false;
        }
    }

    pub fn set_slot_source(&mut self, slot_index: usize, source: ReferenceMediaCandidate) -> bool {
        let Some(slot) = self.slots.get_mut(slot_index) else {
            return false;
        };
        if slot.playing {
            let _ = slot.player.command("pause", None);
        }
        slot.playing = false;
        slot.playhead_us = 0;
        slot.loop_in_us = None;
        slot.loop_out_us = None;
        slot.loop_enabled = false;
        slot.error = None;
        slot.source = Some(source);
        true
    }

    /// Sets the loop-in marker of one loaded slot. When the resulting bounds are
    /// invalid the loop is disabled, matching the on-screen A/B behavior.
    pub fn set_slot_loop_in(
        &mut self,
        slot_index: usize,
        time_us: Option<i64>,
    ) -> Result<(), String> {
        let slot = self
            .slots
            .get_mut(slot_index)
            .filter(|slot| slot.source.is_some())
            .ok_or("Le slot de comparaison demandé n’a pas de vidéo chargée.")?;
        slot.loop_in_us = time_us;
        if let (Some(start), Some(end)) = (slot.loop_in_us, slot.loop_out_us)
            && start >= end
        {
            slot.loop_enabled = false;
        }
        Ok(())
    }

    /// Sets the loop-out marker of one loaded slot.
    pub fn set_slot_loop_out(
        &mut self,
        slot_index: usize,
        time_us: Option<i64>,
    ) -> Result<(), String> {
        let slot = self
            .slots
            .get_mut(slot_index)
            .filter(|slot| slot.source.is_some())
            .ok_or("Le slot de comparaison demandé n’a pas de vidéo chargée.")?;
        slot.loop_out_us = time_us;
        if let (Some(start), Some(end)) = (slot.loop_in_us, slot.loop_out_us)
            && start >= end
        {
            slot.loop_enabled = false;
        }
        Ok(())
    }

    /// Enables or disables the A/B loop of one loaded slot. Enabling requires a
    /// complete, ordered pair of bounds.
    pub fn set_slot_loop_enabled(
        &mut self,
        slot_index: usize,
        enabled: bool,
    ) -> Result<(), String> {
        let slot = self
            .slots
            .get_mut(slot_index)
            .filter(|slot| slot.source.is_some())
            .ok_or("Le slot de comparaison demandé n’a pas de vidéo chargée.")?;
        if enabled && !valid_loop(slot) {
            return Err("Le passage repéré exige un début et une fin ordonnés.".into());
        }
        slot.loop_enabled = enabled;
        Ok(())
    }

    /// Seeks one loaded slot to an absolute composition time, clamped to the
    /// last decodable frame of its source.
    pub fn seek_slot(&mut self, slot_index: usize, position_us: i64) -> Result<(), String> {
        let slot = self
            .slots
            .get_mut(slot_index)
            .filter(|slot| slot.source.is_some())
            .ok_or("Le slot de comparaison demandé n’a pas de vidéo chargée.")?;
        let source = slot.source.as_ref().expect("checked above");
        let maximum = last_frame_timestamp_us(source.duration_us, source.fps_num, source.fps_den);
        let target = position_us.clamp(0, maximum);
        slot.playhead_us = target;
        let _ = slot
            .player
            .command("seek", Some(target as f64 / 1_000_000.0));
        Ok(())
    }

    /// Detaches the media of one slot and resets its playback, markers and error.
    pub fn clear_slot(&mut self, slot_index: usize) -> Result<(), String> {
        let slot = self
            .slots
            .get_mut(slot_index)
            .ok_or("Le slot de comparaison demandé n’existe pas.")?;
        if slot.playing {
            let _ = slot.player.command("pause", None);
        }
        slot.source = None;
        slot.playing = false;
        slot.playhead_us = 0;
        slot.loop_in_us = None;
        slot.loop_out_us = None;
        slot.loop_enabled = false;
        slot.armed_for_group = false;
        slot.error = None;
        Ok(())
    }

    /// Binds the catalog entry identified by `candidate_id` to one slot.
    pub fn set_slot_source_by_id(
        &mut self,
        slot_index: usize,
        candidate_id: &str,
    ) -> Result<(), String> {
        if slot_index >= self.slots.len() {
            return Err("Le slot de comparaison demandé n’existe pas.".into());
        }
        let candidate = self
            .catalog
            .iter()
            .find(|candidate| candidate.id == candidate_id)
            .cloned()
            .ok_or("La source de référence demandée n’existe pas dans le catalogue.")?;
        self.set_slot_source(slot_index, candidate);
        Ok(())
    }

    /// `workspace_seek` receives a signed microsecond delta. Workspace owns
    /// the montage playhead, so its caller adds this delta to the live time.
    pub fn step_armed_frames(
        &mut self,
        delta_frames: i64,
        composition: Option<&Composition>,
        workspace_seek: impl FnOnce(i64),
    ) {
        let delta_frames = delta_frames.clamp(-1_000_000, 1_000_000);
        if delta_frames == 0 {
            return;
        }
        if self.montage_armed
            && let Some(composition) = composition {
                let (fps_num, fps_den) =
                    composition_frame_rate(composition.fps_num, composition.fps_den);
                workspace_seek(frame_delta_us(delta_frames, fps_num, fps_den));
            }
        for slot in self.active_slots_mut() {
            if !slot.armed_for_group || slot.source.is_none() {
                continue;
            }
            let source = slot.source.as_ref().expect("checked above");
            slot.playhead_us = stepped_time(
                slot.playhead_us,
                delta_frames,
                source.fps_num,
                source.fps_den,
                source.duration_us,
            );
            let _ = slot
                .player
                .command("seek", Some(slot.playhead_us as f64 / 1_000_000.0));
        }
    }

    /// Scans the project references folder and the Composition's video assets
    /// in a worker. Repeated calls poll completions without starting duplicate
    /// scans for the same project.
    pub fn ensure_catalog_loaded(
        &mut self,
        project_id: &str,
        composition_assets: &[CompositionAsset],
        ctx: &egui::Context,
    ) {
        self.poll_background_work(ctx);
        if self.project_id != project_id {
            self.project_id = project_id.to_owned();
            self.catalog.clear();
            self.catalog_loaded_project_id.clear();
            self.catalog_error = None;
            self.catalog_refresh_pending = false;
        }
        if (self.catalog_loaded_project_id == project_id && !self.catalog_refresh_pending)
            || self.catalog_request_project_id.as_deref() == Some(project_id)
        {
            return;
        }

        let assets = composition_assets.to_vec();
        let project_id = project_id.to_owned();
        let thread_project_id = project_id.clone();
        let (tx, rx) = mpsc::sync_channel(1);
        self.catalog_rx = Some(rx);
        self.catalog_request_project_id = Some(project_id.clone());
        self.catalog_loading = true;
        self.catalog_error = None;
        self.catalog_refresh_pending = false;
        let worker_ctx = ctx.clone();
        let spawn = std::thread::Builder::new()
            .name("studio-reference-catalog".into())
            .spawn(move || {
                let result = scan_reference_catalog(&thread_project_id, &assets);
                let _ = tx.send(result);
                worker_ctx.request_repaint();
            });
        if let Err(error) = spawn {
            self.catalog_rx = None;
            self.catalog_request_project_id = None;
            self.catalog_loading = false;
            self.catalog_error = Some(format!(
                "Impossible de lancer le catalogue des vidéos de référence : {error}"
            ));
        }
    }

    pub fn request_import_reference_file(&mut self, slot_index: usize, ctx: &egui::Context) {
        if slot_index >= MAX_REFERENCE_SLOTS
            || self.file_dialog_rx.is_some()
            || self.import_rx.is_some()
            || self.project_id.trim().is_empty()
        {
            return;
        }
        self.slots[slot_index].error = None;
        self.importing_slot = Some(slot_index);
        let project_id = self.project_id.clone();
        self.file_dialog_project_id = Some(project_id);
        let (tx, rx) = mpsc::sync_channel(1);
        self.file_dialog_rx = Some(rx);
        let worker_ctx = ctx.clone();
        let spawn = std::thread::Builder::new()
            .name("studio-reference-file-dialog".into())
            .spawn(move || {
                let path = rfd::FileDialog::new()
                    .set_title("Importer une vidéo de référence")
                    .add_filter("Vidéos", VIDEO_EXTENSIONS)
                    .pick_file();
                let _ = tx.send((slot_index, path));
                worker_ctx.request_repaint();
            });
        if let Err(error) = spawn {
            self.file_dialog_rx = None;
            self.file_dialog_project_id = None;
            self.importing_slot = None;
            self.slots[slot_index].error = Some(format!(
                "Impossible d’ouvrir le sélecteur de vidéo : {error}"
            ));
        }
    }

    /// Consumes picker/import/catalog results and loop events. Hidden slots are
    /// explicitly detached from their media so they release decoder resources.
    pub fn poll_slots_playback(
        &mut self,
        ctx: &egui::Context,
        ffmpeg: Option<&Path>,
        studio_active: bool,
        occluded: bool,
    ) {
        self.poll_background_work(ctx);
        for index in 0..MAX_REFERENCE_SLOTS {
            let should_release = index >= self.visible_count || !studio_active || occluded;
            let slot = &mut self.slots[index];
            if should_release {
                if slot.playing {
                    let _ = slot.player.command("pause", None);
                }
                slot.playing = false;
                slot.player
                    .sync(ctx, studio_active, occluded, None, ffmpeg, None);
            }
            let events = slot.player.take_events();
            for event in events {
                if !slot.player.is_current_event(&event) {
                    continue;
                }
                match event {
                    PlayerEvent::Presented { media_time, .. } => {
                        slot.playhead_us = (media_time * 1_000_000.0).round() as i64;
                        if let Some(start) = loop_wrap_target(slot, slot.playhead_us) {
                            slot.playhead_us = start;
                            let _ = slot
                                .player
                                .command("seek", Some(start as f64 / 1_000_000.0));
                        }
                    }
                    PlayerEvent::Ended { media_time, .. } => {
                        slot.playhead_us = (media_time * 1_000_000.0).round() as i64;
                        if slot.loop_enabled && valid_loop(slot) {
                            let start = slot.loop_in_us.unwrap_or(0);
                            slot.playhead_us = start;
                            let _ = slot
                                .player
                                .command("seek", Some(start as f64 / 1_000_000.0));
                            let _ = slot.player.command("play", None);
                            slot.playing = true;
                        } else {
                            slot.playing = false;
                        }
                    }
                    PlayerEvent::Error { message, .. } => {
                        slot.error = message.or_else(|| Some("Erreur de lecture vidéo.".into()));
                        slot.playing = false;
                    }
                    _ => {}
                }
            }
        }
    }

    /// Synchronizes a slot only when it has a visible viewport. Calling this
    /// for every rendered slot and `poll_slots_playback` for the rest bounds
    /// active decoders to `visible_count`.
    pub fn sync_slot_player(
        &mut self,
        slot_index: usize,
        ctx: &egui::Context,
        rect: Option<egui::Rect>,
        ffmpeg: Option<&Path>,
        studio_active: bool,
        occluded: bool,
    ) {
        let Some(slot) = self.slots.get_mut(slot_index) else {
            return;
        };
        let rect =
            rect.filter(|rect| rect.is_positive() && rect.width() >= 40.0 && rect.height() >= 40.0);
        let should_sync_media = slot_index < self.visible_count
            && studio_active
            && !occluded
            && rect.is_some()
            && slot.source.is_some();
        if !should_sync_media {
            if slot.playing {
                let _ = slot.player.command("pause", None);
            }
            slot.playing = false;
            slot.player
                .sync(ctx, studio_active, occluded, None, ffmpeg, None);
            return;
        }
        let source = slot.source.as_ref().expect("checked above");
        slot.player.set_listen_muted(slot.muted);
        slot.player.sync(
            ctx,
            studio_active,
            occluded,
            rect,
            ffmpeg,
            Some(PlayerMedia::ReferenceFile {
                slot_id: &source.id,
                path: &source.path,
                sha256: &source.sha256,
                duration_us: source.duration_us,
                width: source.width,
                height: source.height,
                fps_num: source.fps_num,
                fps_den: source.fps_den,
                playhead_us: slot.playhead_us,
                playing: slot.playing,
                max_preview_long_edge: if self.visible_count == 1 { 960 } else { 640 },
            }),
        );
        slot.error = slot.player.error().map(str::to_owned);
    }

    fn poll_background_work(&mut self, ctx: &egui::Context) {
        let catalog_message = self.catalog_rx.as_ref().map(|rx| rx.try_recv());
        match catalog_message {
            Some(Ok(result)) => {
                self.catalog_rx = None;
                let requested_project = self.catalog_request_project_id.take();
                self.catalog_loading = false;
                if requested_project.as_deref() == Some(self.project_id.as_str())
                    && !self.catalog_refresh_pending
                {
                    match result {
                        Ok(catalog) => {
                            self.catalog = catalog;
                            self.catalog_loaded_project_id = self.project_id.clone();
                            self.catalog_error = None;
                        }
                        Err(error) => self.catalog_error = Some(error),
                    }
                }
                ctx.request_repaint();
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.catalog_rx = None;
                self.catalog_request_project_id = None;
                self.catalog_loading = false;
                self.catalog_error = Some("Le catalogue des références s’est interrompu.".into());
                ctx.request_repaint();
            }
            _ => {}
        }

        let dialog_message = self.file_dialog_rx.as_ref().map(|rx| rx.try_recv());
        match dialog_message {
            Some(Ok((slot_index, path))) => {
                self.file_dialog_rx = None;
                let requested_project = self.file_dialog_project_id.take();
                if requested_project.as_deref() != Some(self.project_id.as_str()) {
                    self.importing_slot = None;
                } else if let Some(path) = path {
                    self.start_reference_import(slot_index, path, ctx);
                } else {
                    self.importing_slot = None;
                }
                ctx.request_repaint();
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.file_dialog_rx = None;
                self.file_dialog_project_id = None;
                if let Some(index) = self.importing_slot.take() {
                    self.slots[index].error =
                        Some("Le sélecteur de vidéo s’est interrompu.".into());
                }
                ctx.request_repaint();
            }
            _ => {}
        }

        let import_message = self.import_rx.as_ref().map(|rx| rx.try_recv());
        match import_message {
            Some(Ok(result)) => {
                self.import_rx = None;
                let requested_project = self.import_project_id.take();
                let requested_slot = self.importing_slot.take();
                if requested_project.as_deref() == Some(self.project_id.as_str()) {
                    match result {
                        Ok((slot_index, candidate)) => {
                            if !self
                                .catalog
                                .iter()
                                .any(|item| item.sha256 == candidate.sha256)
                            {
                                self.catalog.push(candidate.clone());
                            }
                            if let Some(slot) = self.slots.get_mut(slot_index) {
                                slot.source = Some(candidate);
                                slot.playhead_us = 0;
                                slot.playing = false;
                                slot.error = None;
                            }
                        }
                        Err(error) => {
                            if let Some(index) = requested_slot {
                                self.slots[index].error = Some(error.clone());
                            }
                            self.catalog_error = Some(error);
                        }
                    }
                }
                ctx.request_repaint();
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.import_rx = None;
                self.import_project_id = None;
                if let Some(index) = self.importing_slot.take() {
                    self.slots[index].error = Some("L’import de la vidéo s’est interrompu.".into());
                }
                ctx.request_repaint();
            }
            _ => {}
        }
    }

    fn start_reference_import(
        &mut self,
        slot_index: usize,
        source_path: PathBuf,
        ctx: &egui::Context,
    ) {
        let project_id = self.project_id.clone();
        let thread_project_id = project_id.clone();
        let (tx, rx) = mpsc::sync_channel(1);
        self.import_rx = Some(rx);
        self.import_project_id = Some(project_id);
        let worker_ctx = ctx.clone();
        let spawn = std::thread::Builder::new()
            .name("studio-reference-import".into())
            .spawn(move || {
                let result = import_reference_file(&thread_project_id, slot_index, &source_path);
                let _ = tx.send(result);
                worker_ctx.request_repaint();
            });
        if let Err(error) = spawn {
            self.import_rx = None;
            self.import_project_id = None;
            self.importing_slot = None;
            if let Some(slot) = self.slots.get_mut(slot_index) {
                slot.error = Some(format!("Impossible de lancer l’import vidéo : {error}"));
            }
        }
    }
}

impl Default for ReferencePlayersState {
    fn default() -> Self {
        Self::new(String::new())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct HashCacheKey {
    path: PathBuf,
    modified: Option<SystemTime>,
    len: u64,
}

static HASH_CACHE: OnceLock<Mutex<HashMap<HashCacheKey, String>>> = OnceLock::new();
static TEMP_FILE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

fn cached_file_hash(path: &Path) -> Result<String, String> {
    let metadata = fs::metadata(path)
        .map_err(|error| format!("Impossible de lire {} : {error}", path.display()))?;
    let key = HashCacheKey {
        path: path.canonicalize().unwrap_or_else(|_| path.to_path_buf()),
        modified: metadata.modified().ok(),
        len: metadata.len(),
    };
    let cache = HASH_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(hash) = cache
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(&key)
        .cloned()
    {
        return Ok(hash);
    }
    let hash = hash_file(path)?;
    let mut entries = cache
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if entries.len() >= 4096 {
        entries.clear();
    }
    entries.insert(key, hash.clone());
    Ok(hash)
}

pub(crate) fn scan_reference_catalog(
    project_id: &str,
    composition_assets: &[CompositionAsset],
) -> Result<Vec<ReferenceMediaCandidate>, String> {
    let media_paths = ProjectMediaPaths::for_project_id(project_id)?;
    let mut candidates = Vec::new();
    if let Some(directory) = existing_references_directory(&media_paths)? {
        let entries = fs::read_dir(&directory)
            .map_err(|error| format!("Impossible de lire le dossier des références : {error}"))?;
        for entry in entries {
            let entry =
                entry.map_err(|error| format!("Entrée de référence illisible : {error}"))?;
            let path = entry.path();
            let file_type = entry
                .file_type()
                .map_err(|error| format!("Type de fichier de référence illisible : {error}"))?;
            if !file_type.is_file() || !is_supported_video(&path) {
                continue;
            }
            let Ok(metadata) = inspect_reference_video(&path) else {
                continue;
            };
            let Ok(sha256) = cached_file_hash(&path) else {
                continue;
            };
            candidates.push(ReferenceMediaCandidate {
                id: format!("reference:{sha256}"),
                label: path
                    .file_stem()
                    .and_then(|value| value.to_str())
                    .unwrap_or("Vidéo de référence")
                    .to_owned(),
                path,
                sha256,
                duration_us: metadata.duration_us,
                width: metadata.width,
                height: metadata.height,
                fps_num: metadata.fps_num,
                fps_den: metadata.fps_den,
                origin: ReferenceMediaOrigin::ProjectReferencesFolder,
            });
        }
    }

    for asset in composition_assets
        .iter()
        .filter(|asset| asset.kind == CompositionAssetKind::Video)
    {
        let path = crate::project_media_paths::resolve_existing_media_path(&asset.path);
        if !path.is_file() {
            continue;
        }
        let sha256 = if asset.sha256.trim().is_empty() {
            let Ok(hash) = cached_file_hash(&path) else {
                continue;
            };
            hash
        } else {
            asset.sha256.to_ascii_lowercase()
        };
        let metadata = if asset.duration_us > 0 && asset.width > 0 && asset.height > 0 {
            VideoMetadata {
                duration_us: asset.duration_us,
                width: asset.width,
                height: asset.height,
                fps_num: asset.fps_num.max(1),
                fps_den: asset.fps_den.max(1),
            }
        } else {
            let Ok(metadata) = inspect_reference_video(&path) else {
                continue;
            };
            metadata
        };
        candidates.push(ReferenceMediaCandidate {
            id: asset.asset_id.clone(),
            label: asset.name.clone(),
            path,
            sha256,
            duration_us: metadata.duration_us,
            width: metadata.width,
            height: metadata.height,
            fps_num: metadata.fps_num,
            fps_den: metadata.fps_den,
            origin: ReferenceMediaOrigin::CompositionAssets,
        });
    }

    deduplicate_candidates(&mut candidates);
    candidates.sort_by(|left, right| {
        left.label
            .to_ascii_lowercase()
            .cmp(&right.label.to_ascii_lowercase())
            .then_with(|| left.id.cmp(&right.id))
    });
    Ok(candidates)
}

#[derive(Clone, Copy)]
struct VideoMetadata {
    duration_us: i64,
    width: u32,
    height: u32,
    fps_num: u32,
    fps_den: u32,
}

fn inspect_reference_video(path: &Path) -> Result<VideoMetadata, String> {
    // Reuse the composition inspector for formats it accepts. Its narrower
    // import rules are not imposed on reference media; FFprobe fallback below
    // supports the broader catalog extensions from the plan.
    if let Ok(metadata) = inspect_composition_asset_media(path, CompositionAssetKind::Video) {
        return Ok(VideoMetadata {
            duration_us: metadata.duration_us,
            width: metadata.width,
            height: metadata.height,
            fps_num: metadata.fps_num.max(1),
            fps_den: metadata.fps_den.max(1),
        });
    }

    let args = vec![
        "-v".to_owned(),
        "error".to_owned(),
        "-show_streams".to_owned(),
        "-show_format".to_owned(),
        "-of".to_owned(),
        "json".to_owned(),
        path.to_string_lossy().into_owned(),
    ];
    let output =
        crate::worker::run_scheduled_media_command("ffprobe", &args, MAX_FFPROBE_JSON_BYTES)?;
    if output.status != 0 {
        return Err(format!(
            "FFprobe ne peut pas lire {} : {}",
            path.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let value: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("Sortie FFprobe invalide : {error}"))?;
    let streams = value
        .get("streams")
        .and_then(serde_json::Value::as_array)
        .ok_or("FFprobe n’a trouvé aucune piste vidéo.")?;
    let video = streams
        .iter()
        .find(|stream| {
            stream.get("codec_type").and_then(serde_json::Value::as_str) == Some("video")
        })
        .ok_or("Le fichier ne contient aucune piste vidéo.")?;
    let width = video
        .get("width")
        .and_then(serde_json::Value::as_u64)
        .and_then(|value| u32::try_from(value).ok())
        .filter(|value| *value > 0)
        .ok_or("FFprobe n’a pas trouvé la largeur vidéo.")?;
    let height = video
        .get("height")
        .and_then(serde_json::Value::as_u64)
        .and_then(|value| u32::try_from(value).ok())
        .filter(|value| *value > 0)
        .ok_or("FFprobe n’a pas trouvé la hauteur vidéo.")?;
    let duration_seconds = value
        .get("format")
        .and_then(|format| format.get("duration"))
        .and_then(|duration| {
            duration
                .as_str()
                .and_then(|text| text.parse::<f64>().ok())
                .or_else(|| duration.as_f64())
        })
        .filter(|duration| duration.is_finite() && *duration > 0.0)
        .ok_or("FFprobe n’a pas trouvé la durée de la vidéo.")?;
    let fps = video
        .get("avg_frame_rate")
        .and_then(serde_json::Value::as_str)
        .and_then(parse_rational)
        .or_else(|| {
            video
                .get("r_frame_rate")
                .and_then(serde_json::Value::as_str)
                .and_then(parse_rational)
        })
        .filter(|(num, den)| *num > 0 && *den > 0)
        .unwrap_or((30, 1));
    Ok(VideoMetadata {
        duration_us: (duration_seconds * 1_000_000.0).round() as i64,
        width,
        height,
        fps_num: fps.0,
        fps_den: fps.1,
    })
}

fn parse_rational(value: &str) -> Option<(u32, u32)> {
    let (numerator, denominator) = value.split_once('/')?;
    Some((numerator.parse().ok()?, denominator.parse().ok()?))
}

fn existing_references_directory(paths: &ProjectMediaPaths) -> Result<Option<PathBuf>, String> {
    paths.existing_category_directory(ProjectMediaCategory::References)
}

fn ensure_references_directory(paths: &ProjectMediaPaths) -> Result<PathBuf, String> {
    paths.ensure_category_directory(ProjectMediaCategory::References)
}

pub(crate) fn import_reference_file(
    project_id: &str,
    slot_index: usize,
    source_path: &Path,
) -> Result<(usize, ReferenceMediaCandidate), String> {
    if !is_supported_video(source_path) {
        return Err("Formats vidéo acceptés : MP4, MOV, MKV, WEBM, AVI et M4V.".into());
    }
    if !source_path.is_file() {
        return Err("Le fichier vidéo sélectionné n’existe pas.".into());
    }
    let sha256 = cached_file_hash(source_path)?;
    let paths = ProjectMediaPaths::for_project_id(project_id)?;
    let directory = ensure_references_directory(&paths)?;
    for entry in fs::read_dir(&directory)
        .map_err(|error| format!("Impossible de lire les vidéos de référence : {error}"))?
    {
        let entry = entry.map_err(|error| format!("Entrée de référence illisible : {error}"))?;
        if !entry
            .file_type()
            .map(|kind| kind.is_file())
            .unwrap_or(false)
        {
            continue;
        }
        let path = entry.path();
        if !is_supported_video(&path) {
            continue;
        }
        if cached_file_hash(&path).is_ok_and(|existing| existing == sha256) {
            let candidate = reference_candidate_from_path(&path, &sha256)?;
            return Ok((slot_index, candidate));
        }
    }

    let source_name = source_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("video-reference.mp4");
    let safe_name = sanitize_file_name(source_name);
    let mut temp_path = directory.join(format!(
        ".reference-import-{}-{}-{}.tmp",
        std::process::id(),
        TEMP_FILE_SEQUENCE.fetch_add(1, Ordering::Relaxed),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    let mut input = File::open(source_path)
        .map_err(|error| format!("Impossible d’ouvrir la vidéo sélectionnée : {error}"))?;
    let mut copied = false;
    for attempt in 0..4 {
        if attempt > 0 {
            temp_path = directory.join(format!(
                ".reference-import-{}-{}-{}.tmp",
                std::process::id(),
                TEMP_FILE_SEQUENCE.fetch_add(1, Ordering::Relaxed),
                attempt
            ));
        }
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp_path)
        {
            Ok(mut output) => {
                if let Err(error) = std::io::copy(&mut input, &mut output) {
                    drop(output);
                    let _ = fs::remove_file(&temp_path);
                    return Err(format!("Impossible de copier la vidéo : {error}"));
                }
                if let Err(error) = output.sync_all() {
                    drop(output);
                    let _ = fs::remove_file(&temp_path);
                    return Err(format!("Impossible de finaliser la copie : {error}"));
                }
                copied = true;
                break;
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(format!("Impossible de préparer l’import vidéo : {error}")),
        }
    }
    if !copied {
        return Err("Impossible de réserver un fichier temporaire pour l’import.".into());
    }

    let destination = publish_without_overwrite(&temp_path, &directory, &safe_name)?;
    let candidate = match reference_candidate_from_path(&destination, &sha256) {
        Ok(candidate) => candidate,
        Err(error) => {
            let _ = fs::remove_file(&destination);
            return Err(error);
        }
    };
    Ok((slot_index, candidate))
}

fn publish_without_overwrite(
    temp_path: &Path,
    directory: &Path,
    safe_name: &str,
) -> Result<PathBuf, String> {
    let stem = Path::new(safe_name)
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("reference-video");
    let extension = Path::new(safe_name)
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("mp4");
    for suffix in 0..10_000_u32 {
        let name = if suffix == 0 {
            format!("{stem}.{extension}")
        } else {
            format!("{stem} ({suffix}).{extension}")
        };
        let destination = directory.join(name);
        match fs::hard_link(temp_path, &destination) {
            Ok(()) => {
                if let Err(error) = fs::remove_file(temp_path) {
                    let _ = fs::remove_file(&destination);
                    return Err(format!("Impossible de finaliser l’import : {error}"));
                }
                return Ok(destination);
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => {
                let _ = fs::remove_file(temp_path);
                return Err(format!("Impossible de publier la vidéo importée : {error}"));
            }
        }
    }
    let _ = fs::remove_file(temp_path);
    Err("Aucun nom de fichier libre n’a pu être réservé.".into())
}

fn reference_candidate_from_path(
    path: &Path,
    sha256: &str,
) -> Result<ReferenceMediaCandidate, String> {
    let metadata = inspect_reference_video(path)?;
    Ok(ReferenceMediaCandidate {
        id: format!("reference:{}", sha256.to_ascii_lowercase()),
        label: path
            .file_stem()
            .and_then(|value| value.to_str())
            .unwrap_or("Vidéo de référence")
            .to_owned(),
        path: path.to_path_buf(),
        sha256: sha256.to_ascii_lowercase(),
        duration_us: metadata.duration_us,
        width: metadata.width,
        height: metadata.height,
        fps_num: metadata.fps_num,
        fps_den: metadata.fps_den,
        origin: ReferenceMediaOrigin::ProjectReferencesFolder,
    })
}

fn sanitize_file_name(name: &str) -> String {
    let mut sanitized = name
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | '_' | ' ') {
                character
            } else {
                '_'
            }
        })
        .collect::<String>();
    sanitized = sanitized
        .trim_matches(|character| character == ' ' || character == '.')
        .chars()
        .take(180)
        .collect();
    if sanitized.is_empty() || sanitized == "." || sanitized == ".." {
        return "reference-video.mp4".into();
    }
    if !is_supported_video(Path::new(&sanitized)) {
        return format!("{sanitized}.mp4");
    }
    sanitized
}

fn is_supported_video(path: &Path) -> bool {
    path.extension()
        .and_then(|value| value.to_str())
        .is_some_and(|extension| {
            VIDEO_EXTENSIONS
                .iter()
                .any(|supported| supported.eq_ignore_ascii_case(extension))
        })
}

fn deduplicate_candidates(candidates: &mut Vec<ReferenceMediaCandidate>) {
    let mut seen = HashMap::<String, usize>::new();
    let mut deduplicated: Vec<ReferenceMediaCandidate> = Vec::with_capacity(candidates.len());
    for candidate in candidates.drain(..) {
        let sha = candidate.sha256.to_ascii_lowercase();
        if let Some(index) = seen.get(&sha).copied() {
            if deduplicated[index].origin == ReferenceMediaOrigin::CompositionAssets
                && candidate.origin == ReferenceMediaOrigin::ProjectReferencesFolder
            {
                deduplicated[index] = candidate;
            }
            continue;
        }
        seen.insert(sha, deduplicated.len());
        deduplicated.push(candidate);
    }
    *candidates = deduplicated;
}

fn valid_loop(slot: &ReferencePlayerSlot) -> bool {
    matches!((slot.loop_in_us, slot.loop_out_us), (Some(start), Some(end)) if end > start)
}

fn loop_wrap_target(slot: &ReferencePlayerSlot, playhead_us: i64) -> Option<i64> {
    (slot.loop_enabled
        && valid_loop(slot)
        && slot.loop_out_us.is_some_and(|end| playhead_us >= end))
    .then(|| slot.loop_in_us.unwrap_or(0))
}

fn stepped_time(
    current_us: i64,
    delta_frames: i64,
    fps_num: u32,
    fps_den: u32,
    duration_us: i64,
) -> i64 {
    let delta_us = i128::from(frame_delta_us(delta_frames, fps_num, fps_den));
    let maximum = i128::from(last_frame_timestamp_us(duration_us, fps_num, fps_den));
    i128::from(current_us.max(0))
        .saturating_add(delta_us)
        .clamp(0, maximum)
        .min(i128::from(i64::MAX)) as i64
}

pub(crate) fn last_frame_timestamp_us(duration_us: i64, fps_num: u32, fps_den: u32) -> i64 {
    let duration_us = duration_us.max(0);
    if duration_us == 0 {
        return 0;
    }
    let numerator = 1_000_000_i128 * i128::from(fps_den.max(1));
    let denominator = i128::from(fps_num.max(1));
    let frame_duration_us = numerator
        .saturating_add(denominator - 1)
        .checked_div(denominator)
        .unwrap_or(1)
        .clamp(1, i128::from(i64::MAX)) as i64;
    duration_us.saturating_sub(frame_duration_us).max(0)
}

fn frame_delta_us(delta_frames: i64, fps_num: u32, fps_den: u32) -> i64 {
    let fps_num = i128::from(fps_num.max(1));
    let fps_den = i128::from(fps_den.max(1));
    let numerator = i128::from(delta_frames)
        .saturating_mul(1_000_000)
        .saturating_mul(fps_den);
    let rounded = if numerator >= 0 {
        numerator.saturating_add(fps_num / 2) / fps_num
    } else {
        numerator.saturating_sub(fps_num / 2) / fps_num
    };
    rounded.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(id: &str) -> ReferenceMediaCandidate {
        ReferenceMediaCandidate {
            id: id.to_owned(),
            label: format!("{id}.mp4"),
            path: PathBuf::from(format!("C:/references/{id}.mp4")),
            sha256: format!("{id}-hash"),
            duration_us: 10_000_000,
            width: 1920,
            height: 1080,
            fps_num: 30,
            fps_den: 1,
            origin: ReferenceMediaOrigin::ProjectReferencesFolder,
        }
    }

    #[test]
    fn default_state_has_one_slot_nothing_armed_and_examples_muted() {
        let state = ReferencePlayersState::default();
        assert_eq!(state.visible_count, 1);
        assert!(!state.montage_armed);
        assert!(
            state
                .slots
                .iter()
                .all(|slot| !slot.armed_for_group && slot.muted)
        );
    }

    #[test]
    fn reducing_visible_count_pauses_and_disarms_hidden_slots() {
        let mut state = ReferencePlayersState::default();
        state.set_visible_count(4);
        state.set_slot_source(3, candidate("four"));
        state.slots[3].playing = true;
        state.slots[3].armed_for_group = true;

        state.set_visible_count(1);

        assert!(!state.slots[3].playing);
        assert!(!state.slots[3].armed_for_group);
        assert!(state.slots[3].source.is_some());
    }

    #[test]
    fn unmuting_one_example_mutes_other_examples() {
        let mut state = ReferencePlayersState::default();
        state.set_visible_count(2);
        state.set_slot_source(0, candidate("one"));
        state.set_slot_source(1, candidate("two"));

        state.toggle_slot_audio_solo(1);

        assert!(state.slots[0].muted);
        assert!(!state.slots[1].muted);
    }

    #[test]
    fn focusing_a_slot_disarms_and_hides_other_group_players() {
        let mut state = ReferencePlayersState::default();
        state.set_visible_count(3);
        for (index, id) in ["one", "two", "three"].into_iter().enumerate() {
            state.set_slot_source(index, candidate(id));
            state.slots[index].playing = true;
            state.slots[index].armed_for_group = true;
        }

        state.set_focused_slot(Some(1));

        assert_eq!(
            state
                .active_slots()
                .map(|slot| slot.slot_index)
                .collect::<Vec<_>>(),
            vec![1]
        );
        assert!(state.slots[1].armed_for_group);
        assert!(!state.slots[0].playing && !state.slots[0].armed_for_group);
        assert!(!state.slots[2].playing && !state.slots[2].armed_for_group);
    }

    #[test]
    fn montage_audio_mute_is_restored_after_example_solo_ends() {
        let mut state = ReferencePlayersState::default();
        state.set_slot_source(0, candidate("solo"));
        state.slots[0].muted = false;
        let mut montage = Player::default();
        montage.set_listen_muted(false);

        state.apply_audio_state(&mut montage, true);
        assert!(montage.listen_muted());

        state.slots[0].muted = true;
        state.apply_audio_state(&mut montage, true);
        assert!(!montage.listen_muted());
    }

    #[test]
    fn refresh_during_catalog_scan_discards_stale_result_and_queues_reload() {
        let mut state = ReferencePlayersState::new("project");
        let (sender, receiver) = mpsc::sync_channel(1);
        state.catalog_rx = Some(receiver);
        state.catalog_request_project_id = Some("project".into());
        state.catalog_loading = true;
        state.refresh_catalog();
        sender.send(Ok(vec![candidate("old-result")])).unwrap();

        state.poll_background_work(&egui::Context::default());

        assert!(state.catalog.is_empty());
        assert!(state.catalog_loaded_project_id.is_empty());
        assert!(state.catalog_refresh_pending);
        assert!(!state.catalog_loading);
    }

    #[test]
    fn frame_stepping_stops_at_last_decodable_frame() {
        assert_eq!(last_frame_timestamp_us(1_000_000, 30, 1), 966_666);
        assert_eq!(last_frame_timestamp_us(1_000_000, 30_000, 1_001), 966_633);
        assert_eq!(last_frame_timestamp_us(20_000, 30, 1), 0);
        assert_eq!(stepped_time(990_000, 1, 30, 1, 1_000_000), 966_666);
    }

    #[test]
    fn play_pause_armed_only_affects_armed_players() {
        let mut state = ReferencePlayersState::default();
        state.set_visible_count(2);
        state.set_slot_source(0, candidate("one"));
        state.set_slot_source(1, candidate("two"));
        state.slots[0].armed_for_group = true;
        let mut player = Player::default();
        let mut montage_playing = false;

        state.play_pause_armed(&mut player, &mut montage_playing);

        assert!(state.slots[0].playing);
        assert!(!state.slots[1].playing);
        assert!(!montage_playing);
    }

    #[test]
    fn ab_loop_wraps_playhead_to_in_bound() {
        let mut slot = ReferencePlayerSlot::new(0);
        slot.source = Some(candidate("loop"));
        slot.loop_in_us = Some(1_000_000);
        slot.loop_out_us = Some(2_000_000);
        slot.loop_enabled = true;

        assert_eq!(loop_wrap_target(&slot, 1_999_999), None);
        assert_eq!(loop_wrap_target(&slot, 2_000_000), Some(1_000_000));
    }

    #[test]
    fn slot_loop_bounds_require_ordering_and_a_loaded_source() {
        let mut state = ReferencePlayersState::default();
        assert!(state.set_slot_loop_in(0, Some(0)).is_err());
        state.set_slot_source(0, candidate("one"));
        state.set_slot_loop_in(0, Some(2_000_000)).unwrap();
        state.set_slot_loop_out(0, Some(1_000_000)).unwrap();
        assert!(!state.slots[0].loop_enabled);
        assert!(state.set_slot_loop_enabled(0, true).is_err());
        state.set_slot_loop_out(0, Some(3_000_000)).unwrap();
        state.set_slot_loop_enabled(0, true).unwrap();
        assert!(state.slots[0].loop_enabled);
    }

    #[test]
    fn seek_slot_clamps_to_the_last_decodable_frame() {
        let mut state = ReferencePlayersState::default();
        state.set_slot_source(0, candidate("one"));
        state.seek_slot(0, 99_000_000).unwrap();
        let source = state.slots[0].source.as_ref().unwrap();
        assert_eq!(
            state.slots[0].playhead_us,
            last_frame_timestamp_us(source.duration_us, source.fps_num, source.fps_den)
        );
        state.seek_slot(0, -5).unwrap();
        assert_eq!(state.slots[0].playhead_us, 0);
    }

    #[test]
    fn clear_slot_resets_every_field_and_disarms() {
        let mut state = ReferencePlayersState::default();
        state.set_slot_source(0, candidate("one"));
        state.slots[0].playhead_us = 500_000;
        state.slots[0].loop_in_us = Some(0);
        state.slots[0].loop_out_us = Some(1_000_000);
        state.slots[0].loop_enabled = true;
        state.slots[0].armed_for_group = true;
        state.clear_slot(0).unwrap();
        let slot = &state.slots[0];
        assert!(slot.source.is_none());
        assert_eq!(slot.playhead_us, 0);
        assert!(slot.loop_in_us.is_none());
        assert!(slot.loop_out_us.is_none());
        assert!(!slot.loop_enabled);
        assert!(!slot.armed_for_group);
    }

    #[test]
    fn set_slot_source_by_id_uses_the_catalog() {
        let mut state = ReferencePlayersState::default();
        assert!(state.set_slot_source_by_id(0, "missing").is_err());
        state.catalog.push(candidate("known"));
        state.set_slot_source_by_id(0, "known").unwrap();
        assert_eq!(
            state.slots[0]
                .source
                .as_ref()
                .map(|source| source.id.as_str()),
            Some("known")
        );
    }
}
