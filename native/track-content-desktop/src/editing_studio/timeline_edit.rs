use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

use super::composition::{CompositionClipEffect, CompositionSequence, MAX_CLIPS};
use super::image_sequencer::{
    DEFAULT_SEQUENCER_CADENCE_US, MAX_SEQUENCER_CADENCE_US, MIN_SEQUENCER_CADENCE_US,
};
use super::image_sequencer::{
    ImageSequencerInstance, SequencerCropMode, SequencerLayout, SequencerPacingMode, SequencerSlot,
    recalculate_sequencer_timing,
};
use super::motion_craft_recipes::{share_recipe_after_duplicate, share_recipe_after_split};
use super::{
    AnimationProperty, AudioClip, AudioClipKind, CanvasBackgroundMode, ClipTransformGroup,
    ClipVisualVariation, Composition, CompositionAspectRatio, CompositionAsset,
    CompositionAssetKind, CompositionBlendMode, CompositionClipEffectKind, CompositionClipMask,
    CompositionKeyframe, CompositionRenderEngine, GraphicClip, ImageClip, KeyframeInterpolation,
    MAX_COMPOSITION_DURATION_US, MAX_COMPOSITION_TRACKS, MediaFitMode, TextAlignment, TextClip,
    TextClipBoxStyle, TextPresetKind, VideoClip, animation::{prune_keyframes_for_clip, split_keyframes},
    build_preset_clip_and_treatment, frame_to_us, scale_video_time_us, us_to_frame,
    validate_video_playback_rate,
};

pub const VIDEO_AB_BLOCK_DURATION_US: i64 = 3_000_000;
const MAX_RIPPLE_REMOVAL_RANGES: usize = 2_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VideoAbAssemblyResult {
    /// Ordered IDs of the generated timeline segments.
    pub clip_ids: Vec<String>,
    /// ID of the first A segment, which the editor should select after commit.
    pub first_clip_id: String,
    pub start_us: i64,
    pub duration_us: i64,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoAbPattern {
    Regular,
    Asymmetric,
    Crescendo,
}

impl Default for VideoAbPattern {
    fn default() -> Self {
        Self::Regular
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackPasteTimingInput {
    PreserveOriginalTimecodes,
    AtPlayhead,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoAbAudioMode {
    Mute,
    KeepAudioA,
    Alternate,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum ImageSequencerSlotEdit {
    AddSlot {
        asset_id: String,
        #[serde(default)]
        index: Option<usize>,
        #[serde(default)]
        duration_us: Option<i64>,
        #[serde(default)]
        label: Option<String>,
    },
    RemoveSlot {
        slot_id: String,
    },
    ReorderSlot {
        slot_id: String,
        index: usize,
    },
    SetSlot {
        slot_id: String,
        #[serde(default)]
        asset_id: Option<String>,
        #[serde(default)]
        duration_us: Option<i64>,
        #[serde(default)]
        label: Option<String>,
        #[serde(default)]
        crop_mode: Option<SequencerCropMode>,
    },
}

impl Default for VideoAbAudioMode {
    fn default() -> Self {
        Self::Mute
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VideoAbOptions {
    pub pattern: VideoAbPattern,
    pub duration_a_us: i64,
    pub duration_b_us: i64,
    pub audio_mode: VideoAbAudioMode,
}

impl Default for VideoAbOptions {
    fn default() -> Self {
        Self {
            pattern: VideoAbPattern::Regular,
            duration_a_us: VIDEO_AB_BLOCK_DURATION_US,
            duration_b_us: VIDEO_AB_BLOCK_DURATION_US,
            audio_mode: VideoAbAudioMode::Mute,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VideoAbSource {
    A,
    B,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VideoAbSegmentPreview {
    pub source: VideoAbSource,
    pub duration_us: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VideoAbAssemblyPreview {
    pub start_us: i64,
    pub duration_us: i64,
    pub segment_count: usize,
    pub sequence_name: String,
    pub track_name: String,
    pub segments: Vec<VideoAbSegmentPreview>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PlannedVideoAbSegment {
    source: VideoAbSource,
    source_offset_us: i64,
    duration_us: i64,
}

struct VideoAbAssemblyPlan {
    clip_a: VideoClip,
    clip_b: VideoClip,
    sequence_index: usize,
    index_a: usize,
    index_b: usize,
    pair_start_us: i64,
    pair_end_us: i64,
    pair_duration_us: i64,
    segments: Vec<PlannedVideoAbSegment>,
}

/// A validated edit against a composition's timeline.
///
/// Timeline positions and source positions are separate: `start_us` is where a
/// clip appears in the composition, while `source_in_us` is the offset in its
/// asset. Video playback maps a timeline time `t` to
/// `source_in_us + round((t - start_us) * playback_rate)`; audio remains at 1×.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum TimelineEdit {
    Split {
        clip_id: String,
        at_us: i64,
    },
    Trim {
        clip_id: String,
        source_in_us: i64,
        duration_us: i64,
    },
    SetBounds {
        clip_id: String,
        start_us: i64,
        source_in_us: i64,
        duration_us: i64,
    },
    Move {
        clip_id: String,
        start_us: i64,
    },
    /// Moves one boundary between adjacent image slots without splitting either slot.
    MoveImageSequencerBoundary {
        instance_id: String,
        left_slot_id: String,
        right_slot_id: String,
        /// Absolute timeline timecode of the shared boundary.
        boundary_us: i64,
    },
    AddImageSequencer {
        #[serde(default)]
        instance_id: Option<String>,
        track_id: String,
        start_us: i64,
        asset_ids: Vec<String>,
        #[serde(default)]
        layout: Option<SequencerLayout>,
        #[serde(default)]
        pacing_mode: Option<SequencerPacingMode>,
        #[serde(default)]
        cadence_us: Option<i64>,
        #[serde(default)]
        motion_style: Option<String>,
        #[serde(default)]
        transition_style: Option<String>,
        #[serde(default)]
        effect_style: Option<String>,
        #[serde(default)]
        accent_color: Option<String>,
    },
    UpdateImageSequencer {
        instance_id: String,
        #[serde(default)]
        layout: Option<SequencerLayout>,
        #[serde(default)]
        pacing_mode: Option<SequencerPacingMode>,
        #[serde(default)]
        cadence_us: Option<i64>,
        #[serde(default)]
        motion_style: Option<String>,
        #[serde(default)]
        transition_style: Option<String>,
        #[serde(default)]
        effect_style: Option<String>,
        #[serde(default)]
        accent_color: Option<String>,
        #[serde(default)]
        is_collapsed: Option<bool>,
    },
    EditImageSequencerSlots {
        instance_id: String,
        operation: ImageSequencerSlotEdit,
    },
    AssembleVideoAb {
        clip_a_id: String,
        clip_b_id: String,
        #[serde(default)]
        pattern: Option<VideoAbPattern>,
        #[serde(default)]
        duration_a_us: Option<i64>,
        #[serde(default)]
        duration_b_us: Option<i64>,
        #[serde(default)]
        audio_mode: Option<VideoAbAudioMode>,
    },
    Delete {
        clip_id: String,
        #[serde(default)]
        ripple: bool,
    },
    /// Removes the selected interval and closes the gap on one designated track only.
    DeleteWithTrackRipple {
        clip_id: String,
        track_id: String,
    },
    AddMarker {
        marker_id: String,
        time_us: i64,
        label: String,
    },
    DeleteMarker {
        marker_id: String,
    },
    /// Removes several timeline intervals as one ripple edit across every track.
    /// Ranges are `(start_us, end_us)` in ascending timeline coordinates.
    RemoveRanges {
        clip_id: String,
        ranges: Vec<(i64, i64)>,
    },
    KeepRange {
        clip_id: String,
        source_in_us: i64,
        duration_us: i64,
    },
    SetPlaybackRate {
        clip_id: String,
        playback_rate: f64,
    },
    SetAspectRatio {
        aspect_ratio: CompositionAspectRatio,
    },
    SetFitMode {
        clip_id: String,
        fit_mode: MediaFitMode,
    },
    SetFramingMode {
        clip_id: String,
        fit_mode: MediaFitMode,
        background_mode: CanvasBackgroundMode,
    },
    SetCanvasBackgroundColor {
        clip_id: String,
        color: String,
    },
    AddClipEffect {
        clip_id: String,
        effect_id: String,
        kind: CompositionClipEffectKind,
        intensity: f32,
    },
    SetClipEffectIntensity {
        clip_id: String,
        effect_id: String,
        intensity: f32,
    },
    SetClipEffectEnabled {
        clip_id: String,
        effect_id: String,
        enabled: bool,
    },
    /// Sets one independent video variation on all listed clips as a single undoable edit.
    SetClipVariation {
        clip_ids: Vec<String>,
        variation: ClipVisualVariation,
        enabled: bool,
    },
    RemoveClipEffect {
        clip_id: String,
        effect_id: String,
    },
    SetClipBlendMode {
        clip_id: String,
        blend_mode: CompositionBlendMode,
    },
    SetClipMask {
        clip_id: String,
        mask: Option<CompositionClipMask>,
    },
    CreateTransformGroup {
        group_id: String,
        name: String,
        member_clip_ids: Vec<String>,
    },
    DeleteTransformGroup {
        group_id: String,
    },
    /// Enables or disables several clip occurrences as one undoable edit (`V`).
    SetClipsEnabled {
        clip_ids: Vec<String>,
        enabled: bool,
    },
    /// Copies the embedded audio of a video clip onto an audio track and silences its source.
    ExtractVideoAudio {
        video_clip_id: String,
        audio_clip_id: String,
        target_track_id: String,
    },
    /// Points one clip at another media asset, leaving sibling clips on the old asset untouched.
    ReplaceClipAsset {
        clip_id: String,
        new_asset_id: String,
    },
    AddTrack {
        track_id: String,
        name: String,
    },
    RenameTrack {
        track_id: String,
        name: String,
    },
    MoveTrack {
        track_id: String,
        index: usize,
    },
    DeleteTrack {
        track_id: String,
    },
    SetTrackState {
        track_id: String,
        locked: bool,
        visible: bool,
        muted: bool,
    },
    SetClipTrack {
        clip_id: String,
        track_id: String,
    },
    SetKeyframe {
        clip_id: String,
        property: AnimationProperty,
        frame: u32,
        value: f64,
        #[serde(default)]
        interpolation: KeyframeInterpolation,
    },
    RemoveKeyframe {
        clip_id: String,
        property: AnimationProperty,
        frame: u32,
    },
    /// Selects the render engine persisted with the composition.
    SetRenderEngine {
        render_engine: CompositionRenderEngine,
    },
    /// Adds a text clip with optional preset styling and explicit overrides.
    AddTextClip {
        #[serde(default)]
        clip_id: Option<String>,
        track_id: String,
        start_us: i64,
        duration_us: i64,
        text: String,
        #[serde(default)]
        preset: Option<TextPresetKind>,
        #[serde(default)]
        font_size_px: Option<f32>,
        #[serde(default)]
        color_hex: Option<String>,
        #[serde(default)]
        x_percent: Option<f32>,
        #[serde(default)]
        y_percent: Option<f32>,
        #[serde(default)]
        alignment: Option<TextAlignment>,
        #[serde(default)]
        bold: Option<bool>,
        #[serde(default)]
        box_style: Option<TextClipBoxStyle>,
    },
    /// Updates text properties; omitted fields keep their stored value and an
    /// explicit `null` `box_style` removes the card.
    UpdateTextClip {
        clip_id: String,
        #[serde(default)]
        text: Option<String>,
        #[serde(default)]
        font_size_px: Option<f32>,
        #[serde(default)]
        color_hex: Option<String>,
        #[serde(default)]
        x_percent: Option<f32>,
        #[serde(default)]
        y_percent: Option<f32>,
        #[serde(default)]
        alignment: Option<TextAlignment>,
        #[serde(default)]
        bold: Option<bool>,
        /// Missing keeps the stored card, `null` removes it, an object replaces it.
        #[serde(default, deserialize_with = "deserialize_present_nullable")]
        box_style: Option<Option<TextClipBoxStyle>>,
    },
    /// Adds an independently editable graphic layer.
    AddGraphicClip {
        #[serde(default)]
        clip_id: Option<String>,
        track_id: String,
        start_us: i64,
        duration_us: i64,
        label: String,
        color_hex: String,
        x_percent: f32,
        y_percent: f32,
        box_style: TextClipBoxStyle,
    },
    /// Updates the editable presentation properties of a graphic layer.
    UpdateGraphicClip {
        clip_id: String,
        #[serde(default)]
        label: Option<String>,
        #[serde(default)]
        color_hex: Option<String>,
        #[serde(default)]
        x_percent: Option<f32>,
        #[serde(default)]
        y_percent: Option<f32>,
        #[serde(default)]
        box_style: Option<TextClipBoxStyle>,
    },
    /// Updates audio clip settings; omitted fields keep their stored value.
    SetAudioClip {
        clip_id: String,
        #[serde(default)]
        kind: Option<AudioClipKind>,
        #[serde(default)]
        gain: Option<f32>,
        #[serde(default)]
        fade_in_us: Option<i64>,
        #[serde(default)]
        fade_out_us: Option<i64>,
        #[serde(default)]
        narration_text: Option<String>,
    },
    /// Copies one clip with its presentation settings and keyframes.
    DuplicateClip {
        clip_id: String,
        #[serde(default)]
        new_clip_id: Option<String>,
        #[serde(default)]
        start_us: Option<i64>,
        #[serde(default)]
        track_id: Option<String>,
    },
    /// Links the listed clips so they move together (`Ctrl+G`).
    LinkClipGroup {
        clip_ids: Vec<String>,
    },
    /// Detaches the listed clips from their linked group or template (`Ctrl+Shift+G`).
    UnlinkClipGroup {
        clip_ids: Vec<String>,
    },
    SetFrameRate {
        fps_num: u32,
        fps_den: u32,
    },
    SetDimensions {
        width: u32,
        height: u32,
    },
    SetCreativeCostProfile {
        cost_profile: super::CreativeCostProfile,
    },
    UpdateImageClip {
        clip_id: String,
        #[serde(default)]
        start_us: Option<i64>,
        #[serde(default)]
        duration_us: Option<i64>,
        #[serde(default, deserialize_with = "deserialize_present_nullable")]
        design_frame_id: Option<Option<String>>,
        #[serde(default, deserialize_with = "deserialize_present_nullable")]
        scene_id: Option<Option<String>>,
        #[serde(default)]
        auto_timing: Option<bool>,
    },
    TrimDesignClipRipple {
        clip_id: String,
        duration_us: i64,
    },
    TrimDesignClipRollStart {
        clip_id: String,
        start_us: i64,
    },
    RemoveAsset {
        asset_id: String,
        #[serde(default)]
        remove_referencing_clips: bool,
    },
    DuplicateTrack {
        track_id: String,
        #[serde(default)]
        new_track_id: Option<String>,
        #[serde(default)]
        insert_after_track_id: Option<String>,
        #[serde(default)]
        paste_timing: Option<TrackPasteTimingInput>,
        #[serde(default)]
        playhead_us: Option<i64>,
    },
    CopyTrackToTrack {
        source_track_id: String,
        target_track_id: String,
        #[serde(default)]
        paste_timing: Option<TrackPasteTimingInput>,
        #[serde(default)]
        playhead_us: Option<i64>,
    },
    /// Plie ou déplie les lignes de timeline d’un gabarit posé.
    SetTemplateInstanceCollapsed {
        instance_id: String,
        collapsed: bool,
    },
    /// Affiche un composant du gabarit et masque ses voisins.
    IsolateTemplateComponent {
        instance_id: String,
        component_track: String,
    },
    /// Retire un composant et ses calques du gabarit posé.
    RemoveTemplateComponent {
        instance_id: String,
        component_track: String,
    },
    /// Détache un composant en calques libres, sans changer leur minutage.
    ExtractTemplateComponent {
        instance_id: String,
        component_track: String,
    },
    /// Retire tous les calques d’un gabarit posé et ses pistes devenues vides.
    RemoveTemplateInstance {
        instance_id: String,
    },
}

/// An atomic edit to a composition's explicit narrative ordering.
///
/// These edits keep sequence order and contiguous timeline placement in sync.
/// Reordering changes `start_us`; MoveClip can also change the selected member's
/// track. Source offsets, durations, and keyframes remain intact. Linked clips
/// outside the sequence follow their anchor with the same offset and keep their
/// track. TextAudio passage links are kept and marked for review when a linked
/// clip moves in time.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum SequenceEdit {
    Create {
        sequence_id: String,
        name: String,
    },
    AddClip {
        sequence_id: String,
        clip_id: String,
    },
    ReorderClip {
        sequence_id: String,
        clip_id: String,
        /// Final zero-based position among the sequence's current members.
        index: usize,
    },
    MoveClip {
        sequence_id: String,
        clip_id: String,
        /// Final zero-based position among the sequence's current members.
        index: usize,
        track_id: String,
        /// Optional final start of the moved member. When present, the whole
        /// sequence is translated while preserving its contiguous order.
        target_start_us: Option<i64>,
    },
}

fn timeline_edit_clip_id(edit: &TimelineEdit) -> Option<&str> {
    match edit {
        TimelineEdit::Split { clip_id, .. }
        | TimelineEdit::Trim { clip_id, .. }
        | TimelineEdit::SetBounds { clip_id, .. }
        | TimelineEdit::Move { clip_id, .. }
        | TimelineEdit::Delete { clip_id, .. }
        | TimelineEdit::DeleteWithTrackRipple { clip_id, .. }
        | TimelineEdit::RemoveRanges { clip_id, .. }
        | TimelineEdit::KeepRange { clip_id, .. }
        | TimelineEdit::SetPlaybackRate { clip_id, .. }
        | TimelineEdit::SetFitMode { clip_id, .. }
        | TimelineEdit::SetFramingMode { clip_id, .. }
        | TimelineEdit::SetCanvasBackgroundColor { clip_id, .. }
        | TimelineEdit::AddClipEffect { clip_id, .. }
        | TimelineEdit::SetClipEffectIntensity { clip_id, .. }
        | TimelineEdit::SetClipEffectEnabled { clip_id, .. }
        | TimelineEdit::RemoveClipEffect { clip_id, .. }
        | TimelineEdit::SetClipBlendMode { clip_id, .. }
        | TimelineEdit::SetClipMask { clip_id, .. }
        | TimelineEdit::ReplaceClipAsset { clip_id, .. }
        | TimelineEdit::SetClipTrack { clip_id, .. }
        | TimelineEdit::SetKeyframe { clip_id, .. }
        | TimelineEdit::RemoveKeyframe { clip_id, .. }
        | TimelineEdit::UpdateTextClip { clip_id, .. }
        | TimelineEdit::UpdateGraphicClip { clip_id, .. }
        | TimelineEdit::SetAudioClip { clip_id, .. }
        | TimelineEdit::UpdateImageClip { clip_id, .. }
        | TimelineEdit::TrimDesignClipRipple { clip_id, .. }
        | TimelineEdit::TrimDesignClipRollStart { clip_id, .. }
        | TimelineEdit::DuplicateClip { clip_id, .. } => Some(clip_id),
        _ => None,
    }
}

fn move_image_sequencer_boundary(
    instance: &mut ImageSequencerInstance,
    left_slot_id: &str,
    right_slot_id: &str,
    boundary_us: i64,
) -> Result<(), String> {
    let left_index = instance
        .slots
        .iter()
        .position(|slot| slot.slot_id == left_slot_id)
        .ok_or("Le slot gauche n’existe pas dans ce séquenceur.")?;
    let right_index = instance
        .slots
        .iter()
        .position(|slot| slot.slot_id == right_slot_id)
        .ok_or("Le slot droit n’existe pas dans ce séquenceur.")?;
    if right_index != left_index + 1 {
        return Err("La frontière doit séparer deux slots adjacents.".into());
    }

    let mut left_start_us = instance.start_us;
    for slot in &instance.slots[..left_index] {
        left_start_us = left_start_us
            .checked_add(slot.duration_us)
            .ok_or("La position de la frontière dépasse les limites temporelles.")?;
    }
    let left_end_us = left_start_us
        .checked_add(instance.slots[left_index].duration_us)
        .ok_or("La position de la frontière dépasse les limites temporelles.")?;
    let right_end_us = left_end_us
        .checked_add(instance.slots[right_index].duration_us)
        .ok_or("La position de la frontière dépasse les limites temporelles.")?;
    if boundary_us <= left_start_us || boundary_us >= right_end_us {
        return Err("La frontière doit laisser une durée positive aux deux slots.".into());
    }

    let left_duration_us = boundary_us - left_start_us;
    let right_duration_us = right_end_us - boundary_us;
    let left_slot = &mut instance.slots[left_index];
    left_slot.duration_us = left_duration_us;
    left_slot.manual_timing = true;
    let right_slot = &mut instance.slots[right_index];
    right_slot.duration_us = right_duration_us;
    right_slot.manual_timing = true;
    Ok(())
}

fn trim_image_sequencer_right(
    instance: &mut ImageSequencerInstance,
    duration_us: i64,
    marker_cues: &[i64],
) -> Result<(), String> {
    if duration_us <= 0 {
        return Err("La durée du séquenceur doit rester positive.".into());
    }
    if duration_us == instance.duration_us {
        return Ok(());
    }
    let new_end_us = instance
        .start_us
        .checked_add(duration_us)
        .ok_or("La plage du séquenceur dépasse les limites temporelles.")?;
    if instance.start_us < 0 || new_end_us > MAX_COMPOSITION_DURATION_US {
        return Err("La plage du séquenceur est invalide.".into());
    }
    if instance.slots.is_empty() {
        instance.duration_us = duration_us;
        return Ok(());
    }
    if !instance.slots.is_empty() && duration_us < instance.slots.len() as i64 {
        return Err("Le trim doit conserver au moins une microseconde par slot.".into());
    }

    let duration_delta_us = duration_us.saturating_sub(instance.duration_us);
    match instance.pacing_mode {
        SequencerPacingMode::EqualDuration => {
            let manual_duration_us = instance
                .slots
                .iter()
                .filter(|slot| slot.manual_timing)
                .try_fold(0_i64, |sum, slot| sum.checked_add(slot.duration_us))
                .ok_or("La durée manuelle cumulée dépasse les limites temporelles.")?;
            if manual_duration_us > duration_us {
                return Err("Les slots manuels dépassent la durée du trim.".into());
            }
            if instance.slots.iter().all(|slot| slot.manual_timing)
                && manual_duration_us != duration_us
            {
                return Err(
                    "La durée du trim ne correspond pas aux slots manuels; leur durée est préservée.".into(),
                );
            }
            instance.duration_us = duration_us;
            recalculate_sequencer_timing(instance, &[])?;
        }
        SequencerPacingMode::MarkerSync => {
            instance.duration_us = duration_us;
            recalculate_sequencer_timing(instance, marker_cues)?;
        }
        SequencerPacingMode::VoiceSync => {
            let last_slot = instance
                .slots
                .last_mut()
                .ok_or("Le séquenceur ne contient aucun slot à rogner.")?;
            let last_duration_us = last_slot
                .duration_us
                .checked_add(duration_delta_us)
                .ok_or("La durée du dernier slot dépasse les limites temporelles.")?;
            if last_duration_us <= 0 {
                return Err("Le trim doit conserver au moins une microseconde par slot.".into());
            }
            last_slot.duration_us = last_duration_us;
            last_slot.manual_timing = true;
            instance.duration_us = duration_us;
        }
        SequencerPacingMode::FixedCadence => {
            adjust_sequencer_suffix(instance, duration_us)?;
        }
    }
    Ok(())
}

fn adjust_sequencer_suffix(
    instance: &mut ImageSequencerInstance,
    duration_us: i64,
) -> Result<(), String> {
    let current_duration_us = instance
        .slots
        .iter()
        .try_fold(0_i64, |sum, slot| sum.checked_add(slot.duration_us));
    let current_duration_us =
        current_duration_us.ok_or("La durée cumulée des slots dépasse les limites temporelles.")?;
    if instance.slots.is_empty() {
        instance.duration_us = duration_us;
        return Ok(());
    }

    if duration_us > current_duration_us {
        let last_slot = instance
            .slots
            .iter_mut()
            .rev()
            .find(|slot| !slot.manual_timing)
            .ok_or("Le trim ne peut pas modifier les slots manuels.")?;
        last_slot.duration_us = last_slot
            .duration_us
            .checked_add(duration_us - current_duration_us)
            .ok_or("La durée du dernier slot dépasse les limites temporelles.")?;
        last_slot.manual_timing = true;
    } else if duration_us < current_duration_us {
        let mut remaining_us = current_duration_us - duration_us;
        for slot in instance
            .slots
            .iter_mut()
            .rev()
            .filter(|slot| !slot.manual_timing)
        {
            if remaining_us == 0 {
                break;
            }
            let reducible_us = slot.duration_us - 1;
            let reduction_us = reducible_us.min(remaining_us);
            slot.duration_us -= reduction_us;
            remaining_us -= reduction_us;
            if reduction_us > 0 {
                slot.manual_timing = true;
            }
        }
        if remaining_us > 0 {
            return Err(
                "Les slots automatiques ne disposent pas d’assez de durée pour ce trim sans modifier les slots manuels.".into(),
            );
        }
    }

    instance.duration_us = duration_us;
    Ok(())
}

impl Composition {
    pub fn ripple_would_disrupt_audio_treatment(&self, ranges: &[(i64, i64)]) -> bool {
        let affected_audio_clip_ids = self
            .audio_clips
            .iter()
            .filter(|clip| {
                let raw_end_us = clip.start_us.saturating_add(clip.duration_us);
                let effective_start_us =
                    self.effective_audio_clip_start_us(&clip.clip_id, clip.start_us);
                let effective_end_us = effective_start_us.saturating_add(clip.duration_us);
                let affected_end_us = raw_end_us.max(effective_end_us);
                ranges
                    .iter()
                    .any(|(start_us, _)| affected_end_us > *start_us)
            })
            .map(|clip| clip.clip_id.as_str())
            .collect::<HashSet<_>>();
        let affected_video_clip_ids = self
            .video_clips
            .iter()
            .filter(|clip| {
                let clip_end_us = clip.start_us.saturating_add(clip.duration_us);
                ranges.iter().any(|(start_us, _)| clip_end_us > *start_us)
            })
            .map(|clip| clip.clip_id.as_str())
            .collect::<HashSet<_>>();

        self.text_audio.audio.iter().any(|treatment| {
            let target_clip_id = treatment.clip_id.as_str();
            let audio_target_affected = affected_audio_clip_ids.contains(target_clip_id);
            let video_target_affected = affected_video_clip_ids.contains(target_clip_id);
            let audio_target_has_anchor = audio_target_affected && treatment.anchor.is_some();
            ((audio_target_affected || video_target_affected)
                && (audio_target_has_anchor
                    || !treatment.envelope.is_empty()
                    || treatment.ducking.is_some()))
                || treatment.ducking.as_ref().is_some_and(|ducking| {
                    ducking.voice_clip_ids.iter().any(|clip_id| {
                        affected_audio_clip_ids.contains(clip_id.as_str())
                            || affected_video_clip_ids.contains(clip_id.as_str())
                    })
                })
        })
    }

    /// Applies a sequence edit and its contiguous time mapping as one transaction.
    /// Each clip keeps its track; unsequenced overlays retain their current times.
    pub fn apply_sequence_edit(&mut self, edit: &SequenceEdit) -> Result<(), String> {
        let mut candidate = self.clone();
        match edit {
            SequenceEdit::Create { sequence_id, name } => {
                if candidate
                    .sequences
                    .iter()
                    .any(|sequence| sequence.sequence_id == *sequence_id)
                {
                    return Err("Une séquence porte déjà cet identifiant.".into());
                }
                candidate.sequences.push(CompositionSequence {
                    sequence_id: sequence_id.clone(),
                    name: name.clone(),
                    clip_ids: Vec::new(),
                });
            }
            SequenceEdit::AddClip {
                sequence_id,
                clip_id,
            } => {
                if !candidate.clip_exists(clip_id) {
                    return Err("Le clip à ajouter n’existe pas dans cette composition.".into());
                }
                if candidate
                    .sequences
                    .iter()
                    .any(|sequence| sequence.clip_ids.iter().any(|member| member == clip_id))
                {
                    return Err("Ce clip appartient déjà à une séquence narrative.".into());
                }
                candidate.validate_sequences_ignoring_clip(Some(clip_id))?;
                let sequence_index = candidate
                    .sequences
                    .iter()
                    .position(|sequence| sequence.sequence_id == *sequence_id)
                    .ok_or("La séquence cible n’existe pas.")?;
                let old_members = candidate.sequences[sequence_index].clip_ids.clone();
                let mut next_members = old_members.clone();
                next_members.push(clip_id.clone());
                let first_start_us = old_members
                    .first()
                    .and_then(|member| candidate.clip_timing_on_track(member))
                    .map(|(start_us, _, _)| start_us)
                    .or_else(|| {
                        candidate
                            .clip_timing_on_track(clip_id)
                            .map(|(start_us, _, _)| start_us)
                    })
                    .ok_or("La séquence ne peut pas déterminer son point de départ.")?;
                reflow_sequence(
                    self,
                    &mut candidate,
                    sequence_index,
                    next_members,
                    first_start_us,
                )?;
            }
            SequenceEdit::ReorderClip {
                sequence_id,
                clip_id,
                index,
            } => {
                candidate.validate_sequences()?;
                let sequence_index = candidate
                    .sequences
                    .iter()
                    .position(|sequence| sequence.sequence_id == *sequence_id)
                    .ok_or("La séquence cible n’existe pas.")?;
                let old_members = candidate.sequences[sequence_index].clip_ids.clone();
                let current_index = old_members
                    .iter()
                    .position(|member| member == clip_id)
                    .ok_or("Le clip à réordonner n’appartient pas à cette séquence.")?;
                if *index >= old_members.len() {
                    return Err(
                        "La position de réordonnancement dépasse les limites de la séquence."
                            .into(),
                    );
                }
                let first_start_us = old_members
                    .first()
                    .and_then(|member| candidate.clip_timing_on_track(member))
                    .map(|(start_us, _, _)| start_us)
                    .ok_or("La séquence est vide et ne peut pas être réordonnée.")?;
                let mut next_members = old_members;
                let member = next_members.remove(current_index);
                next_members.insert(*index, member);
                reflow_sequence(
                    self,
                    &mut candidate,
                    sequence_index,
                    next_members,
                    first_start_us,
                )?;
            }
            SequenceEdit::MoveClip {
                sequence_id,
                clip_id,
                index,
                track_id,
                target_start_us,
            } => {
                candidate.validate_sequences()?;
                let sequence_index = candidate
                    .sequences
                    .iter()
                    .position(|sequence| sequence.sequence_id == *sequence_id)
                    .ok_or("La séquence cible n’existe pas.")?;
                let old_members = candidate.sequences[sequence_index].clip_ids.clone();
                let current_index = old_members
                    .iter()
                    .position(|member| member == clip_id)
                    .ok_or("Le clip à déplacer n’appartient pas à cette séquence.")?;
                if *index >= old_members.len() {
                    return Err(
                        "La position de déplacement dépasse les limites de la séquence.".into(),
                    );
                }
                if candidate.track_index(track_id).is_none() {
                    return Err("Le calque de destination n’existe pas.".into());
                }
                if candidate.track_is_locked(track_id) {
                    return Err("La piste de destination est verrouillée.".into());
                }
                ensure_clip_track_unlocked(&candidate, clip_id)?;
                let first_start_us = old_members
                    .first()
                    .and_then(|member| candidate.clip_timing_on_track(member))
                    .map(|(start_us, _, _)| start_us)
                    .ok_or("La séquence est vide et ne peut pas être déplacée.")?;
                let mut next_members = old_members;
                let member = next_members.remove(current_index);
                next_members.insert(*index, member);
                let preceding_duration_us =
                    next_members
                        .iter()
                        .take(*index)
                        .try_fold(0_i64, |total, member_id| {
                            let (_, duration_us, _) =
                                candidate.clip_timing_on_track(member_id).ok_or(
                                    "Un clip de la séquence a disparu pendant son déplacement.",
                                )?;
                            total
                                .checked_add(duration_us)
                                .ok_or("La durée de la séquence dépasse les limites autorisées.")
                        })?;
                let next_sequence_start_us = target_start_us
                    .map(|clip_start_us| {
                        clip_start_us.checked_sub(preceding_duration_us).ok_or(
                            "La position demandée place la séquence avant son début autorisé.",
                        )
                    })
                    .transpose()?
                    .unwrap_or(first_start_us);
                if current_index != *index || next_sequence_start_us != first_start_us {
                    reflow_sequence(
                        self,
                        &mut candidate,
                        sequence_index,
                        next_members,
                        next_sequence_start_us,
                    )?;
                }
                set_clip_track(&mut candidate, clip_id, track_id)?;
            }
        }
        candidate.sync_text_audio_from_source_track()?;
        candidate.reconcile_text_audio_timeline_bounds();
        candidate.validate()?;
        validate_video_sequence(&candidate.video_clips)?;
        *self = candidate;
        Ok(())
    }

    #[cfg(test)]
    pub fn create_sequence(&mut self, sequence_id: &str, name: &str) -> Result<(), String> {
        self.apply_sequence_edit(&SequenceEdit::Create {
            sequence_id: sequence_id.to_owned(),
            name: name.to_owned(),
        })
    }

    #[cfg(test)]
    pub fn add_clip_to_sequence(&mut self, sequence_id: &str, clip_id: &str) -> Result<(), String> {
        self.apply_sequence_edit(&SequenceEdit::AddClip {
            sequence_id: sequence_id.to_owned(),
            clip_id: clip_id.to_owned(),
        })
    }

    #[cfg(test)]
    pub fn reorder_sequence_clip(
        &mut self,
        sequence_id: &str,
        clip_id: &str,
        index: usize,
    ) -> Result<(), String> {
        self.apply_sequence_edit(&SequenceEdit::ReorderClip {
            sequence_id: sequence_id.to_owned(),
            clip_id: clip_id.to_owned(),
            index,
        })
    }

    #[cfg(test)]
    pub fn move_sequence_clip(
        &mut self,
        sequence_id: &str,
        clip_id: &str,
        index: usize,
        track_id: &str,
    ) -> Result<(), String> {
        self.apply_sequence_edit(&SequenceEdit::MoveClip {
            sequence_id: sequence_id.to_owned(),
            clip_id: clip_id.to_owned(),
            index,
            track_id: track_id.to_owned(),
            target_start_us: None,
        })
    }

    #[cfg(test)]
    pub fn move_sequence_clip_to(
        &mut self,
        sequence_id: &str,
        clip_id: &str,
        index: usize,
        track_id: &str,
        target_start_us: i64,
    ) -> Result<(), String> {
        self.apply_sequence_edit(&SequenceEdit::MoveClip {
            sequence_id: sequence_id.to_owned(),
            clip_id: clip_id.to_owned(),
            index,
            track_id: track_id.to_owned(),
            target_start_us: Some(target_start_us),
        })
    }

    /// Replaces two adjacent video occurrences in their narrative sequence with
    /// a fullscreen A/B alternation. The whole operation is validated on a
    /// candidate composition before the receiver is changed.
    #[allow(dead_code)]
    pub fn assemble_video_ab(
        &mut self,
        clip_a_id: &str,
        clip_b_id: &str,
    ) -> Result<VideoAbAssemblyResult, String> {
        self.assemble_video_ab_with_options(clip_a_id, clip_b_id, VideoAbOptions::default())
    }

    pub fn assemble_video_ab_with_options(
        &mut self,
        clip_a_id: &str,
        clip_b_id: &str,
        options: VideoAbOptions,
    ) -> Result<VideoAbAssemblyResult, String> {
        if clip_a_id == clip_b_id {
            return Err("Choisis deux occurrences vidéo différentes pour A et B.".into());
        }
        self.validate()?;

        let original = self.clone();
        let mut candidate = original.clone();
        let plan = plan_video_ab_assembly_with_options(&original, clip_a_id, clip_b_id, options)?;
        let result = apply_video_ab_alternation(&original, &mut candidate, plan, options)?;
        candidate.normalize_linked_clip_groups();
        candidate.sync_text_audio_from_source_track()?;
        candidate.reconcile_text_audio_timeline_bounds();
        candidate.validate()?;
        validate_video_sequence(&candidate.video_clips)?;
        *self = candidate;
        Ok(result)
    }

    #[allow(dead_code)]
    pub fn preview_video_ab_assembly(
        &self,
        clip_a_id: &str,
        clip_b_id: &str,
    ) -> Result<VideoAbAssemblyPreview, String> {
        self.preview_video_ab_assembly_with_options(clip_a_id, clip_b_id, VideoAbOptions::default())
    }

    pub fn preview_video_ab_assembly_with_options(
        &self,
        clip_a_id: &str,
        clip_b_id: &str,
        options: VideoAbOptions,
    ) -> Result<VideoAbAssemblyPreview, String> {
        let plan = plan_video_ab_assembly_with_options(self, clip_a_id, clip_b_id, options)?;
        let sequence = &self.sequences[plan.sequence_index];
        let track = self
            .tracks
            .iter()
            .find(|track| track.track_id == plan.clip_a.track_id)
            .ok_or("La piste vidéo de A et B n’existe plus.")?;
        let segments = plan
            .segments
            .iter()
            .map(|s| VideoAbSegmentPreview {
                source: s.source,
                duration_us: s.duration_us,
            })
            .collect();
        Ok(VideoAbAssemblyPreview {
            start_us: plan.pair_start_us,
            duration_us: plan.pair_duration_us,
            segment_count: plan.segments.len(),
            sequence_name: sequence.name.clone(),
            track_name: track.name.clone(),
            segments,
        })
    }

    /// Applies one edit atomically. Failed edits leave the composition unchanged.
    /// Returns the new clip ID for a split, the existing clip ID for a retained
    /// selection, or `None` after deletion.
    pub fn apply_timeline_edit(&mut self, edit: &TimelineEdit) -> Result<Option<String>, String> {
        match edit {
            TimelineEdit::AddImageSequencer {
                instance_id,
                track_id,
                start_us,
                asset_ids,
                layout,
                pacing_mode,
                cadence_us,
                motion_style,
                transition_style,
                effect_style,
                accent_color,
            } => {
                let instance_id = self.add_image_sequencer_from_timeline(
                    instance_id.as_deref(),
                    track_id,
                    *start_us,
                    asset_ids,
                    *layout,
                    *pacing_mode,
                    *cadence_us,
                    motion_style.as_deref(),
                    transition_style.as_deref(),
                    effect_style.as_deref(),
                    accent_color.as_deref(),
                )?;
                return Ok(Some(instance_id));
            }
            TimelineEdit::UpdateImageSequencer { .. }
            | TimelineEdit::EditImageSequencerSlots { .. } => {
                let instance_id = self.update_image_sequencer_from_timeline(edit)?;
                return Ok(Some(instance_id));
            }
            TimelineEdit::AssembleVideoAb {
                clip_a_id,
                clip_b_id,
                pattern,
                duration_a_us,
                duration_b_us,
                audio_mode,
            } => {
                let result = self.assemble_video_ab_with_options(
                    clip_a_id,
                    clip_b_id,
                    VideoAbOptions {
                        pattern: pattern.unwrap_or_default(),
                        duration_a_us: duration_a_us.unwrap_or(VIDEO_AB_BLOCK_DURATION_US),
                        duration_b_us: duration_b_us.unwrap_or(VIDEO_AB_BLOCK_DURATION_US),
                        audio_mode: audio_mode.unwrap_or_default(),
                    },
                )?;
                return Ok(Some(result.first_clip_id));
            }
            TimelineEdit::SetFrameRate { fps_num, fps_den } => {
                self.apply_set_frame_rate(*fps_num, *fps_den)?;
                return Ok(None);
            }
            TimelineEdit::SetDimensions { width, height } => {
                self.apply_set_dimensions(*width, *height)?;
                return Ok(None);
            }
            TimelineEdit::SetCreativeCostProfile { cost_profile } => {
                let mut candidate = self.clone();
                candidate.text_audio.creative.cost_profile = *cost_profile;
                candidate.validate()?;
                *self = candidate;
                return Ok(None);
            }
            TimelineEdit::UpdateImageClip { .. } => {
                return self.apply_update_image_clip(edit);
            }
            TimelineEdit::TrimDesignClipRipple {
                clip_id,
                duration_us,
            } => {
                self.trim_design_clip_ripple(clip_id, *duration_us)?;
                return Ok(Some(clip_id.clone()));
            }
            TimelineEdit::TrimDesignClipRollStart { clip_id, start_us } => {
                self.trim_design_clip_roll_start(clip_id, *start_us)?;
                return Ok(Some(clip_id.clone()));
            }
            TimelineEdit::RemoveAsset {
                asset_id,
                remove_referencing_clips,
            } => {
                self.remove_asset_cascade(asset_id, *remove_referencing_clips)?;
                return Ok(None);
            }
            TimelineEdit::DuplicateTrack {
                track_id,
                new_track_id,
                insert_after_track_id,
                paste_timing,
                playhead_us,
            } => {
                return self.duplicate_track_as_edit(
                    track_id,
                    new_track_id.as_deref(),
                    insert_after_track_id.as_deref(),
                    *paste_timing,
                    *playhead_us,
                );
            }
            TimelineEdit::CopyTrackToTrack {
                source_track_id,
                target_track_id,
                paste_timing,
                playhead_us,
            } => {
                return self.copy_track_to_existing_track(
                    source_track_id,
                    target_track_id,
                    *paste_timing,
                    *playhead_us,
                );
            }
            TimelineEdit::SetTemplateInstanceCollapsed {
                instance_id,
                collapsed,
            } => {
                self.set_template_instance_collapsed(instance_id, *collapsed)?;
                return Ok(None);
            }
            TimelineEdit::IsolateTemplateComponent {
                instance_id,
                component_track,
            } => {
                self.isolate_template_component(instance_id, component_track)?;
                return Ok(None);
            }
            TimelineEdit::RemoveTemplateComponent {
                instance_id,
                component_track,
            } => {
                self.remove_template_component(instance_id, component_track)?;
                return Ok(None);
            }
            TimelineEdit::ExtractTemplateComponent {
                instance_id,
                component_track,
            } => {
                self.extract_template_component(instance_id, component_track)?;
                return Ok(None);
            }
            TimelineEdit::RemoveTemplateInstance { instance_id } => {
                self.remove_template_instance(instance_id)?;
                return Ok(None);
            }
            _ => {}
        }
        // Existing ripple operations do not move macro sequencers. Refuse them until
        // they can update every affected container in the same transaction.
        if !self.image_sequencers.is_empty()
            && matches!(
                edit,
                TimelineEdit::Delete { ripple: true, .. }
                    | TimelineEdit::DeleteWithTrackRipple { .. }
                    | TimelineEdit::RemoveRanges { .. }
            )
        {
            return Err("Les modifications ripple ne prennent pas encore en charge les séquenceurs d’images.".into());
        }
        if let TimelineEdit::MoveImageSequencerBoundary { instance_id, .. } = edit {
            return self.apply_image_sequencer_timeline_edit(edit, instance_id);
        }
        if let Some(instance_id) = timeline_edit_clip_id(edit)
            && self
                .image_sequencers
                .iter()
                .any(|instance| instance.instance_id == instance_id)
        {
            return self.apply_image_sequencer_timeline_edit(edit, instance_id);
        }
        if let TimelineEdit::SetClipsEnabled { clip_ids, .. }
        | TimelineEdit::SetClipVariation { clip_ids, .. } = edit
            && clip_ids.iter().any(|clip_id| {
                self.image_sequencers
                    .iter()
                    .any(|instance| instance.instance_id == *clip_id)
            })
        {
            return Err("Cette opération n’est pas disponible pour un séquenceur d’images.".into());
        }
        if let TimelineEdit::Split { clip_id, .. } = edit
            && self.quiz_clips.iter().any(|clip| clip.clip_id == *clip_id)
        {
            return Err(
                "Un clip Quiz est atomique; éclate-le en calques natifs avant de le couper.".into(),
            );
        }
        if let TimelineEdit::SetClipTrack { clip_id, .. } = edit
            && self
                .sequences
                .iter()
                .any(|sequence| sequence.clip_ids.iter().any(|member| member == clip_id))
        {
            return Err("Un clip d’une séquence narrative ne peut pas changer de calque.".into());
        }
        if let TimelineEdit::Move { clip_id, .. } = edit
            && linked_clip_group_is_sequence_attached(self, clip_id)
            && !self
                .sequences
                .iter()
                .any(|sequence| sequence.clip_ids.iter().any(|member| member == clip_id))
        {
            return Err(
                "Le déplacement d’un élément lié à un plan doit passer par l’ordre narratif."
                    .into(),
            );
        }
        if let TimelineEdit::SetBounds {
            clip_id, start_us, ..
        } = edit
            && linked_clip_group_is_sequence_attached(self, clip_id)
            && !self
                .sequences
                .iter()
                .any(|sequence| sequence.clip_ids.iter().any(|member| member == clip_id))
            && self
                .clip_timing_on_track(clip_id)
                .is_some_and(|(current_start_us, _, _)| current_start_us != *start_us)
        {
            return Err(
                "Le déplacement d’un élément lié à un plan doit passer par l’ordre narratif."
                    .into(),
            );
        }
        if let TimelineEdit::SetClipVariation { clip_ids, .. } = edit {
            if clip_ids.is_empty() {
                return Err(
                    "Sélectionne au moins un clip vidéo pour appliquer une variation.".into(),
                );
            }
            let mut seen = HashSet::with_capacity(clip_ids.len());
            for clip_id in clip_ids {
                if !seen.insert(clip_id.as_str()) {
                    return Err("La sélection contient plusieurs fois le même clip vidéo.".into());
                }
                if !self.video_clips.iter().any(|clip| clip.clip_id == *clip_id) {
                    return Err("Les variations du rush doivent cibler uniquement des clips vidéo présents.".into());
                }
                ensure_clip_track_unlocked(self, clip_id)?;
            }
        }
        if let TimelineEdit::SetClipsEnabled { clip_ids, .. } = edit {
            if clip_ids.is_empty() {
                return Err("Sélectionne au moins un clip pour l’activer ou le désactiver.".into());
            }
            let mut seen = HashSet::with_capacity(clip_ids.len());
            for clip_id in clip_ids {
                if !seen.insert(clip_id.as_str()) {
                    return Err("La sélection contient plusieurs fois le même clip.".into());
                }
                if !self.clip_exists(clip_id) {
                    return Err("Un des clips sélectionnés n’existe plus dans ce montage.".into());
                }
                ensure_clip_track_unlocked(self, clip_id)?;
            }
        }
        if let TimelineEdit::ExtractVideoAudio {
            video_clip_id,
            target_track_id,
            ..
        } = edit
        {
            if !self
                .video_clips
                .iter()
                .any(|clip| clip.clip_id == *video_clip_id)
            {
                return Err("Seul un clip vidéo permet d’extraire le son.".into());
            }
            ensure_clip_track_unlocked(self, video_clip_id)?;
            if self.track_is_locked(target_track_id) {
                return Err("La piste audio de destination est verrouillée.".into());
            }
        }
        let clip_id = match edit {
            TimelineEdit::Split { clip_id, .. }
            | TimelineEdit::Trim { clip_id, .. }
            | TimelineEdit::SetBounds { clip_id, .. }
            | TimelineEdit::Move { clip_id, .. }
            | TimelineEdit::Delete { clip_id, .. }
            | TimelineEdit::DeleteWithTrackRipple { clip_id, .. }
            | TimelineEdit::RemoveRanges { clip_id, .. }
            | TimelineEdit::KeepRange { clip_id, .. }
            | TimelineEdit::SetPlaybackRate { clip_id, .. }
            | TimelineEdit::SetFitMode { clip_id, .. }
            | TimelineEdit::SetFramingMode { clip_id, .. }
            | TimelineEdit::SetCanvasBackgroundColor { clip_id, .. }
            | TimelineEdit::AddClipEffect { clip_id, .. }
            | TimelineEdit::SetClipEffectIntensity { clip_id, .. }
            | TimelineEdit::SetClipEffectEnabled { clip_id, .. }
            | TimelineEdit::RemoveClipEffect { clip_id, .. }
            | TimelineEdit::SetClipBlendMode { clip_id, .. }
            | TimelineEdit::SetClipMask { clip_id, .. }
            | TimelineEdit::ReplaceClipAsset { clip_id, .. }
            | TimelineEdit::SetClipTrack { clip_id, .. }
            | TimelineEdit::SetKeyframe { clip_id, .. }
            | TimelineEdit::RemoveKeyframe { clip_id, .. }
            | TimelineEdit::UpdateTextClip { clip_id, .. }
            | TimelineEdit::UpdateGraphicClip { clip_id, .. }
            | TimelineEdit::SetAudioClip { clip_id, .. }
            | TimelineEdit::DuplicateClip { clip_id, .. } => Some(clip_id.as_str()),
            _ => None,
        };
        // A track lock blocks clip transformations, not an explicit delete.
        if let Some(clip_id) = clip_id
            && !matches!(
                edit,
                TimelineEdit::Delete { .. } | TimelineEdit::DeleteWithTrackRipple { .. }
            )
        {
            ensure_clip_track_unlocked(self, clip_id)?;
        }
        if let TimelineEdit::SetClipTrack { track_id, .. } = edit
            && self.track_is_locked(track_id)
        {
            return Err("La piste de destination est verrouillée.".into());
        }
        if let TimelineEdit::DeleteWithTrackRipple { clip_id, track_id } = edit
            && !self
                .clip_timing_on_track(clip_id)
                .is_some_and(|(_, _, clip_track_id)| clip_track_id == track_id)
            {
                return Err("Le clip sélectionné n’appartient pas à la piste principale.".into());
            }

        let mut candidate = self.clone();
        let skip_interval_overlap_validation = matches!(
            edit,
            TimelineEdit::Delete {
                clip_id,
                ripple: false
            } if !candidate.sequences.iter().any(|sequence| {
                sequence.clip_ids.iter().any(|member| member == clip_id)
            })
        ) || matches!(
            edit,
            TimelineEdit::SetTrackState { .. }
                | TimelineEdit::RenameTrack { .. }
                | TimelineEdit::MoveTrack { .. }
                | TimelineEdit::AddTrack { .. }
                | TimelineEdit::DeleteTrack { .. }
                | TimelineEdit::SetAspectRatio { .. }
                | TimelineEdit::SetFitMode { .. }
                | TimelineEdit::SetFramingMode { .. }
                | TimelineEdit::SetCanvasBackgroundColor { .. }
                | TimelineEdit::AddMarker { .. }
                | TimelineEdit::DeleteMarker { .. }
                | TimelineEdit::SetKeyframe { .. }
                | TimelineEdit::RemoveKeyframe { .. }
                | TimelineEdit::AddClipEffect { .. }
                | TimelineEdit::SetClipEffectIntensity { .. }
                | TimelineEdit::SetClipEffectEnabled { .. }
                | TimelineEdit::RemoveClipEffect { .. }
                | TimelineEdit::SetClipBlendMode { .. }
                | TimelineEdit::SetClipMask { .. }
                | TimelineEdit::CreateTransformGroup { .. }
                | TimelineEdit::DeleteTransformGroup { .. }
                | TimelineEdit::SetClipVariation { .. }
                | TimelineEdit::SetClipsEnabled { .. }
                | TimelineEdit::ExtractVideoAudio { .. }
                | TimelineEdit::ReplaceClipAsset { .. }
                | TimelineEdit::SetRenderEngine { .. }
                | TimelineEdit::UpdateTextClip { .. }
                | TimelineEdit::UpdateGraphicClip { .. }
                | TimelineEdit::SetAudioClip { .. }
                | TimelineEdit::LinkClipGroup { .. }
                | TimelineEdit::UnlinkClipGroup { .. }
        );
        let linked_clip_ids = self
            .text_audio
            .passages
            .iter()
            .flat_map(|passage| {
                passage
                    .linked_clip_ids
                    .iter()
                    .chain(passage.source_clip_ids.iter())
                    .cloned()
            })
            .collect::<std::collections::HashSet<_>>();
        let original_bounds = linked_clip_ids
            .iter()
            .map(|clip_id| (clip_id.clone(), clip_timeline_signature(self, clip_id)))
            .collect::<std::collections::HashMap<_, _>>();
        let selection = match edit {
            TimelineEdit::Split { clip_id, at_us } => {
                let second_id = split_clip(&mut candidate, clip_id, *at_us)?;
                share_recipe_after_split(&mut candidate, clip_id, &second_id);
                if candidate.disabled_clip_ids.contains(clip_id) {
                    candidate.disabled_clip_ids.insert(second_id.clone());
                }
                if let Some(sequence) = candidate
                    .sequences
                    .iter_mut()
                    .find(|sequence| sequence.clip_ids.iter().any(|member| member == clip_id))
                    && let Some(index) = sequence
                        .clip_ids
                        .iter()
                        .position(|member| member == clip_id)
                {
                    sequence.clip_ids.insert(index + 1, second_id.clone());
                }
                reflow_sequence_after_clip_edit(self, &mut candidate, clip_id)?;
                Some(second_id)
            }
            TimelineEdit::Trim {
                clip_id,
                source_in_us,
                duration_us,
            }
            | TimelineEdit::KeepRange {
                clip_id,
                source_in_us,
                duration_us,
            } => {
                trim_media_clip(&mut candidate, clip_id, *source_in_us, *duration_us)?;
                reflow_sequence_after_clip_edit(self, &mut candidate, clip_id)?;
                Some(clip_id.clone())
            }
            TimelineEdit::SetBounds {
                clip_id,
                start_us,
                source_in_us,
                duration_us,
            } => {
                let sequence_member = candidate
                    .sequences
                    .iter()
                    .any(|sequence| sequence.clip_ids.iter().any(|member| member == clip_id));
                let current_start_us = candidate
                    .clip_timing_on_track(clip_id)
                    .map(|(start_us, _, _)| start_us)
                    .ok_or("Le clip à modifier est absent de cette composition.")?;
                if sequence_member
                    && candidate
                        .sequences
                        .iter()
                        .find(|sequence| sequence.clip_ids.iter().any(|member| member == clip_id))
                        .and_then(|sequence| sequence.clip_ids.first())
                        .is_some_and(|first| first != clip_id)
                    && *start_us != current_start_us
                {
                    return Err(
                        "Le déplacement d’un membre de séquence doit passer par son ordre narratif."
                            .into(),
                    );
                }
                set_media_bounds(
                    &mut candidate,
                    clip_id,
                    *start_us,
                    *source_in_us,
                    *duration_us,
                )?;
                reflow_sequence_after_clip_edit(self, &mut candidate, clip_id)?;
                Some(clip_id.clone())
            }
            TimelineEdit::Move { clip_id, start_us } => {
                if candidate
                    .sequences
                    .iter()
                    .any(|sequence| sequence.clip_ids.iter().any(|member| member == clip_id))
                {
                    return Err(
                        "Le déplacement d’un membre de séquence doit passer par son ordre narratif."
                            .into(),
                    );
                }
                move_clip(&mut candidate, clip_id, *start_us)?;
                Some(clip_id.clone())
            }
            TimelineEdit::MoveImageSequencerBoundary { .. } => {
                return Err("La frontière du séquenceur n’a pas été routée correctement.".into());
            }
            TimelineEdit::AddImageSequencer { .. }
            | TimelineEdit::UpdateImageSequencer { .. }
            | TimelineEdit::EditImageSequencerSlots { .. }
            | TimelineEdit::AssembleVideoAb { .. }
            | TimelineEdit::SetFrameRate { .. }
            | TimelineEdit::SetDimensions { .. }
            | TimelineEdit::SetCreativeCostProfile { .. }
            | TimelineEdit::UpdateImageClip { .. }
            | TimelineEdit::TrimDesignClipRipple { .. }
            | TimelineEdit::TrimDesignClipRollStart { .. }
            | TimelineEdit::RemoveAsset { .. }
            | TimelineEdit::DuplicateTrack { .. }
            | TimelineEdit::CopyTrackToTrack { .. } => {
                return Err("Cette opération a échappé à son routage spécialisé.".into());
            }
            TimelineEdit::SetPlaybackRate {
                clip_id,
                playback_rate,
            } => {
                set_video_playback_rate(&mut candidate, clip_id, *playback_rate)?;
                reflow_sequence_after_clip_edit(self, &mut candidate, clip_id)?;
                Some(clip_id.clone())
            }
            TimelineEdit::SetAspectRatio { aspect_ratio } => {
                candidate.set_aspect_ratio(*aspect_ratio);
                None
            }
            TimelineEdit::SetFitMode { clip_id, fit_mode } => {
                candidate.set_media_fit_mode(clip_id, *fit_mode)?;
                Some(clip_id.clone())
            }
            TimelineEdit::SetFramingMode {
                clip_id,
                fit_mode,
                background_mode,
            } => {
                candidate.set_media_fit_mode(clip_id, *fit_mode)?;
                candidate.set_canvas_background_mode(clip_id, *background_mode)?;
                Some(clip_id.clone())
            }
            TimelineEdit::SetCanvasBackgroundColor { clip_id, color } => {
                candidate.set_canvas_background_color(clip_id, color)?;
                Some(clip_id.clone())
            }
            TimelineEdit::AddClipEffect {
                clip_id,
                effect_id,
                kind,
                intensity,
            } => {
                add_clip_effect(&mut candidate, clip_id, effect_id, *kind, *intensity)?;
                Some(clip_id.clone())
            }
            TimelineEdit::SetClipEffectIntensity {
                clip_id,
                effect_id,
                intensity,
            } => {
                if !intensity.is_finite() || !(0.0..=1.0).contains(intensity) {
                    return Err(
                        "L’intensité d’un effet doit être comprise entre 0 et 100 %.".into(),
                    );
                }
                let effect = candidate
                    .clip_effects
                    .get_mut(clip_id)
                    .and_then(|effects| {
                        effects
                            .iter_mut()
                            .find(|effect| effect.effect_id == *effect_id)
                    })
                    .ok_or("L’effet sélectionné n’existe plus sur ce clip.")?;
                effect.intensity = *intensity;
                Some(clip_id.clone())
            }
            TimelineEdit::SetClipEffectEnabled {
                clip_id,
                effect_id,
                enabled,
            } => {
                let effect = candidate
                    .clip_effects
                    .get_mut(clip_id)
                    .and_then(|effects| {
                        effects
                            .iter_mut()
                            .find(|effect| effect.effect_id == *effect_id)
                    })
                    .ok_or("L’effet sélectionné n’existe plus sur ce clip.")?;
                effect.enabled = *enabled;
                Some(clip_id.clone())
            }
            TimelineEdit::RemoveClipEffect { clip_id, effect_id } => {
                let effects = candidate
                    .clip_effects
                    .get_mut(clip_id)
                    .ok_or("Le clip sélectionné ne contient pas cet effet.")?;
                let before = effects.len();
                effects.retain(|effect| effect.effect_id != *effect_id);
                if effects.len() == before {
                    return Err("L’effet sélectionné n’existe plus sur ce clip.".into());
                }
                if effects.is_empty() {
                    candidate.clip_effects.remove(clip_id);
                }
                Some(clip_id.clone())
            }
            TimelineEdit::SetClipBlendMode {
                clip_id,
                blend_mode,
            } => {
                set_clip_blend_mode(&mut candidate, clip_id, *blend_mode)?;
                Some(clip_id.clone())
            }
            TimelineEdit::SetClipMask { clip_id, mask } => {
                set_clip_mask(&mut candidate, clip_id, mask.clone())?;
                Some(clip_id.clone())
            }
            TimelineEdit::CreateTransformGroup {
                group_id,
                name,
                member_clip_ids,
            } => {
                create_transform_group(&mut candidate, group_id, name, member_clip_ids)?;
                None
            }
            TimelineEdit::DeleteTransformGroup { group_id } => {
                delete_transform_group(&mut candidate, group_id)?;
                None
            }
            TimelineEdit::SetClipVariation {
                clip_ids,
                variation,
                enabled,
            } => {
                for clip_id in clip_ids {
                    candidate.set_clip_variation(clip_id, *variation, *enabled)?;
                }
                None
            }
            TimelineEdit::SetClipsEnabled { clip_ids, enabled } => {
                for clip_id in clip_ids {
                    candidate.set_clip_disabled(clip_id, !*enabled)?;
                }
                None
            }
            TimelineEdit::ExtractVideoAudio {
                video_clip_id,
                audio_clip_id,
                target_track_id,
            } => {
                extract_video_audio(
                    &mut candidate,
                    video_clip_id,
                    audio_clip_id,
                    target_track_id,
                )?;
                Some(video_clip_id.clone())
            }
            TimelineEdit::ReplaceClipAsset {
                clip_id,
                new_asset_id,
            } => {
                replace_clip_asset(&mut candidate, clip_id, new_asset_id)?;
                Some(clip_id.clone())
            }
            TimelineEdit::RemoveRanges { clip_id, ranges } => {
                remove_ranges_with_ripple(&mut candidate, clip_id, ranges)?;
                Some(clip_id.clone())
            }
            TimelineEdit::Delete { clip_id, ripple } => {
                if let Some(sequence_index) = candidate
                    .sequences
                    .iter()
                    .position(|sequence| sequence.clip_ids.iter().any(|member| member == clip_id))
                {
                    let old_members = candidate.sequences[sequence_index].clip_ids.clone();
                    let first_start_us = old_members
                        .first()
                        .and_then(|member| candidate.clip_timing_on_track(member))
                        .map(|(start_us, _, _)| start_us)
                        .ok_or("La séquence est vide et ne peut pas supprimer ce clip.")?;
                    // Narrative deletion compacts only this sequence; attached
                    // linked clips stay at their last times and become free.
                    delete_clip(&mut candidate, clip_id, false)?;
                    let next_members = old_members
                        .into_iter()
                        .filter(|member| member != clip_id)
                        .collect::<Vec<_>>();
                    candidate.sequences[sequence_index].clip_ids = next_members.clone();
                    if !next_members.is_empty() {
                        reflow_sequence(
                            self,
                            &mut candidate,
                            sequence_index,
                            next_members,
                            first_start_us,
                        )?;
                    }
                } else {
                    delete_clip(&mut candidate, clip_id, *ripple)?;
                }
                // Les pistes de gabarit devenues vides et non référencées ne
                // doivent pas consommer le budget de pistes de la composition.
                candidate.prune_empty_template_tracks();
                None
            }
            TimelineEdit::DeleteWithTrackRipple { clip_id, track_id } => {
                if let Some(sequence_index) = candidate
                    .sequences
                    .iter()
                    .position(|sequence| sequence.clip_ids.iter().any(|member| member == clip_id))
                {
                    let old_members = candidate.sequences[sequence_index].clip_ids.clone();
                    let first_start_us = old_members
                        .first()
                        .and_then(|member| candidate.clip_timing_on_track(member))
                        .map(|(start_us, _, _)| start_us)
                        .ok_or("La séquence est vide et ne peut pas supprimer ce clip.")?;
                    delete_clip(&mut candidate, clip_id, false)?;
                    let next_members = old_members
                        .into_iter()
                        .filter(|member| member != clip_id)
                        .collect::<Vec<_>>();
                    candidate.sequences[sequence_index].clip_ids = next_members.clone();
                    if !next_members.is_empty() {
                        reflow_sequence(
                            self,
                            &mut candidate,
                            sequence_index,
                            next_members,
                            first_start_us,
                        )?;
                    }
                } else {
                    delete_clip_with_scope(&mut candidate, clip_id, true, Some(track_id))?;
                }
                candidate.prune_empty_template_tracks();
                None
            }
            TimelineEdit::AddMarker {
                marker_id,
                time_us,
                label,
            } => {
                if marker_id.trim().is_empty()
                    || candidate
                        .timeline_markers
                        .iter()
                        .any(|marker| marker.marker_id == *marker_id)
                {
                    return Err("L’identifiant du marqueur est vide ou déjà utilisé.".into());
                }
                if *time_us < 0 || *time_us > MAX_COMPOSITION_DURATION_US {
                    return Err("La position du marqueur est invalide.".into());
                }
                if label.trim().is_empty() || label.len() > 120 {
                    return Err(
                        "Le libellé d’un marqueur doit contenir de 1 à 120 caractères.".into(),
                    );
                }
                candidate
                    .timeline_markers
                    .push(super::composition::TimelineMarker {
                        marker_id: marker_id.clone(),
                        time_us: *time_us,
                        label: label.clone(),
                    });
                candidate
                    .timeline_markers
                    .sort_by_key(|marker| marker.time_us);
                None
            }
            TimelineEdit::DeleteMarker { marker_id } => {
                let marker_count = candidate.timeline_markers.len();
                candidate
                    .timeline_markers
                    .retain(|marker| marker.marker_id != *marker_id);
                if candidate.timeline_markers.len() == marker_count {
                    return Err("Le marqueur sélectionné n’existe plus.".into());
                }
                None
            }
            TimelineEdit::AddTrack { track_id, name } => {
                add_track(&mut candidate, track_id, name)?;
                Some(track_id.clone())
            }
            TimelineEdit::RenameTrack { track_id, name } => {
                rename_track(&mut candidate, track_id, name)?;
                Some(track_id.clone())
            }
            TimelineEdit::MoveTrack { track_id, index } => {
                move_track(&mut candidate, track_id, *index)?;
                Some(track_id.clone())
            }
            TimelineEdit::DeleteTrack { track_id } => {
                delete_track(&mut candidate, track_id)?;
                None
            }
            TimelineEdit::SetTrackState {
                track_id,
                locked,
                visible,
                muted,
            } => {
                set_track_state(&mut candidate, track_id, *locked, *visible, *muted)?;
                None
            }
            TimelineEdit::SetClipTrack { clip_id, track_id } => {
                set_clip_track(&mut candidate, clip_id, track_id)?;
                Some(clip_id.clone())
            }
            TimelineEdit::SetKeyframe {
                clip_id,
                property,
                frame,
                value,
                interpolation,
            } => Some(set_keyframe(
                &mut candidate,
                clip_id,
                *property,
                *frame,
                *value,
                interpolation.clone(),
            )?),
            TimelineEdit::RemoveKeyframe {
                clip_id,
                property,
                frame,
            } => {
                remove_keyframe(&mut candidate, clip_id, *property, *frame)?;
                None
            }
            TimelineEdit::SetRenderEngine { render_engine } => {
                candidate.render_engine = *render_engine;
                None
            }
            TimelineEdit::AddTextClip {
                clip_id,
                track_id,
                start_us,
                duration_us,
                text,
                preset,
                font_size_px,
                color_hex,
                x_percent,
                y_percent,
                alignment,
                bold,
                box_style,
            } => Some(add_text_clip(
                &mut candidate,
                clip_id.as_deref(),
                track_id,
                *start_us,
                *duration_us,
                text,
                preset.unwrap_or_default(),
                *font_size_px,
                color_hex.as_deref(),
                *x_percent,
                *y_percent,
                *alignment,
                *bold,
                box_style.clone(),
            )?),
            TimelineEdit::UpdateTextClip {
                clip_id,
                text,
                font_size_px,
                color_hex,
                x_percent,
                y_percent,
                alignment,
                bold,
                box_style,
            } => {
                update_text_clip(
                    &mut candidate,
                    clip_id,
                    text.as_deref(),
                    *font_size_px,
                    color_hex.as_deref(),
                    *x_percent,
                    *y_percent,
                    *alignment,
                    *bold,
                    box_style.clone(),
                )?;
                Some(clip_id.clone())
            }
            TimelineEdit::AddGraphicClip {
                clip_id,
                track_id,
                start_us,
                duration_us,
                label,
                color_hex,
                x_percent,
                y_percent,
                box_style,
            } => Some(add_graphic_clip(
                &mut candidate,
                clip_id.as_deref(),
                track_id,
                *start_us,
                *duration_us,
                label,
                color_hex,
                *x_percent,
                *y_percent,
                box_style.clone(),
            )?),
            TimelineEdit::UpdateGraphicClip {
                clip_id,
                label,
                color_hex,
                x_percent,
                y_percent,
                box_style,
            } => {
                update_graphic_clip(
                    &mut candidate,
                    clip_id,
                    label.as_deref(),
                    color_hex.as_deref(),
                    *x_percent,
                    *y_percent,
                    box_style.clone(),
                )?;
                Some(clip_id.clone())
            }
            TimelineEdit::SetAudioClip {
                clip_id,
                kind,
                gain,
                fade_in_us,
                fade_out_us,
                narration_text,
            } => {
                set_audio_clip(
                    &mut candidate,
                    clip_id,
                    *kind,
                    *gain,
                    *fade_in_us,
                    *fade_out_us,
                    narration_text.as_deref(),
                )?;
                Some(clip_id.clone())
            }
            TimelineEdit::DuplicateClip {
                clip_id,
                new_clip_id,
                start_us,
                track_id,
            } => {
                let copy_id = duplicate_clip(
                    &mut candidate,
                    clip_id,
                    new_clip_id.as_deref(),
                    *start_us,
                    track_id.as_deref(),
                )?;
                share_recipe_after_duplicate(&mut candidate, clip_id, &copy_id);
                Some(copy_id)
            }
            TimelineEdit::LinkClipGroup { clip_ids } => {
                candidate.link_clip_group(clip_ids.clone())?;
                None
            }
            TimelineEdit::UnlinkClipGroup { clip_ids } => {
                unlink_clip_group(&mut candidate, clip_ids)?;
                None
            }
            // Les mutations de gabarit ont leur propre chemin atomique et
            // n'empruntent jamais la propagation des séquences.
            TimelineEdit::SetTemplateInstanceCollapsed { .. }
            | TimelineEdit::IsolateTemplateComponent { .. }
            | TimelineEdit::RemoveTemplateComponent { .. }
            | TimelineEdit::ExtractTemplateComponent { .. }
            | TimelineEdit::RemoveTemplateInstance { .. } => {
                return Err("Cette mutation de gabarit passe par son propre chemin.".into());
            }
        };

        let changed_linked_clip_ids = original_bounds
            .into_iter()
            .filter_map(|(clip_id, previous)| {
                (clip_timeline_signature(&candidate, &clip_id) != previous).then_some(clip_id)
            })
            .collect::<std::collections::HashSet<_>>();
        mark_text_audio_passages_for_timeline_changes(&mut candidate, &changed_linked_clip_ids);

        prune_video_playback_rates(&mut candidate);
        candidate.normalize_linked_clip_groups();
        candidate.sync_text_audio_from_source_track()?;
        candidate.reconcile_text_audio_timeline_bounds();
        candidate.validate()?;
        if !skip_interval_overlap_validation {
            validate_video_sequence(&candidate.video_clips)?;
        }
        *self = candidate;
        Ok(selection)
    }

    fn add_image_sequencer_from_timeline(
        &mut self,
        requested_instance_id: Option<&str>,
        track_id: &str,
        start_us: i64,
        asset_ids: &[String],
        layout: Option<SequencerLayout>,
        pacing_mode: Option<SequencerPacingMode>,
        cadence_us: Option<i64>,
        motion_style: Option<&str>,
        transition_style: Option<&str>,
        effect_style: Option<&str>,
        accent_color: Option<&str>,
    ) -> Result<String, String> {
        if asset_ids.is_empty() || asset_ids.len() > MAX_CLIPS {
            return Err(format!(
                "asset_ids doit contenir de 1 à {MAX_CLIPS} images."
            ));
        }
        if !(0..=MAX_COMPOSITION_DURATION_US).contains(&start_us) {
            return Err("Le départ du séquenceur est hors des limites de la composition.".into());
        }
        let cadence_us = cadence_us.unwrap_or(DEFAULT_SEQUENCER_CADENCE_US);
        if !(MIN_SEQUENCER_CADENCE_US..=MAX_SEQUENCER_CADENCE_US).contains(&cadence_us) {
            return Err(
                "La cadence du séquenceur doit être comprise entre 0,25 et 3 secondes.".into(),
            );
        }
        let instance_id = match requested_instance_id {
            Some(id) if !id.trim().is_empty() => id.to_owned(),
            Some(_) => return Err("instance_id ne peut pas être vide.".into()),
            None => uuid::Uuid::new_v4().to_string(),
        };

        let mut candidate = self.clone();
        let track = candidate
            .tracks
            .iter()
            .find(|track| track.track_id == track_id)
            .ok_or("La piste du séquenceur n’existe pas dans cette composition.")?;
        if track.locked {
            return Err("La piste du séquenceur est verrouillée.".into());
        }
        for asset_id in asset_ids {
            let asset = candidate.asset(asset_id).ok_or_else(|| {
                format!("L’image {asset_id} n’est pas importée dans la composition.")
            })?;
            if asset.kind != CompositionAssetKind::Image {
                return Err(format!("Le média {asset_id} n’est pas une image."));
            }
        }
        let duration_us = cadence_us
            .checked_mul(asset_ids.len() as i64)
            .ok_or("La durée du séquenceur dépasse les limites temporelles.")?;
        if start_us
            .checked_add(duration_us)
            .is_none_or(|end_us| end_us > MAX_COMPOSITION_DURATION_US)
        {
            return Err("La plage du séquenceur dépasse les limites de la composition.".into());
        }
        let slots = asset_ids
            .iter()
            .enumerate()
            .map(|(index, asset_id)| {
                SequencerSlot::new(
                    uuid::Uuid::new_v4().to_string(),
                    index,
                    Some(asset_id.clone()),
                    cadence_us,
                )
            })
            .collect();
        let mut instance = ImageSequencerInstance::new(
            instance_id.clone(),
            track_id,
            start_us,
            duration_us,
            slots,
        );
        instance.layout = layout.unwrap_or_default();
        instance.pacing_mode = pacing_mode.unwrap_or_default();
        instance.cadence_us = cadence_us;
        if let Some(style) = motion_style {
            instance.motion_style = style.to_owned();
        }
        if let Some(style) = transition_style {
            instance.transition_style = style.to_owned();
        }
        if let Some(style) = effect_style {
            instance.effect_style = style.to_owned();
        }
        if let Some(color) = accent_color {
            instance.accent_color = color.to_owned();
        }
        let cues = sequencer_timing_cues(&candidate, instance.pacing_mode);
        recalculate_sequencer_timing(&mut instance, &cues)?;
        candidate.add_image_sequencer(instance)?;
        candidate.validate_render_support()?;
        *self = candidate;
        Ok(instance_id)
    }

    fn update_image_sequencer_from_timeline(
        &mut self,
        edit: &TimelineEdit,
    ) -> Result<String, String> {
        let mut candidate = self.clone();
        let (instance_id, should_recalculate) = match edit {
            TimelineEdit::UpdateImageSequencer {
                instance_id,
                layout,
                pacing_mode,
                cadence_us,
                motion_style,
                transition_style,
                effect_style,
                accent_color,
                is_collapsed,
            } => {
                if layout.is_none()
                    && pacing_mode.is_none()
                    && cadence_us.is_none()
                    && motion_style.is_none()
                    && transition_style.is_none()
                    && effect_style.is_none()
                    && accent_color.is_none()
                    && is_collapsed.is_none()
                {
                    return Err("UpdateImageSequencer doit fournir au moins un champ.".into());
                }
                if cadence_us.is_some_and(|value| {
                    !(MIN_SEQUENCER_CADENCE_US..=MAX_SEQUENCER_CADENCE_US).contains(&value)
                }) {
                    return Err(
                        "La cadence du séquenceur doit être comprise entre 0,25 et 3 secondes."
                            .into(),
                    );
                }
                let track_id = candidate
                    .image_sequencers
                    .iter()
                    .find(|instance| instance.instance_id == *instance_id)
                    .ok_or("Le séquenceur ciblé n’existe pas dans cette composition.")?
                    .track_id
                    .clone();
                if candidate.track_is_locked(&track_id) {
                    return Err("La piste du séquenceur est verrouillée.".into());
                }
                let instance = candidate
                    .image_sequencers
                    .iter_mut()
                    .find(|instance| instance.instance_id == *instance_id)
                    .ok_or("Le séquenceur ciblé n’existe pas dans cette composition.")?;
                if let Some(value) = layout {
                    instance.layout = *value;
                }
                if let Some(value) = pacing_mode {
                    instance.pacing_mode = *value;
                }
                if let Some(value) = cadence_us {
                    instance.cadence_us = *value;
                }
                if let Some(value) = motion_style {
                    instance.motion_style = value.clone();
                }
                if let Some(value) = transition_style {
                    instance.transition_style = value.clone();
                }
                if let Some(value) = effect_style {
                    instance.effect_style = value.clone();
                }
                if let Some(value) = accent_color {
                    instance.accent_color = value.clone();
                }
                if let Some(value) = is_collapsed {
                    instance.is_collapsed = *value;
                }
                if (pacing_mode.is_some() || cadence_us.is_some())
                    && instance.pacing_mode == SequencerPacingMode::FixedCadence
                {
                    let manual_duration_us =
                        instance.slots.iter().try_fold(0_i64, |sum, slot| {
                            if slot.manual_timing {
                                sum.checked_add(slot.duration_us).ok_or(
                                    "La durée manuelle cumulée dépasse les limites temporelles.",
                                )
                            } else {
                                Ok(sum)
                            }
                        })?;
                    let automatic_count = instance
                        .slots
                        .iter()
                        .filter(|slot| !slot.manual_timing)
                        .count();
                    let automatic_duration_us = instance
                        .cadence_us
                        .checked_mul(automatic_count as i64)
                        .ok_or(
                            "La nouvelle durée du séquenceur dépasse les limites temporelles.",
                        )?;
                    instance.duration_us = manual_duration_us
                        .checked_add(automatic_duration_us)
                        .ok_or(
                            "La nouvelle durée du séquenceur dépasse les limites temporelles.",
                        )?;
                }
                (
                    instance_id.clone(),
                    pacing_mode.is_some() || cadence_us.is_some(),
                )
            }
            TimelineEdit::EditImageSequencerSlots {
                instance_id,
                operation,
            } => {
                let index = candidate
                    .image_sequencers
                    .iter()
                    .position(|instance| instance.instance_id == *instance_id)
                    .ok_or("Le séquenceur ciblé n’existe pas dans cette composition.")?;
                let track_id = candidate.image_sequencers[index].track_id.clone();
                if candidate.track_is_locked(&track_id) {
                    return Err("La piste du séquenceur est verrouillée.".into());
                }
                apply_image_sequencer_slot_edit(&mut candidate, index, operation)?;
                (instance_id.clone(), true)
            }
            _ => {
                return Err("Cette opération ne modifie pas la configuration du séquenceur.".into());
            }
        };

        let index = candidate
            .image_sequencers
            .iter()
            .position(|instance| instance.instance_id == instance_id)
            .ok_or("Le séquenceur ciblé n’existe pas dans cette composition.")?;
        if should_recalculate {
            let mode = candidate.image_sequencers[index].pacing_mode;
            let cues = sequencer_timing_cues(&candidate, mode);
            recalculate_sequencer_timing(&mut candidate.image_sequencers[index], &cues)?;
        }
        candidate.validate()?;
        candidate.validate_render_support()?;
        *self = candidate;
        Ok(instance_id)
    }

    fn apply_image_sequencer_timeline_edit(
        &mut self,
        edit: &TimelineEdit,
        instance_id: &str,
    ) -> Result<Option<String>, String> {
        let mut candidate = self.clone();
        let instance_index = candidate
            .image_sequencers
            .iter()
            .position(|instance| instance.instance_id == instance_id)
            .ok_or("Le séquenceur ciblé n’existe pas dans cette composition.")?;
        let source_track_id = candidate.image_sequencers[instance_index].track_id.clone();

        if !matches!(edit, TimelineEdit::Delete { ripple: false, .. })
            && candidate.track_is_locked(&source_track_id)
        {
            return Err("La piste du séquenceur est verrouillée.".into());
        }

        let selection = match edit {
            TimelineEdit::Move { start_us, .. } => {
                candidate.image_sequencers[instance_index].start_us = *start_us;
                Some(instance_id.to_owned())
            }
            TimelineEdit::MoveImageSequencerBoundary {
                left_slot_id,
                right_slot_id,
                boundary_us,
                ..
            } => {
                move_image_sequencer_boundary(
                    &mut candidate.image_sequencers[instance_index],
                    left_slot_id,
                    right_slot_id,
                    *boundary_us,
                )?;
                Some(instance_id.to_owned())
            }
            TimelineEdit::Trim {
                source_in_us,
                duration_us,
                ..
            } => {
                if *source_in_us != 0 {
                    return Err(
                        "Un séquenceur d’images ne prend pas en charge un point d’entrée source."
                            .into(),
                    );
                }
                let marker_cues = candidate
                    .timeline_markers
                    .iter()
                    .map(|marker| marker.time_us)
                    .collect::<Vec<_>>();
                trim_image_sequencer_right(
                    &mut candidate.image_sequencers[instance_index],
                    *duration_us,
                    &marker_cues,
                )?;
                Some(instance_id.to_owned())
            }
            TimelineEdit::SetBounds {
                start_us,
                source_in_us,
                duration_us,
                ..
            } => {
                if *source_in_us != 0 {
                    return Err(
                        "Un séquenceur d’images ne prend pas en charge un point d’entrée source."
                            .into(),
                    );
                }
                let instance = &mut candidate.image_sequencers[instance_index];
                if *start_us != instance.start_us {
                    let old_end_us = instance
                        .start_us
                        .checked_add(instance.duration_us)
                        .ok_or("La plage du séquenceur dépasse les limites temporelles.")?;
                    let new_end_us = start_us
                        .checked_add(*duration_us)
                        .ok_or("La plage du séquenceur dépasse les limites temporelles.")?;
                    if new_end_us != old_end_us {
                        return Err(
                            "Le trim gauche du séquenceur doit conserver son point de sortie."
                                .into(),
                        );
                    }
                    let start_delta_us = start_us.saturating_sub(instance.start_us);
                    if let Some(first_slot) = instance.slots.first_mut() {
                        let first_duration_us = first_slot
                            .duration_us
                            .checked_sub(start_delta_us)
                            .ok_or("La durée du premier slot dépasse les limites temporelles.")?;
                        if first_duration_us <= 0 {
                            return Err(
                                "Le trim gauche doit conserver au moins une microseconde dans le premier slot."
                                    .into(),
                            );
                        }
                        first_slot.duration_us = first_duration_us;
                        first_slot.manual_timing = true;
                    }
                    instance.start_us = *start_us;
                    instance.duration_us = *duration_us;
                } else {
                    let marker_cues = candidate
                        .timeline_markers
                        .iter()
                        .map(|marker| marker.time_us)
                        .collect::<Vec<_>>();
                    trim_image_sequencer_right(instance, *duration_us, &marker_cues)?;
                }
                Some(instance_id.to_owned())
            }
            TimelineEdit::Delete { ripple, .. } => {
                if *ripple {
                    return Err(
                        "La suppression avec ripple n’est pas prise en charge pour un séquenceur d’images.".into(),
                    );
                }
                candidate.image_sequencers.remove(instance_index);
                None
            }
            TimelineEdit::SetClipTrack { track_id, .. } => {
                if candidate.track_is_locked(track_id) {
                    return Err("La piste de destination est verrouillée.".into());
                }
                if candidate.track_index(track_id).is_none() {
                    return Err("La piste de destination n’existe pas.".into());
                }
                candidate.image_sequencers[instance_index].track_id = track_id.clone();
                Some(instance_id.to_owned())
            }
            TimelineEdit::DeleteWithTrackRipple { .. } => {
                return Err(
                    "La suppression avec ripple n’est pas prise en charge pour un séquenceur d’images.".into(),
                );
            }
            _ => {
                return Err(
                    "Cette opération n’est pas prise en charge pour un séquenceur d’images.".into(),
                );
            }
        };

        candidate.validate()?;
        *self = candidate;
        Ok(selection)
    }

    /// Adds a project-library asset to an existing composition atomically.
    pub fn insert_asset_clip(
        &mut self,
        asset: CompositionAsset,
        track_id: &str,
        start_us: i64,
        source_in_us: i64,
        duration_us: i64,
        playback_rate: f64,
        audio_kind: AudioClipKind,
        audio_gain: f32,
    ) -> Result<String, String> {
        let mut candidate = self.clone();
        if candidate.track_index(track_id).is_none() {
            return Err("La piste cible n’existe pas dans cette composition.".into());
        }
        if candidate.track_is_locked(track_id) {
            return Err("La piste cible est verrouillée.".into());
        }
        if candidate
            .assets
            .iter()
            .any(|current| current.asset_id == asset.asset_id)
        {
            return Err("Ce média est déjà importé dans cette composition.".into());
        }
        if duration_us <= 0
            || start_us < 0
            || start_us.saturating_add(duration_us) > MAX_COMPOSITION_DURATION_US
        {
            return Err("Les bornes temporelles du média à insérer sont invalides.".into());
        }

        let clip_id = uuid::Uuid::new_v4().to_string();
        candidate.assets.push(asset.clone());
        match asset.kind {
            CompositionAssetKind::Video => {
                if audio_kind != AudioClipKind::Voiceover || audio_gain != 1.0 {
                    return Err("audio_kind et gain ne s’appliquent qu’à l’insertion d’un fichier audio séparé.".into());
                }
                validate_video_playback_rate(playback_rate)?;
                let prov = if !asset.sha256.trim().is_empty() {
                    crate::storage::Database::open().ok().and_then(|db| {
                        super::ai_video_pool::provenance_store::get_provenance(
                            &db.connection,
                            &asset.sha256,
                        )
                        .ok()
                        .flatten()
                    })
                } else {
                    None
                };
                let mut effective_duration_us = duration_us;
                if let Some(ref p) = prov {
                    if p.needs_endcard_trim_ms > 0 && asset.duration_us > 0 {
                        let max_end = asset
                            .duration_us
                            .saturating_sub(i64::from(p.needs_endcard_trim_ms) * 1_000);
                        if max_end <= source_in_us {
                            return Err(
                                "La durée utile du clip vidéo IA après rognage du carton de fin est nulle ou inférieure au point d’entrée."
                                    .into(),
                            );
                        }
                        effective_duration_us =
                            effective_duration_us.min(max_end.saturating_sub(source_in_us));
                    }
                    if p.is_ai_video() && p.has_embedded_ai_audio {
                        candidate
                            .source_audio_muted_clip_ids
                            .insert(clip_id.clone());
                    }
                }
                candidate.video_clips.push(VideoClip {
                    clip_id: clip_id.clone(),
                    asset_id: asset.asset_id,
                    track_id: track_id.to_owned(),
                    start_us,
                    source_in_us,
                    duration_us: effective_duration_us,
                });
                if playback_rate != 1.0 {
                    candidate
                        .video_playback_rates
                        .insert(clip_id.clone(), playback_rate);
                }
            }
            CompositionAssetKind::Image => {
                if source_in_us != 0
                    || playback_rate != 1.0
                    || audio_kind != AudioClipKind::Voiceover
                    || audio_gain != 1.0
                {
                    return Err(
                        "Une image ne peut pas avoir de point d’entrée source ni de vitesse."
                            .into(),
                    );
                }
                candidate.image_clips.push(ImageClip {
                    clip_id: clip_id.clone(),
                    asset_id: asset.asset_id,
                    track_id: track_id.to_owned(),
                    start_us,
                    duration_us,
                    design_frame_id: None,
                    scene_id: None,
                    auto_timing: false,
                });
            }
            CompositionAssetKind::Audio => {
                if playback_rate != 1.0 {
                    return Err(
                        "La vitesse de lecture est actuellement réglable sur les clips vidéo."
                            .into(),
                    );
                }
                candidate.audio_clips.push(AudioClip {
                    clip_id: clip_id.clone(),
                    asset_id: asset.asset_id,
                    track_id: track_id.to_owned(),
                    kind: audio_kind,
                    start_us,
                    source_in_us,
                    duration_us,
                    gain: audio_gain,
                    fade_in_us: 0,
                    fade_out_us: 0,
                    narration_text: String::new(),
                    voiceover_generation: None,
                });
            }
        }
        candidate.validate()?;
        validate_video_sequence(&candidate.video_clips)?;
        *self = candidate;
        Ok(clip_id)
    }

    /// Calculates the nearest unblocked start time for a given range on an audio track.
    #[cfg(test)]
    pub fn nearest_unblocked_audio_start(
        &self,
        track_id: &str,
        kind: AudioClipKind,
        requested_us: i64,
        duration_us: i64,
    ) -> Option<i64> {
        let blockers = self
            .audio_clips
            .iter()
            .filter(|c| c.track_id == track_id || c.kind == kind)
            .map(|c| (c.start_us, c.start_us.saturating_add(c.duration_us)))
            .collect::<Vec<_>>();
        nearest_unblocked_range_start(&blockers, requested_us, duration_us)
    }

    /// Atomically inserts a generated TTS MP3 audio clip as Voiceover on the specified track.
    /// Adjusts start time if overlapping existing clips at requested playhead, preserves narration text,
    /// and returns (clip_id, actual_start_us, adjusted).
    #[cfg(test)]
    pub fn insert_tts_clip(
        &mut self,
        asset: CompositionAsset,
        track_id: &str,
        requested_playhead_us: i64,
        narration_text: &str,
    ) -> Result<(String, i64, bool), String> {
        if self.track_index(track_id).is_none() {
            return Err("La piste cible n’existe pas dans cette composition.".into());
        }
        if self.track_is_locked(track_id) {
            return Err("La piste cible est verrouillée. Déverrouille-la pour insérer.".into());
        }
        let duration_us = asset.duration_us;
        if duration_us <= 0 || duration_us > MAX_COMPOSITION_DURATION_US {
            return Err("La durée du média audio est invalide.".into());
        }
        let adjusted_start_us = self
            .nearest_unblocked_audio_start(
                track_id,
                AudioClipKind::Voiceover,
                requested_playhead_us,
                duration_us,
            )
            .ok_or_else(|| {
                "Aucun intervalle libre ne peut accueillir le clip dans la composition.".to_string()
            })?;
        let adjusted = adjusted_start_us != requested_playhead_us;

        let clip_id = self.insert_asset_clip(
            asset,
            track_id,
            adjusted_start_us,
            0,
            duration_us,
            1.0,
            AudioClipKind::Voiceover,
            1.0,
        )?;
        if let Some(clip) = self.audio_clips.iter_mut().find(|c| c.clip_id == clip_id) {
            clip.narration_text = narration_text.to_owned();
        }
        Ok((clip_id, adjusted_start_us, adjusted))
    }
}

fn sequencer_timing_cues(composition: &Composition, pacing_mode: SequencerPacingMode) -> Vec<i64> {
    if pacing_mode == SequencerPacingMode::MarkerSync {
        composition
            .timeline_markers
            .iter()
            .map(|marker| marker.time_us)
            .collect()
    } else {
        // Voice pauses are derived from local media and remain an explicit
        // analysis step; the pure timeline edit falls back to equal timing.
        Vec::new()
    }
}

fn apply_image_sequencer_slot_edit(
    composition: &mut Composition,
    instance_index: usize,
    operation: &ImageSequencerSlotEdit,
) -> Result<(), String> {
    let mut instance = composition
        .image_sequencers
        .get(instance_index)
        .cloned()
        .ok_or("Le séquenceur ciblé n’existe pas dans cette composition.")?;

    match operation {
        ImageSequencerSlotEdit::AddSlot {
            asset_id,
            index,
            duration_us,
            label,
        } => {
            ensure_sequencer_image_asset(composition, asset_id)?;
            let insert_at = index.unwrap_or(instance.slots.len());
            if insert_at > instance.slots.len() {
                return Err(
                    "L’index du nouveau slot doit être compris entre 0 et le nombre de slots."
                        .into(),
                );
            }
            let duration = duration_us.unwrap_or(instance.cadence_us);
            if duration <= 0 || duration > MAX_COMPOSITION_DURATION_US {
                return Err(
                    "La durée du slot doit être positive et tenir dans les limites de composition."
                        .into(),
                );
            }
            let mut slot = SequencerSlot::new(
                uuid::Uuid::new_v4().to_string(),
                insert_at,
                Some(asset_id.clone()),
                duration,
            );
            slot.manual_timing = duration_us.is_some();
            if let Some(label) = label {
                slot.custom_label = label.clone();
            }
            instance.slots.insert(insert_at, slot);
        }
        ImageSequencerSlotEdit::RemoveSlot { slot_id } => {
            if instance.slots.len() <= 1 {
                return Err("Un séquenceur doit conserver au moins un slot.".into());
            }
            let index = instance
                .slots
                .iter()
                .position(|slot| slot.slot_id == *slot_id)
                .ok_or("Le slot ciblé n’existe pas dans ce séquenceur.")?;
            instance.slots.remove(index);
        }
        ImageSequencerSlotEdit::ReorderSlot { slot_id, index } => {
            if *index >= instance.slots.len() {
                return Err(
                    "L’index de réordonnancement doit désigner une position existante.".into(),
                );
            }
            let previous = instance
                .slots
                .iter()
                .position(|slot| slot.slot_id == *slot_id)
                .ok_or("Le slot ciblé n’existe pas dans ce séquenceur.")?;
            let slot = instance.slots.remove(previous);
            instance.slots.insert(*index, slot);
        }
        ImageSequencerSlotEdit::SetSlot {
            slot_id,
            asset_id,
            duration_us,
            label,
            crop_mode,
        } => {
            if asset_id.is_none() && duration_us.is_none() && label.is_none() && crop_mode.is_none()
            {
                return Err("SetSlot doit fournir au moins un champ à modifier.".into());
            }
            if let Some(asset_id) = asset_id {
                ensure_sequencer_image_asset(composition, asset_id)?;
            }
            let slot = instance
                .slots
                .iter_mut()
                .find(|slot| slot.slot_id == *slot_id)
                .ok_or("Le slot ciblé n’existe pas dans ce séquenceur.")?;
            if let Some(asset_id) = asset_id {
                slot.asset_id = Some(asset_id.clone());
            }
            if let Some(duration_us) = duration_us {
                if *duration_us <= 0 || *duration_us > MAX_COMPOSITION_DURATION_US {
                    return Err("La durée du slot doit être positive et tenir dans les limites de composition.".into());
                }
                slot.duration_us = *duration_us;
                slot.manual_timing = true;
            }
            if let Some(label) = label {
                slot.custom_label = label.clone();
            }
            if let Some(crop_mode) = crop_mode {
                slot.crop_mode = *crop_mode;
            }
        }
    }

    for (index, slot) in instance.slots.iter_mut().enumerate() {
        slot.index = index;
    }
    instance.duration_us = instance.slots.iter().try_fold(0_i64, |sum, slot| {
        sum.checked_add(slot.duration_us)
            .ok_or("La durée des slots dépasse les limites temporelles.")
    })?;
    if instance.duration_us <= 0
        || instance
            .start_us
            .checked_add(instance.duration_us)
            .is_none_or(|end_us| end_us > MAX_COMPOSITION_DURATION_US)
    {
        return Err(
            "La nouvelle plage du séquenceur dépasse les limites de la composition.".into(),
        );
    }
    composition.image_sequencers[instance_index] = instance;
    Ok(())
}

fn ensure_sequencer_image_asset(composition: &Composition, asset_id: &str) -> Result<(), String> {
    let asset = composition
        .asset(asset_id)
        .ok_or_else(|| format!("L’image {asset_id} n’est pas importée dans la composition."))?;
    if asset.kind != CompositionAssetKind::Image {
        return Err(format!("Le média {asset_id} n’est pas une image."));
    }
    Ok(())
}

pub fn nearest_unblocked_range_start(
    blockers: &[(i64, i64)],
    requested_us: i64,
    duration_us: i64,
) -> Option<i64> {
    if duration_us <= 0 || duration_us > MAX_COMPOSITION_DURATION_US {
        return None;
    }
    let maximum_start = MAX_COMPOSITION_DURATION_US.saturating_sub(duration_us);
    let requested_us = requested_us.clamp(0, maximum_start);
    let mut candidates = vec![requested_us, 0, maximum_start];
    for (blocker_start_us, blocker_end_us) in blockers {
        candidates.push(
            blocker_start_us
                .saturating_sub(duration_us)
                .clamp(0, maximum_start),
        );
        candidates.push((*blocker_end_us).clamp(0, maximum_start));
    }
    candidates.sort_unstable();
    candidates.dedup();
    candidates
        .into_iter()
        .filter(|start_us| {
            blockers.iter().all(|(blocker_start_us, blocker_end_us)| {
                *start_us >= *blocker_end_us
                    || start_us.saturating_add(duration_us) <= *blocker_start_us
            })
        })
        .min_by_key(|start_us| (start_us.abs_diff(requested_us), *start_us))
}

#[allow(dead_code)]
fn plan_video_ab_assembly(
    original: &Composition,
    clip_a_id: &str,
    clip_b_id: &str,
) -> Result<VideoAbAssemblyPlan, String> {
    plan_video_ab_assembly_with_options(original, clip_a_id, clip_b_id, VideoAbOptions::default())
}

fn plan_video_ab_assembly_with_options(
    original: &Composition,
    clip_a_id: &str,
    clip_b_id: &str,
    options: VideoAbOptions,
) -> Result<VideoAbAssemblyPlan, String> {
    if clip_a_id == clip_b_id {
        return Err("Choisis deux occurrences vidéo différentes pour A et B.".into());
    }
    let clip_a = original
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == clip_a_id)
        .cloned()
        .ok_or("Le clip A n’est plus une vidéo de cette composition.")?;
    let clip_b = original
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == clip_b_id)
        .cloned()
        .ok_or("Le clip B n’est plus une vidéo de cette composition.")?;
    let asset_a = original
        .asset(&clip_a.asset_id)
        .ok_or("Le média vidéo de A n’existe plus dans la composition.")?;
    let asset_b = original
        .asset(&clip_b.asset_id)
        .ok_or("Le média vidéo de B n’existe plus dans la composition.")?;
    if asset_a.kind != CompositionAssetKind::Video || asset_b.kind != CompositionAssetKind::Video {
        return Err("A et B doivent référencer des médias vidéo disponibles.".into());
    }
    if !std::path::Path::new(&asset_a.path).is_file()
        || !std::path::Path::new(&asset_b.path).is_file()
    {
        return Err("Le fichier média vidéo de A ou B est manquant ou inaccessible.".into());
    }
    if clip_a.duration_us <= 0 || clip_b.duration_us <= 0 {
        return Err("A et B doivent avoir une durée visible supérieure à zéro.".into());
    }
    if clip_a.track_id != clip_b.track_id {
        return Err("A et B doivent se trouver sur la même piste vidéo.".into());
    }
    let track = original
        .tracks
        .iter()
        .find(|track| track.track_id == clip_a.track_id)
        .ok_or("La piste vidéo de A et B n’existe plus.")?;
    if track.locked {
        return Err("Déverrouille la piste vidéo de A et B pour créer l’alternance.".into());
    }
    if !track.visible {
        return Err("Rends visible la piste vidéo de A et B avant de créer l’alternance.".into());
    }
    if original.linked_clip_groups.iter().any(|group| {
        group
            .iter()
            .any(|member| member == clip_a_id || member == clip_b_id)
    }) {
        return Err(
            "A ou B appartient à un groupe lié que l’alternance ne peut pas conserver sans modifier les autres clips.".into(),
        );
    }

    let Some((sequence_index, index_a, index_b)) =
        original
            .sequences
            .iter()
            .enumerate()
            .find_map(|(sequence_index, sequence)| {
                let index_a = sequence.clip_ids.iter().position(|id| id == clip_a_id)?;
                let index_b = sequence.clip_ids.iter().position(|id| id == clip_b_id)?;
                Some((sequence_index, index_a, index_b))
            })
    else {
        return Err("Place A et B dans la même séquence narrative depuis l’onglet Séquences, puis sélectionne-les à nouveau.".into());
    };
    if index_a.abs_diff(index_b) != 1 {
        return Err("A et B doivent être deux clips voisins dans la séquence.".into());
    }
    let (left_clip, right_clip) = if clip_a.start_us <= clip_b.start_us {
        (&clip_a, &clip_b)
    } else {
        (&clip_b, &clip_a)
    };
    if left_clip.start_us.saturating_add(left_clip.duration_us) != right_clip.start_us {
        return Err(
            "A et B doivent être contigus sur la timeline, sans espace ni chevauchement.".into(),
        );
    }
    let pair_start_us = left_clip.start_us;
    let pair_duration_us = clip_a
        .duration_us
        .checked_add(clip_b.duration_us)
        .ok_or("La durée totale de A et B dépasse les limites de la composition.")?;

    let pair_end_us = pair_start_us
        .checked_add(pair_duration_us)
        .ok_or("La durée totale de A et B dépasse les limites de la composition.")?;
    // Keep the pair's outer bounds exact. Interior cuts use whole composition
    // frames so split keyframes remain on their native frame grid.
    let segments = plan_video_ab_segments_with_options(
        original,
        clip_a.duration_us,
        clip_b.duration_us,
        options,
    )?;
    if segments.len() < 2 {
        return Err("Les deux clips ne produisent aucun segment A/B valide.".into());
    }

    let added_clip_count = segments.len().saturating_sub(2);
    let current_clip_count = original.video_clips.len()
        + original.image_clips.len()
        + original.text_clips.len()
        + original.quiz_clips.len()
        + original.audio_clips.len();
    let next_sequence_clip_count = original.sequences[sequence_index]
        .clip_ids
        .len()
        .saturating_sub(2)
        .saturating_add(segments.len());
    if current_clip_count.saturating_add(added_clip_count) > MAX_CLIPS
        || next_sequence_clip_count > MAX_CLIPS
    {
        return Err(format!(
            "L’alternance demanderait {added_clip_count} segments supplémentaires et dépasserait la limite de {MAX_CLIPS} clips."
        ));
    }

    Ok(VideoAbAssemblyPlan {
        clip_a,
        clip_b,
        sequence_index,
        index_a,
        index_b,
        pair_start_us,
        pair_end_us,
        pair_duration_us,
        segments,
    })
}

fn apply_video_ab_alternation(
    original: &Composition,
    candidate: &mut Composition,
    prepared: VideoAbAssemblyPlan,
    options: VideoAbOptions,
) -> Result<VideoAbAssemblyResult, String> {
    let VideoAbAssemblyPlan {
        clip_a,
        clip_b,
        sequence_index,
        index_a,
        index_b,
        pair_start_us,
        pair_end_us,
        pair_duration_us,
        segments: plan,
    } = prepared;
    let clip_a_id = clip_a.clip_id.as_str();
    let clip_b_id = clip_b.clip_id.as_str();

    let linked_passage_clip_ids = original
        .text_audio
        .passages
        .iter()
        .flat_map(|passage| {
            passage
                .linked_clip_ids
                .iter()
                .chain(passage.source_clip_ids.iter())
                .cloned()
        })
        .collect::<HashSet<_>>();
    let previous_linked_bounds = linked_passage_clip_ids
        .iter()
        .map(|clip_id| (clip_id.clone(), clip_timeline_signature(original, clip_id)))
        .collect::<HashMap<_, _>>();

    let a_plan = plan
        .iter()
        .filter(|segment| segment.source == VideoAbSource::A)
        .copied()
        .collect::<Vec<_>>();
    let b_plan = plan
        .iter()
        .filter(|segment| segment.source == VideoAbSource::B)
        .copied()
        .collect::<Vec<_>>();
    let a_ids = split_video_occurrence_at_offsets(candidate, clip_a_id, clip_a.start_us, &a_plan)?;
    let b_ids = split_video_occurrence_at_offsets(candidate, clip_b_id, clip_b.start_us, &b_plan)?;

    let mut a_index = 0;
    let mut b_index = 0;
    let mut ordered_clip_ids = Vec::with_capacity(plan.len());
    let mut output_cursor_us = pair_start_us;
    for segment in &plan {
        let clip_id = match segment.source {
            VideoAbSource::A => {
                let id = a_ids
                    .get(a_index)
                    .ok_or("Un segment A a disparu pendant la préparation.")?
                    .clone();
                a_index += 1;
                id
            }
            VideoAbSource::B => {
                let id = b_ids
                    .get(b_index)
                    .ok_or("Un segment B a disparu pendant la préparation.")?
                    .clone();
                b_index += 1;
                id
            }
        };
        let source_origin = match segment.source {
            VideoAbSource::A => &clip_a,
            VideoAbSource::B => &clip_b,
        };
        let source_segment_start_offset_us = segment.source_offset_us;
        let source_segment_end_offset_us = source_segment_start_offset_us
            .checked_add(segment.duration_us)
            .ok_or("Une borne de source A/B dépasse les limites du média.")?;
        let playback_rate = original.video_playback_rate(&source_origin.clip_id);
        let expected_source_in_us = source_origin
            .source_in_us
            .checked_add(scale_video_time_us(
                source_segment_start_offset_us,
                playback_rate,
            ))
            .ok_or("Une borne de source A/B dépasse les limites du média.")?;
        let source_segment_end_us = source_origin
            .source_in_us
            .checked_add(scale_video_time_us(
                source_segment_end_offset_us,
                playback_rate,
            ))
            .ok_or("Une borne de source A/B dépasse les limites du média.")?;

        let clip = candidate
            .video_clips
            .iter_mut()
            .find(|clip| clip.clip_id == clip_id)
            .ok_or("Un segment vidéo a disparu pendant la préparation.")?;
        if clip.duration_us != segment.duration_us {
            return Err("La découpe A/B n’a pas conservé la durée visible d’un segment.".into());
        }
        let output_start_us = output_cursor_us;
        let output_end_us = output_start_us
            .checked_add(segment.duration_us)
            .ok_or("La durée de l’alternance dépasse les limites de la composition.")?;
        output_cursor_us = output_end_us;
        clip.start_us = output_start_us;
        clip.duration_us = segment.duration_us;
        if clip.duration_us <= 0 {
            return Err("L’alternance produit un segment vidéo nul.".into());
        }
        let segment_source_duration_us = scale_video_time_us(clip.duration_us, playback_rate);
        // Per-segment rounding can overrun the original source bound by one microsecond.
        let latest_valid_source_in_us = source_segment_end_us
            .checked_sub(segment_source_duration_us)
            .ok_or("Un segment A/B dépasse les limites du média source.")?;
        if latest_valid_source_in_us < source_origin.source_in_us {
            return Err("Un segment A/B dépasse les limites du média source.".into());
        }
        clip.source_in_us = expected_source_in_us.min(latest_valid_source_in_us);
        match options.audio_mode {
            VideoAbAudioMode::Mute => {
                candidate
                    .source_audio_muted_clip_ids
                    .insert(clip_id.clone());
            }
            VideoAbAudioMode::KeepAudioA => {
                if segment.source == VideoAbSource::B {
                    candidate
                        .source_audio_muted_clip_ids
                        .insert(clip_id.clone());
                } else {
                    candidate.source_audio_muted_clip_ids.remove(&clip_id);
                }
            }
            VideoAbAudioMode::Alternate => {
                candidate.source_audio_muted_clip_ids.remove(&clip_id);
            }
        }
        ordered_clip_ids.push(clip_id);
    }

    let sequence = &mut candidate.sequences[sequence_index];
    let pair_index = index_a.min(index_b);
    let added_clip_count = ordered_clip_ids.len().saturating_sub(2);
    let mut next_clip_ids = Vec::with_capacity(sequence.clip_ids.len() + added_clip_count);
    next_clip_ids.extend_from_slice(&sequence.clip_ids[..pair_index]);
    next_clip_ids.extend(ordered_clip_ids.iter().cloned());
    next_clip_ids.extend_from_slice(&sequence.clip_ids[pair_index + 2..]);
    sequence.clip_ids = next_clip_ids;

    if output_cursor_us != pair_end_us {
        return Err("L’alternance ne conserve pas la durée totale des deux clips.".into());
    }

    let changed_linked_clip_ids = previous_linked_bounds
        .into_iter()
        .filter_map(|(clip_id, previous)| {
            (clip_timeline_signature(candidate, &clip_id) != previous).then_some(clip_id)
        })
        .collect::<HashSet<_>>();
    mark_text_audio_passages_for_timeline_changes(candidate, &changed_linked_clip_ids);

    let first_clip_id = ordered_clip_ids
        .first()
        .cloned()
        .ok_or("Aucun segment A n’a été créé.")?;
    Ok(VideoAbAssemblyResult {
        clip_ids: ordered_clip_ids,
        first_clip_id,
        start_us: pair_start_us,
        duration_us: pair_duration_us,
    })
}

#[allow(dead_code)]
fn plan_video_ab_segments(
    composition: &Composition,
    duration_a_us: i64,
    duration_b_us: i64,
    block_duration_us: i64,
) -> Result<Vec<PlannedVideoAbSegment>, String> {
    plan_video_ab_segments_with_options(
        composition,
        duration_a_us,
        duration_b_us,
        VideoAbOptions {
            pattern: VideoAbPattern::Regular,
            duration_a_us: block_duration_us,
            duration_b_us: block_duration_us,
            audio_mode: VideoAbAudioMode::Mute,
        },
    )
}

fn plan_video_ab_segments_with_options(
    composition: &Composition,
    duration_a_us: i64,
    duration_b_us: i64,
    options: VideoAbOptions,
) -> Result<Vec<PlannedVideoAbSegment>, String> {
    if duration_a_us <= 0 || duration_b_us <= 0 {
        return Err("Les durées des clips A/B doivent être positives.".into());
    }
    if options.duration_a_us <= 0 || options.duration_b_us <= 0 {
        return Err("Les durées de découpe doivent être positives.".into());
    }

    let source_segments = |source: VideoAbSource, duration_us: i64| {
        let mut full_frames = us_to_frame(composition, duration_us);
        while full_frames > 0 && frame_to_us(composition, full_frames) > duration_us {
            full_frames -= 1;
        }

        let mut offset_frames = 0_u32;
        let mut segments = Vec::new();
        let mut step = 0_usize;
        while offset_frames < full_frames {
            let block_duration_us = match options.pattern {
                VideoAbPattern::Regular => options.duration_a_us,
                VideoAbPattern::Asymmetric => match source {
                    VideoAbSource::A => options.duration_a_us,
                    VideoAbSource::B => options.duration_b_us,
                },
                VideoAbPattern::Crescendo => {
                    let base_us = match source {
                        VideoAbSource::A => options.duration_a_us,
                        VideoAbSource::B => options.duration_b_us,
                    };
                    let step_drop = (base_us / 4).max(300_000);
                    let target = base_us.saturating_sub((step as i64) * step_drop);
                    target.max(500_000)
                }
            };
            let block_frames = us_to_frame(composition, block_duration_us).max(1);
            let end_frames = offset_frames.saturating_add(block_frames).min(full_frames);
            let source_offset_us = frame_to_us(composition, offset_frames);
            let frame_end_us = frame_to_us(composition, end_frames);
            let Some(segment_duration_us) = frame_end_us.checked_sub(source_offset_us) else {
                return Err("La durée de la source dépasse les limites de l’alternance.");
            };
            if segment_duration_us <= 0 {
                return Err("L’alternance produit un segment vidéo nul.");
            }
            segments.push(PlannedVideoAbSegment {
                source,
                source_offset_us,
                duration_us: segment_duration_us,
            });
            offset_frames = end_frames;
            step += 1;
        }

        let aligned_duration_us = frame_to_us(composition, full_frames);
        let Some(remainder_us) = duration_us.checked_sub(aligned_duration_us) else {
            return Err("La durée de la source dépasse les limites de l’alternance.");
        };
        if remainder_us > 0 {
            if let Some(last_segment) = segments.last_mut() {
                let Some(duration_us) = last_segment.duration_us.checked_add(remainder_us) else {
                    return Err("La durée de la source dépasse les limites de l’alternance.");
                };
                last_segment.duration_us = duration_us;
            } else {
                segments.push(PlannedVideoAbSegment {
                    source,
                    source_offset_us: 0,
                    duration_us: remainder_us,
                });
            }
        }
        Ok::<_, &'static str>(segments)
    };

    let segments_a = source_segments(VideoAbSource::A, duration_a_us)?;
    let segments_b = source_segments(VideoAbSource::B, duration_b_us)?;
    let mut plan = Vec::with_capacity(segments_a.len() + segments_b.len());
    let mut segments_a = segments_a.into_iter();
    let mut segments_b = segments_b.into_iter();
    loop {
        let segment_a = segments_a.next();
        let segment_b = segments_b.next();
        if segment_a.is_none() && segment_b.is_none() {
            break;
        }
        plan.extend(segment_a);
        plan.extend(segment_b);
    }
    if plan.is_empty() || plan.iter().any(|segment| segment.duration_us <= 0) {
        return Err("L’alternance A/B ne contient aucun segment vidéo valide.".into());
    }
    Ok(plan)
}

fn split_video_occurrence_at_offsets(
    composition: &mut Composition,
    clip_id: &str,
    original_start_us: i64,
    source_segments: &[PlannedVideoAbSegment],
) -> Result<Vec<String>, String> {
    if source_segments.is_empty() {
        return Err("La préparation A/B n’a produit aucun segment pour une source.".into());
    }
    let mut ids = vec![clip_id.to_owned()];
    let mut current_id = clip_id.to_owned();
    for segment in source_segments.iter().skip(1) {
        let at_us = original_start_us
            .checked_add(segment.source_offset_us)
            .ok_or("Une borne de découpe A/B dépasse les limites de la composition.")?;
        let next_id = split_clip(composition, &current_id, at_us)?;
        share_recipe_after_split(composition, &current_id, &next_id);
        ids.push(next_id.clone());
        current_id = next_id;
    }
    Ok(ids)
}

fn reflow_sequence(
    original: &Composition,
    candidate: &mut Composition,
    sequence_index: usize,
    next_members: Vec<String>,
    anchor_start_us: i64,
) -> Result<(), String> {
    if next_members.is_empty() {
        return Err("La séquence doit contenir au moins un clip.".into());
    }
    let previous_members = candidate.sequences[sequence_index].clip_ids.clone();
    let sequence_members = next_members
        .iter()
        .map(String::as_str)
        .collect::<HashSet<_>>();
    let mut affected_clip_ids = previous_members
        .iter()
        .chain(next_members.iter())
        .cloned()
        .collect::<HashSet<_>>();
    for group in &candidate.linked_clip_groups {
        if group
            .iter()
            .any(|clip_id| sequence_members.contains(clip_id.as_str()))
        {
            affected_clip_ids.extend(group.iter().cloned());
        }
    }
    let mut previous_starts = HashMap::new();
    for clip_id in &affected_clip_ids {
        if let Some(start_us) = original
            .clip_timing_on_track(clip_id)
            .or_else(|| candidate.clip_timing_on_track(clip_id))
            .map(|(start_us, _, _)| start_us)
        {
            previous_starts.insert(clip_id.clone(), start_us);
        }
    }

    let mut next_start_us = anchor_start_us;
    let mut planned_starts = HashMap::with_capacity(affected_clip_ids.len());
    for clip_id in &next_members {
        let (current_start_us, duration_us, track_id) = candidate
            .clip_timing_on_track(clip_id)
            .ok_or("Un clip de la séquence a disparu pendant son édition.")?;
        if duration_us <= 0
            || next_start_us < 0
            || next_start_us.saturating_add(duration_us) > MAX_COMPOSITION_DURATION_US
        {
            return Err("La réorganisation produirait des bornes de clip hors limites.".into());
        }
        if next_start_us != current_start_us && candidate.track_is_locked(track_id) {
            return Err("Un calque de la séquence est verrouillé.".into());
        }
        planned_starts.insert(clip_id.clone(), next_start_us);
        next_start_us = next_start_us.saturating_add(duration_us);
    }

    for group in &candidate.linked_clip_groups {
        let linked_sequence_members = group
            .iter()
            .filter(|clip_id| sequence_members.contains(clip_id.as_str()))
            .collect::<Vec<_>>();
        if linked_sequence_members.is_empty() {
            continue;
        }
        let mut common_delta_us = None;
        for clip_id in &linked_sequence_members {
            let old_start_us = previous_starts
                .get(clip_id.as_str())
                .copied()
                .ok_or("Un groupe lié référence un clip absent de la composition.")?;
            let new_start_us = planned_starts
                .get(clip_id.as_str())
                .copied()
                .ok_or("Un groupe lié référence un clip absent de la nouvelle séquence.")?;
            let delta_us = new_start_us.saturating_sub(old_start_us);
            if common_delta_us.is_some_and(|common| common != delta_us) {
                return Err(
                    "La réorganisation séparerait des clips qui doivent se déplacer ensemble."
                        .into(),
                );
            }
            common_delta_us = Some(delta_us);
        }
        let common_delta_us = common_delta_us.unwrap_or_default();
        for clip_id in group
            .iter()
            .filter(|clip_id| !sequence_members.contains(clip_id.as_str()))
        {
            let (old_start_us, duration_us, track_id) = candidate
                .clip_timing_on_track(clip_id)
                .ok_or("Un élément lié à la séquence n’existe plus.")?;
            let next_start_us = previous_starts
                .get(clip_id)
                .copied()
                .unwrap_or(old_start_us)
                .saturating_add(common_delta_us);
            if next_start_us != old_start_us && candidate.track_is_locked(track_id) {
                return Err("Un calque lié à la séquence est verrouillé.".into());
            }
            if next_start_us < 0
                || next_start_us.saturating_add(duration_us) > MAX_COMPOSITION_DURATION_US
            {
                return Err(
                    "Le déplacement d’un élément lié sortirait des limites de la composition."
                        .into(),
                );
            }
            planned_starts.insert(clip_id.clone(), next_start_us);
        }
    }

    let changed_clip_ids = planned_starts
        .iter()
        .filter_map(|(clip_id, next_start_us)| {
            previous_starts
                .get(clip_id)
                .is_some_and(|previous_start_us| previous_start_us != next_start_us)
                .then_some(clip_id.clone())
        })
        .collect::<HashSet<_>>();
    candidate.sequences[sequence_index].clip_ids = next_members;
    for (clip_id, start_us) in &planned_starts {
        set_clip_start_us(candidate, clip_id, *start_us)?;
    }

    if !changed_clip_ids.is_empty() {
        for passage in &mut candidate.text_audio.passages {
            let changed_passage_clip_ids = passage
                .linked_clip_ids
                .iter()
                .chain(passage.source_clip_ids.iter())
                .filter(|clip_id| changed_clip_ids.contains(*clip_id))
                .cloned()
                .collect::<Vec<_>>();
            if changed_passage_clip_ids.is_empty() {
                continue;
            }
            passage.timeline_outdated = true;
            passage.review_state = super::PassageReviewState::NeedsReview;
            for clip_id in changed_passage_clip_ids {
                if !passage.timeline_changed_clip_ids.contains(&clip_id) {
                    passage.timeline_changed_clip_ids.push(clip_id);
                }
            }
        }
    }
    Ok(())
}


include!("timeline_edit/operations_part2.rs");
#[cfg(test)]
mod tests;

#[cfg(test)]
#[path = "timeline_edit_lot2_tests.rs"]
mod lot2_tests;

#[cfg(test)]
#[path = "timeline_edit_lot3_tests.rs"]
mod lot3_tests;
