//! Moteur unifié StudioCatalog (Lot X3 — T09).

use std::collections::{BTreeSet, HashSet};

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::asset_vault;
use super::catalog_sources::{
    collect_audio_sfx, collect_effects, collect_filters_worlds, collect_subprojects,
    collect_templates_and_bricks, collect_text_styles, collect_transitions, collect_vault_assets,
    merge_vault_assets,
};
use super::composition::{Composition, CompositionClipEffect, CompositionClipEffectKind};
use super::stage_worlds::find_stage_world_preset;
use super::store::StudioStore;
use super::subprojects::insert_subproject_into_composition;
use super::text_presets::{TextPresetKind, build_preset_clip_and_treatment};
use crate::workspace_hub::ChannelDna;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CatalogDomain {
    TextStyles,
    Effects,
    Transitions,
    FiltersWorlds,
    Templates,
    TemplateBricks,
    Subprojects,
    AudioSfx,
}

impl CatalogDomain {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TextStyles => "text_styles",
            Self::Effects => "effects",
            Self::Transitions => "transitions",
            Self::FiltersWorlds => "filters_worlds",
            Self::Templates => "templates",
            Self::TemplateBricks => "template_bricks",
            Self::Subprojects => "subprojects",
            Self::AudioSfx => "audio_sfx",
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioCatalogQuery {
    pub project_id: Option<String>,
    pub domain: Option<String>,
    pub query: Option<String>,
    pub category: Option<String>,
    pub aspect_ratio: Option<String>,
    pub min_slots: Option<usize>,
    pub max_slots: Option<usize>,
    pub max_duration_sec: Option<f64>,
    #[serde(default)]
    pub for_niche: bool,
    #[serde(default)]
    pub favorites_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioCatalogItem {
    pub id: String,
    pub domain: String,
    pub category: String,
    pub title: String,
    pub subtitle: String,
    pub tags: Vec<String>,
    pub aspect_ratio: Option<String>,
    pub slot_count: Option<usize>,
    pub duration_sec: Option<f64>,
    pub license: String,
    pub favorite: bool,
    pub niche_score: u32,
    pub niche_matched: bool,
    pub preview_style: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioCatalogSearchResult {
    pub channel_id: Option<String>,
    pub channel_name: Option<String>,
    pub total_count: usize,
    pub niche_match_count: usize,
    pub favorite_count: usize,
    pub categories: Vec<String>,
    pub items: Vec<StudioCatalogItem>,
}

pub fn ensure_catalog_tables(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS studio_catalog_favorites (
            item_id TEXT PRIMARY KEY,
            domain TEXT NOT NULL,
            created_at_ms INTEGER NOT NULL
        );",
    )
    .map_err(|err| format!("studio_catalog_favorites init failed: {err}"))
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn set_catalog_favorite_in_conn(
    conn: &Connection,
    item_id: &str,
    domain: &str,
    favorite: bool,
) -> Result<bool, String> {
    ensure_catalog_tables(conn)?;
    let trimmed_id = item_id.trim();
    if trimmed_id.is_empty() {
        return Err("item_id vide".to_string());
    }
    if favorite {
        conn.execute(
            "INSERT INTO studio_catalog_favorites (item_id, domain, created_at_ms)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(item_id) DO UPDATE SET domain = excluded.domain",
            params![trimmed_id, domain.trim(), now_ms()],
        )
        .map_err(|err| format!("set_catalog_favorite insert: {err}"))?;
        Ok(true)
    } else {
        conn.execute(
            "DELETE FROM studio_catalog_favorites WHERE item_id = ?1",
            params![trimmed_id],
        )
        .map_err(|err| format!("set_catalog_favorite delete: {err}"))?;
        Ok(false)
    }
}

pub fn set_catalog_favorite(item_id: &str, domain: &str, favorite: bool) -> Result<bool, String> {
    let db = crate::storage::Database::open()?;
    set_catalog_favorite_in_conn(&db.connection, item_id, domain, favorite)
}

pub fn list_catalog_favorite_ids_in_conn(conn: &Connection) -> Result<HashSet<String>, String> {
    ensure_catalog_tables(conn)?;
    let mut stmt = conn
        .prepare("SELECT item_id FROM studio_catalog_favorites")
        .map_err(|err| format!("prepare favorites: {err}"))?;
    let rows = stmt
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|err| format!("query favorites: {err}"))?;
    let mut set = HashSet::new();
    for r in rows {
        set.insert(r.map_err(|err| format!("row favorite: {err}"))?);
    }
    Ok(set)
}

pub fn list_catalog_favorite_ids() -> Result<HashSet<String>, String> {
    let db = crate::storage::Database::open()?;
    list_catalog_favorite_ids_in_conn(&db.connection)
}

pub fn score_item_for_niche(
    item: &mut StudioCatalogItem,
    dna: Option<&ChannelDna>,
    target_format: Option<&str>,
) {
    let mut score: i32 = 0;
    if let Some(dna) = dna {
        if let Some(default_world) = dna.default_world_id.as_deref()
            && item.id == format!("world:{default_world}")
        {
            score += 50;
        }
        if let (Some(ar), Some(tf)) = (item.aspect_ratio.as_deref(), target_format)
            && ar.eq_ignore_ascii_case(tf.trim())
        {
            score += 20;
        }
        let haystack = format!(
            "{} {} {}",
            item.title.to_lowercase(),
            item.category.to_lowercase(),
            item.tags.join(" ").to_lowercase()
        );
        for kw in dna.tone_keywords.iter().chain(dna.preferred_skills.iter()) {
            let k = kw.trim().to_lowercase();
            if !k.is_empty() && haystack.contains(&k) {
                score += 15;
            }
        }
        for avoid in &dna.avoid_rules {
            let a = avoid.trim().to_lowercase();
            if !a.is_empty() && haystack.contains(&a) {
                score -= 40;
            }
        }
    }
    item.niche_score = score.max(0) as u32;
    item.niche_matched = item.niche_score >= 15;
}

fn resolve_channel_context(
    project_id: Option<&str>,
) -> (Option<String>, Option<String>, Option<ChannelDna>, Option<String>) {
    let Ok(hub) = crate::workspace_hub::store::WorkspaceHubStore::open() else {
        return (None, None, None, None);
    };
    let Ok(summary) = hub.bootstrap_summary() else {
        return (None, None, None, None);
    };
    let channel = project_id
        .and_then(|pid| summary.project_channel_map.get(pid))
        .and_then(|b| summary.channels.iter().find(|c| c.channel_id == b.channel_id))
        .unwrap_or(&summary.active_channel);
    let has_dna = !channel.dna.tone_keywords.is_empty()
        || !channel.dna.preferred_skills.is_empty()
        || channel.dna.default_world_id.is_some()
        || !channel.dna.avoid_rules.is_empty();
    (
        Some(channel.channel_id.clone()),
        Some(channel.name.clone()),
        if has_dna {
            Some(channel.dna.clone())
        } else {
            None
        },
        Some(channel.target_format.clone()),
    )
}

pub fn search_studio_catalog(query: &StudioCatalogQuery) -> Result<StudioCatalogSearchResult, String> {
    let favorites = list_catalog_favorite_ids().unwrap_or_default();
    let (channel_id, channel_name, dna, target_format) =
        resolve_channel_context(query.project_id.as_deref());
    search_studio_catalog_with_context(
        query,
        &favorites,
        channel_id,
        channel_name,
        dna.as_ref(),
        target_format.as_deref(),
    )
}

pub fn search_studio_catalog_with_context(
    query: &StudioCatalogQuery,
    favorites: &HashSet<String>,
    channel_id: Option<String>,
    channel_name: Option<String>,
    dna: Option<&ChannelDna>,
    target_format: Option<&str>,
) -> Result<StudioCatalogSearchResult, String> {
    let domain_filter = query.domain.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let mut all = Vec::new();

    if domain_filter.is_none() || domain_filter == Some("text_styles") {
        all.extend(collect_text_styles(favorites));
    }
    if domain_filter.is_none() || domain_filter == Some("effects") {
        all.extend(collect_effects(favorites));
    }
    if domain_filter.is_none() || domain_filter == Some("transitions") {
        all.extend(collect_transitions(favorites));
    }
    if domain_filter.is_none() || domain_filter == Some("filters_worlds") {
        all.extend(collect_filters_worlds(favorites));
    }
    if domain_filter.is_none()
        || domain_filter == Some("templates")
        || domain_filter == Some("template_bricks")
    {
        all.extend(collect_templates_and_bricks(
            favorites,
            domain_filter.is_none() || domain_filter == Some("templates"),
            domain_filter.is_none() || domain_filter == Some("template_bricks"),
        ));
    }
    if domain_filter.is_none() || domain_filter == Some("subprojects") {
        all.extend(collect_subprojects(query.project_id.as_deref(), favorites));
    }
    if domain_filter.is_none() || domain_filter == Some("audio_sfx") {
        all.extend(collect_audio_sfx(favorites));
    }
    merge_vault_assets(&mut all, collect_vault_assets(favorites), domain_filter);

    for item in &mut all {
        score_item_for_niche(item, dna, target_format);
    }
    if dna.is_none() {
        for item in all.iter_mut().take(6) {
            item.niche_matched = true;
        }
    }

    let mut categories_set = BTreeSet::new();
    for item in &all {
        categories_set.insert(item.category.clone());
    }
    let niche_match_count = all.iter().filter(|i| i.niche_matched).count();
    let favorite_count = all.iter().filter(|i| i.favorite).count();

    let needle = query
        .query
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase);

    let mut filtered: Vec<StudioCatalogItem> = all
        .into_iter()
        .filter(|item| {
            if query.favorites_only && !item.favorite { return false; }
            if query.for_niche && !item.niche_matched { return false; }
            if let Some(cat) = query.category.as_deref().map(str::trim).filter(|s| !s.is_empty())
                && !item.category.eq_ignore_ascii_case(cat)
            {
                return false;
            }
            if let Some(ar) = query.aspect_ratio.as_deref().map(str::trim).filter(|s| !s.is_empty())
                && item.aspect_ratio.as_deref() != Some(ar)
            {
                return false;
            }
            if let Some(min_s) = query.min_slots && item.slot_count.unwrap_or(0) < min_s {
                return false;
            }
            if let Some(max_s) = query.max_slots && item.slot_count.unwrap_or(usize::MAX) > max_s {
                return false;
            }
            if let Some(max_d) = query.max_duration_sec && item.duration_sec.unwrap_or(0.0) > max_d {
                return false;
            }
            if let Some(ref q) = needle {
                let hay = format!(
                    "{} {} {} {}",
                    item.title.to_lowercase(),
                    item.subtitle.to_lowercase(),
                    item.category.to_lowercase(),
                    item.tags.join(" ").to_lowercase()
                );
                if !hay.contains(q) { return false; }
            }
            true
        })
        .collect();

    filtered.sort_by(|a, b| {
        b.niche_score
            .cmp(&a.niche_score)
            .then_with(|| b.favorite.cmp(&a.favorite))
            .then_with(|| a.title.cmp(&b.title))
    });

    Ok(StudioCatalogSearchResult {
        channel_id,
        channel_name,
        total_count: filtered.len(),
        niche_match_count,
        favorite_count,
        categories: categories_set.into_iter().collect(),
        items: filtered,
    })
}

pub fn apply_catalog_item_to_composition(
    comp: &mut Composition,
    item_id: &str,
    playhead_us: Option<i64>,
    clip_id: Option<&str>,
) -> Result<(), String> {
    let start_us = playhead_us.unwrap_or(0).max(0);
    if let Some(preset_slug) = item_id.strip_prefix("text:") {
        let kind = match preset_slug {
            "main_title" => TextPresetKind::MainTitle,
            "subtitle" => TextPresetKind::Subtitle,
            "accent_badge" => TextPresetKind::AccentBadge,
            "framed_callout" => TextPresetKind::FramedCallout,
            "highlight_yellow" => TextPresetKind::HighlightYellow,
            _ => TextPresetKind::Default,
        };
        let track_id = comp
            .tracks
            .first()
            .map(|t| t.track_id.clone())
            .unwrap_or_else(|| "track_text".to_string());
        let new_clip_id = format!("clip_{}", uuid::Uuid::new_v4().simple());
        let (clip, treatment) = build_preset_clip_and_treatment(
            new_clip_id.clone(),
            track_id,
            start_us,
            3_000_000,
            kind,
        );
        comp.text_clips.push(clip);
        if let Some(t) = treatment {
            comp.text_audio.treatments.push(t);
        }
        return Ok(());
    }

    if let Some(_web_slug) = item_id.strip_prefix("webstyle:") {
        let track_id = comp
            .tracks
            .first()
            .map(|t| t.track_id.clone())
            .unwrap_or_else(|| "track_text".to_string());
        let new_clip_id = format!("clip_{}", uuid::Uuid::new_v4().simple());
        let (clip, treatment) = build_preset_clip_and_treatment(
            new_clip_id.clone(),
            track_id,
            start_us,
            3_000_000,
            TextPresetKind::MainTitle,
        );
        comp.text_clips.push(clip);
        if let Some(t) = treatment {
            comp.text_audio.treatments.push(t);
        }
        return Ok(());
    }

    if let Some(slug) = item_id.strip_prefix("subject:") {
        let kind = super::subject_fx::SubjectFxKind::from_slug(slug)?;
        let project_dir = super::proxies::resolve_canonical_project_dir(&comp.project_id).ok();
        super::subject_fx::apply_subject_fx_in_comp(
            comp,
            kind,
            clip_id,
            None,
            project_dir.as_deref(),
        )?;
        return Ok(());
    }

    if let Some(slug) = item_id.strip_prefix("transition:") {
        let kind = super::visual_fx_ir::TransitionKind::from_slug(slug)?;
        super::visual_fx_ir::upsert_transition_in_comp(
            comp,
            clip_id,
            None,
            kind,
            kind.default_duration_us(),
            start_us,
        )?;
        return Ok(());
    }

    if let Some(slug) = item_id.strip_prefix("lut:") {
        let preset = super::visual_fx_ir::ColorLutPreset::from_slug(slug)?;
        let grade = super::visual_fx_ir::ColorGradeSpec::from_lut_preset(preset);
        super::visual_fx_ir::apply_grade_in_comp(comp, clip_id, grade)?;
        return Ok(());
    }

    if let Some(slug) = item_id.strip_prefix("text_art:") {
        super::text_art_presets::apply_text_art_preset(comp, slug, start_us)?;
        return Ok(());
    }

    if let Some(slug) = item_id.strip_prefix("text_tpl:") {
        super::text_art_presets::apply_editorial_text_template(comp, slug, start_us)?;
        return Ok(());
    }

    if let Some(look_slug) = item_id.strip_prefix("adjust:") {
        let target_clip_id = clip_id
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or_else(|| comp.video_clips.first().map(|c| c.clip_id.clone()))
            .or_else(|| comp.image_clips.first().map(|c| c.clip_id.clone()))
            .ok_or_else(|| "Aucun clip visuel cible pour appliquer ce look.".to_string())?;
        let (kind, intensity) = match look_slug {
            "bw_archive" => (CompositionClipEffectKind::Grayscale, 1.0),
            "warm_film" => (CompositionClipEffectKind::Sepia, 0.45),
            "cold_tech" => (CompositionClipEffectKind::ColorAdjust, 0.7),
            _ => (CompositionClipEffectKind::ColorAdjust, 0.8),
        };
        comp.clip_effects.entry(target_clip_id).or_default().push(CompositionClipEffect {
            effect_id: format!("fx_{}", uuid::Uuid::new_v4().simple()),
            kind,
            enabled: true,
            intensity,
        });
        return Ok(());
    }

    if let Some(template_id) = item_id.strip_prefix("template:") {
        let catalog = super::load_template_catalog()?;
        let manifest = catalog
            .visible_manifests()
            .into_iter()
            .find(|m| m.id == template_id)
            .ok_or_else(|| format!("Template introuvable: {template_id}"))?;
        let mut applied_any = false;
        for track in &manifest.timeline_recipe.tracks {
            if super::is_backdrop_track_name(&track.name) {
                continue;
            }
            if super::apply_template_component(
                comp,
                template_id,
                &track.name,
                None,
                start_us,
                &serde_json::Map::new(),
            )
            .is_ok()
            {
                applied_any = true;
            }
        }
        if !applied_any {
            return Err(format!("Aucune piste applicable dans le template {template_id}"));
        }
        return Ok(());
    }

    if let Some(rest) = item_id.strip_prefix("brick:")
        && let Some((template_id, track_name)) = rest.split_once(':')
    {
        super::apply_template_component(
            comp,
            template_id,
            track_name,
            None,
            start_us,
            &serde_json::Map::new(),
        )?;
        return Ok(());
    }

    if let Some(effect_slug) = item_id.strip_prefix("effect:") {
        let target_clip_id = clip_id
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or_else(|| comp.video_clips.first().map(|c| c.clip_id.clone()))
            .or_else(|| comp.image_clips.first().map(|c| c.clip_id.clone()))
            .ok_or_else(|| "Aucun clip cible pour appliquer l'effet.".to_string())?;
        let kind = match effect_slug {
            "grayscale" => CompositionClipEffectKind::Grayscale,
            "sepia" => CompositionClipEffectKind::Sepia,
            "gaussian_blur" => CompositionClipEffectKind::GaussianBlur,
            "drop_shadow" => CompositionClipEffectKind::DropShadow,
            "glow" => CompositionClipEffectKind::Glow,
            "color_adjust" => CompositionClipEffectKind::ColorAdjust,
            "vignette" => CompositionClipEffectKind::Vignette,
            _ => return Err(format!("Effet inconnu: {effect_slug}")),
        };
        comp.clip_effects.entry(target_clip_id).or_default().push(CompositionClipEffect {
            effect_id: format!("fx_{}", uuid::Uuid::new_v4().simple()),
            kind,
            enabled: true,
            intensity: 0.75,
        });
        return Ok(());
    }

    if let Some(world_slug) = item_id.strip_prefix("world:") {
        if let Some(preset) = find_stage_world_preset(world_slug) {
            comp.stage_world = Some(preset.config);
            return Ok(());
        }
        return Err(format!("World 2.5D inconnu: {world_slug}"));
    }

    if let Some(subproject_id) = item_id.strip_prefix("subproject:") {
        let db = crate::storage::Database::open()?;
        insert_subproject_into_composition(&db.connection, comp, subproject_id, start_us)?;
        return Ok(());
    }

    if let Some(sfx_slug) = item_id.strip_prefix("sfx:") {
        let dir = match crate::editing_studio::proxies::resolve_canonical_project_dir(&comp.project_id) {
            Ok(proj_dir) => proj_dir.join("media").join("sfx_cc0"),
            Err(_) => std::env::temp_dir().join("tc_sfx_cc0"),
        };
        super::sfx_pack::apply_sfx_to_composition_in_dir(comp, &dir, sfx_slug, start_us)?;
        return Ok(());
    }

    if item_id.starts_with(asset_vault::CATALOG_PREFIX) {
        let asset = asset_vault::vault_materialize_asset(item_id)?;
        asset_vault::insert_asset_in_composition(comp, &asset, start_us)?;
        return Ok(());
    }

    Err(format!("Identifiant catalogue non pris en charge : {item_id}"))
}

pub fn apply_catalog_item(
    project_id: &str,
    composition_id: Option<&str>,
    item_id: &str,
    playhead_us: Option<i64>,
    clip_id: Option<&str>,
) -> Result<Value, String> {
    // Un actif du Coffre peut demander un long téléchargement : il se termine avant la lecture de
    // la composition, pour ne pas enregistrer ensuite une version devenue périmée.
    let vault_asset = item_id
        .starts_with(asset_vault::CATALOG_PREFIX)
        .then(|| asset_vault::vault_materialize_asset(item_id))
        .transpose()?;
    let mut store = StudioStore::open()?;
    let comps = store.list_compositions(project_id)?;
    let mut comp = if let Some(cid) = composition_id.map(str::trim).filter(|s| !s.is_empty()) {
        comps
            .into_iter()
            .find(|c| c.composition_id == cid)
            .ok_or_else(|| format!("Composition introuvable: {cid}"))?
    } else {
        comps
            .into_iter()
            .next()
            .ok_or_else(|| format!("Aucune composition trouvée pour {project_id}"))?
    };

    let Some(asset) = vault_asset else {
        apply_catalog_item_to_composition(&mut comp, item_id, playhead_us, clip_id)?;
        let saved = store.save_composition(&comp)?;
        return Ok(json!({
            "ok": true,
            "appliedItemId": item_id,
            "composition": saved,
        }));
    };
    let start_us = playhead_us.unwrap_or(0).max(0);
    let inserted = asset_vault::insert_asset_in_composition(&mut comp, &asset, start_us)?;
    if inserted {
        comp = store.save_composition(&comp)?;
    }
    Ok(json!({
        "ok": true,
        "appliedItemId": item_id,
        "insertedInComposition": inserted,
        "localPath": asset.path.to_string_lossy(),
        "composition": comp,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_aggregates_multiple_domains() {
        let query = StudioCatalogQuery::default();
        let res = search_studio_catalog_with_context(
            &query, &HashSet::new(), None, None, None, None,
        )
        .expect("search");
        assert!(res.items.iter().any(|i| i.domain == "text_styles"));
        assert!(res.items.iter().any(|i| i.domain == "effects"));
        assert!(res.items.iter().any(|i| i.domain == "filters_worlds"));
    }

    #[test]
    fn favorite_persists_in_sqlite() {
        let conn = Connection::open_in_memory().expect("sqlite");
        assert!(set_catalog_favorite_in_conn(&conn, "text:main_title", "text_styles", true).expect("set"));
        let favs = list_catalog_favorite_ids_in_conn(&conn).expect("list");
        assert!(favs.contains("text:main_title"));
        assert!(!set_catalog_favorite_in_conn(&conn, "text:main_title", "text_styles", false).expect("unset"));
        let favs2 = list_catalog_favorite_ids_in_conn(&conn).expect("list2");
        assert!(!favs2.contains("text:main_title"));
    }

    #[test]
    fn for_niche_filters_using_channel_dna() {
        let dna = ChannelDna {
            default_world_id: Some("tech_neon".to_string()),
            tone_keywords: vec!["accent".to_string()],
            avoid_rules: vec!["sepia".to_string()],
            ..Default::default()
        };
        let query = StudioCatalogQuery { for_niche: true, ..Default::default() };
        let res = search_studio_catalog_with_context(
            &query,
            &HashSet::new(),
            Some("c1".into()),
            Some("Tech".into()),
            Some(&dna),
            Some("16:9"),
        )
        .expect("search");
        assert!(res.items.iter().any(|i| i.id == "world:tech_neon"));
        assert!(!res.items.iter().any(|i| i.id == "effect:sepia"));
    }

    #[test]
    fn apply_catalog_item_adds_text_and_effect() {
        let mut comp = Composition::blank("proj_1", "Demo");
        apply_catalog_item_to_composition(&mut comp, "text:accent_badge", Some(1_000_000), None)
            .expect("apply text");
        assert_eq!(comp.text_clips.len(), 1);
        let tid = comp.text_clips[0].clip_id.clone();
        assert!(!comp.text_audio.treatments.is_empty());
        apply_catalog_item_to_composition(&mut comp, "adjust:bw_archive", None, Some(&tid))
            .expect("apply adjust");
        assert_eq!(comp.clip_effects.get(&tid).map(|v| v.len()).unwrap_or(0), 1);
        assert!(apply_catalog_item_to_composition(&mut comp, "unknown:xyz", None, None).is_err());
    }

    #[test]
    fn search_has_no_duplicate_ids_and_templates_excludes_text_art() {
        let all = search_studio_catalog(&StudioCatalogQuery::default()).expect("global search");
        let mut seen = HashSet::new();
        for item in &all.items {
            assert!(seen.insert(item.id.clone()), "Duplicate catalog id: {}", item.id);
        }
        let tpls = search_studio_catalog(&StudioCatalogQuery {
            domain: Some("templates".to_string()),
            ..StudioCatalogQuery::default()
        })
        .expect("templates search");
        assert!(
            !tpls
                .items
                .iter()
                .any(|i| i.id.starts_with("text_art:") || i.id.starts_with("text_tpl:"))
        );
    }
}
