//! Joint la vidéo publiée au montage qui l’a produite (lecture seule).

use super::{
    AnalyticsError, AnalyticsResult, PostMortemReport, TimelineClipSpan, VideoAnalyticsSnapshot,
    build_post_mortem_report, store::ChannelAnalyticsStore,
};
use crate::editing_studio::{Composition, StudioStore};
use crate::storage::Database;
use serde_json::{Value, json};
use std::collections::HashMap;

const MAX_LABEL_CHARS: usize = 60;

/// `reference` : identifiant du projet, numéro de dossier (`00000017`) ou vidéo publiée.
/// Seul le compte donné est lu ; `channel_id` restreint à une de ses chaînes.
pub fn report(
    account_id: &str,
    channel_id: Option<&str>,
    reference: &str,
    composition_id: Option<&str>,
) -> AnalyticsResult<PostMortemReport> {
    let store = ChannelAnalyticsStore::open()?;
    let snapshot = match store.video_snapshot_for_project(account_id, channel_id, &project_id(reference)?)? {
        Some(snapshot) => Some(snapshot),
        None => store.video_snapshot_by_external_id(account_id, channel_id, reference)?,
    };
    let snapshot = snapshot.ok_or_else(|| not_linked(&format!("« {reference} »")))?;
    let composition = match snapshot.linked_project_id.as_deref() {
        Some(project_id) => load_composition(project_id, composition_id)?,
        None => None,
    };
    Ok(build_post_mortem_report(
        &snapshot,
        composition.as_ref().map(Composition::duration_us),
        &composition.as_ref().map(clip_spans).unwrap_or_default(),
    ))
}

/// Courbe à dessiner au-dessus de la timeline du projet.
pub fn curve_for_project(
    account_id: &str,
    channel_id: Option<&str>,
    reference: &str,
    composition_id: Option<&str>,
) -> AnalyticsResult<Value> {
    let project_id = project_id(reference)?;
    let snapshot = ChannelAnalyticsStore::open()?
        .video_snapshot_for_project(account_id, channel_id, &project_id)?
        .ok_or_else(|| not_linked("ce projet"))?;
    if snapshot.retention_curve.is_empty() {
        return Err(AnalyticsError::new(
            "no_retention_curve",
            format!(
                "Aucune courbe de rétention enregistrée pour cette vidéo {}. Mets à jour l’audience de la chaîne ; les vidéos peu vues n’en ont pas toujours.",
                snapshot.platform.label()
            ),
        ));
    }
    let duration_us = load_composition(&project_id, composition_id)?
        .as_ref()
        .map(Composition::duration_us);
    Ok(curve_json(&snapshot, duration_us))
}

fn curve_json(snapshot: &VideoAnalyticsSnapshot, composition_duration_us: Option<i64>) -> Value {
    let report = build_post_mortem_report(snapshot, composition_duration_us, &[]);
    let points: Vec<Value> = snapshot
        .retention_curve
        .iter()
        .map(|point| json!({ "ratio": point.ratio, "watchPct": point.watch_pct }))
        .collect();
    let drops: Vec<Value> = report
        .top_drops
        .iter()
        .map(|found| json!({
            "startRatio": found.drop.start_ratio,
            "endRatio": found.drop.end_ratio,
            "dropPts": found.drop.drop_pts,
        }))
        .collect();
    json!({
        "platform": report.platform,
        "externalVideoId": report.external_video_id,
        "title": report.title,
        "views": report.views,
        "publishedDurationUs": report.published_duration_us,
        "durationDriftWarning": report.duration_drift_warning,
        "hookSec": report.hook_sec,
        "hookHoldPct": report.hook_hold_pct,
        "points": points,
        "drops": drops,
    })
}

fn not_linked(subject: &str) -> AnalyticsError {
    AnalyticsError::new(
        "analytics_not_linked",
        format!(
            "Aucune statistique reliée à {subject}. Colle le lien de la vidéo publiée sur son sujet dans le plan de chaîne, puis mets à jour l’audience."
        ),
    )
}

/// Accepte aussi le numéro de dossier, celui qu’on lit dans `project/`.
fn project_id(reference: &str) -> AnalyticsResult<String> {
    let reference = reference.trim();
    let projects = Database::open()
        .and_then(|database| database.list_project_registry(false))
        .map_err(|error| AnalyticsError::new("database_error", error))?;
    Ok(projects
        .into_iter()
        .find(|project| project.folder_id == reference)
        .map_or_else(|| reference.to_owned(), |project| project.project_id))
}

/// Sans identifiant, prend le premier montage du projet. Un projet sans montage donne `None`.
fn load_composition(
    project_id: &str,
    composition_id: Option<&str>,
) -> AnalyticsResult<Option<Composition>> {
    let studio_error = |error: String| AnalyticsError::new("studio_error", error);
    let studio = StudioStore::open().map_err(studio_error)?;
    let composition_id = match composition_id {
        Some(id) => Some(id.to_owned()),
        None => studio
            .list_composition_ids(project_id)
            .map_err(studio_error)?
            .into_iter()
            .next(),
    };
    match composition_id {
        Some(id) => studio.get_composition(project_id, &id).map_err(studio_error),
        None => Ok(None),
    }
}

/// Clips réellement vus ou entendus : ni clip désactivé, ni piste masquée ou muette.
fn clip_spans(composition: &Composition) -> Vec<TimelineClipSpan> {
    let assets: HashMap<&str, &str> = composition
        .assets
        .iter()
        .map(|asset| (asset.asset_id.as_str(), asset.name.as_str()))
        .collect();
    let asset = |id: &str| assets.get(id).copied().unwrap_or(id).to_owned();
    let span = |kind: &str, clip_id: &str, track_id: &str, start_us: i64, duration_us: i64, label: &str| {
        let track = composition.tracks.iter().find(|track| track.track_id == track_id);
        let silent = track.is_some_and(|track| if kind == "audio" { track.muted } else { !track.visible });
        if silent || composition.disabled_clip_ids.contains(clip_id) {
            return None;
        }
        let label = label.split_whitespace().collect::<Vec<_>>().join(" ");
        Some(TimelineClipSpan {
            clip_id: clip_id.to_owned(),
            track_id: track_id.to_owned(),
            kind: kind.to_owned(),
            label: label.chars().take(MAX_LABEL_CHARS).collect(),
            start_us,
            end_us: start_us.saturating_add(duration_us),
        })
    };

    let mut spans = Vec::new();
    spans.extend(composition.video_clips.iter().filter_map(|clip| {
        span("video", &clip.clip_id, &clip.track_id, clip.start_us, clip.duration_us, &asset(&clip.asset_id))
    }));
    spans.extend(composition.image_clips.iter().filter_map(|clip| {
        span("image", &clip.clip_id, &clip.track_id, clip.start_us, clip.duration_us, &asset(&clip.asset_id))
    }));
    spans.extend(composition.text_clips.iter().filter_map(|clip| {
        span("text", &clip.clip_id, &clip.track_id, clip.start_us, clip.duration_us, &clip.text)
    }));
    spans.extend(composition.graphic_clips.iter().filter_map(|clip| {
        span("graphic", &clip.clip_id, &clip.track_id, clip.start_us, clip.duration_us, &clip.label)
    }));
    spans.extend(composition.quiz_clips.iter().filter_map(|clip| {
        span("quiz", &clip.clip_id, &clip.track_id, clip.start_us, clip.duration_us, &clip.draft.question)
    }));
    spans.extend(composition.image_sequencers.iter().filter_map(|sequencer| {
        let label = format!("Séquence de {} images", sequencer.slots.len());
        span("sequence", &sequencer.instance_id, &sequencer.track_id, sequencer.start_us, sequencer.duration_us, &label)
    }));
    spans.extend(composition.audio_clips.iter().filter_map(|clip| {
        let label = if clip.narration_text.trim().is_empty() { asset(&clip.asset_id) } else { clip.narration_text.clone() };
        let start_us = composition.effective_audio_clip_start_us(&clip.clip_id, clip.start_us);
        span("audio", &clip.clip_id, &clip.track_id, start_us, clip.duration_us, &label)
    }));
    spans
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::channel_analytics::{AnalyticsPlatform, RetentionPoint};
    use crate::editing_studio::{CompositionTrack, TextClip};

    fn text(clip_id: &str, track_id: &str, start_us: i64) -> TextClip {
        serde_json::from_value(json!({
            "clip_id": clip_id, "track_id": track_id, "start_us": start_us, "duration_us": 2_000_000,
            "text": format!("Texte\nde {clip_id}"), "font_size_px": 40.0, "color_hex": "#ffffff",
            "x_percent": 50.0, "y_percent": 50.0, "alignment": "center", "bold": false,
        }))
        .unwrap()
    }

    fn track(track_id: &str, visible: bool) -> CompositionTrack {
        serde_json::from_value(json!({ "track_id": track_id, "name": track_id, "visible": visible })).unwrap()
    }

    #[test]
    fn hidden_and_disabled_clips_never_explain_a_drop() {
        let mut composition = Composition::blank("projet", "Montage");
        composition.tracks = vec![track("visible", true), track("masquee", false)];
        composition.text_clips = vec![
            text("a", "visible", 0),
            text("b", "masquee", 0),
            text("c", "visible", 1_000_000),
        ];
        composition.disabled_clip_ids.insert("c".to_owned());
        let spans = clip_spans(&composition);
        assert_eq!(spans.len(), 1);
        assert_eq!((spans[0].clip_id.as_str(), spans[0].label.as_str()), ("a", "Texte de a"));
        assert_eq!(spans[0].end_us, 2_000_000);
    }

    #[test]
    fn the_ribbon_receives_the_drops_computed_for_the_report() {
        let mut snapshot =
            VideoAnalyticsSnapshot::unknown("acc", "ch", AnalyticsPlatform::Youtube, "abc12345678".into());
        snapshot.published_duration_us = Some(100_000_000);
        snapshot.retention_curve = [(0.0, 100.0), (0.05, 80.0), (0.5, 60.0)]
            .map(|(ratio, watch_pct)| RetentionPoint { ratio, watch_pct, relative_performance: None })
            .to_vec();
        let curve = curve_json(&snapshot, Some(110_000_000));
        assert_eq!(curve["points"].as_array().unwrap().len(), 3);
        assert_eq!(curve["drops"], json!([{ "startRatio": 0.0, "endRatio": 0.05, "dropPts": 20.0 }]));
        assert_eq!(curve["hookSec"], json!(30.0));
        assert_eq!(curve["durationDriftWarning"], json!(true));
        assert_eq!(curve["views"], Value::Null);
    }
}
