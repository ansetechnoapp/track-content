use super::{MAX_REQUEST_BYTES, SCHEMA_VERSION, print_json, read_json};
use crate::editing_studio::{
    Composition, CompositionAssetKind, MAX_COMPOSITION_DURATION_US, MAX_COMPOSITION_TRACKS,
    PreparedRecapClip, RECAP_TRACK_NAME, RecapFrame, RecapPlacement, RecapScope, RecapSource,
    RecapWorkspace, StudioStore, TimelineRecapConfig, collect_recap_sources, extract_recap_frames,
    frame_to_us, import_recap_media, plan_recap_shots, recap_composition_name, render_recap,
    storyboard_recap, us_to_frame,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::HashSet, path::PathBuf, sync::atomic::AtomicBool};

const MAX_SELECTED_CLIP_IDS: usize = 512;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RecapRequest {
    project_id: String,
    composition_id: String,
    expected_revision: u64,
    config: TimelineRecapConfig,
    #[serde(default)]
    selected_clip_ids: Vec<String>,
    /// Required for `placement: playhead`; CLI runs have no live Studio playhead.
    #[serde(default)]
    playhead_us: Option<i64>,
}

struct RecapPlan {
    sources: Vec<RecapSource>,
    shots: Vec<crate::editing_studio::RecapShot>,
    insertion_start_us: i64,
    estimated_duration_us: i64,
    estimated_composition: Value,
}

pub fn plan(request_path: &str) -> Result<(), String> {
    let request: RecapRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    let store = StudioStore::open()?;
    let composition = find_composition(&store, &request.project_id, &request.composition_id)?;
    check_revision(&composition, request.expected_revision)?;
    let plan = prepare_plan(&composition, &request)?;

    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "read_only": true,
        "project_id": request.project_id,
        "composition_id": request.composition_id,
        "expected_revision": request.expected_revision,
        "config": request.config,
        "selected_clip_ids": request.selected_clip_ids,
        "selection_used": matches!(&request.config.scope, RecapScope::SelectedClipsOnly),
        "sources": plan.sources.iter().map(source_summary).collect::<Vec<_>>(),
        "shots": plan.shots.iter().map(shot_summary).collect::<Vec<_>>(),
        "insertion": {
            "placement": request.config.placement,
            "start_us": plan.insertion_start_us,
            "duration_us_estimate": plan.estimated_duration_us,
            "track_name": RECAP_TRACK_NAME
        },
        "estimated_composition": plan.estimated_composition,
    }))
}

pub fn generate(request_path: &str) -> Result<(), String> {
    let request: RecapRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    let mut store = StudioStore::open()?;
    let mut composition = find_composition(&store, &request.project_id, &request.composition_id)?;
    check_revision(&composition, request.expected_revision)?;
    let plan = prepare_plan(&composition, &request)?;

    let teaser_composition_id = uuid::Uuid::new_v4().to_string();
    let workspace = RecapWorkspace::create(&request.project_id, &teaser_composition_id)?;
    let cancelled = AtomicBool::new(false);
    let mut imported_copy: Option<PathBuf> = None;

    let generated = (|| {
        let frames = extract_recap_frames(&workspace, &plan.shots, &cancelled)?;
        let mut progress = |line: String| eprintln!("{line}");
        let baked = render_recap(
            &composition,
            &workspace,
            &request.config,
            &frames,
            &mut progress,
            &cancelled,
        )?;
        let (asset, copied_path) =
            import_recap_media(&request.project_id, &request.composition_id, &baked)?;
        imported_copy = Some(copied_path.clone());

        let prepared = PreparedRecapClip {
            project_id: request.project_id.clone(),
            composition_id: request.composition_id.clone(),
            #[cfg(test)]
            edit_revision: request.expected_revision,
            config: request.config.clone(),
            teaser_composition_id: workspace.teaser_composition_id.clone(),
            render_key: baked.render_key.clone(),
            shot_count: frames.len(),
            asset,
            #[cfg(test)]
            copied_path,
            replaces_clip_id: None,
        };
        let receipt = prepared.apply_to_composition(&mut composition, plan.insertion_start_us)?;

        // save_composition validates and commits one revision-checked SQLite transaction.
        // Its CAS check also catches edits made after the initial expected_revision check.
        let saved = store.save_composition(&composition)?;
        imported_copy = None;
        Ok::<_, String>((saved, receipt, baked, frames.len()))
    })();

    match generated {
        Ok((saved, receipt, baked, shot_count)) => {
            let intermediate_cleanup_warning = workspace
                .discard_intermediate_media()
                .err()
                .map(|error| error.to_string());
            print_json(&json!({
                "schema_version": SCHEMA_VERSION,
                "project_id": request.project_id,
                "composition_id": request.composition_id,
                "previous_revision": request.expected_revision,
                "saved_revision": saved.revision,
                "render_key": baked.render_key,
                "shot_count": shot_count,
                "inserted": {
                    "clip_id": receipt.clip_id,
                    "asset_id": receipt.asset_id,
                    "track_id": receipt.track_id,
                    "start_us": receipt.start_us,
                    "duration_us": receipt.duration_us,
                    "style": receipt.style,
                    "replaced_clip_id": receipt.replaced_clip_id,
                },
                "intermediate_cleanup_warning": intermediate_cleanup_warning,
                "composition": saved,
            }))
        }
        Err(error) => {
            let mut cleanup_errors = Vec::new();
            if let Some(path) = imported_copy
                && let Err(cleanup_error) = remove_imported_copy(&path)
            {
                cleanup_errors.push(cleanup_error);
            }
            if let Err(cleanup_error) = workspace.discard() {
                cleanup_errors.push(format!(
                    "Impossible de supprimer le dossier temporaire du teaser : {cleanup_error}"
                ));
            }
            if cleanup_errors.is_empty() {
                Err(error)
            } else {
                Err(format!(
                    "{error} Nettoyage incomplet : {}",
                    cleanup_errors.join(" ")
                ))
            }
        }
    }
}

fn remove_imported_copy(path: &std::path::Path) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!(
            "Impossible de supprimer la copie du teaser {} : {error}",
            path.display()
        )),
    }
}

fn find_composition(
    store: &StudioStore,
    project_id: &str,
    composition_id: &str,
) -> Result<Composition, String> {
    if project_id.trim().is_empty() || composition_id.trim().is_empty() {
        return Err("project_id et composition_id sont obligatoires.".to_owned());
    }
    store
        .list_compositions(project_id)?
        .into_iter()
        .find(|composition| composition.composition_id == composition_id)
        .ok_or_else(|| "La composition demandée n’existe pas dans ce projet.".to_owned())
}

fn check_revision(composition: &Composition, expected: u64) -> Result<(), String> {
    if expected == 0 {
        return Err("expected_revision doit être une révision positive.".to_owned());
    }
    if composition.revision == expected {
        Ok(())
    } else {
        Err(format!(
            "Révision périmée : attendue {expected}, actuelle {}. Recharge la composition avant de réessayer.",
            composition.revision
        ))
    }
}

fn prepare_plan(composition: &Composition, request: &RecapRequest) -> Result<RecapPlan, String> {
    request.config.validate()?;
    if request
        .playhead_us
        .is_some_and(|playhead_us| playhead_us < 0)
    {
        return Err("playhead_us doit être supérieur ou égal à zéro.".to_owned());
    }
    let insertion_start_us = match request.config.placement {
        RecapPlacement::CompositionStart => 0,
        RecapPlacement::Playhead => request
            .playhead_us
            .filter(|playhead_us| *playhead_us >= 0)
            .ok_or_else(|| {
                "playhead_us positif ou nul est obligatoire pour placement: playhead.".to_owned()
            })?,
    };
    let selected_clip_ids = validate_selected_clip_ids(composition, &request.selected_clip_ids)?;
    let sources = collect_recap_sources(composition, &request.config.scope, &selected_clip_ids)?;
    let shots = plan_recap_shots(&sources, request.config.style, request.config.duration_us)?;
    let placeholder_frames = shots
        .iter()
        .cloned()
        .map(|shot| RecapFrame {
            shot,
            path: PathBuf::new(),
            sha256: String::new(),
            width: composition.width,
            height: composition.height,
        })
        .collect::<Vec<_>>();
    let storyboard = storyboard_recap(
        request.config.style,
        &placeholder_frames,
        composition.width,
        composition.height,
        request.config.include_sfx,
    )?;
    let rendered_frames = us_to_frame(composition, storyboard.total_us).max(1);
    let estimated_duration_us = frame_to_us(composition, rendered_frames);
    if insertion_start_us.saturating_add(estimated_duration_us) > MAX_COMPOSITION_DURATION_US {
        return Err(
            "Le teaser dépasserait la durée maximale de la composition à son point d’insertion."
                .to_owned(),
        );
    }
    validate_teaser_track_target(composition, insertion_start_us, estimated_duration_us)?;

    let overlay_clip_count = if storyboard.overlay.is_some() { 1 } else { 0 };
    let audio_clip_count = storyboard.sfx.len();
    let unique_sfx_count = storyboard.effects().len();
    let image_clip_count = storyboard.cells.len() + overlay_clip_count;
    let mut estimated_track_names = (0..storyboard.track_count)
        .map(|index| format!("{RECAP_TRACK_NAME} {}", index + 1))
        .collect::<Vec<_>>();
    if request.config.include_sfx {
        estimated_track_names.push("Bruitages".to_owned());
    }
    let estimated_composition = json!({
        "name": recap_composition_name(request.config.style),
        "render_engine": "hyperframes",
        "width": composition.width,
        "height": composition.height,
        "fps_num": composition.fps_num.max(1),
        "fps_den": composition.fps_den.max(1),
        "duration_us": estimated_duration_us,
        "track_count": estimated_track_names.len(),
        "track_names": estimated_track_names,
        "image_clips": image_clip_count,
        "audio_clips": audio_clip_count,
        "assets": image_clip_count + unique_sfx_count,
        "shot_cells": storyboard.cells.len(),
        "overlay_clip_count": overlay_clip_count,
        "sound_effect_cues": audio_clip_count,
        "sound_effect_assets": storyboard.effects(),
    });

    Ok(RecapPlan {
        sources,
        shots,
        insertion_start_us,
        estimated_duration_us,
        estimated_composition,
    })
}

fn validate_selected_clip_ids(
    composition: &Composition,
    ids: &[String],
) -> Result<HashSet<String>, String> {
    if ids.len() > MAX_SELECTED_CLIP_IDS {
        return Err(format!(
            "selected_clip_ids accepte au plus {MAX_SELECTED_CLIP_IDS} identifiants."
        ));
    }
    let visible_tracks = composition
        .tracks
        .iter()
        .filter(|track| track.visible)
        .map(|track| track.track_id.as_str())
        .collect::<HashSet<_>>();
    let mut selected = HashSet::with_capacity(ids.len());
    for clip_id in ids {
        if clip_id.trim().is_empty() || clip_id.trim() != clip_id {
            return Err(
                "selected_clip_ids ne peut pas contenir un identifiant vide ou entouré d’espaces."
                    .into(),
            );
        }
        if !selected.insert(clip_id.clone()) {
            return Err(format!(
                "selected_clip_ids contient deux fois « {clip_id} »."
            ));
        }
        let (track_id, asset_id, expected_kind) = if let Some(clip) = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == *clip_id)
        {
            (&clip.track_id, &clip.asset_id, CompositionAssetKind::Video)
        } else if let Some(clip) = composition
            .image_clips
            .iter()
            .find(|clip| clip.clip_id == *clip_id)
        {
            (&clip.track_id, &clip.asset_id, CompositionAssetKind::Image)
        } else {
            return Err(format!(
                "selected_clip_ids contient « {clip_id} », absent des clips vidéo et image de la composition."
            ));
        };
        if !visible_tracks.contains(track_id.as_str()) {
            return Err(format!(
                "Le clip sélectionné « {clip_id} » se trouve sur une piste masquée."
            ));
        }
        let asset = composition.asset(asset_id).ok_or_else(|| {
            format!("Le clip sélectionné « {clip_id} » ne référence aucun média valide.")
        })?;
        if asset.kind != expected_kind {
            return Err(format!(
                "Le média du clip sélectionné « {clip_id} » n’est pas du type attendu."
            ));
        }
    }
    Ok(selected)
}

fn validate_teaser_track_target(
    composition: &Composition,
    start_us: i64,
    duration_us: i64,
) -> Result<(), String> {
    let Some(track) = composition
        .tracks
        .iter()
        .find(|track| track.name == RECAP_TRACK_NAME)
    else {
        if composition.tracks.len() >= MAX_COMPOSITION_TRACKS {
            return Err(format!(
                "La composition atteint sa limite de {MAX_COMPOSITION_TRACKS} pistes et ne peut pas créer la piste {RECAP_TRACK_NAME}."
            ));
        }
        return Ok(());
    };
    if track.locked {
        return Err(
            "La piste Teaser est verrouillée ; déverrouille-la pour y insérer un teaser.".into(),
        );
    }
    if !track.visible {
        return Err(
            "La piste Teaser est masquée ; rends-la visible pour y insérer un teaser.".into(),
        );
    }
    let end_us = start_us.saturating_add(duration_us);
    if composition.video_clips.iter().any(|clip| {
        clip.track_id == track.track_id
            && start_us < clip.start_us.saturating_add(clip.duration_us)
            && clip.start_us < end_us
    }) {
        return Err("Un teaser existant occupe déjà cette plage sur la piste Teaser.".into());
    }
    Ok(())
}

fn source_summary(source: &RecapSource) -> Value {
    json!({
        "clip_id": source.clip_id,
        "asset_id": source.asset_id,
        "track_id": source.track_id,
        "kind": source.kind,
        "timeline_start_us": source.timeline_start_us,
        "duration_us": source.duration_us,
        "source_probe_us": source.source_probe_us,
    })
}

fn shot_summary(shot: &crate::editing_studio::RecapShot) -> Value {
    json!({
        "shot_index": shot.shot_index,
        "source": source_summary(&shot.source),
        "on_screen_us": shot.on_screen_us,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::{CompositionAspectRatio, CompositionAsset, RecapStyle};

    fn source_composition() -> Composition {
        let mut composition = Composition::blank("recap-cli-test", "Montage");
        composition.width = 1920;
        composition.height = 1080;
        composition.aspect_ratio = Some(CompositionAspectRatio::Landscape16x9);
        for index in 0..4 {
            let clip_id = format!("clip-{index}");
            let asset_id = format!("asset-{index}");
            composition.assets.push(CompositionAsset {
                asset_id: asset_id.clone(),
                kind: CompositionAssetKind::Video,
                name: format!("{asset_id}.mp4"),
                path: format!("C:/missing/{asset_id}.mp4"),
                sha256: "a".repeat(64),
                duration_us: 5_000_000,
                width: 1920,
                height: 1080,
                fps_num: 30,
                fps_den: 1,
                waveform_path: None,
                source_path: None,
            });
            composition
                .video_clips
                .push(crate::editing_studio::VideoClip {
                    clip_id,
                    asset_id,
                    track_id: composition.tracks[0].track_id.clone(),
                    start_us: i64::from(index) * 5_000_000,
                    source_in_us: 0,
                    duration_us: 5_000_000,
                });
        }
        composition
    }

    fn request(scope: RecapScope, selected_clip_ids: Vec<String>) -> RecapRequest {
        RecapRequest {
            project_id: "recap-cli-test".to_owned(),
            composition_id: "composition-test".to_owned(),
            expected_revision: 1,
            config: TimelineRecapConfig {
                scope,
                style: RecapStyle::FlashZapping,
                duration_us: 3_000_000,
                include_sfx: true,
                placement: RecapPlacement::Playhead,
            },
            selected_clip_ids,
            playhead_us: Some(1_000_000),
        }
    }

    #[test]
    fn plan_reports_sources_shots_and_derived_composition_without_mutating_source() {
        let composition = source_composition();
        let before = serde_json::to_value(&composition).unwrap();
        let request = request(
            RecapScope::SelectedClipsOnly,
            (0..4).map(|index| format!("clip-{index}")).collect(),
        );

        let plan = prepare_plan(&composition, &request).unwrap();

        assert_eq!(serde_json::to_value(&composition).unwrap(), before);
        assert_eq!(plan.sources.len(), 4);
        assert_eq!(plan.shots.len(), 4);
        assert_eq!(plan.estimated_composition["shot_cells"], 4);
        assert_eq!(
            plan.estimated_composition["duration_us"],
            plan.estimated_duration_us
        );
        assert_eq!(plan.insertion_start_us, 1_000_000);
    }

    #[test]
    fn selected_clip_ids_must_be_unique_existing_visible_image_or_video_clips() {
        let composition = source_composition();
        let duplicate = vec!["clip-0".to_owned(), "clip-0".to_owned()];
        assert!(validate_selected_clip_ids(&composition, &duplicate).is_err());
        assert!(validate_selected_clip_ids(&composition, &["missing".to_owned()]).is_err());

        let hidden_track_id = "hidden-track";
        let mut hidden = composition.clone();
        hidden.tracks[0].track_id = hidden_track_id.to_owned();
        hidden.tracks[0].visible = false;
        for clip in &mut hidden.video_clips {
            clip.track_id = hidden_track_id.to_owned();
        }
        assert!(validate_selected_clip_ids(&hidden, &["clip-0".to_owned()]).is_err());
    }
}
