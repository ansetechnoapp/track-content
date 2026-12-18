use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

use super::composition::Composition;
use crate::workspace_leases::snapshots::{
    find_latest_active_checkpoint_for_composition, load_checkpoint_before_composition,
    mark_checkpoint_accepted,
};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TimelineDiffClipEntry {
    pub clip_id: String,
    pub kind: String,
    pub track_id: String,
    pub start_us: i64,
    pub duration_us: i64,
    pub label: String,
    pub change_kind: String,
    pub detail: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CompositionDiffSummary {
    pub added_clips: usize,
    pub removed_clips: usize,
    pub modified_clips: usize,
    pub added_transitions: usize,
    pub modified_grades: usize,
    pub total_changes: usize,
    pub summary_text: String,
    pub entries: Vec<TimelineDiffClipEntry>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AgentCheckpointDiffReport {
    pub ok: bool,
    pub has_active_checkpoint: bool,
    pub checkpoint_id: Option<String>,
    pub owner_label: Option<String>,
    pub diff: CompositionDiffSummary,
}

#[derive(Clone, Debug)]
struct ClipSnap {
    kind: &'static str,
    track_id: String,
    start_us: i64,
    duration_us: i64,
    label: String,
    text_sig: String,
}

fn resolve_asset_label(
    asset_names: &std::collections::HashMap<&str, &str>,
    asset_id: &str,
) -> String {
    asset_names
        .get(asset_id)
        .copied()
        .unwrap_or(asset_id)
        .to_string()
}

fn collect_clip_snaps(comp: &Composition) -> BTreeMap<String, ClipSnap> {
    let mut asset_names = std::collections::HashMap::with_capacity(comp.assets.len());
    for asset in &comp.assets {
        let trimmed = asset.name.trim();
        let label = if !trimmed.is_empty() {
            trimmed
        } else {
            std::path::Path::new(&asset.path)
                .file_name()
                .and_then(|n| n.to_str())
                .filter(|s| !s.is_empty())
                .unwrap_or(asset.asset_id.as_str())
        };
        asset_names.insert(asset.asset_id.as_str(), label);
    }

    let mut map = BTreeMap::new();
    for c in &comp.video_clips {
        map.insert(
            c.clip_id.clone(),
            ClipSnap {
                kind: "video",
                track_id: c.track_id.clone(),
                start_us: c.start_us,
                duration_us: c.duration_us,
                label: resolve_asset_label(&asset_names, &c.asset_id),
                text_sig: String::new(),
            },
        );
    }
    for c in &comp.image_clips {
        map.insert(
            c.clip_id.clone(),
            ClipSnap {
                kind: "image",
                track_id: c.track_id.clone(),
                start_us: c.start_us,
                duration_us: c.duration_us,
                label: resolve_asset_label(&asset_names, &c.asset_id),
                text_sig: String::new(),
            },
        );
    }
    for c in &comp.text_clips {
        map.insert(
            c.clip_id.clone(),
            ClipSnap {
                kind: "text",
                track_id: c.track_id.clone(),
                start_us: c.start_us,
                duration_us: c.duration_us,
                label: c.text.trim().chars().take(36).collect(),
                text_sig: c.text.clone(),
            },
        );
    }
    for c in &comp.audio_clips {
        map.insert(
            c.clip_id.clone(),
            ClipSnap {
                kind: "audio",
                track_id: c.track_id.clone(),
                start_us: c.start_us,
                duration_us: c.duration_us,
                label: resolve_asset_label(&asset_names, &c.asset_id),
                text_sig: String::new(),
            },
        );
    }
    for c in &comp.graphic_clips {
        map.insert(
            c.clip_id.clone(),
            ClipSnap {
                kind: "graphic",
                track_id: c.track_id.clone(),
                start_us: c.start_us,
                duration_us: c.duration_us,
                label: c.label.clone(),
                text_sig: c.label.clone(),
            },
        );
    }
    map
}

pub fn compute_composition_diff(before: &Composition, after: &Composition) -> CompositionDiffSummary {
    let b_map = collect_clip_snaps(before);
    let a_map = collect_clip_snaps(after);
    let mut entries = Vec::new();
    let mut added_clips = 0usize;
    let mut removed_clips = 0usize;
    let mut modified_clips = 0usize;

    for (id, a) in &a_map {
        if let Some(b) = b_map.get(id) {
            let changed = b.start_us != a.start_us
                || b.duration_us != a.duration_us
                || b.text_sig != a.text_sig
                || before.clip_effects.get(id) != after.clip_effects.get(id)
                || before.clip_color_grades.get(id) != after.clip_color_grades.get(id)
                || before.clip_stage_meta.get(id) != after.clip_stage_meta.get(id);
            if changed {
                modified_clips += 1;
                entries.push(TimelineDiffClipEntry {
                    clip_id: id.clone(),
                    kind: a.kind.to_string(),
                    track_id: a.track_id.clone(),
                    start_us: a.start_us,
                    duration_us: a.duration_us,
                    label: a.label.clone(),
                    change_kind: "modified".to_string(),
                    detail: "Timing, texte, effet ou grade modifié".to_string(),
                });
            }
        } else {
            added_clips += 1;
            entries.push(TimelineDiffClipEntry {
                clip_id: id.clone(),
                kind: a.kind.to_string(),
                track_id: a.track_id.clone(),
                start_us: a.start_us,
                duration_us: a.duration_us,
                label: a.label.clone(),
                change_kind: "added".to_string(),
                detail: "Clip ajouté par l'agent".to_string(),
            });
        }
    }

    for (id, b) in &b_map {
        if !a_map.contains_key(id) {
            removed_clips += 1;
            entries.push(TimelineDiffClipEntry {
                clip_id: id.clone(),
                kind: b.kind.to_string(),
                track_id: b.track_id.clone(),
                start_us: b.start_us,
                duration_us: b.duration_us,
                label: b.label.clone(),
                change_kind: "removed".to_string(),
                detail: "Clip supprimé par l'agent".to_string(),
            });
        }
    }

    let added_transitions = after
        .clip_transitions
        .len()
        .saturating_sub(before.clip_transitions.len());
    let modified_grades = after
        .clip_color_grades
        .iter()
        .filter(|(k, v)| before.clip_color_grades.get(*k) != Some(*v))
        .count();
    let total_changes = added_clips + removed_clips + modified_clips + added_transitions;
    let summary_text = format!("+{added_clips} · ~{modified_clips} · -{removed_clips}");

    CompositionDiffSummary {
        added_clips,
        removed_clips,
        modified_clips,
        added_transitions,
        modified_grades,
        total_changes,
        summary_text,
        entries,
    }
}

pub fn revert_single_clip_from_snapshot(
    current: &mut Composition,
    before: &Composition,
    clip_id: &str,
) -> Result<bool, String> {
    let mut touched = false;
    current.video_clips.retain(|c| c.clip_id != clip_id);
    current.image_clips.retain(|c| c.clip_id != clip_id);
    current.text_clips.retain(|c| c.clip_id != clip_id);
    current.audio_clips.retain(|c| c.clip_id != clip_id);
    current.graphic_clips.retain(|c| c.clip_id != clip_id);
    current.clip_effects.remove(clip_id);
    current.clip_color_grades.remove(clip_id);
    current.clip_stage_meta.remove(clip_id);

    if let Some(c) = before.video_clips.iter().find(|c| c.clip_id == clip_id) {
        current.video_clips.push(c.clone());
        touched = true;
    }
    if let Some(c) = before.image_clips.iter().find(|c| c.clip_id == clip_id) {
        current.image_clips.push(c.clone());
        touched = true;
    }
    if let Some(c) = before.text_clips.iter().find(|c| c.clip_id == clip_id) {
        current.text_clips.push(c.clone());
        touched = true;
    }
    if let Some(c) = before.audio_clips.iter().find(|c| c.clip_id == clip_id) {
        current.audio_clips.push(c.clone());
        touched = true;
    }
    if let Some(c) = before.graphic_clips.iter().find(|c| c.clip_id == clip_id) {
        current.graphic_clips.push(c.clone());
        touched = true;
    }
    if let Some(fx) = before.clip_effects.get(clip_id) {
        current.clip_effects.insert(clip_id.to_string(), fx.clone());
    }
    if let Some(g) = before.clip_color_grades.get(clip_id) {
        current.clip_color_grades.insert(clip_id.to_string(), *g);
    }
    if let Some(m) = before.clip_stage_meta.get(clip_id) {
        current.clip_stage_meta.insert(clip_id.to_string(), m.clone());
    }

    Ok(touched)
}

pub fn inspect_agent_checkpoint_diff(
    db_path: Option<&Path>,
    current: &Composition,
    checkpoint_id: Option<&str>,
) -> Result<AgentCheckpointDiffReport, String> {
    let target_cp_id = if let Some(id) = checkpoint_id.map(str::trim).filter(|s| !s.is_empty()) {
        Some(id.to_string())
    } else {
        find_latest_active_checkpoint_for_composition(
            db_path,
            &current.project_id,
            &current.composition_id,
        )
        .map_err(|e| e.to_string())?
    };

    let Some(cp_id) = target_cp_id else {
        return Ok(AgentCheckpointDiffReport {
            ok: true,
            has_active_checkpoint: false,
            checkpoint_id: None,
            owner_label: None,
            diff: compute_composition_diff(current, current),
        });
    };

    let (summary, before_comp) =
        load_checkpoint_before_composition(db_path, &cp_id).map_err(|e| e.to_string())?;
    let diff = compute_composition_diff(&before_comp, current);
    Ok(AgentCheckpointDiffReport {
        ok: true,
        has_active_checkpoint: !summary.rolled_back && diff.total_changes > 0,
        checkpoint_id: Some(summary.checkpoint_id),
        owner_label: Some(summary.owner_label),
        diff,
    })
}

pub fn resolve_agent_checkpoint_diff(
    db_path: Option<&Path>,
    current: &mut Composition,
    checkpoint_id: &str,
    action: &str,
    clip_id: Option<&str>,
) -> Result<bool, String> {
    let (_summary, before_comp) =
        load_checkpoint_before_composition(db_path, checkpoint_id).map_err(|e| e.to_string())?;
    match action.trim() {
        "keep" => {
            mark_checkpoint_accepted(db_path, checkpoint_id).map_err(|e| e.to_string())?;
            Ok(true)
        }
        "revert" => {
            if let Some(cid) = clip_id.map(str::trim).filter(|s| !s.is_empty()) {
                revert_single_clip_from_snapshot(current, &before_comp, cid)?;
            } else {
                let prev_rev = current.revision;
                *current = before_comp;
                current.revision = prev_rev.max(current.revision);
                mark_checkpoint_accepted(db_path, checkpoint_id).map_err(|e| e.to_string())?;
            }
            Ok(true)
        }
        other => Err(format!("Action timeline-diff invalide : '{other}'.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::composition::VideoClip;

    #[test]
    fn diff_detects_added_and_revert_single_clip_removes_it() {
        let before = Composition::blank("p1", "Demo");
        let mut after = before.clone();
        after.video_clips.push(VideoClip {
            clip_id: "v_agent".to_string(),
            asset_id: "a1".to_string(),
            track_id: "Video".to_string(),
            start_us: 0,
            duration_us: 2_000_000,
            source_in_us: 0,
        });
        let diff = compute_composition_diff(&before, &after);
        assert_eq!(diff.added_clips, 1);
        assert_eq!(diff.total_changes, 1);

        revert_single_clip_from_snapshot(&mut after, &before, "v_agent").unwrap();
        assert!(after.video_clips.is_empty());
    }

    #[test]
    fn checkpoint_record_inspect_and_resolve_roundtrip_on_temp_db() {
        let tmp_dir = std::env::temp_dir().join("tc_tdiff_sqlite_test");
        let _ = std::fs::create_dir_all(&tmp_dir);
        let db_path = tmp_dir.join("leases.db");
        let _ = std::fs::remove_file(&db_path);

        let before = Composition::blank("p_tdiff", "Diff Test");
        let cp = crate::workspace_leases::snapshots::record_composition_checkpoint(
            Some(&db_path),
            "lease_1",
            "acc_default",
            "p_tdiff",
            &before,
            "Agent Test",
            "Test diff",
            "",
        )
        .expect("record checkpoint");

        let mut after = before.clone();
        after.video_clips.push(VideoClip {
            clip_id: "v_new".to_string(),
            asset_id: "a1".to_string(),
            track_id: "Video".to_string(),
            start_us: 0,
            duration_us: 2_000_000,
            source_in_us: 0,
        });

        let report = inspect_agent_checkpoint_diff(Some(&db_path), &after, None)
            .expect("inspect should succeed");
        assert!(report.has_active_checkpoint);
        assert_eq!(report.checkpoint_id.as_deref(), Some(cp.as_str()));
        assert_eq!(report.diff.added_clips, 1);

        resolve_agent_checkpoint_diff(
            Some(&db_path),
            &mut after,
            &cp,
            "revert",
            Some("v_new"),
        )
        .expect("single clip revert");
        assert!(after.video_clips.is_empty());

        resolve_agent_checkpoint_diff(Some(&db_path), &mut after, &cp, "keep", None)
            .expect("keep checkpoint");
        let after_keep = inspect_agent_checkpoint_diff(Some(&db_path), &after, None)
            .expect("inspect after keep");
        assert!(!after_keep.has_active_checkpoint);

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn diff_resolves_human_asset_name_instead_of_uuid() {
        use crate::editing_studio::composition::{CompositionAsset, CompositionAssetKind};

        let before = Composition::blank("p_names", "Names");
        let mut after = before.clone();
        after.assets.push(CompositionAsset {
            asset_id: "22ef8624-1b19-4134-a478-9d25c42e88a2".to_string(),
            kind: CompositionAssetKind::Video,
            name: "1002-asml-wafer.png".to_string(),
            path: "/tmp/1002-asml-wafer.png".to_string(),
            sha256: String::new(),
            duration_us: 0,
            width: 1920,
            height: 1080,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
            source_path: None,
        });
        after.video_clips.push(VideoClip {
            clip_id: "vid_1".to_string(),
            asset_id: "22ef8624-1b19-4134-a478-9d25c42e88a2".to_string(),
            track_id: "Video".to_string(),
            start_us: 0,
            duration_us: 3_000_000,
            source_in_us: 0,
        });

        let diff = compute_composition_diff(&before, &after);
        assert_eq!(diff.entries.len(), 1);
        assert_eq!(diff.entries[0].label, "1002-asml-wafer.png");
    }
}
