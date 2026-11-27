//! Durable image-sequencer data and deterministic slot timing for the composition timeline.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

use super::composition::{
    Composition, CompositionAssetKind, MAX_CLIPS, MAX_COMPOSITION_DURATION_US,
};

pub const DEFAULT_SEQUENCER_CADENCE_US: i64 = 500_000;
pub const MIN_SEQUENCER_CADENCE_US: i64 = 250_000;
pub const MAX_SEQUENCER_CADENCE_US: i64 = 3_000_000;

/// Layout applied by the image-sequencer renderer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SequencerLayout {
    #[default]
    FullBleed,
    DetailPair,
    CollageThree,
    SplitCompare,
    Filmstrip,
    AnnotatedCard,
    TimelineAxis,
    ProofStats,
    RevealCta,
}

/// Rule used to distribute the container duration across its ordered slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SequencerPacingMode {
    #[default]
    FixedCadence,
    EqualDuration,
    VoiceSync,
    MarkerSync,
}

/// Image framing for a sequencer slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SequencerCropMode {
    #[default]
    Cover,
    Contain,
}

/// One ordered image occurrence inside an image-sequencer container.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SequencerSlot {
    pub slot_id: String,
    pub index: usize,
    pub asset_id: Option<String>,
    #[serde(default)]
    pub custom_label: String,
    pub duration_us: i64,
    #[serde(default)]
    pub crop_mode: SequencerCropMode,
    #[serde(default)]
    pub manual_timing: bool,
}

impl SequencerSlot {
    pub fn new(
        slot_id: impl Into<String>,
        index: usize,
        asset_id: Option<String>,
        duration_us: i64,
    ) -> Self {
        Self {
            slot_id: slot_id.into(),
            index,
            asset_id,
            custom_label: String::new(),
            duration_us,
            crop_mode: SequencerCropMode::Cover,
            manual_timing: false,
        }
    }
}

/// Macro timeline instance containing the ordered image slots.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImageSequencerInstance {
    pub instance_id: String,
    pub track_id: String,
    pub start_us: i64,
    pub duration_us: i64,
    #[serde(default)]
    pub layout: SequencerLayout,
    #[serde(default)]
    pub pacing_mode: SequencerPacingMode,
    #[serde(default = "default_sequencer_cadence")]
    pub cadence_us: i64,
    #[serde(default = "default_motion_style")]
    pub motion_style: String,
    #[serde(default = "default_transition_style")]
    pub transition_style: String,
    #[serde(default = "default_effect_style")]
    pub effect_style: String,
    #[serde(default = "default_accent_color")]
    pub accent_color: String,
    #[serde(default = "default_is_collapsed")]
    pub is_collapsed: bool,
    #[serde(default)]
    pub slots: Vec<SequencerSlot>,
}

impl ImageSequencerInstance {
    pub fn new(
        instance_id: impl Into<String>,
        track_id: impl Into<String>,
        start_us: i64,
        duration_us: i64,
        slots: Vec<SequencerSlot>,
    ) -> Self {
        Self {
            instance_id: instance_id.into(),
            track_id: track_id.into(),
            start_us,
            duration_us,
            layout: SequencerLayout::default(),
            pacing_mode: SequencerPacingMode::default(),
            cadence_us: DEFAULT_SEQUENCER_CADENCE_US,
            motion_style: default_motion_style(),
            transition_style: default_transition_style(),
            effect_style: default_effect_style(),
            accent_color: default_accent_color(),
            is_collapsed: true,
            slots,
        }
    }

    pub(crate) fn has_assigned_images(&self) -> bool {
        self.slots.iter().any(|slot| slot.asset_id.is_some())
    }
}

fn default_sequencer_cadence() -> i64 {
    DEFAULT_SEQUENCER_CADENCE_US
}

fn default_motion_style() -> String {
    "none".to_owned()
}

fn default_transition_style() -> String {
    "none".to_owned()
}

fn default_effect_style() -> String {
    "none".to_owned()
}

fn default_accent_color() -> String {
    "#EF476F".to_owned()
}

fn default_is_collapsed() -> bool {
    true
}

impl Composition {
    /// Checks structural references and timeline bounds for all macro sequencers.
    pub(crate) fn validate_image_sequencers(&self) -> Result<(), String> {
        if self.image_sequencers.len() > MAX_CLIPS {
            return Err("La composition dépasse la limite de séquenceurs d’images.".into());
        }

        let track_ids = self
            .tracks
            .iter()
            .map(|track| track.track_id.as_str())
            .collect::<HashSet<_>>();
        let image_asset_ids = self
            .assets
            .iter()
            .filter(|asset| asset.kind == CompositionAssetKind::Image)
            .map(|asset| asset.asset_id.as_str())
            .collect::<HashSet<_>>();
        let clip_ids = self
            .video_clips
            .iter()
            .map(|clip| clip.clip_id.as_str())
            .chain(self.image_clips.iter().map(|clip| clip.clip_id.as_str()))
            .chain(self.text_clips.iter().map(|clip| clip.clip_id.as_str()))
            .chain(self.quiz_clips.iter().map(|clip| clip.clip_id.as_str()))
            .chain(self.audio_clips.iter().map(|clip| clip.clip_id.as_str()))
            .collect::<HashSet<_>>();

        let mut instance_ids = HashSet::with_capacity(self.image_sequencers.len());
        for instance in &self.image_sequencers {
            if instance.instance_id.trim().is_empty()
                || instance.instance_id.len() > 120
                || !instance_ids.insert(instance.instance_id.as_str())
                || clip_ids.contains(instance.instance_id.as_str())
            {
                return Err(
                    "Chaque séquenceur doit avoir un identifiant unique et non vide.".into(),
                );
            }
            if !track_ids.contains(instance.track_id.as_str()) {
                return Err(format!(
                    "Le séquenceur {} référence une piste absente.",
                    instance.instance_id
                ));
            }
            let end_us = instance
                .start_us
                .checked_add(instance.duration_us)
                .ok_or("La plage du séquenceur dépasse les limites temporelles.")?;
            if instance.start_us < 0
                || instance.duration_us <= 0
                || end_us > MAX_COMPOSITION_DURATION_US
            {
                return Err("La plage du séquenceur est invalide.".into());
            }
            if !(MIN_SEQUENCER_CADENCE_US..=MAX_SEQUENCER_CADENCE_US).contains(&instance.cadence_us)
            {
                return Err(
                    "La cadence du séquenceur doit être comprise entre 0,25 et 3 secondes.".into(),
                );
            }
            if !valid_style(&instance.motion_style)
                || !valid_style(&instance.transition_style)
                || !valid_style(&instance.effect_style)
            {
                return Err(
                    "Les styles du séquenceur doivent être des identifiants courts non vides."
                        .into(),
                );
            }
            if !valid_hex_color(&instance.accent_color) {
                return Err(
                    "La couleur d’accent du séquenceur doit utiliser le format #RRGGBB.".into(),
                );
            }
            if instance.slots.len() > MAX_CLIPS {
                return Err("Un séquenceur ne peut pas contenir plus de 10 000 slots.".into());
            }

            let mut slot_ids = HashSet::with_capacity(instance.slots.len());
            let mut slot_duration_us = 0_i64;
            for (index, slot) in instance.slots.iter().enumerate() {
                if slot.slot_id.trim().is_empty()
                    || slot.slot_id.len() > 120
                    || !slot_ids.insert(slot.slot_id.as_str())
                    || slot.index != index
                {
                    return Err(format!(
                        "Les slots du séquenceur {} doivent conserver un ordre et des identifiants uniques.",
                        instance.instance_id
                    ));
                }
                if slot.duration_us <= 0 || slot.duration_us > MAX_COMPOSITION_DURATION_US {
                    return Err(format!("La durée du slot {} est invalide.", slot.slot_id));
                }
                slot_duration_us = slot_duration_us
                    .checked_add(slot.duration_us)
                    .ok_or("La durée cumulée des slots dépasse les limites temporelles.")?;
                if let Some(asset_id) = slot.asset_id.as_deref()
                    && !image_asset_ids.contains(asset_id)
                {
                    return Err(format!(
                        "Le slot {} référence une image absente ou non image.",
                        slot.slot_id
                    ));
                }
                if slot.custom_label.len() > 120 {
                    return Err(format!(
                        "Le libellé du slot {} dépasse 120 caractères.",
                        slot.slot_id
                    ));
                }
            }
            if !instance.slots.is_empty() && slot_duration_us != instance.duration_us {
                return Err(format!(
                    "La somme des slots du séquenceur {} doit correspondre à la durée de son conteneur.",
                    instance.instance_id
                ));
            }
        }
        Ok(())
    }

    /// Resets unrendered legacy sequencer style presets back to static `"none"`
    /// so saved compositions remain playable and exportable across all engines.
    pub(crate) fn normalize_legacy_sequencer_styles(&mut self) -> bool {
        let mut changed = false;
        for instance in &mut self.image_sequencers {
            if instance.motion_style != "none" {
                instance.motion_style = "none".to_owned();
                changed = true;
            }
            if instance.transition_style != "none" {
                instance.transition_style = "none".to_owned();
                changed = true;
            }
            if instance.effect_style != "none" {
                instance.effect_style = "none".to_owned();
                changed = true;
            }
        }
        changed
    }

    /// Accepts the static layouts currently projected by both the native reader and Pixi.
    pub fn validate_render_support(&self) -> Result<(), String> {
        for instance in &self.image_sequencers {
            if !matches!(
                instance.layout,
                SequencerLayout::FullBleed
                    | SequencerLayout::DetailPair
                    | SequencerLayout::CollageThree
                    | SequencerLayout::SplitCompare
                    | SequencerLayout::Filmstrip
                    | SequencerLayout::AnnotatedCard
                    | SequencerLayout::TimelineAxis
            ) {
                return Err(format!(
                    "Le layout {:?} n’est pas encore rendu par le lecteur et les exporteurs.",
                    instance.layout
                ));
            }
            if instance.slots.is_empty() {
                return Err("Un séquenceur rendu doit contenir au moins un slot.".into());
            }
            if instance.motion_style != "none"
                || instance.transition_style != "none"
                || instance.effect_style != "none"
            {
                return Err(
                    "Les mouvements, transitions et effets du séquenceur ne sont pas encore rendus; choisis le style statique."
                        .into(),
                );
            }
        }
        Ok(())
    }

    /// Adds one validated macro instance without partially changing the composition.
    pub fn add_image_sequencer(&mut self, instance: ImageSequencerInstance) -> Result<(), String> {
        let mut candidate = self.clone();
        candidate.image_sequencers.push(instance);
        candidate.validate()?;
        *self = candidate;
        Ok(())
    }

    /// Removes one macro instance by identity.
    pub fn remove_image_sequencer(&mut self, instance_id: &str) -> Result<(), String> {
        let mut candidate = self.clone();
        let index = candidate
            .image_sequencers
            .iter()
            .position(|instance| instance.instance_id == instance_id)
            .ok_or("Le séquenceur ciblé n’existe pas dans cette composition.")?;
        candidate.image_sequencers.remove(index);
        candidate.validate()?;
        *self = candidate;
        Ok(())
    }

    /// Applies a slot edit transactionally; invalid references leave the source untouched.
    pub fn update_sequencer_slot<F>(
        &mut self,
        instance_id: &str,
        slot_index: usize,
        update: F,
    ) -> Result<(), String>
    where
        F: FnOnce(&mut SequencerSlot),
    {
        let mut candidate = self.clone();
        let instance = candidate
            .image_sequencers
            .iter_mut()
            .find(|instance| instance.instance_id == instance_id)
            .ok_or("Le séquenceur ciblé n’existe pas dans cette composition.")?;
        let slot = instance
            .slots
            .get_mut(slot_index)
            .ok_or("Le slot ciblé n’existe pas dans ce séquenceur.")?;
        update(slot);
        candidate.validate()?;
        *self = candidate;
        Ok(())
    }

    /// Clears slot references before an image asset is removed; slots remain editable placeholders.
    pub fn clear_image_sequencer_asset_references(
        &mut self,
        asset_id: &str,
    ) -> Result<usize, String> {
        let mut candidate = self.clone();
        let mut cleared = 0;
        for slot in candidate
            .image_sequencers
            .iter_mut()
            .flat_map(|instance| instance.slots.iter_mut())
        {
            if slot.asset_id.as_deref() == Some(asset_id) {
                slot.asset_id = None;
                cleared += 1;
            }
        }
        if cleared > 0 {
            candidate.validate()?;
            *self = candidate;
        }
        Ok(cleared)
    }

    /// Removes containers targeting a track that is being deleted.
    pub fn remove_image_sequencers_for_track(&mut self, track_id: &str) -> Result<usize, String> {
        let mut candidate = self.clone();
        let before = candidate.image_sequencers.len();
        candidate
            .image_sequencers
            .retain(|instance| instance.track_id != track_id);
        let removed = before - candidate.image_sequencers.len();
        if removed > 0 {
            candidate.validate()?;
            *self = candidate;
        }
        Ok(removed)
    }

    /// Recalculates one instance using absolute timeline cue positions supplied by its caller.
    /// VoiceSync expects voice-pause boundaries; MarkerSync expects timeline marker positions.
    pub fn recalculate_image_sequencer_timing(
        &mut self,
        instance_id: &str,
        cues: &[i64],
    ) -> Result<(), String> {
        let mut candidate = self.clone();
        let instance = candidate
            .image_sequencers
            .iter_mut()
            .find(|instance| instance.instance_id == instance_id)
            .ok_or("Le séquenceur ciblé n’existe pas dans cette composition.")?;
        recalculate_sequencer_timing(instance, cues)?;
        candidate.validate()?;
        *self = candidate;
        Ok(())
    }
}

/// Recalculates slot durations without mutating the instance when inputs are invalid.
/// Cue positions are absolute composition timecodes and are only used by sync modes.
pub fn recalculate_sequencer_timing(
    instance: &mut ImageSequencerInstance,
    cues: &[i64],
) -> Result<(), String> {
    if cues.len() > MAX_CLIPS {
        return Err("Le pacing ne peut pas traiter plus de 10 000 repères à la fois.".into());
    }
    validate_timing_range(instance)?;
    if instance.slots.is_empty() {
        return Ok(());
    }

    let durations = match instance.pacing_mode {
        SequencerPacingMode::FixedCadence => fixed_cadence_durations(instance)?,
        SequencerPacingMode::EqualDuration => equal_duration_durations(instance)?,
        SequencerPacingMode::VoiceSync | SequencerPacingMode::MarkerSync => {
            let base_durations = equal_duration_durations(instance)?;
            cue_aligned_durations(instance, cues, &base_durations)?
        }
    };

    if durations.iter().any(|duration| *duration <= 0) {
        return Err("Le pacing doit attribuer une durée positive à chaque slot.".into());
    }
    let total_us = durations.iter().try_fold(0_i64, |sum, duration| {
        sum.checked_add(*duration)
            .ok_or("La durée cumulée des slots dépasse les limites temporelles.")
    })?;
    if !instance.slots.is_empty() && total_us != instance.duration_us {
        return Err(
            "La somme recalculée des slots doit correspondre à la durée du séquenceur.".into(),
        );
    }

    for (slot, duration_us) in instance.slots.iter_mut().zip(durations) {
        if !slot.manual_timing {
            slot.duration_us = duration_us;
        }
    }
    Ok(())
}

fn validate_timing_range(instance: &ImageSequencerInstance) -> Result<(), String> {
    let end_us = instance
        .start_us
        .checked_add(instance.duration_us)
        .ok_or("La plage du séquenceur dépasse les limites temporelles.")?;
    if instance.start_us < 0 || instance.duration_us <= 0 || end_us > MAX_COMPOSITION_DURATION_US {
        return Err("La plage du séquenceur est invalide.".into());
    }
    if instance
        .slots
        .iter()
        .any(|slot| slot.manual_timing && slot.duration_us <= 0)
    {
        return Err("Un slot à durée manuelle doit conserver une durée positive.".into());
    }
    Ok(())
}

fn fixed_cadence_durations(instance: &ImageSequencerInstance) -> Result<Vec<i64>, String> {
    if !(MIN_SEQUENCER_CADENCE_US..=MAX_SEQUENCER_CADENCE_US).contains(&instance.cadence_us) {
        return Err("La cadence doit être comprise entre 0,25 et 3 secondes.".into());
    }
    let (mut durations, automatic_indices, remaining_us) = timing_budget(instance)?;
    if automatic_indices.is_empty() {
        return Ok(durations);
    }
    if remaining_us < automatic_indices.len() as i64 {
        return Err("La durée du conteneur est trop courte pour ses slots automatiques.".into());
    }

    let cadence_total = instance
        .cadence_us
        .checked_mul(automatic_indices.len() as i64)
        .ok_or("La cadence dépasse les limites temporelles.")?;
    if cadence_total <= remaining_us {
        for index in &automatic_indices {
            durations[*index] = instance.cadence_us;
        }
        let last = *automatic_indices.last().expect("automatic slot exists");
        durations[last] += remaining_us - cadence_total;
    } else {
        distribute_evenly(&mut durations, &automatic_indices, remaining_us);
    }
    Ok(durations)
}

fn equal_duration_durations(instance: &ImageSequencerInstance) -> Result<Vec<i64>, String> {
    let (mut durations, automatic_indices, remaining_us) = timing_budget(instance)?;
    if automatic_indices.is_empty() {
        return Ok(durations);
    }
    if remaining_us < automatic_indices.len() as i64 {
        return Err("La durée du conteneur est trop courte pour ses slots automatiques.".into());
    }
    distribute_evenly(&mut durations, &automatic_indices, remaining_us);
    Ok(durations)
}

fn timing_budget(instance: &ImageSequencerInstance) -> Result<(Vec<i64>, Vec<usize>, i64), String> {
    let durations = instance
        .slots
        .iter()
        .map(|slot| {
            if slot.manual_timing {
                slot.duration_us
            } else {
                0
            }
        })
        .collect::<Vec<_>>();
    let automatic_indices = instance
        .slots
        .iter()
        .enumerate()
        .filter_map(|(index, slot)| (!slot.manual_timing).then_some(index))
        .collect::<Vec<_>>();
    let manual_duration_us = durations.iter().try_fold(0_i64, |sum, duration| {
        sum.checked_add(*duration)
            .ok_or("La durée manuelle cumulée dépasse les limites temporelles.")
    })?;
    let remaining_us = instance
        .duration_us
        .checked_sub(manual_duration_us)
        .filter(|remaining| *remaining >= 0)
        .ok_or("Les slots manuels dépassent la durée du séquenceur.")?;
    Ok((durations, automatic_indices, remaining_us))
}

fn distribute_evenly(durations: &mut [i64], indices: &[usize], total_us: i64) {
    let divisor = indices.len() as i64;
    let base_us = total_us / divisor;
    let extra_us = total_us % divisor;
    for (position, index) in indices.iter().enumerate() {
        durations[*index] = base_us + if (position as i64) < extra_us { 1 } else { 0 };
    }
}

fn cue_aligned_durations(
    instance: &ImageSequencerInstance,
    cues: &[i64],
    base_durations: &[i64],
) -> Result<Vec<i64>, String> {
    let (mut durations, automatic_indices, _) = timing_budget(instance)?;
    if automatic_indices.is_empty() || cues.is_empty() {
        return Ok(base_durations.to_vec());
    }

    let last_automatic_index = *automatic_indices.last().expect("automatic slot exists");
    let end_us = instance.start_us + instance.duration_us;
    let mut sorted_cues = cues
        .iter()
        .copied()
        .filter(|cue| *cue > instance.start_us && *cue < end_us)
        .collect::<Vec<_>>();
    sorted_cues.sort_unstable();
    sorted_cues.dedup();
    if sorted_cues.is_empty() {
        return Ok(base_durations.to_vec());
    }

    let mut manual_suffix_us = vec![0_i64; instance.slots.len() + 1];
    let mut automatic_suffix_count = vec![0_usize; instance.slots.len() + 1];
    for index in (0..instance.slots.len()).rev() {
        let slot = &instance.slots[index];
        manual_suffix_us[index] = manual_suffix_us[index + 1]
            .checked_add(if slot.manual_timing {
                slot.duration_us
            } else {
                0
            })
            .ok_or("La durée manuelle cumulée dépasse les limites temporelles.")?;
        automatic_suffix_count[index] =
            automatic_suffix_count[index + 1] + if slot.manual_timing { 0 } else { 1 };
    }

    let mut cursor_us = instance.start_us;
    for (index, slot) in instance.slots.iter().enumerate() {
        if slot.manual_timing {
            durations[index] = slot.duration_us;
            cursor_us = cursor_us
                .checked_add(slot.duration_us)
                .ok_or("La durée des slots dépasse les limites temporelles.")?;
            continue;
        }

        let manual_after_us = manual_suffix_us[index + 1];
        let automatic_after = automatic_suffix_count[index + 1];

        if index == last_automatic_index {
            durations[index] = end_us
                .checked_sub(cursor_us)
                .and_then(|remaining| remaining.checked_sub(manual_after_us))
                .ok_or("Les slots ne tiennent pas dans la durée du séquenceur.")?;
            cursor_us = cursor_us
                .checked_add(durations[index])
                .ok_or("La durée des slots dépasse les limites temporelles.")?;
            continue;
        }

        let minimum_after_us = manual_after_us
            .checked_add(automatic_after as i64)
            .ok_or("La durée minimale des slots dépasse les limites temporelles.")?;
        let min_boundary_us = cursor_us
            .checked_add(1)
            .ok_or("La durée des slots dépasse les limites temporelles.")?;
        let max_boundary_us = end_us
            .checked_sub(minimum_after_us)
            .ok_or("Les slots ne tiennent pas dans la durée du séquenceur.")?;
        if min_boundary_us > max_boundary_us {
            return Err("La durée du conteneur est trop courte pour ses slots.".into());
        }
        let target_boundary_us = cursor_us
            .checked_add(base_durations[index])
            .unwrap_or(max_boundary_us)
            .clamp(min_boundary_us, max_boundary_us);
        let selected_boundary_us = nearest_cue(
            &sorted_cues,
            min_boundary_us,
            max_boundary_us,
            target_boundary_us,
        )
        .unwrap_or(target_boundary_us);
        durations[index] = selected_boundary_us - cursor_us;
        cursor_us = selected_boundary_us;
    }
    Ok(durations)
}

fn nearest_cue(cues: &[i64], min_us: i64, max_us: i64, target_us: i64) -> Option<i64> {
    let first = cues.partition_point(|cue| *cue < min_us);
    let end = cues.partition_point(|cue| *cue <= max_us);
    let candidates = &cues[first..end];
    if candidates.is_empty() {
        return None;
    }
    let insertion = candidates.partition_point(|cue| *cue < target_us);
    let before = insertion.checked_sub(1).map(|index| candidates[index]);
    let after = candidates.get(insertion).copied();
    [before, after]
        .into_iter()
        .flatten()
        .min_by_key(|cue| cue.abs_diff(target_us))
}

fn valid_style(value: &str) -> bool {
    !value.trim().is_empty()
        && value.len() <= 80
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
}

fn valid_hex_color(value: &str) -> bool {
    value.len() == 7
        && value.starts_with('#')
        && value[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn slot(index: usize, duration_us: i64) -> SequencerSlot {
        SequencerSlot::new(format!("slot-{index}"), index, None, duration_us)
    }

    fn sequencer(duration_us: i64, slot_count: usize) -> ImageSequencerInstance {
        ImageSequencerInstance::new(
            "sequencer-1",
            "track-1",
            0,
            duration_us,
            (0..slot_count).map(|index| slot(index, 500_000)).collect(),
        )
    }

    #[test]
    fn decomposition_requires_at_least_one_assigned_image() {
        let empty = sequencer(1_000_000, 2);
        assert!(!empty.has_assigned_images());

        let mut populated = sequencer(1_000_000, 2);
        populated.slots[1].asset_id = Some("asset-image".to_owned());
        assert!(populated.has_assigned_images());
    }

    fn composition() -> Composition {
        Composition::blank("project", "Séquenceur de test")
    }

    #[test]
    fn fixed_cadence_uses_cadence_and_stretches_the_last_automatic_slot() {
        let mut instance = sequencer(2_600_000, 3);

        recalculate_sequencer_timing(&mut instance, &[]).unwrap();

        assert_eq!(
            instance
                .slots
                .iter()
                .map(|slot| slot.duration_us)
                .collect::<Vec<_>>(),
            vec![500_000, 500_000, 1_600_000]
        );
    }

    #[test]
    fn equal_duration_preserves_manual_slots_and_distributes_the_remainder() {
        let mut instance = sequencer(10_000_000, 3);
        instance.pacing_mode = SequencerPacingMode::EqualDuration;
        instance.slots[0].manual_timing = true;
        instance.slots[0].duration_us = 4_000_000;

        recalculate_sequencer_timing(&mut instance, &[]).unwrap();

        assert_eq!(
            instance
                .slots
                .iter()
                .map(|slot| slot.duration_us)
                .collect::<Vec<_>>(),
            vec![4_000_000, 3_000_000, 3_000_000]
        );
    }

    #[test]
    fn voice_and_marker_cues_snap_automatic_boundaries_in_timeline_order() {
        for mode in [
            SequencerPacingMode::VoiceSync,
            SequencerPacingMode::MarkerSync,
        ] {
            let mut instance = sequencer(10_000_000, 3);
            instance.pacing_mode = mode;

            recalculate_sequencer_timing(&mut instance, &[2_500_000, 6_000_000]).unwrap();

            assert_eq!(instance.slots[0].duration_us, 2_500_000);
            assert_eq!(instance.slots[1].duration_us, 3_500_000);
            assert_eq!(instance.slots[2].duration_us, 4_000_000);
        }
    }

    #[test]
    fn voice_sync_without_cues_falls_back_to_equal_distribution() {
        let mut instance = sequencer(1_000_000, 3);
        instance.pacing_mode = SequencerPacingMode::VoiceSync;

        recalculate_sequencer_timing(&mut instance, &[]).unwrap();

        assert_eq!(
            instance
                .slots
                .iter()
                .map(|slot| slot.duration_us)
                .collect::<Vec<_>>(),
            vec![333_334, 333_333, 333_333]
        );
    }

    #[test]
    fn invalid_manual_budget_leaves_timing_unchanged() {
        let mut instance = sequencer(1_000_000, 2);
        instance.pacing_mode = SequencerPacingMode::EqualDuration;
        instance.slots[0].manual_timing = true;
        instance.slots[0].duration_us = 1_000_001;
        let before = instance.clone();

        assert!(recalculate_sequencer_timing(&mut instance, &[]).is_err());
        assert_eq!(instance, before);
    }

    #[test]
    fn composition_mutations_validate_transactionally() {
        let mut composition = composition();
        let instance = sequencer(1_500_000, 3);
        composition.add_image_sequencer(instance.clone()).unwrap();
        assert_eq!(composition.duration_us(), 1_500_000);
        assert!(composition.validate_render_support().is_ok());

        let before = composition.clone();
        assert!(composition.add_image_sequencer(instance).is_err());
        assert_eq!(composition, before);

        assert!(
            composition
                .update_sequencer_slot("sequencer-1", 0, |slot| {
                    slot.index = 7;
                })
                .is_err()
        );
        assert_eq!(composition, before);

        composition
            .update_sequencer_slot("sequencer-1", 0, |slot| {
                slot.custom_label = "Hero".into();
            })
            .unwrap();
        assert_eq!(
            composition.image_sequencers[0].slots[0].custom_label,
            "Hero"
        );
        composition.remove_image_sequencer("sequencer-1").unwrap();
        assert!(composition.image_sequencers.is_empty());
        assert!(composition.validate_render_support().is_ok());
    }

    #[test]
    fn render_support_rejects_layouts_and_styles_without_a_renderer() {
        let mut layout_composition = composition();
        let mut instance = sequencer(1_500_000, 3);
        instance.layout = SequencerLayout::ProofStats;
        layout_composition.add_image_sequencer(instance).unwrap();
        assert!(layout_composition.validate_render_support().is_err());

        let mut style_composition = composition();
        let mut instance = sequencer(1_500_000, 3);
        instance.motion_style = "cinematic_push".into();
        style_composition.add_image_sequencer(instance).unwrap();
        assert!(style_composition.validate_render_support().is_err());
    }

    #[test]
    fn sequencer_instances_participate_in_shared_clip_queries() {
        let mut composition = composition();
        composition
            .add_image_sequencer(sequencer(1_500_000, 3))
            .unwrap();

        assert!(composition.clip_exists("sequencer-1"));
        assert_eq!(
            composition.clip_timing_on_track("sequencer-1"),
            Some((0, 1_500_000, "track-1")),
        );
        assert_eq!(
            composition.track_id_for_clip("sequencer-1"),
            Some("track-1")
        );
        assert!(composition.track_has_clips("track-1"));
        assert_eq!(composition.duration_us(), 1_500_000);
        composition.validate().unwrap();
    }

    #[test]
    fn asset_and_track_removal_helpers_preserve_sequencer_references() {
        let mut composition = composition();
        composition
            .assets
            .push(super::super::composition::CompositionAsset {
                asset_id: "image-1".into(),
                kind: CompositionAssetKind::Image,
                name: "image.png".into(),
                path: "C:/fixture/image.png".into(),
                sha256: "a".repeat(64),
                duration_us: 1_000_000,
                width: 1280,
                height: 720,
                fps_num: 0,
                fps_den: 1,
                waveform_path: None,
            });
        let mut instance = sequencer(1_500_000, 3);
        instance.slots[0].asset_id = Some("image-1".into());
        composition.add_image_sequencer(instance).unwrap();

        assert_eq!(
            composition
                .clear_image_sequencer_asset_references("image-1")
                .unwrap(),
            1
        );
        assert_eq!(composition.image_sequencers[0].slots[0].asset_id, None);
        assert_eq!(
            composition
                .remove_image_sequencers_for_track("track-1")
                .unwrap(),
            1
        );
        assert!(composition.image_sequencers.is_empty());
        assert!(composition.validate().is_ok());
    }

    #[test]
    fn deleting_a_referenced_track_or_asset_is_rejected_before_commit() {
        let mut composition = composition();
        composition
            .assets
            .push(super::super::composition::CompositionAsset {
                asset_id: "image-1".into(),
                kind: CompositionAssetKind::Image,
                name: "image.png".into(),
                path: "C:/fixture/image.png".into(),
                sha256: "a".repeat(64),
                duration_us: 1_000_000,
                width: 1280,
                height: 720,
                fps_num: 0,
                fps_den: 1,
                waveform_path: None,
            });
        let mut instance = sequencer(1_500_000, 3);
        instance.slots[0].asset_id = Some("image-1".into());
        composition.add_image_sequencer(instance).unwrap();
        let before = composition.clone();

        let mut without_track = composition.clone();
        without_track.tracks.clear();
        assert!(without_track.validate().is_err());

        let mut without_asset = composition.clone();
        without_asset.assets.clear();
        assert!(without_asset.validate().is_err());

        // TimelineEdit's candidate-then-validate contract must not commit either failure.
        assert_eq!(composition, before);
    }

    #[test]
    fn pruning_empty_template_tracks_keeps_a_sequencer_track() {
        let mut composition = composition();
        composition.tracks[0].name = "template/image-sequencer".into();
        composition
            .add_image_sequencer(sequencer(1_500_000, 3))
            .unwrap();

        assert!(composition.track_has_clips("track-1"));
        composition.prune_empty_template_tracks();

        assert_eq!(composition.tracks.len(), 1);
        assert_eq!(composition.tracks[0].track_id, "track-1");
    }

    #[test]
    fn schema_12_migrates_and_missing_field_defaults_empty() {
        let composition = composition();
        let mut value = serde_json::to_value(composition).unwrap();
        value["schema_version"] = json!(12);
        value.as_object_mut().unwrap().remove("image_sequencers");
        let mut restored: Composition = serde_json::from_value(value).unwrap();

        restored.migrate_legacy_schema().unwrap();

        assert_eq!(
            restored.schema_version,
            super::super::composition::COMPOSITION_SCHEMA_VERSION
        );
        assert!(restored.image_sequencers.is_empty());
        assert!(restored.validate().is_ok());
    }

    #[test]
    fn schema_12_migration_preserves_a_populated_sequencer_collection() {
        let mut composition = composition();
        composition
            .add_image_sequencer(sequencer(1_500_000, 3))
            .unwrap();
        let mut value = serde_json::to_value(composition.clone()).unwrap();
        value["schema_version"] = json!(12);
        let mut restored: Composition = serde_json::from_value(value).unwrap();

        restored.migrate_legacy_schema().unwrap();

        assert_eq!(restored.image_sequencers, composition.image_sequencers);
        assert_eq!(
            restored.schema_version,
            super::super::composition::COMPOSITION_SCHEMA_VERSION
        );
        assert!(restored.validate().is_ok());
    }

    #[test]
    fn schema_13_migration_normalizes_legacy_unrendered_sequencer_styles() {
        let mut composition = composition();
        let mut instance = sequencer(1_500_000, 3);
        instance.motion_style = "cinematic_push".into();
        instance.transition_style = "soft_dissolve".into();
        instance.effect_style = "story_contrast".into();
        composition.add_image_sequencer(instance).unwrap();
        assert!(composition.validate_render_support().is_err());

        composition.migrate_legacy_schema().unwrap();

        let migrated = &composition.image_sequencers[0];
        assert_eq!(migrated.motion_style, "none");
        assert_eq!(migrated.transition_style, "none");
        assert_eq!(migrated.effect_style, "none");
        assert!(composition.validate_render_support().is_ok());
    }
}
