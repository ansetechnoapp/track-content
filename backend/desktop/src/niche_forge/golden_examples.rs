//! Exemples visuels de référence (« Golden Examples ») en 2 niveaux par chaîne (Lot 2A).
//!
//! - Niveau 1 (disque, hors contexte LLM) : `frame.png` + `recipe.json` nettoyé sous
//!   `<desktop_data>/niche-golden-examples/<channel_id>/<example_id>/`.
//! - Niveau 2 (SQLite, `niche_style_profiles.golden_examples_json`, max 6 entrées) :
//!   index léger (`< 2,4 Ko`), avec seulement `golden_example_ids` (`< 110 o`) injectés dans
//!   `MissionStyleHints` (0 octet lourd dans `MissionPacket` <= 6 000 o et `agent resolve` <= 4 096 o).

use super::store::{ForgeContext, NicheForgeStore};
use super::store_skills::validate_slug;
use super::{
    ForgeError, ForgeResult, database_error, normalize_keys, now_ms, serialization_error,
    text_between,
};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub const MAX_GOLDEN_EXAMPLES: usize = 6;
const MAX_GOLDEN_PNG_BYTES: u64 = 12 * 1024 * 1024;
const MAX_GOLDEN_RECIPE_BYTES: usize = 256 * 1024;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GoldenExampleEntry {
    pub example_id: String,
    pub title: String,
    #[serde(default)]
    pub intent_tag: String,
    pub component: String,
    #[serde(default)]
    pub preset_id: Option<String>,
    #[serde(default)]
    pub png_path: String,
    #[serde(default)]
    pub recipe_path: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoldenExampleDetail {
    pub entry: GoldenExampleEntry,
    pub recipe: Option<Value>,
    pub png_exists: bool,
    pub recipe_exists: bool,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct GoldenExampleSaveRequest {
    example_id: Option<String>,
    title: String,
    intent_tag: Option<String>,
    component: String,
    preset_id: Option<String>,
    source_png_path: Option<String>,
    recipe: Option<Value>,
    note: Option<String>,
}

fn default_golden_root() -> ForgeResult<PathBuf> {
    crate::desktop_data::root()
        .map(|root| root.join("niche-golden-examples"))
        .map_err(|err| ForgeError::new("data_dir_unavailable", err))
}

fn sanitize_channel_segment(channel_id: &str) -> ForgeResult<String> {
    let trimmed = channel_id.trim();
    if trimmed.is_empty()
        || trimmed.contains("..")
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains(':')
    {
        return Err(ForgeError::invalid(
            "channelId contient des caractères non autorisés pour le stockage disque.",
        ));
    }
    Ok(trimmed.to_owned())
}

fn validate_safe_source_png(raw: &str) -> ForgeResult<PathBuf> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.contains("..") {
        return Err(ForgeError::invalid(
            "sourcePngPath invalide ou contenant '..'.",
        ));
    }
    let path = PathBuf::from(trimmed);
    let meta = fs::symlink_metadata(&path).map_err(|err| {
        ForgeError::invalid(format!("sourcePngPath introuvable ({trimmed}) : {err}"))
    })?;
    if meta.file_type().is_symlink() {
        return Err(ForgeError::invalid(
            "sourcePngPath ne peut pas être un lien symbolique.",
        ));
    }
    if !meta.is_file() {
        return Err(ForgeError::invalid("sourcePngPath doit désigner un fichier."));
    }
    if meta.len() == 0 || meta.len() > MAX_GOLDEN_PNG_BYTES {
        return Err(ForgeError::invalid(
            "sourcePngPath doit être un fichier non vide d'au plus 12 Mio.",
        ));
    }
    Ok(path)
}

/// Nettoie une recette `LiveScene` des champs transitoires ou lourds avant stockage disque.
fn sanitize_recipe_value(raw: Value) -> ForgeResult<Value> {
    if !raw.is_object() {
        return Err(ForgeError::invalid(
            "recipe doit être un objet JSON structuré.",
        ));
    }
    let mut cleaned = raw;
    if let Some(map) = cleaned.as_object_mut() {
        for transient in [
            "html",
            "outputMp4Path",
            "output_mp4_path",
            "linkedSfxClipIds",
            "linked_sfx_clip_ids",
            "mp4Dirty",
            "mp4_dirty",
            "cacheKey",
            "cache_key",
        ] {
            map.remove(transient);
        }
    }
    let encoded_len = serde_json::to_vec(&cleaned)
        .map_err(serialization_error)?
        .len();
    if encoded_len > MAX_GOLDEN_RECIPE_BYTES {
        return Err(ForgeError::invalid(
            "recipe dépasse la limite de 256 Ko après nettoyage.",
        ));
    }
    Ok(cleaned)
}

fn example_dir(root: &Path, channel_id: &str, example_id: &str) -> ForgeResult<PathBuf> {
    let ch = sanitize_channel_segment(channel_id)?;
    let ex = validate_slug(example_id, "exampleId")?;
    Ok(root.join(ch).join(ex))
}

fn remove_example_dir_safely(root: &Path, dir: &Path) -> ForgeResult<()> {
    if !dir.exists() {
        return Ok(());
    }
    let meta = fs::symlink_metadata(dir)
        .map_err(|err| ForgeError::new("io_error", format!("Accès dossier golden impossible : {err}")))?;
    if meta.file_type().is_symlink() {
        return Err(ForgeError::invalid(
            "Refus de supprimer un lien symbolique dans niche-golden-examples.",
        ));
    }
    let canon_root = root
        .canonicalize()
        .map_err(|err| ForgeError::new("io_error", format!("Racine golden introuvable : {err}")))?;
    let canon_dir = dir
        .canonicalize()
        .map_err(|err| ForgeError::new("io_error", format!("Dossier golden introuvable : {err}")))?;
    if !canon_dir.starts_with(&canon_root) || canon_dir == canon_root {
        return Err(ForgeError::invalid(
            "Dossier golden hors périmètre autorisé.",
        ));
    }
    fs::remove_dir_all(&canon_dir)
        .map_err(|err| ForgeError::new("io_error", format!("Suppression dossier golden impossible : {err}")))
}

impl NicheForgeStore {
    fn persist_golden_examples(
        &self,
        context: &ForgeContext,
        items: &[GoldenExampleEntry],
    ) -> ForgeResult<()> {
        let encoded = serde_json::to_string(items).map_err(serialization_error)?;
        let now = now_ms();
        let updated = self
            .database
            .connection
            .execute(
                "UPDATE niche_style_profiles
                 SET golden_examples_json=?1, updated_at_ms=?2
                 WHERE account_id=?3 AND channel_id=?4",
                params![encoded, now, context.account_id, context.channel_id],
            )
            .map_err(database_error)?;
        if updated == 0 {
            return Err(ForgeError::new(
                "style_not_found",
                "Enregistrez d'abord un style de niche avant d'épingler un exemple visuel.",
            ));
        }
        Ok(())
    }

    pub fn golden_examples_list(
        &self,
        channel_id: Option<&str>,
    ) -> ForgeResult<Vec<GoldenExampleEntry>> {
        let context = self.active_context(channel_id)?;
        Ok(self
            .style_for(&context)?
            .map(|style| style.golden_examples)
            .unwrap_or_default())
    }

    pub fn golden_example_show(
        &self,
        channel_id: Option<&str>,
        example_id: &str,
    ) -> ForgeResult<GoldenExampleDetail> {
        let context = self.active_context(channel_id)?;
        let target_id = validate_slug(example_id, "exampleId")?;
        let style = self.style_for(&context)?.ok_or_else(|| {
            ForgeError::new(
                "style_not_found",
                "Aucun style de niche enregistré sur cette chaîne.",
            )
        })?;
        let entry = style
            .golden_examples
            .into_iter()
            .find(|item| item.example_id == target_id)
            .ok_or_else(|| {
                ForgeError::new(
                    "golden_example_not_found",
                    format!("Exemple visuel introuvable : {target_id}."),
                )
            })?;
        let png_exists = !entry.png_path.trim().is_empty() && Path::new(&entry.png_path).is_file();
        let recipe_exists =
            !entry.recipe_path.trim().is_empty() && Path::new(&entry.recipe_path).is_file();
        let recipe = if recipe_exists {
            fs::read_to_string(&entry.recipe_path)
                .ok()
                .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
        } else {
            None
        };
        Ok(GoldenExampleDetail {
            entry,
            recipe,
            png_exists,
            recipe_exists,
        })
    }

    pub fn golden_example_upsert(
        &mut self,
        channel_id: Option<&str>,
        payload: &Value,
    ) -> ForgeResult<GoldenExampleEntry> {
        let root = default_golden_root()?;
        self.golden_example_upsert_in_root(channel_id, payload, &root)
    }

    pub(crate) fn golden_example_upsert_in_root(
        &mut self,
        channel_id: Option<&str>,
        payload: &Value,
        root: &Path,
    ) -> ForgeResult<GoldenExampleEntry> {
        self.ensure_unlocked()?;
        let context = self.active_context(channel_id)?;
        let style = self.style_for(&context)?.ok_or_else(|| {
            ForgeError::new(
                "style_not_found",
                "Enregistrez d'abord un style de niche avant d'épingler un exemple visuel.",
            )
        })?;

        let mut normalized = normalize_keys(payload);
        if let Some(obj) = normalized.as_object_mut() {
            obj.remove("channelId");
        }
        // Conserve les clés libres internes de `recipe` sans les convertir en camelCase.
        if let Some(raw_recipe) = payload.get("recipe")
            && let Some(obj) = normalized.as_object_mut()
        {
            obj.insert("recipe".to_owned(), raw_recipe.clone());
        }
        let req: GoldenExampleSaveRequest = serde_json::from_value(normalized).map_err(|err| {
            ForgeError::invalid(format!("Requête golden example invalide : {err}"))
        })?;

        let example_id = match req.example_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => validate_slug(raw, "exampleId")?,
            None => format!("gex_{}", &Uuid::new_v4().simple().to_string()[..8]),
        };
        let title = text_between(&req.title, 1, 80, "title")?;
        let intent_tag = text_between(req.intent_tag.as_deref().unwrap_or(""), 0, 48, "intentTag")?;
        let component = validate_slug(&req.component, "component")?;
        let preset_id = match req.preset_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => Some(text_between(raw, 1, 64, "presetId")?),
            None => None,
        };
        let note = text_between(req.note.as_deref().unwrap_or(""), 0, 220, "note")?;

        let mut list = style.golden_examples;
        let existing_idx = list.iter().position(|item| item.example_id == example_id);
        if existing_idx.is_none() && list.len() >= MAX_GOLDEN_EXAMPLES {
            return Err(ForgeError::new(
                "golden_examples_limit_reached",
                format!(
                    "Un style de niche accepte au maximum {MAX_GOLDEN_EXAMPLES} exemples visuels de référence."
                ),
            ));
        }

        let target_dir = example_dir(root, &context.channel_id, &example_id)?;
        fs::create_dir_all(&target_dir).map_err(|err| {
            ForgeError::new(
                "io_error",
                format!("Création du dossier golden impossible : {err}"),
            )
        })?;

        let mut png_path = existing_idx
            .map(|idx| list[idx].png_path.clone())
            .unwrap_or_default();
        if let Some(src_raw) = req
            .source_png_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let src = validate_safe_source_png(src_raw)?;
            let dst = target_dir.join("frame.png");
            fs::copy(&src, &dst).map_err(|err| {
                ForgeError::new("io_error", format!("Copie de frame.png impossible : {err}"))
            })?;
            png_path = dst.to_string_lossy().into_owned();
        }

        let mut recipe_path = existing_idx
            .map(|idx| list[idx].recipe_path.clone())
            .unwrap_or_default();
        if let Some(raw_recipe) = req.recipe {
            let cleaned = sanitize_recipe_value(raw_recipe)?;
            let dst = target_dir.join("recipe.json");
            let bytes = serde_json::to_vec_pretty(&cleaned).map_err(serialization_error)?;
            fs::write(&dst, bytes).map_err(|err| {
                ForgeError::new(
                    "io_error",
                    format!("Écriture de recipe.json impossible : {err}"),
                )
            })?;
            recipe_path = dst.to_string_lossy().into_owned();
        }

        let entry = GoldenExampleEntry {
            example_id,
            title,
            intent_tag,
            component,
            preset_id,
            png_path,
            recipe_path,
            note,
            updated_at_ms: now_ms(),
        };
        if let Some(idx) = existing_idx {
            list[idx] = entry.clone();
        } else {
            list.push(entry.clone());
        }
        self.persist_golden_examples(&context, &list)?;
        Ok(entry)
    }

    pub fn golden_example_delete(
        &mut self,
        channel_id: Option<&str>,
        example_id: &str,
    ) -> ForgeResult<Value> {
        let root = default_golden_root()?;
        self.golden_example_delete_in_root(channel_id, example_id, &root)
    }

    pub(crate) fn golden_example_delete_in_root(
        &mut self,
        channel_id: Option<&str>,
        example_id: &str,
        root: &Path,
    ) -> ForgeResult<Value> {
        self.ensure_unlocked()?;
        let context = self.active_context(channel_id)?;
        let target_id = validate_slug(example_id, "exampleId")?;
        let style = self.style_for(&context)?.ok_or_else(|| {
            ForgeError::new(
                "style_not_found",
                "Aucun style de niche enregistré sur cette chaîne.",
            )
        })?;
        let mut list = style.golden_examples;
        let before = list.len();
        list.retain(|item| item.example_id != target_id);
        if list.len() == before {
            return Err(ForgeError::new(
                "golden_example_not_found",
                format!("Exemple visuel introuvable : {target_id}."),
            ));
        }
        let dir = example_dir(root, &context.channel_id, &target_id)?;
        remove_example_dir_safely(root, &dir)?;
        self.persist_golden_examples(&context, &list)?;
        Ok(json!({
            "deleted": true,
            "exampleId": target_id,
            "remaining": list.len(),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn isolated() -> (NicheForgeStore, PathBuf, PathBuf) {
        let base = std::env::temp_dir().join(format!("tc-golden-{}", Uuid::new_v4().simple()));
        let db_dir = base.join("db");
        let golden_dir = base.join("golden");
        fs::create_dir_all(&db_dir).unwrap();
        fs::create_dir_all(&golden_dir).unwrap();
        let store = NicheForgeStore::from_path(&db_dir).expect("isolated store");
        (store, base, golden_dir)
    }

    fn seed_style(store: &mut NicheForgeStore) {
        store
            .save_style(
                None,
                &json!({
                    "title": "Style Tech Épuré",
                    "status": "draft",
                    "editorialIdentity": "Analyses rigoureuses",
                    "avoidRules": ["Pas de néon"]
                }),
            )
            .expect("seed style");
    }

    #[test]
    fn golden_examples_upsert_show_limit_and_delete_on_isolated_root() {
        let (mut store, base, golden_root) = isolated();
        seed_style(&mut store);

        let src_png = base.join("sample.png");
        fs::write(&src_png, b"PNG_DATA_OK").unwrap();

        let saved = store
            .golden_example_upsert_in_root(
                None,
                &json!({
                    "exampleId": "hero_stat_01",
                    "title": "Compteur Héro 10k",
                    "intentTag": "stat_hero",
                    "component": "kinetic_stat_hero",
                    "presetId": "mcp.kinetic_stat_hero",
                    "sourcePngPath": src_png.to_string_lossy().to_string(),
                    "recipe": {
                        "component": "kinetic_stat_hero",
                        "html": "<div>SHOULD_BE_STRIPPED</div>",
                        "params": { "targetValue": 10000 }
                    },
                    "note": "Rythme sec à 0.4s"
                }),
                &golden_root,
            )
            .expect("upsert golden");
        assert_eq!(saved.example_id, "hero_stat_01");
        assert!(Path::new(&saved.png_path).is_file());
        assert!(Path::new(&saved.recipe_path).is_file());

        let detail = store.golden_example_show(None, "hero_stat_01").expect("show");
        assert!(detail.png_exists);
        assert!(detail.recipe_exists);
        let recipe = detail.recipe.expect("recipe json");
        assert!(recipe.get("html").is_none(), "transient html must be stripped");
        assert_eq!(recipe["params"]["targetValue"], 10000);

        // Save style must preserve pinned golden examples
        store
            .save_style(
                None,
                &json!({
                    "title": "Style Tech Épuré v2",
                    "status": "draft",
                    "editorialIdentity": "Mis à jour"
                }),
            )
            .expect("update style");
        let after_style = store.golden_examples_list(None).expect("list");
        assert_eq!(after_style.len(), 1);
        assert_eq!(after_style[0].example_id, "hero_stat_01");

        // Fill up to MAX_GOLDEN_EXAMPLES and verify 7th is rejected
        for i in 2..=MAX_GOLDEN_EXAMPLES {
            store
                .golden_example_upsert_in_root(
                    None,
                    &json!({
                        "exampleId": format!("ex_{i}"),
                        "title": format!("Exemple {i}"),
                        "component": "clean_typo_punch"
                    }),
                    &golden_root,
                )
                .expect("upsert within limit");
        }
        let err = store
            .golden_example_upsert_in_root(
                None,
                &json!({
                    "exampleId": "ex_overflow",
                    "title": "De trop",
                    "component": "clean_typo_punch"
                }),
                &golden_root,
            )
            .unwrap_err();
        assert_eq!(err.code, "golden_examples_limit_reached");

        let deleted = store
            .golden_example_delete_in_root(None, "hero_stat_01", &golden_root)
            .expect("delete");
        assert_eq!(deleted["deleted"], true);
        assert!(!Path::new(&saved.png_path).exists());

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn golden_example_rejects_path_traversal_and_non_object_recipe() {
        let (mut store, base, golden_root) = isolated();
        seed_style(&mut store);

        assert!(
            store
                .golden_example_upsert_in_root(
                    None,
                    &json!({
                        "exampleId": "bad_png",
                        "title": "Bad",
                        "component": "custom_html",
                        "sourcePngPath": "../outside.png"
                    }),
                    &golden_root,
                )
                .is_err()
        );
        assert!(
            store
                .golden_example_upsert_in_root(
                    None,
                    &json!({
                        "exampleId": "bad_recipe",
                        "title": "Bad",
                        "component": "custom_html",
                        "recipe": [1, 2, 3]
                    }),
                    &golden_root,
                )
                .is_err()
        );
        let _ = fs::remove_dir_all(&base);
    }
}
