use crate::editing_studio::{
    Composition, CompositionTrack, MAX_COMPOSITION_TRACKS, TextAlignment, TextClip,
};

const CAPCUT_CAPTIONS_TRACK_ID: &str = "track-captions";
const CAPCUT_CAPTIONS_TRACK_NAME: &str = "Légendes CapCut";

fn caption_track_identity(composition: &Composition) -> (String, String, usize) {
    let used_ids = composition
        .tracks
        .iter()
        .map(|track| track.track_id.as_str())
        .collect::<std::collections::HashSet<_>>();
    let track_id = if !used_ids.contains(CAPCUT_CAPTIONS_TRACK_ID) {
        CAPCUT_CAPTIONS_TRACK_ID.to_owned()
    } else {
        (2..)
            .map(|suffix| format!("track-t{suffix}"))
            .find(|candidate| !used_ids.contains(candidate.as_str()))
            .expect("unbounded track id suffixes always provide an unused id")
    };
    let existing_names = composition
        .tracks
        .iter()
        .map(|track| track.name.as_str())
        .collect::<std::collections::HashSet<_>>();
    let track_name = if !existing_names.contains(CAPCUT_CAPTIONS_TRACK_NAME) {
        CAPCUT_CAPTIONS_TRACK_NAME.to_owned()
    } else {
        (2..)
            .map(|suffix| format!("{CAPCUT_CAPTIONS_TRACK_NAME} {suffix}"))
            .find(|candidate| !existing_names.contains(candidate.as_str()))
            .expect("unbounded track name suffixes always provide an unused name")
    };
    let insert_at = composition
        .tracks
        .iter()
        .rposition(|track| track.track_id.starts_with("track-t"))
        .map_or(composition.tracks.len(), |index| index + 1);
    (track_id, track_name, insert_at)
}

fn seconds_to_microseconds(seconds: f64, label: &str) -> Result<i64, String> {
    let micros = seconds * 1_000_000.0;
    if !seconds.is_finite() || seconds < 0.0 || !micros.is_finite() || micros > i64::MAX as f64 {
        return Err(format!(
            "Le timecode {label} d’une légende CapCut est invalide."
        ));
    }
    Ok(micros.round() as i64)
}

pub(super) fn capcut_caption_candidate(
    composition: &Composition,
    captions: &[(String, f64, f64)],
) -> Result<(Composition, String), String> {
    if captions.is_empty() {
        return Err("Le précontrôle ne fournit aucune légende CapCut à importer.".into());
    }
    if composition.tracks.len() >= MAX_COMPOSITION_TRACKS {
        return Err(format!(
            "Le montage a atteint sa limite de {MAX_COMPOSITION_TRACKS} pistes."
        ));
    }

    let (track_id, track_name, insert_at) = caption_track_identity(composition);
    let mut candidate = composition.clone();
    candidate.tracks.insert(
        insert_at,
        CompositionTrack {
            track_id: track_id.clone(),
            name: track_name,
            locked: false,
            visible: true,
            muted: false,
        },
    );
    for (text, start_seconds, duration_seconds) in captions {
        let text = text.trim();
        if text.is_empty() {
            return Err(
                "Le précontrôle contient une légende sans texte; rien n’a été importé.".into(),
            );
        }
        let start_us = seconds_to_microseconds(*start_seconds, "de début")?;
        let duration_us = seconds_to_microseconds(*duration_seconds, "de durée")?;
        if duration_us <= 0 {
            return Err("La durée d’une légende CapCut doit être supérieure à zéro.".into());
        }
        candidate.text_clips.push(TextClip {
            clip_id: format!("capcut-caption-{}", uuid::Uuid::new_v4()),
            track_id: track_id.clone(),
            start_us,
            duration_us,
            text: text.to_owned(),
            font_size_px: 52.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 85.0,
            alignment: TextAlignment::Center,
            bold: true,
            box_style: None,
        });
    }
    candidate.validate()?;
    Ok((candidate, track_id))
}

impl super::CompositionEditorState {
    /// Adds every detected CapCut caption on a new native text track as one undoable edit.
    pub fn import_capcut_captions(
        &mut self,
        captions: &[(String, f64, f64)],
    ) -> Result<String, String> {
        if self.read_only() {
            self.reject_read_only_edit();
            return Err(self
                .error
                .clone()
                .unwrap_or_else(|| "Le montage est temporairement en lecture seule.".into()));
        }
        if self.loading || self.saving || self.media_import_pending() {
            return Err(
                "Attends la fin du chargement, de l’enregistrement ou de l’import en cours.".into(),
            );
        }
        let composition = self
            .active
            .as_ref()
            .ok_or_else(|| "Aucun montage actif ne peut recevoir les légendes.".to_owned())?;
        let (candidate, track_id) = capcut_caption_candidate(composition, captions)?;

        self.snapshot_undo();
        self.active = Some(candidate);
        self.mark_changed();
        Ok(track_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn composition(tracks: Vec<CompositionTrack>) -> Composition {
        let mut composition = Composition::blank("project-1", "Montage");
        composition.tracks = tracks;
        composition
    }

    fn track(id: &str, name: &str) -> CompositionTrack {
        CompositionTrack {
            track_id: id.into(),
            name: name.into(),
            locked: false,
            visible: true,
            muted: false,
        }
    }

    #[test]
    fn capcut_captions_get_a_dedicated_text_track_and_native_clips() {
        let source = composition(vec![
            track("track-v1", "Vidéo"),
            track("track-t1", "Titres"),
            track("track-a1", "Audio"),
        ]);

        let (candidate, track_id) =
            capcut_caption_candidate(&source, &[("Bonjour".into(), 1.25, 2.5)]).unwrap();

        assert_eq!(track_id, CAPCUT_CAPTIONS_TRACK_ID);
        assert_eq!(candidate.tracks[2].name, CAPCUT_CAPTIONS_TRACK_NAME);
        assert_eq!(candidate.tracks[2].track_id, track_id);
        assert_eq!(candidate.tracks[2].visible, true);
        assert_eq!(candidate.tracks[2].locked, false);
        assert_eq!(candidate.tracks[2].muted, false);
        assert_eq!(candidate.tracks[3].track_id, "track-a1");
        let clip = &candidate.text_clips[0];
        assert_eq!(clip.track_id, track_id);
        assert_eq!(clip.start_us, 1_250_000);
        assert_eq!(clip.duration_us, 2_500_000);
        assert_eq!(clip.text, "Bonjour");
        assert_eq!(clip.font_size_px, 52.0);
        assert_eq!(clip.color_hex, "#FFFFFF");
        assert_eq!(clip.x_percent, 50.0);
        assert_eq!(clip.y_percent, 85.0);
        assert_eq!(clip.alignment, TextAlignment::Center);
        assert!(clip.bold);
        assert!(clip.box_style.is_none());
        assert_eq!(
            source.tracks.len(),
            3,
            "source remains untouched until commit"
        );
    }

    #[test]
    fn repeated_capcut_imports_allocate_distinct_track_ids_and_names() {
        let source = composition(vec![
            track("track-captions", "Légendes CapCut"),
            track("track-t2", "Légendes CapCut 2"),
        ]);

        let (candidate, track_id) =
            capcut_caption_candidate(&source, &[("Bonjour".into(), 0.0, 1.0)]).unwrap();

        assert_eq!(track_id, "track-t3");
        assert_eq!(candidate.tracks[2].name, "Légendes CapCut 3");
        assert_eq!(candidate.text_clips[0].track_id, track_id);
    }

    #[test]
    fn invalid_capcut_caption_batch_does_not_produce_a_candidate() {
        let source = composition(vec![track("track-v1", "Vidéo")]);
        for captions in [
            vec![("  ".into(), 0.0, 1.0)],
            vec![("Texte".into(), f64::NAN, 1.0)],
            vec![("Texte".into(), 0.0, 0.0)],
        ] {
            assert!(capcut_caption_candidate(&source, &captions).is_err());
            assert_eq!(source.tracks.len(), 1);
            assert!(source.text_clips.is_empty());
        }
        assert!(capcut_caption_candidate(&source, &[]).is_err());
    }

    #[test]
    fn capcut_import_rejects_a_composition_at_the_track_limit() {
        let mut source = Composition::blank("project-1", "Montage");
        source.tracks = (0..MAX_COMPOSITION_TRACKS)
            .map(|index| track(&format!("track-{index}"), &format!("Piste {index}")))
            .collect();

        let result = capcut_caption_candidate(&source, &[("Bonjour".into(), 0.0, 1.0)]);

        assert!(result.is_err());
        assert_eq!(source.tracks.len(), MAX_COMPOSITION_TRACKS);
        assert!(source.text_clips.is_empty());
    }
}
