//! Lightweight Gemini editing bridge:
//! - Outbound (`Local -> Drive`): timeline snapshot JSON, human-readable rhythm
//!   audit Markdown, indexed media catalog JSON, and numbered JPEG contact sheet
//!   under `project/<folderId>/gemini_bridge/context/`.
//! - Inbound (`Drive -> Local`): non-destructive discovery and 1-click import of
//!   Gemini editing proposals (`gemini_bridge/propositions/*.json`) into a new
//!   chronology in SQLite without touching the user's primary timeline.

use super::scope::{
    IMPORTED_PROPOSALS_RECEIPT_RELATIVE, ProjectLocalRoots, sha256_bytes, sha256_file,
    write_bytes_atomic,
};
use super::types::DriveScopeConfig;
use crate::editing_studio::{
    Composition, CompositionAsset, CompositionAssetKind, CompositionTrack, ImageClip,
    MAX_COMPOSITION_DURATION_US, StudioStore, TextAlignment, TextClip, TextClipBoxStyle,
    TimelineMarker, VideoClip, parse_color,
};
use image::imageops::{FilterType, overlay};
use image::{DynamicImage, ImageFormat, Rgb, RgbImage};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::Cursor;
use std::path::Path;

pub const EDITING_CONTEXT_SUBDIR: &str = "gemini_bridge/context";
pub const EDITING_PROPOSALS_SUBDIR: &str = "gemini_bridge/propositions";
pub const PROPOSAL_FORMAT: &str = "track-content-gemini-proposal-v1";
pub const PROPOSAL_SCHEMA_VERSION: u32 = 1;

const CONTEXT_FORMAT: &str = "track-content-gemini-editing-context-v1";
const CATALOG_FORMAT: &str = "track-content-gemini-media-catalog-v1";
const MAX_CONTACT_SHEET_ITEMS: usize = 32;
const STATIC_HOLD_AUDIT_THRESHOLD_US: i64 = 15_000_000;
const VISUAL_GAP_AUDIT_THRESHOLD_US: i64 = 3_000_000;
const MAX_PROPOSAL_BYTES: usize = 4 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveredGeminiProposal {
    pub file_name: String,
    pub relative_path: String,
    pub sha256: String,
    pub title: String,
    pub summary: String,
    pub marker_count: usize,
    pub text_clip_count: usize,
    pub image_placement_count: usize,
    pub video_placement_count: usize,
    pub already_imported: bool,
    pub imported_composition_name: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProposalImportReceipt {
    pub file_name: String,
    pub composition_id: String,
    pub composition_name: String,
    pub markers_added: usize,
    pub text_clips_added: usize,
    pub image_clips_added: usize,
    pub video_clips_added: usize,
    pub skipped_notes: Vec<String>,
}

impl DiscoveredGeminiProposal {
    pub fn stats_line(&self) -> String {
        let mut parts = Vec::new();
        if self.text_clip_count > 0 {
            parts.push(format!("{} titre(s)", self.text_clip_count));
        }
        if self.image_placement_count > 0 {
            parts.push(format!("{} image(s)", self.image_placement_count));
        }
        if self.video_placement_count > 0 {
            parts.push(format!("{} vidéo(s)", self.video_placement_count));
        }
        if self.marker_count > 0 {
            parts.push(format!("{} marqueur(s)", self.marker_count));
        }
        if parts.is_empty() {
            "Aucun élément".to_owned()
        } else {
            parts.join(" · ")
        }
    }
}

impl ProposalImportReceipt {
    pub fn feedback_summary(&self) -> String {
        let mut parts = Vec::new();
        if self.text_clips_added > 0 {
            parts.push(format!("+{} titre(s)", self.text_clips_added));
        }
        if self.image_clips_added > 0 {
            parts.push(format!("+{} image(s)", self.image_clips_added));
        }
        if self.video_clips_added > 0 {
            parts.push(format!("+{} vidéo(s)", self.video_clips_added));
        }
        if self.markers_added > 0 {
            parts.push(format!("+{} marqueur(s)", self.markers_added));
        }
        let detail = if parts.is_empty() {
            String::new()
        } else {
            format!(" ({})", parts.join(", "))
        };
        let skipped = if self.skipped_notes.is_empty() {
            String::new()
        } else {
            format!(" · {} élément(s) ignoré(s)", self.skipped_notes.len())
        };
        format!(
            "Chronologie « {} » créée dans le Studio{detail}{skipped}.",
            self.composition_name
        )
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GeminiEditingProposal {
    pub format: String,
    pub schema_version: u32,
    pub title: String,
    pub summary: String,
    pub base_composition_id: Option<String>,
    pub markers: Vec<ProposalMarker>,
    pub text_clips: Vec<ProposalTextClip>,
    pub image_placements: Vec<ProposalImagePlacement>,
    pub video_placements: Vec<ProposalVideoPlacement>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ProposalMarker {
    pub time_seconds: f64,
    pub label: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ProposalTextClip {
    pub track_name: Option<String>,
    pub start_seconds: f64,
    pub duration_seconds: f64,
    pub text: String,
    pub font_size_px: Option<f32>,
    pub color_hex: Option<String>,
    pub x_percent: Option<f32>,
    pub y_percent: Option<f32>,
    pub alignment: Option<TextAlignment>,
    pub bold: Option<bool>,
    pub background_color_hex: Option<String>,
    pub corner_radius_px: Option<f32>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ProposalImagePlacement {
    pub track_name: Option<String>,
    pub asset_ref: String,
    pub start_seconds: f64,
    pub duration_seconds: f64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ProposalVideoPlacement {
    pub track_name: Option<String>,
    pub asset_ref: String,
    pub start_seconds: f64,
    pub source_in_seconds: Option<f64>,
    pub duration_seconds: f64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct ImportedProposalsLedger {
    entries: BTreeMap<String, ImportedProposalRecord>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct ImportedProposalRecord {
    file_name: String,
    composition_id: String,
    composition_name: String,
}

#[derive(Serialize)]
struct ExportedEditingContext {
    format: &'static str,
    schema_version: u32,
    folder_id: String,
    project_id: String,
    project_title: String,
    compositions: Vec<ExportedComposition>,
}

#[derive(Serialize)]
struct ExportedComposition {
    composition_id: String,
    name: String,
    width: u32,
    height: u32,
    fps_num: u32,
    fps_den: u32,
    duration_seconds: f64,
    duration_tc: String,
    render_engine: String,
    tracks: Vec<ExportedTrack>,
    markers: Vec<ExportedMarker>,
    audio_clips: Vec<ExportedAudioClip>,
    visual_clips: Vec<ExportedVisualClip>,
    text_clips: Vec<ExportedTextClip>,
    script: Option<String>,
    timed_passages: Vec<ExportedTimedPassage>,
    rhythm_audit: RhythmAudit,
}

#[derive(Serialize)]
struct ExportedTrack {
    track_id: String,
    name: String,
    visible: bool,
    muted: bool,
    locked: bool,
    clip_count: usize,
}

#[derive(Serialize)]
struct ExportedMarker {
    time_seconds: f64,
    timecode: String,
    label: String,
}

#[derive(Serialize)]
struct ExportedAudioClip {
    clip_id: String,
    track_name: String,
    asset_name: String,
    kind: String,
    start_seconds: f64,
    duration_seconds: f64,
    start_tc: String,
    end_tc: String,
    narration_text: String,
}

#[derive(Serialize)]
struct ExportedVisualClip {
    clip_id: String,
    kind: &'static str,
    track_name: String,
    asset_index: Option<usize>,
    asset_name: Option<String>,
    label: Option<String>,
    start_seconds: f64,
    duration_seconds: f64,
    start_tc: String,
    end_tc: String,
}

#[derive(Serialize)]
struct ExportedTextClip {
    clip_id: String,
    track_name: String,
    start_seconds: f64,
    duration_seconds: f64,
    start_tc: String,
    end_tc: String,
    text: String,
    x_percent: f32,
    y_percent: f32,
    font_size_px: f32,
    color_hex: String,
    bold: bool,
}

#[derive(Serialize)]
struct ExportedTimedPassage {
    start_seconds: f64,
    end_seconds: f64,
    start_tc: String,
    end_tc: String,
    text: String,
}

#[derive(Serialize)]
struct RhythmAudit {
    long_static_holds: Vec<StaticHoldFinding>,
    visual_gaps: Vec<VisualGapFinding>,
    used_asset_count: usize,
    unused_asset_count: usize,
}

#[derive(Serialize)]
struct StaticHoldFinding {
    clip_id: String,
    asset_name: String,
    start_tc: String,
    end_tc: String,
    duration_seconds: f64,
}

#[derive(Serialize)]
struct VisualGapFinding {
    start_tc: String,
    end_tc: String,
    duration_seconds: f64,
}

#[derive(Serialize)]
struct ExportedMediaCatalog {
    format: &'static str,
    schema_version: u32,
    project_id: String,
    project_title: String,
    total_assets: usize,
    used_assets: usize,
    unused_assets: usize,
    contact_sheet_generated: bool,
    items: Vec<ExportedMediaCatalogItem>,
}

#[derive(Serialize)]
struct ExportedMediaCatalogItem {
    index: usize,
    contact_sheet_tag: Option<String>,
    asset_id: String,
    name: String,
    kind: &'static str,
    width: u32,
    height: u32,
    duration_seconds: f64,
    usage_count: usize,
    used: bool,
}

/// Refreshes the lightweight Gemini editing context pack inside
/// `project/<folderId>/gemini_bridge/context/` before synchronization.
///
/// Fails softly if the project is not yet present in the live Studio SQLite
/// database so pure document sync never breaks.
pub fn refresh_project_editing_context(
    roots: &ProjectLocalRoots,
    scope: &DriveScopeConfig,
) -> Result<(), String> {
    if !scope.export_editing_context || roots.project_id.trim().is_empty() {
        return Ok(());
    }
    let Ok(store) = StudioStore::open() else {
        return Ok(());
    };
    let Ok(compositions) = store.list_compositions(&roots.project_id) else {
        return Ok(());
    };
    export_editing_context_from_compositions(roots, &compositions, scope.export_contact_sheet)
}

pub fn export_editing_context_from_compositions(
    roots: &ProjectLocalRoots,
    compositions: &[Composition],
    export_contact_sheet: bool,
) -> Result<(), String> {
    let context_dir = roots.safe_project_subpath(EDITING_CONTEXT_SUBDIR)?;
    fs::create_dir_all(&context_dir).map_err(|error| {
        format!(
            "Impossible de préparer le dossier de contexte Gemini ({}) : {error}",
            context_dir.display()
        )
    })?;

    let (catalog_assets, usage_counts) = collect_project_assets_and_usage(compositions);
    let mut asset_index_by_id: HashMap<String, usize> = HashMap::new();
    let mut contact_sheet_entries: Vec<(usize, &CompositionAsset)> = Vec::new();
    let mut contact_sheet_tags: HashMap<String, String> = HashMap::new();

    for (idx_zero, asset) in catalog_assets.iter().enumerate() {
        let one_based = idx_zero + 1;
        asset_index_by_id.insert(asset.asset_id.clone(), one_based);
        if asset.kind == CompositionAssetKind::Image
            && contact_sheet_entries.len() < MAX_CONTACT_SHEET_ITEMS
            && Path::new(&asset.path).is_file()
        {
            contact_sheet_entries.push((one_based, asset));
            contact_sheet_tags.insert(asset.asset_id.clone(), format!("#{one_based:02}"));
        }
    }

    let mut contact_sheet_generated = false;
    if export_contact_sheet
        && !contact_sheet_entries.is_empty()
        && let Ok(jpeg_bytes) = build_contact_sheet_jpeg(&contact_sheet_entries)
    {
        let sheet_path = context_dir.join("contact-sheet.jpg");
        write_if_changed(&sheet_path, &jpeg_bytes)?;
        contact_sheet_generated = true;
    }

    let catalog_items: Vec<ExportedMediaCatalogItem> = catalog_assets
        .iter()
        .enumerate()
        .map(|(idx_zero, asset)| {
            let usage_count = usage_counts.get(&asset.asset_id).copied().unwrap_or(0);
            ExportedMediaCatalogItem {
                index: idx_zero + 1,
                contact_sheet_tag: if contact_sheet_generated {
                    contact_sheet_tags.get(&asset.asset_id).cloned()
                } else {
                    None
                },
                asset_id: asset.asset_id.clone(),
                name: asset.name.clone(),
                kind: asset_kind_str(asset.kind),
                width: asset.width,
                height: asset.height,
                duration_seconds: us_to_secs_rounded(asset.duration_us),
                usage_count,
                used: usage_count > 0,
            }
        })
        .collect();

    let used_assets = catalog_items.iter().filter(|item| item.used).count();
    let unused_assets = catalog_items.len().saturating_sub(used_assets);

    let catalog = ExportedMediaCatalog {
        format: CATALOG_FORMAT,
        schema_version: 1,
        project_id: roots.project_id.clone(),
        project_title: roots.project_title.clone(),
        total_assets: catalog_items.len(),
        used_assets,
        unused_assets,
        contact_sheet_generated,
        items: catalog_items,
    };

    let exported_compositions: Vec<ExportedComposition> = compositions
        .iter()
        .map(|comp| build_exported_composition(comp, &asset_index_by_id, &usage_counts))
        .collect();

    let snapshot = ExportedEditingContext {
        format: CONTEXT_FORMAT,
        schema_version: 1,
        folder_id: roots.folder_id.clone(),
        project_id: roots.project_id.clone(),
        project_title: roots.project_title.clone(),
        compositions: exported_compositions,
    };

    let snapshot_bytes = serde_json::to_vec_pretty(&snapshot)
        .map_err(|error| format!("Sérialisation du contexte montage impossible : {error}"))?;
    let catalog_bytes = serde_json::to_vec_pretty(&catalog)
        .map_err(|error| format!("Sérialisation du catalogue média impossible : {error}"))?;
    let summary_md = render_timeline_summary_markdown(&snapshot, &catalog);

    write_if_changed(&context_dir.join("timeline-snapshot.json"), &snapshot_bytes)?;
    write_if_changed(&context_dir.join("media-catalog.json"), &catalog_bytes)?;
    write_if_changed(
        &context_dir.join("timeline-summary.md"),
        summary_md.as_bytes(),
    )?;

    Ok(())
}

/// Scans `project/<folderId>/gemini_bridge/propositions/` for valid Gemini JSON
/// editing proposals ready for 1-click non-destructive import.
pub fn list_project_proposals_for_folder(
    folder_id: &str,
) -> Result<Vec<DiscoveredGeminiProposal>, String> {
    let roots = ProjectLocalRoots::discover_for_folder(folder_id)?;
    list_project_proposals_at(&roots)
}

pub fn list_project_proposals_at(
    roots: &ProjectLocalRoots,
) -> Result<Vec<DiscoveredGeminiProposal>, String> {
    let dir = roots.safe_project_subpath(EDITING_PROPOSALS_SUBDIR)?;
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let ledger = load_imported_ledger(roots);
    let entries = fs::read_dir(&dir).map_err(|error| {
        format!(
            "Impossible de lire les propositions Gemini ({}) : {error}",
            dir.display()
        )
    })?;

    let mut proposals = Vec::new();
    for entry in entries {
        let Ok(entry) = entry else {
            continue;
        };
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() || !meta.is_file() {
            continue;
        }
        let file_name = entry.file_name().to_string_lossy().into_owned();
        if !file_name.to_ascii_lowercase().ends_with(".json") || file_name.starts_with('.') {
            continue;
        }
        if meta.len() == 0 || meta.len() as usize > MAX_PROPOSAL_BYTES {
            continue;
        }
        let Ok(bytes) = fs::read(&path) else {
            continue;
        };
        let Ok(proposal) = serde_json::from_slice::<GeminiEditingProposal>(&bytes) else {
            continue;
        };
        if !proposal.format.trim().is_empty() && proposal.format != PROPOSAL_FORMAT {
            continue;
        }
        let sha256 = sha256_bytes(&bytes);
        let imported = ledger.entries.get(&sha256);
        let title = if proposal.title.trim().is_empty() {
            file_name
                .strip_suffix(".json")
                .unwrap_or(&file_name)
                .to_owned()
        } else {
            proposal.title.trim().to_owned()
        };
        let summary = if proposal.summary.trim().is_empty() {
            default_proposal_summary(&proposal)
        } else {
            proposal.summary.trim().to_owned()
        };
        proposals.push(DiscoveredGeminiProposal {
            relative_path: format!("docs/{EDITING_PROPOSALS_SUBDIR}/{file_name}"),
            file_name,
            sha256,
            title,
            summary,
            marker_count: proposal.markers.len(),
            text_clip_count: proposal.text_clips.len(),
            image_placement_count: proposal.image_placements.len(),
            video_placement_count: proposal.video_placements.len(),
            already_imported: imported.is_some(),
            imported_composition_name: imported.map(|rec| rec.composition_name.clone()),
        });
    }
    proposals.sort_by(|left, right| {
        left.already_imported
            .cmp(&right.already_imported)
            .then_with(|| left.file_name.cmp(&right.file_name))
    });
    Ok(proposals)
}

/// Imports a Gemini JSON proposal into a brand-new cloned chronology so the
/// user's active timeline is never overwritten or damaged.
pub fn import_proposal_for_folder(
    folder_id: &str,
    file_name: &str,
) -> Result<ProposalImportReceipt, String> {
    let roots = ProjectLocalRoots::discover_for_folder(folder_id)?;
    let mut store = StudioStore::open()?;
    import_proposal_with_store(&roots, &mut store, file_name)
}

pub fn import_proposal_with_store(
    roots: &ProjectLocalRoots,
    store: &mut StudioStore,
    file_name: &str,
) -> Result<ProposalImportReceipt, String> {
    if file_name.trim().is_empty()
        || file_name.contains('/')
        || file_name.contains('\\')
        || file_name.contains("..")
        || !file_name.to_ascii_lowercase().ends_with(".json")
    {
        return Err(format!("Nom de fichier proposition invalide : {file_name}"));
    }
    if roots.project_id.trim().is_empty() {
        return Err("Identifiant Studio (projectId) absent dans Info.md.".to_owned());
    }
    let proposal_rel = format!("{EDITING_PROPOSALS_SUBDIR}/{file_name}");
    let proposal_path = roots.safe_project_subpath(&proposal_rel)?;
    let bytes = fs::read(&proposal_path)
        .map_err(|error| format!("Impossible de lire la proposition {file_name} : {error}"))?;
    if bytes.len() > MAX_PROPOSAL_BYTES {
        return Err("La proposition Gemini dépasse la limite autorisée (4 Mo).".to_owned());
    }
    let sha256 = sha256_bytes(&bytes);
    let proposal: GeminiEditingProposal = serde_json::from_slice(&bytes)
        .map_err(|error| format!("Proposition Gemini JSON invalide : {error}"))?;
    if !proposal.format.trim().is_empty() && proposal.format != PROPOSAL_FORMAT {
        return Err(format!(
            "Format de proposition non reconnu : « {} » (attendu : {PROPOSAL_FORMAT}).",
            proposal.format
        ));
    }
    if proposal.schema_version > PROPOSAL_SCHEMA_VERSION {
        return Err(format!(
            "Version de proposition non prise en charge : {}.",
            proposal.schema_version
        ));
    }
    if proposal.markers.is_empty()
        && proposal.text_clips.is_empty()
        && proposal.image_placements.is_empty()
        && proposal.video_placements.is_empty()
    {
        return Err(
            "La proposition ne contient aucun marqueur, texte ou placement média à importer."
                .to_owned(),
        );
    }

    let existing = store.list_compositions(&roots.project_id)?;
    let base_title = if proposal.title.trim().is_empty() {
        file_name
            .strip_suffix(".json")
            .unwrap_or("Proposition Gemini")
            .to_owned()
    } else {
        proposal.title.trim().to_owned()
    };
    let chronology_name = unique_chronology_name(&existing, &base_title);

    let mut target = match select_base_composition(&existing, proposal.base_composition_id.as_deref())
    {
        Some(base) => {
            let mut cloned = base.clone();
            cloned.composition_id = uuid::Uuid::new_v4().to_string();
            cloned.revision = 0;
            cloned.name = chronology_name.clone();
            // Detach storyboard design-frame links on the cloned chronology so
            // saving the variant never collides with `studio_design_frames`.
            for image_clip in &mut cloned.image_clips {
                image_clip.design_frame_id = None;
            }
            cloned
        }
        None => Composition::blank(&roots.project_id, &chronology_name),
    };

    let (catalog_assets, _) = collect_project_assets_and_usage(&existing);
    let mut skipped_notes = Vec::new();

    // 1. Timeline markers
    let mut markers_added = 0usize;
    for marker in &proposal.markers {
        let label = marker.label.trim();
        if label.is_empty() || !marker.time_seconds.is_finite() || marker.time_seconds < 0.0 {
            continue;
        }
        let time_us = secs_to_us(marker.time_seconds).clamp(0, MAX_COMPOSITION_DURATION_US);
        let bounded_label: String = label.chars().take(120).collect();
        target.timeline_markers.push(TimelineMarker {
            marker_id: format!("gm-marker-{}", uuid::Uuid::new_v4()),
            time_us,
            label: bounded_label,
        });
        markers_added += 1;
    }

    // 2. Text clips (titles, lower-thirds, clues)
    let mut text_clips_added = 0usize;
    for item in &proposal.text_clips {
        let text = item.text.trim();
        if text.is_empty()
            || !item.start_seconds.is_finite()
            || !item.duration_seconds.is_finite()
            || item.start_seconds < 0.0
            || item.duration_seconds <= 0.0
        {
            skipped_notes.push("Un clip texte invalide a été ignoré.".to_owned());
            continue;
        }
        let start_us = secs_to_us(item.start_seconds);
        let duration_us = secs_to_us(item.duration_seconds).max(100_000);
        if start_us.saturating_add(duration_us) > MAX_COMPOSITION_DURATION_US {
            skipped_notes.push("Un clip texte dépassait la durée maximale autorisée.".to_owned());
            continue;
        }
        let track_name = item
            .track_name
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .unwrap_or("Titres Gemini");
        let track_id = find_or_create_proposal_track(&mut target, track_name)?;
        let color_hex = item
            .color_hex
            .as_deref()
            .map(str::trim)
            .filter(|hex| parse_color(hex).is_some())
            .unwrap_or("#FFFFFF")
            .to_owned();
        let box_style = item
            .background_color_hex
            .as_deref()
            .map(str::trim)
            .filter(|hex| parse_color(hex).is_some())
            .map(|bg| TextClipBoxStyle {
                background_color_hex: Some(bg.to_owned()),
                corner_radius_px: Some(item.corner_radius_px.unwrap_or(10.0).clamp(0.0, 64.0)),
                padding_x_px: Some(18.0),
                padding_y_px: Some(10.0),
                ..TextClipBoxStyle::default()
            });
        target.text_clips.push(TextClip {
            clip_id: format!("gm-text-{}", uuid::Uuid::new_v4()),
            track_id,
            start_us,
            duration_us,
            text: text.chars().take(20_000).collect(),
            font_size_px: item.font_size_px.unwrap_or(48.0).clamp(8.0, 512.0),
            color_hex,
            x_percent: item.x_percent.unwrap_or(50.0).clamp(0.0, 100.0),
            y_percent: item.y_percent.unwrap_or(82.0).clamp(0.0, 100.0),
            alignment: item.alignment.unwrap_or(TextAlignment::Center),
            bold: item.bold.unwrap_or(true),
            box_style,
        });
        text_clips_added += 1;
    }

    // 3. Image placements (resolved by #01 index, asset_id, or filename)
    let mut image_clips_added = 0usize;
    for item in &proposal.image_placements {
        if !item.start_seconds.is_finite()
            || !item.duration_seconds.is_finite()
            || item.start_seconds < 0.0
            || item.duration_seconds <= 0.0
        {
            skipped_notes.push(format!("Placement image ignoré (timing invalide) : {}", item.asset_ref));
            continue;
        }
        let Some(asset) = resolve_asset_reference(
            &target.assets,
            &catalog_assets,
            &item.asset_ref,
            CompositionAssetKind::Image,
        ) else {
            skipped_notes.push(format!("Image introuvable dans le chutier : {}", item.asset_ref));
            continue;
        };
        ensure_asset_present(&mut target, &asset);
        let start_us = secs_to_us(item.start_seconds);
        let duration_us = secs_to_us(item.duration_seconds).max(100_000);
        if start_us.saturating_add(duration_us) > MAX_COMPOSITION_DURATION_US {
            skipped_notes.push(format!("Image hors limites de durée : {}", item.asset_ref));
            continue;
        }
        let track_name = item
            .track_name
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .unwrap_or("B-roll Gemini");
        let track_id = find_or_create_proposal_track(&mut target, track_name)?;
        target.image_clips.push(ImageClip {
            clip_id: format!("gm-img-{}", uuid::Uuid::new_v4()),
            asset_id: asset.asset_id,
            track_id,
            start_us,
            duration_us,
            design_frame_id: None,
            scene_id: None,
            auto_timing: false,
        });
        image_clips_added += 1;
    }

    // 4. Video placements
    let mut video_clips_added = 0usize;
    for item in &proposal.video_placements {
        if !item.start_seconds.is_finite()
            || !item.duration_seconds.is_finite()
            || item.start_seconds < 0.0
            || item.duration_seconds <= 0.0
        {
            skipped_notes.push(format!("Placement vidéo ignoré (timing invalide) : {}", item.asset_ref));
            continue;
        }
        let Some(asset) = resolve_asset_reference(
            &target.assets,
            &catalog_assets,
            &item.asset_ref,
            CompositionAssetKind::Video,
        ) else {
            skipped_notes.push(format!("Vidéo introuvable dans le chutier : {}", item.asset_ref));
            continue;
        };
        ensure_asset_present(&mut target, &asset);
        let source_in_us = secs_to_us(item.source_in_seconds.unwrap_or(0.0).max(0.0));
        if source_in_us >= asset.duration_us {
            skipped_notes.push(format!("Point d’entrée vidéo hors durée : {}", item.asset_ref));
            continue;
        }
        let max_usable = asset.duration_us.saturating_sub(source_in_us);
        let duration_us = secs_to_us(item.duration_seconds).clamp(100_000.min(max_usable), max_usable);
        let start_us = secs_to_us(item.start_seconds);
        if duration_us <= 0 || start_us.saturating_add(duration_us) > MAX_COMPOSITION_DURATION_US {
            skipped_notes.push(format!("Vidéo hors limites : {}", item.asset_ref));
            continue;
        }
        let track_name = item
            .track_name
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .unwrap_or("B-roll Gemini");
        let track_id = find_or_create_proposal_track(&mut target, track_name)?;
        target.video_clips.push(VideoClip {
            clip_id: format!("gm-vid-{}", uuid::Uuid::new_v4()),
            asset_id: asset.asset_id,
            track_id,
            start_us,
            source_in_us,
            duration_us,
        });
        video_clips_added += 1;
    }

    if markers_added == 0 && text_clips_added == 0 && image_clips_added == 0 && video_clips_added == 0
    {
        return Err(
            "Aucun élément de la proposition n’a pu être appliqué (vérifie les références média ou timecodes)."
                .to_owned(),
        );
    }

    target.validate()?;
    let saved = store.save_composition(&target)?;

    let mut ledger = load_imported_ledger(roots);
    ledger.entries.insert(
        sha256,
        ImportedProposalRecord {
            file_name: file_name.to_owned(),
            composition_id: saved.composition_id.clone(),
            composition_name: saved.name.clone(),
        },
    );
    let _ = save_imported_ledger(roots, &ledger);

    Ok(ProposalImportReceipt {
        file_name: file_name.to_owned(),
        composition_id: saved.composition_id,
        composition_name: saved.name,
        markers_added,
        text_clips_added,
        image_clips_added,
        video_clips_added,
        skipped_notes,
    })
}

fn collect_project_assets_and_usage(
    compositions: &[Composition],
) -> (Vec<CompositionAsset>, HashMap<String, usize>) {
    let mut assets = Vec::new();
    let mut seen_ids = HashSet::new();
    let mut usage: HashMap<String, usize> = HashMap::new();

    for comp in compositions {
        for asset in &comp.assets {
            if seen_ids.insert(asset.asset_id.clone()) {
                assets.push(asset.clone());
            }
        }
        for clip in &comp.video_clips {
            *usage.entry(clip.asset_id.clone()).or_insert(0) += 1;
        }
        for clip in &comp.image_clips {
            *usage.entry(clip.asset_id.clone()).or_insert(0) += 1;
        }
        for clip in &comp.audio_clips {
            *usage.entry(clip.asset_id.clone()).or_insert(0) += 1;
        }
        for clip in &comp.quiz_clips {
            if let Some(clue_id) = clip.clue_asset_id.as_ref() {
                *usage.entry(clue_id.clone()).or_insert(0) += 1;
            }
        }
    }

    (assets, usage)
}

fn build_exported_composition(
    comp: &Composition,
    asset_index_by_id: &HashMap<String, usize>,
    project_usage: &HashMap<String, usize>,
) -> ExportedComposition {
    let track_names: HashMap<&str, &str> = comp
        .tracks
        .iter()
        .map(|track| (track.track_id.as_str(), track.name.as_str()))
        .collect();
    let asset_names: HashMap<&str, &str> = comp
        .assets
        .iter()
        .map(|asset| (asset.asset_id.as_str(), asset.name.as_str()))
        .collect();

    let mut clip_counts_by_track: HashMap<&str, usize> = HashMap::new();
    for tid in comp
        .video_clips
        .iter()
        .map(|c| c.track_id.as_str())
        .chain(comp.image_clips.iter().map(|c| c.track_id.as_str()))
        .chain(comp.text_clips.iter().map(|c| c.track_id.as_str()))
        .chain(comp.graphic_clips.iter().map(|c| c.track_id.as_str()))
        .chain(comp.quiz_clips.iter().map(|c| c.track_id.as_str()))
        .chain(comp.audio_clips.iter().map(|c| c.track_id.as_str()))
    {
        *clip_counts_by_track.entry(tid).or_insert(0) += 1;
    }

    let tracks = comp
        .tracks
        .iter()
        .map(|track| ExportedTrack {
            track_id: track.track_id.clone(),
            name: track.name.clone(),
            visible: track.visible,
            muted: track.muted,
            locked: track.locked,
            clip_count: clip_counts_by_track
                .get(track.track_id.as_str())
                .copied()
                .unwrap_or(0),
        })
        .collect();

    let mut markers: Vec<ExportedMarker> = comp
        .timeline_markers
        .iter()
        .map(|marker| ExportedMarker {
            time_seconds: us_to_secs_rounded(marker.time_us),
            timecode: format_timecode_us(marker.time_us),
            label: marker.label.clone(),
        })
        .collect();
    markers.sort_by(|a, b| a.time_seconds.total_cmp(&b.time_seconds));

    let mut audio_clips: Vec<ExportedAudioClip> = comp
        .audio_clips
        .iter()
        .filter(|clip| !comp.clip_is_disabled(&clip.clip_id))
        .map(|clip| ExportedAudioClip {
            clip_id: clip.clip_id.clone(),
            track_name: track_names
                .get(clip.track_id.as_str())
                .copied()
                .unwrap_or("Audio")
                .to_owned(),
            asset_name: asset_names
                .get(clip.asset_id.as_str())
                .copied()
                .unwrap_or(&clip.asset_id)
                .to_owned(),
            kind: clip.kind.label().to_owned(),
            start_seconds: us_to_secs_rounded(clip.start_us),
            duration_seconds: us_to_secs_rounded(clip.duration_us),
            start_tc: format_timecode_us(clip.start_us),
            end_tc: format_timecode_us(clip.start_us.saturating_add(clip.duration_us)),
            narration_text: clip.narration_text.clone(),
        })
        .collect();
    audio_clips.sort_by(|a, b| a.start_seconds.total_cmp(&b.start_seconds));

    let mut visual_clips = Vec::new();
    for clip in &comp.video_clips {
        if comp.clip_is_disabled(&clip.clip_id) {
            continue;
        }
        visual_clips.push(ExportedVisualClip {
            clip_id: clip.clip_id.clone(),
            kind: "video",
            track_name: track_names
                .get(clip.track_id.as_str())
                .copied()
                .unwrap_or("Vidéo")
                .to_owned(),
            asset_index: asset_index_by_id.get(&clip.asset_id).copied(),
            asset_name: asset_names
                .get(clip.asset_id.as_str())
                .copied()
                .map(str::to_owned),
            label: None,
            start_seconds: us_to_secs_rounded(clip.start_us),
            duration_seconds: us_to_secs_rounded(clip.duration_us),
            start_tc: format_timecode_us(clip.start_us),
            end_tc: format_timecode_us(clip.start_us.saturating_add(clip.duration_us)),
        });
    }
    for clip in &comp.image_clips {
        if comp.clip_is_disabled(&clip.clip_id) {
            continue;
        }
        visual_clips.push(ExportedVisualClip {
            clip_id: clip.clip_id.clone(),
            kind: "image",
            track_name: track_names
                .get(clip.track_id.as_str())
                .copied()
                .unwrap_or("Image")
                .to_owned(),
            asset_index: asset_index_by_id.get(&clip.asset_id).copied(),
            asset_name: asset_names
                .get(clip.asset_id.as_str())
                .copied()
                .map(str::to_owned),
            label: None,
            start_seconds: us_to_secs_rounded(clip.start_us),
            duration_seconds: us_to_secs_rounded(clip.duration_us),
            start_tc: format_timecode_us(clip.start_us),
            end_tc: format_timecode_us(clip.start_us.saturating_add(clip.duration_us)),
        });
    }
    for clip in &comp.graphic_clips {
        if comp.clip_is_disabled(&clip.clip_id) {
            continue;
        }
        visual_clips.push(ExportedVisualClip {
            clip_id: clip.clip_id.clone(),
            kind: "graphic",
            track_name: track_names
                .get(clip.track_id.as_str())
                .copied()
                .unwrap_or("Graphique")
                .to_owned(),
            asset_index: None,
            asset_name: None,
            label: Some(clip.label.clone()),
            start_seconds: us_to_secs_rounded(clip.start_us),
            duration_seconds: us_to_secs_rounded(clip.duration_us),
            start_tc: format_timecode_us(clip.start_us),
            end_tc: format_timecode_us(clip.start_us.saturating_add(clip.duration_us)),
        });
    }
    for clip in &comp.quiz_clips {
        if comp.clip_is_disabled(&clip.clip_id) {
            continue;
        }
        visual_clips.push(ExportedVisualClip {
            clip_id: clip.clip_id.clone(),
            kind: "quiz",
            track_name: track_names
                .get(clip.track_id.as_str())
                .copied()
                .unwrap_or("Quiz")
                .to_owned(),
            asset_index: None,
            asset_name: None,
            label: Some("Quiz".to_owned()),
            start_seconds: us_to_secs_rounded(clip.start_us),
            duration_seconds: us_to_secs_rounded(clip.duration_us),
            start_tc: format_timecode_us(clip.start_us),
            end_tc: format_timecode_us(clip.start_us.saturating_add(clip.duration_us)),
        });
    }
    visual_clips.sort_by(|a, b| a.start_seconds.total_cmp(&b.start_seconds));

    let mut text_clips: Vec<ExportedTextClip> = comp
        .text_clips
        .iter()
        .filter(|clip| !comp.clip_is_disabled(&clip.clip_id))
        .map(|clip| ExportedTextClip {
            clip_id: clip.clip_id.clone(),
            track_name: track_names
                .get(clip.track_id.as_str())
                .copied()
                .unwrap_or("Texte")
                .to_owned(),
            start_seconds: us_to_secs_rounded(clip.start_us),
            duration_seconds: us_to_secs_rounded(clip.duration_us),
            start_tc: format_timecode_us(clip.start_us),
            end_tc: format_timecode_us(clip.start_us.saturating_add(clip.duration_us)),
            text: clip.text.clone(),
            x_percent: clip.x_percent,
            y_percent: clip.y_percent,
            font_size_px: clip.font_size_px,
            color_hex: clip.color_hex.clone(),
            bold: clip.bold,
        })
        .collect();
    text_clips.sort_by(|a, b| a.start_seconds.total_cmp(&b.start_seconds));

    let script = (!comp.text_audio.script.trim().is_empty())
        .then(|| comp.text_audio.script.clone());
    let timed_passages = extract_timed_passages(comp);
    let rhythm_audit = compute_rhythm_audit(comp, &asset_names, project_usage);
    let duration_us = comp.duration_us();

    ExportedComposition {
        composition_id: comp.composition_id.clone(),
        name: comp.name.clone(),
        width: comp.width,
        height: comp.height,
        fps_num: comp.fps_num,
        fps_den: comp.fps_den,
        duration_seconds: us_to_secs_rounded(duration_us),
        duration_tc: format_timecode_us(duration_us),
        render_engine: comp.render_engine.label().to_owned(),
        tracks,
        markers,
        audio_clips,
        visual_clips,
        text_clips,
        script,
        timed_passages,
        rhythm_audit,
    }
}

fn extract_timed_passages(comp: &Composition) -> Vec<ExportedTimedPassage> {
    let Ok(value) = serde_json::to_value(&comp.text_audio) else {
        return Vec::new();
    };
    let Some(passages) = value.get("passages").and_then(serde_json::Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in passages {
        let start_us = item
            .get("start_us")
            .and_then(serde_json::Value::as_i64)
            .unwrap_or(0);
        let end_us = item
            .get("end_us")
            .and_then(serde_json::Value::as_i64)
            .unwrap_or(start_us);
        let text = item
            .get("text")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_owned();
        if text.is_empty() || end_us <= start_us {
            continue;
        }
        out.push(ExportedTimedPassage {
            start_seconds: us_to_secs_rounded(start_us),
            end_seconds: us_to_secs_rounded(end_us),
            start_tc: format_timecode_us(start_us),
            end_tc: format_timecode_us(end_us),
            text,
        });
    }
    out.sort_by(|a, b| a.start_seconds.total_cmp(&b.start_seconds));
    out
}

fn compute_rhythm_audit(
    comp: &Composition,
    asset_names: &HashMap<&str, &str>,
    project_usage: &HashMap<String, usize>,
) -> RhythmAudit {
    let mut long_static_holds: Vec<StaticHoldFinding> = comp
        .image_clips
        .iter()
        .filter(|clip| {
            !comp.clip_is_disabled(&clip.clip_id) && clip.duration_us >= STATIC_HOLD_AUDIT_THRESHOLD_US
        })
        .map(|clip| StaticHoldFinding {
            clip_id: clip.clip_id.clone(),
            asset_name: asset_names
                .get(clip.asset_id.as_str())
                .copied()
                .unwrap_or(&clip.asset_id)
                .to_owned(),
            start_tc: format_timecode_us(clip.start_us),
            end_tc: format_timecode_us(clip.start_us.saturating_add(clip.duration_us)),
            duration_seconds: us_to_secs_rounded(clip.duration_us),
        })
        .collect();
    long_static_holds.sort_by(|a, b| a.start_tc.cmp(&b.start_tc));

    let mut visual_intervals: Vec<(i64, i64)> = Vec::new();
    for clip in &comp.video_clips {
        if !comp.clip_is_disabled(&clip.clip_id) {
            visual_intervals.push((clip.start_us, clip.start_us.saturating_add(clip.duration_us)));
        }
    }
    for clip in &comp.image_clips {
        if !comp.clip_is_disabled(&clip.clip_id) {
            visual_intervals.push((clip.start_us, clip.start_us.saturating_add(clip.duration_us)));
        }
    }
    for clip in &comp.graphic_clips {
        if !comp.clip_is_disabled(&clip.clip_id) {
            visual_intervals.push((clip.start_us, clip.start_us.saturating_add(clip.duration_us)));
        }
    }
    for clip in &comp.quiz_clips {
        if !comp.clip_is_disabled(&clip.clip_id) {
            visual_intervals.push((clip.start_us, clip.start_us.saturating_add(clip.duration_us)));
        }
    }
    for seq in &comp.image_sequencers {
        if !comp.clip_is_disabled(&seq.instance_id) {
            visual_intervals.push((seq.start_us, seq.start_us.saturating_add(seq.duration_us)));
        }
    }
    let merged_visuals = merge_intervals(visual_intervals);

    let audio_intervals = merge_intervals(
        comp.audio_clips
            .iter()
            .filter(|clip| !comp.clip_is_disabled(&clip.clip_id))
            .map(|clip| (clip.start_us, clip.start_us.saturating_add(clip.duration_us)))
            .collect(),
    );

    let mut visual_gaps = Vec::new();
    for (audio_start, audio_end) in audio_intervals {
        let mut cursor = audio_start;
        for &(vis_start, vis_end) in &merged_visuals {
            if vis_end <= cursor {
                continue;
            }
            if vis_start >= audio_end {
                break;
            }
            if vis_start > cursor {
                let gap = vis_start - cursor;
                if gap >= VISUAL_GAP_AUDIT_THRESHOLD_US {
                    visual_gaps.push(VisualGapFinding {
                        start_tc: format_timecode_us(cursor),
                        end_tc: format_timecode_us(vis_start),
                        duration_seconds: us_to_secs_rounded(gap),
                    });
                }
            }
            cursor = cursor.max(vis_end);
            if cursor >= audio_end {
                break;
            }
        }
        if audio_end > cursor {
            let gap = audio_end - cursor;
            if gap >= VISUAL_GAP_AUDIT_THRESHOLD_US {
                visual_gaps.push(VisualGapFinding {
                    start_tc: format_timecode_us(cursor),
                    end_tc: format_timecode_us(audio_end),
                    duration_seconds: us_to_secs_rounded(gap),
                });
            }
        }
    }

    let used_asset_count = comp
        .assets
        .iter()
        .filter(|asset| project_usage.get(&asset.asset_id).copied().unwrap_or(0) > 0)
        .count();
    let unused_asset_count = comp.assets.len().saturating_sub(used_asset_count);

    RhythmAudit {
        long_static_holds,
        visual_gaps,
        used_asset_count,
        unused_asset_count,
    }
}

fn merge_intervals(mut intervals: Vec<(i64, i64)>) -> Vec<(i64, i64)> {
    intervals.retain(|(start, end)| end > start);
    intervals.sort_by_key(|&(start, _)| start);
    let mut merged: Vec<(i64, i64)> = Vec::new();
    for (start, end) in intervals {
        if let Some(last) = merged.last_mut()
            && start <= last.1
        {
            last.1 = last.1.max(end);
        } else {
            merged.push((start, end));
        }
    }
    merged
}

fn render_timeline_summary_markdown(
    ctx: &ExportedEditingContext,
    catalog: &ExportedMediaCatalog,
) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "# Contexte de montage — {}\n\n",
        ctx.project_title
    ));
    out.push_str(&format!(
        "- **Dossier projet** : `project/{}/`\n- **projectId** : `{}`\n- **Chronologies** : {}\n- **Chutier média** : {} élément(s) ({} utilisé(s), {} inutilisé(s))\n- **Planche-contact visuelle** : {}\n\n",
        ctx.folder_id,
        ctx.project_id,
        ctx.compositions.len(),
        catalog.total_assets,
        catalog.used_assets,
        catalog.unused_assets,
        if catalog.contact_sheet_generated {
            "`docs/gemini_bridge/context/contact-sheet.jpg` (repères `#01`, `#02`…)"
        } else {
            "aucune image locale disponible pour la planche-contact"
        }
    ));

    if ctx.compositions.is_empty() {
        out.push_str("Aucune chronologie n’est encore enregistrée dans le Studio pour ce projet.\n");
        return out;
    }

    for (idx, comp) in ctx.compositions.iter().enumerate() {
        let fps = if comp.fps_den > 0 {
            f64::from(comp.fps_num) / f64::from(comp.fps_den)
        } else {
            30.0
        };
        out.push_str(&format!(
            "## {}. {} (`{}`)\n\n",
            idx + 1,
            comp.name,
            comp.composition_id
        ));
        out.push_str(&format!(
            "- **Format** : {}×{} · {:.2} i/s · Durée `{}` ({:.1} s) · Moteur : {}\n",
            comp.width,
            comp.height,
            fps,
            comp.duration_tc,
            comp.duration_seconds,
            comp.render_engine
        ));
        out.push_str(&format!(
            "- **Contenu** : {} piste(s), {} visuel(s), {} texte(s), {} audio(s), {} marqueur(s)\n\n",
            comp.tracks.len(),
            comp.visual_clips.len(),
            comp.text_clips.len(),
            comp.audio_clips.len(),
            comp.markers.len()
        ));

        out.push_str("### Audit de rythme automatique\n\n");
        if comp.rhythm_audit.long_static_holds.is_empty()
            && comp.rhythm_audit.visual_gaps.is_empty()
        {
            out.push_str("- Aucun plan fixe >= 15 s ni trou visuel >= 3 s détecté.\n");
        } else {
            for hold in comp.rhythm_audit.long_static_holds.iter().take(15) {
                out.push_str(&format!(
                    "- **Plan fixe long ({:.1} s)** : `{}` -> `{}` (`{}`)\n",
                    hold.duration_seconds, hold.start_tc, hold.end_tc, hold.asset_name
                ));
            }
            for gap in comp.rhythm_audit.visual_gaps.iter().take(15) {
                out.push_str(&format!(
                    "- **Trou visuel sur audio ({:.1} s)** : `{}` -> `{}`\n",
                    gap.duration_seconds, gap.start_tc, gap.end_tc
                ));
            }
        }
        if comp.rhythm_audit.unused_asset_count > 0 {
            out.push_str(&format!(
                "- **Médias non encore posés** : {} fichier(s) disponible(s) dans le chutier.\n",
                comp.rhythm_audit.unused_asset_count
            ));
        }
        out.push('\n');

        if !comp.markers.is_empty() {
            out.push_str("### Marqueurs timeline\n\n");
            for marker in comp.markers.iter().take(40) {
                out.push_str(&format!("- `{}` — {}\n", marker.timecode, marker.label));
            }
            out.push('\n');
        }

        if !comp.timed_passages.is_empty() {
            out.push_str("### Passages horodatés (narration)\n\n");
            for passage in comp.timed_passages.iter().take(80) {
                out.push_str(&format!(
                    "- `{}` -> `{}` : {}\n",
                    passage.start_tc,
                    passage.end_tc,
                    passage.text.replace('\n', " ")
                ));
            }
            out.push('\n');
        } else if let Some(script) = comp.script.as_ref() {
            out.push_str("### Script du montage\n\n");
            let preview: String = script.chars().take(4000).collect();
            out.push_str(&preview);
            if script.chars().count() > 4000 {
                out.push_str("\n… (voir `timeline-snapshot.json` pour le texte intégral)");
            }
            out.push_str("\n\n");
        }

        if !comp.text_clips.is_empty() {
            out.push_str("### Titres & textes actuels\n\n");
            for clip in comp.text_clips.iter().take(40) {
                let single_line = clip.text.replace('\n', " / ");
                out.push_str(&format!(
                    "- `{}` -> `{}` [{}] : {}\n",
                    clip.start_tc, clip.end_tc, clip.track_name, single_line
                ));
            }
            if comp.text_clips.len() > 40 {
                out.push_str(&format!(
                    "- … et {} autre(s) texte(s) dans `timeline-snapshot.json`.\n",
                    comp.text_clips.len() - 40
                ));
            }
            out.push('\n');
        }
    }

    if !catalog.items.is_empty() {
        out.push_str("## Chutier média du projet (repères `contact-sheet.jpg`)\n\n");
        out.push_str("| Repère | Nom | Type | Détails | Utilisation |\n");
        out.push_str("|---|---|---|---|---|\n");
        for item in &catalog.items {
            let tag = item
                .contact_sheet_tag
                .as_deref()
                .map(|t| format!("`{t}`"))
                .unwrap_or_else(|| format!("#{:02}", item.index));
            let details = if item.kind == "audio" {
                format!("{:.1} s", item.duration_seconds)
            } else {
                format!("{}×{} ({:.1} s)", item.width, item.height, item.duration_seconds)
            };
            let usage = if item.used {
                format!("Utilisé ({}×)", item.usage_count)
            } else {
                "Inutilisé".to_owned()
            };
            out.push_str(&format!(
                "| {tag} | `{}` | {} | {} | {} |\n",
                item.name.replace('|', "\\|"),
                item.kind,
                details,
                usage
            ));
        }
        out.push('\n');
    }

    out
}

fn build_contact_sheet_jpeg(entries: &[(usize, &CompositionAsset)]) -> Result<Vec<u8>, String> {
    const COLS: u32 = 4;
    const CELL_W: u32 = 280;
    const CELL_H: u32 = 158;
    const PAD: u32 = 10;

    let count = entries.len() as u32;
    let cols = count.min(COLS).max(1);
    let rows = count.div_ceil(cols);
    let canvas_w = PAD + cols * (CELL_W + PAD);
    let canvas_h = PAD + rows * (CELL_H + PAD);

    let mut canvas = RgbImage::from_pixel(canvas_w, canvas_h, Rgb([18, 20, 26]));

    for (slot, (index_num, asset)) in entries.iter().enumerate() {
        let col = (slot as u32) % cols;
        let row = (slot as u32) / cols;
        let x0 = PAD + col * (CELL_W + PAD);
        let y0 = PAD + row * (CELL_H + PAD);

        // Cell backdrop + crisp 1px border
        fill_rect(&mut canvas, x0, y0, CELL_W, CELL_H, Rgb([28, 31, 40]));
        stroke_rect(&mut canvas, x0, y0, CELL_W, CELL_H, Rgb([54, 58, 72]));

        if let Ok(img) = image::open(&asset.path) {
            let inner_w = CELL_W.saturating_sub(2);
            let inner_h = CELL_H.saturating_sub(2);
            let resized = img.resize(inner_w, inner_h, FilterType::Triangle).to_rgb8();
            let ox = x0 + 1 + (inner_w.saturating_sub(resized.width())) / 2;
            let oy = y0 + 1 + (inner_h.saturating_sub(resized.height())) / 2;
            overlay(&mut canvas, &resized, i64::from(ox), i64::from(oy));
        }

        // Top-left numbered badge `#01` .. `#32`
        let badge_text = format!("#{index_num:02}");
        let badge_w = 54;
        let badge_h = 24;
        let bx = x0 + 6;
        let by = y0 + 6;
        fill_rect(&mut canvas, bx, by, badge_w, badge_h, Rgb([14, 16, 22]));
        stroke_rect(&mut canvas, bx, by, badge_w, badge_h, Rgb([56, 224, 196]));
        draw_bitmap_label(&mut canvas, bx + 8, by + 5, &badge_text, Rgb([244, 248, 252]));
    }

    let mut out = Vec::new();
    DynamicImage::ImageRgb8(canvas)
        .write_to(&mut Cursor::new(&mut out), ImageFormat::Jpeg)
        .map_err(|error| format!("Encodage JPEG de la planche-contact impossible : {error}"))?;
    Ok(out)
}

fn fill_rect(img: &mut RgbImage, x0: u32, y0: u32, w: u32, h: u32, color: Rgb<u8>) {
    let max_x = (x0 + w).min(img.width());
    let max_y = (y0 + h).min(img.height());
    for y in y0..max_y {
        for x in x0..max_x {
            img.put_pixel(x, y, color);
        }
    }
}

fn stroke_rect(img: &mut RgbImage, x0: u32, y0: u32, w: u32, h: u32, color: Rgb<u8>) {
    if w == 0 || h == 0 {
        return;
    }
    let max_x = (x0 + w - 1).min(img.width().saturating_sub(1));
    let max_y = (y0 + h - 1).min(img.height().saturating_sub(1));
    for x in x0..=max_x {
        img.put_pixel(x, y0, color);
        img.put_pixel(x, max_y, color);
    }
    for y in y0..=max_y {
        img.put_pixel(x0, y, color);
        img.put_pixel(max_x, y, color);
    }
}

fn draw_bitmap_label(img: &mut RgbImage, start_x: u32, start_y: u32, text: &str, color: Rgb<u8>) {
    let mut cursor_x = start_x;
    for ch in text.chars() {
        let glyph = bitmap_glyph_5x7(ch);
        for (row_idx, row_bits) in glyph.iter().enumerate() {
            for col_idx in 0..5u32 {
                if (row_bits & (1 << (4 - col_idx))) != 0 {
                    // 2x scale for crisp vision legibility
                    let px = cursor_x + col_idx * 2;
                    let py = start_y + (row_idx as u32) * 2;
                    fill_rect(img, px, py, 2, 2, color);
                }
            }
        }
        cursor_x += 12;
    }
}

fn bitmap_glyph_5x7(ch: char) -> [u8; 7] {
    match ch {
        '#' => [0b01010, 0b11111, 0b01010, 0b01010, 0b11111, 0b01010, 0b00000],
        '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        '3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b01110, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001, 0b01110],
        _ => [0; 7],
    }
}

fn select_base_composition<'a>(
    existing: &'a [Composition],
    requested: Option<&str>,
) -> Option<&'a Composition> {
    if let Some(target) = requested.map(str::trim).filter(|s| !s.is_empty())
        && let Some(found) = existing.iter().find(|comp| {
            comp.composition_id == target || comp.name.eq_ignore_ascii_case(target)
        })
    {
        return Some(found);
    }
    existing.first()
}

fn unique_chronology_name(existing: &[Composition], raw_title: &str) -> String {
    let trimmed = raw_title.trim();
    let candidate = if trimmed.to_ascii_lowercase().contains("gemini") {
        trimmed.to_owned()
    } else {
        format!("Gemini - {trimmed}")
    };
    let base: String = candidate.chars().take(180).collect();
    if !existing.iter().any(|comp| comp.name.eq_ignore_ascii_case(&base)) {
        return base;
    }
    for n in 2..=99 {
        let next = format!("{base} ({n})");
        if !existing.iter().any(|comp| comp.name.eq_ignore_ascii_case(&next)) {
            return next;
        }
    }
    format!("{base} ({})", &uuid::Uuid::new_v4().simple().to_string()[..6])
}

fn find_or_create_proposal_track(
    comp: &mut Composition,
    requested_name: &str,
) -> Result<String, String> {
    let clean_name: String = requested_name.trim().chars().take(80).collect();
    let clean_name = if clean_name.is_empty() {
        "Piste Gemini".to_owned()
    } else {
        clean_name
    };
    if let Some(existing) = comp.tracks.iter().find(|track| {
        track.name.eq_ignore_ascii_case(&clean_name) && comp.track_accepts_motion_brick(&track.track_id)
    }) {
        return Ok(existing.track_id.clone());
    }
    let track_id = comp
        .add_track()
        .ok_or_else(crate::editing_studio::track_limit_reached_message)?;
    if let Some(track) = comp.tracks.iter_mut().find(|t| t.track_id == track_id) {
        *track = CompositionTrack {
            track_id: track.track_id.clone(),
            name: clean_name,
            locked: false,
            visible: true,
            muted: false,
        };
    }
    Ok(track_id)
}

fn resolve_asset_reference(
    comp_assets: &[CompositionAsset],
    catalog_assets: &[CompositionAsset],
    reference: &str,
    expected_kind: CompositionAssetKind,
) -> Option<CompositionAsset> {
    let trimmed = reference.trim();
    if trimmed.is_empty() {
        return None;
    }
    // 1. Contact-sheet / catalog 1-based index (`#01`, `#1`, or `1`)
    let numeric_candidate = trimmed.strip_prefix('#').unwrap_or(trimmed);
    if !numeric_candidate.is_empty()
        && numeric_candidate.bytes().all(|b| b.is_ascii_digit())
        && let Ok(index_one_based) = numeric_candidate.parse::<usize>()
        && index_one_based >= 1
        && let Some(asset) = catalog_assets.get(index_one_based - 1)
        && asset.kind == expected_kind
    {
        return Some(asset.clone());
    }
    // 2. Exact asset_id or exact filename across comp & catalog
    for pool in [comp_assets, catalog_assets] {
        if let Some(asset) = pool.iter().find(|asset| {
            asset.kind == expected_kind
                && (asset.asset_id == trimmed || asset.name.eq_ignore_ascii_case(trimmed))
        }) {
            return Some(asset.clone());
        }
    }
    // 3. Case-insensitive partial filename match
    let needle = trimmed.to_ascii_lowercase();
    for pool in [comp_assets, catalog_assets] {
        if let Some(asset) = pool.iter().find(|asset| {
            asset.kind == expected_kind && asset.name.to_ascii_lowercase().contains(&needle)
        }) {
            return Some(asset.clone());
        }
    }
    None
}

fn ensure_asset_present(comp: &mut Composition, asset: &CompositionAsset) {
    if !comp.assets.iter().any(|existing| existing.asset_id == asset.asset_id) {
        comp.assets.push(asset.clone());
    }
}

fn default_proposal_summary(proposal: &GeminiEditingProposal) -> String {
    let mut parts = Vec::new();
    if !proposal.text_clips.is_empty() {
        parts.push(format!("+{} titre(s)", proposal.text_clips.len()));
    }
    if !proposal.image_placements.is_empty() {
        parts.push(format!("+{} image(s)", proposal.image_placements.len()));
    }
    if !proposal.video_placements.is_empty() {
        parts.push(format!("+{} vidéo(s)", proposal.video_placements.len()));
    }
    if !proposal.markers.is_empty() {
        parts.push(format!("+{} marqueur(s)", proposal.markers.len()));
    }
    if parts.is_empty() {
        "Proposition vide".to_owned()
    } else {
        parts.join(" · ")
    }
}

fn load_imported_ledger(roots: &ProjectLocalRoots) -> ImportedProposalsLedger {
    let Ok(path) = roots.safe_project_subpath(IMPORTED_PROPOSALS_RECEIPT_RELATIVE) else {
        return ImportedProposalsLedger::default();
    };
    let Ok(bytes) = fs::read(path) else {
        return ImportedProposalsLedger::default();
    };
    serde_json::from_slice(&bytes).unwrap_or_default()
}

fn save_imported_ledger(
    roots: &ProjectLocalRoots,
    ledger: &ImportedProposalsLedger,
) -> Result<(), String> {
    let path = roots.safe_project_subpath(IMPORTED_PROPOSALS_RECEIPT_RELATIVE)?;
    let bytes = serde_json::to_vec_pretty(ledger)
        .map_err(|error| format!("Sérialisation du journal des propositions impossible : {error}"))?;
    write_bytes_atomic(&path, &bytes)
}

fn write_if_changed(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let incoming_sha = sha256_bytes(bytes);
    if path.is_file()
        && let Ok(existing_sha) = sha256_file(path)
        && existing_sha == incoming_sha
    {
        return Ok(());
    }
    write_bytes_atomic(path, bytes)
}

fn asset_kind_str(kind: CompositionAssetKind) -> &'static str {
    match kind {
        CompositionAssetKind::Image => "image",
        CompositionAssetKind::Video => "video",
        CompositionAssetKind::Audio => "audio",
    }
}

fn us_to_secs_rounded(us: i64) -> f64 {
    ((us.max(0) as f64 / 1_000_000.0) * 1000.0).round() / 1000.0
}

fn secs_to_us(secs: f64) -> i64 {
    (secs.max(0.0) * 1_000_000.0).round() as i64
}

fn format_timecode_us(us: i64) -> String {
    let total_ms = us.max(0) / 1_000;
    let ms = total_ms % 1_000;
    let total_secs = total_ms / 1_000;
    let secs = total_secs % 60;
    let mins = (total_secs / 60) % 60;
    let hours = total_secs / 3600;
    if hours > 0 {
        format!("{hours:02}:{mins:02}:{secs:02}.{ms:03}")
    } else {
        format!("{mins:02}:{secs:02}.{ms:03}")
    }
}

#[cfg(test)]
mod tests {
    use super::{
        EDITING_CONTEXT_SUBDIR, EDITING_PROPOSALS_SUBDIR, PROPOSAL_FORMAT,
        export_editing_context_from_compositions, import_proposal_with_store,
        list_project_proposals_at,
    };
    use crate::editing_studio::{
        AudioClip, AudioClipKind, Composition, CompositionAsset, CompositionAssetKind, ImageClip,
        StudioStore,
    };
    use crate::google_drive::scope::{ProjectLocalRoots, sha256_file};
    use crate::storage::Database;
    use image::{ImageFormat, Rgb, RgbImage};
    use rusqlite::Connection;
    use std::fs;
    use std::path::Path;

    fn test_studio_store(root: &Path) -> (ProjectLocalRoots, StudioStore) {
        let project_root = root.join("project");
        let project_dir = project_root.join("00000016");
        fs::create_dir_all(&project_dir).unwrap();
        fs::write(
            project_dir.join("Info.md"),
            "# Fixture\n\n- Identifiant local du dossier : `00000016`\n- Titre exact du projet : Chevaline\n- Identifiant Studio (`projectId`) : `studio-chevaline`\n- Identifiant CapCut (`draftId`) :\n- État de la liaison : non vérifiée\n- Statut du projet : actif\n",
        )
        .unwrap();
        let canonical_project_root = project_root.canonicalize().unwrap();
        let db_path = root.join("studio-bridge-test.sqlite");
        let connection = Connection::open(&db_path).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE project_registry(folder_id TEXT,project_id TEXT,title TEXT,draft_id TEXT,archived INTEGER,link_status TEXT,observed_capcut_title TEXT,link_issue TEXT);
                 INSERT INTO project_registry VALUES('00000016','studio-chevaline','Chevaline',NULL,0,'missing',NULL,NULL);
                 CREATE TABLE app_settings(setting_key TEXT PRIMARY KEY,value_json TEXT NOT NULL,updated_at_ms INTEGER NOT NULL);
                 CREATE TABLE studio_compositions(composition_id TEXT PRIMARY KEY,project_id TEXT,revision INTEGER,payload_json TEXT,created_at_ms INTEGER,updated_at_ms INTEGER);
                 CREATE TABLE studio_design_frames(frame_id TEXT PRIMARY KEY,project_id TEXT NOT NULL,clip_id TEXT,duration_us INTEGER);",
            )
            .unwrap();
        let store = StudioStore {
            database: Database { connection },
            desktop_root: root.to_path_buf(),
            canonical_project_root: Some(canonical_project_root),
        };
        let roots = ProjectLocalRoots {
            folder_id: "00000016".to_owned(),
            project_id: "studio-chevaline".to_owned(),
            project_title: "Chevaline".to_owned(),
            project_dir: project_dir.canonicalize().unwrap(),
            media_dir: None,
        };
        (roots, store)
    }

    #[test]
    fn exports_lightweight_editing_context_rhythm_audit_and_contact_sheet_idempotently() {
        let root = std::env::temp_dir().join(format!(
            "track-gdrive-bridge-ctx-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let (roots, _store) = test_studio_store(&root);

        let img_a_path = root.join("montagne.png");
        let img_b_path = root.join("foret.png");
        RgbImage::from_pixel(320, 180, Rgb([40, 110, 180]))
            .save_with_format(&img_a_path, ImageFormat::Png)
            .unwrap();
        RgbImage::from_pixel(320, 180, Rgb([35, 130, 75]))
            .save_with_format(&img_b_path, ImageFormat::Png)
            .unwrap();

        let mut comp = Composition::blank("studio-chevaline", "Chronologie 01");
        comp.assets = vec![
            CompositionAsset {
                asset_id: "img-a".into(),
                kind: CompositionAssetKind::Image,
                name: "pixabay-montagne.png".into(),
                path: img_a_path.display().to_string(),
                sha256: "a".repeat(64),
                duration_us: 1_000_000,
                width: 320,
                height: 180,
                fps_num: 0,
                fps_den: 1,
                waveform_path: None,
            },
            CompositionAsset {
                asset_id: "img-b".into(),
                kind: CompositionAssetKind::Image,
                name: "pixabay-foret.png".into(),
                path: img_b_path.display().to_string(),
                sha256: "b".repeat(64),
                duration_us: 1_000_000,
                width: 320,
                height: 180,
                fps_num: 0,
                fps_den: 1,
                waveform_path: None,
            },
            CompositionAsset {
                asset_id: "aud-1".into(),
                kind: CompositionAssetKind::Audio,
                name: "narration-v2-duo.mp3".into(),
                path: root.join("narration.mp3").display().to_string(),
                sha256: "c".repeat(64),
                duration_us: 30_000_000,
                width: 0,
                height: 0,
                fps_num: 0,
                fps_den: 1,
                waveform_path: None,
            },
        ];
        // 20-second static hold triggers long_static_holds; 10s uncovered audio triggers visual_gaps
        comp.image_clips.push(ImageClip {
            clip_id: "clip-img-1".into(),
            asset_id: "img-a".into(),
            track_id: "track-1".into(),
            start_us: 0,
            duration_us: 20_000_000,
            design_frame_id: None,
            scene_id: None,
            auto_timing: false,
        });
        comp.audio_clips.push(AudioClip {
            clip_id: "clip-aud-1".into(),
            asset_id: "aud-1".into(),
            track_id: "track-1".into(),
            kind: AudioClipKind::Voiceover,
            start_us: 0,
            source_in_us: 0,
            duration_us: 30_000_000,
            gain: 1.0,
            fade_in_us: 0,
            fade_out_us: 0,
            narration_text: "Introduction de l’affaire.".into(),
            voiceover_generation: None,
        });

        export_editing_context_from_compositions(&roots, &[comp.clone()], true).unwrap();
        let ctx_dir = roots.project_dir.join(EDITING_CONTEXT_SUBDIR);
        let snap_path = ctx_dir.join("timeline-snapshot.json");
        let summary_path = ctx_dir.join("timeline-summary.md");
        let catalog_path = ctx_dir.join("media-catalog.json");
        let sheet_path = ctx_dir.join("contact-sheet.jpg");

        assert!(snap_path.is_file());
        assert!(summary_path.is_file());
        assert!(catalog_path.is_file());
        assert!(sheet_path.is_file());

        let summary = fs::read_to_string(&summary_path).unwrap();
        assert!(summary.contains("Plan fixe long (20.0 s)"));
        assert!(summary.contains("Trou visuel sur audio (10.0 s)"));
        assert!(summary.contains("`#01`"));
        assert!(summary.contains("`#02`"));
        assert!(summary.contains("Inutilisé"));

        let sha_before = sha256_file(&snap_path).unwrap();
        export_editing_context_from_compositions(&roots, &[comp], true).unwrap();
        assert_eq!(sha256_file(&snap_path).unwrap(), sha_before);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn imports_gemini_proposal_non_destructively_into_new_chronology() {
        let root = std::env::temp_dir().join(format!(
            "track-gdrive-bridge-prop-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let (roots, mut store) = test_studio_store(&root);

        let mut base = Composition::blank("studio-chevaline", "Chronologie 01");
        base.assets.push(CompositionAsset {
            asset_id: "img-montagne".into(),
            kind: CompositionAssetKind::Image,
            name: "pixabay-montagne.jpg".into(),
            path: root.join("pixabay-montagne.jpg").display().to_string(),
            sha256: "a".repeat(64),
            duration_us: 1_000_000,
            width: 1920,
            height: 1080,
            fps_num: 0,
            fps_den: 1,
            waveform_path: None,
        });
        let saved_base = store.save_composition(&base).unwrap();

        let prop_dir = roots.project_dir.join(EDITING_PROPOSALS_SUBDIR);
        fs::create_dir_all(&prop_dir).unwrap();
        let proposal_json = serde_json::json!({
            "format": PROPOSAL_FORMAT,
            "schema_version": 1,
            "title": "Titres & B-roll Acte 1",
            "summary": "Ajout des dates clés et du premier plan montagne",
            "markers": [
                { "time_seconds": 5.0, "label": "Arrivée sur la route forestière" }
            ],
            "text_clips": [
                {
                    "track_name": "Titres & indices",
                    "start_seconds": 2.0,
                    "duration_seconds": 4.0,
                    "text": "5 SEPTEMBRE 2012 · CHEVALINE",
                    "font_size_px": 54.0,
                    "color_hex": "#FFFFFF",
                    "background_color_hex": "#12151C",
                    "bold": true
                }
            ],
            "image_placements": [
                {
                    "track_name": "B-roll Gemini",
                    "asset_ref": "#01",
                    "start_seconds": 0.0,
                    "duration_seconds": 6.5
                }
            ]
        });
        fs::write(
            prop_dir.join("acte1-titres.json"),
            serde_json::to_vec_pretty(&proposal_json).unwrap(),
        )
        .unwrap();

        let discovered = list_project_proposals_at(&roots).unwrap();
        assert_eq!(discovered.len(), 1);
        assert!(!discovered[0].already_imported);
        assert_eq!(discovered[0].text_clip_count, 1);
        assert_eq!(discovered[0].image_placement_count, 1);

        let receipt =
            import_proposal_with_store(&roots, &mut store, "acte1-titres.json").unwrap();
        assert_eq!(receipt.markers_added, 1);
        assert_eq!(receipt.text_clips_added, 1);
        assert_eq!(receipt.image_clips_added, 1);
        assert!(receipt.skipped_notes.is_empty());

        let all = store.list_compositions("studio-chevaline").unwrap();
        assert_eq!(all.len(), 2);
        // Primary chronology remains completely untouched
        let original = all
            .iter()
            .find(|c| c.composition_id == saved_base.composition_id)
            .unwrap();
        assert!(original.text_clips.is_empty());
        assert!(original.image_clips.is_empty());
        // New chronology carries the Gemini proposal
        let imported = all
            .iter()
            .find(|c| c.composition_id == receipt.composition_id)
            .unwrap();
        assert_eq!(imported.text_clips.len(), 1);
        assert_eq!(imported.image_clips.len(), 1);
        assert_eq!(imported.timeline_markers.len(), 1);

        let after_discovered = list_project_proposals_at(&roots).unwrap();
        assert!(after_discovered[0].already_imported);

        let _ = fs::remove_dir_all(&root);
    }
}
