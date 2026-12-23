//! Persistance durable des recettes Motion Craft / LiveScene 30 fps par clip de timeline
//! (table SQLite auto-initialisée + fichier compagnon `<clip>.recipe.json`, Lots MC3 → LS1).
//! Zéro modification de `composition.rs` ni de `storage/mod.rs`.

use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::composition::Composition;
use super::motion_craft::MotionCraftComponentId;
use crate::niche_forge::store_skills::DesignTokens;
use crate::storage::Database;

const KNOWN_COMPONENT_PREFIXES: [&str; 9] = [
    "kinetic_stat_hero_",
    "proportional_bar_duel_",
    "workflow_pipeline_flow_",
    "ui_zoom_spotlight_",
    "clean_typo_punch_",
    "stacked_ui_cards_",
    "split_verdict_matrix_",
    "chapter_card_clean_",
    "custom_html_",
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MotionCraftClipRecipe {
    pub component: MotionCraftComponentId,
    pub duration_sec: f64,
    pub fps: u32,
    pub aspect_ratio: String,
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub channel_id: Option<String>,
    pub params: Value,
    #[serde(default)]
    pub scene_overrides: Option<Value>,
    #[serde(default)]
    pub design_tokens_override: Option<DesignTokens>,
    #[serde(default)]
    pub linked_sfx_clip_ids: Vec<String>,
    #[serde(default)]
    pub output_mp4_path: String,
    #[serde(default)]
    pub cache_key: String,
    #[serde(default)]
    pub updated_at_ms: i64,
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(i64::MAX as u128) as i64
}

pub fn companion_recipe_path_for_mp4(mp4_path: &Path) -> PathBuf {
    let stem = mp4_path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("motion_craft");
    mp4_path.with_file_name(format!("{stem}.recipe.json"))
}

pub fn write_companion_recipe(mp4_path: &Path, recipe: &MotionCraftClipRecipe) -> Result<PathBuf, String> {
    let target = companion_recipe_path_for_mp4(mp4_path);
    if let Some(parent) = target.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Création dossier recipe.json impossible : {e}"))?;
    }
    let body = serde_json::to_string_pretty(recipe)
        .map_err(|e| format!("Sérialisation recipe.json impossible : {e}"))?;
    fs::write(&target, format!("{body}\n").as_bytes())
        .map_err(|e| format!("Écriture recipe.json impossible : {e}"))?;
    Ok(target)
}

pub fn read_companion_recipe(mp4_path: &Path) -> Option<MotionCraftClipRecipe> {
    let candidates = [
        companion_recipe_path_for_mp4(mp4_path),
        PathBuf::from(format!("{}.recipe.json", mp4_path.to_string_lossy())),
    ];
    for cand in candidates {
        if let Ok(raw) = fs::read_to_string(&cand)
            && let Ok(parsed) = serde_json::from_str::<MotionCraftClipRecipe>(&raw)
        {
            return Some(parsed);
        }
    }
    None
}

pub fn is_motion_craft_asset_path(raw_path: &str) -> bool {
    let normalized = raw_path.replace('\\', "/").to_ascii_lowercase();
    if normalized.contains("/motion_craft/") || normalized.contains("/motion-craft-cache/") {
        return true;
    }
    let file_name = Path::new(raw_path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    KNOWN_COMPONENT_PREFIXES
        .iter()
        .any(|prefix| file_name.starts_with(prefix) && file_name.ends_with(".mp4"))
}

pub fn is_motion_craft_video_clip(comp: &Composition, clip_id: &str) -> bool {
    let Some(vclip) = comp.video_clips.iter().find(|c| c.clip_id == clip_id) else {
        return false;
    };
    let Some(asset) = comp.assets.iter().find(|a| a.asset_id == vclip.asset_id) else {
        return false;
    };
    std::iter::once(asset.path.as_str())
        .chain(asset.source_path.as_deref())
        .any(|path| {
            is_motion_craft_asset_path(path)
                || companion_recipe_path_for_mp4(Path::new(path)).is_file()
        })
}

pub struct MotionCraftRecipeStore {
    db: Database,
}

impl MotionCraftRecipeStore {
    pub fn open() -> Result<Self, String> {
        let db = Database::open()?;
        Self::from_database(db)
    }

    pub fn from_database(db: Database) -> Result<Self, String> {
        db.connection
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS motion_craft_clip_recipes (
                    project_id TEXT NOT NULL,
                    composition_id TEXT NOT NULL,
                    clip_id TEXT NOT NULL,
                    recipe_json TEXT NOT NULL,
                    updated_at_ms INTEGER NOT NULL,
                    PRIMARY KEY (project_id, composition_id, clip_id)
                );",
            )
            .map_err(|e| format!("Init table motion_craft_clip_recipes impossible : {e}"))?;
        Ok(Self { db })
    }

    pub fn upsert(
        &self,
        project_id: &str,
        composition_id: &str,
        clip_id: &str,
        recipe: &MotionCraftClipRecipe,
    ) -> Result<(), String> {
        let mut to_save = recipe.clone();
        if to_save.updated_at_ms <= 0 {
            to_save.updated_at_ms = now_ms();
        }
        let raw = serde_json::to_string(&to_save)
            .map_err(|e| format!("Sérialisation recette Motion Craft impossible : {e}"))?;
        self.db
            .connection
            .execute(
                "INSERT INTO motion_craft_clip_recipes (project_id, composition_id, clip_id, recipe_json, updated_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(project_id, composition_id, clip_id) DO UPDATE SET
                     recipe_json = excluded.recipe_json,
                     updated_at_ms = excluded.updated_at_ms",
                params![project_id, composition_id, clip_id, raw, to_save.updated_at_ms],
            )
            .map_err(|e| format!("Sauvegarde recette Motion Craft impossible : {e}"))?;
        Ok(())
    }

    pub fn get(
        &self,
        project_id: &str,
        composition_id: &str,
        clip_id: &str,
    ) -> Result<Option<MotionCraftClipRecipe>, String> {
        let raw: Option<String> = self
            .db
            .connection
            .query_row(
                "SELECT recipe_json FROM motion_craft_clip_recipes
                 WHERE project_id = ?1 AND composition_id = ?2 AND clip_id = ?3",
                params![project_id, composition_id, clip_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| format!("Lecture recette Motion Craft impossible : {e}"))?;
        match raw {
            Some(s) => serde_json::from_str(&s)
                .map(Some)
                .map_err(|e| format!("Recette Motion Craft corrompue : {e}")),
            None => Ok(None),
        }
    }

    pub fn list_for_composition(
        &self,
        project_id: &str,
        composition_id: &str,
    ) -> Result<Vec<(String, MotionCraftClipRecipe)>, String> {
        let mut stmt = self
            .db
            .connection
            .prepare(
                "SELECT clip_id, recipe_json FROM motion_craft_clip_recipes
                 WHERE project_id = ?1 AND composition_id = ?2
                 ORDER BY updated_at_ms DESC",
            )
            .map_err(|e| format!("Liste recettes Motion Craft impossible : {e}"))?;
        let rows = stmt
            .query_map(params![project_id, composition_id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|e| format!("Query recettes Motion Craft impossible : {e}"))?;
        let mut out = Vec::new();
        for row in rows {
            let (clip_id, raw) = row.map_err(|e| e.to_string())?;
            if let Ok(parsed) = serde_json::from_str::<MotionCraftClipRecipe>(&raw) {
                out.push((clip_id, parsed));
            }
        }
        Ok(out)
    }
}

pub fn resolve_recipe_for_clip(
    project_id: &str,
    composition_id: &str,
    clip_id: &str,
    asset_path: Option<&Path>,
) -> Option<MotionCraftClipRecipe> {
    resolve_recipe_for_clip_paths(project_id, composition_id, clip_id, asset_path, None)
}

pub fn resolve_recipe_for_clip_paths(
    project_id: &str,
    composition_id: &str,
    clip_id: &str,
    asset_path: Option<&Path>,
    source_path: Option<&Path>,
) -> Option<MotionCraftClipRecipe> {
    if let Ok(store) = MotionCraftRecipeStore::open()
        && let Ok(Some(found)) = store.get(project_id, composition_id, clip_id)
    {
        return Some(found);
    }
    asset_path
        .and_then(read_companion_recipe)
        .or_else(|| source_path.and_then(read_companion_recipe))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn imported_motion_craft_clip_is_recognized_through_its_source_path() {
        let mut comp = Composition::blank("proj_import", "Import");
        let track_id = comp.tracks[0].track_id.clone();
        comp.assets.push(
            serde_json::from_value(json!({
                "asset_id": "a1", "kind": "video", "name": "clip.mp4",
                "path": "C:/data/compositions/c1/assets/f6860518.mp4",
                "sha256": "", "duration_us": 4_000_000,
                "source_path": r"\\?\C:\repo\medias\00000020\01_sources\motion_craft\stacked_ui_cards_b9f8.mp4"
            }))
            .unwrap(),
        );
        comp.video_clips.push(
            serde_json::from_value(json!({
                "clip_id": "v1", "track_id": track_id, "asset_id": "a1",
                "start_us": 0, "duration_us": 4_000_000, "source_in_us": 0
            }))
            .unwrap(),
        );
        assert!(is_motion_craft_video_clip(&comp, "v1"));

        comp.assets[0].source_path = Some("C:/repo/medias/camera_interview.mp4".to_owned());
        assert!(!is_motion_craft_video_clip(&comp, "v1"));
    }

    #[test]
    fn recipe_store_and_companion_sidecar_roundtrip_with_scene_overrides() {
        let dir = std::env::temp_dir().join(format!("tc_mc_rec_{}", uuid::Uuid::new_v4().simple()));
        fs::create_dir_all(&dir).unwrap();
        let db = Database::open_at(&dir.join("app.db")).unwrap();
        let store = MotionCraftRecipeStore::from_database(db).unwrap();

        let mp4 = dir.join("custom_html_abc123.mp4");
        let recipe = MotionCraftClipRecipe {
            component: MotionCraftComponentId::CustomHtml,
            duration_sec: 4.5,
            fps: 30,
            aspect_ratio: "16:9".to_owned(),
            width: 1920,
            height: 1080,
            channel_id: Some("ch_test".to_owned()),
            params: json!({
                "html": "<div data-tc-id='hero'>Hello</div>"
            }),
            scene_overrides: Some(json!({
                "elements": { "hero": { "dx": 42, "dy": -18, "rotationDeg": 5.0 } },
                "added": [{ "id": "add_1", "kind": "badge", "text": "PRO" }]
            })),
            design_tokens_override: None,
            linked_sfx_clip_ids: vec!["sfx_1".to_owned(), "sfx_2".to_owned()],
            output_mp4_path: mp4.to_string_lossy().to_string(),
            cache_key: "abc123".to_owned(),
            updated_at_ms: 1_700_000_000_000,
        };

        store.upsert("p1", "c1", "clip_1", &recipe).unwrap();
        let loaded = store.get("p1", "c1", "clip_1").unwrap().expect("stored recipe");
        assert_eq!(loaded, recipe);

        let list = store.list_for_composition("p1", "c1").unwrap();
        assert_eq!(list.len(), 1);

        let sidecar = write_companion_recipe(&mp4, &recipe).unwrap();
        assert!(sidecar.is_file());
        let from_file = read_companion_recipe(&mp4).expect("companion recipe");
        assert_eq!(from_file, recipe);

        assert!(is_motion_craft_asset_path("medias/00000020/01_sources/motion_craft/foo.mp4"));
        assert!(is_motion_craft_asset_path("C:/tmp/custom_html_abc123.mp4"));
        assert!(!is_motion_craft_asset_path("C:/tmp/camera_interview.mp4"));
        let _ = fs::remove_dir_all(&dir);
    }
}
