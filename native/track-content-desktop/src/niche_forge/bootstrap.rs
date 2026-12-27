use super::{
    ForgeError, ForgeResult, from_hub, from_radar, store::NicheForgeStore,
};
use crate::channel_plan::{PlanError, store::ChannelPlanStore};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const BOOTSTRAP_SCHEMA: &str =
    include_str!("../../schemas/niche-forge-bootstrap-request.v1.schema.json");

#[cfg(test)]
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NicheBootstrapReport {
    pub channel_id: String,
    pub channel_slug: String,
    pub created_channel: bool,
    pub parent_channel_id: Option<String>,
    pub imported_creators_added: usize,
    pub imported_creators_existing: usize,
    pub imported_creators_failed: usize,
    pub stale_creators_pruned: usize,
    pub style_version: Option<u32>,
    pub style_status: Option<String>,
    pub domain_archetype: Option<String>,
    pub style_variation_count: usize,
    pub skills_upserted: usize,
    pub template_version: Option<u32>,
    pub template_step_count: usize,
    pub pillars_upserted: usize,
    pub items_upserted: usize,
    pub warnings: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ParentChannelBootstrapLink {
    channel: String,
    role: Option<String>,
    share_pct: Option<u32>,
    is_primary: Option<bool>,
    notes: Option<String>,
    #[serde(default = "default_true")]
    sync_identity: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct BootstrapRequest {
    channel: Value,
    parent_channel: Option<ParentChannelBootstrapLink>,
    #[serde(default = "default_true")]
    activate: bool,
    #[serde(default)]
    restore_previous_channel: bool,
    #[serde(default)]
    reference_batches: Vec<Value>,
    #[serde(default)]
    sync_creators: bool,
    #[serde(default)]
    prune_stale_creators: bool,
    style: Option<Value>,
    #[serde(default = "default_true")]
    auto_populate_source_creators: bool,
    #[serde(default)]
    skills: Vec<Value>,
    #[serde(default = "default_true")]
    compile_template: bool,
    #[serde(default = "default_true")]
    sync_dna: bool,
    #[serde(default)]
    pillars: Vec<Value>,
    #[serde(default)]
    items: Vec<Value>,
}

fn default_true() -> bool {
    true
}

impl NicheForgeStore {
    pub fn bootstrap_niche(&mut self, payload: &Value) -> ForgeResult<NicheBootstrapReport> {
        self.ensure_unlocked()?;
        validate_bootstrap_schema(payload)?;
        let request: BootstrapRequest = serde_json::from_value(payload.clone()).map_err(|error| {
            ForgeError::invalid(format!("Requête de bootstrap invalide : {error}"))
        })?;
        let workspace = self.hub.bootstrap_summary().map_err(from_hub)?;
        let previous_channel_id = workspace.active_channel.channel_id;
        validate_channel_account(&request.channel, &workspace.active_account.account_id)?;
        let restore_previous_channel = request.restore_previous_channel;
        let result = self.bootstrap_niche_inner(request);
        if restore_previous_channel
            && let Err(restore_error) = self.hub.activate_channel(&previous_channel_id)
        {
            return match result {
                Ok(_) => Err(from_hub(restore_error)),
                Err(error) => Err(ForgeError::new(
                    error.code,
                    format!(
                        "{}; la restauration de la chaîne active a échoué : {}",
                        error.message, restore_error.message
                    ),
                )),
            };
        }
        result
    }

    fn bootstrap_niche_inner(
        &mut self,
        mut request: BootstrapRequest,
    ) -> ForgeResult<NicheBootstrapReport> {
        let slug = channel_slug(&request.channel)?;
        let existing = self
            .hub
            .list_channels(None, false)
            .map_err(from_hub)?
            .into_iter()
            .find(|channel| channel.slug == slug);
        let (channel, created_channel) = match existing {
            Some(channel) => {
                if request.activate {
                    self.hub
                        .activate_channel(&channel.channel_id)
                        .map_err(from_hub)?;
                }
                (channel, false)
            }
            None => (
                self.hub
                    .create_channel(&request.channel, request.activate)
                    .map_err(from_hub)?,
                true,
            ),
        };
        let channel_id = channel.channel_id.clone();
        let mut imported_creators_added = 0;
        let mut imported_creators_existing = 0;
        let mut imported_creators_failed = 0;
        let mut stale_creators_pruned = 0;
        let mut skills_upserted = 0;
        let mut pillars_upserted = 0;
        let mut items_upserted = 0;
        let mut warnings = Vec::new();

        for batch in &mut request.reference_batches {
            validate_scope(batch, &channel_id, "referenceBatches")?;
            let report = self.import_channels_batch(Some(&channel_id), batch)?;
            imported_creators_added += report.added_count;
            imported_creators_existing += report.existing_count;
            imported_creators_failed += report.failed_count;
            warnings.extend(report.sync_warnings);
        }

        if request.sync_creators {
            match self.creators.sync(Some(&channel_id), None, false) {
                Ok(report) => warnings.extend(report.warnings),
                Err(error) => warnings.push(error.message),
            }
        }
        if request.prune_stale_creators {
            let health = self
                .creators
                .health_report(Some(&channel_id))
                .map_err(from_radar)?;
            for stale in health.stale_creators {
                self.creators
                    .remove_creator(Some(&channel_id), &stale.creator_id)
                    .map_err(from_radar)?;
                stale_creators_pruned += 1;
            }
        }

        if let Some(style) = request.style.as_mut() {
            validate_scope(style, &channel_id, "style")?;
            prepare_style(
                self,
                style,
                &channel_id,
                request.auto_populate_source_creators,
            )?;
            self.save_style(Some(&channel_id), style)?;
        }
        for skill in &mut request.skills {
            validate_scope(skill, &channel_id, "skills")?;
            self.upsert_skill(Some(&channel_id), skill)?;
            skills_upserted += 1;
        }

        let compiled_template = if request.compile_template {
            Some(self.compile_template(Some(&channel_id), None)?)
        } else {
            self.template_get(Some(&channel_id))?
        };
        let style = self.style_get(Some(&channel_id))?;
        if request.sync_dna && style.is_some() {
            self.sync_dna(Some(&channel_id))?;
        }

        if !request.pillars.is_empty() || !request.items.is_empty() {
            let mut plan = self.open_channel_plan()?;
            for pillar in &mut request.pillars {
                validate_scope(pillar, &channel_id, "pillars")?;
                plan.upsert_pillar(Some(&channel_id), pillar)
                    .map_err(from_plan)?;
                pillars_upserted += 1;
            }
            let mut known_items = plan
                .list_items(Some(&channel_id), None, Some("all"))
                .map_err(from_plan)?;
            for item in &mut request.items {
                validate_scope(item, &channel_id, "items")?;
                if item.get("itemId").is_none()
                    && let Some(title) = item.get("title").and_then(Value::as_str)
                    && let Some(existing) = known_items
                        .iter()
                        .find(|existing| existing.title == title.trim())
                {
                    item["itemId"] = json!(existing.item_id);
                }
                let saved = plan
                    .upsert_item(Some(&channel_id), item)
                    .map_err(from_plan)?;
                if let Some(existing) = known_items
                    .iter_mut()
                    .find(|existing| existing.item_id == saved.item_id)
                {
                    *existing = saved;
                } else {
                    known_items.push(saved);
                }
                items_upserted += 1;
            }
        }

        let parent_channel_id = if let Some(parent) = request.parent_channel {
            let linked_parent = self
                .hub
                .link_niche(
                    &parent.channel,
                    crate::workspace_hub::store::NicheLinkInput {
                        niche_ref: channel_id.clone(),
                        role: parent.role,
                        share_pct: parent.share_pct,
                        is_primary: parent.is_primary,
                        notes: parent.notes,
                    },
                    parent.sync_identity,
                )
                .map_err(from_hub)?;
            Some(linked_parent.channel_id)
        } else {
            None
        };

        Ok(NicheBootstrapReport {
            channel_id,
            channel_slug: channel.slug,
            created_channel,
            parent_channel_id,
            imported_creators_added,
            imported_creators_existing,
            imported_creators_failed,
            stale_creators_pruned,
            style_version: style.as_ref().map(|style| style.version),
            style_status: style.as_ref().map(|style| style.status.clone()),
            domain_archetype: style.as_ref().map(|style| style.domain_archetype.clone()),
            style_variation_count: style
                .as_ref()
                .map_or(0, |style| style.style_variations.len()),
            skills_upserted,
            template_version: compiled_template.as_ref().map(|template| template.version),
            template_step_count: compiled_template.map_or(0, |template| template.steps.len()),
            pillars_upserted,
            items_upserted,
            warnings,
        })
    }

    fn open_channel_plan(&self) -> ForgeResult<ChannelPlanStore> {
        #[cfg(test)]
        {
            let path = self.database.connection.path().ok_or_else(|| {
                ForgeError::new(
                    "database_path_unavailable",
                    "Le chemin SQLite de la niche est requis pour ouvrir le plan isolé.",
                )
            })?;
            let mut root = PathBuf::from(path);
            // Database::open_at stores the file under TrackContent/Desktop/track-content.db.
            for _ in 0..3 {
                if !root.pop() {
                    return Err(ForgeError::new(
                        "database_path_invalid",
                        "Le chemin SQLite de la niche ne contient pas son dossier de profil.",
                    ));
                }
            }
            ChannelPlanStore::from_path(&root).map_err(from_plan)
        }
        #[cfg(not(test))]
        {
            ChannelPlanStore::open().map_err(from_plan)
        }
    }
}

fn validate_bootstrap_schema(payload: &Value) -> ForgeResult<()> {
    crate::workspace_hub::store::validate_json_schema_request(payload, BOOTSTRAP_SCHEMA)
        .map_err(|error| ForgeError::invalid(format!("Requête de bootstrap hors schéma : {error}")))
}

fn channel_slug(channel: &Value) -> ForgeResult<String> {
    let name = channel
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| ForgeError::invalid("channel.name est requis."))?;
    if name.trim().is_empty() {
        return Err(ForgeError::invalid("channel.name ne peut pas être vide."));
    }
    for (camel, snake) in [
        ("accountId", "account_id"),
        ("nicheTopic", "niche_topic"),
        ("targetFormat", "target_format"),
        ("accentColor", "accent_color"),
    ] {
        if channel.get(camel).is_some() && channel.get(snake).is_some() {
            return Err(ForgeError::invalid(format!(
                "channel ne peut pas contenir simultanément {camel} et {snake}."
            )));
        }
    }
    let raw = channel
        .get("slug")
        .and_then(Value::as_str)
        .unwrap_or(name);
    let mut slug = String::new();
    let mut previous_dash = false;
    for character in raw.trim().to_ascii_lowercase().chars() {
        if character.is_ascii_lowercase() || character.is_ascii_digit() {
            slug.push(character);
            previous_dash = false;
        } else if !previous_dash && !slug.is_empty() {
            slug.push('-');
            previous_dash = true;
        }
    }
    let slug = slug.trim_matches('-');
    let slug = if slug.len() < 2 { "chaine" } else { slug };
    if slug.len() > 48 {
        return Err(ForgeError::invalid(
            "Le slug doit contenir 2 à 48 caractères parmi a-z, 0-9 et -.",
        ));
    }
    Ok(slug.to_owned())
}

fn validate_channel_account(channel: &Value, active_account_id: &str) -> ForgeResult<()> {
    for key in ["accountId", "account_id"] {
        if channel
            .get(key)
            .and_then(Value::as_str)
            .is_some_and(|account_id| account_id.trim() != active_account_id)
        {
            return Err(ForgeError::new(
                "account_not_active",
                "Connectez-vous au compte cible avant d’y créer une chaîne.",
            ));
        }
    }
    Ok(())
}

fn validate_scope(value: &mut Value, channel_id: &str, field: &str) -> ForgeResult<()> {
    let object = value
        .as_object_mut()
        .ok_or_else(|| ForgeError::invalid(format!("{field} doit être un objet JSON.")))?;
    for key in ["channelId", "channel_id"] {
        if let Some(scope) = object.remove(key) {
            let scope = scope.as_str().ok_or_else(|| {
                ForgeError::invalid(format!("{field}.{key} doit être une chaîne."))
            })?;
            if scope.trim() != channel_id {
                return Err(ForgeError::invalid(format!(
                    "{field}.{key} doit correspondre à la chaîne du bootstrap."
                )));
            }
        }
    }
    Ok(())
}

fn prepare_style(
    store: &NicheForgeStore,
    style: &mut Value,
    channel_id: &str,
    auto_populate: bool,
) -> ForgeResult<()> {
    let object = style
        .as_object_mut()
        .ok_or_else(|| ForgeError::invalid("style doit être un objet JSON."))?;
    let source_creators = match object.get("sourceCreators") {
        Some(Value::Array(sources)) => sources.len(),
        Some(_) => {
            return Err(ForgeError::invalid(
                "style.sourceCreators doit être un tableau.",
            ));
        }
        None => 0,
    };
    if source_creators == 0 && auto_populate {
        let pack = store.study_pack(Some(channel_id), 8, None, false)?;
        let sources = pack
            .creators
            .iter()
            .take(8)
            .map(|bundle| {
                json!({
                    "creatorId": bundle.creator.creator_id.clone(),
                    "creatorTitle": bundle.creator.title.clone(),
                    "youtubeChannelId": bundle.creator.youtube_channel_id.clone(),
                    "studiedVideoIds": bundle.top_videos.iter().take(5)
                        .map(|video| video.youtube_video_id.clone()).collect::<Vec<_>>(),
                    "adoptedStrengths": ["Référence à étudier avant toute synthèse"]
                })
            })
            .collect::<Vec<_>>();
        object.insert("sourceCreators".to_owned(), Value::Array(sources));
    }
    let final_source_count = object
        .get("sourceCreators")
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    let allow_single_creator = object
        .get("allowSingleCreator")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if final_source_count < 2
        && !allow_single_creator
        && object.get("status").and_then(Value::as_str) == Some("ready")
    {
        object.insert("status".to_owned(), json!("draft"));
    }
    Ok(())
}

fn from_plan(error: PlanError) -> ForgeError {
    ForgeError::new(error.code, error.message)
}

#[cfg(test)]
mod tests {
    use super::{channel_slug, validate_bootstrap_schema};
    use serde_json::json;

    #[test]
    fn channel_slug_matches_workspace_normalization() {
        assert_eq!(
            channel_slug(&json!({ "name": "BenchLab — Logiciels & IA" })).unwrap(),
            "benchlab-logiciels-ia"
        );
        assert_eq!(
            channel_slug(&json!({ "name": "Niche", "slug": "BENCH-LAB" })).unwrap(),
            "bench-lab"
        );
    }

    #[test]
    fn bootstrap_request_schema_is_self_contained_and_rejects_unknown_root_fields() {
        let valid = json!({ "channel": { "name": "Niche test" } });
        assert!(validate_bootstrap_schema(&valid).is_ok());
        assert!(validate_bootstrap_schema(&json!({
            "channel": { "name": "Niche test" },
            "unknown": true
        }))
        .is_err());
        assert!(validate_bootstrap_schema(&json!({
            "channel": { "name": "Niche test" },
            "skills": [{
                "slug": "bad/slug",
                "phase": "visuals",
                "title": "Visuels",
                "objective": "Construire la liste de plans",
                "rules": ["Associer un format à chaque beat."]
            }]
        }))
        .is_err());
        assert!(validate_bootstrap_schema(&json!({
            "channel": { "name": "Niche test" },
            "items": [{ "title": "Sujet", "sourceVideoIds": ["video-1", "video-1"] }]
        }))
        .is_err());
        assert!(validate_bootstrap_schema(&json!({
            "channel": { "name": "Niche test" },
            "style": {
                "title": "Style",
                "sourceCreators": [{
                    "creatorId": "creator-1",
                    "creatorTitle": "Créateur",
                    "adoptedStrengths": []
                }]
            }
        }))
        .is_err());
    }
}
