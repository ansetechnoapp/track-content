use super::timeline::{find_composition, require_composition_revision, validate_composition_name};
use super::{MAX_REQUEST_BYTES, SCHEMA_VERSION, print_json, read_json};
use crate::editing_studio::{
    Composition, CompositionAsset, CompositionAssetKind, Destination, StudioStore, TimelineEdit,
    TrackPasteTiming, TrackPasteTimingInput, apply_track_payload, capture_track, hash_file,
    import_composition_asset_with_id_from_store, replace_composition_asset_from_store,
    sync_composition_assets_from_store,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ImportAssetRequest {
    project_id: String,
    composition_id: String,
    expected_revision: u64,
    source_path: PathBuf,
    kind: CompositionAssetKind,
    expected_sha256: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReplaceMissingAssetRequest {
    project_id: String,
    composition_id: String,
    expected_revision: u64,
    asset_id: String,
    source_path: PathBuf,
    expected_sha256: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RemoveAssetRequest {
    project_id: String,
    composition_id: String,
    expected_revision: u64,
    asset_id: String,
    #[serde(default)]
    remove_referencing_clips: bool,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum TransferMode {
    Copy,
    Move,
}

impl TransferMode {
    fn as_str(self) -> &'static str {
        match self {
            Self::Copy => "copy",
            Self::Move => "move",
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TransferTrackRequest {
    project_id: String,
    source_composition_id: String,
    expected_source_revision: u64,
    track_id: String,
    mode: TransferMode,
    target_composition_id: Option<String>,
    expected_target_revision: Option<u64>,
    #[serde(default)]
    create_new_chronology: bool,
    new_chronology_name: Option<String>,
    paste_timing: Option<TrackPasteTimingInput>,
    playhead_us: Option<i64>,
}

impl TransferTrackRequest {
    fn validate_destination(&self) -> Result<(), String> {
        match (
            self.target_composition_id.as_deref(),
            self.expected_target_revision,
            self.create_new_chronology,
        ) {
            (Some(target_id), Some(_), false) if target_id != self.source_composition_id => Ok(()),
            (None, None, true) => Ok(()),
            (Some(target_id), _, false) if target_id == self.source_composition_id => Err(
                "La chronologie source et la chronologie cible doivent être distinctes.".into(),
            ),
            (Some(_), Some(_), true) => Err(
                "create_new_chronology ne peut pas être combiné avec une chronologie cible existante."
                    .into(),
            ),
            (Some(_), None, _) => Err(
                "expected_target_revision est obligatoire avec target_composition_id.".into(),
            ),
            (None, Some(_), _) => {
                Err("expected_target_revision exige target_composition_id.".into())
            }
            (None, None, false) => Err(
                "Choisis target_composition_id ou create_new_chronology=true, pas les deux."
                    .into(),
            ),
            (Some(_), Some(_), false) => unreachable!("validated above"),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReplaceAssetRequest {
    project_id: String,
    composition_id: String,
    expected_revision: u64,
    asset_id: String,
    source_path: PathBuf,
    expected_sha256: Option<String>,
}

pub fn replace_asset(request_path: &str) -> Result<(), String> {
    let request: ReplaceAssetRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    let mut store = StudioStore::open()?;
    #[cfg(not(test))]
    let write_guard = {
        let comp = find_composition(&store, &request.project_id, &request.composition_id)?;
        crate::editing_studio::write_guard::begin_timeline_write(&request.project_id, &comp, "Remplacement média")?
    };
    let report = replace_composition_asset_from_store(
        &mut store,
        &request.project_id,
        &request.composition_id,
        Some(request.expected_revision),
        &request.asset_id,
        &request.source_path,
        request.expected_sha256.as_deref(),
    )?;
    #[cfg(not(test))]
    if report.changed
        && let Ok(saved) = find_composition(&store, &request.project_id, &request.composition_id)
    {
        write_guard.finish(&saved);
    }
    let summary = format!("Média remplacé : {}", report.name);
    crate::events::cli_notify::notify_composition_changed_with_focus(
        &report.project_id,
        &report.composition_id,
        report.revision,
        false,
        &crate::events::cli_notify::ChangeFocus {
            timecode_us: report.first_clip_start_us,
            summary: Some(&summary),
            agent_label: Some("Agent Studio"),
            affected_clip_ids: &[],
        },
    );
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "report": report,
    }))
}

pub fn preview_capture(args: &[String]) -> Result<(), String> {
    const USAGE: &str = "Usage: editing-studio preview capture <project-id> <composition-id> (ou --project-id <id> --composition-id <id>) [--timecode <sec> | --contact-sheet <N>] [--start-sec <sec>] [--end-sec <sec>] [--width <px>] [--out <path.png>]";
    let mut project_id: Option<String> = None;
    let mut composition_id: Option<String> = None;
    let mut start_sec: Option<f64> = None;
    let mut end_sec: Option<f64> = None;
    let mut timecode_sec: Option<f64> = None;
    let mut contact_sheet_count: Option<usize> = None;
    let mut width: Option<u32> = None;
    let mut output_path: Option<PathBuf> = None;
    let mut idx = 0;
    while idx < args.len() {
        match args[idx].as_str() {
            flag @ ("--project-id" | "--composition-id" | "--start-sec" | "--end-sec") => {
                let raw = args
                    .get(idx + 1)
                    .ok_or_else(|| format!("Valeur manquante après {flag}"))?;
                let seconds = || {
                    raw.parse::<f64>()
                        .map_err(|_| format!("Instant invalide : {raw}"))
                };
                match flag {
                    "--project-id" => project_id = Some(raw.clone()),
                    "--composition-id" => composition_id = Some(raw.clone()),
                    "--start-sec" => start_sec = Some(seconds()?),
                    _ => end_sec = Some(seconds()?),
                }
                idx += 2;
            }
            "--timecode" => {
                let raw = args.get(idx + 1).ok_or("Valeur manquante après --timecode")?;
                timecode_sec = Some(raw.parse::<f64>().map_err(|_| format!("Timecode invalide : {raw}"))?);
                idx += 2;
            }
            "--contact-sheet" => {
                let raw = args.get(idx + 1).ok_or("Valeur manquante après --contact-sheet")?;
                contact_sheet_count = Some(raw.parse::<usize>().map_err(|_| format!("Nombre invalide : {raw}"))?);
                idx += 2;
            }
            "--width" => {
                let raw = args.get(idx + 1).ok_or("Valeur manquante après --width")?;
                width = Some(raw.parse::<u32>().map_err(|_| format!("Largeur invalide : {raw}"))?);
                idx += 2;
            }
            "--out" => {
                let raw = args.get(idx + 1).ok_or("Chemin manquant après --out")?;
                output_path = Some(PathBuf::from(raw));
                idx += 2;
            }
            value if !value.starts_with("--") && project_id.is_none() => {
                project_id = Some(value.to_owned());
                idx += 1;
            }
            value if !value.starts_with("--") && composition_id.is_none() => {
                composition_id = Some(value.to_owned());
                idx += 1;
            }
            other => return Err(format!("Option inconnue pour preview capture : {other}")),
        }
    }
    let (Some(project_id), Some(composition_id)) = (project_id, composition_id) else {
        return Err(USAGE.into());
    };
    let store = StudioStore::open()?;
    let report = crate::editing_studio::capture_composition_preview_from_store(
        &store,
        &crate::editing_studio::PreviewCaptureOptions {
            project_id,
            composition_id,
            timecode_sec,
            contact_sheet_count,
            width,
            output_path,
            start_sec,
            end_sec,
        },
    )?;
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "report": report,
    }))
}

pub fn sync_assets(args: &[String]) -> Result<(), String> {
    if args.len() < 2 {
        return Err(
            "Usage: editing-studio timeline sync-assets <project-id> <composition-id> [--expected-revision <n>] [--match-by-name] [--dry-run]"
                .into(),
        );
    }
    let project_id = &args[0];
    let composition_id = &args[1];
    let mut expected_revision: Option<u64> = None;
    let mut match_by_name = false;
    let mut dry_run = false;
    let mut index = 2;
    while index < args.len() {
        match args[index].as_str() {
            "--match-by-name" => {
                match_by_name = true;
                index += 1;
            }
            "--dry-run" => {
                dry_run = true;
                index += 1;
            }
            "--expected-revision" => {
                let raw = args
                    .get(index + 1)
                    .ok_or("Valeur manquante après --expected-revision")?;
                expected_revision = Some(
                    raw.parse::<u64>()
                        .map_err(|_| format!("Révision invalide : {raw}"))?,
                );
                index += 2;
            }
            other => return Err(format!("Option inconnue pour sync-assets : {other}")),
        }
    }
    let mut store = StudioStore::open()?;
    #[cfg(not(test))]
    let write_guard = if !dry_run {
        let comp = find_composition(&store, project_id, composition_id)?;
        Some(crate::editing_studio::write_guard::begin_timeline_write(
            project_id,
            &comp,
            "Synchronisation des médias",
        )?)
    } else {
        None
    };
    let report = sync_composition_assets_from_store(
        &mut store,
        project_id,
        composition_id,
        expected_revision,
        match_by_name,
        dry_run,
    )?;
    #[cfg(not(test))]
    if let Some(guard) = write_guard
        && report.updated_count > 0
        && let Ok(saved) = find_composition(&store, project_id, composition_id)
    {
        guard.finish(&saved);
    }
    if !dry_run && report.updated_count > 0 {
        let summary = format!("{} média(s) synchronisé(s)", report.updated_count);
        crate::events::cli_notify::notify_composition_changed_with_focus(
            &report.project_id,
            &report.composition_id,
            report.revision,
            false,
            &crate::events::cli_notify::ChangeFocus {
                timecode_us: report.first_focus_timecode_us,
                summary: Some(&summary),
                agent_label: Some("Agent Studio"),
                affected_clip_ids: &[],
            },
        );
    }
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "report": report,
    }))
}

pub fn import_asset(request_path: &str) -> Result<(), String> {
    let request: ImportAssetRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    let mut store = StudioStore::open()?;
    let mut composition = find_composition(&store, &request.project_id, &request.composition_id)?;
    require_composition_revision(&composition, request.expected_revision)?;
    validate_expected_sha256(request.expected_sha256.as_deref(), &request.source_path)?;

    let asset_id = uuid::Uuid::new_v4().to_string();
    validate_asset_path_components(&request.project_id, &request.composition_id, &asset_id)?;
    let media_path = imported_asset_path(
        &store,
        &request.project_id,
        &request.composition_id,
        &asset_id,
        &request.source_path,
    );
    let waveform_path =
        (request.kind == CompositionAssetKind::Audio).then(|| waveform_path_for_asset(&media_path));
    let _import_lock = ImportedAssetLock::acquire(&media_path)?;
    let mut rollback = ImportedAssetRollback::prepare(media_path, waveform_path)?;
    let asset = import_composition_asset_with_id_from_store(
        &store,
        &request.project_id,
        &request.composition_id,
        &request.source_path,
        request.kind,
        &asset_id,
    )?;
    rollback.record_import(&asset.sha256);

    let result: Result<Value, String> = (|| {
        verify_imported_asset_hash(&asset, request.expected_sha256.as_deref())?;
        if composition.asset(&asset_id).is_some() {
            return Err(
                "L’identifiant du média importé existe déjà dans cette composition.".into(),
            );
        }
        composition.assets.push(asset.clone());
        composition.validate()?;
        let saved = store.save_composition(&composition)?;
        Ok(json!({
            "schema_version": SCHEMA_VERSION,
            "imported": true,
            "project_id": request.project_id,
            "composition_id": request.composition_id,
            "asset_id": asset.asset_id,
            "previous_revision": request.expected_revision,
            "saved_revision": saved.revision,
            "asset": asset,
            "composition": saved,
        }))
    })();

    match result {
        Ok(result) => {
            rollback.commit(&asset);
            print_json(&result)
        }
        Err(error) => Err(error),
    }
}

pub fn replace_missing_asset(request_path: &str) -> Result<(), String> {
    let request: ReplaceMissingAssetRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    let mut store = StudioStore::open()?;
    let mut composition = find_composition(&store, &request.project_id, &request.composition_id)?;
    require_composition_revision(&composition, request.expected_revision)?;
    let existing = composition
        .asset(&request.asset_id)
        .cloned()
        .ok_or_else(|| "Le média à remplacer n’existe pas dans cette composition.".to_owned())?;
    validate_expected_sha256(request.expected_sha256.as_deref(), &request.source_path)?;
    validate_asset_path_components(
        &request.project_id,
        &request.composition_id,
        &request.asset_id,
    )?;

    let media_path = imported_asset_path(
        &store,
        &request.project_id,
        &request.composition_id,
        &request.asset_id,
        &request.source_path,
    );
    let waveform_path = (existing.kind == CompositionAssetKind::Audio)
        .then(|| waveform_path_for_asset(&media_path));
    let _import_lock = ImportedAssetLock::acquire(&media_path)?;
    require_missing_replacement_targets(&existing.path, &media_path)?;
    let mut rollback = ImportedAssetRollback::prepare(media_path, waveform_path)?;
    let replacement = import_composition_asset_with_id_from_store(
        &store,
        &request.project_id,
        &request.composition_id,
        &request.source_path,
        existing.kind,
        &request.asset_id,
    )?;
    rollback.record_import(&replacement.sha256);

    let result: Result<Value, String> = (|| {
        if replacement.kind != existing.kind {
            return Err(
                "Le média de remplacement doit conserver le type du média existant.".into(),
            );
        }
        verify_imported_asset_hash(&replacement, request.expected_sha256.as_deref())?;
        let index = composition
            .assets
            .iter()
            .position(|asset| asset.asset_id == request.asset_id)
            .ok_or_else(|| "Le média à remplacer a disparu pendant l’import.".to_owned())?;
        composition.assets[index] = replacement.clone();
        composition.validate()?;
        let saved = store.save_composition(&composition)?;
        Ok(json!({
            "schema_version": SCHEMA_VERSION,
            "replaced": true,
            "project_id": request.project_id,
            "composition_id": request.composition_id,
            "asset_id": replacement.asset_id,
            "previous_revision": request.expected_revision,
            "saved_revision": saved.revision,
            "asset": replacement,
            "composition": saved,
        }))
    })();

    match result {
        Ok(result) => {
            rollback.commit(&replacement);
            print_json(&result)
        }
        Err(error) => Err(error),
    }
}

pub fn remove_asset(request_path: &str) -> Result<(), String> {
    let request: RemoveAssetRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    let mut store = StudioStore::open()?;
    let mut composition = find_composition(&store, &request.project_id, &request.composition_id)?;
    require_composition_revision(&composition, request.expected_revision)?;
    let (removed_clips, cleared_sequencer_slots) =
        composition.remove_asset_cascade_pub(&request.asset_id, request.remove_referencing_clips)?;
    let saved = store.save_composition(&composition)?;
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "removed": true,
        "project_id": request.project_id,
        "composition_id": request.composition_id,
        "asset_id": request.asset_id,
        "removed_clips": removed_clips,
        "cleared_sequencer_slots": cleared_sequencer_slots,
        "previous_revision": request.expected_revision,
        "saved_revision": saved.revision,
        "composition": saved,
    }))
}

pub fn transfer_track(request_path: &str) -> Result<(), String> {
    let request: TransferTrackRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    request.validate_destination()?;
    let mut store = StudioStore::open()?;
    let source = find_composition(&store, &request.project_id, &request.source_composition_id)?;
    require_composition_revision(&source, request.expected_source_revision)?;
    let payload = capture_track(&source, &request.track_id)?;
    let source_after_move = (request.mode == TransferMode::Move)
        .then(|| source_without_track(&source, &request.track_id))
        .transpose()?;
    let timing = match request.paste_timing {
        Some(TrackPasteTimingInput::AtPlayhead) => TrackPasteTiming::AtPlayhead,
        Some(TrackPasteTimingInput::PreserveOriginalTimecodes) | None => {
            TrackPasteTiming::PreserveOriginalTimecodes
        }
    };
    let playhead_us = request.playhead_us.unwrap_or(0);

    let (target, target_id, created_track_id, created_clip_ids) = if request.create_new_chronology {
        let name = validate_composition_name(
            request
                .new_chronology_name
                .as_deref()
                .unwrap_or("Nouvelle chronologie"),
        )?;
        let mut target = Composition::blank(&request.project_id, &name);
        target.width = source.width;
        target.height = source.height;
        target.aspect_ratio = source.aspect_ratio;
        target.fps_num = source.fps_num;
        target.fps_den = source.fps_den;
        target.render_engine = source.render_engine;
        target.assets = source.assets.clone();
        let first_track_id = target
            .tracks
            .first()
            .map(|track| track.track_id.clone())
            .ok_or_else(|| "La nouvelle chronologie ne possède aucune piste cible.".to_owned())?;
        let (created_track_id, created_clip_ids) = apply_track_payload(
            &mut target,
            &payload,
            Destination::Existing(&first_track_id),
            timing,
            playhead_us,
        )?;
        if let Some(track) = target.tracks.first_mut() {
            track.name = payload.track_name().to_owned();
            track.visible = payload.visible();
            track.muted = payload.muted();
        }
        let target_id = target.composition_id.clone();
        (target, target_id, created_track_id, created_clip_ids)
    } else {
        let target_id = request
            .target_composition_id
            .as_deref()
            .ok_or_else(|| "La chronologie cible est absente de la requête.".to_owned())?;
        let expected_revision = request.expected_target_revision.ok_or_else(|| {
            "La révision attendue de la chronologie cible est absente.".to_owned()
        })?;
        let mut target = find_composition(&store, &request.project_id, target_id)?;
        require_composition_revision(&target, expected_revision)?;
        let (created_track_id, created_clip_ids) = apply_track_payload(
            &mut target,
            &payload,
            Destination::NewTrack {
                insert_after: None,
                requested_track_id: None,
            },
            timing,
            playhead_us,
        )?;
        (
            target,
            target_id.to_owned(),
            created_track_id,
            created_clip_ids,
        )
    };

    let saved_target = store.save_composition(&target)?;
    let source_saved_revision = if let Some(updated_source) = source_after_move {
        store.save_composition(&updated_source).map_err(|error| {
            format!(
                "Transfert partiel : la chronologie cible {target_id} est enregistrée (target_saved_revision={}), mais la piste source n’a pas été retirée : {error}",
                saved_target.revision
            )
        })?
        .revision
    } else {
        source.revision
    };

    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "mode": request.mode.as_str(),
        "project_id": request.project_id,
        "source_composition_id": request.source_composition_id,
        "target_composition_id": target_id,
        "created_track_id": created_track_id,
        "created_clip_ids": created_clip_ids,
        "loss_report": payload.report(),
        "source_saved_revision": source_saved_revision,
        "target_saved_revision": saved_target.revision,
    }))
}

fn validate_asset_path_components(
    project_id: &str,
    composition_id: &str,
    asset_id: &str,
) -> Result<(), String> {
    if project_id.is_empty()
        || project_id.len() > 120
        || !project_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err("L’identifiant du projet ne peut pas former un chemin sûr.".into());
    }
    if uuid::Uuid::parse_str(composition_id).is_err() {
        return Err("L’identifiant du montage est invalide.".into());
    }
    if uuid::Uuid::parse_str(asset_id).is_err() {
        return Err("L’identifiant du média importé est invalide.".into());
    }
    Ok(())
}

fn imported_asset_path(
    store: &StudioStore,
    project_id: &str,
    composition_id: &str,
    asset_id: &str,
    source_path: &Path,
) -> PathBuf {
    let extension = source_path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    store
        .desktop_root_path()
        .join("editing-studio")
        .join(project_id)
        .join("compositions")
        .join(composition_id)
        .join("assets")
        .join(format!("{asset_id}.{extension}"))
}

fn require_missing_replacement_targets(
    existing_path: &str,
    media_path: &Path,
) -> Result<(), String> {
    if Path::new(existing_path).exists() {
        return Err(
            "Le média à remplacer existe encore ; replace-missing-asset est réservé aux médias absents."
                .into(),
        );
    }
    if media_path.exists() {
        return Err(
            "La destination d’import contient déjà un média ; remplace uniquement un média absent."
                .into(),
        );
    }
    Ok(())
}

fn waveform_path_for_asset(media_path: &Path) -> PathBuf {
    let asset_id = media_path
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or_default();
    media_path.with_file_name(format!("{asset_id}-waveform.png"))
}

fn validate_sha256_format(value: &str) -> Result<(), String> {
    if value.len() != 64 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("expected_sha256 doit contenir exactement 64 caractères hexadécimaux.".into());
    }
    Ok(())
}

fn validate_expected_sha256(expected: Option<&str>, source_path: &Path) -> Result<(), String> {
    let Some(expected) = expected else {
        return Ok(());
    };
    validate_sha256_format(expected)?;
    let actual = hash_file(source_path)?;
    if !actual.eq_ignore_ascii_case(expected) {
        return Err(
            "L’empreinte SHA-256 du média source ne correspond pas à expected_sha256.".into(),
        );
    }
    Ok(())
}

fn verify_imported_asset_hash(
    asset: &CompositionAsset,
    expected: Option<&str>,
) -> Result<(), String> {
    let Some(expected) = expected else {
        return Ok(());
    };
    validate_sha256_format(expected)?;
    if !asset.sha256.eq_ignore_ascii_case(expected) {
        return Err("L’empreinte du média importé ne correspond plus à expected_sha256.".into());
    }
    Ok(())
}

fn validate_move_source(source: &Composition, track_id: &str) -> Result<(), String> {
    if source.track_index(track_id).is_none() {
        return Err("La piste source n’existe pas dans cette composition.".into());
    }
    if source.track_is_locked(track_id) {
        return Err("Déverrouille la piste avant de la déplacer.".into());
    }
    if source.tracks.len() <= 1 {
        return Err("La chronologie doit garder au moins une piste.".into());
    }
    Ok(())
}

fn source_without_track(source: &Composition, track_id: &str) -> Result<Composition, String> {
    validate_move_source(source, track_id)?;
    let clip_ids = source
        .video_clips
        .iter()
        .filter(|clip| clip.track_id == track_id)
        .map(|clip| clip.clip_id.clone())
        .chain(
            source
                .image_clips
                .iter()
                .filter(|clip| clip.track_id == track_id)
                .map(|clip| clip.clip_id.clone()),
        )
        .chain(
            source
                .audio_clips
                .iter()
                .filter(|clip| clip.track_id == track_id)
                .map(|clip| clip.clip_id.clone()),
        )
        .chain(
            source
                .text_clips
                .iter()
                .filter(|clip| clip.track_id == track_id)
                .map(|clip| clip.clip_id.clone()),
        )
        .chain(
            source
                .quiz_clips
                .iter()
                .filter(|clip| clip.track_id == track_id)
                .map(|clip| clip.clip_id.clone()),
        )
        .collect::<Vec<_>>();
    let template_master_ids = source
        .template_instances
        .iter()
        .filter(|instance| {
            instance
                .member_clip_ids
                .iter()
                .any(|clip_id| clip_ids.contains(clip_id))
                || instance
                    .track_ids
                    .values()
                    .any(|instance_track_id| instance_track_id == track_id)
        })
        .map(|instance| instance.master_clip_id.clone())
        .collect::<Vec<_>>();
    let mut candidate = source.clone();
    for master_clip_id in template_master_ids {
        candidate.apply_timeline_edit(&TimelineEdit::UnlinkClipGroup {
            clip_ids: vec![master_clip_id],
        })?;
    }
    candidate.remove_image_sequencers_for_track(track_id)?;
    for clip_id in clip_ids {
        candidate.apply_timeline_edit(&TimelineEdit::Delete {
            clip_id,
            ripple: false,
        })?;
    }
    candidate.apply_timeline_edit(&TimelineEdit::DeleteTrack {
        track_id: track_id.to_owned(),
    })?;
    candidate.validate()?;
    Ok(candidate)
}

struct ImportedAssetLock {
    _file: fs::File,
}

impl ImportedAssetLock {
    fn acquire(media_path: &Path) -> Result<Self, String> {
        let parent = media_path
            .parent()
            .ok_or_else(|| "Le chemin du média importé est invalide.".to_owned())?;
        let asset_id = media_path
            .file_stem()
            .and_then(|value| value.to_str())
            .ok_or_else(|| "Le nom du média importé est invalide.".to_owned())?;
        fs::create_dir_all(parent)
            .map_err(|error| format!("Impossible de préparer le verrou d’import : {error}"))?;
        let path = parent.join(format!(".{asset_id}.import.lock"));
        let file = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .map_err(|error| {
                format!("Impossible d’ouvrir le verrou d’import du média : {error}")
            })?;
        match file.try_lock() {
            Ok(()) => Ok(Self { _file: file }),
            Err(std::fs::TryLockError::WouldBlock) => Err(format!(
                "Un autre import utilise déjà ce média ; réessaie après sa fin (verrou : {}).",
                path.display()
            )),
            Err(std::fs::TryLockError::Error(error)) => Err(format!(
                "Impossible d’acquérir le verrou d’import du média : {error}"
            )),
        }
    }
}

struct ImportedAssetRollback {
    media_path: PathBuf,
    media_existed: bool,
    media_cleanup_armed: bool,
    imported_sha256: Option<String>,
    waveform_path: Option<PathBuf>,
    waveform_backup: Option<PathBuf>,
    armed: bool,
}

impl ImportedAssetRollback {
    fn prepare(media_path: PathBuf, waveform_path: Option<PathBuf>) -> Result<Self, String> {
        let media_existed = media_path.is_file();
        let waveform_backup =
            if let Some(path) = waveform_path.as_ref().filter(|path| path.is_file()) {
                let file_name = path
                    .file_name()
                    .and_then(|value| value.to_str())
                    .unwrap_or("waveform");
                let backup =
                    path.with_file_name(format!(".{file_name}.{}.backup", uuid::Uuid::new_v4()));
                fs::rename(path, &backup).map_err(|error| {
                    format!("Impossible de préserver la forme d’onde existante : {error}")
                })?;
                Some(backup)
            } else {
                None
            };
        Ok(Self {
            media_path,
            media_existed,
            media_cleanup_armed: false,
            imported_sha256: None,
            waveform_path,
            waveform_backup,
            armed: true,
        })
    }

    fn record_import(&mut self, imported_sha256: &str) {
        self.imported_sha256 = Some(imported_sha256.to_owned());
        self.media_cleanup_armed = !self.media_existed;
    }

    fn commit(mut self, asset: &CompositionAsset) {
        self.armed = false;
        if let Some(backup) = self.waveform_backup.take() {
            if asset.waveform_path.is_some() {
                let _ = fs::remove_file(backup);
            } else if let Some(path) = &self.waveform_path {
                let _ = fs::remove_file(path);
                let _ = fs::rename(backup, path);
            }
        }
    }
}

impl Drop for ImportedAssetRollback {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        if self.media_cleanup_armed
            && self.imported_sha256.as_deref().is_some_and(|expected| {
                hash_file(&self.media_path)
                    .is_ok_and(|actual| actual.eq_ignore_ascii_case(expected))
            })
        {
            let _ = fs::remove_file(&self.media_path);
        }
        if let Some(path) = &self.waveform_path {
            if let Some(backup) = self.waveform_backup.take() {
                let _ = fs::remove_file(path);
                let _ = fs::rename(backup, path);
            } else if self.imported_sha256.is_some() {
                let _ = fs::remove_file(path);
            }
        }
    }
}

pub fn media_proxies(args: &[String]) -> Result<(), String> {
    let sub = args.first().map(String::as_str).unwrap_or("status");
    let mut project_id: Option<String> = None;
    let mut composition_id: Option<String> = None;
    let mut enabled: Option<bool> = None;
    let mut idx = 1;
    while idx < args.len() {
        match args[idx].as_str() {
            "--project" => {
                idx += 1;
                project_id = args.get(idx).cloned();
            }
            "--composition" => {
                idx += 1;
                composition_id = args.get(idx).cloned();
            }
            "--enabled" => {
                idx += 1;
                let val = args.get(idx).map(String::as_str).unwrap_or("");
                enabled = match val {
                    "true" | "1" => Some(true),
                    "false" | "0" => Some(false),
                    _ => return Err("Valeur --enabled invalide (attendu: true|false).".to_owned()),
                };
            }
            other => return Err(format!("Argument inconnu pour media proxies : {other}")),
        }
        idx += 1;
    }

    let resolved_project = match project_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(pid) => pid.to_owned(),
        None => {
            if let Ok(db) = crate::storage::Database::open()
                && let Ok(Some(active)) = db.setting_value("active_project_id")
                && let Some(active_str) = active.as_str().map(str::trim).filter(|s| !s.is_empty())
            {
                active_str.to_owned()
            } else {
                crate::project_registry_sync::read_canonical_projects(&[])
                    .unwrap_or_default()
                    .into_iter()
                    .find(|p| !p.archived)
                    .map(|p| p.project_id)
                    .ok_or_else(|| "Aucun projet actif trouvé; passe --project <id>.".to_owned())?
            }
        }
    };

    let manager = crate::editing_studio::proxies::ProxyJobManager::default();
    let status = match sub {
        "status" => manager.status(&resolved_project, composition_id.as_deref())?,
        "toggle" => {
            let en = enabled.ok_or_else(|| "Option --enabled <true|false> requise.".to_owned())?;
            manager.set_enabled(&resolved_project, composition_id.as_deref(), en, None)?
        }
        "build" => manager.build_sync(&resolved_project, composition_id.as_deref(), None)?,
        "clear" => manager.clear(&resolved_project, composition_id.as_deref(), None)?,
        other => return Err(format!("Sous-commande media proxies inconnue : {other}")),
    };
    let value = serde_json::to_value(&status).map_err(|err| err.to_string())?;
    print_json(&value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::{CompositionTrack, ImageClip};

    fn transfer_request() -> TransferTrackRequest {
        TransferTrackRequest {
            project_id: "project-a".into(),
            source_composition_id: "source-a".into(),
            expected_source_revision: 1,
            track_id: "track-v1".into(),
            mode: TransferMode::Copy,
            target_composition_id: Some("target-a".into()),
            expected_target_revision: Some(2),
            create_new_chronology: false,
            new_chronology_name: None,
            paste_timing: None,
            playhead_us: None,
        }
    }

    fn source_with_image_track() -> Composition {
        let mut source = Composition::blank("project-a", "Source");
        source.tracks.push(CompositionTrack {
            track_id: "track-v1".into(),
            name: "V1".into(),
            locked: false,
            visible: true,
            muted: false,
        });
        source.assets.push(CompositionAsset {
            asset_id: "asset-a".into(),
            kind: CompositionAssetKind::Image,
            name: "image.png".into(),
            path: "C:/medias/image.png".into(),
            sha256: "a".repeat(64),
            duration_us: 2_000_000,
            width: 1920,
            height: 1080,
            fps_num: 0,
            fps_den: 1,
            waveform_path: None,
            source_path: None,
        });
        source.image_clips.push(ImageClip {
            clip_id: "image-a".into(),
            asset_id: "asset-a".into(),
            track_id: "track-v1".into(),
            start_us: 0,
            duration_us: 2_000_000,
            design_frame_id: Some("frame-a".into()),
            scene_id: Some("scene-a".into()),
            auto_timing: true,
        });
        source
    }

    #[test]
    fn asset_and_transfer_requests_decode_strictly() {
        let import: ImportAssetRequest = serde_json::from_str(
            r#"{"project_id":"p","composition_id":"c","expected_revision":1,"source_path":"image.png","kind":"image","expected_sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}"#,
        )
        .unwrap();
        assert_eq!(import.kind, CompositionAssetKind::Image);

        let replacement: ReplaceMissingAssetRequest = serde_json::from_str(
            r#"{"project_id":"p","composition_id":"c","expected_revision":1,"asset_id":"a","source_path":"image.png"}"#,
        )
        .unwrap();
        assert_eq!(replacement.asset_id, "a");

        let removal: RemoveAssetRequest = serde_json::from_str(
            r#"{"project_id":"p","composition_id":"c","expected_revision":1,"asset_id":"a"}"#,
        )
        .unwrap();
        assert!(!removal.remove_referencing_clips);

        let transfer: TransferTrackRequest = serde_json::from_str(
            r#"{"project_id":"p","source_composition_id":"s","expected_source_revision":1,"track_id":"t","mode":"move","target_composition_id":"d","expected_target_revision":2,"paste_timing":"at_playhead","playhead_us":1000}"#,
        )
        .unwrap();
        assert_eq!(transfer.mode, TransferMode::Move);
        assert_eq!(
            transfer.paste_timing,
            Some(TrackPasteTimingInput::AtPlayhead)
        );

        assert!(serde_json::from_str::<ImportAssetRequest>(
            r#"{"project_id":"p","composition_id":"c","expected_revision":1,"source_path":"image.png","kind":"image","unknown":true}"#,
        )
        .is_err());
        assert!(serde_json::from_str::<ReplaceMissingAssetRequest>(
            r#"{"project_id":"p","composition_id":"c","expected_revision":1,"asset_id":"a","source_path":"image.png","unknown":true}"#,
        )
        .is_err());
        assert!(serde_json::from_str::<RemoveAssetRequest>(
            r#"{"project_id":"p","composition_id":"c","expected_revision":1,"asset_id":"a","unknown":true}"#,
        )
        .is_err());
        assert!(serde_json::from_str::<TransferTrackRequest>(
            r#"{"project_id":"p","source_composition_id":"s","expected_source_revision":1,"track_id":"t","mode":"copy","target_composition_id":"d","expected_target_revision":2,"unknown":true}"#,
        )
        .is_err());
    }

    #[test]
    fn transfer_destination_requires_an_explicit_exclusive_target() {
        let mut request = transfer_request();
        request.validate_destination().unwrap();

        request.target_composition_id = None;
        request.expected_target_revision = None;
        request.create_new_chronology = true;
        request.validate_destination().unwrap();

        request.create_new_chronology = false;
        assert!(request.validate_destination().is_err());

        request.target_composition_id = Some("target-a".into());
        assert!(request.validate_destination().is_err());

        request.expected_target_revision = Some(2);
        request.target_composition_id = Some("source-a".into());
        assert!(request.validate_destination().is_err());

        request.target_composition_id = Some("target-a".into());
        request.create_new_chronology = true;
        assert!(request.validate_destination().is_err());
    }

    #[test]
    fn expected_sha256_is_format_checked_and_compared_case_insensitively() {
        validate_sha256_format(&"A".repeat(64)).unwrap();
        assert!(validate_sha256_format("abc").is_err());
        assert!(validate_sha256_format(&"g".repeat(64)).is_err());

        let path = std::env::temp_dir().join(format!(
            "track-content-cli-sha256-{}.bin",
            uuid::Uuid::new_v4()
        ));
        fs::write(&path, b"strict asset import").unwrap();
        let actual = hash_file(&path).unwrap();
        validate_expected_sha256(Some(&actual.to_ascii_uppercase()), &path).unwrap();
        assert!(validate_expected_sha256(Some(&"0".repeat(64)), &path).is_err());
        let _ = fs::remove_file(path);
    }

    #[test]
    fn revision_guard_rejects_stale_compositions() {
        let mut composition = Composition::blank("project-a", "Source");
        composition.revision = 4;
        require_composition_revision(&composition, 4).unwrap();
        assert!(require_composition_revision(&composition, 3).is_err());
    }

    #[test]
    fn move_preparation_removes_clips_and_preserves_the_original() {
        let source = source_with_image_track();
        let updated = source_without_track(&source, "track-v1").unwrap();
        assert_eq!(source.tracks.len(), 2);
        assert_eq!(source.image_clips.len(), 1);
        assert_eq!(updated.tracks.len(), 1);
        assert!(updated.image_clips.is_empty());
        assert!(updated.track_index("track-v1").is_none());
        updated.validate().unwrap();

        let mut locked_source = source.clone();
        locked_source.tracks[1].locked = true;
        assert!(source_without_track(&locked_source, "track-v1").is_err());
        let single_track = Composition::blank("project-a", "Single");
        assert!(source_without_track(&single_track, "track-1").is_err());
    }

    #[test]
    fn track_payload_copies_assets_and_clips_into_a_new_track() {
        let source = source_with_image_track();
        let payload = capture_track(&source, "track-v1").unwrap();
        let mut target = Composition::blank("project-a", "Target");
        let (track_id, clip_ids) = apply_track_payload(
            &mut target,
            &payload,
            Destination::NewTrack {
                insert_after: None,
                requested_track_id: Some("copied-v1"),
            },
            TrackPasteTiming::PreserveOriginalTimecodes,
            0,
        )
        .unwrap();
        assert_eq!(track_id, "copied-v1");
        assert_eq!(clip_ids.len(), 1);
        assert_eq!(target.assets.len(), 1);
        assert_eq!(target.image_clips.len(), 1);
        assert_eq!(target.image_clips[0].track_id, "copied-v1");
        target.validate().unwrap();
    }

    #[test]
    fn track_payload_rejects_same_asset_id_with_different_content() {
        let source = source_with_image_track();
        let payload = capture_track(&source, "track-v1").unwrap();
        let mut target = Composition::blank("project-a", "Target");
        let mut conflicting = source.assets[0].clone();
        conflicting.sha256 = "b".repeat(64);
        target.assets.push(conflicting);
        let original_assets = target.assets.clone();

        let error = apply_track_payload(
            &mut target,
            &payload,
            Destination::Existing("track-1"),
            TrackPasteTiming::PreserveOriginalTimecodes,
            0,
        )
        .unwrap_err();
        assert!(error.contains("Conflit de média"));
        assert_eq!(target.assets, original_assets);
        assert!(target.image_clips.is_empty());

        target.assets[0] = source.assets[0].clone();
        apply_track_payload(
            &mut target,
            &payload,
            Destination::Existing("track-1"),
            TrackPasteTiming::PreserveOriginalTimecodes,
            0,
        )
        .unwrap();
        assert_eq!(target.assets.len(), 1);
        assert_eq!(target.image_clips.len(), 1);
    }

    #[test]
    fn import_lock_is_exclusive_and_persists_after_drop() {
        let root =
            std::env::temp_dir().join(format!("track-content-cli-lock-{}", uuid::Uuid::new_v4()));
        let media_path = root.join("asset-a.png");
        let lock_path = root.join(".asset-a.import.lock");
        let lock = ImportedAssetLock::acquire(&media_path).unwrap();
        assert!(ImportedAssetLock::acquire(&media_path).is_err());
        drop(lock);
        assert!(lock_path.is_file());
        let lock = ImportedAssetLock::acquire(&media_path).unwrap();
        drop(lock);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn import_rollback_preserves_media_overwritten_with_another_hash() {
        let root = std::env::temp_dir().join(format!(
            "track-content-cli-rollback-overwrite-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&root).unwrap();
        let media_path = root.join("asset-a.png");
        {
            let mut rollback = ImportedAssetRollback::prepare(media_path.clone(), None).unwrap();
            fs::write(&media_path, b"imported media").unwrap();
            rollback.record_import(&hash_file(&media_path).unwrap());
            fs::write(&media_path, b"another operation").unwrap();
        }
        assert_eq!(fs::read(&media_path).unwrap(), b"another operation");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn move_preparation_detaches_templates_before_removing_their_clips() {
        let mut source = source_with_image_track();
        source.image_clips.push(ImageClip {
            clip_id: "image-b".into(),
            asset_id: "asset-a".into(),
            track_id: "track-v1".into(),
            start_us: 2_000_000,
            duration_us: 2_000_000,
            design_frame_id: None,
            scene_id: None,
            auto_timing: false,
        });
        source.linked_clip_groups = vec![vec!["image-a".into(), "image-b".into()]];
        source
            .template_instances
            .push(crate::editing_studio::TemplateInstanceMetadata {
                instance_id: "template-a".into(),
                template_id: "template-fixture".into(),
                template_version: 1,
                category: "fixture".into(),
                master_clip_id: "image-a".into(),
                member_clip_ids: vec!["image-a".into(), "image-b".into()],
                role_clip_ids: std::collections::BTreeMap::from([(
                    "visual".into(),
                    vec!["image-a".into(), "image-b".into()],
                )]),
                generated_keyframe_ids: Vec::new(),
                tracks_generated_keyframes: false,
                track_ids: std::collections::BTreeMap::from([("visual".into(), "track-v1".into())]),
                parameters: std::collections::BTreeMap::new(),
                parameter_kinds: std::collections::BTreeMap::new(),
                start_us: 0,
                duration_us: 4_000_000,
                is_collapsed: true,
            });
        source.validate().unwrap();

        let updated = source_without_track(&source, "track-v1").unwrap();
        assert!(updated.template_instances.is_empty());
        assert!(updated.image_clips.is_empty());
        assert_eq!(source.template_instances.len(), 1);
        updated.validate().unwrap();
    }

    #[test]
    fn asset_path_components_reject_traversal_and_invalid_ids() {
        let id = uuid::Uuid::new_v4().to_string();
        validate_asset_path_components("project-a", &id, &id).unwrap();
        assert!(validate_asset_path_components("../project-a", &id, &id).is_err());
        assert!(validate_asset_path_components("project-a", "not-a-uuid", &id).is_err());
        assert!(validate_asset_path_components("project-a", &id, "not-a-uuid").is_err());
    }

    #[test]
    fn replacement_requires_both_referenced_and_destination_media_to_be_missing() {
        let root = std::env::temp_dir().join(format!(
            "track-content-cli-replacement-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&root).unwrap();
        let referenced_path = root.join("referenced.mp3");
        let destination_path = root.join("asset-a.wav");

        require_missing_replacement_targets(&referenced_path.to_string_lossy(), &destination_path)
            .unwrap();
        fs::write(&referenced_path, b"still present").unwrap();
        assert!(
            require_missing_replacement_targets(
                &referenced_path.to_string_lossy(),
                &destination_path
            )
            .is_err()
        );
        fs::remove_file(&referenced_path).unwrap();
        fs::write(&destination_path, b"orphaned destination").unwrap();
        assert!(
            require_missing_replacement_targets(
                &referenced_path.to_string_lossy(),
                &destination_path
            )
            .is_err()
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn move_preparation_prunes_cross_track_linked_groups() {
        let mut source = source_with_image_track();
        source.image_clips.push(ImageClip {
            clip_id: "image-other".into(),
            asset_id: "asset-a".into(),
            track_id: "track-1".into(),
            start_us: 0,
            duration_us: 2_000_000,
            design_frame_id: None,
            scene_id: None,
            auto_timing: false,
        });
        source.linked_clip_groups = vec![vec!["image-a".into(), "image-other".into()]];
        source.validate().unwrap();

        let updated = source_without_track(&source, "track-v1").unwrap();
        assert_eq!(updated.image_clips.len(), 1);
        assert!(updated.linked_clip_groups.is_empty());
        updated.validate().unwrap();
    }

    #[test]
    fn import_rollback_preserves_preexisting_media_and_waveform() {
        let root = std::env::temp_dir().join(format!(
            "track-content-cli-rollback-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&root).unwrap();
        let media_path = root.join("asset-a.mp3");
        let waveform_path = waveform_path_for_asset(&media_path);
        fs::write(&media_path, b"old media").unwrap();
        fs::write(&waveform_path, b"old waveform").unwrap();
        {
            let mut rollback =
                ImportedAssetRollback::prepare(media_path.clone(), Some(waveform_path.clone()))
                    .unwrap();
            rollback.record_import(&hash_file(&media_path).unwrap());
            fs::write(&waveform_path, b"new waveform").unwrap();
        }
        assert_eq!(fs::read(&media_path).unwrap(), b"old media");
        assert_eq!(fs::read(&waveform_path).unwrap(), b"old waveform");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn import_rollback_removes_only_files_created_by_the_import() {
        let root = std::env::temp_dir().join(format!(
            "track-content-cli-rollback-new-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&root).unwrap();
        let media_path = root.join("asset-a.mp3");
        let waveform_path = waveform_path_for_asset(&media_path);
        {
            let mut rollback =
                ImportedAssetRollback::prepare(media_path.clone(), Some(waveform_path.clone()))
                    .unwrap();
            fs::write(&media_path, b"new media").unwrap();
            rollback.record_import(&hash_file(&media_path).unwrap());
            fs::write(&waveform_path, b"new waveform").unwrap();
        }
        assert!(!media_path.exists());
        assert!(!waveform_path.exists());
        let _ = fs::remove_dir_all(root);
    }
}
