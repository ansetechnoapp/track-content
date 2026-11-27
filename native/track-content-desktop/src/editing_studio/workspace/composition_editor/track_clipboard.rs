//! Presse-papiers de piste : copier, coller, dupliquer et transférer une piste entière,
//! dans la chronologie active ou vers une autre chronologie du projet.
//!
//! La capture et le collage réutilisent la reconstruction de clips de `clip_clipboard`
//! (effets, keyframes, cadrage, variations, désactivation). Cette couche ajoute la
//! déduplication des médias, le remappage des identifiants et les gardes propres aux pistes.

use super::clip_clipboard::{
    ClipboardClipItem, clipboard_item, insert_pasted_clip, new_clip_id, payload_linked_groups,
    unblocked_track_start,
};
use super::*;
use crate::editing_studio::{CompositionTrack, MAX_COMPOSITION_TRACKS};

/// Position temporelle des clips collés.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackPasteTiming {
    /// Chaque clip garde son timecode d'origine.
    PreserveOriginalTimecodes,
    /// Le premier clip est calé sur la tête de lecture, les autres gardent leurs écarts.
    AtPlayhead,
}

/// La piste source est conservée (`Copy`) ou retirée après réussite (`Move`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackTransferMode {
    Copy,
    Move,
}

/// Destination d'un transfert de piste.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrackTransferTarget {
    ExistingComposition(String),
    NewChronology,
}

/// Ce que la capture n'a pas pu conserver à l'identique.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct TrackCopyReport {
    pub clip_count: usize,
    pub dropped_cross_track_links: usize,
    pub dropped_template_instances: usize,
    pub detached_design_frames: usize,
}

impl TrackCopyReport {
    fn notice_suffix(&self) -> String {
        let mut parts = Vec::new();
        if self.detached_design_frames > 0 {
            parts.push(format!(
                "{} lien(s) vers la planche de conception détaché(s)",
                self.detached_design_frames
            ));
        }
        if self.dropped_cross_track_links > 0 {
            parts.push(format!(
                "{} groupe(s) lié(s) sur d'autres pistes non repris",
                self.dropped_cross_track_links
            ));
        }
        if self.dropped_template_instances > 0 {
            parts.push(format!(
                "{} gabarit(s) multi-pistes non repris comme gabarit",
                self.dropped_template_instances
            ));
        }
        if parts.is_empty() {
            String::new()
        } else {
            format!(" ({})", parts.join(" ; "))
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct CopiedSequencer {
    instance: ImageSequencerInstance,
    disabled: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct TrackClipboardPayload {
    source_composition_id: String,
    track_name: String,
    visible: bool,
    muted: bool,
    assets: Vec<CompositionAsset>,
    items: Vec<ClipboardClipItem>,
    sequencers: Vec<CopiedSequencer>,
    /// Groupes liés internes à la piste, en indices dans `items`.
    linked_item_indices: Vec<Vec<usize>>,
    report: TrackCopyReport,
}

impl TrackClipboardPayload {
    pub(crate) fn track_name(&self) -> &str {
        &self.track_name
    }

    pub(crate) fn visible(&self) -> bool {
        self.visible
    }

    pub(crate) fn muted(&self) -> bool {
        self.muted
    }

    pub(crate) fn report(&self) -> TrackCopyReport {
        self.report
    }

    fn earliest_start_us(&self) -> i64 {
        self.items
            .iter()
            .map(ClipboardClipItem::start_us)
            .chain(
                self.sequencers
                    .iter()
                    .map(|copied| copied.instance.start_us),
            )
            .min()
            .unwrap_or(0)
    }
}

pub(crate) enum Destination<'a> {
    NewTrack {
        insert_after: Option<&'a str>,
        requested_track_id: Option<&'a str>,
    },
    Existing(&'a str),
}

fn clip_ids_on_track(composition: &Composition, track_id: &str) -> Vec<String> {
    let mut ids: Vec<(i64, String)> = Vec::new();
    ids.extend(
        composition
            .video_clips
            .iter()
            .filter(|clip| clip.track_id == track_id)
            .map(|clip| (clip.start_us, clip.clip_id.clone())),
    );
    ids.extend(
        composition
            .image_clips
            .iter()
            .filter(|clip| clip.track_id == track_id)
            .map(|clip| (clip.start_us, clip.clip_id.clone())),
    );
    ids.extend(
        composition
            .text_clips
            .iter()
            .filter(|clip| clip.track_id == track_id)
            .map(|clip| (clip.start_us, clip.clip_id.clone())),
    );
    ids.extend(
        composition
            .quiz_clips
            .iter()
            .filter(|clip| clip.track_id == track_id)
            .map(|clip| (clip.start_us, clip.clip_id.clone())),
    );
    ids.extend(
        composition
            .audio_clips
            .iter()
            .filter(|clip| clip.track_id == track_id)
            .map(|clip| (clip.start_us, clip.clip_id.clone())),
    );
    ids.sort();
    ids.into_iter().map(|(_, id)| id).collect()
}

/// Capture pure d'une piste : aucun état de l'éditeur n'est modifié.
pub(crate) fn capture_track(
    composition: &Composition,
    track_id: &str,
) -> Result<TrackClipboardPayload, String> {
    let track = composition
        .tracks
        .iter()
        .find(|track| track.track_id == track_id)
        .ok_or_else(|| "Cette piste n'existe plus dans le montage.".to_owned())?;
    let ids = clip_ids_on_track(composition, track_id);
    let items = ids
        .iter()
        .filter_map(|clip_id| clipboard_item(composition, clip_id))
        .collect::<Vec<_>>();
    let sequencers = composition
        .image_sequencers
        .iter()
        .filter(|instance| instance.track_id == track_id)
        .map(|instance| CopiedSequencer {
            instance: instance.clone(),
            disabled: composition.clip_is_disabled(&instance.instance_id),
        })
        .collect::<Vec<_>>();
    if items.is_empty() && sequencers.is_empty() {
        return Err("Cette piste ne contient aucun clip à copier.".into());
    }

    let mut assets: Vec<CompositionAsset> = Vec::new();
    let mut push_asset = |asset: &CompositionAsset| {
        if !assets.iter().any(|known| known.asset_id == asset.asset_id) {
            assets.push(asset.clone());
        }
    };
    for item in &items {
        if let Some(asset) = item.asset() {
            push_asset(asset);
        }
    }
    for copied in &sequencers {
        for slot in &copied.instance.slots {
            if let Some(asset) = slot
                .asset_id
                .as_deref()
                .and_then(|asset_id| composition.asset(asset_id))
            {
                push_asset(asset);
            }
        }
    }

    let linked_item_indices = payload_linked_groups(composition, &ids, &items);
    let on_track = |clip_id: &String| ids.contains(clip_id);
    let dropped_cross_track_links = composition
        .linked_clip_groups
        .iter()
        .filter(|group| group.iter().any(on_track) && group.iter().any(|id| !on_track(id)))
        .count();
    let dropped_template_instances = composition
        .template_instances
        .iter()
        .filter(|instance| {
            instance.member_clip_ids.iter().any(on_track) || ids.contains(&instance.master_clip_id)
        })
        .count();
    let detached_design_frames = items
        .iter()
        .filter(|item| {
            matches!(item, ClipboardClipItem::Image { clip, .. } if clip.design_frame_id.is_some())
        })
        .count();

    Ok(TrackClipboardPayload {
        source_composition_id: composition.composition_id.clone(),
        track_name: track.name.clone(),
        visible: track.visible,
        muted: track.muted,
        assets,
        report: TrackCopyReport {
            clip_count: items.len() + sequencers.len(),
            dropped_cross_track_links,
            dropped_template_instances,
            detached_design_frames,
        },
        items,
        sequencers,
        linked_item_indices,
    })
}

fn unique_track_name(tracks: &[CompositionTrack], base: &str) -> String {
    let taken = |name: &str| tracks.iter().any(|track| track.name == name);
    if !taken(base) {
        return base.to_owned();
    }
    let mut n = 1usize;
    loop {
        let candidate = if n == 1 {
            format!("{base} (copie)")
        } else {
            format!("{base} (copie {n})")
        };
        if !taken(&candidate) {
            return candidate;
        }
        n += 1;
    }
}

fn remap_item(item: &mut ClipboardClipItem, remap: &HashMap<String, String>) {
    let mapped = |asset_id: &mut String| {
        if let Some(target) = remap.get(asset_id.as_str()) {
            *asset_id = target.clone();
        }
    };
    match item {
        ClipboardClipItem::Video { clip, asset, .. } => {
            mapped(&mut clip.asset_id);
            *asset = None;
        }
        ClipboardClipItem::Image { clip, asset, .. } => {
            mapped(&mut clip.asset_id);
            *asset = None;
            // Une frame de conception ne peut pointer que vers un seul clip.
            clip.design_frame_id = None;
            clip.scene_id = None;
            clip.auto_timing = false;
        }
        ClipboardClipItem::Audio { clip, asset, .. } => {
            mapped(&mut clip.asset_id);
            *asset = None;
        }
        ClipboardClipItem::Text { .. } | ClipboardClipItem::Quiz { .. } => {}
    }
}

/// Reconstruit la piste capturée dans `candidate` ; retourne la piste cible et les nouveaux clips.
pub(crate) fn apply_track_payload(
    candidate: &mut Composition,
    payload: &TrackClipboardPayload,
    destination: Destination<'_>,
    timing: TrackPasteTiming,
    playhead_us: i64,
) -> Result<(String, Vec<String>), String> {
    let (track_id, is_existing) = match destination {
        Destination::NewTrack {
            insert_after,
            requested_track_id,
        } => {
            if candidate.tracks.len() >= MAX_COMPOSITION_TRACKS {
                return Err(format!(
                    "Le montage a atteint sa limite de {MAX_COMPOSITION_TRACKS} pistes."
                ));
            }
            let track_id = match requested_track_id {
                Some(track_id) => {
                    let track_id = track_id.trim();
                    if track_id.is_empty()
                        || track_id.chars().count() > 160
                        || candidate.track_index(track_id).is_some()
                    {
                        return Err("Identifiant de piste invalide ou déjà utilisé.".into());
                    }
                    track_id.to_owned()
                }
                None => format!("track-{}", uuid::Uuid::new_v4()),
            };
            let track = CompositionTrack {
                track_id: track_id.clone(),
                name: unique_track_name(&candidate.tracks, &payload.track_name),
                locked: false,
                visible: payload.visible,
                muted: payload.muted,
            };
            let position = insert_after
                .and_then(|after| candidate.track_index(after))
                .map_or(candidate.tracks.len(), |index| index + 1);
            candidate.tracks.insert(position, track);
            (track_id, false)
        }
        Destination::Existing(track_id) => {
            if candidate.track_index(track_id).is_none() {
                return Err("La piste de destination n'existe plus.".into());
            }
            if candidate.track_is_locked(track_id) {
                return Err("La piste de destination est verrouillée.".into());
            }
            (track_id.to_owned(), true)
        }
    };

    let mut remap: HashMap<String, String> = HashMap::new();
    for asset in &payload.assets {
        if let Some(known) = candidate
            .assets
            .iter()
            .find(|known| known.asset_id == asset.asset_id)
        {
            let same_content = known.kind == asset.kind
                && if known.sha256.is_empty() && asset.sha256.is_empty() {
                    known.path == asset.path
                } else {
                    !known.sha256.is_empty()
                        && !asset.sha256.is_empty()
                        && known.sha256.eq_ignore_ascii_case(&asset.sha256)
                };
            if !same_content {
                return Err(format!(
                    "Conflit de média : l’identifiant {} existe déjà avec un contenu différent dans la chronologie cible.",
                    asset.asset_id
                ));
            }
            remap.insert(asset.asset_id.clone(), known.asset_id.clone());
            continue;
        }
        let existing = candidate
            .assets
            .iter()
            .find(|known| {
                !asset.sha256.is_empty()
                    && known.sha256.eq_ignore_ascii_case(&asset.sha256)
                    && known.kind == asset.kind
            })
            .map(|known| known.asset_id.clone());
        match existing {
            Some(existing_id) => {
                remap.insert(asset.asset_id.clone(), existing_id);
            }
            None => {
                candidate.assets.push(asset.clone());
                remap.insert(asset.asset_id.clone(), asset.asset_id.clone());
            }
        }
    }

    let earliest = payload.earliest_start_us();
    let requested_start = |original_start_us: i64| match timing {
        TrackPasteTiming::PreserveOriginalTimecodes => original_start_us.max(0),
        TrackPasteTiming::AtPlayhead => playhead_us
            .max(0)
            .saturating_add(original_start_us.saturating_sub(earliest)),
    };

    let mut new_ids = Vec::with_capacity(payload.items.len());
    for item in &payload.items {
        let duration_us = item.duration_us();
        if duration_us <= 0 {
            return Err("Un clip copié a une durée nulle ; collage annulé.".into());
        }
        let mut item = item.clone();
        remap_item(&mut item, &remap);
        let requested = requested_start(item.start_us());
        let start_us = if is_existing {
            unblocked_track_start(candidate, &track_id, requested, duration_us).unwrap_or(requested)
        } else {
            requested
        };
        let new_id = new_clip_id();
        insert_pasted_clip(candidate, &item, &new_id, &track_id, start_us)?;
        new_ids.push(new_id);
    }

    for group in &payload.linked_item_indices {
        let linked = group
            .iter()
            .filter_map(|index| new_ids.get(*index).cloned())
            .collect::<Vec<_>>();
        if linked.len() >= 2 {
            candidate.link_clip_group(linked)?;
        }
    }

    for copied in &payload.sequencers {
        let mut instance = copied.instance.clone();
        instance.instance_id = format!("sequencer-{}", uuid::Uuid::new_v4());
        instance.track_id = track_id.clone();
        instance.start_us = requested_start(instance.start_us);
        for slot in &mut instance.slots {
            slot.slot_id = format!("slot-{}", uuid::Uuid::new_v4());
            if let Some(asset_id) = slot.asset_id.as_mut()
                && let Some(target) = remap.get(asset_id.as_str())
            {
                *asset_id = target.clone();
            }
        }
        let instance_id = instance.instance_id.clone();
        candidate.image_sequencers.push(instance);
        if copied.disabled {
            candidate.set_clip_disabled(&instance_id, true)?;
        }
        new_ids.push(instance_id);
    }

    candidate.validate()?;
    Ok((track_id, new_ids))
}

impl CompositionEditorState {
    pub fn has_track_clipboard(&self) -> bool {
        self.track_clipboard.is_some()
    }

    pub fn track_clipboard_name(&self) -> Option<String> {
        self.track_clipboard
            .as_ref()
            .map(|payload| payload.track_name().to_owned())
    }

    /// Autres chronologies du projet pouvant recevoir une piste : `(id, nom affiché)`.
    pub fn transfer_destinations(&self) -> Vec<(String, String)> {
        let active_id = self
            .active
            .as_ref()
            .map(|active| active.composition_id.as_str());
        self.compositions
            .iter()
            .filter(|composition| Some(composition.composition_id.as_str()) != active_id)
            .map(|composition| {
                (
                    composition.composition_id.clone(),
                    self.chronology_display_name(&composition.composition_id),
                )
            })
            .collect()
    }

    pub fn copy_track(&mut self, track_id: &str) -> bool {
        let Some(composition) = self.active.as_ref() else {
            self.error = Some("Aucun montage actif.".into());
            return false;
        };
        match capture_track(composition, track_id) {
            Ok(payload) => {
                self.notice = Some(format!(
                    "Piste « {} » copiée : {} clip(s){}.",
                    payload.track_name(),
                    payload.report().clip_count,
                    payload.report().notice_suffix()
                ));
                self.track_clipboard = Some(payload);
                true
            }
            Err(error) => {
                self.error = Some(error);
                false
            }
        }
    }

    pub fn paste_track_as_new(&mut self, timing: TrackPasteTiming) -> Option<String> {
        let payload = self.take_paste_payload()?;
        let after = self.selected_track_id.clone();
        self.paste_payload(
            &payload,
            Destination::NewTrack {
                insert_after: after.as_deref(),
                requested_track_id: None,
            },
            timing,
        )
    }

    pub fn paste_track_into_selected(&mut self, timing: TrackPasteTiming) -> bool {
        let Some(target) = self.selected_track_id.clone() else {
            self.error = Some("Sélectionne d'abord la piste de destination.".into());
            return false;
        };
        let Some(payload) = self.take_paste_payload() else {
            return false;
        };
        self.paste_payload(&payload, Destination::Existing(&target), timing)
            .is_some()
    }

    /// Copie la piste puis la recolle juste dessous, à ses timecodes d'origine.
    pub fn duplicate_track(&mut self, track_id: &str) -> Option<String> {
        if self.read_only() {
            self.reject_read_only_edit();
            return None;
        }
        let Some(composition) = self.active.as_ref() else {
            self.error = Some("Aucun montage actif.".into());
            return None;
        };
        let payload = match capture_track(composition, track_id) {
            Ok(payload) => payload,
            Err(error) => {
                self.error = Some(error);
                return None;
            }
        };
        self.paste_payload(
            &payload,
            Destination::NewTrack {
                insert_after: Some(track_id),
                requested_track_id: None,
            },
            TrackPasteTiming::PreserveOriginalTimecodes,
        )
    }

    fn take_paste_payload(&mut self) -> Option<TrackClipboardPayload> {
        if self.read_only() {
            self.reject_read_only_edit();
            return None;
        }
        let payload = self.track_clipboard.clone();
        if payload.is_none() {
            self.error = Some("Le presse-papiers ne contient aucune piste.".into());
        }
        payload
    }

    fn paste_payload(
        &mut self,
        payload: &TrackClipboardPayload,
        destination: Destination<'_>,
        timing: TrackPasteTiming,
    ) -> Option<String> {
        let Some(mut candidate) = self.active.clone() else {
            self.error = Some("Aucun montage actif ne peut recevoir la piste.".into());
            return None;
        };
        let same_chronology = payload.source_composition_id == candidate.composition_id;
        match apply_track_payload(
            &mut candidate,
            payload,
            destination,
            timing,
            self.playhead_us,
        ) {
            Ok((track_id, new_ids)) => {
                let message = format!(
                    "Piste « {} » collée{} : {} clip(s){}.",
                    payload.track_name(),
                    if same_chronology {
                        ""
                    } else {
                        " depuis une autre chronologie"
                    },
                    new_ids.len(),
                    payload.report().notice_suffix()
                );
                self.commit_candidate(candidate, &[], &message);
                self.selected_track_id = Some(track_id.clone());
                Some(track_id)
            }
            Err(error) => {
                self.error = Some(format!("Le collage de piste est impossible : {error}"));
                None
            }
        }
    }

    /// Copie ou déplace une piste vers une autre chronologie du projet.
    pub fn transfer_track(
        &mut self,
        track_id: &str,
        target: TrackTransferTarget,
        mode: TrackTransferMode,
    ) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        if self.loading || self.media_import_pending() {
            self.error = Some("Attends la fin de l'opération en cours avant le transfert.".into());
            return false;
        }
        let Some(active) = self.active.clone() else {
            self.error = Some("Aucun montage actif.".into());
            return false;
        };
        if mode == TrackTransferMode::Move {
            if active.track_is_locked(track_id) {
                self.error = Some("Déverrouille la piste avant de la déplacer.".into());
                return false;
            }
            if active.tracks.len() <= 1 {
                self.error = Some("La chronologie doit garder au moins une piste.".into());
                return false;
            }
        }
        let payload = match capture_track(&active, track_id) {
            Ok(payload) => payload,
            Err(error) => {
                self.error = Some(error);
                return false;
            }
        };

        let (updated, label) = match &target {
            TrackTransferTarget::ExistingComposition(target_id) => {
                if *target_id == active.composition_id {
                    self.error = Some("Choisis une autre chronologie comme destination.".into());
                    return false;
                }
                if self
                    .chronology_save_rx
                    .iter()
                    .any(|(pending_id, _)| pending_id == target_id)
                {
                    self.error =
                        Some("Attends la fin de l'enregistrement de la chronologie cible.".into());
                    return false;
                }
                let Some(mut destination) = self
                    .compositions
                    .iter()
                    .find(|composition| composition.composition_id == *target_id)
                    .cloned()
                else {
                    self.error = Some("La chronologie cible n'existe plus.".into());
                    return false;
                };
                if let Err(error) = apply_track_payload(
                    &mut destination,
                    &payload,
                    Destination::NewTrack {
                        insert_after: None,
                        requested_track_id: None,
                    },
                    TrackPasteTiming::PreserveOriginalTimecodes,
                    0,
                ) {
                    self.error = Some(format!("Le transfert de piste est impossible : {error}"));
                    return false;
                }
                let label = self.chronology_display_name(target_id);
                (destination, label)
            }
            TrackTransferTarget::NewChronology => {
                if active.revision == 0 {
                    self.error = Some(
                        "Enregistre d'abord le montage actuel avant de créer une chronologie cible."
                            .into(),
                    );
                    return false;
                }
                let name = self.next_chronology_name();
                let mut next = Composition::blank(&self.project_id, &name);
                next.created_at_ms = self.next_chronology_created_at_ms();
                next.updated_at_ms = next.created_at_ms;
                next.width = active.width;
                next.height = active.height;
                next.aspect_ratio = active.aspect_ratio;
                next.fps_num = active.fps_num;
                next.fps_den = active.fps_den;
                next.render_engine = active.render_engine;
                next.assets = active.assets.clone();
                let Some(first_track) = next.tracks.first().map(|track| track.track_id.clone())
                else {
                    self.error = Some("La nouvelle chronologie n'a pas de piste.".into());
                    return false;
                };
                if let Err(error) = apply_track_payload(
                    &mut next,
                    &payload,
                    Destination::Existing(&first_track),
                    TrackPasteTiming::PreserveOriginalTimecodes,
                    0,
                ) {
                    self.error = Some(format!("Le transfert de piste est impossible : {error}"));
                    return false;
                }
                if let Some(track) = next.tracks.first_mut() {
                    track.name = payload.track_name().to_owned();
                    track.visible = payload.visible;
                    track.muted = payload.muted;
                }
                self.compositions.push(next.clone());
                (next, name)
            }
        };

        self.persist_transferred_chronology(updated);

        let verb = if mode == TrackTransferMode::Move {
            "déplacée"
        } else {
            "copiée"
        };
        let mut notice = format!(
            "Piste « {} » {verb} vers « {label} »{}.",
            payload.track_name(),
            payload.report().notice_suffix()
        );
        if mode == TrackTransferMode::Move {
            let next_selection = active.track_index(track_id).and_then(|index| {
                active
                    .tracks
                    .get(if index + 1 < active.tracks.len() {
                        index + 1
                    } else {
                        index - 1
                    })
                    .map(|track| track.track_id.clone())
            });
            if self.apply_edit(TimelineEdit::DeleteTrack {
                track_id: track_id.to_owned(),
            }) {
                self.selected_track_id = next_selection;
            } else {
                notice.push_str(" La piste source n'a pas pu être retirée.");
            }
        }
        self.notice = Some(notice);
        true
    }

    fn persist_transferred_chronology(&mut self, composition: Composition) {
        let composition_id = composition.composition_id.clone();
        let (tx, rx) = mpsc::channel();
        self.chronology_save_rx.push((composition_id.clone(), rx));
        let spawned = thread::Builder::new()
            .name("studio-track-transfer-save".into())
            .spawn(move || {
                let result = StudioStore::open()
                    .and_then(|mut store| store.save_composition(&composition))
                    .map_err(|error| format!("Transfert de piste non enregistré : {error}"));
                let _ = tx.send(result);
            });
        if let Err(error) = spawned {
            self.chronology_save_rx
                .retain(|(pending_id, _)| pending_id != &composition_id);
            self.error = Some(format!(
                "Impossible de lancer l'enregistrement du transfert : {error}"
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::CompositionAssetKind;
    use crate::editing_studio::{CompositionTrack, MAX_COMPOSITION_TRACKS};

    fn sha_hex(ch: char) -> String {
        std::iter::repeat_n(ch, 64).collect()
    }

    fn asset(id: &str, kind: CompositionAssetKind, sha: &str) -> CompositionAsset {
        CompositionAsset {
            asset_id: id.into(),
            kind,
            name: format!("{id}.png"),
            path: format!("C:/medias/{id}.png"),
            sha256: sha.into(),
            duration_us: 5_000_000,
            width: 1920,
            height: 1080,
            fps_num: 0,
            fps_den: 1,
            waveform_path: None,
        }
    }

    fn image(
        id: &str,
        asset_id: &str,
        track: &str,
        start_us: i64,
        frame: Option<&str>,
    ) -> ImageClip {
        ImageClip {
            clip_id: id.into(),
            asset_id: asset_id.into(),
            track_id: track.into(),
            start_us,
            duration_us: 2_000_000,
            design_frame_id: frame.map(str::to_owned),
            scene_id: frame.map(|_| "scene-1".to_owned()),
            auto_timing: frame.is_some(),
        }
    }

    fn source() -> Composition {
        let mut composition = Composition::blank("projet-test", "Source");
        let track = composition.tracks[0].track_id.clone();
        composition
            .assets
            .push(asset("a1", CompositionAssetKind::Image, &sha_hex('1')));
        composition
            .assets
            .push(asset("a2", CompositionAssetKind::Image, &sha_hex('2')));
        composition
            .image_clips
            .push(image("c1", "a1", &track, 1_000_000, Some("frame-1")));
        composition
            .image_clips
            .push(image("c2", "a2", &track, 4_000_000, None));
        composition
    }

    #[test]
    fn capture_reports_detached_design_frames_and_assets() {
        let composition = source();
        let track = composition.tracks[0].track_id.clone();
        let payload = capture_track(&composition, &track).expect("capture");
        assert_eq!(payload.report().clip_count, 2);
        assert_eq!(payload.report().detached_design_frames, 1);
        assert_eq!(payload.assets.len(), 2);
    }

    #[test]
    fn capture_refuses_an_empty_track() {
        let mut composition = source();
        let extra = composition.add_track().expect("track");
        assert!(capture_track(&composition, &extra).is_err());
    }

    #[test]
    fn paste_as_new_track_preserves_timecodes_and_detaches_frames() {
        let composition = source();
        let track = composition.tracks[0].track_id.clone();
        let payload = capture_track(&composition, &track).unwrap();
        let mut candidate = composition.clone();
        let (new_track, ids) = apply_track_payload(
            &mut candidate,
            &payload,
            Destination::NewTrack {
                insert_after: Some(&track),
                requested_track_id: None,
            },
            TrackPasteTiming::PreserveOriginalTimecodes,
            0,
        )
        .expect("paste");
        assert_eq!(ids.len(), 2);
        assert_eq!(candidate.tracks.len(), 2);
        assert_eq!(candidate.tracks[1].track_id, new_track);
        assert_ne!(candidate.tracks[1].name, candidate.tracks[0].name);
        let pasted: Vec<_> = candidate
            .image_clips
            .iter()
            .filter(|clip| clip.track_id == new_track)
            .collect();
        assert_eq!(pasted.len(), 2);
        assert!(pasted.iter().all(|clip| clip.design_frame_id.is_none()));
        assert!(pasted.iter().any(|clip| clip.start_us == 1_000_000));
        assert!(pasted.iter().any(|clip| clip.start_us == 4_000_000));
        assert_eq!(
            candidate.assets.len(),
            2,
            "les médias identiques sont dédupliqués"
        );
        // L'original garde sa liaison.
        assert!(
            candidate
                .image_clips
                .iter()
                .any(|clip| clip.clip_id == "c1" && clip.design_frame_id.is_some())
        );
    }

    #[test]
    fn paste_at_playhead_keeps_relative_offsets() {
        let composition = source();
        let track = composition.tracks[0].track_id.clone();
        let payload = capture_track(&composition, &track).unwrap();
        let mut candidate = composition.clone();
        let (new_track, _) = apply_track_payload(
            &mut candidate,
            &payload,
            Destination::NewTrack {
                insert_after: None,
                requested_track_id: None,
            },
            TrackPasteTiming::AtPlayhead,
            10_000_000,
        )
        .unwrap();
        let mut starts: Vec<i64> = candidate
            .image_clips
            .iter()
            .filter(|clip| clip.track_id == new_track)
            .map(|clip| clip.start_us)
            .collect();
        starts.sort_unstable();
        assert_eq!(starts, vec![10_000_000, 13_000_000]);
    }

    #[test]
    fn paste_into_another_composition_adds_missing_assets_once() {
        let composition = source();
        let track = composition.tracks[0].track_id.clone();
        let payload = capture_track(&composition, &track).unwrap();
        let mut target = Composition::blank("projet-test", "Cible");
        target.assets.push(asset(
            "other-id",
            CompositionAssetKind::Image,
            &sha_hex('1'),
        ));
        let target_track = target.tracks[0].track_id.clone();
        apply_track_payload(
            &mut target,
            &payload,
            Destination::Existing(&target_track),
            TrackPasteTiming::PreserveOriginalTimecodes,
            0,
        )
        .unwrap();
        assert_eq!(target.assets.len(), 2, "sha-1 réutilise l'asset existant");
        let reused = target
            .image_clips
            .iter()
            .find(|clip| clip.start_us == 1_000_000)
            .unwrap();
        assert_eq!(reused.asset_id, "other-id");
    }

    #[test]
    fn paste_refuses_locked_destination_and_track_limit() {
        let composition = source();
        let track = composition.tracks[0].track_id.clone();
        let payload = capture_track(&composition, &track).unwrap();

        let mut locked = composition.clone();
        locked.tracks[0].locked = true;
        assert!(
            apply_track_payload(
                &mut locked,
                &payload,
                Destination::Existing(&track),
                TrackPasteTiming::PreserveOriginalTimecodes,
                0,
            )
            .is_err()
        );

        let mut full = composition.clone();
        while full.tracks.len() < MAX_COMPOSITION_TRACKS {
            full.add_track();
        }
        assert!(
            apply_track_payload(
                &mut full,
                &payload,
                Destination::NewTrack {
                    insert_after: None,
                    requested_track_id: None,
                },
                TrackPasteTiming::PreserveOriginalTimecodes,
                0,
            )
            .is_err()
        );
    }

    #[test]
    fn unique_track_name_adds_a_copy_suffix() {
        let tracks = vec![
            CompositionTrack {
                track_id: "t1".into(),
                name: "B-roll".into(),
                locked: false,
                visible: true,
                muted: false,
            },
            CompositionTrack {
                track_id: "t2".into(),
                name: "B-roll (copie)".into(),
                locked: false,
                visible: true,
                muted: false,
            },
        ];
        assert_eq!(unique_track_name(&tracks, "Fond"), "Fond");
        assert_eq!(unique_track_name(&tracks, "B-roll"), "B-roll (copie 2)");
    }

    #[test]
    fn editor_copy_then_paste_is_one_undo_step() {
        let mut editor = CompositionEditorState::default();
        editor.active = Some(source());
        let track = editor.active.as_ref().unwrap().tracks[0].track_id.clone();
        assert!(editor.copy_track(&track));
        assert!(editor.has_track_clipboard());
        editor.selected_track_id = Some(track);
        let created = editor.paste_track_as_new(TrackPasteTiming::PreserveOriginalTimecodes);
        assert!(created.is_some());
        assert_eq!(editor.active.as_ref().unwrap().tracks.len(), 2);
        editor.undo();
        assert_eq!(editor.active.as_ref().unwrap().tracks.len(), 1);
    }
}
