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
pub(crate) enum SequenceEdit {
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
    pub(crate) fn ripple_would_disrupt_audio_treatment(&self, ranges: &[(i64, i64)]) -> bool {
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
    pub(crate) fn apply_sequence_edit(&mut self, edit: &SequenceEdit) -> Result<(), String> {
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

    pub fn create_sequence(&mut self, sequence_id: &str, name: &str) -> Result<(), String> {
        self.apply_sequence_edit(&SequenceEdit::Create {
            sequence_id: sequence_id.to_owned(),
            name: name.to_owned(),
        })
    }

    pub fn add_clip_to_sequence(&mut self, sequence_id: &str, clip_id: &str) -> Result<(), String> {
        self.apply_sequence_edit(&SequenceEdit::AddClip {
            sequence_id: sequence_id.to_owned(),
            clip_id: clip_id.to_owned(),
        })
    }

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

    /// Reorders one narrative member and optionally places it on another track
    /// as a single validated composition change.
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

    /// Moves a narrative member to a time and track while keeping the whole
    /// sequence contiguous. The member's requested start is translated back
    /// into the sequence's anchor before validation.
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
        if let TimelineEdit::DeleteWithTrackRipple { clip_id, track_id } = edit {
            if !self
                .clip_timing_on_track(clip_id)
                .is_some_and(|(_, _, clip_track_id)| clip_track_id == track_id)
            {
                return Err("Le clip sélectionné n’appartient pas à la piste principale.".into());
            }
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
                    .find(|sequence| sequence.clip_ids.iter().any(|member| member == clip_id))
                    .is_some();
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
            } => Some(duplicate_clip(
                &mut candidate,
                clip_id,
                new_clip_id.as_deref(),
                *start_us,
                track_id.as_deref(),
            )?),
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
        if start_us < 0 || start_us > MAX_COMPOSITION_DURATION_US {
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
                candidate.video_clips.push(VideoClip {
                    clip_id: clip_id.clone(),
                    asset_id: asset.asset_id,
                    track_id: track_id.to_owned(),
                    start_us,
                    source_in_us,
                    duration_us,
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

fn reflow_sequence_after_clip_edit(
    original: &Composition,
    candidate: &mut Composition,
    clip_id: &str,
) -> Result<(), String> {
    let Some(sequence_index) = candidate
        .sequences
        .iter()
        .position(|sequence| sequence.clip_ids.iter().any(|member| member == clip_id))
    else {
        return Ok(());
    };
    let members = candidate.sequences[sequence_index].clip_ids.clone();
    let anchor_start_us = members
        .first()
        .and_then(|member| candidate.clip_timing_on_track(member))
        .map(|(start_us, _, _)| start_us)
        .ok_or("La séquence est vide et ne peut pas être recalculée.")?;
    reflow_sequence(
        original,
        candidate,
        sequence_index,
        members,
        anchor_start_us,
    )
}

fn linked_clip_group_is_sequence_attached(composition: &Composition, clip_id: &str) -> bool {
    composition.linked_clip_group(clip_id).is_some_and(|group| {
        group.iter().any(|member| {
            composition
                .sequences
                .iter()
                .any(|sequence| sequence.clip_ids.iter().any(|clip| clip == member))
        })
    })
}

fn set_clip_start_us(
    composition: &mut Composition,
    clip_id: &str,
    start_us: i64,
) -> Result<(), String> {
    if let Some(clip) = composition
        .video_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        clip.start_us = start_us;
        return Ok(());
    }
    if let Some(clip) = composition
        .image_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        clip.start_us = start_us;
        return Ok(());
    }
    if let Some(clip) = composition
        .text_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        clip.start_us = start_us;
        return Ok(());
    }
    if let Some(clip) = composition
        .graphic_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        clip.start_us = start_us;
        return Ok(());
    }
    if let Some(clip) = composition
        .quiz_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        clip.start_us = start_us;
        return Ok(());
    }
    if let Some(clip) = composition
        .audio_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        clip.start_us = start_us;
        return Ok(());
    }
    Err("Le clip à déplacer est absent de la composition.".into())
}

fn clip_timeline_signature(
    composition: &Composition,
    clip_id: &str,
) -> Option<(i64, i64, Option<i64>, Option<u64>)> {
    composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
        .map(|clip| {
            (
                clip.start_us,
                clip.start_us.saturating_add(clip.duration_us),
                Some(clip.source_in_us),
                Some(composition.video_playback_rate(clip_id).to_bits()),
            )
        })
        .or_else(|| {
            composition
                .image_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .map(|clip| {
                    (
                        clip.start_us,
                        clip.start_us.saturating_add(clip.duration_us),
                        None,
                        None,
                    )
                })
        })
        .or_else(|| {
            composition
                .audio_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .map(|clip| {
                    (
                        clip.start_us,
                        clip.start_us.saturating_add(clip.duration_us),
                        Some(clip.source_in_us),
                        None,
                    )
                })
        })
        .or_else(|| {
            composition
                .text_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .map(|clip| {
                    (
                        clip.start_us,
                        clip.start_us.saturating_add(clip.duration_us),
                        None,
                        None,
                    )
                })
        })
        .or_else(|| {
            composition
                .quiz_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .map(|clip| {
                    (
                        clip.start_us,
                        clip.start_us.saturating_add(clip.duration_us),
                        None,
                        None,
                    )
                })
        })
        .or_else(|| {
            composition
                .graphic_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .map(|clip| {
                    (
                        clip.start_us,
                        clip.start_us.saturating_add(clip.duration_us),
                        None,
                        None,
                    )
                })
        })
}

pub(super) fn mark_text_audio_passages_for_timeline_changes(
    composition: &mut Composition,
    changed_clip_ids: &HashSet<String>,
) {
    if changed_clip_ids.is_empty() {
        return;
    }
    for passage in &mut composition.text_audio.passages {
        let changed_for_passage = passage
            .linked_clip_ids
            .iter()
            .chain(passage.source_clip_ids.iter())
            .filter(|clip_id| changed_clip_ids.contains(*clip_id))
            .cloned()
            .collect::<Vec<_>>();
        if changed_for_passage.is_empty() {
            continue;
        }
        passage.timeline_outdated = true;
        passage.review_state = super::PassageReviewState::NeedsReview;
        for clip_id in changed_for_passage {
            if !passage.timeline_changed_clip_ids.contains(&clip_id) {
                passage.timeline_changed_clip_ids.push(clip_id);
            }
        }
    }
}

fn prune_video_playback_rates(composition: &mut Composition) {
    let clip_ids = composition
        .video_clips
        .iter()
        .map(|clip| clip.clip_id.clone())
        .collect::<std::collections::HashSet<_>>();
    composition
        .video_playback_rates
        .retain(|clip_id, _| clip_ids.contains(clip_id));
    composition
        .video_fit_modes
        .retain(|clip_id, _| clip_ids.contains(clip_id));
    composition
        .source_audio_muted_clip_ids
        .retain(|clip_id| clip_ids.contains(clip_id));
    composition
        .clip_visual_variations
        .retain(|clip_id, _| clip_ids.contains(clip_id));
    let visual_clip_ids = composition
        .video_clips
        .iter()
        .map(|clip| clip.clip_id.clone())
        .chain(
            composition
                .image_clips
                .iter()
                .map(|clip| clip.clip_id.clone()),
        )
        .chain(
            composition
                .quiz_clips
                .iter()
                .map(|clip| clip.clip_id.clone()),
        )
        .collect::<std::collections::HashSet<_>>();
    composition
        .visual_fit_modes
        .retain(|clip_id, _| visual_clip_ids.contains(clip_id));
    composition
        .canvas_background_modes
        .retain(|clip_id, _| visual_clip_ids.contains(clip_id));
    composition
        .canvas_background_colors
        .retain(|clip_id, _| visual_clip_ids.contains(clip_id));
    let mut all_visual_clip_ids = visual_clip_ids;
    all_visual_clip_ids.extend(
        composition
            .text_clips
            .iter()
            .map(|clip| clip.clip_id.clone()),
    );
    all_visual_clip_ids.extend(
        composition
            .graphic_clips
            .iter()
            .map(|clip| clip.clip_id.clone()),
    );
    composition
        .clip_effects
        .retain(|clip_id, _| all_visual_clip_ids.contains(clip_id));
    composition
        .clip_blend_modes
        .retain(|clip_id, _| all_visual_clip_ids.contains(clip_id));
    composition
        .clip_masks
        .retain(|clip_id, _| all_visual_clip_ids.contains(clip_id));
    for group in &mut composition.transform_groups {
        group
            .member_clip_ids
            .retain(|member_id| all_visual_clip_ids.contains(member_id));
    }
    let dropped_groups = composition
        .transform_groups
        .iter()
        .filter(|group| group.member_clip_ids.is_empty())
        .map(|group| group.group_id.clone())
        .collect::<Vec<_>>();
    composition
        .transform_groups
        .retain(|group| !group.member_clip_ids.is_empty());
    if !dropped_groups.is_empty() {
        composition
            .keyframes
            .retain(|key| !dropped_groups.contains(&key.clip_id));
    }
    let disabled_ids = composition
        .disabled_clip_ids
        .iter()
        .cloned()
        .collect::<Vec<_>>();
    for clip_id in disabled_ids {
        if !composition.clip_exists(&clip_id) {
            composition.disabled_clip_ids.remove(&clip_id);
        }
    }
}

/// Places the embedded audio of a video occurrence on an audio track and silences its source.
/// The new clip keeps the timeline slot of the rush; an audio clip has no playback rate, so a
/// sped-up rush can only yield the sound that fits that slot.
fn extract_video_audio(
    composition: &mut Composition,
    video_clip_id: &str,
    audio_clip_id: &str,
    target_track_id: &str,
) -> Result<(), String> {
    if composition.clip_exists(audio_clip_id) {
        return Err("L’identifiant du clip audio extrait est déjà utilisé.".into());
    }
    if composition.track_index(target_track_id).is_none() {
        return Err("La piste audio de destination n’existe pas.".into());
    }
    let video_clip = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == video_clip_id)
        .ok_or("Seul un clip vidéo permet d’extraire le son.")?
        .clone();
    let source_asset = composition
        .asset(&video_clip.asset_id)
        .ok_or("Le média du clip vidéo est absent de la composition.")?
        .clone();

    let audio_asset = match composition
        .assets
        .iter()
        .find(|asset| {
            asset.kind == CompositionAssetKind::Audio
                && asset.path == source_asset.path
                && asset.sha256.eq_ignore_ascii_case(&source_asset.sha256)
        })
        .cloned()
    {
        Some(asset) => asset,
        None => {
            let asset = CompositionAsset {
                asset_id: uuid::Uuid::new_v4().to_string(),
                kind: CompositionAssetKind::Audio,
                name: format!("{} (son extrait)", source_asset.name),
                path: source_asset.path.clone(),
                sha256: source_asset.sha256.clone(),
                duration_us: source_asset.duration_us,
                width: 0,
                height: 0,
                fps_num: 0,
                fps_den: 0,
                waveform_path: None,
            };
            composition.assets.push(asset.clone());
            asset
        }
    };

    let available_us = audio_asset
        .duration_us
        .saturating_sub(video_clip.source_in_us)
        .max(0);
    let duration_us = video_clip.duration_us.min(available_us);
    if duration_us <= 0 {
        return Err("Ce fichier ne fournit pas de son exploitable à la position du rush.".into());
    }

    composition.audio_clips.push(AudioClip {
        clip_id: audio_clip_id.to_owned(),
        asset_id: audio_asset.asset_id,
        track_id: target_track_id.to_owned(),
        kind: AudioClipKind::Effect,
        start_us: video_clip.start_us,
        source_in_us: video_clip.source_in_us,
        duration_us,
        gain: 1.0,
        fade_in_us: 0,
        fade_out_us: 0,
        narration_text: String::new(),
        voiceover_generation: None,
    });
    composition
        .source_audio_muted_clip_ids
        .insert(video_clip_id.to_owned());
    Ok(())
}

/// Rebinds one clip to another media asset without touching the clips that still use the old one.
fn replace_clip_asset(
    composition: &mut Composition,
    clip_id: &str,
    new_asset_id: &str,
) -> Result<(), String> {
    let new_asset = composition
        .asset(new_asset_id)
        .ok_or("Le média de remplacement est absent de la composition.")?
        .clone();
    let max_source_in_us = new_asset.duration_us.saturating_sub(1).max(0);

    if let Some(index) = composition
        .video_clips
        .iter()
        .position(|clip| clip.clip_id == clip_id)
    {
        if new_asset.kind != CompositionAssetKind::Video {
            return Err("Un clip vidéo doit être remplacé par un fichier vidéo.".into());
        }
        let playback_rate = composition.video_playback_rate(clip_id);
        let clip = &mut composition.video_clips[index];
        clip.asset_id = new_asset.asset_id.clone();
        clip.source_in_us = clip.source_in_us.clamp(0, max_source_in_us);
        // A rush reads `duration × rate` source seconds, so how much of the slot the
        // replacement still covers depends on the speed the user set on that clip.
        let remaining_source_us = new_asset
            .duration_us
            .saturating_sub(clip.source_in_us)
            .max(0);
        let maximum_timeline_us = (remaining_source_us as f64 / playback_rate).floor() as i64;
        clip.duration_us = clip.duration_us.min(maximum_timeline_us.max(1));
        return Ok(());
    }

    if let Some(index) = composition
        .image_clips
        .iter()
        .position(|clip| clip.clip_id == clip_id)
    {
        if new_asset.kind != CompositionAssetKind::Image {
            return Err("Une image doit être remplacée par un fichier image.".into());
        }
        let clip = &mut composition.image_clips[index];
        clip.asset_id = new_asset.asset_id.clone();
        return Ok(());
    }

    if let Some(index) = composition
        .audio_clips
        .iter()
        .position(|clip| clip.clip_id == clip_id)
    {
        if new_asset.kind != CompositionAssetKind::Audio {
            return Err("Un clip audio doit être remplacé par un fichier audio.".into());
        }
        let clip = &mut composition.audio_clips[index];
        clip.asset_id = new_asset.asset_id.clone();
        clip.source_in_us = clip.source_in_us.clamp(0, max_source_in_us);
        clip.duration_us = clip.duration_us.min(
            new_asset
                .duration_us
                .saturating_sub(clip.source_in_us)
                .max(1),
        );
        clip.fade_in_us = clip.fade_in_us.min(clip.duration_us);
        clip.fade_out_us = clip.fade_out_us.min(clip.duration_us);
        // The generation provenance describes the previous file, not the replacement.
        clip.voiceover_generation = None;
        return Ok(());
    }

    Err("Ce type de clip ne possède pas de fichier média remplaçable.".into())
}

fn add_clip_effect(
    composition: &mut Composition,
    clip_id: &str,
    effect_id: &str,
    kind: CompositionClipEffectKind,
    intensity: f32,
) -> Result<(), String> {
    if !is_visual_clip(composition, clip_id) {
        return Err("Les effets visuels doivent cibler un clip visuel.".into());
    }
    if effect_id.trim().is_empty() {
        return Err("Un identifiant d’effet est obligatoire.".into());
    }
    if !intensity.is_finite() || !(0.0..=1.0).contains(&intensity) {
        return Err("L’intensité d’un effet doit être comprise entre 0 et 100 %.".into());
    }
    let effects = composition
        .clip_effects
        .entry(clip_id.to_owned())
        .or_default();
    if effects.len() >= 16 {
        return Err("Un clip ne peut pas contenir plus de 16 effets.".into());
    }
    if effects.iter().any(|effect| effect.effect_id == effect_id) {
        return Err("Un effet porte déjà cet identifiant sur le clip.".into());
    }
    if effects.iter().any(|effect| effect.kind == kind) {
        return Err("Ce type d’effet est déjà appliqué à ce clip.".into());
    }
    effects.push(CompositionClipEffect {
        effect_id: effect_id.to_owned(),
        kind,
        intensity,
        enabled: true,
    });
    Ok(())
}

fn is_visual_clip(composition: &Composition, clip_id: &str) -> bool {
    composition
        .video_clips
        .iter()
        .any(|clip| clip.clip_id == clip_id)
        || composition
            .image_clips
            .iter()
            .any(|clip| clip.clip_id == clip_id)
        || composition
            .text_clips
            .iter()
            .any(|clip| clip.clip_id == clip_id)
        || composition
            .graphic_clips
            .iter()
            .any(|clip| clip.clip_id == clip_id)
        || composition
            .quiz_clips
            .iter()
            .any(|clip| clip.clip_id == clip_id)
}

fn set_clip_blend_mode(
    composition: &mut Composition,
    clip_id: &str,
    blend_mode: CompositionBlendMode,
) -> Result<(), String> {
    if !is_visual_clip(composition, clip_id) {
        return Err("Le mode de fusion doit cibler un clip visuel.".into());
    }
    if blend_mode == CompositionBlendMode::Normal {
        composition.clip_blend_modes.remove(clip_id);
    } else {
        composition
            .clip_blend_modes
            .insert(clip_id.to_owned(), blend_mode);
    }
    Ok(())
}

fn set_clip_mask(
    composition: &mut Composition,
    clip_id: &str,
    mask: Option<CompositionClipMask>,
) -> Result<(), String> {
    if !is_visual_clip(composition, clip_id) {
        return Err("Le masque doit cibler un clip visuel.".into());
    }
    if let Some(mask) = mask {
        mask.validate()?;
        composition.clip_masks.insert(clip_id.to_owned(), mask);
    } else {
        composition.clip_masks.remove(clip_id);
    }
    Ok(())
}

fn create_transform_group(
    composition: &mut Composition,
    group_id: &str,
    name: &str,
    member_clip_ids: &[String],
) -> Result<(), String> {
    if group_id.trim().is_empty()
        || composition.clip_exists(group_id)
        || composition
            .transform_groups
            .iter()
            .any(|group| group.group_id == group_id)
    {
        return Err("Le groupe de transformation doit avoir un identifiant unique.".into());
    }
    if member_clip_ids.is_empty() {
        return Err("Un groupe de transformation doit inclure au moins un clip.".into());
    }
    let mut seen = HashSet::with_capacity(member_clip_ids.len());
    for member_id in member_clip_ids {
        if !seen.insert(member_id.as_str()) {
            return Err("Un clip est listé en double dans le groupe de transformation.".into());
        }
        if !is_visual_clip(composition, member_id) {
            return Err("Chaque membre d’un groupe de transformation doit être un clip visuel.".into());
        }
        if composition
            .transform_groups
            .iter()
            .any(|group| group.member_clip_ids.iter().any(|id| id == member_id))
        {
            return Err("Un clip appartient déjà à un groupe de transformation.".into());
        }
    }
    composition.transform_groups.push(ClipTransformGroup {
        group_id: group_id.to_owned(),
        name: name.trim().to_owned(),
        member_clip_ids: member_clip_ids.to_vec(),
    });
    Ok(())
}

fn delete_transform_group(composition: &mut Composition, group_id: &str) -> Result<(), String> {
    let before = composition.transform_groups.len();
    composition
        .transform_groups
        .retain(|group| group.group_id != group_id);
    if composition.transform_groups.len() == before {
        return Err("Le groupe de transformation à supprimer est introuvable.".into());
    }
    composition.keyframes.retain(|key| key.clip_id != group_id);
    Ok(())
}

fn copy_visual_layer_attributes(composition: &mut Composition, source_id: &str, target_id: &str) {
    if let Some(effects) = composition.clip_effects.get(source_id).cloned() {
        composition
            .clip_effects
            .insert(target_id.to_owned(), effects);
    }
    if let Some(blend_mode) = composition.clip_blend_modes.get(source_id).copied() {
        composition
            .clip_blend_modes
            .insert(target_id.to_owned(), blend_mode);
    }
    if let Some(mask) = composition.clip_masks.get(source_id).cloned() {
        composition.clip_masks.insert(target_id.to_owned(), mask);
    }
}

fn remove_visual_layer_attributes(composition: &mut Composition, clip_id: &str) {
    composition.clip_effects.remove(clip_id);
    composition.clip_blend_modes.remove(clip_id);
    composition.clip_masks.remove(clip_id);
    for group in &mut composition.transform_groups {
        group.member_clip_ids.retain(|id| id != clip_id);
    }
    let removed_groups = composition
        .transform_groups
        .iter()
        .filter(|group| group.member_clip_ids.is_empty())
        .map(|group| group.group_id.clone())
        .collect::<Vec<_>>();
    composition
        .transform_groups
        .retain(|group| !group.member_clip_ids.is_empty());
    if !removed_groups.is_empty() {
        composition
            .keyframes
            .retain(|key| !removed_groups.contains(&key.clip_id));
    }
}

fn add_track(composition: &mut Composition, track_id: &str, name: &str) -> Result<(), String> {
    if track_id.trim().is_empty() || composition.track_index(track_id).is_some() {
        return Err("Le nouveau calque doit avoir un identifiant stable et unique.".into());
    }
    if name.trim().is_empty() || name.trim().chars().count() > 80 {
        return Err("Le nom d’un calque doit contenir de 1 à 80 caractères.".into());
    }
    if composition.tracks.len() >= MAX_COMPOSITION_TRACKS {
        return Err(format!(
            "La composition ne peut pas contenir plus de {MAX_COMPOSITION_TRACKS} calques."
        ));
    }
    composition.tracks.push(super::CompositionTrack {
        track_id: track_id.to_owned(),
        name: name.to_owned(),
        locked: false,
        visible: true,
        muted: false,
    });
    Ok(())
}

fn rename_track(composition: &mut Composition, track_id: &str, name: &str) -> Result<(), String> {
    if name.trim().is_empty() || name.trim().chars().count() > 80 {
        return Err("Le nom d’un calque doit contenir de 1 à 80 caractères.".into());
    }
    let track = composition
        .tracks
        .iter_mut()
        .find(|track| track.track_id == track_id)
        .ok_or("Le calque à renommer n’existe pas.")?;
    track.name = name.to_owned();
    Ok(())
}

fn set_track_state(
    composition: &mut Composition,
    track_id: &str,
    locked: bool,
    visible: bool,
    muted: bool,
) -> Result<(), String> {
    let track = composition
        .tracks
        .iter_mut()
        .find(|track| track.track_id == track_id)
        .ok_or("La piste à modifier n’existe pas.")?;
    track.locked = locked;
    track.visible = visible;
    track.muted = muted;
    Ok(())
}

fn ensure_clip_track_unlocked(composition: &Composition, clip_id: &str) -> Result<(), String> {
    let members = if let Some(group) = composition
        .transform_groups
        .iter()
        .find(|group| group.group_id == clip_id)
    {
        group
            .member_clip_ids
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
    } else {
        composition
            .linked_clip_group(clip_id)
            .map(|group| group.iter().map(String::as_str).collect::<Vec<_>>())
            .unwrap_or_else(|| vec![clip_id])
    };
    for member_id in members {
        let track_id = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == member_id)
            .map(|clip| clip.track_id.as_str())
            .or_else(|| {
                composition
                    .image_clips
                    .iter()
                    .find(|clip| clip.clip_id == member_id)
                    .map(|clip| clip.track_id.as_str())
            })
            .or_else(|| {
                composition
                    .text_clips
                    .iter()
                    .find(|clip| clip.clip_id == member_id)
                    .map(|clip| clip.track_id.as_str())
            })
            .or_else(|| {
                composition
                    .graphic_clips
                    .iter()
                    .find(|clip| clip.clip_id == member_id)
                    .map(|clip| clip.track_id.as_str())
            })
            .or_else(|| {
                composition
                    .quiz_clips
                    .iter()
                    .find(|clip| clip.clip_id == member_id)
                    .map(|clip| clip.track_id.as_str())
            })
            .or_else(|| {
                composition
                    .audio_clips
                    .iter()
                    .find(|clip| clip.clip_id == member_id)
                    .map(|clip| clip.track_id.as_str())
            })
            .ok_or("Le clip à modifier n’existe plus dans le montage.")?;
        if let Some(track) = composition
            .tracks
            .iter()
            .find(|track| track.track_id == track_id && track.locked)
        {
            return Err(format!("La piste « {} » est verrouillée.", track.name));
        }
    }
    Ok(())
}

fn move_track(composition: &mut Composition, track_id: &str, index: usize) -> Result<(), String> {
    if index >= composition.tracks.len() {
        return Err("La nouvelle position du calque est hors limites.".into());
    }
    let current = composition
        .track_index(track_id)
        .ok_or("Le calque à déplacer n’existe pas.")?;
    let track = composition.tracks.remove(current);
    composition.tracks.insert(index, track);
    Ok(())
}

fn delete_track(composition: &mut Composition, track_id: &str) -> Result<(), String> {
    if composition.tracks.len() <= 1 {
        return Err("Une composition doit garder au moins un calque.".into());
    }
    let index = composition
        .track_index(track_id)
        .ok_or("Le calque à supprimer n’existe pas.")?;
    if composition.tracks[index].locked {
        return Err("Déverrouille la piste avant de la supprimer.".into());
    }
    composition.remove_image_sequencers_for_track(track_id)?;
    if composition.text_audio.passage_source_track_id.as_deref() == Some(track_id) {
        composition.text_audio.passage_source_track_id = None;
    }
    let mut deleted_clip_ids = Vec::new();
    for clip in &composition.video_clips {
        if clip.track_id == track_id {
            deleted_clip_ids.push(clip.clip_id.clone());
        }
    }
    for clip in &composition.image_clips {
        if clip.track_id == track_id {
            deleted_clip_ids.push(clip.clip_id.clone());
        }
    }
    for clip in &composition.audio_clips {
        if clip.track_id == track_id {
            deleted_clip_ids.push(clip.clip_id.clone());
        }
    }
    for clip in &composition.text_clips {
        if clip.track_id == track_id {
            deleted_clip_ids.push(clip.clip_id.clone());
        }
    }
    for clip in &composition.graphic_clips {
        if clip.track_id == track_id {
            deleted_clip_ids.push(clip.clip_id.clone());
        }
    }
    for clip in &composition.quiz_clips {
        if clip.track_id == track_id {
            deleted_clip_ids.push(clip.clip_id.clone());
        }
    }

    composition
        .video_clips
        .retain(|clip| clip.track_id != track_id);
    composition
        .image_clips
        .retain(|clip| clip.track_id != track_id);
    composition
        .audio_clips
        .retain(|clip| clip.track_id != track_id);
    composition
        .text_clips
        .retain(|clip| clip.track_id != track_id);
    composition
        .graphic_clips
        .retain(|clip| clip.track_id != track_id);
    composition
        .quiz_clips
        .retain(|clip| clip.track_id != track_id);

    for id in &deleted_clip_ids {
        composition.video_playback_rates.remove(id);
        remove_visual_layer_attributes(composition, id);
        composition.source_audio_muted_clip_ids.remove(id);
        composition.disabled_clip_ids.remove(id);
        composition.teaser_recipes.remove(id);
        composition
            .linked_clip_groups
            .retain(|group| !group.contains(id));
    }
    composition
        .keyframes
        .retain(|key| !deleted_clip_ids.contains(&key.clip_id));

    composition.prune_text_audio_for_deleted_clips(&deleted_clip_ids);

    composition.tracks.remove(index);
    Ok(())
}

fn set_clip_track(
    composition: &mut Composition,
    clip_id: &str,
    track_id: &str,
) -> Result<(), String> {
    if composition.track_index(track_id).is_none() {
        return Err("Le calque de destination n’existe pas.".into());
    }
    if let Some(clip) = composition
        .video_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        clip.track_id = track_id.to_owned();
    } else if let Some(clip) = composition
        .image_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        clip.track_id = track_id.to_owned();
    } else if let Some((start_us, duration_us)) = composition
        .text_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
        .map(|clip| (clip.start_us, clip.duration_us))
    {
        let (resolved_track_id, resolved_start_us) =
            resolve_text_clip_lane(composition, Some(clip_id), track_id, start_us, duration_us);
        if let Some(clip) = composition
            .text_clips
            .iter_mut()
            .find(|clip| clip.clip_id == clip_id)
        {
            clip.track_id = resolved_track_id;
            clip.start_us = resolved_start_us;
        }
    } else if let Some(clip) = composition
        .graphic_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        clip.track_id = track_id.to_owned();
    } else if let Some(clip) = composition
        .quiz_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        clip.track_id = track_id.to_owned();
    } else if let Some(clip) = composition
        .audio_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        clip.track_id = track_id.to_owned();
    } else {
        return Err("Le clip à déplacer n’existe pas.".into());
    }
    Ok(())
}

fn set_keyframe(
    composition: &mut Composition,
    clip_id: &str,
    property: AnimationProperty,
    frame: u32,
    value: f64,
    interpolation: KeyframeInterpolation,
) -> Result<String, String> {
    let target_exists = composition.clip_exists(clip_id)
        || composition
            .transform_groups
            .iter()
            .any(|group| group.group_id == clip_id);
    if !target_exists {
        return Err("Le clip ciblé par l’image clé n’existe pas.".into());
    }
    if let Some(existing) = composition
        .keyframes
        .iter_mut()
        .find(|key| key.clip_id == clip_id && key.property == property && key.frame == frame)
    {
        existing.value = value;
        existing.interpolation = interpolation;
        return Ok(existing.keyframe_id.clone());
    }
    let keyframe_id = uuid::Uuid::new_v4().to_string();
    composition.keyframes.push(CompositionKeyframe {
        keyframe_id: keyframe_id.clone(),
        clip_id: clip_id.to_owned(),
        property,
        frame,
        value,
        interpolation,
    });
    Ok(keyframe_id)
}

fn remove_keyframe(
    composition: &mut Composition,
    clip_id: &str,
    property: AnimationProperty,
    frame: u32,
) -> Result<(), String> {
    let before = composition.keyframes.len();
    composition
        .keyframes
        .retain(|key| !(key.clip_id == clip_id && key.property == property && key.frame == frame));
    if composition.keyframes.len() == before {
        return Err(
            "Aucune image clé ne correspond à ce clip, cette propriété et cette image.".into(),
        );
    }
    Ok(())
}

fn split_clip(composition: &mut Composition, clip_id: &str, at_us: i64) -> Result<String, String> {
    if composition
        .quiz_clips
        .iter()
        .any(|clip| clip.clip_id == clip_id)
    {
        return Err(
            "Un clip Quiz est atomique; éclate-le en calques natifs avant de le couper.".into(),
        );
    }
    if let Some(index) = composition
        .video_clips
        .iter()
        .position(|clip| clip.clip_id == clip_id)
    {
        let first = composition.video_clips[index].clone();
        let source_audio_muted = composition.source_audio_is_muted(clip_id);
        let offset = at_us.saturating_sub(first.start_us);
        if offset <= 0 || offset >= first.duration_us {
            return Err("Le point de coupe doit se trouver à l’intérieur du clip.".into());
        }
        let mut second = first.clone();
        second.clip_id = uuid::Uuid::new_v4().to_string();
        second.start_us = at_us;
        let playback_rate = composition.video_playback_rate(clip_id);
        second.source_in_us = first
            .source_in_us
            .saturating_add(scale_video_time_us(offset, playback_rate));
        second.duration_us = first.duration_us - offset;
        split_keyframes(composition, clip_id, &second.clip_id, offset);
        composition.video_clips[index].duration_us = offset;
        composition.video_clips.push(second.clone());
        copy_visual_framing(composition, clip_id, &second.clip_id);
        if playback_rate != 1.0 {
            composition
                .video_playback_rates
                .insert(second.clip_id.clone(), playback_rate);
        }
        if source_audio_muted {
            composition
                .source_audio_muted_clip_ids
                .insert(second.clip_id.clone());
        }
        copy_visual_layer_attributes(composition, clip_id, &second.clip_id);
        composition.attach_split_clip_to_linked_group(clip_id, &second.clip_id);
        return Ok(second.clip_id);
    }

    if let Some(index) = composition
        .image_clips
        .iter()
        .position(|clip| clip.clip_id == clip_id)
    {
        let first = composition.image_clips[index].clone();
        let offset = at_us.saturating_sub(first.start_us);
        if offset <= 0 || offset >= first.duration_us {
            return Err("Le point de coupe doit se trouver à l’intérieur du clip.".into());
        }
        let mut second = first.clone();
        second.clip_id = uuid::Uuid::new_v4().to_string();
        second.start_us = at_us;
        second.duration_us = first.duration_us - offset;
        second.design_frame_id = None;
        second.auto_timing = false;
        split_keyframes(composition, clip_id, &second.clip_id, offset);
        composition.image_clips[index].duration_us = offset;
        composition.image_clips.push(second.clone());
        copy_visual_framing(composition, clip_id, &second.clip_id);
        copy_visual_layer_attributes(composition, clip_id, &second.clip_id);
        composition.attach_split_clip_to_linked_group(clip_id, &second.clip_id);
        return Ok(second.clip_id);
    }

    if let Some(index) = composition
        .audio_clips
        .iter()
        .position(|clip| clip.clip_id == clip_id)
    {
        let first = composition.audio_clips[index].clone();
        let offset = at_us.saturating_sub(first.start_us);
        if offset <= 0 || offset >= first.duration_us {
            return Err("Le point de coupe doit se trouver à l’intérieur du clip.".into());
        }
        let mut second = first.clone();
        second.clip_id = uuid::Uuid::new_v4().to_string();
        second.start_us = at_us;
        second.source_in_us = first.source_in_us.saturating_add(offset);
        second.duration_us = first.duration_us - offset;
        second.fade_in_us = 0;
        second.fade_out_us = second.fade_out_us.min(second.duration_us);
        split_keyframes(composition, clip_id, &second.clip_id, offset);
        let first = &mut composition.audio_clips[index];
        first.duration_us = offset;
        first.fade_in_us = first.fade_in_us.min(offset);
        first.fade_out_us = 0;
        composition.audio_clips.push(second.clone());
        composition.attach_split_clip_to_linked_group(clip_id, &second.clip_id);
        return Ok(second.clip_id);
    }

    if let Some(index) = composition
        .text_clips
        .iter()
        .position(|clip| clip.clip_id == clip_id)
    {
        let first = composition.text_clips[index].clone();
        let offset = at_us.saturating_sub(first.start_us);
        if offset <= 0 || offset >= first.duration_us {
            return Err("Le point de coupe doit se trouver à l’intérieur du clip.".into());
        }
        let mut second = first.clone();
        second.clip_id = uuid::Uuid::new_v4().to_string();
        second.start_us = at_us;
        second.duration_us = first.duration_us - offset;
        split_keyframes(composition, clip_id, &second.clip_id, offset);
        composition.text_clips[index].duration_us = offset;
        composition.text_clips.push(second.clone());
        composition.attach_split_clip_to_linked_group(clip_id, &second.clip_id);
        return Ok(second.clip_id);
    }

    if let Some(index) = composition
        .graphic_clips
        .iter()
        .position(|clip| clip.clip_id == clip_id)
    {
        let first = composition.graphic_clips[index].clone();
        let offset = at_us.saturating_sub(first.start_us);
        if offset <= 0 || offset >= first.duration_us {
            return Err("Le point de coupe doit se trouver à l’intérieur du clip.".into());
        }
        let mut second = first.clone();
        second.clip_id = uuid::Uuid::new_v4().to_string();
        second.start_us = at_us;
        second.duration_us = first.duration_us - offset;
        split_keyframes(composition, clip_id, &second.clip_id, offset);
        composition.graphic_clips[index].duration_us = offset;
        composition.graphic_clips.push(second.clone());
        composition.attach_split_clip_to_linked_group(clip_id, &second.clip_id);
        return Ok(second.clip_id);
    }

    Err("Le clip à couper est absent de cette composition.".into())
}

fn copy_visual_framing(composition: &mut Composition, source_id: &str, target_id: &str) {
    let fit_mode = composition.media_fit_mode(source_id);
    let background_mode = composition.canvas_background_mode(source_id);
    let background_color = composition.canvas_background_color(source_id).to_owned();
    if let Some(variations) = composition.clip_visual_variations.get(source_id).copied() {
        composition
            .clip_visual_variations
            .insert(target_id.to_owned(), variations);
    }
    if fit_mode != MediaFitMode::Contain {
        let _ = composition.set_media_fit_mode(target_id, fit_mode);
    }
    if background_mode != CanvasBackgroundMode::None {
        let _ = composition.set_canvas_background_mode(target_id, background_mode);
        if background_mode == CanvasBackgroundMode::SolidColor {
            let _ = composition.set_canvas_background_color(target_id, &background_color);
        }
    }
}

fn set_video_playback_rate(
    composition: &mut Composition,
    clip_id: &str,
    playback_rate: f64,
) -> Result<(), String> {
    validate_video_playback_rate(playback_rate)?;
    let clip_index = composition
        .video_clips
        .iter()
        .position(|clip| clip.clip_id == clip_id)
        .ok_or(
            "La vitesse de lecture ne s’applique qu’à un clip vidéo présent dans la composition.",
        )?;
    let previous_rate = composition
        .video_playback_rates
        .get(clip_id)
        .copied()
        .unwrap_or(1.0);
    let source_duration_us = scale_video_time_us(
        composition.video_clips[clip_index].duration_us,
        previous_rate,
    );
    let next_duration_us = (source_duration_us as f64 / playback_rate).round() as i64;
    if next_duration_us < 1
        || composition.video_clips[clip_index]
            .start_us
            .saturating_add(next_duration_us)
            > MAX_COMPOSITION_DURATION_US
    {
        return Err("La nouvelle vitesse produit une durée de clip hors limites.".into());
    }
    composition.video_clips[clip_index].duration_us = next_duration_us;
    if playback_rate == 1.0 {
        composition.video_playback_rates.remove(clip_id);
    } else {
        composition
            .video_playback_rates
            .insert(clip_id.to_owned(), playback_rate);
    }
    Ok(())
}

fn trim_media_clip(
    composition: &mut Composition,
    clip_id: &str,
    source_in_us: i64,
    duration_us: i64,
) -> Result<(), String> {
    if let Some(clip) = composition
        .video_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        clip.source_in_us = source_in_us;
        clip.duration_us = duration_us;
        prune_keyframes_for_clip(composition, clip_id);
        return Ok(());
    }
    if let Some(clip) = composition
        .image_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        let _ = source_in_us;
        clip.duration_us = duration_us;
        prune_keyframes_for_clip(composition, clip_id);
        return Ok(());
    }
    if let Some(clip) = composition
        .graphic_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        let _ = source_in_us;
        clip.duration_us = duration_us;
        prune_keyframes_for_clip(composition, clip_id);
        return Ok(());
    }
    if let Some(clip) = composition
        .audio_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        clip.source_in_us = source_in_us;
        clip.duration_us = duration_us;
        clip.fade_in_us = clip.fade_in_us.min(duration_us.max(0));
        clip.fade_out_us = clip.fade_out_us.min(duration_us.max(0));
        prune_keyframes_for_clip(composition, clip_id);
        return Ok(());
    }
    if composition
        .text_clips
        .iter()
        .any(|clip| clip.clip_id == clip_id)
    {
        return Err("Trim et keep_range ne s’appliquent qu’aux clips audio ou vidéo.".into());
    }
    Err("Le clip à ajuster est absent de cette composition.".into())
}

fn set_media_bounds(
    composition: &mut Composition,
    clip_id: &str,
    start_us: i64,
    source_in_us: i64,
    duration_us: i64,
) -> Result<(), String> {
    if let Some(clip) = composition
        .video_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        clip.start_us = start_us;
        clip.source_in_us = source_in_us;
        clip.duration_us = duration_us;
        prune_keyframes_for_clip(composition, clip_id);
        return Ok(());
    }
    if let Some(clip) = composition
        .image_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        let _ = source_in_us;
        clip.start_us = start_us;
        clip.duration_us = duration_us;
        prune_keyframes_for_clip(composition, clip_id);
        return Ok(());
    }
    if let Some(clip) = composition
        .graphic_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        let _ = source_in_us;
        clip.start_us = start_us;
        clip.duration_us = duration_us;
        prune_keyframes_for_clip(composition, clip_id);
        return Ok(());
    }
    if let Some(clip) = composition
        .audio_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        clip.start_us = start_us;
        clip.source_in_us = source_in_us;
        clip.duration_us = duration_us;
        clip.fade_in_us = clip.fade_in_us.min(duration_us.max(0));
        clip.fade_out_us = clip.fade_out_us.min(duration_us.max(0));
        prune_keyframes_for_clip(composition, clip_id);
        return Ok(());
    }
    if composition
        .text_clips
        .iter()
        .any(|clip| clip.clip_id == clip_id)
    {
        return Err("set_bounds ne s’applique qu’aux clips audio ou vidéo.".into());
    }
    Err("Le clip à modifier est absent de cette composition.".into())
}

fn move_clip(composition: &mut Composition, clip_id: &str, start_us: i64) -> Result<(), String> {
    if let Some(clip) = composition
        .video_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        clip.start_us = start_us;
        return Ok(());
    }
    if let Some(clip) = composition
        .image_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        clip.start_us = start_us;
        return Ok(());
    }
    if let Some(clip) = composition
        .audio_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        clip.start_us = start_us;
        return Ok(());
    }
    if let Some((duration_us, track_id)) = composition
        .text_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
        .map(|clip| (clip.duration_us, clip.track_id.clone()))
    {
        if start_us >= 0 && start_us.saturating_add(duration_us) <= MAX_COMPOSITION_DURATION_US {
            let (resolved_track_id, resolved_start_us) = resolve_text_clip_lane(
                composition,
                Some(clip_id),
                &track_id,
                start_us,
                duration_us,
            );
            if let Some(clip) = composition
                .text_clips
                .iter_mut()
                .find(|clip| clip.clip_id == clip_id)
            {
                clip.track_id = resolved_track_id;
                clip.start_us = resolved_start_us;
            }
        } else if let Some(clip) = composition
            .text_clips
            .iter_mut()
            .find(|clip| clip.clip_id == clip_id)
        {
            clip.start_us = start_us;
        }
        return Ok(());
    }
    if let Some(clip) = composition
        .graphic_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        clip.start_us = start_us;
        return Ok(());
    }
    if let Some(clip) = composition
        .quiz_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        clip.start_us = start_us;
        return Ok(());
    }
    Err("Le clip à déplacer est absent de cette composition.".into())
}

#[derive(Default)]
struct KeyframeRipplePlan {
    splits: Vec<(String, String, i64, i64)>,
    rebases: Vec<(String, i64)>,
}

fn remove_ranges_with_ripple(
    composition: &mut Composition,
    clip_id: &str,
    ranges: &[(i64, i64)],
) -> Result<(), String> {
    if ranges.is_empty() {
        return Err("Aucune pause n’a été sélectionnée pour la coupe.".into());
    }
    if ranges.len() > MAX_RIPPLE_REMOVAL_RANGES {
        return Err(format!(
            "La coupe dépasse la limite de {MAX_RIPPLE_REMOVAL_RANGES} plages par opération."
        ));
    }
    if !composition
        .audio_clips
        .iter()
        .any(|clip| clip.clip_id == clip_id)
        && !composition
            .video_clips
            .iter()
            .any(|clip| clip.clip_id == clip_id)
    {
        return Err("La coupe automatique ne s’applique qu’aux clips audio ou vidéo.".into());
    }
    let (clip_start_us, clip_duration_us, _) = composition
        .clip_timing_on_track(clip_id)
        .ok_or("Le clip analysé n’existe plus dans cette composition.")?;
    let clip_end_us = clip_start_us.saturating_add(clip_duration_us);
    let mut sorted = ranges.to_vec();
    sorted.sort_by_key(|range| range.0);
    let mut normalized: Vec<(i64, i64)> = Vec::with_capacity(sorted.len());
    for (start_us, end_us) in sorted {
        if start_us < clip_start_us || end_us > clip_end_us || start_us >= end_us {
            return Err("Une plage de silence ne correspond plus aux bornes du clip.".into());
        }
        if let Some(previous) = normalized.last_mut()
            && start_us <= previous.1
        {
            previous.1 = previous.1.max(end_us);
        } else {
            normalized.push((start_us, end_us));
        }
    }

    if composition.ripple_would_disrupt_audio_treatment(&normalized) {
        return Err(
            "Le ripple toucherait un clip audio avec ancrage, enveloppe ou ducking. Désactive ou dissocie ce traitement avant la coupe pour préserver son minutage.".into(),
        );
    }

    for (start_us, end_us) in &normalized {
        for sequence in &composition.sequences {
            let span = sequence
                .clip_ids
                .iter()
                .filter_map(|member| composition.clip_timing_on_track(member))
                .fold(None, |span: Option<(i64, i64)>, (start, duration, _)| {
                    let end = start.saturating_add(duration);
                    Some(span.map_or((start, end), |(min_start, max_end)| {
                        (min_start.min(start), max_end.max(end))
                    }))
                });
            if span.is_some_and(|(sequence_start, sequence_end)| {
                *start_us < sequence_end && *end_us > sequence_start
            }) {
                return Err(
                    "Une plage traverse une séquence narrative; le ripple de cette coupe n’est pas pris en charge. Ajuste d’abord la séquence dans Montage vidéo.".into(),
                );
            }
        }

        if composition.tracks.iter().any(|track| {
            composition.track_is_locked(&track.track_id)
                && track_has_clip_ending_after(composition, &track.track_id, *start_us)
        }) {
            return Err(
                "Une piste verrouillée serait déplacée par le ripple. Déverrouille-la avant d’appliquer les coupes.".into(),
            );
        }
    }

    for (start_us, end_us) in normalized.iter().rev() {
        let (current_start_us, current_duration_us, _) = composition
            .clip_timing_on_track(clip_id)
            .ok_or("Le clip analysé a été entièrement retiré par les coupes.")?;
        let current_end_us = current_start_us.saturating_add(current_duration_us);
        if *start_us < current_start_us || *end_us > current_end_us {
            return Err("Les plages de coupe ne suivent plus le clip analysé.".into());
        }
        if *end_us < current_end_us {
            split_clip(composition, clip_id, *end_us)?;
        }
        let removed_clip_id = if *start_us > current_start_us {
            split_clip(composition, clip_id, *start_us)?
        } else {
            clip_id.to_owned()
        };
        delete_clip(composition, &removed_clip_id, true)?;
    }
    Ok(())
}

fn track_has_clip_ending_after(composition: &Composition, track_id: &str, time_us: i64) -> bool {
    composition.video_clips.iter().any(|clip| {
        clip.track_id == track_id && clip.start_us.saturating_add(clip.duration_us) > time_us
    }) || composition.image_clips.iter().any(|clip| {
        clip.track_id == track_id && clip.start_us.saturating_add(clip.duration_us) > time_us
    }) || composition.audio_clips.iter().any(|clip| {
        clip.track_id == track_id && clip.start_us.saturating_add(clip.duration_us) > time_us
    }) || composition.text_clips.iter().any(|clip| {
        clip.track_id == track_id && clip.start_us.saturating_add(clip.duration_us) > time_us
    }) || composition.quiz_clips.iter().any(|clip| {
        clip.track_id == track_id && clip.start_us.saturating_add(clip.duration_us) > time_us
    }) || composition.graphic_clips.iter().any(|clip| {
        clip.track_id == track_id && clip.start_us.saturating_add(clip.duration_us) > time_us
    })
}

fn delete_clip(composition: &mut Composition, clip_id: &str, ripple: bool) -> Result<(), String> {
    delete_clip_with_scope(composition, clip_id, ripple, None)
}

fn delete_clip_with_scope(
    composition: &mut Composition,
    clip_id: &str,
    ripple: bool,
    ripple_track_id: Option<&str>,
) -> Result<(), String> {
    let (start_us, duration_us) = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
        .map(|clip| (clip.start_us, clip.duration_us))
        .or_else(|| {
            composition
                .image_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .map(|clip| (clip.start_us, clip.duration_us))
        })
        .or_else(|| {
            composition
                .audio_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .map(|clip| (clip.start_us, clip.duration_us))
        })
        .or_else(|| {
            composition
                .text_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .map(|clip| (clip.start_us, clip.duration_us))
        })
        .or_else(|| {
            composition
                .quiz_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .map(|clip| (clip.start_us, clip.duration_us))
        })
        .or_else(|| {
            composition
                .graphic_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .map(|clip| (clip.start_us, clip.duration_us))
        })
        .ok_or("Le clip à supprimer est absent de cette composition.")?;
    let end_us = start_us.saturating_add(duration_us);
    composition.source_audio_muted_clip_ids.remove(clip_id);
    composition.disabled_clip_ids.remove(clip_id);

    if ripple {
        let mut keyframe_plan = KeyframeRipplePlan::default();
        ripple_delete_video(
            &mut composition.video_clips,
            &mut composition.video_playback_rates,
            &mut composition.video_fit_modes,
            &mut composition.source_audio_muted_clip_ids,
            clip_id,
            start_us,
            end_us,
            &mut keyframe_plan,
            ripple_track_id,
        );
        ripple_delete_image(
            &mut composition.image_clips,
            clip_id,
            start_us,
            end_us,
            &mut keyframe_plan,
            ripple_track_id,
        );
        ripple_delete_audio(
            &mut composition.audio_clips,
            clip_id,
            start_us,
            end_us,
            &mut keyframe_plan,
            ripple_track_id,
        );
        ripple_delete_text(
            &mut composition.text_clips,
            clip_id,
            start_us,
            end_us,
            &mut keyframe_plan,
            ripple_track_id,
        );
        ripple_delete_quiz(
            &mut composition.quiz_clips,
            clip_id,
            start_us,
            end_us,
            ripple_track_id,
        );
        ripple_delete_graphic(
            &mut composition.graphic_clips,
            clip_id,
            start_us,
            end_us,
            &mut keyframe_plan,
            ripple_track_id,
        );
        for (original_id, suffix_id, _, _) in &keyframe_plan.splits {
            composition.attach_split_clip_to_linked_group(original_id, suffix_id);
            copy_visual_framing(composition, original_id, suffix_id);
            copy_visual_layer_attributes(composition, original_id, suffix_id);
            if composition.disabled_clip_ids.contains(original_id) {
                composition.disabled_clip_ids.insert(suffix_id.clone());
            }
        }
        for (clip_id, offset_us) in keyframe_plan.rebases {
            super::animation::rebase_keyframes_for_clip(composition, &clip_id, offset_us);
        }
        for (clip_id, suffix_id, split_offset_us, removed_prefix_us) in keyframe_plan.splits {
            split_keyframes(composition, &clip_id, &suffix_id, split_offset_us);
            super::animation::rebase_keyframes_for_clip(composition, &suffix_id, removed_prefix_us);
        }
        prune_video_playback_rates(composition);
        remove_visual_layer_attributes(composition, clip_id);
        prune_keyframes_for_existing_clips(composition, clip_id);
        composition.teaser_recipes.remove(clip_id);
        composition.prune_text_audio_for_deleted_clips(&[clip_id.to_string()]);
        return Ok(());
    }

    composition
        .video_clips
        .retain(|clip| clip.clip_id != clip_id);
    composition
        .image_clips
        .retain(|clip| clip.clip_id != clip_id);
    composition
        .audio_clips
        .retain(|clip| clip.clip_id != clip_id);
    composition
        .text_clips
        .retain(|clip| clip.clip_id != clip_id);
    composition
        .quiz_clips
        .retain(|clip| clip.clip_id != clip_id);
    composition
        .graphic_clips
        .retain(|clip| clip.clip_id != clip_id);
    composition.video_playback_rates.remove(clip_id);
    prune_video_playback_rates(composition);
    remove_visual_layer_attributes(composition, clip_id);
    composition.keyframes.retain(|key| key.clip_id != clip_id);
    composition.teaser_recipes.remove(clip_id);
    composition.prune_text_audio_for_deleted_clips(&[clip_id.to_string()]);

    Ok(())
}

fn prune_keyframes_for_existing_clips(composition: &mut Composition, deleted_clip_id: &str) {
    let clip_ids = composition
        .video_clips
        .iter()
        .map(|clip| clip.clip_id.clone())
        .chain(
            composition
                .image_clips
                .iter()
                .map(|clip| clip.clip_id.clone()),
        )
        .chain(
            composition
                .text_clips
                .iter()
                .map(|clip| clip.clip_id.clone()),
        )
        .chain(
            composition
                .quiz_clips
                .iter()
                .map(|clip| clip.clip_id.clone()),
        )
        .chain(
            composition
                .audio_clips
                .iter()
                .map(|clip| clip.clip_id.clone()),
        )
        .chain(
            composition
                .graphic_clips
                .iter()
                .map(|clip| clip.clip_id.clone()),
        )
        .chain(
            composition
                .transform_groups
                .iter()
                .map(|group| group.group_id.clone()),
        )
        .collect::<std::collections::HashSet<_>>();
    composition
        .keyframes
        .retain(|key| key.clip_id != deleted_clip_id && clip_ids.contains(&key.clip_id));
    for clip_id in clip_ids {
        prune_keyframes_for_clip(composition, &clip_id);
    }
}

fn ripple_delete_video(
    clips: &mut Vec<VideoClip>,
    playback_rates: &mut BTreeMap<String, f64>,
    fit_modes: &mut BTreeMap<String, MediaFitMode>,
    source_audio_muted_clip_ids: &mut std::collections::BTreeSet<String>,
    deleted_clip_id: &str,
    interval_start_us: i64,
    interval_end_us: i64,
    keyframe_plan: &mut KeyframeRipplePlan,
    ripple_track_id: Option<&str>,
) {
    let original = std::mem::take(clips);
    for clip in original {
        if clip.clip_id == deleted_clip_id {
            source_audio_muted_clip_ids.remove(deleted_clip_id);
            continue;
        }
        if ripple_track_id.is_some_and(|track_id| clip.track_id.as_str() != track_id) {
            clips.push(clip);
            continue;
        }
        let original_id = clip.clip_id.clone();
        let source_audio_muted = source_audio_muted_clip_ids.contains(&original_id);
        let rate = playback_rates.get(&original_id).copied().unwrap_or(1.0);
        let fit_mode = fit_modes.get(&original_id).copied().unwrap_or_default();
        let mut pieces = ripple_video_pieces(
            clip,
            interval_start_us,
            interval_end_us,
            rate,
            keyframe_plan,
        );
        if rate != 1.0 {
            for piece in &pieces {
                if piece.clip_id != original_id {
                    playback_rates.insert(piece.clip_id.clone(), rate);
                }
            }
        }
        if fit_mode != MediaFitMode::Contain {
            for piece in &pieces {
                if piece.clip_id != original_id {
                    fit_modes.insert(piece.clip_id.clone(), fit_mode);
                }
            }
        }
        if source_audio_muted {
            source_audio_muted_clip_ids.remove(&original_id);
            source_audio_muted_clip_ids.extend(pieces.iter().map(|piece| piece.clip_id.clone()));
        }
        clips.append(&mut pieces);
    }
}

fn ripple_video_pieces(
    clip: VideoClip,
    interval_start_us: i64,
    interval_end_us: i64,
    playback_rate: f64,
    keyframe_plan: &mut KeyframeRipplePlan,
) -> Vec<VideoClip> {
    let clip_end_us = clip.start_us.saturating_add(clip.duration_us);
    if clip_end_us <= interval_start_us {
        return vec![clip];
    }
    if clip.start_us >= interval_end_us {
        let mut shifted = clip;
        shifted.start_us = shifted
            .start_us
            .saturating_sub(interval_end_us - interval_start_us);
        return vec![shifted];
    }

    let has_prefix = clip.start_us < interval_start_us;
    let has_suffix = clip_end_us > interval_end_us;
    match (has_prefix, has_suffix) {
        (false, false) => Vec::new(),
        (true, false) => {
            let mut prefix = clip;
            prefix.duration_us = interval_start_us - prefix.start_us;
            vec![prefix]
        }
        (false, true) => {
            keyframe_plan.rebases.push((
                clip.clip_id.clone(),
                interval_end_us.saturating_sub(clip.start_us),
            ));
            let mut suffix = clip;
            suffix.source_in_us = suffix.source_in_us.saturating_add(scale_video_time_us(
                interval_end_us - suffix.start_us,
                playback_rate,
            ));
            suffix.start_us = interval_start_us;
            suffix.duration_us = clip_end_us - interval_end_us;
            vec![suffix]
        }
        (true, true) => {
            let split_offset_us = interval_start_us.saturating_sub(clip.start_us);
            let mut prefix = clip.clone();
            prefix.duration_us = interval_start_us - prefix.start_us;
            let mut suffix = clip;
            let suffix_id = uuid::Uuid::new_v4().to_string();
            suffix.clip_id = suffix_id.clone();
            suffix.source_in_us = suffix.source_in_us.saturating_add(scale_video_time_us(
                interval_end_us - suffix.start_us,
                playback_rate,
            ));
            suffix.start_us = interval_start_us;
            suffix.duration_us = clip_end_us - interval_end_us;
            keyframe_plan.splits.push((
                prefix.clip_id.clone(),
                suffix_id,
                split_offset_us,
                interval_end_us.saturating_sub(interval_start_us),
            ));
            vec![prefix, suffix]
        }
    }
}

fn ripple_delete_image(
    clips: &mut Vec<ImageClip>,
    deleted_clip_id: &str,
    interval_start_us: i64,
    interval_end_us: i64,
    keyframe_plan: &mut KeyframeRipplePlan,
    ripple_track_id: Option<&str>,
) {
    let original = std::mem::take(clips);
    for clip in original {
        if clip.clip_id == deleted_clip_id {
            continue;
        }
        if ripple_track_id.is_some_and(|track_id| clip.track_id.as_str() != track_id) {
            clips.push(clip);
            continue;
        }
        let clip_end_us = clip.start_us.saturating_add(clip.duration_us);
        if clip_end_us <= interval_start_us {
            clips.push(clip);
        } else if clip.start_us >= interval_end_us {
            let mut shifted = clip;
            shifted.start_us = shifted
                .start_us
                .saturating_sub(interval_end_us - interval_start_us);
            clips.push(shifted);
        } else {
            let has_prefix = clip.start_us < interval_start_us;
            let has_suffix = clip_end_us > interval_end_us;
            match (has_prefix, has_suffix) {
                (false, false) => {}
                (true, false) => {
                    let mut prefix = clip;
                    prefix.duration_us = interval_start_us - prefix.start_us;
                    clips.push(prefix);
                }
                (false, true) => {
                    keyframe_plan.rebases.push((
                        clip.clip_id.clone(),
                        interval_end_us.saturating_sub(clip.start_us),
                    ));
                    let mut suffix = clip;
                    suffix.start_us = interval_start_us;
                    suffix.duration_us = clip_end_us - interval_end_us;
                    clips.push(suffix);
                }
                (true, true) => {
                    let split_offset_us = interval_start_us.saturating_sub(clip.start_us);
                    let mut prefix = clip.clone();
                    prefix.duration_us = interval_start_us - prefix.start_us;
                    let mut suffix = clip;
                    let suffix_id = uuid::Uuid::new_v4().to_string();
                    suffix.clip_id = suffix_id.clone();
                    suffix.start_us = interval_start_us;
                    suffix.duration_us = clip_end_us - interval_end_us;
                    keyframe_plan.splits.push((
                        prefix.clip_id.clone(),
                        suffix_id,
                        split_offset_us,
                        interval_end_us.saturating_sub(interval_start_us),
                    ));
                    clips.extend([prefix, suffix]);
                }
            }
        }
    }
}

fn ripple_delete_audio(
    clips: &mut Vec<AudioClip>,
    deleted_clip_id: &str,
    interval_start_us: i64,
    interval_end_us: i64,
    keyframe_plan: &mut KeyframeRipplePlan,
    ripple_track_id: Option<&str>,
) {
    let original = std::mem::take(clips);
    for clip in original {
        if clip.clip_id == deleted_clip_id {
            continue;
        }
        if ripple_track_id.is_some_and(|track_id| clip.track_id.as_str() != track_id) {
            clips.push(clip);
            continue;
        }
        let mut pieces =
            ripple_audio_pieces(clip, interval_start_us, interval_end_us, keyframe_plan);
        clips.append(&mut pieces);
    }
}

fn ripple_audio_pieces(
    clip: AudioClip,
    interval_start_us: i64,
    interval_end_us: i64,
    keyframe_plan: &mut KeyframeRipplePlan,
) -> Vec<AudioClip> {
    let clip_end_us = clip.start_us.saturating_add(clip.duration_us);
    if clip_end_us <= interval_start_us {
        return vec![clip];
    }
    if clip.start_us >= interval_end_us {
        let mut shifted = clip;
        shifted.start_us = shifted
            .start_us
            .saturating_sub(interval_end_us - interval_start_us);
        return vec![shifted];
    }

    let has_prefix = clip.start_us < interval_start_us;
    let has_suffix = clip_end_us > interval_end_us;
    match (has_prefix, has_suffix) {
        (false, false) => Vec::new(),
        (true, false) => {
            let mut prefix = clip;
            prefix.duration_us = interval_start_us - prefix.start_us;
            prefix.fade_out_us = 0;
            clamp_audio_fades(&mut prefix);
            vec![prefix]
        }
        (false, true) => {
            keyframe_plan.rebases.push((
                clip.clip_id.clone(),
                interval_end_us.saturating_sub(clip.start_us),
            ));
            let mut suffix = clip;
            suffix.source_in_us = suffix
                .source_in_us
                .saturating_add(interval_end_us - suffix.start_us);
            suffix.start_us = interval_start_us;
            suffix.duration_us = clip_end_us - interval_end_us;
            suffix.fade_in_us = 0;
            clamp_audio_fades(&mut suffix);
            vec![suffix]
        }
        (true, true) => {
            let split_offset_us = interval_start_us.saturating_sub(clip.start_us);
            let mut prefix = clip.clone();
            prefix.duration_us = interval_start_us - prefix.start_us;
            prefix.fade_out_us = 0;
            clamp_audio_fades(&mut prefix);

            let mut suffix = clip;
            let suffix_id = uuid::Uuid::new_v4().to_string();
            suffix.clip_id = suffix_id.clone();
            suffix.source_in_us = suffix
                .source_in_us
                .saturating_add(interval_end_us - suffix.start_us);
            suffix.start_us = interval_start_us;
            suffix.duration_us = clip_end_us - interval_end_us;
            suffix.fade_in_us = 0;
            clamp_audio_fades(&mut suffix);
            keyframe_plan.splits.push((
                prefix.clip_id.clone(),
                suffix_id,
                split_offset_us,
                interval_end_us.saturating_sub(interval_start_us),
            ));
            vec![prefix, suffix]
        }
    }
}

fn ripple_delete_text(
    clips: &mut Vec<TextClip>,
    deleted_clip_id: &str,
    interval_start_us: i64,
    interval_end_us: i64,
    keyframe_plan: &mut KeyframeRipplePlan,
    ripple_track_id: Option<&str>,
) {
    let original = std::mem::take(clips);
    for clip in original {
        if clip.clip_id == deleted_clip_id {
            continue;
        }
        if ripple_track_id.is_some_and(|track_id| clip.track_id.as_str() != track_id) {
            clips.push(clip);
            continue;
        }
        let mut pieces =
            ripple_text_pieces(clip, interval_start_us, interval_end_us, keyframe_plan);
        clips.append(&mut pieces);
    }
}

fn ripple_delete_quiz(
    clips: &mut Vec<super::composition::QuizClip>,
    deleted_clip_id: &str,
    interval_start_us: i64,
    interval_end_us: i64,
    ripple_track_id: Option<&str>,
) {
    let removed_duration_us = interval_end_us.saturating_sub(interval_start_us);
    if removed_duration_us <= 0 {
        return;
    }
    let original = std::mem::take(clips);
    for mut clip in original {
        if clip.clip_id == deleted_clip_id {
            continue;
        }
        if ripple_track_id.is_some_and(|track_id| clip.track_id.as_str() != track_id) {
            clips.push(clip);
            continue;
        }
        let clip_end_us = clip.start_us.saturating_add(clip.duration_us);
        if clip_end_us <= interval_start_us {
            clips.push(clip);
        } else if clip.start_us >= interval_end_us {
            clip.start_us = clip.start_us.saturating_sub(removed_duration_us);
            clips.push(clip);
        } else {
            let prefix_us = interval_start_us.saturating_sub(clip.start_us).max(0);
            let suffix_us = clip_end_us.saturating_sub(interval_end_us).max(0);
            let remaining_us = prefix_us.saturating_add(suffix_us);
            let seconds = ((remaining_us + 500_000) / 1_000_000) as u32;
            if !(crate::quiz_video::MIN_DURATION_SECONDS..=crate::quiz_video::MAX_DURATION_SECONDS)
                .contains(&seconds)
            {
                continue;
            }
            if prefix_us == 0 {
                clip.start_us = interval_start_us;
            }
            clip.set_duration_seconds(seconds);
            clips.push(clip);
        }
    }
}

fn ripple_text_pieces(
    clip: TextClip,
    interval_start_us: i64,
    interval_end_us: i64,
    keyframe_plan: &mut KeyframeRipplePlan,
) -> Vec<TextClip> {
    let clip_end_us = clip.start_us.saturating_add(clip.duration_us);
    if clip_end_us <= interval_start_us {
        return vec![clip];
    }
    if clip.start_us >= interval_end_us {
        let mut shifted = clip;
        shifted.start_us = shifted
            .start_us
            .saturating_sub(interval_end_us - interval_start_us);
        return vec![shifted];
    }

    let has_prefix = clip.start_us < interval_start_us;
    let has_suffix = clip_end_us > interval_end_us;
    match (has_prefix, has_suffix) {
        (false, false) => Vec::new(),
        (true, false) => {
            let mut prefix = clip;
            prefix.duration_us = interval_start_us - prefix.start_us;
            vec![prefix]
        }
        (false, true) => {
            keyframe_plan.rebases.push((
                clip.clip_id.clone(),
                interval_end_us.saturating_sub(clip.start_us),
            ));
            let mut suffix = clip;
            suffix.start_us = interval_start_us;
            suffix.duration_us = clip_end_us - interval_end_us;
            vec![suffix]
        }
        (true, true) => {
            let split_offset_us = interval_start_us.saturating_sub(clip.start_us);
            let mut prefix = clip.clone();
            prefix.duration_us = interval_start_us - prefix.start_us;
            let mut suffix = clip;
            let suffix_id = uuid::Uuid::new_v4().to_string();
            suffix.clip_id = suffix_id.clone();
            suffix.start_us = interval_start_us;
            suffix.duration_us = clip_end_us - interval_end_us;
            keyframe_plan.splits.push((
                prefix.clip_id.clone(),
                suffix_id,
                split_offset_us,
                interval_end_us.saturating_sub(interval_start_us),
            ));
            vec![prefix, suffix]
        }
    }
}

fn ripple_delete_graphic(
    clips: &mut Vec<GraphicClip>,
    deleted_clip_id: &str,
    interval_start_us: i64,
    interval_end_us: i64,
    keyframe_plan: &mut KeyframeRipplePlan,
    ripple_track_id: Option<&str>,
) {
    let original = std::mem::take(clips);
    for clip in original {
        if clip.clip_id == deleted_clip_id {
            continue;
        }
        if ripple_track_id.is_some_and(|track_id| clip.track_id.as_str() != track_id) {
            clips.push(clip);
            continue;
        }
        let mut pieces =
            ripple_graphic_pieces(clip, interval_start_us, interval_end_us, keyframe_plan);
        clips.append(&mut pieces);
    }
}

fn ripple_graphic_pieces(
    clip: GraphicClip,
    interval_start_us: i64,
    interval_end_us: i64,
    keyframe_plan: &mut KeyframeRipplePlan,
) -> Vec<GraphicClip> {
    let clip_end_us = clip.start_us.saturating_add(clip.duration_us);
    if clip_end_us <= interval_start_us {
        return vec![clip];
    }
    if clip.start_us >= interval_end_us {
        let mut shifted = clip;
        shifted.start_us = shifted
            .start_us
            .saturating_sub(interval_end_us - interval_start_us);
        return vec![shifted];
    }

    let has_prefix = clip.start_us < interval_start_us;
    let has_suffix = clip_end_us > interval_end_us;
    match (has_prefix, has_suffix) {
        (false, false) => Vec::new(),
        (true, false) => {
            let mut prefix = clip;
            prefix.duration_us = interval_start_us - prefix.start_us;
            vec![prefix]
        }
        (false, true) => {
            keyframe_plan.rebases.push((
                clip.clip_id.clone(),
                interval_end_us.saturating_sub(clip.start_us),
            ));
            let mut suffix = clip;
            suffix.start_us = interval_start_us;
            suffix.duration_us = clip_end_us - interval_end_us;
            vec![suffix]
        }
        (true, true) => {
            let split_offset_us = interval_start_us.saturating_sub(clip.start_us);
            let mut prefix = clip.clone();
            prefix.duration_us = interval_start_us - prefix.start_us;
            let mut suffix = clip;
            let suffix_id = uuid::Uuid::new_v4().to_string();
            suffix.clip_id = suffix_id.clone();
            suffix.start_us = interval_start_us;
            suffix.duration_us = clip_end_us - interval_end_us;
            keyframe_plan.splits.push((
                prefix.clip_id.clone(),
                suffix_id,
                split_offset_us,
                interval_end_us.saturating_sub(interval_start_us),
            ));
            vec![prefix, suffix]
        }
    }
}

fn clamp_audio_fades(clip: &mut AudioClip) {
    clip.fade_in_us = clip.fade_in_us.clamp(0, clip.duration_us.max(0));
    clip.fade_out_us = clip.fade_out_us.clamp(0, clip.duration_us.max(0));
}

/// Distinguishes a missing field (`None`) from an explicit `null` (`Some(None)`).
fn deserialize_present_nullable<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}

fn ensure_track_available_for_new_clip(
    composition: &Composition,
    track_id: &str,
) -> Result<(), String> {
    if !composition
        .tracks
        .iter()
        .any(|track| track.track_id == track_id)
    {
        return Err("La piste de destination n’existe pas dans cette composition.".into());
    }
    if composition.track_is_locked(track_id) {
        return Err("La piste de destination est verrouillée.".into());
    }
    Ok(())
}

fn resolve_new_clip_id(
    composition: &Composition,
    requested_id: Option<&str>,
) -> Result<String, String> {
    let clip_id = requested_id
        .map(str::to_owned)
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    if clip_id.trim().is_empty() || clip_id.len() > 160 {
        return Err("L’identifiant du nouveau clip est invalide.".into());
    }
    if composition.clip_exists(&clip_id) {
        return Err("L’identifiant du nouveau clip est déjà utilisé.".into());
    }
    Ok(clip_id)
}

#[allow(clippy::too_many_arguments)]
fn add_text_clip(
    composition: &mut Composition,
    requested_clip_id: Option<&str>,
    track_id: &str,
    start_us: i64,
    duration_us: i64,
    text: &str,
    preset: TextPresetKind,
    font_size_px: Option<f32>,
    color_hex: Option<&str>,
    x_percent: Option<f32>,
    y_percent: Option<f32>,
    alignment: Option<TextAlignment>,
    bold: Option<bool>,
    box_style: Option<TextClipBoxStyle>,
) -> Result<String, String> {
    ensure_track_available_for_new_clip(composition, track_id)?;
    if start_us < 0
        || duration_us <= 0
        || start_us.saturating_add(duration_us) > MAX_COMPOSITION_DURATION_US
    {
        return Err("Les bornes de durée du texte sont invalides.".into());
    }
    let clip_id = resolve_new_clip_id(composition, requested_clip_id)?;
    let (resolved_track_id, resolved_start_us) =
        resolve_text_clip_lane(composition, None, track_id, start_us, duration_us);
    let (mut clip, treatment) = build_preset_clip_and_treatment(
        clip_id.clone(),
        resolved_track_id,
        resolved_start_us,
        duration_us,
        preset,
    );
    clip.text = text.to_owned();
    if let Some(font_size_px) = font_size_px {
        clip.font_size_px = font_size_px;
    }
    if let Some(color_hex) = color_hex {
        clip.color_hex = color_hex.to_owned();
    }
    if let Some(x_percent) = x_percent {
        clip.x_percent = x_percent;
    }
    if let Some(y_percent) = y_percent {
        clip.y_percent = y_percent;
    }
    if let Some(alignment) = alignment {
        clip.alignment = alignment;
    }
    if let Some(bold) = bold {
        clip.bold = bold;
    }
    if let Some(mut box_style) = box_style {
        if let Some(code_motion) = box_style.code_motion.as_mut() {
            super::code_motion::normalize_code_motion(code_motion);
        }
        clip.box_style = Some(box_style);
    }
    composition.text_clips.push(clip);
    if let Some(treatment) = treatment {
        composition
            .text_audio
            .treatments
            .retain(|existing| existing.clip_id != clip_id);
        composition.text_audio.treatments.push(treatment);
    }
    Ok(clip_id)
}

fn add_graphic_clip(
    composition: &mut Composition,
    requested_clip_id: Option<&str>,
    track_id: &str,
    start_us: i64,
    duration_us: i64,
    label: &str,
    color_hex: &str,
    x_percent: f32,
    y_percent: f32,
    mut box_style: TextClipBoxStyle,
) -> Result<String, String> {
    ensure_track_available_for_new_clip(composition, track_id)?;
    if start_us < 0
        || duration_us <= 0
        || start_us.saturating_add(duration_us) > MAX_COMPOSITION_DURATION_US
    {
        return Err("Les bornes de durée du calque graphique sont invalides.".into());
    }
    if let Some(code_motion) = box_style.code_motion.as_mut() {
        super::code_motion::normalize_code_motion(code_motion);
    }
    let clip_id = resolve_new_clip_id(composition, requested_clip_id)?;
    composition.graphic_clips.push(GraphicClip {
        clip_id: clip_id.clone(),
        track_id: track_id.to_owned(),
        start_us,
        duration_us,
        label: label.to_owned(),
        color_hex: color_hex.to_owned(),
        x_percent,
        y_percent,
        box_style,
        placeholder_label: None,
    });
    Ok(clip_id)
}

fn update_graphic_clip(
    composition: &mut Composition,
    clip_id: &str,
    label: Option<&str>,
    color_hex: Option<&str>,
    x_percent: Option<f32>,
    y_percent: Option<f32>,
    box_style: Option<TextClipBoxStyle>,
) -> Result<(), String> {
    if label.is_none()
        && color_hex.is_none()
        && x_percent.is_none()
        && y_percent.is_none()
        && box_style.is_none()
    {
        return Err("Au moins un champ du calque graphique doit être fourni.".into());
    }
    let clip = composition
        .graphic_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
        .ok_or("Le calque graphique indiqué n’existe pas dans cette composition.")?;
    if let Some(label) = label {
        clip.label = label.to_owned();
    }
    if let Some(color_hex) = color_hex {
        clip.color_hex = color_hex.to_owned();
    }
    if let Some(x_percent) = x_percent {
        clip.x_percent = x_percent;
    }
    if let Some(y_percent) = y_percent {
        clip.y_percent = y_percent;
    }
    if let Some(mut box_style) = box_style {
        if let Some(code_motion) = box_style.code_motion.as_mut() {
            super::code_motion::normalize_code_motion(code_motion);
        }
        clip.box_style = box_style;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn update_text_clip(
    composition: &mut Composition,
    clip_id: &str,
    text: Option<&str>,
    font_size_px: Option<f32>,
    color_hex: Option<&str>,
    x_percent: Option<f32>,
    y_percent: Option<f32>,
    alignment: Option<TextAlignment>,
    bold: Option<bool>,
    box_style: Option<Option<TextClipBoxStyle>>,
) -> Result<(), String> {
    if text.is_none()
        && font_size_px.is_none()
        && color_hex.is_none()
        && x_percent.is_none()
        && y_percent.is_none()
        && alignment.is_none()
        && bold.is_none()
        && box_style.is_none()
    {
        return Err("Au moins un champ du clip texte doit être fourni.".into());
    }
    if let Some(text) = text
        && text.len() > 20_000
    {
        return Err("Un texte de montage ne peut pas dépasser 20 000 caractères.".into());
    }
    if let Some(font_size_px) = font_size_px
        && (!font_size_px.is_finite() || !(8.0..=512.0).contains(&font_size_px))
    {
        return Err("La taille du texte doit être comprise entre 8 et 512 px.".into());
    }
    for value in [x_percent, y_percent].into_iter().flatten() {
        if !value.is_finite() || !(0.0..=100.0).contains(&value) {
            return Err("La position du texte doit rester dans l’image.".into());
        }
    }
    let clip = composition
        .text_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
        .ok_or("Le clip texte indiqué n’existe pas dans cette composition.")?;
    if let Some(text) = text {
        clip.text = text.to_owned();
    }
    if let Some(font_size_px) = font_size_px {
        clip.font_size_px = font_size_px;
    }
    if let Some(color_hex) = color_hex {
        clip.color_hex = color_hex.to_owned();
    }
    if let Some(x_percent) = x_percent {
        clip.x_percent = x_percent;
    }
    if let Some(y_percent) = y_percent {
        clip.y_percent = y_percent;
    }
    if let Some(alignment) = alignment {
        clip.alignment = alignment;
    }
    if let Some(bold) = bold {
        clip.bold = bold;
    }
    if let Some(mut box_style) = box_style {
        if let Some(ref mut style) = box_style
            && let Some(code_motion) = style.code_motion.as_mut()
        {
            super::code_motion::normalize_code_motion(code_motion);
        }
        clip.box_style = box_style;
    }
    Ok(())
}

fn set_audio_clip(
    composition: &mut Composition,
    clip_id: &str,
    kind: Option<AudioClipKind>,
    gain: Option<f32>,
    fade_in_us: Option<i64>,
    fade_out_us: Option<i64>,
    narration_text: Option<&str>,
) -> Result<(), String> {
    if kind.is_none()
        && gain.is_none()
        && fade_in_us.is_none()
        && fade_out_us.is_none()
        && narration_text.is_none()
    {
        return Err("Au moins un champ du clip audio doit être fourni.".into());
    }
    if let Some(gain) = gain
        && (!gain.is_finite() || !(0.0..=4.0).contains(&gain))
    {
        return Err("Le gain audio doit être compris entre 0 et 4.".into());
    }
    let clip = composition
        .audio_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
        .ok_or("Le clip audio indiqué n’existe pas dans cette composition.")?;
    if let Some(kind) = kind {
        clip.kind = kind;
    }
    if let Some(gain) = gain {
        clip.gain = gain;
    }
    if let Some(fade_in_us) = fade_in_us {
        clip.fade_in_us = fade_in_us;
    }
    if let Some(fade_out_us) = fade_out_us {
        clip.fade_out_us = fade_out_us;
    }
    if let Some(narration_text) = narration_text {
        clip.narration_text = narration_text.to_owned();
    }
    if clip.fade_in_us < 0
        || clip.fade_out_us < 0
        || clip.fade_in_us > clip.duration_us
        || clip.fade_out_us > clip.duration_us
    {
        return Err("La durée des fondus audio dépasse celle du clip.".into());
    }
    Ok(())
}

fn duplicate_clip(
    composition: &mut Composition,
    source_id: &str,
    requested_clip_id: Option<&str>,
    requested_start_us: Option<i64>,
    requested_track_id: Option<&str>,
) -> Result<String, String> {
    let (source_start_us, duration_us, source_track_id) = composition
        .clip_timing_on_track(source_id)
        .ok_or("Le clip à dupliquer n’existe pas dans cette composition.")?;
    let target_track_id = requested_track_id.unwrap_or(source_track_id).to_owned();
    ensure_track_available_for_new_clip(composition, &target_track_id)?;
    let start_us =
        requested_start_us.unwrap_or_else(|| source_start_us.saturating_add(duration_us));
    if start_us < 0 || start_us.saturating_add(duration_us) > MAX_COMPOSITION_DURATION_US {
        return Err("Les bornes de durée du clip dupliqué sont invalides.".into());
    }
    let clip_id = resolve_new_clip_id(composition, requested_clip_id)?;

    let mut duplicated = false;
    if let Some(mut clip) = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == source_id)
        .cloned()
    {
        if let Some(rate) = composition.video_playback_rates.get(source_id).copied() {
            composition
                .video_playback_rates
                .insert(clip_id.clone(), rate);
        }
        if let Some(mode) = composition.video_fit_modes.get(source_id).copied() {
            composition.video_fit_modes.insert(clip_id.clone(), mode);
        }
        if composition.source_audio_muted_clip_ids.contains(source_id) {
            composition
                .source_audio_muted_clip_ids
                .insert(clip_id.clone());
        }
        clip.clip_id = clip_id.clone();
        clip.track_id = target_track_id.clone();
        clip.start_us = start_us;
        composition.video_clips.push(clip);
        duplicated = true;
    }
    let image = composition
        .image_clips
        .iter()
        .find(|clip| clip.clip_id == source_id)
        .cloned();
    if !duplicated && let Some(mut clip) = image {
        clip.clip_id = clip_id.clone();
        clip.track_id = target_track_id.clone();
        clip.start_us = start_us;
        // Une frame de conception ne peut rester liée qu’à un seul clip.
        clip.design_frame_id = None;
        composition.image_clips.push(clip);
        duplicated = true;
    }
    let text = composition
        .text_clips
        .iter()
        .find(|clip| clip.clip_id == source_id)
        .cloned();
    if !duplicated && let Some(mut clip) = text {
        let (resolved_track_id, resolved_start_us) = resolve_text_clip_lane(
            composition,
            None,
            &target_track_id,
            start_us,
            clip.duration_us,
        );
        clip.clip_id = clip_id.clone();
        clip.track_id = resolved_track_id;
        clip.start_us = resolved_start_us;
        let treatment = composition
            .text_audio
            .treatments
            .iter()
            .find(|treatment| treatment.clip_id == source_id)
            .cloned();
        if let Some(mut treatment) = treatment {
            treatment.clip_id = clip_id.clone();
            composition.text_audio.treatments.push(treatment);
        }
        composition.text_clips.push(clip);
        duplicated = true;
    }
    let quiz = composition
        .quiz_clips
        .iter()
        .find(|clip| clip.clip_id == source_id)
        .cloned();
    if !duplicated && let Some(mut clip) = quiz {
        clip.clip_id = clip_id.clone();
        clip.track_id = target_track_id.clone();
        clip.start_us = start_us;
        composition.quiz_clips.push(clip);
        duplicated = true;
    }
    let audio = composition
        .audio_clips
        .iter()
        .find(|clip| clip.clip_id == source_id)
        .cloned();
    if !duplicated && let Some(mut clip) = audio {
        clip.clip_id = clip_id.clone();
        clip.track_id = target_track_id.clone();
        clip.start_us = start_us;
        composition.audio_clips.push(clip);
        duplicated = true;
    }
    let graphic = composition
        .graphic_clips
        .iter()
        .find(|clip| clip.clip_id == source_id)
        .cloned();
    if !duplicated && let Some(mut clip) = graphic {
        clip.clip_id = clip_id.clone();
        clip.track_id = target_track_id.clone();
        clip.start_us = start_us;
        composition.graphic_clips.push(clip);
        duplicated = true;
    }
    if !duplicated {
        return Err(
            "Seuls les clips vidéo, image, texte, graphique, quiz et audio peuvent être dupliqués."
                .into(),
        );
    }

    if let Some(mode) = composition.visual_fit_modes.get(source_id).copied() {
        composition.visual_fit_modes.insert(clip_id.clone(), mode);
    }
    if let Some(mode) = composition.canvas_background_modes.get(source_id).copied() {
        composition
            .canvas_background_modes
            .insert(clip_id.clone(), mode);
    }
    if let Some(color) = composition.canvas_background_colors.get(source_id).cloned() {
        composition
            .canvas_background_colors
            .insert(clip_id.clone(), color);
    }
    copy_visual_layer_attributes(composition, source_id, &clip_id);
    if let Some(variations) = composition.clip_visual_variations.get(source_id).copied() {
        composition
            .clip_visual_variations
            .insert(clip_id.clone(), variations);
    }
    if composition.disabled_clip_ids.contains(source_id) {
        composition.disabled_clip_ids.insert(clip_id.clone());
    }
    let copied_keyframes = composition
        .keyframes
        .iter()
        .filter(|keyframe| keyframe.clip_id == source_id)
        .cloned()
        .collect::<Vec<_>>();
    for mut keyframe in copied_keyframes {
        keyframe.keyframe_id = uuid::Uuid::new_v4().to_string();
        keyframe.clip_id = clip_id.clone();
        composition.keyframes.push(keyframe);
    }
    Ok(clip_id)
}

fn unlink_clip_group(composition: &mut Composition, clip_ids: &[String]) -> Result<(), String> {
    if clip_ids.is_empty() {
        return Err("Sélectionne au moins un clip à séparer.".into());
    }
    let mut seen = HashSet::with_capacity(clip_ids.len());
    for clip_id in clip_ids {
        if !seen.insert(clip_id.as_str()) {
            return Err("La sélection contient plusieurs fois le même clip.".into());
        }
        if !composition.clip_exists(clip_id) {
            return Err("Un des clips sélectionnés n’existe plus dans ce montage.".into());
        }
    }
    let template_instances = composition
        .template_instances
        .iter()
        .filter(|instance| {
            clip_ids.iter().any(|clip_id| {
                instance.master_clip_id == *clip_id
                    || instance.member_clip_ids.iter().any(|id| id == clip_id)
            })
        })
        .cloned()
        .collect::<Vec<_>>();
    let detached = !template_instances.is_empty();
    for instance in &template_instances {
        composition
            .template_instances
            .retain(|entry| entry.instance_id != instance.instance_id);
        for group in &mut composition.linked_clip_groups {
            group.retain(|clip_id| !instance.member_clip_ids.contains(clip_id));
        }
    }
    if detached {
        composition.normalize_linked_clip_groups();
    }
    let unlinked = clip_ids
        .iter()
        .filter(|clip_id| composition.unlink_clip(clip_id))
        .count();
    if !detached && unlinked == 0 {
        return Err("Aucun de ces clips n’appartient à un groupe lié.".into());
    }
    Ok(())
}

pub(super) fn validate_video_sequence(clips: &[VideoClip]) -> Result<(), String> {
    let mut ordered = clips.iter().collect::<Vec<_>>();
    ordered.sort_by(|left, right| {
        left.track_id
            .cmp(&right.track_id)
            .then_with(|| left.start_us.cmp(&right.start_us))
            .then_with(|| left.duration_us.cmp(&right.duration_us))
    });
    if ordered.windows(2).any(|pair| {
        pair[0].track_id == pair[1].track_id
            && pair[1].start_us < pair[0].start_us.saturating_add(pair[0].duration_us)
    }) {
        return Err("Les clips vidéo ne peuvent pas se chevaucher sur une même piste.".into());
    }
    Ok(())
}

fn track_has_non_text_clips(composition: &Composition, track_id: &str) -> bool {
    composition
        .video_clips
        .iter()
        .any(|clip| clip.track_id == track_id)
        || composition
            .image_clips
            .iter()
            .any(|clip| clip.track_id == track_id)
        || composition
            .graphic_clips
            .iter()
            .any(|clip| clip.track_id == track_id)
        || composition
            .quiz_clips
            .iter()
            .any(|clip| clip.track_id == track_id)
        || composition
            .audio_clips
            .iter()
            .any(|clip| clip.track_id == track_id)
        || composition
            .image_sequencers
            .iter()
            .any(|instance| instance.track_id == track_id)
}

pub(crate) fn track_text_range_is_free(
    composition: &Composition,
    track_id: &str,
    exclude_clip_id: Option<&str>,
    start_us: i64,
    duration_us: i64,
) -> bool {
    let end_us = start_us.saturating_add(duration_us);
    !composition.text_clips.iter().any(|clip| {
        Some(clip.clip_id.as_str()) != exclude_clip_id
            && clip.track_id == track_id
            && start_us < clip.start_us.saturating_add(clip.duration_us)
            && clip.start_us < end_us
    })
}

/// Resolves a non-overlapping `(track_id, start_us)` for a text clip using
/// NLE auto-lane stacking: keeps `preferred_track_id` when free, otherwise
/// reuses an unlocked compatible text/empty track or creates a new lane
/// immediately above `preferred_track_id` (falling back to the nearest free
/// time slot only if `MAX_COMPOSITION_TRACKS` is reached).
pub(crate) fn resolve_text_clip_lane(
    composition: &mut Composition,
    exclude_clip_id: Option<&str>,
    preferred_track_id: &str,
    requested_start_us: i64,
    duration_us: i64,
) -> (String, i64) {
    let maximum_start = MAX_COMPOSITION_DURATION_US.saturating_sub(duration_us.max(1));
    let requested_start_us = requested_start_us.clamp(0, maximum_start);

    if composition.track_index(preferred_track_id).is_some()
        && !composition.track_is_locked(preferred_track_id)
        && track_text_range_is_free(
            composition,
            preferred_track_id,
            exclude_clip_id,
            requested_start_us,
            duration_us,
        )
    {
        return (preferred_track_id.to_owned(), requested_start_us);
    }

    if let Some(existing_track_id) = composition.tracks.iter().find_map(|track| {
        (track.track_id != preferred_track_id
            && !track.locked
            && !track_has_non_text_clips(composition, &track.track_id)
            && track_text_range_is_free(
                composition,
                &track.track_id,
                exclude_clip_id,
                requested_start_us,
                duration_us,
            ))
        .then(|| track.track_id.clone())
    }) {
        return (existing_track_id, requested_start_us);
    }

    let preferred_index = composition.track_index(preferred_track_id).unwrap_or(0);
    if let Some(new_track_id) = composition.add_track() {
        if let Some(new_index) = composition.track_index(&new_track_id) {
            let insert_at = preferred_index.min(new_index);
            if insert_at < new_index {
                let track = composition.tracks.remove(new_index);
                composition.tracks.insert(insert_at, track);
            }
        }
        return (new_track_id, requested_start_us);
    }

    let blockers = composition
        .text_clips
        .iter()
        .filter(|clip| {
            clip.track_id == preferred_track_id && Some(clip.clip_id.as_str()) != exclude_clip_id
        })
        .map(|clip| {
            (
                clip.start_us,
                clip.start_us.saturating_add(clip.duration_us),
            )
        })
        .collect::<Vec<_>>();
    let snapped_start_us =
        nearest_unblocked_range_start(&blockers, requested_start_us, duration_us)
            .unwrap_or(requested_start_us);
    (preferred_track_id.to_owned(), snapped_start_us)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::image_sequencer::{
        ImageSequencerInstance, SequencerPacingMode, SequencerSlot,
    };
    use crate::editing_studio::{
        AnimationProperty, AudioAnchor, AudioAnchorKind, AudioClipKind, AudioTreatment,
        CompositionAsset, CompositionAssetKind, CompositionKeyframe, CompositionTrack,
        KeyframeInterpolation, PassageReviewState, TextAlignment, TextAudioEdit, TextPassage,
        TimingSource, frame_to_us,
    };

    fn sample_composition() -> Composition {
        let mut composition = Composition::blank("project-a", "Timeline de test");
        composition.assets = vec![
            CompositionAsset {
                asset_id: "video-asset".into(),
                kind: CompositionAssetKind::Video,
                name: "source.mp4".into(),
                path: "source.mp4".into(),
                sha256: "0".repeat(64),
                duration_us: 20_000_000,
                width: 1920,
                height: 1080,
                fps_num: 30,
                fps_den: 1,
                waveform_path: None,
            },
            CompositionAsset {
                asset_id: "audio-asset".into(),
                kind: CompositionAssetKind::Audio,
                name: "voice.wav".into(),
                path: "voice.wav".into(),
                sha256: "1".repeat(64),
                duration_us: 20_000_000,
                width: 0,
                height: 0,
                fps_num: 0,
                fps_den: 1,
                waveform_path: None,
            },
        ];
        composition.video_clips.push(VideoClip {
            clip_id: "video-a".into(),
            asset_id: "video-asset".into(),
            track_id: "track-1".into(),
            start_us: 2_000_000,
            source_in_us: 5_000_000,
            duration_us: 4_000_000,
        });
        composition.audio_clips.push(AudioClip {
            clip_id: "audio-a".into(),
            asset_id: "audio-asset".into(),
            track_id: "track-1".into(),
            kind: AudioClipKind::Voiceover,
            start_us: 7_000_000,
            source_in_us: 1_000_000,
            duration_us: 2_000_000,
            gain: 1.0,
            fade_in_us: 250_000,
            fade_out_us: 250_000,
            narration_text: String::new(),
            voiceover_generation: None,
        });
        composition.text_clips.push(TextClip {
            clip_id: "text-a".into(),
            track_id: "track-1".into(),
            start_us: 9_000_000,
            duration_us: 1_000_000,
            text: "Titre".into(),
            font_size_px: 48.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: crate::editing_studio::TextAlignment::Center,
            bold: false,
            box_style: None,
        });
        composition
    }

    fn video_ab_composition(duration_a_us: i64, duration_b_us: i64) -> Composition {
        let mut composition = sample_composition();
        // These tests exercise path availability only; the assembly never decodes media.
        let fixture_media_path = std::env::current_exe()
            .expect("le binaire de test est accessible")
            .to_string_lossy()
            .into_owned();
        let source_in_a_us = composition.video_clips[0].source_in_us;
        let source_duration_a_us =
            source_in_a_us.saturating_add(scale_video_time_us(duration_a_us, 1.5));
        composition
            .assets
            .iter_mut()
            .find(|asset| asset.asset_id == "video-asset")
            .unwrap()
            .path = fixture_media_path.clone();
        composition
            .assets
            .iter_mut()
            .find(|asset| asset.asset_id == "video-asset")
            .unwrap()
            .duration_us = source_duration_a_us.max(20_000_000);
        composition.tracks.extend([
            CompositionTrack {
                track_id: "track-audio".into(),
                name: "Audio indépendant".into(),
                locked: false,
                visible: true,
                muted: false,
            },
            CompositionTrack {
                track_id: "track-text".into(),
                name: "Texte indépendant".into(),
                locked: false,
                visible: true,
                muted: false,
            },
        ]);
        composition.audio_clips[0].track_id = "track-audio".into();
        composition.text_clips[0].track_id = "track-text".into();
        composition.video_clips[0].duration_us = duration_a_us;
        composition.assets.push(CompositionAsset {
            asset_id: "video-asset-b".into(),
            kind: CompositionAssetKind::Video,
            name: "source-b.mp4".into(),
            path: fixture_media_path,
            sha256: "2".repeat(64),
            duration_us: 1_000_000_i64
                .saturating_add(scale_video_time_us(duration_b_us, 0.5))
                .max(20_000_000),
            width: 1920,
            height: 1080,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
        });
        let clip_b_start_us = composition.video_clips[0]
            .start_us
            .saturating_add(duration_a_us);
        composition.video_clips.push(VideoClip {
            clip_id: "video-b".into(),
            asset_id: "video-asset-b".into(),
            track_id: "track-1".into(),
            start_us: clip_b_start_us,
            source_in_us: 1_000_000,
            duration_us: duration_b_us,
        });
        composition
            .video_playback_rates
            .insert("video-a".into(), 1.5);
        composition
            .video_playback_rates
            .insert("video-b".into(), 0.5);
        composition
            .create_sequence("sequence-ab", "Séquence A/B")
            .unwrap();
        composition
            .add_clip_to_sequence("sequence-ab", "video-a")
            .unwrap();
        composition
            .add_clip_to_sequence("sequence-ab", "video-b")
            .unwrap();
        composition.validate().unwrap();
        composition
    }

    fn add_test_sequencer(
        composition: &mut Composition,
        instance_id: &str,
        mode: SequencerPacingMode,
        start_us: i64,
        durations: &[i64],
        asset_id: Option<&str>,
    ) {
        let slots = durations
            .iter()
            .enumerate()
            .map(|(index, duration_us)| {
                SequencerSlot::new(
                    format!("{instance_id}-slot-{index}"),
                    index,
                    asset_id.map(str::to_owned),
                    *duration_us,
                )
            })
            .collect::<Vec<_>>();
        let duration_us = durations.iter().sum();
        let mut instance =
            ImageSequencerInstance::new(instance_id, "track-1", start_us, duration_us, slots);
        instance.pacing_mode = mode;
        composition.add_image_sequencer(instance).unwrap();
    }

    fn add_test_image_asset(composition: &mut Composition) {
        composition.assets.push(CompositionAsset {
            asset_id: "sequencer-image".into(),
            kind: CompositionAssetKind::Image,
            name: "still.png".into(),
            path: "still.png".into(),
            sha256: "3".repeat(64),
            duration_us: 1_000_000,
            width: 1280,
            height: 720,
            fps_num: 0,
            fps_den: 1,
            waveform_path: None,
        });
    }

    #[test]
    fn ripple_edit_with_sequencer_is_rejected_atomically() {
        let mut composition = sample_composition();
        add_test_sequencer(
            &mut composition,
            "sequencer-a",
            SequencerPacingMode::FixedCadence,
            12_000_000,
            &[500_000, 500_000],
            None,
        );
        let before = composition.clone();
        let result = composition.apply_timeline_edit(&TimelineEdit::Delete {
            clip_id: "video-a".into(),
            ripple: true,
        });
        assert!(result.unwrap_err().contains("ripple"));
        assert_eq!(composition, before);
    }

    #[test]
    fn image_sequencer_boundary_moves_only_between_adjacent_slots() {
        let mut composition = sample_composition();
        add_test_image_asset(&mut composition);
        add_test_sequencer(
            &mut composition,
            "sequencer-a",
            SequencerPacingMode::FixedCadence,
            12_000_000,
            &[500_000, 500_000, 500_000],
            Some("sequencer-image"),
        );
        let assets_before = composition.assets.clone();

        composition
            .apply_timeline_edit(&TimelineEdit::MoveImageSequencerBoundary {
                instance_id: "sequencer-a".into(),
                left_slot_id: "sequencer-a-slot-0".into(),
                right_slot_id: "sequencer-a-slot-1".into(),
                boundary_us: 12_700_000,
            })
            .unwrap();

        let instance = &composition.image_sequencers[0];
        assert_eq!(instance.slots[0].duration_us, 700_000);
        assert_eq!(instance.slots[1].duration_us, 300_000);
        assert_eq!(instance.slots[2].duration_us, 500_000);
        assert!(instance.slots[0].manual_timing && instance.slots[1].manual_timing);
        assert_eq!(
            instance
                .slots
                .iter()
                .map(|slot| slot.duration_us)
                .sum::<i64>(),
            1_500_000
        );
        assert_eq!(
            instance
                .slots
                .iter()
                .map(|slot| slot.asset_id.as_deref())
                .collect::<Vec<_>>(),
            [Some("sequencer-image"); 3]
        );
        assert_eq!(composition.assets, assets_before);

        let before_invalid_edit = composition.clone();
        let error = composition
            .apply_timeline_edit(&TimelineEdit::MoveImageSequencerBoundary {
                instance_id: "sequencer-a".into(),
                left_slot_id: "sequencer-a-slot-0".into(),
                right_slot_id: "sequencer-a-slot-2".into(),
                boundary_us: 12_800_000,
            })
            .unwrap_err();
        assert!(error.contains("adjacents"));
        assert_eq!(composition, before_invalid_edit);
    }

    #[test]
    fn image_sequencer_move_transfer_and_delete_preserve_assets() {
        let mut composition = sample_composition();
        add_test_image_asset(&mut composition);
        composition.tracks.push(CompositionTrack {
            track_id: "track-2".into(),
            name: "Images".into(),
            locked: false,
            visible: true,
            muted: false,
        });
        add_test_sequencer(
            &mut composition,
            "sequencer-a",
            SequencerPacingMode::EqualDuration,
            12_000_000,
            &[500_000, 500_000],
            Some("sequencer-image"),
        );
        let assets_before = composition.assets.clone();
        let slots_before = composition.image_sequencers[0].slots.clone();

        composition
            .apply_timeline_edit(&TimelineEdit::Move {
                clip_id: "sequencer-a".into(),
                start_us: 14_000_000,
            })
            .unwrap();
        composition
            .apply_timeline_edit(&TimelineEdit::SetClipTrack {
                clip_id: "sequencer-a".into(),
                track_id: "track-2".into(),
            })
            .unwrap();
        assert_eq!(composition.image_sequencers[0].start_us, 14_000_000);
        assert_eq!(composition.image_sequencers[0].track_id, "track-2");
        assert_eq!(composition.image_sequencers[0].slots, slots_before);

        let before_ripple = composition.clone();
        assert!(
            composition
                .apply_timeline_edit(&TimelineEdit::Delete {
                    clip_id: "sequencer-a".into(),
                    ripple: true,
                })
                .unwrap_err()
                .contains("ripple")
        );
        assert_eq!(composition, before_ripple);

        composition
            .apply_timeline_edit(&TimelineEdit::Delete {
                clip_id: "sequencer-a".into(),
                ripple: false,
            })
            .unwrap();
        assert!(composition.image_sequencers.is_empty());
        assert_eq!(composition.assets, assets_before);
    }

    #[test]
    fn image_sequencer_trim_respects_equal_marker_and_voice_sync() {
        let mut composition = sample_composition();
        add_test_sequencer(
            &mut composition,
            "equal-sequencer",
            SequencerPacingMode::EqualDuration,
            12_000_000,
            &[500_000, 500_000, 500_000],
            None,
        );
        composition.image_sequencers[0].slots[0].manual_timing = true;
        composition
            .apply_timeline_edit(&TimelineEdit::Trim {
                clip_id: "equal-sequencer".into(),
                source_in_us: 0,
                duration_us: 1_200_000,
            })
            .unwrap();
        let equal = &composition.image_sequencers[0];
        assert_eq!(equal.slots[0].duration_us, 500_000);
        assert_eq!(
            equal.slots.iter().map(|slot| slot.duration_us).sum::<i64>(),
            1_200_000
        );
        let before_impossible_trim = composition.clone();
        assert!(
            composition
                .apply_timeline_edit(&TimelineEdit::Trim {
                    clip_id: "equal-sequencer".into(),
                    source_in_us: 0,
                    duration_us: 400_000,
                })
                .is_err()
        );
        assert_eq!(composition, before_impossible_trim);

        add_test_sequencer(
            &mut composition,
            "marker-sequencer",
            SequencerPacingMode::MarkerSync,
            20_000_000,
            &[500_000, 500_000, 500_000],
            None,
        );
        composition
            .timeline_markers
            .push(super::super::composition::TimelineMarker {
                marker_id: "sync-marker".into(),
                time_us: 20_600_000,
                label: "Repère".into(),
            });
        composition
            .apply_timeline_edit(&TimelineEdit::Trim {
                clip_id: "marker-sequencer".into(),
                source_in_us: 0,
                duration_us: 1_600_000,
            })
            .unwrap();
        assert_eq!(
            composition.image_sequencers[1].slots[0].duration_us,
            600_000
        );
        assert_eq!(
            composition.image_sequencers[1].slots[1..]
                .iter()
                .map(|slot| slot.duration_us)
                .sum::<i64>(),
            1_000_000
        );

        add_test_sequencer(
            &mut composition,
            "voice-sequencer",
            SequencerPacingMode::VoiceSync,
            30_000_000,
            &[500_000, 500_000, 500_000],
            None,
        );
        composition
            .apply_timeline_edit(&TimelineEdit::Trim {
                clip_id: "voice-sequencer".into(),
                source_in_us: 0,
                duration_us: 1_400_000,
            })
            .unwrap();
        assert_eq!(composition.image_sequencers[2].duration_us, 1_400_000);
        assert_eq!(
            composition.image_sequencers[2].slots[2].duration_us,
            400_000
        );
        assert!(composition.image_sequencers[2].slots[2].manual_timing);

        add_test_sequencer(
            &mut composition,
            "manual-voice-sequencer",
            SequencerPacingMode::VoiceSync,
            32_000_000,
            &[500_000, 500_000],
            None,
        );
        for slot in &mut composition.image_sequencers[3].slots {
            slot.manual_timing = true;
        }
        composition
            .apply_timeline_edit(&TimelineEdit::Trim {
                clip_id: "manual-voice-sequencer".into(),
                source_in_us: 0,
                duration_us: 900_000,
            })
            .unwrap();
        assert_eq!(composition.image_sequencers[3].duration_us, 900_000);
        assert_eq!(
            composition.image_sequencers[3].slots[1].duration_us,
            400_000
        );
        assert!(composition.image_sequencers[3].slots[1].manual_timing);
    }

    #[test]
    fn image_sequencer_left_trim_preserves_the_exit_and_inner_slot_boundaries() {
        let mut composition = sample_composition();
        add_test_sequencer(
            &mut composition,
            "left-trim-sequencer",
            SequencerPacingMode::VoiceSync,
            12_000_000,
            &[500_000, 500_000, 500_000],
            None,
        );

        composition
            .apply_timeline_edit(&TimelineEdit::SetBounds {
                clip_id: "left-trim-sequencer".into(),
                start_us: 12_200_000,
                source_in_us: 0,
                duration_us: 1_300_000,
            })
            .unwrap();

        let instance = &composition.image_sequencers[0];
        assert_eq!(instance.start_us, 12_200_000);
        assert_eq!(instance.duration_us, 1_300_000);
        assert_eq!(
            instance
                .slots
                .iter()
                .map(|slot| slot.duration_us)
                .collect::<Vec<_>>(),
            [300_000, 500_000, 500_000]
        );
        assert!(instance.slots[0].manual_timing);

        let before_invalid_trim = composition.clone();
        assert!(
            composition
                .apply_timeline_edit(&TimelineEdit::SetBounds {
                    clip_id: "left-trim-sequencer".into(),
                    start_us: 12_400_000,
                    source_in_us: 0,
                    duration_us: 1_300_000,
                })
                .unwrap_err()
                .contains("point de sortie")
        );
        assert_eq!(composition, before_invalid_trim);
    }

    #[test]
    fn fixed_cadence_trim_preserves_manual_slots() {
        let mut composition = sample_composition();
        add_test_sequencer(
            &mut composition,
            "fixed-sequencer",
            SequencerPacingMode::FixedCadence,
            12_000_000,
            &[500_000, 500_000, 500_000],
            None,
        );
        composition.image_sequencers[0].slots[0].manual_timing = true;
        composition.image_sequencers[0].slots[2].manual_timing = true;
        composition
            .apply_timeline_edit(&TimelineEdit::Trim {
                clip_id: "fixed-sequencer".into(),
                source_in_us: 0,
                duration_us: 1_700_000,
            })
            .unwrap();
        let slots = &composition.image_sequencers[0].slots;
        assert_eq!(slots[0].duration_us, 500_000);
        assert_eq!(slots[1].duration_us, 700_000);
        assert_eq!(slots[2].duration_us, 500_000);

        let before = composition.clone();
        assert!(
            composition
                .apply_timeline_edit(&TimelineEdit::Trim {
                    clip_id: "fixed-sequencer".into(),
                    source_in_us: 0,
                    duration_us: 1_200_000,
                })
                .is_err()
        );
        assert_eq!(composition, before);
    }

    #[test]
    fn fixed_cadence_trim_changes_suffix_without_dropping_slots_or_assets() {
        let mut composition = sample_composition();
        add_test_image_asset(&mut composition);
        add_test_sequencer(
            &mut composition,
            "fixed-sequencer",
            SequencerPacingMode::FixedCadence,
            12_000_000,
            &[500_000, 500_000, 500_000],
            Some("sequencer-image"),
        );

        composition
            .apply_timeline_edit(&TimelineEdit::Trim {
                clip_id: "fixed-sequencer".into(),
                source_in_us: 0,
                duration_us: 1_700_000,
            })
            .unwrap();
        assert_eq!(
            composition.image_sequencers[0].slots[2].duration_us,
            700_000
        );
        assert!(composition.image_sequencers[0].slots[2].manual_timing);

        composition
            .apply_timeline_edit(&TimelineEdit::Trim {
                clip_id: "fixed-sequencer".into(),
                source_in_us: 0,
                duration_us: 800_000,
            })
            .unwrap();
        let slots = &composition.image_sequencers[0].slots;
        assert_eq!(slots.len(), 3);
        assert_eq!(
            slots.iter().map(|slot| slot.duration_us).sum::<i64>(),
            800_000
        );
        assert!(slots.iter().all(|slot| slot.duration_us > 0));
        assert_eq!(slots[2].duration_us, 700_000);
        assert!(slots[2].manual_timing);
        assert_eq!(slots[0].duration_us + slots[1].duration_us, 100_000);
        assert!(
            slots
                .iter()
                .all(|slot| slot.asset_id.as_deref() == Some("sequencer-image"))
        );

        let before_insufficient_auto_trim = composition.clone();
        let error = composition
            .apply_timeline_edit(&TimelineEdit::Trim {
                clip_id: "fixed-sequencer".into(),
                source_in_us: 0,
                duration_us: 700_001,
            })
            .unwrap_err();
        assert!(error.contains("slots manuels"));
        assert_eq!(composition, before_insufficient_auto_trim);
    }

    #[test]
    fn sequence_add_appends_and_reorder_reflows_without_changing_source_or_keys() {
        let mut composition = sample_composition();
        composition.tracks.extend([
            CompositionTrack {
                track_id: "track-audio".into(),
                name: "Audio overlay".into(),
                locked: false,
                visible: true,
                muted: false,
            },
            CompositionTrack {
                track_id: "track-graphics".into(),
                name: "Graphics overlay".into(),
                locked: false,
                visible: true,
                muted: false,
            },
        ]);
        composition.audio_clips[0].track_id = "track-audio".into();
        composition.text_clips[0].track_id = "track-graphics".into();
        composition.video_clips.push(VideoClip {
            clip_id: "video-b".into(),
            asset_id: "video-asset".into(),
            track_id: "track-1".into(),
            start_us: 12_000_000,
            source_in_us: 10_000_000,
            duration_us: 3_000_000,
        });
        composition.keyframes.push(CompositionKeyframe {
            keyframe_id: "key-a".into(),
            clip_id: "video-a".into(),
            property: AnimationProperty::Opacity,
            frame: 3,
            value: 0.5,
            interpolation: KeyframeInterpolation::CubicBezier {
                x1: 0.2,
                y1: 0.0,
                x2: 0.8,
                y2: 1.0,
            },
        });
        composition.text_audio.passages.push(TextPassage {
            passage_id: "passage-a".into(),
            text: "Titre lié".into(),
            script_start_char: None,
            script_end_char: None,
            start_us: 2_100_000,
            end_us: 2_500_000,
            timing_source: TimingSource::Imported,
            intent: "Rester lié au plan".into(),
            accents: vec![],
            placement_notes: String::new(),
            review_state: PassageReviewState::Reviewed,
            linked_clip_ids: vec!["video-a".into()],
            source_clip_ids: Vec::new(),
            tokens: vec![],
            source_outdated: false,
            timeline_outdated: false,
            timeline_changed_clip_ids: vec![],
        });
        let source_clips = composition.video_clips.clone();
        let source_keyframes = composition.keyframes.clone();
        let audio_overlay = composition.audio_clips[0].clone();
        let text_overlay = composition.text_clips[0].clone();
        let passage_before = composition.text_audio.passages[0].clone();

        composition
            .create_sequence("sequence-a", "Séquence principale")
            .unwrap();
        composition
            .add_clip_to_sequence("sequence-a", "video-a")
            .unwrap();
        composition
            .add_clip_to_sequence("sequence-a", "video-b")
            .unwrap();
        composition
            .reorder_sequence_clip("sequence-a", "video-b", 0)
            .unwrap();

        assert_eq!(composition.sequences[0].clip_ids, ["video-b", "video-a"]);
        let video_b = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == "video-b")
            .unwrap();
        let video_a = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == "video-a")
            .unwrap();
        assert_eq!(video_b.start_us, 2_000_000);
        assert_eq!(video_a.start_us, 5_000_000);
        assert_eq!(
            composition
                .video_clips
                .iter()
                .map(|clip| (
                    clip.clip_id.as_str(),
                    clip.source_in_us,
                    clip.duration_us,
                    clip.track_id.as_str(),
                ))
                .collect::<Vec<_>>(),
            source_clips
                .iter()
                .map(|clip| (
                    clip.clip_id.as_str(),
                    clip.source_in_us,
                    clip.duration_us,
                    clip.track_id.as_str(),
                ))
                .collect::<Vec<_>>()
        );
        assert_eq!(composition.keyframes, source_keyframes);
        assert_eq!(composition.audio_clips[0], audio_overlay);
        assert_eq!(composition.text_clips[0], text_overlay);
        let passage = &composition.text_audio.passages[0];
        assert_eq!(passage.linked_clip_ids, passage_before.linked_clip_ids);
        assert!(passage.timeline_outdated);
        assert_eq!(passage.review_state, PassageReviewState::NeedsReview);
        assert_eq!(passage.timeline_changed_clip_ids, ["video-a"]);
    }

    #[test]
    fn sequence_add_rejects_collisions_and_reorder_moves_a_linked_overlay() {
        let mut composition = sample_composition();
        composition.tracks.push(CompositionTrack {
            track_id: "track-2".into(),
            name: "Habillage".into(),
            locked: false,
            visible: true,
            muted: false,
        });
        composition.text_clips[0].track_id = "track-2".into();
        composition.text_clips[0].start_us = 2_000_000;
        composition.video_clips.push(VideoClip {
            clip_id: "video-b".into(),
            asset_id: "video-asset".into(),
            track_id: "track-1".into(),
            start_us: 12_000_000,
            source_in_us: 10_000_000,
            duration_us: 2_000_000,
        });
        composition
            .create_sequence("sequence-a", "Séquence principale")
            .unwrap();
        let before_duplicate_sequence = composition.clone();
        assert!(
            composition
                .create_sequence("sequence-a", "Doublon")
                .is_err()
        );
        assert_eq!(composition, before_duplicate_sequence);
        composition
            .add_clip_to_sequence("sequence-a", "video-a")
            .unwrap();

        let before_duplicate_member = composition.clone();
        assert!(
            composition
                .add_clip_to_sequence("sequence-a", "video-a")
                .is_err()
        );
        assert_eq!(composition, before_duplicate_member);

        let before_nonmember_reorder = composition.clone();
        assert!(
            composition
                .reorder_sequence_clip("sequence-a", "audio-a", 0)
                .is_err()
        );
        assert_eq!(composition, before_nonmember_reorder);

        let before_collision = composition.clone();
        assert!(
            composition
                .add_clip_to_sequence("sequence-a", "video-b")
                .is_err()
        );
        assert_eq!(composition, before_collision);

        composition.video_clips[1].duration_us = 1_000_000;
        composition.link_clips("video-a", "text-a").unwrap();
        composition
            .add_clip_to_sequence("sequence-a", "video-b")
            .unwrap();
        composition
            .reorder_sequence_clip("sequence-a", "video-b", 0)
            .unwrap();
        assert_eq!(composition.video_clips[0].start_us, 3_000_000);
        assert_eq!(composition.text_clips[0].track_id, "track-2");
        assert_eq!(composition.text_clips[0].start_us, 3_000_000);
        assert_eq!(composition.audio_clips[0].start_us, 7_000_000);

        let before_direct_move = composition.clone();
        assert!(
            composition
                .apply_timeline_edit(&TimelineEdit::Move {
                    clip_id: "text-a".into(),
                    start_us: 5_000_000,
                })
                .is_err()
        );
        assert_eq!(composition, before_direct_move);

        composition
            .apply_timeline_edit(&TimelineEdit::Delete {
                clip_id: "video-a".into(),
                ripple: true,
            })
            .unwrap();
        assert_eq!(composition.sequences[0].clip_ids, ["video-b"]);
        assert_eq!(composition.text_clips[0].start_us, 3_000_000);
        assert!(composition.linked_clip_group("text-a").is_none());
    }

    #[test]
    fn moving_a_sequence_member_changes_track_and_preserves_linked_offsets() {
        let mut composition = sample_composition();
        composition.tracks.extend([
            CompositionTrack {
                track_id: "track-video-2".into(),
                name: "Vidéo 2".into(),
                locked: false,
                visible: true,
                muted: false,
            },
            CompositionTrack {
                track_id: "track-audio".into(),
                name: "Audio".into(),
                locked: false,
                visible: true,
                muted: false,
            },
            CompositionTrack {
                track_id: "track-text".into(),
                name: "Texte".into(),
                locked: false,
                visible: true,
                muted: false,
            },
        ]);
        composition.audio_clips[0].track_id = "track-audio".into();
        composition.text_clips[0].track_id = "track-text".into();
        composition.video_clips.push(VideoClip {
            clip_id: "video-b".into(),
            asset_id: "video-asset".into(),
            track_id: "track-1".into(),
            start_us: 12_000_000,
            source_in_us: 10_000_000,
            duration_us: 3_000_000,
        });
        composition
            .create_sequence("sequence-a", "Séquence principale")
            .unwrap();
        composition
            .add_clip_to_sequence("sequence-a", "video-a")
            .unwrap();
        composition
            .add_clip_to_sequence("sequence-a", "video-b")
            .unwrap();
        composition.link_clips("video-a", "text-a").unwrap();

        composition
            .move_sequence_clip_to("sequence-a", "video-b", 1, "track-video-2", 13_000_000)
            .unwrap();

        let video_a = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == "video-a")
            .unwrap();
        let video_b = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == "video-b")
            .unwrap();
        assert_eq!(video_a.start_us, 9_000_000);
        assert_eq!(video_b.start_us, 13_000_000);
        assert_eq!(video_b.track_id, "track-video-2");
        assert_eq!(composition.text_clips[0].start_us, 16_000_000);
        assert_eq!(composition.text_clips[0].track_id, "track-text");
        assert_eq!(composition.audio_clips[0].start_us, 7_000_000);
        composition.validate().unwrap();
    }

    #[test]
    fn a_single_member_sequence_can_move_on_the_timeline() {
        let mut composition = Composition::blank("project", "Séquence seule");
        composition.tracks.push(CompositionTrack {
            track_id: "track-2".into(),
            name: "Piste 2".into(),
            locked: false,
            visible: true,
            muted: false,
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
            alignment: crate::editing_studio::TextAlignment::Center,
            bold: false,
            box_style: None,
        });
        composition
            .create_sequence("sequence", "Séquence seule")
            .unwrap();
        composition
            .add_clip_to_sequence("sequence", "title")
            .unwrap();

        composition
            .move_sequence_clip_to("sequence", "title", 0, "track-2", 5_000_000)
            .unwrap();

        assert_eq!(composition.text_clips[0].start_us, 5_000_000);
        assert_eq!(composition.text_clips[0].track_id, "track-2");
        composition.validate().unwrap();
    }

    #[test]
    fn failed_sequence_moves_leave_the_composition_unchanged() {
        let mut composition = sample_composition();
        composition.tracks.extend([
            CompositionTrack {
                track_id: "track-video-2".into(),
                name: "Vidéo 2".into(),
                locked: false,
                visible: true,
                muted: false,
            },
            CompositionTrack {
                track_id: "track-locked".into(),
                name: "Verrouillée".into(),
                locked: true,
                visible: true,
                muted: false,
            },
            CompositionTrack {
                track_id: "track-audio".into(),
                name: "Audio".into(),
                locked: false,
                visible: true,
                muted: false,
            },
            CompositionTrack {
                track_id: "track-text".into(),
                name: "Texte".into(),
                locked: false,
                visible: true,
                muted: false,
            },
        ]);
        composition.audio_clips[0].track_id = "track-audio".into();
        composition.text_clips[0].track_id = "track-text".into();
        composition.video_clips.push(VideoClip {
            clip_id: "video-b".into(),
            asset_id: "video-asset".into(),
            track_id: "track-1".into(),
            start_us: 12_000_000,
            source_in_us: 10_000_000,
            duration_us: 3_000_000,
        });
        composition.video_clips.push(VideoClip {
            clip_id: "video-collision".into(),
            asset_id: "video-asset".into(),
            track_id: "track-video-2".into(),
            start_us: 13_000_000,
            source_in_us: 0,
            duration_us: 1_000_000,
        });
        composition
            .create_sequence("sequence-a", "Séquence principale")
            .unwrap();
        composition
            .add_clip_to_sequence("sequence-a", "video-a")
            .unwrap();
        composition
            .add_clip_to_sequence("sequence-a", "video-b")
            .unwrap();

        let before_locked_target = composition.clone();
        assert!(
            composition
                .move_sequence_clip("sequence-a", "video-b", 1, "track-locked")
                .is_err()
        );
        assert_eq!(composition, before_locked_target);

        let before_collision = composition.clone();
        assert!(
            composition
                .move_sequence_clip_to("sequence-a", "video-b", 1, "track-video-2", 13_000_000)
                .is_err()
        );
        assert_eq!(composition, before_collision);

        let before_out_of_bounds = composition.clone();
        assert!(
            composition
                .move_sequence_clip_to("sequence-a", "video-a", 0, "track-1", -1)
                .is_err()
        );
        assert_eq!(composition, before_out_of_bounds);

        composition
            .tracks
            .iter_mut()
            .find(|track| track.track_id == "track-1")
            .unwrap()
            .locked = true;
        let before_locked_source = composition.clone();
        assert!(
            composition
                .move_sequence_clip("sequence-a", "video-b", 1, "track-video-2")
                .is_err()
        );
        assert_eq!(composition, before_locked_source);
    }

    #[test]
    fn sequence_reorder_keeps_unchanged_locked_members_and_links_in_place() {
        let mut composition = sample_composition();
        composition.tracks.extend([
            CompositionTrack {
                track_id: "track-a".into(),
                name: "Piste A".into(),
                locked: false,
                visible: true,
                muted: false,
            },
            CompositionTrack {
                track_id: "track-b".into(),
                name: "Piste B".into(),
                locked: false,
                visible: true,
                muted: false,
            },
            CompositionTrack {
                track_id: "track-overlay".into(),
                name: "Habillage".into(),
                locked: false,
                visible: true,
                muted: false,
            },
            CompositionTrack {
                track_id: "track-audio".into(),
                name: "Audio".into(),
                locked: false,
                visible: true,
                muted: false,
            },
        ]);
        composition.video_clips[0].track_id = "track-a".into();
        composition.audio_clips[0].track_id = "track-audio".into();
        composition.text_clips[0].track_id = "track-overlay".into();
        composition.text_clips[0].start_us = 2_000_000;
        composition.link_clips("video-a", "text-a").unwrap();
        composition.video_clips.extend([
            VideoClip {
                clip_id: "video-b".into(),
                asset_id: "video-asset".into(),
                track_id: "track-b".into(),
                start_us: 6_000_000,
                source_in_us: 9_000_000,
                duration_us: 2_000_000,
            },
            VideoClip {
                clip_id: "video-c".into(),
                asset_id: "video-asset".into(),
                track_id: "track-b".into(),
                start_us: 8_000_000,
                source_in_us: 11_000_000,
                duration_us: 2_000_000,
            },
        ]);
        composition
            .create_sequence("sequence-a", "Séquence principale")
            .unwrap();
        for clip_id in ["video-a", "video-b", "video-c"] {
            composition
                .add_clip_to_sequence("sequence-a", clip_id)
                .unwrap();
        }
        for track_id in ["track-a", "track-overlay"] {
            composition
                .tracks
                .iter_mut()
                .find(|track| track.track_id == track_id)
                .unwrap()
                .locked = true;
        }
        composition.validate().unwrap();

        composition
            .move_sequence_clip("sequence-a", "video-c", 1, "track-b")
            .unwrap();
        assert_eq!(
            composition.sequences[0].clip_ids,
            ["video-a", "video-c", "video-b"]
        );
        assert_eq!(
            composition.clip_timing_on_track("video-a").unwrap().0,
            2_000_000
        );
        assert_eq!(
            composition.clip_timing_on_track("text-a").unwrap().0,
            2_000_000
        );

        let before_locked_member_move = composition.clone();
        assert!(
            composition
                .move_sequence_clip_to("sequence-a", "video-b", 2, "track-b", 10_000_000)
                .is_err()
        );
        assert_eq!(composition, before_locked_member_move);

        composition
            .tracks
            .iter_mut()
            .find(|track| track.track_id == "track-a")
            .unwrap()
            .locked = false;
        let before_locked_link_move = composition.clone();
        assert!(
            composition
                .move_sequence_clip_to("sequence-a", "video-b", 2, "track-b", 10_000_000)
                .is_err()
        );
        assert_eq!(composition, before_locked_link_move);
    }

    #[test]
    fn anchored_text_audio_clip_cannot_be_retimed_as_a_sequence_member() {
        let mut composition = sample_composition();
        composition.text_audio.audio.push(AudioTreatment {
            clip_id: "audio-a".into(),
            envelope: Vec::new(),
            anchor: Some(AudioAnchor {
                kind: AudioAnchorKind::Time,
                passage_id: None,
                token_id: None,
                event: None,
                time_us: Some(7_000_000),
                offset_us: 0,
            }),
            ducking: None,
            muted: false,
            solo: false,
            locked: false,
        });
        composition
            .create_sequence("sequence-a", "Séquence principale")
            .unwrap();
        composition
            .add_clip_to_sequence("sequence-a", "video-a")
            .unwrap();

        let before = composition.clone();
        assert!(
            composition
                .add_clip_to_sequence("sequence-a", "audio-a")
                .is_err()
        );
        assert_eq!(composition, before);
    }

    #[test]
    fn sequence_members_keep_their_layers_and_existing_edits_cannot_break_the_order() {
        let mut composition = sample_composition();
        composition.tracks.push(CompositionTrack {
            track_id: "track-2".into(),
            name: "Deuxième calque".into(),
            locked: false,
            visible: true,
            muted: false,
        });
        composition.video_clips.push(VideoClip {
            clip_id: "video-b".into(),
            asset_id: "video-asset".into(),
            track_id: "track-2".into(),
            start_us: 8_000_000,
            source_in_us: 10_000_000,
            duration_us: 1_000_000,
        });
        composition
            .create_sequence("sequence-a", "Séquence principale")
            .unwrap();
        composition
            .add_clip_to_sequence("sequence-a", "video-a")
            .unwrap();
        composition
            .add_clip_to_sequence("sequence-a", "video-b")
            .unwrap();
        assert_eq!(composition.video_clips[1].track_id, "track-2");
        assert_eq!(composition.video_clips[1].start_us, 6_000_000);

        for edit in [
            TimelineEdit::Move {
                clip_id: "video-a".into(),
                start_us: 3_000_000,
            },
            TimelineEdit::SetClipTrack {
                clip_id: "video-a".into(),
                track_id: "track-2".into(),
            },
        ] {
            let before = composition.clone();
            assert!(composition.apply_timeline_edit(&edit).is_err());
            assert_eq!(composition, before);
        }
    }

    #[test]
    fn trim_set_bounds_and_delete_reflow_only_the_sequence_members() {
        let mut composition = sample_composition();
        composition.video_clips.push(VideoClip {
            clip_id: "video-b".into(),
            asset_id: "video-asset".into(),
            track_id: "track-1".into(),
            start_us: 12_000_000,
            source_in_us: 10_000_000,
            duration_us: 1_000_000,
        });
        composition
            .create_sequence("sequence-a", "Séquence principale")
            .unwrap();
        composition
            .add_clip_to_sequence("sequence-a", "video-a")
            .unwrap();
        composition
            .add_clip_to_sequence("sequence-a", "video-b")
            .unwrap();

        composition
            .apply_timeline_edit(&TimelineEdit::Trim {
                clip_id: "video-a".into(),
                source_in_us: 5_500_000,
                duration_us: 2_000_000,
            })
            .unwrap();
        assert_eq!(composition.video_clips[1].start_us, 4_000_000);

        composition
            .apply_timeline_edit(&TimelineEdit::SetBounds {
                clip_id: "video-a".into(),
                start_us: 3_000_000,
                source_in_us: 6_000_000,
                duration_us: 1_500_000,
            })
            .unwrap();
        assert_eq!(composition.video_clips[0].start_us, 3_000_000);
        assert_eq!(composition.video_clips[1].start_us, 4_500_000);

        let audio_before = composition.audio_clips[0].clone();
        composition
            .apply_timeline_edit(&TimelineEdit::Delete {
                clip_id: "video-a".into(),
                ripple: true,
            })
            .unwrap();
        assert_eq!(composition.sequences[0].clip_ids, ["video-b"]);
        assert_eq!(composition.video_clips[0].clip_id, "video-b");
        assert_eq!(composition.video_clips[0].start_us, 3_000_000);
        assert_eq!(composition.audio_clips[0], audio_before);
    }

    #[test]
    fn splitting_a_sequence_member_inserts_its_suffix_into_the_same_order() {
        let mut composition = sample_composition();
        composition.video_clips.push(VideoClip {
            clip_id: "video-b".into(),
            asset_id: "video-asset".into(),
            track_id: "track-1".into(),
            start_us: 12_000_000,
            source_in_us: 10_000_000,
            duration_us: 1_000_000,
        });
        composition
            .create_sequence("sequence-a", "Séquence principale")
            .unwrap();
        composition
            .add_clip_to_sequence("sequence-a", "video-a")
            .unwrap();
        composition
            .add_clip_to_sequence("sequence-a", "video-b")
            .unwrap();

        let suffix_id = composition
            .apply_timeline_edit(&TimelineEdit::Split {
                clip_id: "video-a".into(),
                at_us: 4_000_000,
            })
            .unwrap()
            .unwrap();

        assert_eq!(
            composition.sequences[0].clip_ids,
            ["video-a", suffix_id.as_str(), "video-b"]
        );
        let suffix = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == suffix_id)
            .unwrap();
        assert_eq!(
            (suffix.start_us, suffix.source_in_us, suffix.duration_us),
            (4_000_000, 7_000_000, 2_000_000)
        );
        assert_eq!(
            composition
                .video_clips
                .iter()
                .find(|clip| clip.clip_id == "video-b")
                .unwrap()
                .start_us,
            6_000_000
        );
    }

    #[test]
    fn splitting_quiz_clip_returns_atomic_error_without_mutating_composition() {
        let mut composition = Composition::blank("quiz-split", "Quiz test");
        composition.set_aspect_ratio(CompositionAspectRatio::Portrait9x16);
        composition
            .quiz_clips
            .push(crate::editing_studio::QuizClip::from_draft(
                "quiz-ghana".to_owned(),
                "track-1".to_owned(),
                0,
                crate::quiz_video::Draft::default(),
            ));
        let before = composition.clone();

        let error = composition
            .apply_timeline_edit(&TimelineEdit::Split {
                clip_id: "quiz-ghana".to_owned(),
                at_us: 4_000_000,
            })
            .unwrap_err();

        assert!(error.contains("Quiz est atomique"));
        assert_eq!(composition, before);
    }

    #[test]
    fn quiz_clip_can_move_without_unpacking() {
        let mut composition = Composition::blank("quiz-move", "Quiz test");
        composition.set_aspect_ratio(CompositionAspectRatio::Portrait9x16);
        composition
            .quiz_clips
            .push(crate::editing_studio::QuizClip::from_draft(
                "quiz-senegal".to_owned(),
                "track-1".to_owned(),
                15_100_000,
                crate::quiz_video::Draft::for_country("senegal"),
            ));

        let result = composition
            .apply_timeline_edit(&TimelineEdit::Move {
                clip_id: "quiz-senegal".to_owned(),
                start_us: 17_000_000,
            })
            .unwrap();

        assert_eq!(result.as_deref(), Some("quiz-senegal"));
        assert_eq!(composition.quiz_clips[0].start_us, 17_000_000);
        assert_eq!(composition.quiz_clips[0].duration_us, 9_000_000);
        assert_eq!(composition.quiz_clips[0].draft.country_id, "senegal");
        assert!(composition.validate().is_ok());
    }

    #[test]
    fn split_preserves_source_mapping_and_creates_second_clip() {
        let mut composition = sample_composition();
        let second_id = composition
            .apply_timeline_edit(&TimelineEdit::Split {
                clip_id: "video-a".into(),
                at_us: 3_500_000,
            })
            .unwrap()
            .unwrap();

        let first = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == "video-a")
            .unwrap();
        let second = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == second_id)
            .unwrap();
        assert_eq!(
            (first.start_us, first.source_in_us, first.duration_us),
            (2_000_000, 5_000_000, 1_500_000)
        );
        assert_eq!(
            (second.start_us, second.source_in_us, second.duration_us),
            (3_500_000, 6_500_000, 2_500_000)
        );
    }

    #[test]
    fn splitting_a_linked_clip_keeps_both_segments_in_the_group() {
        let mut composition = sample_composition();
        composition.link_clips("video-a", "audio-a").unwrap();

        let second_id = composition
            .apply_timeline_edit(&TimelineEdit::Split {
                clip_id: "video-a".into(),
                at_us: 4_000_000,
            })
            .unwrap()
            .unwrap();

        let group = composition.linked_clip_group("video-a").unwrap();
        assert!(group.iter().any(|member| member == "audio-a"));
        assert!(group.iter().any(|member| member == &second_id));
    }

    #[test]
    fn trim_and_move_keep_source_offset_and_timeline_position_separate() {
        let mut composition = sample_composition();
        assert_eq!(
            composition
                .apply_timeline_edit(&TimelineEdit::Trim {
                    clip_id: "video-a".into(),
                    source_in_us: 8_000_000,
                    duration_us: 2_000_000,
                })
                .unwrap(),
            Some("video-a".into())
        );
        composition
            .apply_timeline_edit(&TimelineEdit::Move {
                clip_id: "video-a".into(),
                start_us: 4_000_000,
            })
            .unwrap();
        let clip = &composition.video_clips[0];
        assert_eq!(
            (clip.start_us, clip.source_in_us, clip.duration_us),
            (4_000_000, 8_000_000, 2_000_000)
        );
    }

    #[test]
    fn moving_a_linked_clip_marks_its_passage_for_review_even_if_times_still_overlap() {
        let mut composition = sample_composition();
        composition.text_audio.passages.push(TextPassage {
            passage_id: "passage-a".into(),
            text: "Un titre".into(),
            script_start_char: None,
            script_end_char: None,
            start_us: 2_100_000,
            end_us: 2_500_000,
            timing_source: TimingSource::Imported,
            intent: "Maintenir le lien entre la phrase et son titre".into(),
            accents: vec![],
            placement_notes: String::new(),
            review_state: PassageReviewState::Reviewed,
            linked_clip_ids: vec!["video-a".into()],
            source_clip_ids: Vec::new(),
            tokens: vec![],
            source_outdated: false,
            timeline_outdated: false,
            timeline_changed_clip_ids: vec![],
        });

        composition
            .apply_timeline_edit(&TimelineEdit::Move {
                clip_id: "video-a".into(),
                start_us: 1_900_000,
            })
            .unwrap();

        let passage = &composition.text_audio.passages[0];
        assert!(passage.timeline_outdated);
        assert_eq!(passage.review_state, PassageReviewState::NeedsReview);
        assert_eq!(passage.timeline_changed_clip_ids, ["video-a"]);
        assert!(
            composition
                .text_audio_diagnostics()
                .iter()
                .any(|item| item["code"] == "linked_clip_timeline_changed")
        );
        assert!(
            !composition
                .text_audio_diagnostics()
                .iter()
                .any(|item| item["code"] == "linked_clip_timing_drift")
        );

        composition
            .apply_text_audio_edit(&TextAudioEdit::SetReviewState {
                passage_id: "passage-a".into(),
                state: PassageReviewState::Reviewed,
            })
            .unwrap();
        assert!(!composition.text_audio.passages[0].timeline_outdated);
        assert!(
            composition.text_audio.passages[0]
                .timeline_changed_clip_ids
                .is_empty()
        );
    }

    #[test]
    fn trimming_a_linked_audio_source_marks_its_passage_for_review() {
        let mut composition = sample_composition();
        composition.text_audio.passages.push(TextPassage {
            passage_id: "voice-passage".into(),
            text: "Une phrase parlée".into(),
            script_start_char: None,
            script_end_char: None,
            start_us: 7_100_000,
            end_us: 8_500_000,
            timing_source: TimingSource::Imported,
            intent: "Synchroniser le sous-titre à la voix".into(),
            accents: vec![],
            placement_notes: String::new(),
            review_state: PassageReviewState::Reviewed,
            linked_clip_ids: vec!["audio-a".into()],
            source_clip_ids: Vec::new(),
            tokens: vec![],
            source_outdated: false,
            timeline_outdated: false,
            timeline_changed_clip_ids: vec![],
        });

        composition
            .apply_timeline_edit(&TimelineEdit::Trim {
                clip_id: "audio-a".into(),
                source_in_us: 2_000_000,
                duration_us: 2_000_000,
            })
            .unwrap();

        let passage = &composition.text_audio.passages[0];
        assert!(passage.timeline_outdated);
        assert_eq!(passage.review_state, PassageReviewState::NeedsReview);
        assert_eq!(passage.timeline_changed_clip_ids, ["audio-a"]);
    }

    #[test]
    fn set_bounds_validates_the_complete_final_range_atomically() {
        let mut composition = sample_composition();
        let max_duration = crate::editing_studio::MAX_COMPOSITION_DURATION_US;
        composition.video_clips[0].start_us = max_duration - 3_000_000;
        composition.video_clips[0].source_in_us = 0;
        composition.video_clips[0].duration_us = 3_000_000;
        composition.assets[0].duration_us = 20_000_000;

        composition
            .apply_timeline_edit(&TimelineEdit::SetBounds {
                clip_id: "video-a".into(),
                start_us: max_duration - 4_000_000,
                source_in_us: 10_000_000,
                duration_us: 4_000_000,
            })
            .unwrap();

        let clip = &composition.video_clips[0];
        assert_eq!(
            (clip.start_us, clip.source_in_us, clip.duration_us),
            (max_duration - 4_000_000, 10_000_000, 4_000_000)
        );
    }

    #[test]
    fn invalid_trim_and_video_overlap_leave_composition_unchanged() {
        let mut composition = sample_composition();
        let original = composition.clone();
        assert!(
            composition
                .apply_timeline_edit(&TimelineEdit::Trim {
                    clip_id: "video-a".into(),
                    source_in_us: 19_000_000,
                    duration_us: 2_000_000,
                })
                .is_err()
        );
        assert_eq!(composition, original);

        composition.video_clips.push(VideoClip {
            clip_id: "video-b".into(),
            asset_id: "video-asset".into(),
            track_id: "track-1".into(),
            start_us: 7_000_000,
            source_in_us: 0,
            duration_us: 2_000_000,
        });
        let before_move = composition.clone();
        assert!(
            composition
                .apply_timeline_edit(&TimelineEdit::Move {
                    clip_id: "video-b".into(),
                    start_us: 5_000_000,
                })
                .is_err()
        );
        assert_eq!(composition, before_move);
    }

    #[test]
    fn text_overlap_on_same_track_auto_stacks_onto_a_free_lane_without_error() {
        let mut composition = sample_composition();
        composition.text_clips.clear();
        let track_id = composition.add_track().unwrap();

        composition.text_clips.push(TextClip {
            clip_id: "text-1".into(),
            track_id: track_id.clone(),
            start_us: 0,
            duration_us: 7_000_000,
            text: "First".into(),
            font_size_px: 48.0,
            color_hex: "#ffffff".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: false,
            box_style: None,
        });

        composition.text_clips.push(TextClip {
            clip_id: "text-2".into(),
            track_id: track_id.clone(),
            start_us: 10_000_000,
            duration_us: 8_000_000,
            text: "Second".into(),
            font_size_px: 48.0,
            color_hex: "#ffffff".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: false,
            box_style: None,
        });

        // Moving text-2 to 650_000 collides with text-1 (0 to 7_000_000): it must
        // automatically stack onto a free/new track at 650_000 instead of failing.
        composition
            .apply_timeline_edit(&TimelineEdit::Move {
                clip_id: "text-2".into(),
                start_us: 650_000,
            })
            .expect("moving a text clip over another must auto-stack onto a free track");
        let moved = composition
            .text_clips
            .iter()
            .find(|clip| clip.clip_id == "text-2")
            .unwrap();
        assert_eq!(moved.start_us, 650_000);
        assert_ne!(moved.track_id, track_id);

        // SetClipTrack onto the occupied track also keeps text-2 on a free lane.
        composition
            .apply_timeline_edit(&TimelineEdit::SetClipTrack {
                clip_id: "text-2".into(),
                track_id: track_id.clone(),
            })
            .unwrap();
        let moved_again = composition
            .text_clips
            .iter()
            .find(|clip| clip.clip_id == "text-2")
            .unwrap();
        assert_ne!(moved_again.track_id, track_id);

        // Moving text-2 to 7_000_000 (edge-to-edge) allows placing it back on track_id.
        composition
            .apply_timeline_edit(&TimelineEdit::Move {
                clip_id: "text-2".into(),
                start_us: 7_000_000,
            })
            .unwrap();
        composition
            .apply_timeline_edit(&TimelineEdit::SetClipTrack {
                clip_id: "text-2".into(),
                track_id: track_id.clone(),
            })
            .unwrap();
        let edge_to_edge = composition
            .text_clips
            .iter()
            .find(|clip| clip.clip_id == "text-2")
            .unwrap();
        assert_eq!(edge_to_edge.start_us, 7_000_000);
        assert_eq!(edge_to_edge.track_id, track_id);
    }

    #[test]
    fn simultaneous_text_clips_with_same_role_across_tracks_never_block_timeline_edits() {
        let mut composition = sample_composition();
        let lane_a = composition.add_track().unwrap();
        let lane_b = composition.add_track().unwrap();
        composition.text_clips.push(TextClip {
            clip_id: "graphic-a".into(),
            track_id: lane_a.clone(),
            start_us: 1_000_000,
            duration_us: 4_000_000,
            text: "Noeud 1".into(),
            font_size_px: 28.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 30.0,
            alignment: TextAlignment::Center,
            bold: true,
            box_style: None,
        });
        composition.text_clips.push(TextClip {
            clip_id: "graphic-b".into(),
            track_id: lane_b.clone(),
            start_us: 1_000_000,
            duration_us: 4_000_000,
            text: "Noeud 2".into(),
            font_size_px: 28.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 60.0,
            alignment: TextAlignment::Center,
            bold: true,
            box_style: None,
        });

        // Adding a 3rd text clip on an occupied lane auto-stacks onto a free lane.
        let added_id = composition
            .apply_timeline_edit(&TimelineEdit::AddTextClip {
                clip_id: None,
                track_id: lane_a.clone(),
                start_us: 2_000_000,
                duration_us: 2_000_000,
                text: "Noeud 3".into(),
                preset: None,
                font_size_px: None,
                color_hex: None,
                x_percent: None,
                y_percent: None,
                alignment: None,
                bold: None,
                box_style: None,
            })
            .unwrap()
            .unwrap();
        let added = composition
            .text_clips
            .iter()
            .find(|clip| clip.clip_id == added_id)
            .unwrap();
        assert_eq!(added.start_us, 2_000_000);
        assert_ne!(added.track_id, lane_a);
        assert_ne!(added.track_id, lane_b);

        // Duplicating onto an occupied slot also auto-stacks cleanly.
        let dup_id = composition
            .apply_timeline_edit(&TimelineEdit::DuplicateClip {
                clip_id: "graphic-a".into(),
                new_clip_id: None,
                start_us: Some(2_000_000),
                track_id: Some(lane_a.clone()),
            })
            .unwrap()
            .unwrap();
        let dup = composition
            .text_clips
            .iter()
            .find(|clip| clip.clip_id == dup_id)
            .unwrap();
        assert_eq!(dup.start_us, 2_000_000);
        assert_ne!(dup.track_id, lane_a);

        // Splitting and deleting with track ripple also succeed with overlapping multi-track text.
        composition
            .apply_timeline_edit(&TimelineEdit::Split {
                clip_id: "graphic-a".into(),
                at_us: 3_000_000,
            })
            .unwrap();
        composition
            .apply_timeline_edit(&TimelineEdit::DeleteWithTrackRipple {
                clip_id: "video-a".into(),
                track_id: "track-1".into(),
            })
            .unwrap();
    }

    #[test]
    fn deleting_the_last_clip_keeps_its_track_until_explicit_deletion() {
        let mut composition = sample_composition();
        let audio_track_id = composition.add_track().unwrap();
        let text_track_id = composition.add_track().unwrap();
        let deleted_track_id = composition.add_track().unwrap();
        composition.audio_clips[0].track_id = audio_track_id.clone();
        composition.text_clips[0].track_id = text_track_id.clone();
        composition.video_clips[0].track_id = deleted_track_id.clone();

        let mut base_video = composition.video_clips[0].clone();
        base_video.clip_id = "video-base".into();
        base_video.track_id = "track-1".into();
        base_video.start_us = 0;
        base_video.source_in_us = 0;
        composition.video_clips.push(base_video);
        assert_eq!(composition.tracks.len(), 4);

        composition
            .apply_timeline_edit(&TimelineEdit::Delete {
                clip_id: "video-a".into(),
                ripple: false,
            })
            .unwrap();

        assert_eq!(composition.tracks.len(), 4);
        assert_eq!(
            composition
                .tracks
                .iter()
                .map(|track| track.track_id.as_str())
                .collect::<Vec<_>>(),
            [
                "track-1",
                audio_track_id.as_str(),
                text_track_id.as_str(),
                deleted_track_id.as_str()
            ]
        );

        composition
            .apply_timeline_edit(&TimelineEdit::DeleteTrack {
                track_id: deleted_track_id.clone(),
            })
            .unwrap();
        assert_eq!(composition.tracks.len(), 3);
        assert!(
            !composition
                .tracks
                .iter()
                .any(|track| track.track_id == deleted_track_id)
        );
    }

    #[test]
    fn delete_track_with_clips_removes_track_and_all_associated_clips() {
        let mut composition = sample_composition();
        assert!(!composition.video_clips.is_empty());
        let video_track_id = composition.video_clips[0].track_id.clone();
        let clip_id = composition.video_clips[0].clip_id.clone();

        // Add a second track so we can delete the first
        let _new_track_id = composition.add_track().unwrap();
        assert!(composition.tracks.len() > 1);

        // Delete track with clips
        composition
            .apply_timeline_edit(&TimelineEdit::DeleteTrack {
                track_id: video_track_id.clone(),
            })
            .unwrap();

        assert!(
            !composition
                .tracks
                .iter()
                .any(|t| t.track_id == video_track_id)
        );
        assert!(!composition.video_clips.iter().any(|c| c.clip_id == clip_id));
    }

    #[test]
    fn delete_track_with_text_passages_exceeding_remaining_duration_prunes_passages_and_validates()
    {
        let mut composition = Composition::blank("proj-text-test", "Track Delete Test");
        // Track 1 will have a long text clip
        let track_1 = "track-1".to_string();
        // Track 2 will have a shorter clip
        let track_2 = composition.add_track().unwrap();

        let long_clip_id = "text-motion-card-01-01".to_string();
        composition.text_clips.push(TextClip {
            clip_id: long_clip_id.clone(),
            track_id: track_1.clone(),
            start_us: 12_000_000,
            duration_us: 13_000_000, // ends at 25s
            text: "LE RYTHME LUI DONNE UNE FORME.".into(),
            font_size_px: 54.0,
            color_hex: "#FFFFFF".into(),
            alignment: TextAlignment::Center,
            x_percent: 50.0,
            y_percent: 50.0,
            bold: true,
            box_style: None,
        });

        let short_clip_id = "text-short".to_string();
        composition.text_clips.push(TextClip {
            clip_id: short_clip_id.clone(),
            track_id: track_2.clone(),
            start_us: 0,
            duration_us: 5_000_000, // ends at 5s
            text: "Court texte".into(),
            font_size_px: 54.0,
            color_hex: "#FFFFFF".into(),
            alignment: TextAlignment::Center,
            x_percent: 50.0,
            y_percent: 50.0,
            bold: false,
            box_style: None,
        });

        composition.text_audio.passage_source_track_id = Some(track_1.clone());
        composition.text_audio.passages.push(TextPassage {
            passage_id: "passage-text-motion-card-01-01".into(),
            text: "LE RYTHME LUI DONNE UNE FORME.".into(),
            script_start_char: Some(0),
            script_end_char: Some(30),
            start_us: 12_000_000,
            end_us: 25_000_000,
            timing_source: TimingSource::Imported,
            intent: String::new(),
            accents: Vec::new(),
            placement_notes: String::new(),
            review_state: PassageReviewState::InProgress,
            linked_clip_ids: Vec::new(),
            source_clip_ids: vec![long_clip_id.clone()],
            tokens: Vec::new(),
            source_outdated: false,
            timeline_outdated: false,
            timeline_changed_clip_ids: Vec::new(),
        });

        assert_eq!(composition.duration_us(), 25_000_000);
        assert!(composition.validate().is_ok());

        // Now delete track_1 (which has the long clip and passage ending at 25s)
        composition
            .apply_timeline_edit(&TimelineEdit::DeleteTrack {
                track_id: track_1.clone(),
            })
            .expect("Supprimer la piste avec des passages doit réussir");

        // Remaining track has clips only up to 5s
        assert_eq!(composition.duration_us(), 5_000_000);
        assert!(!composition.tracks.iter().any(|t| t.track_id == track_1));
        assert!(
            !composition
                .text_clips
                .iter()
                .any(|c| c.clip_id == long_clip_id)
        );
        // The passage whose source clips were on track_1 must have been pruned
        assert!(
            !composition
                .text_audio
                .passages
                .iter()
                .any(|p| p.passage_id == "passage-text-motion-card-01-01")
        );
        // Final composition must be strictly valid
        assert!(composition.validate().is_ok());
    }

    #[test]
    fn ripple_delete_removes_interval_from_continuous_music_and_maps_source_suffix() {
        let mut composition = sample_composition();
        composition.video_clips[0].start_us = 4_000_000;
        composition.video_clips[0].source_in_us = 0;
        composition.video_clips[0].duration_us = 2_000_000;
        composition.audio_clips[0].start_us = 0;
        composition.audio_clips[0].source_in_us = 5_000_000;
        composition.audio_clips[0].duration_us = 10_000_000;
        composition.audio_clips[0].fade_in_us = 2_000_000;
        composition.audio_clips[0].fade_out_us = 3_000_000;
        composition.video_clips.push(VideoClip {
            clip_id: "video-after".into(),
            asset_id: "video-asset".into(),
            track_id: "track-1".into(),
            start_us: 6_000_000,
            source_in_us: 10_000_000,
            duration_us: 2_000_000,
        });

        composition
            .apply_timeline_edit(&TimelineEdit::Delete {
                clip_id: "video-a".into(),
                ripple: true,
            })
            .unwrap();
        assert_eq!(composition.video_clips.len(), 1);
        assert_eq!(composition.video_clips[0].clip_id, "video-after");
        assert_eq!(composition.video_clips[0].start_us, 4_000_000);
        assert_eq!(composition.audio_clips.len(), 2);
        let prefix = composition
            .audio_clips
            .iter()
            .find(|clip| clip.clip_id == "audio-a")
            .unwrap();
        let suffix = composition
            .audio_clips
            .iter()
            .find(|clip| clip.clip_id != "audio-a")
            .unwrap();
        assert_eq!(
            (prefix.start_us, prefix.source_in_us, prefix.duration_us),
            (0, 5_000_000, 4_000_000)
        );
        assert_eq!(
            (suffix.start_us, suffix.source_in_us, suffix.duration_us),
            (4_000_000, 11_000_000, 4_000_000)
        );
        assert_eq!(prefix.fade_out_us, 0);
        assert_eq!(suffix.fade_in_us, 0);
        assert_eq!(suffix.fade_out_us, 3_000_000);
        assert_eq!(composition.text_clips[0].start_us, 7_000_000);
    }

    #[test]
    fn ripple_delete_trims_audio_clips_on_each_interval_edge_and_clamps_fades() {
        let mut composition = sample_composition();
        composition.video_clips[0].start_us = 4_000_000;
        composition.video_clips[0].source_in_us = 0;
        composition.video_clips[0].duration_us = 2_000_000;
        composition.audio_clips[0].start_us = 0;
        composition.audio_clips[0].source_in_us = 1_000_000;
        composition.audio_clips[0].duration_us = 5_000_000;
        composition.audio_clips[0].fade_in_us = 500_000;
        composition.audio_clips[0].fade_out_us = 1_000_000;
        let mut right = composition.audio_clips[0].clone();
        right.clip_id = "audio-right".into();
        right.start_us = 5_000_000;
        right.source_in_us = 4_000_000;
        right.duration_us = 3_000_000;
        right.fade_in_us = 500_000;
        right.fade_out_us = 1_000_000;
        composition.audio_clips.push(right);

        composition
            .apply_timeline_edit(&TimelineEdit::Delete {
                clip_id: "video-a".into(),
                ripple: true,
            })
            .unwrap();

        let left = composition
            .audio_clips
            .iter()
            .find(|clip| clip.clip_id == "audio-a")
            .unwrap();
        let right = composition
            .audio_clips
            .iter()
            .find(|clip| clip.clip_id == "audio-right")
            .unwrap();
        assert_eq!(
            (left.start_us, left.source_in_us, left.duration_us),
            (0, 1_000_000, 4_000_000)
        );
        assert_eq!(
            (right.start_us, right.source_in_us, right.duration_us),
            (4_000_000, 5_000_000, 2_000_000)
        );
        assert_eq!((left.fade_in_us, left.fade_out_us), (500_000, 0));
        assert_eq!((right.fade_in_us, right.fade_out_us), (0, 1_000_000));
    }

    #[test]
    fn ripple_delete_removes_contained_text_and_splits_crossing_text() {
        let mut composition = sample_composition();
        composition.video_clips[0].start_us = 4_000_000;
        composition.video_clips[0].source_in_us = 0;
        composition.video_clips[0].duration_us = 2_000_000;
        let mut contained = composition.text_clips[0].clone();
        contained.clip_id = "text-contained".into();
        contained.start_us = 4_000_000;
        contained.duration_us = 2_000_000;
        let mut crossing = contained.clone();
        crossing.clip_id = "text-crossing".into();
        crossing.start_us = 1_000_000;
        crossing.duration_us = 8_000_000;
        crossing.text = "Titre traversant".into();
        composition.text_clips = vec![contained, crossing];

        composition
            .apply_timeline_edit(&TimelineEdit::Delete {
                clip_id: "video-a".into(),
                ripple: true,
            })
            .unwrap();

        assert!(
            !composition
                .text_clips
                .iter()
                .any(|clip| clip.clip_id == "text-contained")
        );
        let crossing = composition
            .text_clips
            .iter()
            .filter(|clip| clip.text == "Titre traversant")
            .collect::<Vec<_>>();
        assert_eq!(crossing.len(), 2);
        assert_eq!(
            (crossing[0].start_us, crossing[0].duration_us),
            (1_000_000, 3_000_000)
        );
        assert_eq!(
            (crossing[1].start_us, crossing[1].duration_us),
            (4_000_000, 3_000_000)
        );
        assert_eq!(crossing[0].text, crossing[1].text);
    }

    #[test]
    fn locked_tracks_reject_clip_edits_and_locked_destinations_reject_transfers() {
        let mut composition = sample_composition();
        composition
            .apply_timeline_edit(&TimelineEdit::SetTrackState {
                track_id: "track-1".into(),
                locked: true,
                visible: false,
                muted: true,
            })
            .unwrap();
        assert!(composition.track_is_locked("track-1"));
        assert!(!composition.track_is_visible("track-1"));
        assert!(composition.track_is_muted("track-1"));

        let original_video = composition.video_clips[0].clone();
        let edit_error = composition
            .apply_timeline_edit(&TimelineEdit::Move {
                clip_id: "video-a".into(),
                start_us: 5_000_000,
            })
            .unwrap_err();
        assert!(edit_error.contains("verrouillée"));
        assert_eq!(composition.video_clips[0], original_video);

        composition
            .apply_timeline_edit(&TimelineEdit::SetTrackState {
                track_id: "track-1".into(),
                locked: false,
                visible: true,
                muted: false,
            })
            .unwrap();
        let destination = composition.add_track().unwrap();
        composition
            .apply_timeline_edit(&TimelineEdit::SetTrackState {
                track_id: destination.clone(),
                locked: true,
                visible: true,
                muted: false,
            })
            .unwrap();
        let transfer_error = composition
            .apply_timeline_edit(&TimelineEdit::SetClipTrack {
                clip_id: "video-a".into(),
                track_id: destination,
            })
            .unwrap_err();
        assert!(transfer_error.contains("destination"));
        assert_eq!(composition.video_clips[0], original_video);
    }

    #[test]
    fn editing_a_linked_clip_is_rejected_when_another_group_track_is_locked() {
        let mut composition = sample_composition();
        let locked_track = composition.add_track().unwrap();
        composition.audio_clips[0].track_id = locked_track.clone();
        composition.link_clips("video-a", "audio-a").unwrap();
        composition
            .apply_timeline_edit(&TimelineEdit::SetTrackState {
                track_id: locked_track,
                locked: true,
                visible: true,
                muted: false,
            })
            .unwrap();

        let original_video = composition.video_clips[0].clone();
        let error = composition
            .apply_timeline_edit(&TimelineEdit::Move {
                clip_id: "video-a".into(),
                start_us: 5_000_000,
            })
            .unwrap_err();
        assert!(error.contains("verrouillée"));
        assert_eq!(composition.video_clips[0], original_video);
    }

    #[test]
    fn track_state_and_metadata_edits_succeed_even_when_text_clips_overlap() {
        let mut composition = sample_composition();
        composition.text_clips.push(TextClip {
            clip_id: "text-1".into(),
            track_id: "track-1".into(),
            start_us: 1_000_000,
            duration_us: 5_000_000,
            text: "Titre 1".into(),
            font_size_px: 48.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: false,
            box_style: None,
        });
        composition.text_clips.push(TextClip {
            clip_id: "text-2".into(),
            track_id: "track-1".into(),
            start_us: 3_000_000,
            duration_us: 5_000_000,
            text: "Titre 2".into(),
            font_size_px: 48.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: false,
            box_style: None,
        });

        // Moving a clip over an overlapping neighbor auto-resolves onto a free lane
        composition
            .apply_timeline_edit(&TimelineEdit::Move {
                clip_id: "text-1".into(),
                start_us: 2_000_000,
            })
            .expect("moving a text clip over another should auto-resolve onto a free lane");
        let moved_text = composition
            .text_clips
            .iter()
            .find(|clip| clip.clip_id == "text-1")
            .unwrap();
        assert_eq!(moved_text.start_us, 2_000_000);
        assert_ne!(moved_text.track_id, "track-1");

        // And track state mutations (lock, visibility, mute) also succeed despite pre-existing overlaps
        composition
            .apply_timeline_edit(&TimelineEdit::SetTrackState {
                track_id: "track-1".into(),
                locked: true,
                visible: false,
                muted: true,
            })
            .expect("SetTrackState should succeed even with overlapping text clips");
        assert!(composition.track_is_locked("track-1"));
        assert!(!composition.track_is_visible("track-1"));
        assert!(composition.track_is_muted("track-1"));

        // Rename track should also succeed
        composition
            .apply_timeline_edit(&TimelineEdit::RenameTrack {
                track_id: "track-1".into(),
                name: "Piste Renommée".into(),
            })
            .expect("RenameTrack should succeed even with overlapping text clips");
        assert_eq!(
            composition
                .tracks
                .iter()
                .find(|track| track.track_id == "track-1")
                .unwrap()
                .name,
            "Piste Renommée"
        );
    }

    #[test]
    fn direct_asset_insertion_rejects_a_locked_track_without_mutating_composition() {
        let mut composition = sample_composition();
        composition
            .apply_timeline_edit(&TimelineEdit::SetTrackState {
                track_id: "track-1".into(),
                locked: true,
                visible: true,
                muted: false,
            })
            .unwrap();
        let before = composition.clone();
        let asset = CompositionAsset {
            asset_id: "imported-image".into(),
            kind: CompositionAssetKind::Image,
            name: "image.png".into(),
            path: "image.png".into(),
            sha256: "2".repeat(64),
            duration_us: 3_000_000,
            width: 1280,
            height: 720,
            fps_num: 0,
            fps_den: 1,
            waveform_path: None,
        };

        let error = composition
            .insert_asset_clip(
                asset,
                "track-1",
                0,
                0,
                1_000_000,
                1.0,
                AudioClipKind::Voiceover,
                1.0,
            )
            .unwrap_err();

        assert!(error.contains("verrouillée"));
        assert_eq!(composition, before);
    }

    fn tts_asset(asset_id: &str) -> CompositionAsset {
        CompositionAsset {
            asset_id: asset_id.into(),
            kind: CompositionAssetKind::Audio,
            name: format!("{asset_id}.mp3"),
            path: format!("agent-output/{asset_id}.mp3"),
            sha256: "3".repeat(64),
            duration_us: 3_000_000,
            width: 0,
            height: 0,
            fps_num: 0,
            fps_den: 1,
            waveform_path: None,
        }
    }

    #[test]
    fn direct_asset_insertion_places_voiceover_at_the_playhead_on_an_unlocked_track() {
        let mut composition = sample_composition();
        let clip_id = composition
            .insert_asset_clip(
                tts_asset("tts-audition-1"),
                "track-1",
                12_000_000,
                0,
                3_000_000,
                1.0,
                AudioClipKind::Voiceover,
                1.0,
            )
            .unwrap();
        let clip = composition
            .audio_clips
            .iter()
            .find(|clip| clip.clip_id == clip_id)
            .expect("clip inséré introuvable");
        assert_eq!(clip.start_us, 12_000_000);
        assert_eq!(clip.duration_us, 3_000_000);
        assert_eq!(clip.kind, AudioClipKind::Voiceover);
        assert_eq!(clip.gain, 1.0);
    }

    #[test]
    fn direct_asset_insertion_keeps_existing_audio_and_reports_actual_playhead_start() {
        let mut composition = sample_composition();
        let clip_id = composition
            .insert_asset_clip(
                tts_asset("tts-audition-adjacent"),
                "track-1",
                8_000_000,
                0,
                2_000_000,
                1.0,
                AudioClipKind::Voiceover,
                1.0,
            )
            .expect("insertion avec audio voisin doit réussir");
        let clip = composition
            .audio_clips
            .iter()
            .find(|clip| clip.clip_id == clip_id)
            .expect("clip inséré introuvable");
        assert_eq!(clip.start_us, 8_000_000);
        assert!(
            composition
                .audio_clips
                .iter()
                .any(|clip| clip.clip_id == "audio-a")
        );
    }

    #[test]
    fn direct_asset_insertion_rejects_a_missing_track() {
        let mut composition = sample_composition();
        let before = composition.clone();
        let error = composition
            .insert_asset_clip(
                tts_asset("tts-audition-missing-track"),
                "track-does-not-exist",
                1_000_000,
                0,
                2_000_000,
                1.0,
                AudioClipKind::Voiceover,
                1.0,
            )
            .unwrap_err();
        assert!(error.contains("piste"));
        assert_eq!(composition, before);
    }

    #[test]
    fn direct_asset_insertion_rejects_a_duplicate_media_id() {
        let mut composition = sample_composition();
        composition
            .insert_asset_clip(
                tts_asset("tts-audition-once"),
                "track-1",
                12_000_000,
                0,
                3_000_000,
                1.0,
                AudioClipKind::Voiceover,
                1.0,
            )
            .unwrap();
        let before = composition.clone();
        let error = composition
            .insert_asset_clip(
                tts_asset("tts-audition-once"),
                "track-1",
                16_000_000,
                0,
                3_000_000,
                1.0,
                AudioClipKind::Voiceover,
                1.0,
            )
            .unwrap_err();
        assert!(error.contains("déjà importé"));
        assert_eq!(composition, before);
    }

    #[test]
    fn direct_asset_insertion_rejects_nonpositive_duration_without_mutation() {
        let mut composition = sample_composition();
        let before = composition.clone();
        let error = composition
            .insert_asset_clip(
                tts_asset("tts-audition-zero"),
                "track-1",
                12_000_000,
                0,
                0,
                1.0,
                AudioClipKind::Voiceover,
                1.0,
            )
            .unwrap_err();
        assert!(error.contains("bornes temporelles"));
        assert_eq!(composition, before);
    }

    #[test]
    fn insert_tts_clip_places_voiceover_and_preserves_narration_text() {
        let mut composition = sample_composition();
        let narration = "Bienvenue dans ce nouvel épisode de Track Content.";
        let (clip_id, actual_start, adjusted) = composition
            .insert_tts_clip(
                tts_asset("tts-voice-clip-1"),
                "track-1",
                12_000_000,
                narration,
            )
            .expect("insertion TTS doit réussir");
        assert_eq!(actual_start, 12_000_000);
        assert!(!adjusted);
        let clip = composition
            .audio_clips
            .iter()
            .find(|c| c.clip_id == clip_id)
            .expect("clip inséré introuvable");
        assert_eq!(clip.start_us, 12_000_000);
        assert_eq!(clip.duration_us, 3_000_000);
        assert_eq!(clip.kind, AudioClipKind::Voiceover);
        assert_eq!(clip.narration_text, narration);
    }

    #[test]
    fn insert_tts_clip_adjusts_start_time_when_overlapping_existing_voiceover() {
        let mut composition = sample_composition();
        // In sample_composition, audio-a is on track-1 from 7_000_000 to 9_000_000 us.
        // Request playhead at 7_500_000 us with duration 3_000_000 us.
        let narration = "Texte décalé pour éviter le chevauchement";
        let (clip_id, actual_start, adjusted) = composition
            .insert_tts_clip(
                tts_asset("tts-voice-clip-overlap"),
                "track-1",
                7_500_000,
                narration,
            )
            .expect("insertion TTS avec décalage doit réussir");
        assert!(adjusted);
        assert_ne!(actual_start, 7_500_000);
        let clip = composition
            .audio_clips
            .iter()
            .find(|c| c.clip_id == clip_id)
            .expect("clip inséré introuvable");
        assert_eq!(clip.start_us, actual_start);
        assert_eq!(clip.narration_text, narration);
        // Ensure no collision with audio-a (7_000_000..9_000_000)
        let clip_end = actual_start + clip.duration_us;
        assert!(clip_end <= 7_000_000 || actual_start >= 9_000_000);
    }

    #[test]
    fn insert_tts_clip_rejects_locked_track_without_modifying_composition() {
        let mut composition = sample_composition();
        composition.tracks[0].locked = true;
        let before = composition.clone();
        let error = composition
            .insert_tts_clip(tts_asset("tts-locked"), "track-1", 12_000_000, "Narration")
            .unwrap_err();
        assert!(error.contains("verrouillée"));
        assert_eq!(composition, before);
    }

    #[test]
    fn insert_tts_clip_rejects_nonexistent_track_without_modifying_composition() {
        let mut composition = sample_composition();
        let before = composition.clone();
        let error = composition
            .insert_tts_clip(
                tts_asset("tts-missing-track"),
                "track-inexistante",
                12_000_000,
                "Narration",
            )
            .unwrap_err();
        assert!(error.contains("n’existe pas"));
        assert_eq!(composition, before);
    }

    #[test]
    fn delete_ripple_defaults_to_false_in_agent_json() {
        let edit: TimelineEdit = serde_json::from_value(serde_json::json!({
            "action": "delete",
            "clip_id": "video-a"
        }))
        .unwrap();
        assert_eq!(
            edit,
            TimelineEdit::Delete {
                clip_id: "video-a".into(),
                ripple: false,
            }
        );
    }

    #[test]
    fn video_ab_six_second_sources_alternate_without_changing_duration_or_audio() {
        let mut composition = video_ab_composition(6_000_000, 6_000_000);
        let original_duration_us = composition.duration_us();
        let original_audio = composition.audio_clips[0].clone();

        let result = composition.assemble_video_ab("video-a", "video-b").unwrap();

        assert_eq!(result.duration_us, 12_000_000);
        assert_eq!(result.start_us, 2_000_000);
        assert_eq!(result.first_clip_id, result.clip_ids[0]);
        assert_eq!(result.clip_ids.len(), 4);
        assert_eq!(composition.sequences[0].clip_ids, result.clip_ids);
        let segments = result
            .clip_ids
            .iter()
            .map(|clip_id| {
                composition
                    .video_clips
                    .iter()
                    .find(|clip| clip.clip_id == *clip_id)
                    .unwrap()
            })
            .collect::<Vec<_>>();
        assert_eq!(
            segments
                .iter()
                .map(|clip| (clip.start_us, clip.duration_us))
                .collect::<Vec<_>>(),
            [
                (2_000_000, 3_000_000),
                (5_000_000, 3_000_000),
                (8_000_000, 3_000_000),
                (11_000_000, 3_000_000),
            ]
        );
        assert_eq!(segments[0].asset_id, "video-asset");
        assert_eq!(segments[1].asset_id, "video-asset-b");
        assert_eq!(segments[2].asset_id, "video-asset");
        assert_eq!(segments[3].asset_id, "video-asset-b");
        assert_eq!(segments[0].source_in_us, 5_000_000);
        assert_eq!(segments[2].source_in_us, 9_500_000);
        assert_eq!(segments[1].source_in_us, 1_000_000);
        assert_eq!(segments[3].source_in_us, 2_500_000);
        assert!(
            result
                .clip_ids
                .iter()
                .all(|clip_id| composition.source_audio_is_muted(clip_id))
        );
        assert_eq!(composition.audio_clips[0], original_audio);
        assert_eq!(composition.duration_us(), original_duration_us);
        assert!(composition.validate().is_ok());
    }

    #[test]
    fn video_ab_asymmetric_pattern_alternates_with_custom_durations() {
        let mut composition = video_ab_composition(6_000_000, 3_000_000);
        let options = VideoAbOptions {
            pattern: VideoAbPattern::Asymmetric,
            duration_a_us: 4_000_000,
            duration_b_us: 1_500_000,
            audio_mode: VideoAbAudioMode::Mute,
        };
        let preview = composition
            .preview_video_ab_assembly_with_options("video-a", "video-b", options)
            .unwrap();
        assert_eq!(preview.duration_us, 9_000_000);
        assert_eq!(preview.segment_count, 4);

        let result = composition
            .assemble_video_ab_with_options("video-a", "video-b", options)
            .unwrap();
        assert_eq!(result.duration_us, 9_000_000);
        assert_eq!(result.clip_ids.len(), 4);

        let segments = result
            .clip_ids
            .iter()
            .map(|clip_id| {
                composition
                    .video_clips
                    .iter()
                    .find(|clip| clip.clip_id == *clip_id)
                    .unwrap()
            })
            .collect::<Vec<_>>();
        assert_eq!(
            segments
                .iter()
                .map(|clip| (clip.asset_id.as_str(), clip.duration_us))
                .collect::<Vec<_>>(),
            [
                ("video-asset", 4_000_000),
                ("video-asset-b", 1_500_000),
                ("video-asset", 2_000_000),
                ("video-asset-b", 1_500_000),
            ]
        );
        assert!(composition.validate().is_ok());
    }

    #[test]
    fn video_ab_keep_audio_a_preserves_audio_on_a_and_mutes_b() {
        let mut composition = video_ab_composition(6_000_000, 6_000_000);
        let options = VideoAbOptions {
            pattern: VideoAbPattern::Regular,
            duration_a_us: 3_000_000,
            duration_b_us: 3_000_000,
            audio_mode: VideoAbAudioMode::KeepAudioA,
        };

        let result = composition
            .assemble_video_ab_with_options("video-a", "video-b", options)
            .unwrap();

        for (i, clip_id) in result.clip_ids.iter().enumerate() {
            let clip = composition
                .video_clips
                .iter()
                .find(|c| &c.clip_id == clip_id)
                .unwrap();
            if clip.asset_id == "video-asset" {
                assert!(
                    !composition.source_audio_is_muted(clip_id),
                    "Segment A at index {i} should keep audio"
                );
            } else {
                assert!(
                    composition.source_audio_is_muted(clip_id),
                    "Segment B at index {i} should be muted"
                );
            }
        }
        assert!(composition.validate().is_ok());
    }

    #[test]
    fn video_ab_crescendo_pattern_decreases_block_durations() {
        let mut composition = video_ab_composition(8_000_000, 8_000_000);
        let options = VideoAbOptions {
            pattern: VideoAbPattern::Crescendo,
            duration_a_us: 4_000_000,
            duration_b_us: 4_000_000,
            audio_mode: VideoAbAudioMode::Alternate,
        };

        let result = composition
            .assemble_video_ab_with_options("video-a", "video-b", options)
            .unwrap();
        assert_eq!(result.duration_us, 16_000_000);
        let segments = result
            .clip_ids
            .iter()
            .map(|clip_id| {
                composition
                    .video_clips
                    .iter()
                    .find(|clip| clip.clip_id == *clip_id)
                    .unwrap()
            })
            .collect::<Vec<_>>();

        let a_segments = segments
            .iter()
            .filter(|c| c.asset_id == "video-asset")
            .collect::<Vec<_>>();
        assert!(a_segments.len() >= 2);
        assert!(a_segments[0].duration_us > a_segments[a_segments.len() - 1].duration_us);
        assert!(composition.validate().is_ok());
    }

    #[test]
    fn source_audio_mute_survives_split_and_is_removed_with_a_deleted_segment() {
        let mut composition = video_ab_composition(6_000_000, 6_000_000);
        composition
            .source_audio_muted_clip_ids
            .insert("video-a".into());

        let split_id = composition
            .apply_timeline_edit(&TimelineEdit::Split {
                clip_id: "video-a".into(),
                at_us: 5_000_000,
            })
            .unwrap()
            .unwrap();
        assert!(composition.source_audio_is_muted("video-a"));
        assert!(composition.source_audio_is_muted(&split_id));

        composition
            .apply_timeline_edit(&TimelineEdit::Delete {
                clip_id: split_id.clone(),
                ripple: false,
            })
            .unwrap();
        assert!(!composition.source_audio_is_muted(&split_id));
        assert!(composition.validate().is_ok());
    }

    #[test]
    fn ripple_delete_propagates_source_audio_mute_to_new_video_suffixes() {
        let mut clips = vec![VideoClip {
            clip_id: "muted-video".into(),
            asset_id: "video-asset".into(),
            track_id: "track-1".into(),
            start_us: 0,
            source_in_us: 0,
            duration_us: 12_000_000,
        }];
        let mut playback_rates = BTreeMap::new();
        let mut fit_modes = BTreeMap::new();
        let mut muted_clip_ids = std::collections::BTreeSet::from(["muted-video".into()]);
        let mut keyframe_plan = KeyframeRipplePlan::default();

        ripple_delete_video(
            &mut clips,
            &mut playback_rates,
            &mut fit_modes,
            &mut muted_clip_ids,
            "delete-me",
            3_000_000,
            6_000_000,
            &mut keyframe_plan,
            None,
        );

        assert_eq!(clips.len(), 2);
        assert!(muted_clip_ids.contains("muted-video"));
        assert!(
            clips
                .iter()
                .all(|clip| muted_clip_ids.contains(&clip.clip_id))
        );
    }

    #[test]
    fn ripple_delete_preserves_video_fit_mode_on_new_video_suffixes() {
        let mut composition = sample_composition();
        composition.video_clips[0].start_us = 0;
        composition.video_clips[0].source_in_us = 0;
        composition.video_clips[0].duration_us = 12_000_000;
        composition.audio_clips[0].start_us = 3_000_000;
        composition.audio_clips[0].source_in_us = 0;
        composition.audio_clips[0].duration_us = 3_000_000;
        composition
            .apply_timeline_edit(&TimelineEdit::SetFramingMode {
                clip_id: "video-a".into(),
                fit_mode: MediaFitMode::Cover,
                background_mode: CanvasBackgroundMode::Blur,
            })
            .unwrap();

        composition
            .apply_timeline_edit(&TimelineEdit::Delete {
                clip_id: "audio-a".into(),
                ripple: true,
            })
            .unwrap();

        assert_eq!(composition.video_clips.len(), 2);
        assert_eq!(composition.video_fit_mode("video-a"), MediaFitMode::Cover);
        assert_eq!(
            composition.canvas_background_mode("video-a"),
            CanvasBackgroundMode::Blur
        );
        let suffix = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id != "video-a")
            .unwrap();
        assert_eq!(
            composition.video_fit_mode(&suffix.clip_id),
            MediaFitMode::Cover
        );
        assert_eq!(
            composition.canvas_background_mode(&suffix.clip_id),
            CanvasBackgroundMode::Blur
        );
        assert!(composition.validate().is_ok());
    }

    #[test]
    fn video_ab_keeps_partial_tail_blocks_source_in_and_playback_rates() {
        let mut composition = video_ab_composition(8_000_000, 5_000_000);
        let original_audio = composition.audio_clips[0].clone();

        let result = composition.assemble_video_ab("video-a", "video-b").unwrap();

        assert_eq!(result.duration_us, 13_000_000);
        assert_eq!(result.clip_ids.len(), 5);
        let segments = result
            .clip_ids
            .iter()
            .map(|clip_id| {
                composition
                    .video_clips
                    .iter()
                    .find(|clip| clip.clip_id == *clip_id)
                    .unwrap()
            })
            .collect::<Vec<_>>();
        assert_eq!(
            segments
                .iter()
                .map(|clip| (clip.start_us, clip.duration_us))
                .collect::<Vec<_>>(),
            [
                (2_000_000, 3_000_000),
                (5_000_000, 3_000_000),
                (8_000_000, 3_000_000),
                (11_000_000, 2_000_000),
                (13_000_000, 2_000_000),
            ]
        );
        assert_eq!(
            segments
                .iter()
                .map(|clip| clip.source_in_us)
                .collect::<Vec<_>>(),
            [5_000_000, 1_000_000, 9_500_000, 2_500_000, 14_000_000]
        );
        assert_eq!(composition.video_playback_rate(&result.clip_ids[0]), 1.5);
        assert_eq!(composition.video_playback_rate(&result.clip_ids[2]), 1.5);
        assert_eq!(composition.video_playback_rate(&result.clip_ids[4]), 1.5);
        assert_eq!(composition.video_playback_rate(&result.clip_ids[1]), 0.5);
        assert_eq!(composition.video_playback_rate(&result.clip_ids[3]), 0.5);
        assert_eq!(composition.audio_clips[0], original_audio);
        assert!(composition.validate().is_ok());
    }

    #[test]
    fn video_ab_keeps_long_tail_in_three_second_blocks_after_one_source_ends() {
        let composition = sample_composition();
        for (duration_a_us, duration_b_us, expected) in [
            (
                3_000_000,
                10_000_000,
                vec![
                    (VideoAbSource::A, 3_000_000),
                    (VideoAbSource::B, 3_000_000),
                    (VideoAbSource::B, 3_000_000),
                    (VideoAbSource::B, 3_000_000),
                    (VideoAbSource::B, 1_000_000),
                ],
            ),
            (
                10_000_000,
                3_000_000,
                vec![
                    (VideoAbSource::A, 3_000_000),
                    (VideoAbSource::B, 3_000_000),
                    (VideoAbSource::A, 3_000_000),
                    (VideoAbSource::A, 3_000_000),
                    (VideoAbSource::A, 1_000_000),
                ],
            ),
        ] {
            let plan = plan_video_ab_segments(
                &composition,
                duration_a_us,
                duration_b_us,
                VIDEO_AB_BLOCK_DURATION_US,
            )
            .unwrap();
            assert_eq!(
                plan.iter()
                    .map(|segment| (segment.source, segment.duration_us))
                    .collect::<Vec<_>>(),
                expected
            );
        }
    }

    #[test]
    fn video_ab_preserves_exact_pair_bounds_with_fractional_composition_cadence() {
        let mut composition = video_ab_composition(20_000_000, 20_000_000);
        composition.fps_num = 47;
        composition.fps_den = 2;
        let start_a_frame = 17;
        let end_a_frame = start_a_frame + 240;
        let end_b_frame = end_a_frame + 150;
        let start_a_us = frame_to_us(&composition, start_a_frame) + 1;
        let start_b_us = start_a_us + frame_to_us(&composition, end_a_frame)
            - frame_to_us(&composition, start_a_frame);
        let end_b_us = start_b_us + frame_to_us(&composition, end_b_frame)
            - frame_to_us(&composition, end_a_frame);
        let clip_a = composition
            .video_clips
            .iter_mut()
            .find(|clip| clip.clip_id == "video-a")
            .unwrap();
        clip_a.start_us = start_a_us;
        clip_a.duration_us = start_b_us - start_a_us;
        let clip_b = composition
            .video_clips
            .iter_mut()
            .find(|clip| clip.clip_id == "video-b")
            .unwrap();
        clip_b.start_us = start_b_us;
        clip_b.duration_us = end_b_us - start_b_us;
        composition.validate().unwrap();

        let result = composition.assemble_video_ab("video-a", "video-b").unwrap();
        assert_eq!(result.start_us, start_a_us);
        assert_eq!(result.duration_us, end_b_us - start_a_us);
        let segments = result
            .clip_ids
            .iter()
            .map(|clip_id| {
                composition
                    .video_clips
                    .iter()
                    .find(|clip| clip.clip_id == *clip_id)
                    .unwrap()
            })
            .collect::<Vec<_>>();
        let mut cursor_us = start_a_us;
        for segment in &segments {
            assert_eq!(segment.start_us, cursor_us);
            cursor_us += segment.duration_us;
        }
        assert_eq!(cursor_us, end_b_us);
        let second_a = segments
            .iter()
            .filter(|clip| clip.asset_id == "video-asset")
            .nth(1)
            .unwrap();
        assert_eq!(
            second_a.source_in_us,
            5_000_000 + scale_video_time_us(frame_to_us(&composition, 71), 1.5)
        );
    }

    #[test]
    fn video_ab_preserves_cubic_keyframes_across_frame_aligned_splits() {
        let mut composition = video_ab_composition(8_000_000, 6_000_000);
        composition.fps_num = 47;
        composition.fps_den = 2;
        composition.keyframes = vec![
            CompositionKeyframe {
                keyframe_id: "opacity-start".into(),
                clip_id: "video-a".into(),
                property: AnimationProperty::Opacity,
                frame: 0,
                value: 0.0,
                interpolation: KeyframeInterpolation::CubicBezier {
                    x1: 0.2,
                    y1: 0.1,
                    x2: 0.8,
                    y2: 0.9,
                },
            },
            CompositionKeyframe {
                keyframe_id: "opacity-end".into(),
                clip_id: "video-a".into(),
                property: AnimationProperty::Opacity,
                frame: 94,
                value: 1.0,
                interpolation: KeyframeInterpolation::Linear,
            },
        ];
        composition.validate().unwrap();
        let sample_times = [23, 47, 70].map(|frame| frame_to_us(&composition, frame));
        let expected_values = sample_times.map(|time_us| {
            crate::editing_studio::animation::evaluate_property(
                &composition,
                "video-a",
                AnimationProperty::Opacity,
                time_us,
            )
        });
        let source_split_time_us = frame_to_us(&composition, 71);
        let suffix_sample_frames = [1, 7, 15, 22];
        let suffix_sample_times =
            suffix_sample_frames.map(|frame| frame_to_us(&composition, frame));
        let expected_suffix_values = suffix_sample_times.map(|local_time_us| {
            crate::editing_studio::animation::evaluate_property(
                &composition,
                "video-a",
                AnimationProperty::Opacity,
                source_split_time_us + local_time_us,
            )
        });

        let result = composition.assemble_video_ab("video-a", "video-b").unwrap();
        let first_a = &result.clip_ids[0];
        let first_a_keys = composition
            .keyframes
            .iter()
            .filter(|key| key.clip_id == *first_a)
            .collect::<Vec<_>>();
        for (time_us, expected) in sample_times.into_iter().zip(expected_values) {
            let actual = crate::editing_studio::animation::evaluate_property(
                &composition,
                first_a,
                AnimationProperty::Opacity,
                time_us,
            );
            assert!(
                (actual - expected).abs() < 1e-9,
                "l’animation dérive à {time_us} µs : attendu {expected:.12}, obtenu {actual:.12}; clés={first_a_keys:?}"
            );
        }

        let second_a = result
            .clip_ids
            .iter()
            .filter(|clip_id| {
                composition
                    .video_clips
                    .iter()
                    .find(|clip| &clip.clip_id == *clip_id)
                    .is_some_and(|clip| clip.asset_id == "video-asset")
            })
            .nth(1)
            .unwrap();
        let local_key_time_us = frame_to_us(&composition, 94 - 71);
        let end_keyframe = composition
            .keyframes
            .iter()
            .find(|key| &key.clip_id == second_a && key.frame == 94 - 71)
            .expect("l’image clé de fin doit rester à son image locale exacte");
        assert_eq!(end_keyframe.value, 1.0);
        assert_eq!(
            crate::editing_studio::animation::evaluate_property(
                &composition,
                second_a,
                AnimationProperty::Opacity,
                local_key_time_us + 1,
            ),
            1.0
        );
        for (local_time_us, expected) in suffix_sample_times.into_iter().zip(expected_suffix_values)
        {
            let actual = crate::editing_studio::animation::evaluate_property(
                &composition,
                second_a,
                AnimationProperty::Opacity,
                local_time_us,
            );
            assert!(
                (actual - expected).abs() < 1e-6,
                "l’animation dérive dans le suffixe à {local_time_us} µs : attendu {expected:.12}, obtenu {actual:.12}"
            );
        }
    }

    #[test]
    fn video_ab_keeps_partial_source_segments_within_the_original_asset_bounds() {
        let mut composition = video_ab_composition(6_000_000, 6_000_000);
        composition.fps_num = 47;
        composition.fps_den = 2;
        let source_frames = 142;
        let source_start_us = frame_to_us(&composition, 0);
        let source_end_us = frame_to_us(&composition, source_frames);
        let pair_end_us = frame_to_us(&composition, source_frames * 2);
        let playback_rate = 0.3333335;
        let clip_a = composition
            .video_clips
            .iter_mut()
            .find(|clip| clip.clip_id == "video-a")
            .unwrap();
        clip_a.start_us = source_start_us;
        clip_a.source_in_us = 0;
        clip_a.duration_us = source_end_us - source_start_us;
        let source_asset_duration_us = scale_video_time_us(clip_a.duration_us, playback_rate);
        let clip_b = composition
            .video_clips
            .iter_mut()
            .find(|clip| clip.clip_id == "video-b")
            .unwrap();
        clip_b.start_us = source_end_us;
        clip_b.duration_us = pair_end_us - source_end_us;
        composition
            .video_playback_rates
            .insert("video-a".into(), playback_rate);
        composition
            .assets
            .iter_mut()
            .find(|asset| asset.asset_id == "video-asset")
            .unwrap()
            .duration_us = source_asset_duration_us;
        composition.validate().unwrap();

        let result = composition.assemble_video_ab("video-a", "video-b").unwrap();

        let a_segments = result
            .clip_ids
            .iter()
            .filter_map(|clip_id| {
                composition
                    .video_clips
                    .iter()
                    .find(|clip| clip.clip_id == *clip_id && clip.asset_id == "video-asset")
            })
            .collect::<Vec<_>>();
        assert_eq!(a_segments.len(), 2);
        assert_eq!(source_asset_duration_us, 2_014_185);
        for segment in &a_segments {
            let source_out_us =
                segment.source_in_us + scale_video_time_us(segment.duration_us, playback_rate);
            assert!(source_out_us <= source_asset_duration_us);
        }
        assert_eq!(
            a_segments
                .iter()
                .map(|segment| {
                    segment.source_in_us + scale_video_time_us(segment.duration_us, playback_rate)
                })
                .max(),
            Some(source_asset_duration_us)
        );
        assert!(composition.validate().is_ok());
    }

    #[test]
    fn video_ab_accepts_unaligned_timeline_bounds_and_preserves_source_offsets() {
        for unalign_start in [true, false] {
            let mut composition = video_ab_composition(6_000_000, 6_000_000);
            for clip_id in ["video-a", "video-b"] {
                composition
                    .video_clips
                    .iter_mut()
                    .find(|clip| clip.clip_id == clip_id)
                    .unwrap()
                    .source_in_us += 1;
            }
            let pair_start_us = composition
                .video_clips
                .iter()
                .find(|clip| clip.clip_id == "video-a")
                .unwrap()
                .start_us;
            if unalign_start {
                composition
                    .video_clips
                    .iter_mut()
                    .find(|clip| clip.clip_id == "video-a")
                    .unwrap()
                    .start_us += 1;
                composition
                    .video_clips
                    .iter_mut()
                    .find(|clip| clip.clip_id == "video-b")
                    .unwrap()
                    .start_us += 1;
            } else {
                composition
                    .video_clips
                    .iter_mut()
                    .find(|clip| clip.clip_id == "video-b")
                    .unwrap()
                    .duration_us += 1;
            }
            let following_start_us = {
                let clip_b = composition
                    .video_clips
                    .iter()
                    .find(|clip| clip.clip_id == "video-b")
                    .unwrap();
                clip_b.start_us + clip_b.duration_us
            };
            composition.video_clips.push(VideoClip {
                clip_id: "video-after".into(),
                asset_id: "video-asset-b".into(),
                track_id: "track-1".into(),
                start_us: following_start_us,
                source_in_us: 0,
                duration_us: 1_000_000,
            });
            composition.sequences[0].clip_ids.push("video-after".into());
            composition.validate().unwrap();
            let expected_start_us = pair_start_us + i64::from(unalign_start);
            let expected_duration_us = if unalign_start {
                12_000_000
            } else {
                12_000_001
            };
            let preview = composition
                .preview_video_ab_assembly("video-a", "video-b")
                .unwrap();
            assert_eq!(preview.start_us, expected_start_us);
            assert_eq!(preview.duration_us, expected_duration_us);

            let result = composition.assemble_video_ab("video-a", "video-b").unwrap();
            assert_eq!(result.start_us, expected_start_us);
            assert_eq!(result.duration_us, expected_duration_us);
            let first = composition
                .video_clips
                .iter()
                .find(|clip| clip.clip_id == result.clip_ids[0])
                .unwrap();
            let last = composition
                .video_clips
                .iter()
                .find(|clip| clip.clip_id == *result.clip_ids.last().unwrap())
                .unwrap();
            assert_eq!(first.start_us, expected_start_us);
            assert_eq!(
                last.start_us + last.duration_us,
                expected_start_us + expected_duration_us
            );
            let source_in_by_id = result
                .clip_ids
                .iter()
                .map(|clip_id| {
                    let clip = composition
                        .video_clips
                        .iter()
                        .find(|clip| clip.clip_id == *clip_id)
                        .unwrap();
                    (clip.asset_id.as_str(), clip.source_in_us)
                })
                .collect::<Vec<_>>();
            let expected_source_in_by_id = vec![
                ("video-asset", 5_000_001),
                ("video-asset-b", 1_000_001),
                ("video-asset", 9_500_001),
                ("video-asset-b", 2_500_001),
            ];
            assert_eq!(source_in_by_id, expected_source_in_by_id);
            assert_eq!(
                composition
                    .video_clips
                    .iter()
                    .find(|clip| clip.clip_id == "video-after")
                    .unwrap()
                    .start_us,
                following_start_us
            );
            assert!(composition.validate().is_ok());
        }
    }

    #[test]
    fn video_ab_allows_two_occurrences_of_the_same_media_and_keeps_pair_position() {
        let mut composition = video_ab_composition(6_000_000, 6_000_000);
        composition
            .video_clips
            .iter_mut()
            .find(|clip| clip.clip_id == "video-b")
            .unwrap()
            .asset_id = "video-asset".into();
        composition
            .sequences
            .iter_mut()
            .find(|sequence| sequence.sequence_id == "sequence-ab")
            .unwrap()
            .clip_ids = vec!["video-a".into(), "video-b".into()];
        composition
            .video_clips
            .iter_mut()
            .find(|clip| clip.clip_id == "video-a")
            .unwrap()
            .start_us = 2_000_000;
        composition
            .video_clips
            .iter_mut()
            .find(|clip| clip.clip_id == "video-b")
            .unwrap()
            .start_us = 8_000_000;
        composition.validate().unwrap();

        let result = composition.assemble_video_ab("video-a", "video-b").unwrap();

        assert_eq!(result.start_us, 2_000_000);
        assert_eq!(composition.sequences[0].clip_ids, result.clip_ids);
        assert_eq!(
            composition
                .video_clips
                .iter()
                .find(|clip| clip.clip_id == result.first_clip_id)
                .unwrap()
                .asset_id,
            "video-asset"
        );
        assert!(composition.validate().is_ok());
    }

    #[test]
    fn video_ab_allows_reversed_roles_and_keeps_the_earlier_pair_position() {
        let mut composition = video_ab_composition(6_000_000, 6_000_000);
        composition
            .sequences
            .iter_mut()
            .find(|sequence| sequence.sequence_id == "sequence-ab")
            .unwrap()
            .clip_ids = vec!["video-b".into(), "video-a".into()];
        composition
            .video_clips
            .iter_mut()
            .find(|clip| clip.clip_id == "video-a")
            .unwrap()
            .start_us = 8_000_000;
        composition
            .video_clips
            .iter_mut()
            .find(|clip| clip.clip_id == "video-b")
            .unwrap()
            .start_us = 2_000_000;
        composition.validate().unwrap();

        let result = composition.assemble_video_ab("video-a", "video-b").unwrap();

        assert_eq!(result.start_us, 2_000_000);
        assert_eq!(composition.sequences[0].clip_ids, result.clip_ids);
        assert_eq!(
            composition
                .video_clips
                .iter()
                .find(|clip| clip.clip_id == result.clip_ids[0])
                .unwrap()
                .asset_id,
            "video-asset"
        );
        assert_eq!(
            composition
                .video_clips
                .iter()
                .find(|clip| clip.clip_id == result.clip_ids[1])
                .unwrap()
                .asset_id,
            "video-asset-b"
        );
        assert!(composition.validate().is_ok());
    }

    #[test]
    fn video_ab_rejects_missing_media_without_mutating_the_composition() {
        let mut composition = video_ab_composition(6_000_000, 6_000_000);
        composition
            .assets
            .iter_mut()
            .find(|asset| asset.asset_id == "video-asset-b")
            .unwrap()
            .path = std::env::temp_dir()
            .join(format!("missing-video-ab-{}.mp4", uuid::Uuid::new_v4()))
            .to_string_lossy()
            .into_owned();
        let before = composition.clone();

        let preview_error = composition
            .preview_video_ab_assembly("video-a", "video-b")
            .unwrap_err();
        assert_eq!(
            preview_error,
            "Le fichier média vidéo de A ou B est manquant ou inaccessible."
        );
        let assembly_error = composition
            .assemble_video_ab("video-a", "video-b")
            .unwrap_err();
        assert_eq!(
            assembly_error,
            "Le fichier média vidéo de A ou B est manquant ou inaccessible."
        );
        assert_eq!(composition, before);
    }

    #[test]
    fn video_ab_rejects_ineligible_pairs_without_partial_mutation() {
        let mut identical = video_ab_composition(6_000_000, 6_000_000);
        let before = identical.clone();
        assert_eq!(
            identical
                .assemble_video_ab("video-a", "video-a")
                .unwrap_err(),
            "Choisis deux occurrences vidéo différentes pour A et B."
        );
        assert_eq!(identical, before);

        let mut non_adjacent = video_ab_composition(6_000_000, 6_000_000);
        let middle_start_us = 8_000_000;
        non_adjacent
            .video_clips
            .iter_mut()
            .find(|clip| clip.clip_id == "video-b")
            .unwrap()
            .start_us += 1_000_000;
        non_adjacent.video_clips.push(VideoClip {
            clip_id: "video-middle".into(),
            asset_id: "video-asset-b".into(),
            track_id: "track-1".into(),
            start_us: middle_start_us,
            source_in_us: 0,
            duration_us: 1_000_000,
        });
        non_adjacent.sequences[0].clip_ids =
            vec!["video-a".into(), "video-middle".into(), "video-b".into()];
        non_adjacent.validate().unwrap();
        let before = non_adjacent.clone();
        let error = non_adjacent
            .assemble_video_ab("video-a", "video-b")
            .unwrap_err();
        assert_eq!(
            error,
            "A et B doivent être deux clips voisins dans la séquence."
        );
        assert_eq!(non_adjacent, before);

        let mut locked = video_ab_composition(6_000_000, 6_000_000);
        locked.tracks[0].locked = true;
        let before = locked.clone();
        assert_eq!(
            locked.assemble_video_ab("video-a", "video-b").unwrap_err(),
            "Déverrouille la piste vidéo de A et B pour créer l’alternance."
        );
        assert_eq!(locked, before);

        let mut no_sequence = video_ab_composition(6_000_000, 6_000_000);
        no_sequence.sequences.clear();
        let before = no_sequence.clone();
        assert_eq!(
            no_sequence
                .assemble_video_ab("video-a", "video-b")
                .unwrap_err(),
            "Place A et B dans la même séquence narrative depuis l’onglet Séquences, puis sélectionne-les à nouveau."
        );
        assert_eq!(no_sequence, before);

        let mut different_sequences = video_ab_composition(6_000_000, 6_000_000);
        different_sequences.sequences = vec![
            CompositionSequence {
                sequence_id: "sequence-a".into(),
                name: "A".into(),
                clip_ids: vec!["video-a".into()],
            },
            CompositionSequence {
                sequence_id: "sequence-b".into(),
                name: "B".into(),
                clip_ids: vec!["video-b".into()],
            },
        ];
        different_sequences.validate().unwrap();
        let before = different_sequences.clone();
        assert_eq!(
            different_sequences
                .assemble_video_ab("video-a", "video-b")
                .unwrap_err(),
            "Place A et B dans la même séquence narrative depuis l’onglet Séquences, puis sélectionne-les à nouveau."
        );
        assert_eq!(different_sequences, before);

        let mut wrong_kind = video_ab_composition(6_000_000, 6_000_000);
        let before = wrong_kind.clone();
        assert_eq!(
            wrong_kind
                .assemble_video_ab("text-a", "video-b")
                .unwrap_err(),
            "Le clip A n’est plus une vidéo de cette composition."
        );
        assert_eq!(wrong_kind, before);

        let mut linked = video_ab_composition(6_000_000, 6_000_000);
        linked.link_clips("video-a", "text-a").unwrap();
        let before = linked.clone();
        assert_eq!(
            linked.assemble_video_ab("video-a", "video-b").unwrap_err(),
            "A ou B appartient à un groupe lié que l’alternance ne peut pas conserver sans modifier les autres clips."
        );
        assert_eq!(linked, before);

        let mut linked_pair = video_ab_composition(6_000_000, 6_000_000);
        linked_pair.link_clips("video-a", "video-b").unwrap();
        let before = linked_pair.clone();
        assert_eq!(
            linked_pair
                .assemble_video_ab("video-a", "video-b")
                .unwrap_err(),
            "A ou B appartient à un groupe lié que l’alternance ne peut pas conserver sans modifier les autres clips."
        );
        assert_eq!(linked_pair, before);
    }

    #[test]
    fn video_ab_checks_clip_limit_before_splitting() {
        let mut composition = video_ab_composition(6_000_000, 6_000_000);
        let existing_clip_count = composition.video_clips.len()
            + composition.image_clips.len()
            + composition.text_clips.len()
            + composition.audio_clips.len();
        let filler_count = MAX_CLIPS - existing_clip_count;
        for index in 0..filler_count {
            composition.text_clips.push(TextClip {
                clip_id: format!("filler-{index}"),
                track_id: "track-text".into(),
                start_us: 20_000_000 + index as i64,
                duration_us: 1,
                text: "x".into(),
                font_size_px: 8.0,
                color_hex: "#FFFFFF".into(),
                x_percent: 50.0,
                y_percent: 50.0,
                alignment: crate::editing_studio::TextAlignment::Center,
                bold: false,
                box_style: None,
            });
        }
        composition.validate().unwrap();
        let before = composition.clone();

        let error = composition
            .assemble_video_ab("video-a", "video-b")
            .unwrap_err();

        assert_eq!(
            error,
            format!(
                "L’alternance demanderait 2 segments supplémentaires et dépasserait la limite de {MAX_CLIPS} clips."
            )
        );
        assert_eq!(composition, before);
    }

    #[test]
    fn clip_disable_toggle_roundtrips_and_follows_split_and_delete() {
        let mut composition = sample_composition();
        assert!(!composition.clip_is_disabled("video-a"));

        composition
            .apply_timeline_edit(&TimelineEdit::SetClipsEnabled {
                clip_ids: vec!["video-a".into(), "audio-a".into()],
                enabled: false,
            })
            .unwrap();
        assert!(composition.clip_is_disabled("video-a"));
        assert!(composition.clip_is_disabled("audio-a"));

        let second_id = composition
            .apply_timeline_edit(&TimelineEdit::Split {
                clip_id: "video-a".into(),
                at_us: 4_000_000,
            })
            .unwrap()
            .expect("une scission renvoie l’identifiant du second segment");
        assert!(composition.clip_is_disabled(&second_id));

        composition
            .apply_timeline_edit(&TimelineEdit::Delete {
                clip_id: "video-a".into(),
                ripple: false,
            })
            .unwrap();
        assert!(
            !composition.disabled_clip_ids.contains("video-a"),
            "un clip supprimé ne doit pas laisser d’état orphelin"
        );
        assert!(composition.clip_is_disabled(&second_id));

        composition
            .apply_timeline_edit(&TimelineEdit::SetClipsEnabled {
                clip_ids: vec!["audio-a".into()],
                enabled: true,
            })
            .unwrap();
        assert!(!composition.clip_is_disabled("audio-a"));
    }

    #[test]
    fn clip_disable_rejects_empty_and_unknown_selection() {
        let mut composition = sample_composition();
        let error = composition
            .apply_timeline_edit(&TimelineEdit::SetClipsEnabled {
                clip_ids: Vec::new(),
                enabled: false,
            })
            .unwrap_err();
        assert_eq!(
            error,
            "Sélectionne au moins un clip pour l’activer ou le désactiver."
        );

        let before = composition.clone();
        let error = composition
            .apply_timeline_edit(&TimelineEdit::SetClipsEnabled {
                clip_ids: vec!["missing-clip".into()],
                enabled: false,
            })
            .unwrap_err();
        assert_eq!(
            error,
            "Un des clips sélectionnés n’existe plus dans ce montage."
        );
        assert_eq!(composition, before);
    }

    #[test]
    fn extract_video_audio_adds_synced_clip_and_silences_source() {
        let mut composition = sample_composition();
        let asset_count = composition.assets.len();

        composition
            .apply_timeline_edit(&TimelineEdit::ExtractVideoAudio {
                video_clip_id: "video-a".into(),
                audio_clip_id: "extracted-a".into(),
                target_track_id: "track-1".into(),
            })
            .unwrap();

        let extracted = composition
            .audio_clips
            .iter()
            .find(|clip| clip.clip_id == "extracted-a")
            .expect("le clip audio extrait existe sur la timeline");
        assert_eq!(extracted.start_us, 2_000_000);
        assert_eq!(extracted.source_in_us, 5_000_000);
        assert_eq!(extracted.duration_us, 4_000_000);
        assert_eq!(composition.assets.len(), asset_count + 1);
        let extracted_asset = composition
            .asset(&extracted.asset_id)
            .expect("le média audio extrait est enregistré");
        assert_eq!(extracted_asset.kind, CompositionAssetKind::Audio);
        assert_eq!(extracted_asset.path, "source.mp4");
        assert!(composition.source_audio_is_muted("video-a"));
    }

    #[test]
    fn extract_video_audio_keeps_the_timeline_slot_of_a_sped_up_clip() {
        let mut composition = sample_composition();
        composition
            .apply_timeline_edit(&TimelineEdit::SetPlaybackRate {
                clip_id: "video-a".into(),
                playback_rate: 2.0,
            })
            .unwrap();
        let video_a = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == "video-a")
            .expect("video-a est toujours présent");
        // Speeding up keeps the consumed source span and halves the timeline duration.
        assert_eq!(video_a.duration_us, 2_000_000);
        let slot_us = (video_a.start_us, video_a.duration_us);

        composition
            .apply_timeline_edit(&TimelineEdit::ExtractVideoAudio {
                video_clip_id: "video-a".into(),
                audio_clip_id: "extracted-a".into(),
                target_track_id: "track-1".into(),
            })
            .unwrap();

        let extracted = composition
            .audio_clips
            .iter()
            .find(|clip| clip.clip_id == "extracted-a")
            .expect("le clip audio extrait existe sur la timeline");
        assert_eq!(extracted.start_us, slot_us.0);
        assert_eq!(extracted.duration_us, slot_us.1);
    }

    #[test]
    fn extract_video_audio_rejects_non_video_and_duplicate_ids() {
        let mut composition = sample_composition();
        let error = composition
            .apply_timeline_edit(&TimelineEdit::ExtractVideoAudio {
                video_clip_id: "audio-a".into(),
                audio_clip_id: "extracted-a".into(),
                target_track_id: "track-1".into(),
            })
            .unwrap_err();
        assert_eq!(error, "Seul un clip vidéo permet d’extraire le son.");

        let error = composition
            .apply_timeline_edit(&TimelineEdit::ExtractVideoAudio {
                video_clip_id: "video-a".into(),
                audio_clip_id: "audio-a".into(),
                target_track_id: "track-1".into(),
            })
            .unwrap_err();
        assert_eq!(
            error,
            "L’identifiant du clip audio extrait est déjà utilisé."
        );
    }

    #[test]
    fn replace_clip_asset_rebinds_only_the_target_clip() {
        let mut composition = sample_composition();
        composition.video_clips.push(VideoClip {
            clip_id: "video-b".into(),
            asset_id: "video-asset".into(),
            track_id: "track-1".into(),
            start_us: 6_000_000,
            source_in_us: 0,
            duration_us: 3_000_000,
        });
        composition.assets.push(CompositionAsset {
            asset_id: "video-short".into(),
            kind: CompositionAssetKind::Video,
            name: "replacement.mp4".into(),
            path: "replacement.mp4".into(),
            sha256: "2".repeat(64),
            duration_us: 10_000_000,
            width: 1920,
            height: 1080,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
        });
        composition.validate().unwrap();

        composition
            .apply_timeline_edit(&TimelineEdit::ReplaceClipAsset {
                clip_id: "video-a".into(),
                new_asset_id: "video-short".into(),
            })
            .unwrap();

        let video_a = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == "video-a")
            .expect("video-a est toujours présent");
        assert_eq!(video_a.asset_id, "video-short");
        assert_eq!(video_a.start_us, 2_000_000);
        assert_eq!(video_a.track_id, "track-1");
        assert_eq!(video_a.duration_us, 4_000_000);
        let video_b = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == "video-b")
            .expect("video-b est toujours présent");
        assert_eq!(
            video_b.asset_id, "video-asset",
            "un clip frère doit garder l’ancien média"
        );
        assert!(composition.asset("video-asset").is_some());
    }

    #[test]
    fn replace_clip_asset_enforces_kind_and_media_bounds() {
        let mut composition = sample_composition();
        composition.assets.push(CompositionAsset {
            asset_id: "video-tiny".into(),
            kind: CompositionAssetKind::Video,
            name: "tiny.mp4".into(),
            path: "tiny.mp4".into(),
            sha256: "3".repeat(64),
            duration_us: 6_000_000,
            width: 1920,
            height: 1080,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
        });

        let error = composition
            .apply_timeline_edit(&TimelineEdit::ReplaceClipAsset {
                clip_id: "text-a".into(),
                new_asset_id: "video-tiny".into(),
            })
            .unwrap_err();
        assert_eq!(
            error,
            "Ce type de clip ne possède pas de fichier média remplaçable."
        );

        let error = composition
            .apply_timeline_edit(&TimelineEdit::ReplaceClipAsset {
                clip_id: "audio-a".into(),
                new_asset_id: "video-tiny".into(),
            })
            .unwrap_err();
        assert_eq!(
            error,
            "Un clip audio doit être remplacé par un fichier audio."
        );

        composition
            .apply_timeline_edit(&TimelineEdit::ReplaceClipAsset {
                clip_id: "video-a".into(),
                new_asset_id: "video-tiny".into(),
            })
            .unwrap();
        let video_a = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == "video-a")
            .expect("video-a est toujours présent");
        // The source offset 5 s plus the original 4 s would overshoot a 6 s file.
        assert_eq!(video_a.source_in_us, 5_000_000);
        assert_eq!(video_a.duration_us, 1_000_000);
    }

    #[test]
    fn replace_clip_asset_scales_the_slot_with_the_playback_rate() {
        fn with_short_rush() -> Composition {
            let mut composition = sample_composition();
            composition.assets.push(CompositionAsset {
                asset_id: "video-short".into(),
                kind: CompositionAssetKind::Video,
                name: "short.mp4".into(),
                path: "short.mp4".into(),
                sha256: "4".repeat(64),
                duration_us: 6_000_000,
                width: 1920,
                height: 1080,
                fps_num: 30,
                fps_den: 1,
                waveform_path: None,
            });
            composition
        }
        let replace = TimelineEdit::ReplaceClipAsset {
            clip_id: "video-a".into(),
            new_asset_id: "video-short".into(),
        };

        // Half speed: the 4 s of consumed source now occupy 8 s, and the single remaining
        // second of the replacement file only covers 2 s of slow-motion picture.
        let mut slowed = with_short_rush();
        slowed
            .apply_timeline_edit(&TimelineEdit::SetPlaybackRate {
                clip_id: "video-a".into(),
                playback_rate: 0.5,
            })
            .unwrap();
        assert_eq!(
            slowed
                .video_clips
                .iter()
                .find(|clip| clip.clip_id == "video-a")
                .expect("video-a est toujours présent")
                .duration_us,
            8_000_000
        );
        slowed.apply_timeline_edit(&replace).unwrap();
        assert_eq!(
            slowed
                .video_clips
                .iter()
                .find(|clip| clip.clip_id == "video-a")
                .expect("video-a est toujours présent")
                .duration_us,
            2_000_000
        );

        // Double speed: the same remaining second only covers half a second of timeline.
        let mut sped = with_short_rush();
        sped.apply_timeline_edit(&TimelineEdit::SetPlaybackRate {
            clip_id: "video-a".into(),
            playback_rate: 2.0,
        })
        .unwrap();
        sped.apply_timeline_edit(&replace).unwrap();
        assert_eq!(
            sped.video_clips
                .iter()
                .find(|clip| clip.clip_id == "video-a")
                .expect("video-a est toujours présent")
                .duration_us,
            500_000
        );
    }

    #[test]
    fn assemble_video_ab_timeline_edit_applies_and_validates_atomically() {
        let mut composition = video_ab_composition(6_000_000, 6_000_000);
        let edit: TimelineEdit = serde_json::from_value(serde_json::json!({
            "action": "assemble_video_ab",
            "clip_a_id": "video-a",
            "clip_b_id": "video-b",
            "pattern": "regular",
            "duration_a_us": 3_000_000_i64,
            "duration_b_us": 3_000_000_i64,
            "audio_mode": "keep_audio_a"
        }))
        .unwrap();

        let first_id = composition.apply_timeline_edit(&edit).unwrap();
        assert!(first_id.is_some());
        assert_eq!(composition.video_clips.len(), 4);
        assert!(composition.validate().is_ok());

        let snapshot_before_fail = composition.clone();
        let bad_edit: TimelineEdit = serde_json::from_value(serde_json::json!({
            "action": "assemble_video_ab",
            "clip_a_id": "video-a",
            "clip_b_id": "video-a"
        }))
        .unwrap();
        assert!(composition.apply_timeline_edit(&bad_edit).is_err());
        assert_eq!(composition, snapshot_before_fail);
    }
}

#[cfg(test)]
#[path = "timeline_edit_lot2_tests.rs"]
mod lot2_tests;

#[cfg(test)]
#[path = "timeline_edit_lot3_tests.rs"]
mod lot3_tests;
