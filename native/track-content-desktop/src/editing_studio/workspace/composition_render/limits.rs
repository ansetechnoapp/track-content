//! Render limits, preview dimensions, range validation, and safe path helpers.

use super::PreviewSpec;
use tc_core::agent_runtime_contract::{
    STUDIO_PREVIEW_AUTO_DURATION_US, STUDIO_PREVIEW_AUTO_THRESHOLD_US, STUDIO_PREVIEW_MAX_RANGE_US,
    STUDIO_PREVIEW_RANGE_UNSPECIFIED_US,
};
use crate::editing_studio::{Composition, CompositionRenderEngine};

const MAX_RENDER_SECONDS: f64 = 3_600.0;
const MAX_RENDER_FRAMES: u128 = 216_000;
const MAX_RENDER_BYTES: f64 = 24.0 * 1024.0 * 1024.0 * 1024.0;

pub(super) fn safe_component(value: &str) -> Result<String, String> {
    if value.is_empty()
        || value.len() > 120
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(
            "L’identifiant du projet ou du montage ne peut pas former un chemin sûr.".into(),
        );
    }
    Ok(value.to_owned())
}

pub(super) fn safe_file_stem(value: &str) -> String {
    let stem = value
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_'))
        .take(64)
        .collect::<String>();
    if stem.is_empty() {
        "montage".into()
    } else {
        stem
    }
}

pub(super) fn validate_render_limits(
    composition: &Composition,
    is_preview: bool,
) -> Result<(), String> {
    validate_render_limits_for_duration(composition, is_preview, None)
}

pub(super) fn validate_render_limits_for_duration(
    composition: &Composition,
    is_preview: bool,
    rendered_duration_us: Option<i64>,
) -> Result<(), String> {
    if composition.render_engine == CompositionRenderEngine::Hyperframes
        && composition
            .video_clips
            .iter()
            .any(|clip| (composition.video_playback_rate(&clip.clip_id) - 1.0).abs() > f64::EPSILON)
    {
        return Err(
            "HyperFrames ne prend pas encore en charge la vitesse variable des clips vidéo.".into(),
        );
    }
    if composition.render_engine == CompositionRenderEngine::Hyperframes
        && composition.audio_clips.len() > 48
    {
        return Err("HyperFrames accepte au plus 48 clips audio sources par rendu.".into());
    }
    if !is_preview
        && composition.render_engine == CompositionRenderEngine::PixiWebcodecs
        && !composition.text_audio.motion_elements.is_empty()
    {
        return Err(
            "L’export final avec motion design reste bloqué jusqu’à la validation visuelle du parcours PixiJS/WebGL 2/WebCodecs.".into(),
        );
    }
    let width = composition.width;
    let height = composition.height;
    let minimum_side = if is_preview { 2 } else { 360 };
    let maximum_side = if is_preview { 8192 } else { 3840 };
    if width < minimum_side
        || height < minimum_side
        || width > maximum_side
        || height > maximum_side
        || (!is_preview && (!width.is_multiple_of(2) || !height.is_multiple_of(2)))
    {
        let mode = if is_preview {
            "La source de l’aperçu"
        } else {
            "La résolution du rendu final"
        };
        let constraint = if is_preview {
            "doit avoir des côtés entiers"
        } else {
            "doit être paire et avoir des côtés"
        };
        return Err(format!(
            "{mode} {constraint} compris entre {minimum_side} et {maximum_side} px."
        ));
    }

    let fps_num = composition.fps_num;
    let fps_den = composition.fps_den;
    let fps = f64::from(fps_num) / f64::from(fps_den);
    if fps_num == 0 || fps_den == 0 || !fps.is_finite() || !(1.0..=60.0).contains(&fps) {
        return Err(
            "La cadence du rendu doit être comprise entre 1 et 60 images par seconde.".into(),
        );
    }

    let duration_us = rendered_duration_us
        .unwrap_or_else(|| composition.duration_us())
        .max(0) as u128;
    let denominator = 1_000_000_u128 * u128::from(fps_den);
    let numerator = duration_us * u128::from(fps_num);
    let frame_count = numerator.div_ceil(denominator);
    let duration_seconds = frame_count as f64 * f64::from(fps_den) / f64::from(fps_num);
    if frame_count == 0 || frame_count > MAX_RENDER_FRAMES || duration_seconds > MAX_RENDER_SECONDS
    {
        return Err("La durée du rendu doit être comprise entre une image et 60 minutes.".into());
    }

    let (encoded_width, encoded_height) = if is_preview {
        preview_encoded_dimensions_with_limit(
            width,
            height,
            composition
                .text_audio
                .creative
                .cost_profile
                .preview_short_side_px(),
        )?
    } else {
        (width, height)
    };
    let estimated_video_bytes =
        f64::from(encoded_width) * f64::from(encoded_height) * fps * 0.24 * duration_seconds / 8.0
            * 1.25;
    if !estimated_video_bytes.is_finite() || estimated_video_bytes > MAX_RENDER_BYTES * 0.8 {
        return Err("Le flux H.264 temporaire estimé dépasserait la limite de 24 Gio. Réduis la résolution ou la durée du montage.".into());
    }

    let mut video_clips = composition.video_clips.iter().collect::<Vec<_>>();
    video_clips.sort_by(|left, right| {
        left.track_id
            .cmp(&right.track_id)
            .then_with(|| left.start_us.cmp(&right.start_us))
            .then_with(|| left.duration_us.cmp(&right.duration_us))
    });
    for pair in video_clips.windows(2) {
        if pair[0].track_id == pair[1].track_id
            && pair[1].start_us < pair[0].start_us.saturating_add(pair[0].duration_us)
        {
            return Err(
                "La composition contient des clips vidéo qui se chevauchent; déplace-les avant le rendu."
                    .into(),
            );
        }
    }
    Ok(())
}

/// Règle jumelle de `tools/render-dimensions.mjs` : mise à l’échelle uniforme,
/// sans agrandissement, petit côté plafonné par le profil (360/450/540 px), grand côté à 3840 px,
/// sortie paire. Refuse les sources extrêmes si l’arrondi demanderait un
/// agrandissement pour atteindre le minimum encodable de 2 px.
#[cfg(test)]
pub(super) fn preview_encoded_dimensions(width: u32, height: u32) -> Result<(u32, u32), String> {
    preview_encoded_dimensions_with_limit(width, height, 360)
}

pub(super) fn preview_encoded_dimensions_with_limit(
    width: u32,
    height: u32,
    max_short_side_px: u32,
) -> Result<(u32, u32), String> {
    if width < 2 || height < 2 || width > 8192 || height > 8192 {
        return Err("La source de l’aperçu doit mesurer entre 2 et 8192 px par côté.".into());
    }
    let short_side = f64::from(width.min(height));
    let long_side = f64::from(width.max(height));
    let scale = (f64::from(max_short_side_px) / short_side)
        .min(3840.0 / long_side)
        .min(1.0);
    let scaled_width = f64::from(width) * scale;
    let scaled_height = f64::from(height) * scale;
    if scaled_width < 2.0 || scaled_height < 2.0 {
        return Err(
            "L’aperçu ne peut pas respecter le ratio source tout en gardant au moins 2 px par côté.".into(),
        );
    }
    let even_nearest_without_upscale = |scaled: f64, source: u32| {
        let nearest = (scaled / 2.0).round() * 2.0;
        (nearest as u32).min((source / 2) * 2)
    };
    let encoded = (
        even_nearest_without_upscale(scaled_width, width),
        even_nearest_without_upscale(scaled_height, height),
    );
    if encoded.0 < 2 || encoded.1 < 2 || encoded.0 > 3840 || encoded.1 > 3840 {
        return Err(
            "L’aperçu ne peut pas respecter le ratio source dans les dimensions encodables.".into(),
        );
    }
    Ok(encoded)
}

pub(super) fn resolve_preview_range(
    composition: &Composition,
    preview: &mut PreviewSpec,
) -> Result<(), String> {
    if preview.start_us == STUDIO_PREVIEW_RANGE_UNSPECIFIED_US
        && preview.end_us == STUDIO_PREVIEW_RANGE_UNSPECIFIED_US
    {
        let duration_us = composition.duration_us();
        if duration_us <= STUDIO_PREVIEW_AUTO_THRESHOLD_US {
            return Err(
                "Indique une plage de preview; l’aperçu automatique de 180 secondes est réservé aux compositions de plus de 10 minutes.".into(),
            );
        }
        preview.start_us = 0;
        preview.end_us = duration_us.min(STUDIO_PREVIEW_AUTO_DURATION_US);
    }
    Ok(())
}

pub(super) fn validate_preview_range(
    composition: &Composition,
    preview: &PreviewSpec,
) -> Result<(), String> {
    if preview.start_us < 0
        || preview.end_us <= preview.start_us
        || preview.end_us.saturating_sub(preview.start_us) > STUDIO_PREVIEW_MAX_RANGE_US
        || preview.source_duration_us != composition.duration_us()
        || preview.end_us > preview.source_duration_us
    {
        return Err(
            "Le preview doit rester dans la composition et couvrir de 1 à 180 secondes.".into(),
        );
    }
    if preview.frame_times_us.len() > 120
        || preview
            .frame_times_us
            .iter()
            .any(|time| *time < preview.start_us || *time >= preview.end_us)
    {
        return Err(
            "Les images ciblées doivent rester dans la plage et ne pas dépasser 120 instants."
                .into(),
        );
    }
    Ok(())
}
