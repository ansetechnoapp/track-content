//! Atomic `Composition` mutations for template instances (gabarits) and their
//! components.
//!
//! The Studio editor and `TimelineEdit` share these methods so the collapse,
//! isolation, extraction and removal rules exist only once. Every method works
//! on a candidate copy, validates it and only then publishes it.

use std::collections::HashSet;

use super::{Composition, TimelineEdit};

/// Clip IDs of one component track that belong to the instance.
fn component_member_clip_ids(
    composition: &Composition,
    instance_id: &str,
    track_id: &str,
) -> Result<Vec<String>, String> {
    let instance = composition
        .template_instances
        .iter()
        .find(|instance| instance.instance_id == instance_id)
        .ok_or("Le gabarit sélectionné n’existe plus.")?;
    Ok(instance
        .member_clip_ids
        .iter()
        .filter(|clip_id| {
            composition
                .clip_timing_on_track(clip_id)
                .is_some_and(|(_, _, track)| track == track_id)
        })
        .cloned()
        .collect())
}

impl Composition {
    /// Plie ou déplie les lignes de timeline d’une instance.
    pub(crate) fn set_template_instance_collapsed(
        &mut self,
        instance_id: &str,
        collapsed: bool,
    ) -> Result<bool, String> {
        let instance = self
            .template_instances
            .iter()
            .find(|instance| instance.instance_id == instance_id)
            .ok_or("Le gabarit sélectionné n’existe plus.")?;
        if instance.is_collapsed == collapsed {
            return Ok(false);
        }
        let mut candidate = self.clone();
        for instance in &mut candidate.template_instances {
            if instance.instance_id == instance_id {
                instance.is_collapsed = collapsed;
            }
        }
        candidate.validate()?;
        *self = candidate;
        Ok(true)
    }

    /// Affiche un composant et masque ses voisins, en un seul état modifiable.
    pub(crate) fn isolate_template_component(
        &mut self,
        instance_id: &str,
        component_track: &str,
    ) -> Result<bool, String> {
        let instance = self
            .template_instances
            .iter()
            .find(|instance| instance.instance_id == instance_id)
            .ok_or("Le gabarit sélectionné n’existe plus.")?
            .clone();
        if !instance.track_ids.contains_key(component_track) {
            return Err("Cette piste ne provient pas du gabarit sélectionné.".into());
        }
        let mut changes = Vec::new();
        for (name, track_id) in &instance.track_ids {
            let Some(track) = self.tracks.iter().find(|track| &track.track_id == track_id) else {
                continue;
            };
            let desired = name == component_track;
            if track.visible == desired {
                continue;
            }
            if track.locked {
                return Err("La piste du gabarit est verrouillée.".into());
            }
            changes.push((track_id.clone(), desired));
        }
        if changes.is_empty() {
            return Ok(false);
        }
        let mut candidate = self.clone();
        for (track_id, desired) in changes {
            if let Some(track) = candidate
                .tracks
                .iter_mut()
                .find(|track| track.track_id == track_id)
            {
                track.visible = desired;
            }
        }
        candidate.validate()?;
        *self = candidate;
        Ok(true)
    }

    /// Détache un composant de son instance : ses calques deviennent des
    /// calques libres, sans changer de temps ni de piste.
    pub(crate) fn extract_template_component(
        &mut self,
        instance_id: &str,
        component_track: &str,
    ) -> Result<Vec<String>, String> {
        let instance = self
            .template_instances
            .iter()
            .find(|instance| instance.instance_id == instance_id)
            .ok_or("Le gabarit sélectionné n’existe plus.")?
            .clone();
        let track_id = instance
            .track_ids
            .get(component_track)
            .cloned()
            .ok_or("Cette piste ne provient pas du gabarit sélectionné.")?;
        if self.track_is_locked(&track_id) {
            return Err("La piste du gabarit est verrouillée.".into());
        }
        let extracted = component_member_clip_ids(self, instance_id, &track_id)?;
        if extracted.is_empty() {
            return Err("Cette piste ne provient pas du gabarit sélectionné.".into());
        }
        let mut candidate = self.clone();
        let removed: HashSet<String> = extracted.iter().cloned().collect();
        let detached_keyframes: HashSet<String> = candidate
            .keyframes
            .iter()
            .filter(|keyframe| removed.contains(&keyframe.clip_id))
            .map(|keyframe| keyframe.keyframe_id.clone())
            .collect();
        if let Some(instance) = candidate
            .template_instances
            .iter_mut()
            .find(|instance| instance.instance_id == instance_id)
        {
            instance.track_ids.remove(component_track);
            for clip_ids in instance.role_clip_ids.values_mut() {
                clip_ids.retain(|clip_id| !removed.contains(clip_id));
            }
            instance
                .role_clip_ids
                .retain(|_, clip_ids| !clip_ids.is_empty());
            instance
                .generated_keyframe_ids
                .retain(|keyframe_id| !detached_keyframes.contains(keyframe_id));
            detach_instance_members(instance, &removed);
        }
        drop_singleton_instance(&mut candidate, instance_id);
        candidate.prune_empty_template_tracks();
        candidate.normalize_linked_clip_groups();
        candidate.validate()?;
        *self = candidate;
        Ok(extracted)
    }

    /// Retire un composant : ses calques, son entrée d’instance et sa piste
    /// vide s’il en reste une.
    pub(crate) fn remove_template_component(
        &mut self,
        instance_id: &str,
        component_track: &str,
    ) -> Result<Vec<String>, String> {
        let instance = self
            .template_instances
            .iter()
            .find(|instance| instance.instance_id == instance_id)
            .ok_or("Le gabarit sélectionné n’existe plus.")?
            .clone();
        let track_id = instance
            .track_ids
            .get(component_track)
            .cloned()
            .ok_or("Cette piste ne provient pas du gabarit sélectionné.")?;
        if self.track_is_locked(&track_id) {
            return Err("La piste du gabarit est verrouillée.".into());
        }
        let removed_ids = component_member_clip_ids(self, instance_id, &track_id)?;
        if removed_ids.is_empty() {
            return Err("Cette piste ne provient pas du gabarit sélectionné.".into());
        }
        let mut candidate = self.clone();
        let removed: HashSet<String> = removed_ids.iter().cloned().collect();
        if let Some(instance) = candidate
            .template_instances
            .iter_mut()
            .find(|instance| instance.instance_id == instance_id)
        {
            instance.track_ids.remove(component_track);
            for clip_ids in instance.role_clip_ids.values_mut() {
                clip_ids.retain(|clip_id| !removed.contains(clip_id));
            }
            instance
                .role_clip_ids
                .retain(|_, clip_ids| !clip_ids.is_empty());
            detach_instance_members(instance, &removed);
        }
        drop_singleton_instance(&mut candidate, instance_id);
        for group in &mut candidate.linked_clip_groups {
            group.retain(|clip_id| !removed.contains(clip_id));
        }
        candidate.normalize_linked_clip_groups();
        for clip_id in &removed_ids {
            candidate.apply_timeline_edit(&TimelineEdit::Delete {
                clip_id: clip_id.clone(),
                ripple: false,
            })?;
        }
        let live_keyframes: HashSet<String> = candidate
            .keyframes
            .iter()
            .map(|keyframe| keyframe.keyframe_id.clone())
            .collect();
        if let Some(instance) = candidate
            .template_instances
            .iter_mut()
            .find(|instance| instance.instance_id == instance_id)
        {
            instance
                .generated_keyframe_ids
                .retain(|keyframe_id| live_keyframes.contains(keyframe_id));
        }
        candidate.prune_empty_template_tracks();
        candidate.normalize_linked_clip_groups();
        candidate.validate()?;
        *self = candidate;
        Ok(removed_ids)
    }

    /// Retire tous les calques d’une instance et les pistes qu’elle laissait vides.
    pub(crate) fn remove_template_instance(
        &mut self,
        instance_id: &str,
    ) -> Result<Vec<String>, String> {
        let instance = self
            .template_instances
            .iter()
            .find(|instance| instance.instance_id == instance_id)
            .ok_or("Le gabarit sélectionné n’existe plus.")?
            .clone();
        let mut candidate = self.clone();
        let mut removed_ids = instance.member_clip_ids.clone();
        removed_ids.retain(|clip_id| candidate.clip_exists(clip_id));
        for clip_id in &removed_ids {
            candidate.apply_timeline_edit(&TimelineEdit::Delete {
                clip_id: clip_id.clone(),
                ripple: false,
            })?;
        }
        candidate
            .template_instances
            .retain(|entry| entry.instance_id != instance_id);
        candidate.prune_empty_template_tracks();
        candidate.normalize_linked_clip_groups();
        candidate.validate()?;
        *self = candidate;
        Ok(removed_ids)
    }
}

/// Removes the given clip IDs from every role map and keeps the master clip
/// inside the remaining members.
fn detach_instance_members(
    instance: &mut super::TemplateInstanceMetadata,
    removed: &HashSet<String>,
) {
    instance
        .member_clip_ids
        .retain(|clip_id| !removed.contains(clip_id));
    if !instance.member_clip_ids.contains(&instance.master_clip_id) {
        instance.master_clip_id = instance
            .member_clip_ids
            .first()
            .cloned()
            .unwrap_or_default();
    }
}

/// A gabarit keeps its timeline identity from two linked layers on; a single
/// remaining layer becomes a free layer.
fn drop_singleton_instance(composition: &mut Composition, instance_id: &str) {
    let singleton = composition
        .template_instances
        .iter()
        .find(|instance| instance.instance_id == instance_id)
        .is_some_and(|instance| instance.member_clip_ids.len() < 2);
    if singleton {
        composition
            .template_instances
            .retain(|instance| instance.instance_id != instance_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::{
        CompositionTrack, TemplateInstanceMetadata, TextAlignment, TextClip,
    };
    use std::collections::BTreeMap;

    fn text_layer(clip_id: &str, track_id: &str) -> TextClip {
        TextClip {
            clip_id: clip_id.into(),
            track_id: track_id.into(),
            start_us: 0,
            duration_us: 2_000_000,
            text: format!("Calque {clip_id}"),
            font_size_px: 48.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: false,
            box_style: None,
        }
    }

    fn fixture() -> Composition {
        let mut composition = Composition::blank("project-a", "Montage");
        let master_track = composition.tracks[0].track_id.clone();
        composition.tracks.push(CompositionTrack {
            track_id: "track-brick".into(),
            name: "template/test/V_Puce".into(),
            locked: false,
            visible: true,
            muted: false,
        });
        composition
            .text_clips
            .push(text_layer("master", &master_track));
        composition
            .text_clips
            .push(text_layer("brick", "track-brick"));
        composition
            .template_instances
            .push(TemplateInstanceMetadata {
                instance_id: "instance-1".into(),
                template_id: "test-template".into(),
                template_version: 1,
                category: "motion".into(),
                master_clip_id: "master".into(),
                member_clip_ids: vec!["master".into(), "brick".into()],
                role_clip_ids: BTreeMap::from([
                    ("fond".to_owned(), vec!["master".to_owned()]),
                    ("puce".to_owned(), vec!["brick".to_owned()]),
                ]),
                generated_keyframe_ids: Vec::new(),
                tracks_generated_keyframes: false,
                track_ids: BTreeMap::from([
                    ("V_Fond".to_owned(), master_track),
                    ("V_Puce".to_owned(), "track-brick".to_owned()),
                ]),
                parameters: BTreeMap::new(),
                parameter_kinds: BTreeMap::new(),
                start_us: 0,
                duration_us: 2_000_000,
                is_collapsed: false,
            });
        composition.linked_clip_groups = vec![vec!["master".into(), "brick".into()]];
        composition
    }

    #[test]
    fn collapse_toggles_once_and_refuses_unknown_instances() {
        let mut composition = fixture();
        assert!(
            composition
                .set_template_instance_collapsed("instance-1", true)
                .unwrap()
        );
        assert!(composition.template_instances[0].is_collapsed);
        assert!(
            !composition
                .set_template_instance_collapsed("instance-1", true)
                .unwrap()
        );
        let before = composition.clone();
        let error = composition
            .set_template_instance_collapsed("instance-fantome", true)
            .unwrap_err();
        assert!(error.contains("n’existe plus"));
        assert_eq!(composition, before);
    }

    #[test]
    fn isolation_keeps_one_component_and_refuses_locked_tracks_atomically() {
        let mut composition = fixture();
        assert!(
            composition
                .isolate_template_component("instance-1", "V_Puce")
                .unwrap()
        );
        assert!(!composition.track_is_visible(&composition.tracks[0].track_id));
        assert!(composition.track_is_visible("track-brick"));
        assert!(
            !composition
                .isolate_template_component("instance-1", "V_Puce")
                .unwrap()
        );

        composition.tracks[1].locked = true;
        let before = composition.clone();
        let error = composition
            .isolate_template_component("instance-1", "V_Fond")
            .unwrap_err();
        assert!(error.contains("verrouillée"));
        assert_eq!(composition, before);
        let error = composition
            .isolate_template_component("instance-1", "V_Inconnu")
            .unwrap_err();
        assert!(error.contains("pas du gabarit"));
    }

    #[test]
    fn removing_a_component_withdraws_its_layers_and_empty_track() {
        let mut composition = fixture();
        let removed = composition
            .remove_template_component("instance-1", "V_Puce")
            .unwrap();
        assert_eq!(removed, vec!["brick".to_owned()]);
        assert!(
            composition
                .text_clips
                .iter()
                .all(|clip| clip.clip_id != "brick")
        );
        assert!(
            composition
                .tracks
                .iter()
                .all(|track| track.track_id != "track-brick")
        );
        assert!(
            composition.template_instances.is_empty(),
            "le dernier calque redevient une piste libre sans métadonnées de gabarit"
        );
        assert!(composition.validate().is_ok());

        let before = composition.clone();
        let error = composition
            .remove_template_component("instance-1", "V_Puce")
            .unwrap_err();
        assert!(error.contains("n’existe plus"));
        assert_eq!(composition, before);
    }

    #[test]
    fn extracting_a_component_keeps_its_layers_free() {
        let mut composition = fixture();
        let extracted = composition
            .extract_template_component("instance-1", "V_Puce")
            .unwrap();
        assert_eq!(extracted, vec!["brick".to_owned()]);
        assert!(
            composition
                .text_clips
                .iter()
                .any(|clip| clip.clip_id == "brick")
        );
        assert!(
            composition
                .tracks
                .iter()
                .any(|track| track.track_id == "track-brick")
        );
        assert!(composition.template_instances.is_empty());
        assert!(composition.validate().is_ok());
    }

    #[test]
    fn removing_an_instance_withdraws_every_layer_and_track() {
        let mut composition = fixture();
        let removed = composition.remove_template_instance("instance-1").unwrap();
        assert_eq!(removed, vec!["master".to_owned(), "brick".to_owned()]);
        assert!(composition.text_clips.is_empty());
        assert!(composition.template_instances.is_empty());
        assert!(
            composition
                .tracks
                .iter()
                .all(|track| track.track_id != "track-brick")
        );
        assert!(composition.validate().is_ok());
    }

    #[test]
    fn timeline_edits_delegate_to_the_shared_mutations() {
        let mut composition = fixture();
        composition
            .apply_timeline_edit(&TimelineEdit::SetTemplateInstanceCollapsed {
                instance_id: "instance-1".into(),
                collapsed: true,
            })
            .unwrap();
        assert!(composition.template_instances[0].is_collapsed);
        composition
            .apply_timeline_edit(&TimelineEdit::IsolateTemplateComponent {
                instance_id: "instance-1".into(),
                component_track: "V_Puce".into(),
            })
            .unwrap();
        assert!(!composition.track_is_visible(&composition.tracks[0].track_id));
        composition
            .apply_timeline_edit(&TimelineEdit::ExtractTemplateComponent {
                instance_id: "instance-1".into(),
                component_track: "V_Puce".into(),
            })
            .unwrap();
        assert!(
            composition
                .text_clips
                .iter()
                .any(|clip| clip.clip_id == "brick")
        );
        assert!(
            composition
                .apply_timeline_edit(&TimelineEdit::RemoveTemplateInstance {
                    instance_id: "instance-1".into(),
                })
                .is_err()
        );
    }

    #[test]
    fn extracting_or_removing_a_component_prunes_generated_keyframe_ids() {
        use crate::editing_studio::{
            AnimationProperty, CompositionKeyframe, KeyframeInterpolation,
        };

        let mut base = fixture();
        base.tracks.push(CompositionTrack {
            track_id: "track-extra".into(),
            name: "template/test/V_Extra".into(),
            locked: false,
            visible: true,
            muted: false,
        });
        base.text_clips.push(text_layer("extra", "track-extra"));
        base.template_instances[0]
            .member_clip_ids
            .push("extra".into());
        base.template_instances[0]
            .role_clip_ids
            .insert("extra".into(), vec!["extra".into()]);
        base.template_instances[0]
            .track_ids
            .insert("V_Extra".into(), "track-extra".into());
        base.template_instances[0].generated_keyframe_ids =
            vec!["kf-master".into(), "kf-brick".into()];
        base.linked_clip_groups[0].push("extra".into());
        base.keyframes.extend([
            CompositionKeyframe {
                keyframe_id: "kf-master".into(),
                clip_id: "master".into(),
                property: AnimationProperty::Opacity,
                frame: 0,
                value: 1.0,
                interpolation: KeyframeInterpolation::Linear,
            },
            CompositionKeyframe {
                keyframe_id: "kf-brick".into(),
                clip_id: "brick".into(),
                property: AnimationProperty::Opacity,
                frame: 0,
                value: 0.5,
                interpolation: KeyframeInterpolation::Linear,
            },
        ]);

        let mut extracted = base.clone();
        extracted
            .extract_template_component("instance-1", "V_Puce")
            .unwrap();
        assert_eq!(
            extracted.template_instances[0].generated_keyframe_ids,
            vec!["kf-master".to_owned()]
        );
        assert!(
            extracted
                .keyframes
                .iter()
                .any(|kf| kf.keyframe_id == "kf-brick")
        );

        let mut removed = base;
        removed
            .remove_template_component("instance-1", "V_Puce")
            .unwrap();
        assert_eq!(
            removed.template_instances[0].generated_keyframe_ids,
            vec!["kf-master".to_owned()]
        );
        assert!(
            removed
                .keyframes
                .iter()
                .all(|kf| kf.keyframe_id != "kf-brick")
        );
    }
}
