//! Source discovery and deterministic planning for native B-roll insertion.
use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use super::{Composition, CompositionAsset, CompositionAssetKind, VideoClip};
use crate::project_media_paths::{ProjectMediaCategory, ProjectMediaPaths};

pub const BROLL_SOURCE_MARGIN_US: i64 = 500_000;
pub const BROLL_MIN_SHOT_US: i64 = 1_200_000;
pub const BROLL_MAX_SHOT_US: i64 = 3_500_000;
const BROLL_MAX_SOURCES: usize = 200;
const BROLL_MAX_PLAN_CLIPS: usize = 2_000;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
pub enum BrollPacingStrategy {
    VoiceSync,
    CadenceUs { cadence_us: i64 },
    FillSelection,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoScalingMode {
    CenterCrop,
    FitBlurBackdrop,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BrollUnderSupply {
    Loop,
    #[default]
    Partial,
}

#[derive(Clone, Debug)]
pub struct BrollSource {
    pub asset: CompositionAsset,
    /// Scene transition timestamps in source coordinates.
    pub scene_change_times_us: Vec<i64>,
    pub warning: Option<String>,
}

#[derive(Clone, Debug)]
pub struct BrollPlanOptions {
    pub target_track_id: String,
    pub start_us: i64,
    pub duration_us: i64,
    pub strategy: BrollPacingStrategy,
    pub under_supply: BrollUnderSupply,
    pub fill_selection: Option<(i64, i64)>,
}

#[derive(Clone, Debug, Serialize)]
pub struct BrollPlannedClip {
    pub clip_id: String,
    pub asset_id: String,
    pub track_id: String,
    pub start_us: i64,
    pub source_in_us: i64,
    pub duration_us: i64,
    pub source_name: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct BrollPlan {
    pub project_id: String,
    pub composition_id: String,
    pub target_track_id: String,
    pub start_us: i64,
    pub requested_end_us: i64,
    pub coverage_end_us: i64,
    pub requested_duration_us: i64,
    pub coverage_us: i64,
    pub clips: Vec<BrollPlannedClip>,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct PreparedBrollAssembly {
    pub project_id: String,
    pub composition_id: String,
    pub edit_revision: u64,
    pub assets: Vec<CompositionAsset>,
    pub plan: BrollPlan,
    pub copied_paths: Vec<PathBuf>,
}

#[cfg(test)]
impl PreparedBrollAssembly {
    pub(crate) fn discard_uncommitted_copies(&self) {
        for path in &self.copied_paths {
            let _ = fs::remove_file(path);
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct BrollAssemblyReceipt {
    pub status: &'static str,
    pub project_id: String,
    pub composition_id: String,
    pub target_track_id: String,
    pub start_us: i64,
    pub end_us: i64,
    pub requested_duration_us: i64,
    pub coverage_us: i64,
    pub inserted_clip_count: usize,
    pub clips: Vec<BrollPlannedClip>,
    pub warnings: Vec<String>,
    pub undo_available: bool,
}

/// Lists valid video assets already in the composition, project B-roll folder,
/// and optional user-selected files. Probing and scene detection are blocking
/// work and callers must invoke this on a worker thread.
pub fn discover_broll_sources(
    project_id: &str,
    composition: &Composition,
    additional_paths: &[PathBuf],
) -> Result<(Vec<BrollSource>, Vec<String>), String> {
    if composition.project_id != project_id {
        return Err("Le projet et la composition ne correspondent pas.".into());
    }
    let paths = ProjectMediaPaths::for_project_id(project_id)?;
    let broll_directory = paths.existing_category_directory(ProjectMediaCategory::Broll)?;
    let mut candidates = Vec::<PathBuf>::new();
    candidates.extend(
        composition
            .assets
            .iter()
            .filter(|asset| asset.kind == CompositionAssetKind::Video)
            .map(|asset| PathBuf::from(&asset.path)),
    );
    if let Some(directory) = broll_directory.as_ref() {
        for entry in fs::read_dir(directory)
            .map_err(|error| format!("Impossible de lire le dossier B-roll : {error}"))?
        {
            let entry = entry.map_err(|error| error.to_string())?;
            let metadata = fs::symlink_metadata(entry.path())
                .map_err(|error| format!("Média B-roll illisible : {error}"))?;
            if metadata.file_type().is_file() && is_supported_video_path(&entry.path()) {
                candidates.push(entry.path());
            }
        }
    }
    candidates.extend(additional_paths.iter().cloned());
    if candidates.len() > BROLL_MAX_SOURCES {
        return Err(format!(
            "Au plus {BROLL_MAX_SOURCES} sources B-roll peuvent être analysées."
        ));
    }

    let mut seen_paths = Vec::<PathBuf>::new();
    let mut sources = Vec::new();
    let mut warnings = Vec::new();
    for path in candidates {
        let canonical = match path.canonicalize() {
            Ok(path) => path,
            Err(error) => {
                warnings.push(format!(
                    "{} · source inaccessible ({error})",
                    path.display()
                ));
                continue;
            }
        };
        if seen_paths.iter().any(|seen| same_path(seen, &canonical)) {
            continue;
        }
        seen_paths.push(canonical.clone());
        if !is_supported_video_path(&canonical) {
            warnings.push(format!(
                "{} · format vidéo non pris en charge",
                canonical.display()
            ));
            continue;
        }
        match fs::metadata(&canonical) {
            Ok(metadata)
                if metadata.is_file()
                    && metadata.len() > 0
                    && metadata.len() <= 20 * 1024 * 1024 * 1024 => {}
            Ok(_) => {
                warnings.push(format!(
                    "{} · taille ou type de fichier invalide",
                    canonical.display()
                ));
                continue;
            }
            Err(error) => {
                warnings.push(format!(
                    "{} · source illisible ({error})",
                    canonical.display()
                ));
                continue;
            }
        };
        let existing_asset = composition.assets.iter().find(|asset| {
            asset.kind == CompositionAssetKind::Video
                && Path::new(&asset.path)
                    .canonicalize()
                    .is_ok_and(|asset_path| same_path(&asset_path, &canonical))
        });
        let asset = if let Some(asset) = existing_asset {
            let actual_sha256 = match super::hash_file(&canonical) {
                Ok(hash) => hash,
                Err(error) => {
                    warnings.push(format!(
                        "{} · empreinte impossible ({error})",
                        canonical.display()
                    ));
                    continue;
                }
            };
            if !actual_sha256.eq_ignore_ascii_case(&asset.sha256) {
                warnings.push(format!(
                    "{} · le média a changé depuis son ajout au montage",
                    asset.name
                ));
                continue;
            }
            asset.clone()
        } else {
            let inspected = match super::inspect_composition_asset_media(
                &canonical,
                CompositionAssetKind::Video,
            ) {
                Ok(inspected) => inspected,
                Err(error) => {
                    warnings.push(format!(
                        "{} · non exploitable ({error})",
                        canonical.display()
                    ));
                    continue;
                }
            };
            let sha256 = match super::hash_file(&canonical) {
                Ok(hash) => hash,
                Err(error) => {
                    warnings.push(format!(
                        "{} · empreinte impossible ({error})",
                        canonical.display()
                    ));
                    continue;
                }
            };
            let asset_id = source_asset_id(&canonical);
            let name = canonical
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("B-roll")
                .to_owned();
            CompositionAsset {
                asset_id,
                kind: CompositionAssetKind::Video,
                name,
                path: canonical.to_string_lossy().into_owned(),
                sha256,
                duration_us: inspected.duration_us,
                width: inspected.width,
                height: inspected.height,
                fps_num: inspected.fps_num,
                fps_den: inspected.fps_den.max(1),
                waveform_path: None,
                source_path: None,
            }
        };
        if asset.duration_us <= BROLL_SOURCE_MARGIN_US * 2 + 250_000 {
            warnings.push(format!(
                "{} · trop court après exclusion des marges de 0,5 s",
                asset.name
            ));
            continue;
        }
        let scene_change_times_us = if asset.duration_us > 4_000_000 {
            match super::detect_scene_change_times_in_range(
                &canonical,
                BROLL_SOURCE_MARGIN_US,
                asset.duration_us - BROLL_SOURCE_MARGIN_US * 2,
            ) {
                Ok(analysis) => analysis.source_times_us,
                Err(error) => {
                    warnings.push(format!(
                        "{} · détection de scène indisponible ({error})",
                        asset.name
                    ));
                    Vec::new()
                }
            }
        } else {
            Vec::new()
        };
        sources.push(BrollSource {
            asset,
            scene_change_times_us,
            warning: None,
        });
    }
    if sources.is_empty() {
        return Err(if warnings.is_empty() {
            "Aucune source vidéo B-roll n’est disponible.".into()
        } else {
            format!("Aucune source vidéo exploitable. {}", warnings.join(" · "))
        });
    }
    Ok((sources, warnings))
}

/// Copies selected files into the canonical project B-roll folder, then
/// generates the timecode plan. No Composition data changes until the caller
/// commits the returned transaction.
pub fn prepare_broll_assembly(
    project_id: &str,
    composition: &Composition,
    edit_revision: u64,
    mut sources: Vec<BrollSource>,
    mut options: BrollPlanOptions,
    voice_pause_ends_us: &[i64],
    discovery_warnings: Vec<String>,
) -> Result<PreparedBrollAssembly, String> {
    if composition.project_id != project_id {
        return Err("Le projet a changé avant l’assemblage B-roll.".into());
    }
    let paths = ProjectMediaPaths::for_project_id(project_id)?;
    let destination_directory = paths.ensure_category_directory(ProjectMediaCategory::Broll)?;
    let mut copied_paths = Vec::new();
    let prepared = (|| {
        let mut added_assets = Vec::new();
        let mut preparation_warnings = discovery_warnings;
        for source in &mut sources {
            if let Some(existing) = composition.asset(&source.asset.asset_id) {
                if existing != &source.asset {
                    return Err(format!(
                        "Un identifiant média B-roll existe déjà avec un contenu différent : {}.",
                        source.asset.asset_id
                    ));
                }
                let existing_path = Path::new(&existing.path)
                    .canonicalize()
                    .map_err(|error| format!("La source {} a disparu : {error}", existing.name))?;
                let actual_sha256 = super::hash_file(&existing_path)?;
                if !actual_sha256.eq_ignore_ascii_case(&existing.sha256) {
                    return Err(format!(
                        "Le média {} a changé depuis l’analyse; aucun assemblage n’a été appliqué.",
                        existing.name
                    ));
                }
                continue;
            }
            let source_path = Path::new(&source.asset.path)
                .canonicalize()
                .map_err(|error| format!("La source {} a disparu : {error}", source.asset.name))?;
            if !source_path.starts_with(&destination_directory) {
                let (destination, copied) =
                    copy_to_project_broll(&paths, &source_path, &source.asset)?;
                source.asset.path = destination.to_string_lossy().into_owned();
                if copied {
                    copied_paths.push(destination);
                }
            }
            added_assets.push(source.asset.clone());
        }
        preparation_warnings.extend(sources.iter().filter_map(|source| source.warning.clone()));
        options.start_us = options.start_us.max(0);
        let plan = build_broll_plan(
            composition,
            &sources,
            &options,
            voice_pause_ends_us,
            &preparation_warnings,
        )?;
        Ok(PreparedBrollAssembly {
            project_id: project_id.to_owned(),
            composition_id: composition.composition_id.clone(),
            edit_revision,
            assets: added_assets,
            plan,
            copied_paths: copied_paths.clone(),
        })
    })();
    if prepared.is_err() {
        for path in &copied_paths {
            let _ = fs::remove_file(path);
        }
    }
    prepared
}

/// Pure planner used by modal preview, worker preparation, and unit tests.
/// It performs no file I/O and is intended to stay below the UI's 15 ms budget.
pub fn build_broll_plan(
    composition: &Composition,
    sources: &[BrollSource],
    options: &BrollPlanOptions,
    voice_pause_ends_us: &[i64],
    warnings: &[String],
) -> Result<BrollPlan, String> {
    let track = composition
        .tracks
        .iter()
        .find(|track| track.track_id == options.target_track_id)
        .ok_or("La piste cible n’existe plus dans la composition.")?;
    if track.locked {
        return Err("La piste cible est verrouillée.".into());
    }
    if sources.is_empty() || sources.len() > BROLL_MAX_SOURCES {
        return Err(format!(
            "Sélectionne entre 1 et {BROLL_MAX_SOURCES} sources valides."
        ));
    }
    let (start_us, requested_duration_us) =
        if options.strategy == BrollPacingStrategy::FillSelection {
            let (start, end) = options
                .fill_selection
                .ok_or("Marque une plage In/Out sur la timeline avant de remplir la sélection.")?;
            if start < 0 || end <= start {
                return Err("La plage In/Out sélectionnée est invalide.".into());
            }
            (start, end.saturating_sub(start))
        } else {
            (options.start_us, options.duration_us)
        };
    if start_us < 0
        || requested_duration_us <= 0
        || requested_duration_us > super::MAX_COMPOSITION_DURATION_US
        || start_us.saturating_add(requested_duration_us) > super::MAX_COMPOSITION_DURATION_US
    {
        return Err("La plage demandée est vide ou dépasse les six heures de composition.".into());
    }
    if let BrollPacingStrategy::CadenceUs { cadence_us } = &options.strategy
        && !(600_000..=5_000_000).contains(cadence_us)
    {
        return Err("La cadence doit être comprise entre 0,6 et 5 secondes.".into());
    }
    let valid_sources = sources
        .iter()
        .filter(|source| {
            source.asset.kind == CompositionAssetKind::Video
                && source.asset.duration_us > BROLL_SOURCE_MARGIN_US * 2 + 250_000
        })
        .collect::<Vec<_>>();
    if valid_sources.is_empty() {
        return Err("Aucun B-roll ne conserve une marge source exploitable de 0,5 s.".into());
    }
    let end_us = start_us.saturating_add(requested_duration_us);
    let mut slot_durations = match &options.strategy {
        BrollPacingStrategy::VoiceSync => {
            voice_sync_durations(start_us, end_us, voice_pause_ends_us)
        }
        BrollPacingStrategy::CadenceUs { cadence_us } => {
            cadence_durations(start_us, end_us, *cadence_us)
        }
        BrollPacingStrategy::FillSelection => cadence_durations(start_us, end_us, 1_500_000),
    };
    if slot_durations.is_empty() {
        slot_durations.push(requested_duration_us);
    }
    let mut usage = vec![0usize; valid_sources.len()];
    let mut previous_source = None;
    let mut clips = Vec::new();
    let mut cursor_us = start_us;
    for desired_duration_us in slot_durations {
        if cursor_us >= end_us || clips.len() >= BROLL_MAX_PLAN_CLIPS {
            break;
        }
        let source_index = choose_source(&usage, previous_source, options.under_supply);
        let Some(source_index) = source_index else {
            break;
        };
        let source = valid_sources[source_index];
        let remaining_us = end_us.saturating_sub(cursor_us);
        let available_us = source
            .asset
            .duration_us
            .saturating_sub(BROLL_SOURCE_MARGIN_US * 2);
        let clip_duration_us = desired_duration_us.min(remaining_us).min(available_us);
        if clip_duration_us <= 0 {
            break;
        }
        let source_in_us = stable_source_in(source, clip_duration_us, usage[source_index])?;
        let clip_id = uuid::Uuid::new_v4().to_string();
        clips.push(BrollPlannedClip {
            clip_id,
            asset_id: source.asset.asset_id.clone(),
            track_id: options.target_track_id.clone(),
            start_us: cursor_us,
            source_in_us,
            duration_us: clip_duration_us,
            source_name: source.asset.name.clone(),
        });
        usage[source_index] += 1;
        previous_source = Some(source_index);
        cursor_us = cursor_us.saturating_add(clip_duration_us);
    }
    if clips.is_empty() {
        return Err("Aucun clip B-roll exploitable n’a été généré.".into());
    }
    let mut target_track_sequence = composition
        .video_clips
        .iter()
        .filter(|clip| clip.track_id == options.target_track_id)
        .cloned()
        .collect::<Vec<_>>();
    target_track_sequence.extend(clips.iter().map(|clip| VideoClip {
        clip_id: clip.clip_id.clone(),
        asset_id: clip.asset_id.clone(),
        track_id: clip.track_id.clone(),
        start_us: clip.start_us,
        source_in_us: clip.source_in_us,
        duration_us: clip.duration_us,
    }));
    super::timeline_edit::validate_video_sequence(&target_track_sequence)?;
    let mut result_warnings = warnings.to_vec();
    if cursor_us < end_us {
        result_warnings.push(format!(
            "Couverture partielle : {:.1} s sur {:.1} s. Ajoute des sources ou choisis le bouclage.",
            (cursor_us - start_us) as f64 / 1_000_000.0,
            requested_duration_us as f64 / 1_000_000.0
        ));
    }
    if matches!(&options.strategy, BrollPacingStrategy::VoiceSync) && voice_pause_ends_us.is_empty()
    {
        result_warnings.push(
            "Aucune pause de voix exploitable n’a été détectée; le rythme vocal utilise une cadence de secours.".into(),
        );
    }
    Ok(BrollPlan {
        project_id: composition.project_id.clone(),
        composition_id: composition.composition_id.clone(),
        target_track_id: options.target_track_id.clone(),
        start_us,
        requested_end_us: end_us,
        coverage_end_us: cursor_us,
        requested_duration_us,
        coverage_us: cursor_us.saturating_sub(start_us),
        clips,
        warnings: result_warnings,
    })
}

fn choose_source(
    usage: &[usize],
    previous: Option<usize>,
    under_supply: BrollUnderSupply,
) -> Option<usize> {
    usage
        .iter()
        .enumerate()
        .filter(|(index, count)| {
            (under_supply == BrollUnderSupply::Loop || **count == 0)
                && (usage.len() == 1 || Some(*index) != previous)
        })
        .min_by_key(|(_, count)| **count)
        .map(|(index, _)| index)
        .or_else(|| {
            (under_supply == BrollUnderSupply::Loop)
                .then(|| {
                    usage
                        .iter()
                        .enumerate()
                        .min_by_key(|(_, count)| **count)
                        .map(|(i, _)| i)
                })
                .flatten()
        })
}

fn voice_sync_durations(start_us: i64, end_us: i64, pause_ends: &[i64]) -> Vec<i64> {
    let mut anchors = pause_ends
        .iter()
        .copied()
        .filter(|time| *time > start_us && *time < end_us)
        .collect::<Vec<_>>();
    anchors.sort_unstable();
    anchors.dedup();
    let mut durations = Vec::new();
    let mut cursor = start_us;
    while cursor < end_us && durations.len() < BROLL_MAX_PLAN_CLIPS {
        let remaining = end_us - cursor;
        if remaining <= BROLL_MAX_SHOT_US {
            durations.push(remaining);
            break;
        }
        let earliest = cursor.saturating_add(BROLL_MIN_SHOT_US);
        let latest = cursor.saturating_add(BROLL_MAX_SHOT_US);
        let pause = anchors
            .iter()
            .copied()
            .find(|time| *time >= earliest && *time <= latest);
        let duration = pause
            .map(|time| time - cursor)
            .unwrap_or_else(|| remaining.min(2_400_000));
        durations.push(duration.max(1));
        cursor = cursor.saturating_add(duration.max(1));
    }
    durations
}

fn cadence_durations(start_us: i64, end_us: i64, cadence_us: i64) -> Vec<i64> {
    let mut durations = Vec::new();
    let mut cursor = start_us;
    while cursor < end_us && durations.len() < BROLL_MAX_PLAN_CLIPS {
        let index = durations.len();
        let alternation = if index % 2 == 0 { 0.78 } else { 1.22 };
        let acceleration = 1.0 - ((index % 8) as f64 / 7.0) * 0.08;
        let target = ((cadence_us as f64) * alternation * acceleration).round() as i64;
        let duration = target
            .clamp(600_000, 5_000_000)
            .min(end_us.saturating_sub(cursor));
        durations.push(duration);
        cursor = cursor.saturating_add(duration);
    }
    durations
}

fn stable_source_in(
    source: &BrollSource,
    clip_duration_us: i64,
    source_usage: usize,
) -> Result<i64, String> {
    let min_us = BROLL_SOURCE_MARGIN_US;
    let max_us = source
        .asset
        .duration_us
        .saturating_sub(BROLL_SOURCE_MARGIN_US)
        .saturating_sub(clip_duration_us);
    if max_us < min_us {
        return Err(format!(
            "Le B-roll {} est trop court pour garder ses marges de 0,5 s.",
            source.asset.name
        ));
    }
    let span = max_us - min_us;
    let desired = min_us.saturating_add(
        ((source_usage as i64 * 1_618_033).rem_euclid(span.saturating_add(1))).max(0),
    );
    let scene = source
        .scene_change_times_us
        .iter()
        .copied()
        .filter(|time| *time >= min_us && *time <= max_us)
        .min_by_key(|time| time.abs_diff(desired));
    Ok(scene.unwrap_or(desired).clamp(min_us, max_us))
}

fn copy_to_project_broll(
    paths: &ProjectMediaPaths,
    source: &Path,
    asset: &CompositionAsset,
) -> Result<(PathBuf, bool), String> {
    let extension = source
        .extension()
        .and_then(|extension| extension.to_str())
        .ok_or("La source B-roll ne possède pas d’extension vidéo valide.")?
        .to_ascii_lowercase();
    if !matches!(extension.as_str(), "mp4" | "webm") {
        return Err("Formats vidéo pris en charge : MP4 H.264 et WebM VP9 avec alpha.".into());
    }
    let directory = paths.ensure_category_directory(ProjectMediaCategory::Broll)?;
    let destination = directory.join(format!("{}.{}", asset.asset_id, extension));
    if existing_broll_destination_matches(&destination, &asset.sha256)? {
        return Ok((destination, false));
    }
    let operation_id = format!("broll-import-{}", asset.asset_id);
    let staging_directory =
        paths.ensure_staging_directory(ProjectMediaCategory::Broll, &operation_id)?;
    let staging = staging_directory.join(format!("{}.{}", asset.asset_id, extension));
    fs::copy(source, &staging).map_err(|error| {
        format!(
            "Impossible de copier {} vers le hub média : {error}",
            source.display()
        )
    })?;
    let source_hash = super::hash_file(source)?;
    let staged_hash = super::hash_file(&staging)?;
    if !source_hash.eq_ignore_ascii_case(&asset.sha256)
        || !staged_hash.eq_ignore_ascii_case(&asset.sha256)
    {
        let _ = fs::remove_file(&staging);
        return Err("La source B-roll a changé pendant sa copie; import annulé.".into());
    }
    match fs::rename(&staging, &destination) {
        Ok(()) => Ok((destination, true)),
        Err(error) => {
            let _ = fs::remove_file(&staging);
            match existing_broll_destination_matches(&destination, &asset.sha256) {
                Ok(true) => Ok((destination, false)),
                Ok(false) => Err(format!("Impossible de terminer la copie B-roll : {error}")),
                Err(destination_error) => Err(destination_error),
            }
        }
    }
}

fn existing_broll_destination_matches(
    destination: &Path,
    expected_sha256: &str,
) -> Result<bool, String> {
    let metadata = match fs::symlink_metadata(destination) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => {
            return Err(format!(
                "Impossible de lire le fichier B-roll de destination : {error}"
            ));
        }
    };
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(
            "Le chemin de destination B-roll est occupé par un lien ou un fichier non régulier."
                .into(),
        );
    }
    if !super::hash_file(destination)?.eq_ignore_ascii_case(expected_sha256) {
        return Err("Un fichier B-roll portant cet identifiant a une empreinte différente.".into());
    }
    Ok(true)
}

fn source_asset_id(path: &Path) -> String {
    use sha2::{Digest, Sha256};
    let key = path.to_string_lossy().to_ascii_lowercase();
    format!(
        "broll-{}",
        &format!("{:x}", Sha256::digest(key.as_bytes()))[..32]
    )
}

fn same_path(left: &Path, right: &Path) -> bool {
    #[cfg(windows)]
    {
        left.to_string_lossy()
            .eq_ignore_ascii_case(&right.to_string_lossy())
    }
    #[cfg(not(windows))]
    {
        left == right
    }
}

fn is_supported_video_path(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| matches!(extension.to_ascii_lowercase().as_str(), "mp4" | "webm"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::{
        Composition, CompositionAspectRatio, CompositionAsset, CompositionTrack,
    };

    fn composition() -> Composition {
        let mut composition = Composition::blank_with_aspect_ratio(
            "project-broll-test",
            "B-roll test",
            CompositionAspectRatio::Portrait9x16,
        );
        composition.tracks.push(CompositionTrack {
            track_id: "track-v2".into(),
            name: "Habillage".into(),
            locked: false,
            visible: true,
            muted: false,
        });
        composition
    }

    fn source(index: usize, duration_us: i64) -> BrollSource {
        let asset_id = format!("asset-{index}");
        BrollSource {
            asset: CompositionAsset {
                asset_id: asset_id.clone(),
                kind: CompositionAssetKind::Video,
                name: format!("rush-{index}.mp4"),
                path: format!("C:/test/rush-{index}.mp4"),
                sha256: format!("{:0<64}", index + 1),
                duration_us,
                width: 1920,
                height: 1080,
                fps_num: 30,
                fps_den: 1,
                waveform_path: None,
                source_path: None,
            },
            scene_change_times_us: Vec::new(),
            warning: None,
        }
    }

    fn options(duration_us: i64, strategy: BrollPacingStrategy) -> BrollPlanOptions {
        BrollPlanOptions {
            target_track_id: "track-v2".into(),
            start_us: 0,
            duration_us,
            strategy,
            under_supply: BrollUnderSupply::Loop,
            fill_selection: None,
        }
    }

    #[test]
    fn three_short_sources_loop_without_consecutive_repeats_and_keep_margins() {
        let composition = composition();
        let sources = vec![
            source(0, 4_000_000),
            source(1, 3_500_000),
            source(2, 4_500_000),
        ];
        let plan = build_broll_plan(
            &composition,
            &sources,
            &options(
                12_000_000,
                BrollPacingStrategy::CadenceUs {
                    cadence_us: 1_500_000,
                },
            ),
            &[],
            &[],
        )
        .unwrap();
        assert_eq!(plan.coverage_us, 12_000_000);
        assert!(plan.clips.len() >= 8);
        for pair in plan.clips.windows(2) {
            assert_ne!(pair[0].asset_id, pair[1].asset_id);
        }
        for clip in plan.clips {
            let source = sources
                .iter()
                .find(|source| source.asset.asset_id == clip.asset_id)
                .unwrap();
            assert!(clip.source_in_us >= BROLL_SOURCE_MARGIN_US);
            assert!(
                clip.source_in_us + clip.duration_us
                    <= source.asset.duration_us - BROLL_SOURCE_MARGIN_US
            );
        }
    }

    #[test]
    fn ten_long_sources_are_sampled_fairly_and_voice_cuts_follow_pause_ends() {
        let composition = composition();
        let sources = (0..10)
            .map(|index| source(index, 18_000_000))
            .collect::<Vec<_>>();
        let plan = build_broll_plan(
            &composition,
            &sources,
            &options(12_000_000, BrollPacingStrategy::VoiceSync),
            &[2_000_000, 4_800_000, 7_200_000, 9_600_000],
            &[],
        )
        .unwrap();
        assert_eq!(plan.clips[0].start_us, 0);
        assert!(
            plan.clips
                .iter()
                .skip(1)
                .any(|clip| clip.start_us == 2_000_000)
        );
        assert!(
            plan.clips
                .iter()
                .skip(1)
                .any(|clip| clip.start_us == 4_800_000)
        );
        let used = plan
            .clips
            .iter()
            .map(|clip| clip.asset_id.as_str())
            .collect::<std::collections::HashSet<_>>();
        assert!(used.len() >= 5);
    }

    #[test]
    fn partial_under_supply_stops_after_each_source_was_used_once() {
        let composition = composition();
        let sources = vec![source(0, 3_000_000), source(1, 3_000_000)];
        let mut options = options(
            12_000_000,
            BrollPacingStrategy::CadenceUs {
                cadence_us: 1_500_000,
            },
        );
        options.under_supply = BrollUnderSupply::Partial;
        let plan = build_broll_plan(&composition, &sources, &options, &[], &[]).unwrap();
        assert_eq!(plan.clips.len(), 2);
        assert_eq!(
            plan.coverage_us,
            plan.clips.iter().map(|clip| clip.duration_us).sum::<i64>()
        );
        assert!(plan.coverage_us < plan.requested_duration_us);
        assert_eq!(
            plan.clips
                .iter()
                .map(|clip| clip.asset_id.as_str())
                .collect::<std::collections::HashSet<_>>()
                .len(),
            2,
        );
        assert!(
            plan.warnings
                .iter()
                .any(|warning| warning.contains("Couverture partielle"))
        );
    }

    #[test]
    fn fill_selection_uses_only_the_selected_in_out_interval() {
        let composition = composition();
        let sources = vec![source(0, 15_000_000), source(1, 14_000_000)];
        let mut options = options(1_000_000, BrollPacingStrategy::FillSelection);
        options.fill_selection = Some((5_000_000, 9_000_000));
        let plan = build_broll_plan(&composition, &sources, &options, &[], &[]).unwrap();
        assert_eq!(plan.start_us, 5_000_000);
        assert_eq!(plan.requested_end_us, 9_000_000);
        assert_eq!(plan.coverage_us, 4_000_000);
    }

    #[test]
    fn source_discovery_advertises_only_inspectable_video_containers() {
        assert!(is_supported_video_path(Path::new("source.MP4")));
        assert!(is_supported_video_path(Path::new("alpha.webm")));
        assert!(!is_supported_video_path(Path::new("source.mov")));
        assert!(!is_supported_video_path(Path::new("source.mkv")));
        assert!(!is_supported_video_path(Path::new("source.m4v")));
    }

    #[test]
    fn planner_rejects_video_overlap_on_the_target_track() {
        let mut composition = composition();
        composition.assets.push(source(99, 10_000_000).asset);
        composition.video_clips.push(VideoClip {
            clip_id: "existing-clip".into(),
            asset_id: "asset-99".into(),
            track_id: "track-v2".into(),
            start_us: 2_000_000,
            source_in_us: 500_000,
            duration_us: 2_000_000,
        });
        let result = build_broll_plan(
            &composition,
            &[source(0, 8_000_000)],
            &options(
                6_000_000,
                BrollPacingStrategy::CadenceUs {
                    cadence_us: 1_500_000,
                },
            ),
            &[],
            &[],
        );
        assert!(result.unwrap_err().contains("ne peuvent pas se chevaucher"));
    }

    #[test]
    fn discarded_preparation_removes_its_uncommitted_copy() {
        let directory = std::env::temp_dir().join(format!(
            "track-broll-discard-{}",
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir_all(&directory).unwrap();
        let copied_path = directory.join("copied.mp4");
        fs::write(&copied_path, b"synthetic B-roll").unwrap();
        let composition = composition();
        let plan = build_broll_plan(
            &composition,
            &[source(0, 5_000_000)],
            &options(
                2_000_000,
                BrollPacingStrategy::CadenceUs {
                    cadence_us: 1_500_000,
                },
            ),
            &[],
            &[],
        )
        .unwrap();
        let prepared = PreparedBrollAssembly {
            project_id: composition.project_id.clone(),
            composition_id: composition.composition_id.clone(),
            edit_revision: 0,
            assets: Vec::new(),
            plan,
            copied_paths: vec![copied_path.clone()],
        };

        prepared.discard_uncommitted_copies();

        assert!(!copied_path.exists());
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn existing_destination_accepts_only_the_expected_regular_file() {
        let directory = std::env::temp_dir().join(format!(
            "track-broll-destination-{}",
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir_all(&directory).unwrap();
        let destination = directory.join("asset.mp4");
        fs::write(&destination, b"synthetic B-roll").unwrap();
        let expected_hash = super::super::hash_file(&destination).unwrap();
        assert!(existing_broll_destination_matches(&destination, &expected_hash).unwrap());
        assert!(existing_broll_destination_matches(&destination, &"0".repeat(64)).is_err());
        fs::remove_file(&destination).unwrap();
        fs::remove_dir_all(directory).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn existing_destination_rejects_symbolic_links() {
        let directory = std::env::temp_dir().join(format!(
            "track-broll-symlink-{}",
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir_all(&directory).unwrap();
        let outside = directory.join("outside.mp4");
        let destination = directory.join("asset.mp4");
        fs::write(&outside, b"synthetic B-roll").unwrap();
        std::os::unix::fs::symlink(&outside, &destination).unwrap();
        assert!(
            existing_broll_destination_matches(
                &destination,
                &super::super::hash_file(&outside).unwrap()
            )
            .is_err()
        );
        fs::remove_file(&destination).unwrap();
        fs::remove_dir_all(directory).unwrap();
    }
}
