//! Inventaire en lecture seule des images posées sur la timeline d'une chronologie.
//!
//! La projection ne modifie jamais la composition : elle liste les occurrences d'images
//! (clips image et cases de séquenceur d'images), les trie et les filtre par piste pour la
//! vue d'ensemble de **Frame sélectionnée**.

use super::{Composition, CompositionAssetKind};
use serde::{Deserialize, Serialize};

/// D'où vient l'occurrence d'image.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimelineImageSource {
    ImageClip {
        design_frame_id: Option<String>,
    },
    SequencerSlot {
        instance_id: String,
        slot_index: usize,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TimelineImageEntry {
    /// Identifiant stable dans la vue : `clip_id` ou `seq:{instance}:{slot}`.
    pub item_key: String,
    /// Identifiant à sélectionner dans la timeline (clip ou instance de séquenceur).
    pub select_clip_id: String,
    pub track_id: String,
    pub track_name: String,
    pub track_visible: bool,
    pub track_locked: bool,
    pub track_index: usize,
    pub asset_id: String,
    pub asset_name: String,
    pub asset_path: String,
    pub asset_sha256: String,
    pub width: u32,
    pub height: u32,
    pub start_us: i64,
    pub duration_us: i64,
    pub disabled: bool,
    pub effect_count: usize,
    pub source: TimelineImageSource,
}

impl TimelineImageEntry {
    pub fn end_us(&self) -> i64 {
        self.start_us.saturating_add(self.duration_us)
    }
}

/// Une piste proposée dans le filtre, avec ses compteurs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackImageSummary {
    pub track_id: String,
    pub track_name: String,
    pub visible: bool,
    pub image_count: usize,
    pub video_clip_count: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TimelineImageSort {
    #[default]
    Chronological,
    ByTrack,
}

#[derive(Clone, Debug, Default)]
pub struct TimelineImageFilter {
    /// `None` = toutes les pistes.
    pub track_id: Option<String>,
    pub visible_tracks_only: bool,
    pub query: String,
    pub sort: TimelineImageSort,
}

/// Toutes les occurrences d'images de la chronologie, triées chronologiquement.
pub fn timeline_image_entries(composition: &Composition) -> Vec<TimelineImageEntry> {
    let track_info = |track_id: &str| {
        composition
            .tracks
            .iter()
            .enumerate()
            .find(|(_, track)| track.track_id == track_id)
            .map(|(index, track)| (index, track.name.clone(), track.visible, track.locked))
            .unwrap_or((usize::MAX, "Piste inconnue".to_owned(), true, false))
    };
    let mut entries = Vec::new();

    for clip in &composition.image_clips {
        let Some(asset) = composition.asset(&clip.asset_id) else {
            continue;
        };
        let (track_index, track_name, track_visible, track_locked) = track_info(&clip.track_id);
        entries.push(TimelineImageEntry {
            item_key: clip.clip_id.clone(),
            select_clip_id: clip.clip_id.clone(),
            track_id: clip.track_id.clone(),
            track_name,
            track_visible,
            track_locked,
            track_index,
            asset_id: asset.asset_id.clone(),
            asset_name: asset.name.clone(),
            asset_path: asset.path.clone(),
            asset_sha256: asset.sha256.clone(),
            width: asset.width,
            height: asset.height,
            start_us: clip.start_us,
            duration_us: clip.duration_us,
            disabled: composition.clip_is_disabled(&clip.clip_id),
            effect_count: composition
                .clip_effects
                .get(&clip.clip_id)
                .map_or(0, Vec::len),
            source: TimelineImageSource::ImageClip {
                design_frame_id: clip.design_frame_id.clone(),
            },
        });
    }

    for instance in &composition.image_sequencers {
        let (track_index, track_name, track_visible, track_locked) = track_info(&instance.track_id);
        let disabled = composition.clip_is_disabled(&instance.instance_id);
        let mut cursor = instance.start_us;
        for (slot_index, slot) in instance.slots.iter().enumerate() {
            let slot_start = cursor;
            cursor = cursor.saturating_add(slot.duration_us.max(0));
            let Some(asset) = slot
                .asset_id
                .as_deref()
                .and_then(|asset_id| composition.asset(asset_id))
            else {
                continue;
            };
            if asset.kind != CompositionAssetKind::Image {
                continue;
            }
            entries.push(TimelineImageEntry {
                item_key: format!("seq:{}:{}", instance.instance_id, slot.slot_id),
                select_clip_id: instance.instance_id.clone(),
                track_id: instance.track_id.clone(),
                track_name: track_name.clone(),
                track_visible,
                track_locked,
                track_index,
                asset_id: asset.asset_id.clone(),
                asset_name: asset.name.clone(),
                asset_path: asset.path.clone(),
                asset_sha256: asset.sha256.clone(),
                width: asset.width,
                height: asset.height,
                start_us: slot_start,
                duration_us: slot.duration_us,
                disabled,
                effect_count: 0,
                source: TimelineImageSource::SequencerSlot {
                    instance_id: instance.instance_id.clone(),
                    slot_index,
                },
            });
        }
    }

    sort_entries(&mut entries, TimelineImageSort::Chronological);
    entries
}

fn sort_entries(entries: &mut [TimelineImageEntry], sort: TimelineImageSort) {
    match sort {
        TimelineImageSort::Chronological => entries.sort_by(|a, b| {
            (a.start_us, a.track_index, &a.item_key).cmp(&(b.start_us, b.track_index, &b.item_key))
        }),
        TimelineImageSort::ByTrack => entries.sort_by(|a, b| {
            (a.track_index, a.start_us, &a.item_key).cmp(&(b.track_index, b.start_us, &b.item_key))
        }),
    }
}

pub fn filter_timeline_images(
    entries: &[TimelineImageEntry],
    filter: &TimelineImageFilter,
) -> Vec<TimelineImageEntry> {
    let query = filter.query.trim().to_lowercase();
    let mut filtered: Vec<TimelineImageEntry> = entries
        .iter()
        .filter(|entry| {
            filter
                .track_id
                .as_deref()
                .is_none_or(|track_id| entry.track_id == track_id)
        })
        .filter(|entry| !filter.visible_tracks_only || entry.track_visible)
        .filter(|entry| {
            query.is_empty()
                || entry.asset_name.to_lowercase().contains(&query)
                || entry.track_name.to_lowercase().contains(&query)
        })
        .cloned()
        .collect();
    sort_entries(&mut filtered, filter.sort);
    filtered
}

/// Pistes portant des images ou des vidéos, dans l'ordre de la composition.
pub fn track_image_summaries(
    composition: &Composition,
    entries: &[TimelineImageEntry],
) -> Vec<TrackImageSummary> {
    composition
        .tracks
        .iter()
        .filter_map(|track| {
            let image_count = entries
                .iter()
                .filter(|entry| entry.track_id == track.track_id)
                .count();
            let video_clip_count = composition
                .video_clips
                .iter()
                .filter(|clip| clip.track_id == track.track_id)
                .count();
            (image_count > 0 || video_clip_count > 0).then(|| TrackImageSummary {
                track_id: track.track_id.clone(),
                track_name: track.name.clone(),
                visible: track.visible,
                image_count,
                video_clip_count,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::{
        CompositionAsset, CompositionTrack, ImageClip, VideoClip,
        image_sequencer::{ImageSequencerInstance, SequencerSlot},
    };

    fn asset(id: &str, kind: CompositionAssetKind) -> CompositionAsset {
        CompositionAsset {
            asset_id: id.into(),
            kind,
            name: format!("{id}.png"),
            path: format!("C:/medias/{id}.png"),
            sha256: format!("sha-{id}"),
            duration_us: 0,
            width: 1920,
            height: 1080,
            fps_num: 0,
            fps_den: 1,
            waveform_path: None,
        }
    }

    fn fixture() -> Composition {
        let mut composition = Composition::blank("projet-test", "Chronologie 01");
        let first = composition.tracks[0].track_id.clone();
        composition.tracks[0].name = "V_Fond".into();
        composition.tracks.push(CompositionTrack {
            track_id: "track-b".into(),
            name: "V_Indice".into(),
            locked: false,
            visible: false,
            muted: false,
        });
        composition.tracks.push(CompositionTrack {
            track_id: "track-c".into(),
            name: "B-roll".into(),
            locked: false,
            visible: true,
            muted: false,
        });
        for id in ["a1", "a2", "a3"] {
            composition
                .assets
                .push(asset(id, CompositionAssetKind::Image));
        }
        composition
            .assets
            .push(asset("v1", CompositionAssetKind::Video));
        let image = |clip_id: &str, asset_id: &str, track: &str, start_us: i64| ImageClip {
            clip_id: clip_id.into(),
            asset_id: asset_id.into(),
            track_id: track.into(),
            start_us,
            duration_us: 1_000_000,
            design_frame_id: None,
            scene_id: None,
            auto_timing: false,
        };
        composition
            .image_clips
            .push(image("c-late", "a2", &first, 5_000_000));
        composition
            .image_clips
            .push(image("c-early", "a1", "track-b", 1_000_000));
        composition.video_clips.push(VideoClip {
            clip_id: "v-clip".into(),
            asset_id: "v1".into(),
            track_id: "track-c".into(),
            start_us: 0,
            source_in_us: 0,
            duration_us: 2_000_000,
        });
        composition
            .image_sequencers
            .push(ImageSequencerInstance::new(
                "seq-1",
                first,
                2_000_000,
                1_500_000,
                vec![
                    SequencerSlot::new("slot-1", 0, Some("a3".into()), 1_000_000),
                    SequencerSlot::new("slot-2", 1, None, 500_000),
                ],
            ));
        composition
    }

    #[test]
    fn inventory_lists_clips_and_filled_sequencer_slots_chronologically() {
        let composition = fixture();
        let entries = timeline_image_entries(&composition);
        let keys: Vec<_> = entries
            .iter()
            .map(|entry| entry.item_key.as_str())
            .collect();
        assert_eq!(keys, vec!["c-early", "seq:seq-1:slot-1", "c-late"]);
        assert_eq!(entries[1].start_us, 2_000_000);
        assert_eq!(entries[1].select_clip_id, "seq-1");
        assert!(!entries[0].track_visible);
    }

    #[test]
    fn filter_by_track_visibility_query_and_sort() {
        let composition = fixture();
        let entries = timeline_image_entries(&composition);
        let first = composition.tracks[0].track_id.clone();

        let by_track = filter_timeline_images(
            &entries,
            &TimelineImageFilter {
                track_id: Some(first.clone()),
                ..Default::default()
            },
        );
        assert_eq!(by_track.len(), 2);

        let visible = filter_timeline_images(
            &entries,
            &TimelineImageFilter {
                visible_tracks_only: true,
                ..Default::default()
            },
        );
        assert!(visible.iter().all(|entry| entry.track_visible));
        assert_eq!(visible.len(), 2);

        let searched = filter_timeline_images(
            &entries,
            &TimelineImageFilter {
                query: "A2".into(),
                ..Default::default()
            },
        );
        assert_eq!(searched.len(), 1);
        assert_eq!(searched[0].item_key, "c-late");

        let ordered = filter_timeline_images(
            &entries,
            &TimelineImageFilter {
                sort: TimelineImageSort::ByTrack,
                ..Default::default()
            },
        );
        assert_eq!(ordered[0].track_id, first, "la première piste passe devant");
    }

    #[test]
    fn summaries_count_images_and_videos_per_track() {
        let composition = fixture();
        let entries = timeline_image_entries(&composition);
        let summaries = track_image_summaries(&composition, &entries);
        assert_eq!(summaries.len(), 3);
        let broll = summaries.iter().find(|s| s.track_id == "track-c").unwrap();
        assert_eq!((broll.image_count, broll.video_clip_count), (0, 1));
        let fond = &summaries[0];
        assert_eq!(fond.image_count, 2);
    }
}
