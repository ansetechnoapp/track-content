//! Store SQLite auto-initialisé de la Forge de niche, isolé par compte et niche.

use super::{
    BatchImportItem, BatchImportReport, ForgeError, ForgeResult, MAX_BATCH_ENTRIES,
    NicheForgeSummary, NicheStudyPack, StaleCreatorNotice, StudyCreatorBundle,
    StudyTierCoverage, StudyTierGroups, SyncDnaReport, database_error,
    from_hub, from_radar, normalize_keys, text_between,
};
use crate::creators_radar::{CreatorRecord, store::CreatorsRadarStore, youtube};
use crate::storage::Database;
use crate::workspace_hub::{ChannelRecord, store::WorkspaceHubStore};
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Duration;

const SCHEMA_SQL: &str = "
CREATE TABLE IF NOT EXISTS niche_style_profiles (
    profile_id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL,
    channel_id TEXT NOT NULL UNIQUE,
    version INTEGER NOT NULL DEFAULT 1,
    status TEXT NOT NULL DEFAULT 'draft',
    title TEXT NOT NULL,
    editorial_identity TEXT NOT NULL DEFAULT '',
    source_creators_json TEXT NOT NULL DEFAULT '[]',
    hook_formula_json TEXT NOT NULL DEFAULT '{}',
    pacing_rules_json TEXT NOT NULL DEFAULT '{}',
    visual_grammar_json TEXT NOT NULL DEFAULT '{}',
    audio_signature_json TEXT NOT NULL DEFAULT '{}',
    narrative_arc_json TEXT NOT NULL DEFAULT '{}',
    thumbnail_formula_json TEXT NOT NULL DEFAULT '{}',
    avoid_rules_json TEXT NOT NULL DEFAULT '[]',
    synthesized_by_agent TEXT NOT NULL DEFAULT '',
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_niche_style_account_channel
    ON niche_style_profiles(account_id, channel_id);
CREATE TABLE IF NOT EXISTS niche_skills (
    skill_id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL,
    channel_id TEXT NOT NULL,
    slug TEXT NOT NULL,
    phase TEXT NOT NULL,
    title TEXT NOT NULL,
    objective TEXT NOT NULL,
    rules_json TEXT NOT NULL DEFAULT '[]',
    parameters_json TEXT NOT NULL DEFAULT '{}',
    allowed_commands_json TEXT NOT NULL DEFAULT '[]',
    auto_checks_json TEXT NOT NULL DEFAULT '[]',
    source_creator_ids_json TEXT NOT NULL DEFAULT '[]',
    extends_global_skills_json TEXT NOT NULL DEFAULT '[]',
    priority INTEGER NOT NULL DEFAULT 50,
    enabled INTEGER NOT NULL DEFAULT 1,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    UNIQUE(channel_id, slug)
);
CREATE INDEX IF NOT EXISTS idx_niche_skills_channel_phase
    ON niche_skills(channel_id, phase, enabled, priority DESC);
CREATE TABLE IF NOT EXISTS niche_plan_templates (
    template_id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL,
    channel_id TEXT NOT NULL UNIQUE,
    version INTEGER NOT NULL DEFAULT 1,
    title TEXT NOT NULL,
    steps_json TEXT NOT NULL DEFAULT '[]',
    compiled_from_profile_version INTEGER NOT NULL DEFAULT 0,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);";

#[derive(Clone)]
pub(crate) struct ForgeContext {
    pub account_id: String,
    pub channel_id: String,
    pub channel_name: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct BatchRequest {
    urls: Option<Vec<String>>,
    raw_text: Option<String>,
    notes: Option<String>,
    sync_after: Option<bool>,
    reference_tier: Option<String>,
    market_lang: Option<String>,
    cadence_target_days: Option<u32>,
}

pub struct NicheForgeStore {
    pub(super) database: Database,
    pub(super) hub: WorkspaceHubStore,
    pub(super) creators: CreatorsRadarStore,
}

impl NicheForgeStore {
    pub fn open() -> ForgeResult<Self> {
        let database = Database::open().map_err(database_error)?;
        let hub = WorkspaceHubStore::open().map_err(from_hub)?;
        let creators = CreatorsRadarStore::open().map_err(from_radar)?;
        Self::build(database, hub, creators)
    }

    #[cfg(test)]
    pub(crate) fn from_path(path: &std::path::Path) -> ForgeResult<Self> {
        let open = || Database::open_at(path).map_err(database_error);
        let hub = WorkspaceHubStore::from_database(open()?).map_err(from_hub)?;
        let radar_hub = WorkspaceHubStore::from_database(open()?).map_err(from_hub)?;
        let creators = CreatorsRadarStore::from_isolated(open()?, radar_hub).map_err(from_radar)?;
        Self::build(open()?, hub, creators)
    }

    pub(crate) fn from_db_path(db_path: &std::path::Path) -> ForgeResult<Self> {
        let open = || {
            let conn = rusqlite::Connection::open(db_path).map_err(database_error)?;
            Ok(Database { connection: conn })
        };
        let hub = WorkspaceHubStore::from_database(open()?).map_err(from_hub)?;
        let radar_hub = WorkspaceHubStore::from_database(open()?).map_err(from_hub)?;
        let creators = CreatorsRadarStore::from_isolated(open()?, radar_hub).map_err(from_radar)?;
        Self::build(open()?, hub, creators)
    }

    fn build(
        database: Database,
        hub: WorkspaceHubStore,
        creators: CreatorsRadarStore,
    ) -> ForgeResult<Self> {
        database
            .connection
            .busy_timeout(Duration::from_secs(2))
            .map_err(database_error)?;
        let store = Self {
            database,
            hub,
            creators,
        };
        store.initialize()?;
        Ok(store)
    }

    fn initialize(&self) -> ForgeResult<()> {
        self.database
            .connection
            .execute_batch(SCHEMA_SQL)
            .map_err(database_error)?;
        self.ensure_niche_skills_columns()?;
        self.ensure_style_profile_columns()
    }

    fn ensure_style_profile_columns(&self) -> ForgeResult<()> {
        let mut statement = self
            .database
            .connection
            .prepare("PRAGMA table_info(niche_style_profiles)")
            .map_err(database_error)?;
        let columns = statement
            .query_map([], |row| row.get::<_, String>(1))
            .map_err(database_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(database_error)?;
        if !columns.iter().any(|column| column == "review_policy_json") {
            crate::storage::add_column(
                &self.database.connection,
                "ALTER TABLE niche_style_profiles ADD COLUMN review_policy_json TEXT NOT NULL DEFAULT '{}'",
            )
            .map_err(database_error)?;
        }
        if !columns.iter().any(|column| column == "domain_archetype") {
            crate::storage::add_column(
                &self.database.connection,
                "ALTER TABLE niche_style_profiles ADD COLUMN domain_archetype TEXT NOT NULL DEFAULT 'custom'",
            )
            .map_err(database_error)?;
        }
        if !columns.iter().any(|column| column == "style_variations_json") {
            crate::storage::add_column(
                &self.database.connection,
                "ALTER TABLE niche_style_profiles ADD COLUMN style_variations_json TEXT NOT NULL DEFAULT '[]'",
            )
            .map_err(database_error)?;
        }
        if !columns.iter().any(|column| column == "golden_examples_json") {
            crate::storage::add_column(
                &self.database.connection,
                "ALTER TABLE niche_style_profiles ADD COLUMN golden_examples_json TEXT NOT NULL DEFAULT '[]'",
            )
            .map_err(database_error)?;
        }
        Ok(())
    }

    fn ensure_niche_skills_columns(&self) -> ForgeResult<()> {
        let mut statement = self
            .database
            .connection
            .prepare("PRAGMA table_info(niche_skills)")
            .map_err(database_error)?;
        let columns = statement
            .query_map([], |row| row.get::<_, String>(1))
            .map_err(database_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(database_error)?;
        if !columns
            .iter()
            .any(|column| column == "extends_global_skills_json")
        {
            crate::storage::add_column(
                &self.database.connection,
                "ALTER TABLE niche_skills ADD COLUMN extends_global_skills_json TEXT NOT NULL DEFAULT '[]'",
            )
            .map_err(database_error)?;
        }
        Ok(())
    }

    pub(crate) fn active_context(&self, channel_id: Option<&str>) -> ForgeResult<ForgeContext> {
        let summary = self.hub.bootstrap_summary().map_err(from_hub)?;
        let channel = match channel_id.map(str::trim).filter(|id| !id.is_empty()) {
            Some(id) => summary
                .channels
                .iter()
                .find(|channel| channel.channel_id == id)
                .ok_or_else(|| {
                    ForgeError::new(
                        "channel_not_found",
                        "Cette niche n’appartient pas au compte actif.",
                    )
                })?,
            None => &summary.active_channel,
        };
        Ok(ForgeContext {
            account_id: summary.active_account.account_id,
            channel_id: channel.channel_id.clone(),
            channel_name: channel.name.clone(),
        })
    }

    pub(crate) fn ensure_unlocked(&self) -> ForgeResult<()> {
        if self.hub.bootstrap_summary().map_err(from_hub)?.locked {
            return Err(ForgeError::new(
                "account_locked",
                "Le compte est verrouillé; déverrouillez-le avant de modifier la Forge de niche.",
            ));
        }
        Ok(())
    }

    pub(super) fn channel_record(&self, context: &ForgeContext) -> ForgeResult<ChannelRecord> {
        self.hub
            .bootstrap_summary()
            .map_err(from_hub)?
            .channels
            .into_iter()
            .find(|channel| channel.channel_id == context.channel_id)
            .ok_or_else(|| ForgeError::new("channel_not_found", "Niche introuvable."))
    }

    pub fn summary(&self, channel_id: Option<&str>) -> ForgeResult<NicheForgeSummary> {
        let context = self.active_context(channel_id)?;
        let channel = self.channel_record(&context)?;
        let creator_count = self
            .creators
            .list_youtube_creators(Some(&context.channel_id))
            .map_err(from_radar)?
            .len();
        let style = self.style_for(&context)?;
        let skills = self.skills_for(&context, None, false)?;
        let template = self.template_for(&context)?;
        Ok(NicheForgeSummary {
            account_id: context.account_id,
            channel_id: context.channel_id,
            channel_name: context.channel_name,
            niche_topic: channel.niche_topic,
            creator_count,
            ready_for_multi_creator_synthesis: creator_count >= 2,
            style_status: style.as_ref().map(|style| style.status.clone()),
            style_version: style.as_ref().map(|style| style.version),
            skill_count: skills.len(),
            enabled_skill_count: skills.iter().filter(|skill| skill.enabled).count(),
            has_compiled_template: template.is_some(),
            template_step_count: template.map_or(0, |template| template.steps.len()),
        })
    }

    pub fn summary_json(&self, channel_id: Option<&str>) -> ForgeResult<Value> {
        serde_json::to_value(self.summary(channel_id)?).map_err(super::serialization_error)
    }

    pub fn study_pack(
        &self,
        channel_id: Option<&str>,
        max_videos_per_creator: usize,
        window_days: Option<u32>,
        include_stale: bool,
    ) -> ForgeResult<NicheStudyPack> {
        if !(1..=25).contains(&max_videos_per_creator) {
            return Err(ForgeError::invalid(
                "maxVideosPerCreator doit être compris entre 1 et 25.",
            ));
        }
        let window_days_applied = window_days
            .unwrap_or(crate::creators_radar::DEFAULT_STUDY_WINDOW_DAYS)
            .min(3650);
        let cutoff_ms = if window_days_applied > 0 {
            Some(crate::creators_radar::now_ms() - i64::from(window_days_applied) * 86_400_000)
        } else {
            None
        };
        let context = self.active_context(channel_id)?;
        let channel = self.channel_record(&context)?;
        let creators = self
            .creators
            .list_youtube_creators(Some(&context.channel_id))
            .map_err(from_radar)?;
        let mut bundles = Vec::with_capacity(creators.len());
        let mut stale_creators_excluded = Vec::new();
        let mut local_ids = Vec::new();
        let mut us_ids = Vec::new();
        let mut rising_ids = Vec::new();

        for creator in creators {
            if !include_stale && creator.freshness_status == "stale" {
                stale_creators_excluded.push(StaleCreatorNotice {
                    creator_id: creator.creator_id.clone(),
                    title: creator.title.clone(),
                    reference_tier: creator.reference_tier.clone(),
                    last_upload_at_ms: creator.last_upload_at_ms,
                    median_upload_interval_days: creator.median_upload_interval_days,
                });
                continue;
            }
            let all_videos = self
                .creators
                .list_videos(
                    Some(&context.channel_id),
                    "followed",
                    Some(&creator.creator_id),
                    false,
                    200,
                    None,
                    None,
                )
                .map_err(from_radar)?;
            let mut patterns = Vec::new();
            let mut videos = Vec::new();
            for video in all_videos {
                let video_patterns = self
                    .creators
                    .list_patterns(Some(&context.channel_id), &video.video_id)
                    .map_err(from_radar)?;
                let has_patterns = !video_patterns.is_empty();
                patterns.extend(video_patterns);
                let in_window = video.published_at_ms <= 0
                    || cutoff_ms.is_none_or(|cutoff| video.published_at_ms >= cutoff);
                if in_window || has_patterns {
                    videos.push(video);
                }
            }
            videos.sort_by(|a, b| {
                b.outlier_ratio
                    .partial_cmp(&a.outlier_ratio)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then(b.view_count.cmp(&a.view_count))
            });
            videos.truncate(max_videos_per_creator);
            match creator.reference_tier.as_str() {
                "local_leaders" => local_ids.push(creator.creator_id.clone()),
                "rising_challengers" => rising_ids.push(creator.creator_id.clone()),
                _ => us_ids.push(creator.creator_id.clone()),
            }
            bundles.push(StudyCreatorBundle {
                creator,
                top_videos: videos,
                patterns,
            });
        }
        let creator_count = bundles.len();
        let ready = creator_count >= 2;
        let ready_tri_tier =
            !local_ids.is_empty() && us_ids.len() >= 2 && !rising_ids.is_empty() && creator_count >= 4;
        let mut guidance = if ready {
            "Prêt pour la synthèse croisée multi-créateurs : combinez ton local (`local_leaders`), qualité/rythme (`us_vanguard`) et signaux émergents (`rising_challengers`) sans cloner un seul créateur.".to_owned()
        } else {
            "Ajoutez au moins 2 chaînes YouTube actives dans cette niche pour synthétiser un style multi-créateurs original.".to_owned()
        };
        if !ready_tri_tier {
            guidance.push_str(" Couverture tri-pôles incomplète (cible : >=1 local_leaders, >=2 us_vanguard, >=1 rising_challengers).");
        }
        if !stale_creators_excluded.is_empty() {
            guidance.push_str(&format!(
                " {} chaîne(s) dormante(s) (`stale`) exclue(s) par défaut.",
                stale_creators_excluded.len()
            ));
        }
        Ok(NicheStudyPack {
            channel,
            creator_count,
            creators_with_videos_count: bundles
                .iter()
                .filter(|bundle| !bundle.top_videos.is_empty())
                .count(),
            studied_pattern_count: bundles.iter().map(|bundle| bundle.patterns.len()).sum(),
            ready_for_multi_creator_synthesis: ready,
            synthesis_guidance: guidance,
            window_days_applied,
            include_stale,
            stale_creators_excluded,
            tier_coverage: StudyTierCoverage {
                local_leaders_count: local_ids.len(),
                us_vanguard_count: us_ids.len(),
                rising_challengers_count: rising_ids.len(),
                ready_for_tri_tier_synthesis: ready_tri_tier,
            },
            tier_groups: StudyTierGroups {
                local_calibration_creator_ids: local_ids,
                us_vanguard_creator_ids: us_ids,
                rising_signals_creator_ids: rising_ids,
            },
            creators: bundles,
            current_style: self.style_for(&context)?,
            current_skills_count: self.skills_for(&context, None, false)?.len(),
            has_compiled_template: self.template_for(&context)?.is_some(),
        })
    }

    pub fn import_channels_batch(
        &mut self,
        channel_id: Option<&str>,
        payload: &Value,
    ) -> ForgeResult<BatchImportReport> {
        self.ensure_unlocked()?;
        let context = self.active_context(channel_id)?;
        let request: BatchRequest = serde_json::from_value(normalize_keys(payload))
            .map_err(|error| ForgeError::invalid(format!("Requête d’import invalide : {error}")))?;
        let notes = match request.notes.as_deref() {
            Some(notes) => Some(text_between(notes, 0, 500, "notes")?).filter(|n| !n.is_empty()),
            None => None,
        };
        let entries = collect_entries(&request)?;
        let mut known = self
            .creators
            .list_youtube_creators(Some(&context.channel_id))
            .map_err(from_radar)?;
        let mut items = Vec::with_capacity(entries.len());
        let (mut added, mut existing, mut failed) = (0, 0, 0);
        let has_tier_update = request.reference_tier.is_some()
            || request.market_lang.is_some()
            || request.cadence_target_days.is_some();
        for input in &entries {
            let item = match find_existing(&known, input) {
                Some(creator) => {
                    if has_tier_update {
                        let mut patch = json!({});
                        if let Some(tier) = &request.reference_tier {
                            patch["referenceTier"] = json!(tier);
                        }
                        if let Some(lang) = &request.market_lang {
                            patch["marketLang"] = json!(lang);
                        }
                        if let Some(cadence) = request.cadence_target_days {
                            patch["cadenceTargetDays"] = json!(cadence);
                        }
                        match self.creators.update_creator(
                            Some(&context.channel_id),
                            &creator.creator_id,
                            &patch,
                        ) {
                            Ok(updated) => {
                                existing += 1;
                                batch_item(input, "existing", Some(&updated), None)
                            }
                            Err(error) => {
                                failed += 1;
                                batch_item(input, "failed", None, Some(error.message))
                            }
                        }
                    } else {
                        existing += 1;
                        batch_item(input, "existing", Some(creator), None)
                    }
                }
                None => {
                    let mut body = json!({ "channel_input": input });
                    if let Some(notes) = &notes {
                        body["notes"] = json!(notes);
                    }
                    if let Some(tier) = &request.reference_tier {
                        body["reference_tier"] = json!(tier);
                    }
                    if let Some(lang) = &request.market_lang {
                        body["market_lang"] = json!(lang);
                    }
                    if let Some(cadence) = request.cadence_target_days {
                        body["cadence_target_days"] = json!(cadence);
                    }
                    match self.creators.add_creator(Some(&context.channel_id), &body) {
                        Ok(creator) => {
                            added += 1;
                            let item = batch_item(input, "added", Some(&creator), None);
                            known.push(creator);
                            item
                        }
                        Err(error) => {
                            failed += 1;
                            batch_item(input, "failed", None, Some(error.message))
                        }
                    }
                }
            };
            items.push(item);
        }
        let (mut synced, mut warnings) = (false, Vec::new());
        if request.sync_after == Some(true) {
            match self.creators.sync(Some(&context.channel_id), None, false) {
                Ok(report) => {
                    synced = true;
                    warnings = report.warnings;
                }
                Err(error) => warnings.push(error.message),
            }
        }
        Ok(BatchImportReport {
            account_id: context.account_id,
            channel_id: context.channel_id,
            channel_name: context.channel_name,
            total_submitted: entries.len(),
            added_count: added,
            existing_count: existing,
            failed_count: failed,
            synced,
            sync_warnings: warnings,
            items,
        })
    }

    pub(super) fn sync_dna_for_context(
        &mut self,
        context: &ForgeContext,
    ) -> ForgeResult<Option<SyncDnaReport>> {
        let Some(style) = self.style_for(context)? else {
            return Ok(None);
        };
        let skills = self.skills_for(context, None, true)?;
        let slugs: Vec<String> = skills.iter().take(20).map(|skill| skill.slug.clone()).collect();
        let mut dna = self.channel_record(context)?.dna;
        if !style.editorial_identity.is_empty() {
            dna.editorial_promise = style.editorial_identity.clone();
        }
        dna.target_cut_interval_sec = style.pacing_rules.target_cut_interval_sec as f32;
        dna.target_lufs = style.audio_signature.target_lufs as f32;
        if let Some(world) = &style.visual_grammar.default_world_id {
            dna.default_world_id = Some(world.clone());
        }
        dna.avoid_rules = style.avoid_rules.iter().take(20).cloned().collect();
        dna.preferred_skills = slugs.clone();
        let dna_value = serde_json::to_value(&dna).map_err(super::serialization_error)?;
        let channel = self
            .hub
            .update_channel(&context.channel_id, &json!({ "dna": dna_value }))
            .map_err(from_hub)?;
        Ok(Some(SyncDnaReport {
            channel_id: context.channel_id.clone(),
            profile_version: style.version,
            synced_skill_slugs: slugs,
            updated_dna: channel.dna,
        }))
    }

    pub fn sync_dna(&mut self, channel_id: Option<&str>) -> ForgeResult<SyncDnaReport> {
        self.ensure_unlocked()?;
        let context = self.active_context(channel_id)?;
        self.sync_dna_for_context(&context)?.ok_or_else(|| {
            ForgeError::new(
                "style_not_found",
                "Enregistrez d’abord un style de niche avant de synchroniser l’ADN.",
            )
        })
    }
}

fn collect_entries(request: &BatchRequest) -> ForgeResult<Vec<String>> {
    let urls = request.urls.as_deref().unwrap_or_default();
    if urls.len() > MAX_BATCH_ENTRIES {
        return Err(ForgeError::invalid("urls : 30 entrées maximum."));
    }
    let raw = request.raw_text.as_deref().unwrap_or_default();
    if raw.chars().count() > 16_000 {
        return Err(ForgeError::invalid("rawText : 16 000 caractères maximum."));
    }
    let from_text = raw
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .flat_map(|line| line.split(|c: char| c.is_whitespace() || c == ',' || c == ';'))
        .map(str::to_owned);
    let mut seen = std::collections::HashSet::new();
    let entries: Vec<String> = urls
        .iter()
        .cloned()
        .chain(from_text)
        .map(|entry| entry.trim().to_owned())
        .filter(|entry| !entry.is_empty() && seen.insert(entry.to_lowercase()))
        .collect();
    if entries.is_empty() {
        return Err(ForgeError::invalid(
            "Fournissez au moins un lien de chaîne dans urls ou rawText.",
        ));
    }
    if entries.len() > MAX_BATCH_ENTRIES {
        return Err(ForgeError::invalid(
            "Maximum 30 entrées uniques par import express.",
        ));
    }
    Ok(entries)
}

fn find_existing<'a>(known: &'a [CreatorRecord], input: &str) -> Option<&'a CreatorRecord> {
    let reference = youtube::parse_channel_reference(input).ok()?;
    let handle = reference.handle.trim_start_matches('@').to_lowercase();
    known.iter().find(|creator| {
        reference
            .youtube_channel_id
            .as_deref()
            .is_some_and(|id| id == creator.youtube_channel_id)
            || (!handle.is_empty()
                && creator.handle.trim_start_matches('@').to_lowercase() == handle)
    })
}

fn batch_item(
    input: &str,
    status: &str,
    creator: Option<&CreatorRecord>,
    error: Option<String>,
) -> BatchImportItem {
    BatchImportItem {
        input: input.to_owned(),
        status: status.to_owned(),
        creator_id: creator.map(|creator| creator.creator_id.clone()),
        title: creator.map(|creator| creator.title.clone()),
        error,
    }
}
