//! Synchronisation et remplacement atomique des médias d'une composition.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::composition::{
    Composition, CompositionAsset, CompositionAssetKind, CompositionAssetMediaMetadata,
    generate_waveform, inspect_composition_asset_media, inspect_svg_composition_asset_media,
};
use super::media::hash_file;
use super::store::StudioStore;

const MAX_ASSET_BYTES: u64 = 8 * 1024 * 1024 * 1024;
const PROJECT_MEDIA_SUBDIRS: &[&str] = &[
    "visuals/archives",
    "visuals/diagrams",
    "visuals/cards",
    "visuals",
    "audio",
    "media",
    "sources",
];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct AssetReplaceReport {
    pub project_id: String,
    pub composition_id: String,
    pub revision: u64,
    pub asset_id: String,
    pub name: String,
    pub old_sha256: String,
    pub new_sha256: String,
    pub path: String,
    pub source_path: String,
    pub changed: bool,
    pub referencing_clip_count: usize,
    pub first_clip_start_us: Option<i64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct AssetSyncItem {
    pub asset_id: String,
    pub name: String,
    pub status: String,
    pub old_sha256: String,
    pub new_sha256: String,
    pub source_path: String,
    pub path: String,
    pub first_clip_start_us: Option<i64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct AssetSyncReport {
    pub project_id: String,
    pub composition_id: String,
    pub revision: u64,
    pub dry_run: bool,
    pub scanned_count: usize,
    pub updated_count: usize,
    pub up_to_date_count: usize,
    pub unlinked_count: usize,
    pub warnings: Vec<String>,
    pub first_focus_timecode_us: Option<i64>,
    pub items: Vec<AssetSyncItem>,
}

pub fn replace_composition_asset_from_store(
    store: &mut StudioStore,
    project_id: &str,
    composition_id: &str,
    expected_revision: Option<u64>,
    asset_id: &str,
    new_source_path: &Path,
    expected_sha256: Option<&str>,
) -> Result<AssetReplaceReport, String> {
    let project = store.active_project(project_id)?;
    if project.archived {
        return Err("Un média ne peut pas être remplacé dans un projet archivé.".into());
    }
    let mut comp = load_composition_checked(store, project_id, composition_id, expected_revision)?;
    let asset_index = comp
        .assets
        .iter()
        .position(|asset| asset.asset_id == asset_id)
        .ok_or_else(|| format!("Média introuvable dans la composition : {asset_id}"))?;

    let canonical_source = canonical_readable_file(new_source_path)?;
    let source_hash = hash_file(&canonical_source)?;
    if let Some(expected) = expected_sha256.filter(|value| !value.trim().is_empty())
        && !source_hash.eq_ignore_ascii_case(expected.trim())
    {
        return Err(format!(
            "Empreinte SHA-256 inattendue pour {}: attendu {}, obtenu {source_hash}.",
            canonical_source.display(),
            expected.trim()
        ));
    }

    let kind = comp.assets[asset_index].kind;
    let old_sha256 = comp.assets[asset_index].sha256.clone();
    let assets_dir = composition_assets_dir(store, project_id, composition_id)?;
    let (referencing_clip_count, first_clip_start_us) = clip_references(&comp, asset_id);

    let changed = !old_sha256.eq_ignore_ascii_case(&source_hash)
        || !Path::new(&comp.assets[asset_index].path).is_file()
        || comp.assets[asset_index].source_path.as_deref()
            != Some(canonical_source.to_string_lossy().as_ref());

    if changed {
        apply_asset_replacement(
            &mut comp.assets[asset_index],
            &canonical_source,
            &source_hash,
            &assets_dir,
            kind,
        )?;
        comp = store.save_composition(&comp)?;
    }

    let updated = &comp.assets[asset_index];
    Ok(AssetReplaceReport {
        project_id: project_id.to_owned(),
        composition_id: composition_id.to_owned(),
        revision: comp.revision,
        asset_id: updated.asset_id.clone(),
        name: updated.name.clone(),
        old_sha256,
        new_sha256: updated.sha256.clone(),
        path: updated.path.clone(),
        source_path: canonical_source.to_string_lossy().into_owned(),
        changed,
        referencing_clip_count,
        first_clip_start_us,
    })
}

pub fn sync_composition_assets_from_store(
    store: &mut StudioStore,
    project_id: &str,
    composition_id: &str,
    expected_revision: Option<u64>,
    match_by_name: bool,
    dry_run: bool,
) -> Result<AssetSyncReport, String> {
    let project = store.active_project(project_id)?;
    if !dry_run && project.archived {
        return Err("Un média ne peut pas être synchronisé dans un projet archivé.".into());
    }
    let mut comp = load_composition_checked(store, project_id, composition_id, expected_revision)?;
    let assets_dir = composition_assets_dir(store, project_id, composition_id)?;
    let project_media_roots = resolve_project_media_roots(store, project_id);

    let scanned_count = comp.assets.len();
    let mut updated_count = 0usize;
    let mut up_to_date_count = 0usize;
    let mut unlinked_count = 0usize;
    let mut warnings = Vec::new();
    let mut first_focus_timecode_us: Option<i64> = None;
    let mut items = Vec::new();

    for index in 0..comp.assets.len() {
        let asset_id = comp.assets[index].asset_id.clone();
        let asset_name = comp.assets[index].name.clone();
        let old_sha256 = comp.assets[index].sha256.clone();
        let old_path = comp.assets[index].path.clone();
        let kind = comp.assets[index].kind;

        let candidate = match resolve_candidate_source(
            &comp.assets[index],
            match_by_name,
            &project_media_roots,
            &mut warnings,
        ) {
            Some(path) => path,
            None => {
                unlinked_count += 1;
                continue;
            }
        };

        let source_hash = match hash_file(&candidate) {
            Ok(hash) => hash,
            Err(error) => {
                warnings.push(format!("{asset_name}: {error}"));
                unlinked_count += 1;
                continue;
            }
        };

        let internal_ok = Path::new(&old_path).is_file()
            && hash_file(Path::new(&old_path))
                .map(|existing| existing.eq_ignore_ascii_case(&source_hash))
                .unwrap_or(false);
        let up_to_date = old_sha256.eq_ignore_ascii_case(&source_hash) && internal_ok;

        if up_to_date {
            up_to_date_count += 1;
            continue;
        }

        let (_, first_clip_start_us) = clip_references(&comp, &asset_id);
        if let Some(tc) = first_clip_start_us {
            first_focus_timecode_us = Some(
                first_focus_timecode_us
                    .map(|current| current.min(tc))
                    .unwrap_or(tc),
            );
        }

        if dry_run {
            items.push(AssetSyncItem {
                asset_id,
                name: asset_name,
                status: "would_update".to_owned(),
                old_sha256,
                new_sha256: source_hash,
                source_path: candidate.to_string_lossy().into_owned(),
                path: old_path,
                first_clip_start_us,
            });
            continue;
        }

        apply_asset_replacement(
            &mut comp.assets[index],
            &candidate,
            &source_hash,
            &assets_dir,
            kind,
        )?;
        updated_count += 1;
        items.push(AssetSyncItem {
            asset_id,
            name: comp.assets[index].name.clone(),
            status: "updated".to_owned(),
            old_sha256,
            new_sha256: comp.assets[index].sha256.clone(),
            source_path: candidate.to_string_lossy().into_owned(),
            path: comp.assets[index].path.clone(),
            first_clip_start_us,
        });
    }

    if !dry_run && updated_count > 0 {
        comp = store.save_composition(&comp)?;
    }

    Ok(AssetSyncReport {
        project_id: project_id.to_owned(),
        composition_id: composition_id.to_owned(),
        revision: comp.revision,
        dry_run,
        scanned_count,
        updated_count,
        up_to_date_count,
        unlinked_count,
        warnings,
        first_focus_timecode_us,
        items,
    })
}

fn load_composition_checked(
    store: &StudioStore,
    project_id: &str,
    composition_id: &str,
    expected_revision: Option<u64>,
) -> Result<Composition, String> {
    let comp = store
        .list_compositions(project_id)?
        .into_iter()
        .find(|item| item.composition_id == composition_id)
        .ok_or_else(|| format!("Composition introuvable : {composition_id}"))?;
    if let Some(expected) = expected_revision
        && comp.revision != expected
    {
        return Err(format!(
            "Conflit de révision sur la composition {composition_id}: attendu {expected}, actuel {}.",
            comp.revision
        ));
    }
    Ok(comp)
}

fn canonical_readable_file(path: &Path) -> Result<PathBuf, String> {
    let canonical = path
        .canonicalize()
        .map_err(|error| format!("Média source inaccessible ({}): {error}", path.display()))?;
    if !canonical.is_file() {
        return Err(format!(
            "Le média source doit être un fichier : {}",
            canonical.display()
        ));
    }
    let meta = fs::metadata(&canonical)
        .map_err(|error| format!("Impossible de lire la taille du média : {error}"))?;
    if meta.len() == 0 || meta.len() > MAX_ASSET_BYTES {
        return Err("La taille du média doit être comprise entre 1 octet et 8 Gio.".into());
    }
    Ok(canonical)
}

fn composition_assets_dir(
    store: &StudioStore,
    project_id: &str,
    composition_id: &str,
) -> Result<PathBuf, String> {
    let dir = store
        .desktop_root
        .join("editing-studio")
        .join(project_id)
        .join("compositions")
        .join(composition_id)
        .join("assets");
    fs::create_dir_all(&dir)
        .map_err(|error| format!("Impossible de préparer le dossier des médias : {error}"))?;
    Ok(dir)
}

fn apply_asset_replacement(
    asset: &mut CompositionAsset,
    canonical_source: &Path,
    source_hash: &str,
    assets_dir: &Path,
    kind: CompositionAssetKind,
) -> Result<(), String> {
    let extension = canonical_source
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let inspected = if kind == CompositionAssetKind::Image && extension == "svg" {
        inspect_svg_composition_asset_media(canonical_source)?
    } else {
        inspect_composition_asset_media(canonical_source, kind)?
    };
    let CompositionAssetMediaMetadata {
        duration_us,
        width,
        height,
        fps_num,
        fps_den,
    } = inspected;

    let dest_name = if extension.is_empty() {
        asset.asset_id.clone()
    } else {
        format!("{}.{extension}", asset.asset_id)
    };
    let destination = assets_dir.join(&dest_name);
    let staging = assets_dir.join(format!(
        "{}.{}.staging",
        asset.asset_id,
        uuid::Uuid::new_v4()
    ));

    fs::copy(canonical_source, &staging)
        .map_err(|error| format!("Impossible de copier le média vers le staging : {error}"))?;
    let staged_hash = hash_file(&staging)?;
    if !staged_hash.eq_ignore_ascii_case(source_hash) {
        let _ = fs::remove_file(&staging);
        return Err("Le média source a changé pendant la copie; remplacement annulé.".into());
    }

    if fs::rename(&staging, &destination).is_err() {
        fs::copy(&staging, &destination)
            .map_err(|error| format!("Impossible de remplacer le média interne : {error}"))?;
        let dest_hash = hash_file(&destination)?;
        let _ = fs::remove_file(&staging);
        if !dest_hash.eq_ignore_ascii_case(source_hash) {
            return Err("Vérification SHA-256 post-copie échouée.".into());
        }
    }

    let old_internal = PathBuf::from(&asset.path);
    if old_internal != destination && old_internal.is_file() {
        let _ = fs::remove_file(&old_internal);
    }

    let waveform_path = if kind == CompositionAssetKind::Audio {
        generate_waveform(&destination, assets_dir, &asset.asset_id).ok()
    } else {
        None
    };

    if let Some(file_name) = canonical_source.file_name().and_then(|n| n.to_str()) {
        asset.name = file_name.to_owned();
    }
    asset.path = destination.to_string_lossy().into_owned();
    asset.sha256 = staged_hash;
    asset.source_path = Some(canonical_source.to_string_lossy().into_owned());
    asset.duration_us = duration_us;
    asset.width = width;
    asset.height = height;
    asset.fps_num = fps_num;
    asset.fps_den = fps_den;
    asset.waveform_path = waveform_path;
    Ok(())
}

fn clip_references(comp: &Composition, asset_id: &str) -> (usize, Option<i64>) {
    let mut count = 0usize;
    let mut min_start: Option<i64> = None;
    for start_us in comp
        .video_clips
        .iter()
        .filter(|clip| clip.asset_id == asset_id)
        .map(|clip| clip.start_us)
        .chain(
            comp.image_clips
                .iter()
                .filter(|clip| clip.asset_id == asset_id)
                .map(|clip| clip.start_us),
        )
        .chain(
            comp.audio_clips
                .iter()
                .filter(|clip| clip.asset_id == asset_id)
                .map(|clip| clip.start_us),
        )
    {
        count += 1;
        min_start = Some(min_start.map(|cur| cur.min(start_us)).unwrap_or(start_us));
    }
    (count, min_start)
}

fn resolve_project_media_roots(store: &StudioStore, project_id: &str) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    let mut candidates = Vec::new();
    if let Ok(project) = store.active_project(project_id) {
        if let Some(canonical_root) = store.canonical_project_root.as_ref() {
            candidates.push(canonical_root.join(&project.folder_id));
        }
        if let Some(workspace_root) = store.desktop_root.parent().and_then(|p| p.parent()) {
            candidates.push(workspace_root.join("project").join(&project.folder_id));
        }
    }
    if let Some(workspace_root) = store.desktop_root.parent().and_then(|p| p.parent()) {
        candidates.push(workspace_root.join("project"));
    }
    for base in candidates {
        for sub in PROJECT_MEDIA_SUBDIRS {
            let dir = base.join(sub);
            if dir.is_dir() && !roots.contains(&dir) {
                roots.push(dir);
            }
        }
    }
    roots
}

fn resolve_candidate_source(
    asset: &CompositionAsset,
    match_by_name: bool,
    project_media_roots: &[PathBuf],
    warnings: &mut Vec<String>,
) -> Option<PathBuf> {
    if let Some(src) = asset.source_path.as_deref() {
        let path = PathBuf::from(src);
        if path.is_file() {
            return path.canonicalize().ok().or(Some(path));
        }
    }
    if !match_by_name {
        return None;
    }
    let target_lower = asset.name.to_ascii_lowercase();
    let mut matches = Vec::new();
    for root in project_media_roots {
        collect_matching_files(root, &target_lower, &mut matches);
    }
    matches.sort();
    matches.dedup();
    match matches.len() {
        0 => None,
        1 => Some(matches.remove(0)),
        _ => {
            warnings.push(format!(
                "ambiguous_name: '{}' correspond à {} fichiers distincts; ignoré par sécurité.",
                asset.name,
                matches.len()
            ));
            None
        }
    }
}

fn collect_matching_files(dir: &Path, target_lower: &str, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_matching_files(&path, target_lower, out);
        } else if path.is_file()
            && let Some(name) = path.file_name().and_then(|n| n.to_str())
            && name.to_ascii_lowercase() == target_lower
        {
            out.push(path.canonicalize().unwrap_or(path));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::composition::{ImageClip, import_composition_asset_with_id_from_store};

    fn write_tiny_png(path: &Path, rgb: [u8; 3]) {
        let mut img = image::RgbImage::new(2, 2);
        for pixel in img.pixels_mut() {
            *pixel = image::Rgb(rgb);
        }
        img.save(path).expect("save png");
    }

    fn setup_store_with_image_comp(dir: &Path) -> (StudioStore, String, String, String, PathBuf, String) {
        let desktop_root = dir.join("app").join("desktop");
        fs::create_dir_all(&desktop_root).expect("mkdir desktop");
        let mut store = StudioStore::from_root(&desktop_root).expect("open store");
        let project = crate::storage::ProjectRegistryProjection {
            folder_id: "00000001".to_owned(),
            project_id: format!("projet-{}", uuid::Uuid::new_v4()),
            title: "Test Sync".to_owned(),
            draft_id: None,
            archived: false,
            link_status: Default::default(),
            observed_capcut_title: None,
            link_issue: None,
        };
        store
            .database
            .ensure_local_quiz_test_project_registry(&project, &"0".repeat(64))
            .expect("ensure project");
        let comp = Composition::blank(&project.project_id, "Main");
        let src_png = dir.join("slide_01.png");
        write_tiny_png(&src_png, [255, 0, 0]);
        let asset_id = uuid::Uuid::new_v4().to_string();
        let asset = import_composition_asset_with_id_from_store(
            &store,
            &project.project_id,
            &comp.composition_id,
            &src_png,
            CompositionAssetKind::Image,
            &asset_id,
        )
        .expect("import asset");
        let mut comp = comp;
        let track_id = comp
            .tracks
            .first()
            .map(|t| t.track_id.clone())
            .unwrap_or_else(|| "visuals".to_owned());
        comp.assets.push(asset);
        comp.image_clips.push(ImageClip {
            clip_id: uuid::Uuid::new_v4().to_string(),
            asset_id: asset_id.clone(),
            track_id,
            start_us: 1_500_000,
            duration_us: 3_000_000,
            design_frame_id: None,
            scene_id: None,
            auto_timing: false,
        });
        let saved = store.save_composition(&comp).expect("save comp");
        (store, project.project_id, saved.composition_id, asset_id, src_png, project.folder_id)
    }

    #[test]
    fn replace_composition_asset_updates_bytes_hash_and_preserves_clip_links() {
        let dir = std::env::temp_dir().join(format!("vs1_rep_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).expect("mkdir");
        let (mut store, project_id, comp_id, asset_id, _src, _folder_id) =
            setup_store_with_image_comp(&dir);
        let new_png = dir.join("slide_01_v2.png");
        write_tiny_png(&new_png, [0, 255, 0]);

        let report = replace_composition_asset_from_store(
            &mut store,
            &project_id,
            &comp_id,
            Some(1),
            &asset_id,
            &new_png,
            None,
        )
        .expect("replace asset");

        assert!(report.changed);
        assert_eq!(report.revision, 2);
        assert_eq!(report.asset_id, asset_id);
        assert_ne!(report.old_sha256, report.new_sha256);
        assert_eq!(report.referencing_clip_count, 1);
        assert_eq!(report.first_clip_start_us, Some(1_500_000));

        let comp = store
            .list_compositions(&project_id)
            .expect("list")
            .into_iter()
            .find(|c| c.composition_id == comp_id)
            .expect("comp");
        assert_eq!(comp.image_clips.len(), 1);
        assert_eq!(comp.image_clips[0].asset_id, asset_id);
        assert_eq!(comp.assets[0].sha256, report.new_sha256);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sync_composition_assets_detects_modified_source_path_and_supports_dry_run() {
        let dir = std::env::temp_dir().join(format!("vs1_sync_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).expect("mkdir");
        let (mut store, project_id, comp_id, _asset_id, src_png, _folder_id) =
            setup_store_with_image_comp(&dir);

        write_tiny_png(&src_png, [0, 0, 255]);

        let dry = sync_composition_assets_from_store(
            &mut store,
            &project_id,
            &comp_id,
            None,
            false,
            true,
        )
        .expect("dry run");
        assert!(dry.dry_run);
        assert_eq!(dry.updated_count, 0);
        assert_eq!(dry.items.len(), 1);
        assert_eq!(dry.items[0].status, "would_update");
        assert_eq!(dry.revision, 1);

        let real = sync_composition_assets_from_store(
            &mut store,
            &project_id,
            &comp_id,
            Some(1),
            false,
            false,
        )
        .expect("real sync");
        assert_eq!(real.updated_count, 1);
        assert_eq!(real.revision, 2);
        assert_eq!(real.first_focus_timecode_us, Some(1_500_000));

        let second = sync_composition_assets_from_store(
            &mut store,
            &project_id,
            &comp_id,
            Some(2),
            false,
            false,
        )
        .expect("idempotent sync");
        assert_eq!(second.updated_count, 0);
        assert_eq!(second.up_to_date_count, 1);
        assert_eq!(second.revision, 2);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sync_composition_assets_matches_by_name_for_legacy_assets_without_source_path() {
        let dir = std::env::temp_dir().join(format!("vs1_name_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).expect("mkdir");
        let (mut store, project_id, comp_id, _asset_id, _src_png, folder_id) =
            setup_store_with_image_comp(&dir);

        let project_folder = dir.join("project").join(&folder_id);
        let visuals_dir = project_folder.join("visuals");
        fs::create_dir_all(&visuals_dir).expect("mkdir visuals");
        let retouched = visuals_dir.join("slide_01.png");
        write_tiny_png(&retouched, [12, 34, 56]);

        let mut comp = store
            .list_compositions(&project_id)
            .expect("list")
            .into_iter()
            .find(|c| c.composition_id == comp_id)
            .expect("comp");
        comp.assets[0].source_path = None;
        store.save_composition(&comp).expect("clear source_path");

        let synced = sync_composition_assets_from_store(
            &mut store,
            &project_id,
            &comp_id,
            None,
            true,
            false,
        )
        .expect("sync by name");
        assert_eq!(synced.updated_count, 1);
        assert!(synced.warnings.is_empty());

        let dup_dir = project_folder.join("visuals").join("cards");
        fs::create_dir_all(&dup_dir).expect("mkdir cards");
        write_tiny_png(&dup_dir.join("slide_01.png"), [99, 99, 99]);

        let mut comp2 = store
            .list_compositions(&project_id)
            .expect("list")
            .into_iter()
            .find(|c| c.composition_id == comp_id)
            .expect("comp2");
        comp2.assets[0].source_path = None;
        store.save_composition(&comp2).expect("clear source_path 2");

        let amb = sync_composition_assets_from_store(
            &mut store,
            &project_id,
            &comp_id,
            None,
            true,
            false,
        )
        .expect("ambiguous sync");
        assert_eq!(amb.updated_count, 0);
        assert_eq!(amb.unlinked_count, 1);
        assert!(amb.warnings.iter().any(|w| w.contains("ambiguous_name")));
        let _ = fs::remove_dir_all(&dir);
    }
}
