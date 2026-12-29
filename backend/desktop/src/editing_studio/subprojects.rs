//! Sous-projets / clips composés réutilisables (Lot X3 — T12 + Lot 3 groupement CapCut).

use std::collections::{BTreeMap, HashSet};

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::animation::CompositionKeyframe;
use super::composition::{
    AudioClip, ClipVisualVariations, Composition, CompositionAsset, CompositionClipEffect,
    CompositionSequence, CompositionTrack, GraphicClip, ImageClip, QuizClip, TextClip, VideoClip,
};
use super::store::StudioStore;
use super::text_audio::TextTreatment;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubprojectSummary {
    pub subproject_id: String,
    pub project_id: String,
    pub channel_id: Option<String>,
    pub name: String,
    pub aspect_ratio: String,
    pub duration_us: i64,
    pub clip_count: usize,
    pub created_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct SubprojectPayload {
    #[serde(default)]
    video_clips: Vec<VideoClip>,
    #[serde(default)]
    image_clips: Vec<ImageClip>,
    #[serde(default)]
    text_clips: Vec<TextClip>,
    #[serde(default)]
    graphic_clips: Vec<GraphicClip>,
    #[serde(default)]
    quiz_clips: Vec<QuizClip>,
    #[serde(default)]
    audio_clips: Vec<AudioClip>,
    #[serde(default)]
    assets: Vec<CompositionAsset>,
    #[serde(default)]
    keyframes: Vec<CompositionKeyframe>,
    #[serde(default)]
    text_treatments: Vec<TextTreatment>,
    #[serde(default)]
    clip_effects: BTreeMap<String, Vec<CompositionClipEffect>>,
    #[serde(default)]
    clip_visual_variations: BTreeMap<String, ClipVisualVariations>,
}

pub fn ensure_subprojects_table(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS studio_subprojects (subproject_id TEXT PRIMARY KEY, project_id TEXT NOT NULL, channel_id TEXT, name TEXT NOT NULL, aspect_ratio TEXT NOT NULL, duration_us INTEGER NOT NULL, clip_count INTEGER NOT NULL, payload_json TEXT NOT NULL, created_at_ms INTEGER NOT NULL, updated_at_ms INTEGER NOT NULL);"
    ).map_err(|err| format!("studio_subprojects init: {err}"))
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn resolve_channel_id_for_project(project_id: &str) -> Option<String> {
    let hub = crate::workspace_hub::store::WorkspaceHubStore::open().ok()?;
    let summary = hub.bootstrap_summary().ok()?;
    if let Some(binding) = summary.project_channel_map.get(project_id) {
        return Some(binding.channel_id.clone());
    }
    Some(summary.active_channel.channel_id)
}

fn resolve_target_composition(
    store: &StudioStore,
    project_id: &str,
    composition_id: Option<&str>,
) -> Result<Composition, String> {
    let comps = store.list_compositions(project_id)?;
    if let Some(cid) = composition_id.map(str::trim).filter(|s| !s.is_empty()) {
        comps.into_iter().find(|c| c.composition_id == cid).ok_or_else(|| format!("Composition introuvable: {cid}"))
    } else {
        comps.into_iter().next().ok_or_else(|| format!("Aucune composition trouvée pour {project_id}"))
    }
}

fn format_aspect_ratio(width: u32, height: u32) -> String {
    if width > height {
        "16:9".to_string()
    } else if height > width {
        "9:16".to_string()
    } else {
        "1:1".to_string()
    }
}

fn extract_payload_from_composition(
    comp: &Composition,
    clip_ids: &[String],
) -> Result<(SubprojectPayload, i64, usize), String> {
    let wanted: HashSet<&str> = clip_ids
        .iter()
        .map(String::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if wanted.is_empty() {
        return Err("Aucun clip_id sélectionné pour créer le sous-projet.".to_string());
    }

    let mut min_start = i64::MAX;
    let mut max_end = i64::MIN;
    let mut count = 0usize;
    let mut payload = SubprojectPayload::default();

    for c in &comp.video_clips {
        if wanted.contains(c.clip_id.as_str()) {
            min_start = min_start.min(c.start_us);
            max_end = max_end.max(c.start_us + c.duration_us);
            payload.video_clips.push(c.clone());
            count += 1;
        }
    }
    for c in &comp.image_clips {
        if wanted.contains(c.clip_id.as_str()) {
            min_start = min_start.min(c.start_us);
            max_end = max_end.max(c.start_us + c.duration_us);
            payload.image_clips.push(c.clone());
            count += 1;
        }
    }
    for c in &comp.text_clips {
        if wanted.contains(c.clip_id.as_str()) {
            min_start = min_start.min(c.start_us);
            max_end = max_end.max(c.start_us + c.duration_us);
            payload.text_clips.push(c.clone());
            count += 1;
        }
    }
    for c in &comp.graphic_clips {
        if wanted.contains(c.clip_id.as_str()) {
            min_start = min_start.min(c.start_us);
            max_end = max_end.max(c.start_us + c.duration_us);
            payload.graphic_clips.push(c.clone());
            count += 1;
        }
    }
    for c in &comp.quiz_clips {
        if wanted.contains(c.clip_id.as_str()) {
            min_start = min_start.min(c.start_us);
            max_end = max_end.max(c.start_us + c.duration_us);
            payload.quiz_clips.push(c.clone());
            count += 1;
        }
    }
    for c in &comp.audio_clips {
        if wanted.contains(c.clip_id.as_str()) {
            min_start = min_start.min(c.start_us);
            max_end = max_end.max(c.start_us + c.duration_us);
            payload.audio_clips.push(c.clone());
            count += 1;
        }
    }

    if count == 0 {
        return Err("Aucun des clip_ids demandés n'existe dans la composition.".to_string());
    }

    for c in &mut payload.video_clips { c.start_us -= min_start; }
    for c in &mut payload.image_clips { c.start_us -= min_start; }
    for c in &mut payload.text_clips { c.start_us -= min_start; }
    for c in &mut payload.graphic_clips { c.start_us -= min_start; }
    for c in &mut payload.quiz_clips { c.start_us -= min_start; }
    for c in &mut payload.audio_clips { c.start_us -= min_start; }

    let mut used_asset_ids = HashSet::<String>::new();
    for c in &payload.video_clips { used_asset_ids.insert(c.asset_id.clone()); }
    for c in &payload.image_clips { used_asset_ids.insert(c.asset_id.clone()); }
    for c in &payload.audio_clips { used_asset_ids.insert(c.asset_id.clone()); }
    payload.assets = comp
        .assets
        .iter()
        .filter(|a| used_asset_ids.contains(&a.asset_id))
        .cloned()
        .collect();
    payload.keyframes = comp
        .keyframes
        .iter()
        .filter(|k| wanted.contains(k.clip_id.as_str()))
        .cloned()
        .collect();
    payload.text_treatments = comp
        .text_audio
        .treatments
        .iter()
        .filter(|t| wanted.contains(t.clip_id.as_str()))
        .cloned()
        .collect();

    for (cid, effs) in &comp.clip_effects {
        if wanted.contains(cid.as_str()) {
            payload.clip_effects.insert(cid.clone(), effs.clone());
        }
    }
    for (cid, vars) in &comp.clip_visual_variations {
        if wanted.contains(cid.as_str()) {
            payload.clip_visual_variations.insert(cid.clone(), *vars);
        }
    }

    let duration_us = (max_end - min_start).max(1_000_000);
    Ok((payload, duration_us, count))
}

pub fn create_subproject_in_conn(
    conn: &Connection,
    comp: &Composition,
    channel_id: Option<String>,
    name: &str,
    clip_ids: &[String],
) -> Result<SubprojectSummary, String> {
    ensure_subprojects_table(conn)?;
    let trimmed_name = name.trim();
    if trimmed_name.is_empty() {
        return Err("Le nom du sous-projet ne peut pas être vide.".to_string());
    }
    let (payload, duration_us, clip_count) = extract_payload_from_composition(comp, clip_ids)?;
    let payload_json =
        serde_json::to_string(&payload).map_err(|err| format!("serialize subproject: {err}"))?;
    let subproject_id = format!("subproj_{}", uuid::Uuid::new_v4().simple());
    let aspect_ratio = format_aspect_ratio(comp.width, comp.height);
    let ts = now_ms();

    conn.execute(
        "INSERT INTO studio_subprojects (
            subproject_id, project_id, channel_id, name, aspect_ratio,
            duration_us, clip_count, payload_json, created_at_ms, updated_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            subproject_id,
            comp.project_id,
            channel_id,
            trimmed_name,
            aspect_ratio,
            duration_us,
            clip_count as i64,
            payload_json,
            ts,
            ts
        ],
    )
    .map_err(|err| format!("insert studio_subprojects: {err}"))?;

    Ok(SubprojectSummary {
        subproject_id,
        project_id: comp.project_id.clone(),
        channel_id,
        name: trimmed_name.to_string(),
        aspect_ratio,
        duration_us,
        clip_count,
        created_at_ms: ts,
    })
}

pub fn create_subproject(
    project_id: &str,
    composition_id: Option<&str>,
    name: &str,
    clip_ids: &[String],
) -> Result<SubprojectSummary, String> {
    let store = StudioStore::open()?;
    let comp = resolve_target_composition(&store, project_id, composition_id)?;
    let channel_id = resolve_channel_id_for_project(project_id);
    let db = crate::storage::Database::open()?;
    create_subproject_in_conn(&db.connection, &comp, channel_id, name, clip_ids)
}

pub fn list_subprojects_in_conn(
    conn: &Connection,
    project_id: Option<&str>,
    channel_id: Option<&str>,
) -> Result<Vec<SubprojectSummary>, String> {
    ensure_subprojects_table(conn)?;
    let mut stmt = conn
        .prepare(
            "SELECT subproject_id, project_id, channel_id, name, aspect_ratio,
                    duration_us, clip_count, created_at_ms
             FROM studio_subprojects
             ORDER BY updated_at_ms DESC",
        )
        .map_err(|err| format!("prepare list_subprojects: {err}"))?;

    let rows = stmt
        .query_map([], |row| {
            Ok(SubprojectSummary {
                subproject_id: row.get(0)?,
                project_id: row.get(1)?,
                channel_id: row.get(2)?,
                name: row.get(3)?,
                aspect_ratio: row.get(4)?,
                duration_us: row.get(5)?,
                clip_count: row.get::<_, i64>(6)?.max(0) as usize,
                created_at_ms: row.get(7)?,
            })
        })
        .map_err(|err| format!("query list_subprojects: {err}"))?;

    let mut out = Vec::new();
    for item in rows {
        let summary = item.map_err(|err| format!("row list_subprojects: {err}"))?;
        let matches = match project_id.map(str::trim).filter(|s| !s.is_empty()) {
            None => true,
            Some(pid) => {
                summary.project_id == pid
                    || (channel_id.is_some() && summary.channel_id.as_deref() == channel_id)
            }
        };
        if matches {
            out.push(summary);
        }
    }
    Ok(out)
}

pub fn list_subprojects(project_id: Option<&str>) -> Result<Vec<SubprojectSummary>, String> {
    let db = crate::storage::Database::open()?;
    let channel_id = project_id.and_then(resolve_channel_id_for_project);
    list_subprojects_in_conn(&db.connection, project_id, channel_id.as_deref())
}

fn ensure_track_id(comp: &mut Composition, name: &str) -> String {
    if let Some(existing) = comp.tracks.iter().find(|t| t.name.eq_ignore_ascii_case(name)) {
        return existing.track_id.clone();
    }
    let track_id = format!("track_{}", uuid::Uuid::new_v4().simple());
    comp.tracks.push(CompositionTrack {
        track_id: track_id.clone(),
        name: name.to_string(),
        locked: false,
        visible: true,
        muted: false,
    });
    track_id
}

pub fn insert_subproject_into_composition(
    conn: &Connection,
    comp: &mut Composition,
    subproject_id: &str,
    playhead_us: i64,
) -> Result<Vec<String>, String> {
    ensure_subprojects_table(conn)?;
    let (_name, _duration_us, payload_json): (String, i64, String) = conn
        .query_row(
            "SELECT name, duration_us, payload_json FROM studio_subprojects WHERE subproject_id = ?1",
            params![subproject_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .map_err(|err| format!("Sous-projet introuvable ({subproject_id}): {err}"))?;

    let payload: SubprojectPayload =
        serde_json::from_str(&payload_json).map_err(|err| format!("parse subproject: {err}"))?;

    let offset_us = playhead_us.max(0);
    let mut id_map = std::collections::HashMap::<String, String>::new();
    let mut inserted_ids = Vec::new();

    if !payload.video_clips.is_empty() {
        let tid = ensure_track_id(comp, "Vidéo");
        for mut c in payload.video_clips {
            let new_id = format!("clip_{}", uuid::Uuid::new_v4().simple());
            id_map.insert(c.clip_id.clone(), new_id.clone());
            c.clip_id = new_id.clone();
            c.track_id = tid.clone();
            c.start_us += offset_us;
            comp.video_clips.push(c);
            inserted_ids.push(new_id);
        }
    }
    if !payload.image_clips.is_empty() {
        let tid = ensure_track_id(comp, "Images");
        for mut c in payload.image_clips {
            let new_id = format!("clip_{}", uuid::Uuid::new_v4().simple());
            id_map.insert(c.clip_id.clone(), new_id.clone());
            c.clip_id = new_id.clone();
            c.track_id = tid.clone();
            c.start_us += offset_us;
            comp.image_clips.push(c);
            inserted_ids.push(new_id);
        }
    }
    if !payload.text_clips.is_empty() {
        let tid = ensure_track_id(comp, "Texte");
        for mut c in payload.text_clips {
            let new_id = format!("clip_{}", uuid::Uuid::new_v4().simple());
            id_map.insert(c.clip_id.clone(), new_id.clone());
            c.clip_id = new_id.clone();
            c.track_id = tid.clone();
            c.start_us += offset_us;
            comp.text_clips.push(c);
            inserted_ids.push(new_id);
        }
    }
    if !payload.graphic_clips.is_empty() {
        let tid = ensure_track_id(comp, "Graphiques");
        for mut c in payload.graphic_clips {
            let new_id = format!("clip_{}", uuid::Uuid::new_v4().simple());
            id_map.insert(c.clip_id.clone(), new_id.clone());
            c.clip_id = new_id.clone();
            c.track_id = tid.clone();
            c.start_us += offset_us;
            comp.graphic_clips.push(c);
            inserted_ids.push(new_id);
        }
    }
    if !payload.quiz_clips.is_empty() {
        let tid = ensure_track_id(comp, "Quiz");
        for mut c in payload.quiz_clips {
            let new_id = format!("clip_{}", uuid::Uuid::new_v4().simple());
            id_map.insert(c.clip_id.clone(), new_id.clone());
            c.clip_id = new_id.clone();
            c.track_id = tid.clone();
            c.start_us += offset_us;
            comp.quiz_clips.push(c);
            inserted_ids.push(new_id);
        }
    }
    if !payload.audio_clips.is_empty() {
        let tid = ensure_track_id(comp, "Audio");
        for mut c in payload.audio_clips {
            let new_id = format!("clip_{}", uuid::Uuid::new_v4().simple());
            id_map.insert(c.clip_id.clone(), new_id.clone());
            c.clip_id = new_id.clone();
            c.track_id = tid.clone();
            c.start_us += offset_us;
            comp.audio_clips.push(c);
            inserted_ids.push(new_id);
        }
    }

    for asset in payload.assets {
        if !comp.assets.iter().any(|a| a.asset_id == asset.asset_id) {
            comp.assets.push(asset);
        }
    }

    for mut kf in payload.keyframes {
        if let Some(new_id) = id_map.get(&kf.clip_id) {
            kf.clip_id = new_id.clone();
            comp.keyframes.push(kf);
        }
    }

    for mut tr in payload.text_treatments {
        if let Some(new_id) = id_map.get(&tr.clip_id) {
            tr.clip_id = new_id.clone();
            comp.text_audio.treatments.push(tr);
        }
    }

    for (old_cid, effs) in payload.clip_effects {
        if let Some(new_id) = id_map.get(&old_cid) {
            comp.clip_effects.insert(new_id.clone(), effs);
        }
    }
    for (old_cid, vars) in payload.clip_visual_variations {
        if let Some(new_id) = id_map.get(&old_cid) {
            comp.clip_visual_variations.insert(new_id.clone(), vars);
        }
    }

    comp.sequences.push(CompositionSequence {
        sequence_id: format!("seq_{}", uuid::Uuid::new_v4().simple()),
        name: _name,
        clip_ids: inserted_ids.clone(),
    });
    if inserted_ids.len() >= 2 {
        let _ = comp.link_clip_group(inserted_ids.clone());
    }

    Ok(inserted_ids)
}

pub fn insert_subproject(
    project_id: &str,
    composition_id: Option<&str>,
    subproject_id: &str,
    playhead_us: i64,
) -> Result<Value, String> {
    let mut store = StudioStore::open()?;
    let mut comp = resolve_target_composition(&store, project_id, composition_id)?;
    let db = crate::storage::Database::open()?;
    let inserted =
        insert_subproject_into_composition(&db.connection, &mut comp, subproject_id, playhead_us)?;
    let saved = store.save_composition(&comp)?;
    Ok(json!({
        "ok": true,
        "subprojectId": subproject_id,
        "insertedClipIds": inserted,
        "composition": saved,
    }))
}

pub fn delete_subproject_in_conn(conn: &Connection, subproject_id: &str) -> Result<bool, String> {
    ensure_subprojects_table(conn)?;
    let affected = conn
        .execute(
            "DELETE FROM studio_subprojects WHERE subproject_id = ?1",
            params![subproject_id],
        )
        .map_err(|err| format!("delete studio_subprojects: {err}"))?;
    Ok(affected > 0)
}

pub fn delete_subproject(subproject_id: &str) -> Result<bool, String> {
    let db = crate::storage::Database::open()?;
    delete_subproject_in_conn(&db.connection, subproject_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_comp(project_id: &str) -> Composition {
        let mut comp = Composition::blank(project_id, "Test");
        let (c1, _) = crate::editing_studio::text_presets::build_preset_clip_and_treatment(
            "t1".to_string(),
            "track_text".to_string(),
            5_000_000,
            3_000_000,
            crate::editing_studio::text_presets::TextPresetKind::Default,
        );
        let (c2, _) = crate::editing_studio::text_presets::build_preset_clip_and_treatment(
            "t2".to_string(),
            "track_text".to_string(),
            7_000_000,
            2_000_000,
            crate::editing_studio::text_presets::TextPresetKind::Subtitle,
        );
        comp.text_clips.push(c1);
        comp.text_clips.push(c2);
        comp
    }

    #[test]
    fn create_subproject_normalizes_start_us_to_zero() {
        let conn = Connection::open_in_memory().expect("in-memory sqlite");
        let comp = sample_comp("proj_a");
        let summary = create_subproject_in_conn(
            &conn,
            &comp,
            Some("chan_1".to_string()),
            "Pack Intro",
            &["t1".to_string(), "t2".to_string()],
        )
        .expect("create");
        assert_eq!(summary.clip_count, 2);
        assert_eq!(summary.duration_us, 4_000_000);
        assert_eq!(summary.aspect_ratio, "16:9");

        let raw: String = conn
            .query_row(
                "SELECT payload_json FROM studio_subprojects WHERE subproject_id = ?1",
                params![summary.subproject_id],
                |r| r.get(0),
            )
            .expect("payload");
        let payload: SubprojectPayload = serde_json::from_str(&raw).expect("parse");
        assert_eq!(payload.text_clips[0].start_us, 0);
        assert_eq!(payload.text_clips[1].start_us, 2_000_000);
    }

    #[test]
    fn list_subprojects_filters_by_project_and_channel() {
        let conn = Connection::open_in_memory().expect("in-memory sqlite");
        let comp_a = sample_comp("proj_a");
        let comp_b = sample_comp("proj_b");
        let comp_c = sample_comp("proj_c");
        create_subproject_in_conn(&conn, &comp_a, Some("chan_1".to_string()), "A", &["t1".to_string()]).expect("a");
        create_subproject_in_conn(&conn, &comp_b, Some("chan_1".to_string()), "B", &["t1".to_string()]).expect("b");
        create_subproject_in_conn(&conn, &comp_c, Some("chan_2".to_string()), "C", &["t1".to_string()]).expect("c");

        let list = list_subprojects_in_conn(&conn, Some("proj_a"), Some("chan_1")).expect("list");
        let names: Vec<&str> = list.iter().map(|s| s.name.as_str()).collect();
        assert!(names.contains(&"A"));
        assert!(names.contains(&"B"));
        assert!(!names.contains(&"C"));
    }

    #[test]
    fn insert_subproject_shifts_clips_and_adds_sequence() {
        let conn = Connection::open_in_memory().expect("in-memory sqlite");
        let mut comp = sample_comp("proj_a");
        let asset: CompositionAsset = serde_json::from_value(json!({
            "asset_id": "asset_1", "kind": "audio", "name": "voice.mp3",
            "path": "voice.mp3", "sha256": "abc", "duration_us": 3000000, "width": 0, "height": 0
        })).expect("asset");
        let audio: AudioClip = serde_json::from_value(json!({
            "clip_id": "a1", "track_id": "track_audio", "asset_id": "asset_1",
            "kind": "voiceover", "start_us": 5000000, "duration_us": 3000000,
            "source_in_us": 0, "gain": 1.0, "fade_in_us": 0, "fade_out_us": 0
        })).expect("audio");
        let kf: CompositionKeyframe = serde_json::from_value(json!({
            "keyframe_id": "kf1", "clip_id": "t1", "property": "opacity",
            "frame": 0, "value": 1.0, "interpolation": {"kind": "linear"}
        })).expect("kf");
        comp.assets.push(asset);
        comp.audio_clips.push(audio);
        comp.keyframes.push(kf);
        if let (_, Some(tr)) = crate::editing_studio::text_presets::build_preset_clip_and_treatment(
            "t1".to_string(),
            "track_text".to_string(),
            5_000_000,
            3_000_000,
            crate::editing_studio::text_presets::TextPresetKind::AccentBadge,
        ) {
            comp.text_audio.treatments.push(tr);
        }

        let summary = create_subproject_in_conn(
            &conn,
            &comp,
            None,
            "Bloc Titre",
            &["t1".to_string(), "t2".to_string(), "a1".to_string()],
        )
        .expect("create");

        let mut target = Composition::blank("proj_a", "Target");
        let inserted = insert_subproject_into_composition(
            &conn,
            &mut target,
            &summary.subproject_id,
            10_000_000,
        )
        .expect("insert");
        assert_eq!(inserted.len(), 3);
        assert_eq!(target.text_clips.len(), 2);
        assert_eq!(target.audio_clips.len(), 1);
        assert_eq!(target.assets.len(), 1);
        assert_eq!(target.keyframes.len(), 1);
        assert_eq!(target.text_audio.treatments.len(), 1);
        assert_ne!(target.text_clips[0].track_id, target.audio_clips[0].track_id);
        assert_eq!(target.text_clips[0].start_us, 10_000_000);
        assert_eq!(target.text_clips[1].start_us, 12_000_000);
        assert_eq!(target.sequences.len(), 1);
        assert_eq!(target.sequences[0].name, "Bloc Titre");
        assert_eq!(target.linked_clip_groups.len(), 1);
        assert_eq!(target.linked_clip_groups[0].len(), 3);
    }

    #[test]
    fn delete_subproject_removes_row() {
        let conn = Connection::open_in_memory().expect("in-memory sqlite");
        let comp = sample_comp("proj_a");
        let summary =
            create_subproject_in_conn(&conn, &comp, None, "Temp", &["t1".to_string()]).expect("c");
        assert!(delete_subproject_in_conn(&conn, &summary.subproject_id).expect("del"));
        assert!(!delete_subproject_in_conn(&conn, &summary.subproject_id).expect("del2"));
    }
}
