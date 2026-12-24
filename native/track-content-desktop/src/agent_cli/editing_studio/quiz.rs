use super::{MAX_REQUEST_BYTES, SCHEMA_VERSION, read_json};
use crate::agent_cli::print_json;
use crate::editing_studio::{
    Composition, CompositionAspectRatio, CompositionAssetKind, QuizClip, StudioStore,
};
use crate::editing_studio::write_guard::commit_agent_write;
use crate::quiz_video::Draft;
use serde::Deserialize;
use serde_json::{Value, json};

const MAX_QUIZ_OPERATIONS: usize = 100;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct QuizEditRequest {
    project_id: String,
    composition_id: String,
    expected_revision: u64,
    operations: Vec<QuizOperation>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum QuizOperation {
    Add {
        clip_id: String,
        start_us: i64,
        draft: Draft,
        #[serde(default)]
        track_id: Option<String>,
        #[serde(default)]
        clue_asset_id: Option<String>,
        #[serde(default)]
        cta_text: Option<String>,
    },
    Update {
        clip_id: String,
        #[serde(default)]
        draft: Option<Draft>,
        #[serde(default)]
        start_us: Option<i64>,
        #[serde(default)]
        track_id: Option<String>,
        #[serde(default)]
        duration_seconds: Option<u32>,
        #[serde(default)]
        clue_asset_id: Option<String>,
        #[serde(default)]
        clear_clue_asset: bool,
        #[serde(default)]
        cta_text: Option<String>,
        #[serde(default)]
        background_color: Option<String>,
        #[serde(default)]
        accent_color: Option<String>,
        #[serde(default)]
        secondary_color: Option<String>,
    },
    Delete {
        clip_id: String,
    },
    Unpack {
        clip_id: String,
    },
}

pub fn apply(request_path: &str) -> Result<(), String> {
    let request: QuizEditRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    if request.operations.is_empty() || request.operations.len() > MAX_QUIZ_OPERATIONS {
        return Err(format!(
            "operations doit contenir de 1 à {MAX_QUIZ_OPERATIONS} mutations Quiz."
        ));
    }

    let mut store = StudioStore::open()?;
    let mut composition = store
        .list_compositions(&request.project_id)?
        .into_iter()
        .find(|composition| composition.composition_id == request.composition_id)
        .ok_or_else(|| "La composition demandée est introuvable.".to_owned())?;
    if composition.revision != request.expected_revision {
        return Err(format!(
            "Révision périmée : attendue {}, actuelle {}. Recharge la composition avant de réessayer.",
            request.expected_revision, composition.revision
        ));
    }

    let previous_revision = composition.revision;
    let mut results = Vec::with_capacity(request.operations.len());
    for (index, operation) in request.operations.iter().enumerate() {
        results.push(
            apply_operation(&mut composition, operation)
                .map_err(|error| format!("Opération Quiz {} refusée : {error}", index + 1))?,
        );
    }
    composition.validate()?;

    let saved = commit_agent_write(&mut store, &composition, "Édition du quiz")?;
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": request.project_id,
        "composition_id": request.composition_id,
        "previous_revision": previous_revision,
        "saved_revision": saved.revision,
        "operation_results": results,
        "composition": saved,
    }))
}

fn apply_operation(
    composition: &mut Composition,
    operation: &QuizOperation,
) -> Result<Value, String> {
    match operation {
        QuizOperation::Add {
            clip_id,
            start_us,
            draft,
            track_id,
            clue_asset_id,
            cta_text,
        } => {
            validate_draft(draft)?;
            if !CompositionAspectRatio::supports_quiz_layout(composition.width, composition.height)
                || composition.aspect_ratio.is_some_and(|ratio| {
                    !ratio.matches_dimensions(composition.width, composition.height)
                })
            {
                return Err(
                    "Les templates Quiz nécessitent une composition exacte 9:16 ou 16:9."
                        .to_owned(),
                );
            }
            if clip_id.trim().is_empty()
                || composition
                    .quiz_clips
                    .iter()
                    .any(|clip| clip.clip_id == *clip_id)
                || composition
                    .video_clips
                    .iter()
                    .any(|clip| clip.clip_id == *clip_id)
                || composition
                    .audio_clips
                    .iter()
                    .any(|clip| clip.clip_id == *clip_id)
                || composition
                    .image_clips
                    .iter()
                    .any(|clip| clip.clip_id == *clip_id)
                || composition
                    .text_clips
                    .iter()
                    .any(|clip| clip.clip_id == *clip_id)
            {
                return Err("clip_id doit être renseigné et unique dans la composition.".to_owned());
            }
            let track_id = if let Some(track_id) = track_id {
                if composition.track_index(track_id).is_none() {
                    return Err("La piste ciblée n’existe pas dans cette composition.".to_owned());
                }
                if composition.track_is_locked(track_id) {
                    return Err("La piste de destination est verrouillée.".to_owned());
                }
                track_id.clone()
            } else {
                let id = composition
                    .add_track()
                    .ok_or_else(crate::editing_studio::track_limit_reached_message)?;
                if let Some(track) = composition
                    .tracks
                    .iter_mut()
                    .find(|track| track.track_id == id)
                {
                    track.name = format!("QUIZ · {}", draft.country_id.to_uppercase());
                }
                id
            };

            let mut draft = draft.clone();
            clamp_draft_duration(&mut draft);
            let duration_us = i64::from(draft.duration_seconds) * 1_000_000;
            let start_us = snap_to_frame(
                (*start_us).max(0).min(
                    crate::editing_studio::MAX_COMPOSITION_DURATION_US.saturating_sub(duration_us),
                ),
                composition.fps_num,
                composition.fps_den,
            )
            .min(crate::editing_studio::MAX_COMPOSITION_DURATION_US.saturating_sub(duration_us));
            if track_has_overlap(composition, &track_id, start_us, duration_us, None) {
                return Err(
                    "La piste sélectionnée est occupée sur cette durée; choisis une piste libre ou omets track_id pour créer une piste Quiz dédiée.".to_owned(),
                );
            }
            validate_clue_asset(composition, clue_asset_id.as_deref())?;
            let mut clip = QuizClip::from_draft(clip_id.clone(), track_id, start_us, draft);
            clip.clue_asset_id = clue_asset_id.clone();
            if let Some(cta_text) = cta_text {
                clip.cta_text = cta_text.clone();
            }
            clip.set_duration_seconds(clip.draft.duration_seconds);
            composition.quiz_clips.push(clip);
            Ok(json!({
                "action":"add",
                "clip_id":clip_id,
                "track_id":composition.quiz_clips.last().map(|clip| clip.track_id.as_str()),
                "start_us":start_us,
                "duration_us":duration_us,
            }))
        }
        QuizOperation::Update {
            clip_id,
            draft,
            start_us,
            track_id,
            duration_seconds,
            clue_asset_id,
            clear_clue_asset,
            cta_text,
            background_color,
            accent_color,
            secondary_color,
        } => {
            if *clear_clue_asset && clue_asset_id.is_some() {
                return Err("Utilise clue_asset_id ou clear_clue_asset, pas les deux.".to_owned());
            }
            let index = composition
                .quiz_clips
                .iter()
                .position(|clip| clip.clip_id == *clip_id)
                .ok_or("Le clip Quiz ciblé n’existe pas.")?;
            let current_track_id = composition.quiz_clips[index].track_id.clone();
            if composition.track_is_locked(&current_track_id) {
                return Err("La piste du Quiz est verrouillée.".to_owned());
            }
            if let Some(draft) = draft {
                validate_draft(draft)?;
                let template_changed =
                    composition.quiz_clips[index].draft.template_id != draft.template_id;
                let mut draft = draft.clone();
                clamp_draft_duration(&mut draft);
                if template_changed && !composition.quiz_clips[index].customized {
                    let defaults = QuizClip::from_draft(
                        clip_id.clone(),
                        current_track_id.clone(),
                        composition.quiz_clips[index].start_us,
                        draft.clone(),
                    );
                    composition.quiz_clips[index].background_color = defaults.background_color;
                    composition.quiz_clips[index].accent_color = defaults.accent_color;
                    composition.quiz_clips[index].secondary_color = defaults.secondary_color;
                }
                composition.quiz_clips[index].draft = draft;
            }
            if let Some(seconds) = duration_seconds {
                composition.quiz_clips[index].draft.duration_seconds = *seconds;
            }
            let duration = composition.quiz_clips[index].draft.duration_seconds;
            composition.quiz_clips[index].set_duration_seconds(duration);
            if let Some(asset_id) = clue_asset_id {
                validate_clue_asset(composition, Some(asset_id))?;
                composition.quiz_clips[index].clue_asset_id = Some(asset_id.clone());
            } else if *clear_clue_asset {
                composition.quiz_clips[index].clue_asset_id = None;
            }
            if let Some(cta_text) = cta_text {
                composition.quiz_clips[index].cta_text = cta_text.clone();
            }
            if let Some(color) = background_color {
                validate_color_hex(color)?;
                composition.quiz_clips[index].background_color = color.clone();
            }
            if let Some(color) = accent_color {
                validate_color_hex(color)?;
                composition.quiz_clips[index].accent_color = color.clone();
            }
            if let Some(color) = secondary_color {
                validate_color_hex(color)?;
                composition.quiz_clips[index].secondary_color = color.clone();
            }
            let target_track_id = track_id.clone().unwrap_or_else(|| current_track_id.clone());
            if composition.track_index(&target_track_id).is_none() {
                return Err("La piste Quiz de destination n’existe pas.".to_owned());
            }
            if composition.track_is_locked(&target_track_id) {
                return Err("La piste Quiz de destination est verrouillée.".to_owned());
            }
            let duration_us = composition.quiz_clips[index].duration_us;
            let target_start_us =
                start_us.map_or(composition.quiz_clips[index].start_us, |requested| {
                    snap_to_frame(
                        requested.max(0).min(
                            crate::editing_studio::MAX_COMPOSITION_DURATION_US
                                .saturating_sub(duration_us),
                        ),
                        composition.fps_num,
                        composition.fps_den,
                    )
                    .min(
                        crate::editing_studio::MAX_COMPOSITION_DURATION_US
                            .saturating_sub(duration_us),
                    )
                });
            if track_has_overlap(
                composition,
                &target_track_id,
                target_start_us,
                duration_us,
                Some(clip_id),
            ) {
                return Err("La piste Quiz de destination est occupée sur cette durée.".to_owned());
            }
            composition.quiz_clips[index].track_id = target_track_id;
            composition.quiz_clips[index].start_us = target_start_us;
            composition.quiz_clips[index].customized = true;
            Ok(json!({"action":"update","clip_id":clip_id}))
        }
        QuizOperation::Delete { clip_id } => {
            let index = composition
                .quiz_clips
                .iter()
                .position(|clip| clip.clip_id == *clip_id)
                .ok_or("Le clip Quiz ciblé n’existe pas.")?;
            let track_id = composition.quiz_clips[index].track_id.clone();
            if composition.track_is_locked(&track_id) {
                return Err("La piste du Quiz est verrouillée.".to_owned());
            }
            composition.quiz_clips.remove(index);
            composition
                .keyframes
                .retain(|keyframe| keyframe.clip_id != *clip_id);
            composition.unlink_clip(clip_id);
            Ok(json!({"action":"delete","clip_id":clip_id}))
        }
        QuizOperation::Unpack { clip_id } => {
            let before_text_count = composition.text_clips.len();
            crate::editing_studio::unpack_quiz_clip_in_composition(composition, clip_id)?;
            Ok(json!({
                "action":"unpack",
                "clip_id":clip_id,
                "generated_text_layers":composition.text_clips.len().saturating_sub(before_text_count),
            }))
        }
    }
}

fn validate_draft(draft: &Draft) -> Result<(), String> {
    if !crate::quiz_video::TEMPLATES
        .iter()
        .any(|template| template.id == draft.template_id)
    {
        return Err("Le template Quiz demandé n’existe pas.".to_owned());
    }
    if !crate::quiz_video::COUNTRIES
        .iter()
        .any(|country| country.id == draft.country_id)
    {
        return Err("Le pays du Quiz demandé n’existe pas.".to_owned());
    }
    if draft.version != crate::quiz_video::VERSION {
        return Err("La version du brouillon Quiz n’est pas prise en charge.".to_owned());
    }
    if draft.options.len() != 3 || draft.correct_index >= 3 {
        return Err(
            "Un Quiz doit comporter exactement trois options et une bonne réponse A, B ou C."
                .to_owned(),
        );
    }
    if draft.question.trim().is_empty()
        || draft.options.iter().any(|option| option.trim().is_empty())
    {
        return Err("La question et les trois options doivent être renseignées.".to_owned());
    }
    Ok(())
}

fn clamp_draft_duration(draft: &mut Draft) {
    draft.duration_seconds = draft.duration_seconds.clamp(
        crate::quiz_video::MIN_DURATION_SECONDS,
        crate::quiz_video::MAX_DURATION_SECONDS,
    );
}

fn validate_clue_asset(composition: &Composition, asset_id: Option<&str>) -> Result<(), String> {
    let Some(asset_id) = asset_id else {
        return Ok(());
    };
    let asset = composition
        .asset(asset_id)
        .ok_or("L’image d’indice doit déjà être importée dans la composition.")?;
    if asset.kind != CompositionAssetKind::Image {
        return Err("L’indice visuel optionnel doit être une image.".to_owned());
    }
    Ok(())
}

fn validate_color_hex(color: &str) -> Result<(), String> {
    if color.len() != 7
        || !color.starts_with('#')
        || !color[1..].chars().all(|value| value.is_ascii_hexdigit())
    {
        return Err("Les couleurs Quiz doivent utiliser le format hexadécimal #RRGGBB.".to_owned());
    }
    Ok(())
}

fn track_has_overlap(
    composition: &Composition,
    track_id: &str,
    start_us: i64,
    duration_us: i64,
    except_clip_id: Option<&str>,
) -> bool {
    let overlaps = |track: &str, start: i64, duration: i64| {
        track == track_id
            && start < start_us.saturating_add(duration_us)
            && start_us < start.saturating_add(duration)
    };
    composition
        .video_clips
        .iter()
        .any(|clip| overlaps(&clip.track_id, clip.start_us, clip.duration_us))
        || composition
            .image_clips
            .iter()
            .any(|clip| overlaps(&clip.track_id, clip.start_us, clip.duration_us))
        || composition
            .text_clips
            .iter()
            .any(|clip| overlaps(&clip.track_id, clip.start_us, clip.duration_us))
        || composition
            .audio_clips
            .iter()
            .any(|clip| overlaps(&clip.track_id, clip.start_us, clip.duration_us))
        || composition.quiz_clips.iter().any(|clip| {
            Some(clip.clip_id.as_str()) != except_clip_id
                && overlaps(&clip.track_id, clip.start_us, clip.duration_us)
        })
}

fn snap_to_frame(time_us: i64, fps_num: u32, fps_den: u32) -> i64 {
    if fps_num == 0 || fps_den == 0 {
        return time_us.max(0);
    }
    let frame =
        (time_us.max(0) as f64 * f64::from(fps_num) / (1_000_000.0 * f64::from(fps_den))).round();
    (frame * 1_000_000.0 * f64::from(fps_den) / f64::from(fps_num)).round() as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn portrait_composition() -> Composition {
        let mut composition = Composition::blank("quiz-test", "Quiz test");
        composition.set_aspect_ratio(CompositionAspectRatio::Portrait9x16);
        composition
    }

    fn ghana_draft() -> Draft {
        let mut draft = Draft::for_country("ghana");
        draft.template_id = "africa-flags-scanner".to_owned();
        draft
    }

    #[test]
    fn add_quiz_clamps_duration_and_creates_dedicated_track() {
        let mut composition = portrait_composition();
        let mut draft = ghana_draft();
        draft.duration_seconds = 99;
        let result = apply_operation(
            &mut composition,
            &QuizOperation::Add {
                clip_id: "quiz-ghana".to_owned(),
                start_us: 8_000_000,
                draft,
                track_id: None,
                clue_asset_id: None,
                cta_text: Some("Tu avais bon ? Commente A, B ou C".to_owned()),
            },
        )
        .unwrap();

        assert_eq!(result["start_us"], 8_000_000);
        assert_eq!(composition.quiz_clips.len(), 1);
        assert_eq!(composition.quiz_clips[0].duration_us, 15_000_000);
        assert_eq!(composition.quiz_clips[0].draft.duration_seconds, 15);
        assert!(composition.quiz_clips[0].track_id.starts_with("track-"));
        assert!(composition.validate().is_ok());
    }

    #[test]
    fn quiz_update_and_unpack_work_without_a_window() {
        let mut composition = portrait_composition();
        apply_operation(
            &mut composition,
            &QuizOperation::Add {
                clip_id: "quiz-ghana".to_owned(),
                start_us: 8_000_000,
                draft: ghana_draft(),
                track_id: None,
                clue_asset_id: None,
                cta_text: None,
            },
        )
        .unwrap();
        let mut updated = ghana_draft();
        updated.question = "Quel pays est représenté ?".to_owned();
        updated.duration_seconds = 7;
        apply_operation(
            &mut composition,
            &QuizOperation::Update {
                clip_id: "quiz-ghana".to_owned(),
                draft: Some(updated),
                start_us: Some(10_000_000),
                track_id: None,
                duration_seconds: None,
                clue_asset_id: None,
                clear_clue_asset: false,
                cta_text: Some("Écris ta réponse en commentaire".to_owned()),
                background_color: Some("#112233".to_owned()),
                accent_color: None,
                secondary_color: None,
            },
        )
        .unwrap();
        assert_eq!(composition.quiz_clips[0].duration_us, 7_000_000);
        assert_eq!(composition.quiz_clips[0].start_us, 10_000_000);
        assert_eq!(composition.quiz_clips[0].background_color, "#112233");
        assert_eq!(
            composition.quiz_clips[0].cta_text,
            "Écris ta réponse en commentaire"
        );

        apply_operation(
            &mut composition,
            &QuizOperation::Unpack {
                clip_id: "quiz-ghana".to_owned(),
            },
        )
        .unwrap();
        assert!(composition.quiz_clips.is_empty());
        assert!(composition.text_clips.len() >= 8);
        assert!(composition.validate().is_ok());
    }

    #[test]
    fn add_quiz_supports_landscape_and_rejects_unsupported_ratios_and_templates() {
        let mut composition = Composition::blank("quiz-test", "Quiz test");
        composition.width = 1080;
        composition.height = 1080;
        composition.aspect_ratio = None;
        let error = apply_operation(
            &mut composition,
            &QuizOperation::Add {
                clip_id: "quiz-ghana".to_owned(),
                start_us: 0,
                draft: ghana_draft(),
                track_id: None,
                clue_asset_id: None,
                cta_text: None,
            },
        )
        .unwrap_err();
        assert!(error.contains("9:16 ou 16:9"));

        let mut landscape = Composition::blank("quiz-landscape-test", "Quiz paysage");
        landscape.set_aspect_ratio(CompositionAspectRatio::Landscape16x9);
        apply_operation(
            &mut landscape,
            &QuizOperation::Add {
                clip_id: "quiz-landscape".to_owned(),
                start_us: 0,
                draft: ghana_draft(),
                track_id: None,
                clue_asset_id: None,
                cta_text: None,
            },
        )
        .unwrap();
        assert_eq!(landscape.quiz_clips.len(), 1);
        assert!(landscape.validate().is_ok());

        let mut composition = portrait_composition();
        let mut draft = ghana_draft();
        draft.template_id = "missing-template".to_owned();
        let error = apply_operation(
            &mut composition,
            &QuizOperation::Add {
                clip_id: "quiz-ghana".to_owned(),
                start_us: 0,
                draft,
                track_id: None,
                clue_asset_id: None,
                cta_text: None,
            },
        )
        .unwrap_err();
        assert!(error.contains("template Quiz"));
        assert!(composition.quiz_clips.is_empty());
    }
}
