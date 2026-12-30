//! CRUD des sujets vidéo, réordonnancement, pont CreatorsRadar et Brief Remake YouTube (Lot 3A).

use super::published_link::PublishedLink;
use super::store::{ITEM_COLUMNS, item_from_row, seed_json};
use super::{
    ChannelPlanItemRecord, ITEM_CREATED_BY, ITEM_STATUSES, MAX_ITEMS_PER_CHANNEL, PlanError,
    PlanResult, SHORT_VIDEO_MAX_SEC, TopicSkillSeed, clip, database_error, from_planner,
    from_radar, now_ms, parse_payload, text_between, text_list, validate_iso_date,
};
use crate::active_planner::verifier;
use crate::creators_radar::{CreatorVideoRecord, VideoPatternRecord};
use crate::workspace_hub::{MAX_VIDEO_DURATION_SEC, MIN_VIDEO_DURATION_SEC};
use rusqlite::{OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct ItemUpsertRequest {
    item_id: Option<String>,
    pillar_id: Option<String>,
    clear_pillar: bool,
    title: String,
    angle: Option<String>,
    hook_seed: Option<String>,
    target_audience_promise: Option<String>,
    thumbnail_concept: Option<String>,
    target_duration_sec: Option<u32>,
    source_video_ids: Option<Vec<String>>,
    source_gap_ids: Option<Vec<String>>,
    project_skill_seed: Option<TopicSkillSeed>,
    #[serde(default)]
    monetization_plan: Option<super::MonetizationPlan>,
    style_variation_id: Option<String>,
    published_url: Option<String>,
    published_external_id: Option<String>,
    published_at_ms: Option<i64>,
    priority: Option<u32>,
    status: Option<String>,
    planned_publish_date: Option<String>,
    created_by: Option<String>,
    notes: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ReorderItemsRequest {
    item_ids: Vec<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct RemakeBriefRequest {
    video_ids: Option<Vec<String>>,
    creator_id: Option<String>,
    max_videos: Option<usize>,
    pillar_id: Option<String>,
    custom_topic: Option<String>,
    title: Option<String>,
}

fn validate_seed(seed: &TopicSkillSeed) -> PlanResult<TopicSkillSeed> {
    if seed.title.chars().count() > 100 || seed.objective.chars().count() > 300 {
        return Err(PlanError::invalid(
            "projectSkillSeed.title/objective dépassent leur plafond.",
        ));
    }
    let rules_add = text_list(&seed.rules_add, 10, 240, "projectSkillSeed.rulesAdd")?;
    let allowed_commands_add = text_list(
        &seed.allowed_commands_add,
        6,
        240,
        "projectSkillSeed.allowedCommandsAdd",
    )?;
    if seed.auto_checks_override.len() > 8 {
        return Err(PlanError::invalid(
            "projectSkillSeed.autoChecksOverride : 8 éléments maximum.",
        ));
    }
    verifier::validate_checks(&seed.auto_checks_override).map_err(from_planner)?;
    let parameters_override = if seed.parameters_override.is_null() {
        json!({})
    } else {
        seed.parameters_override.clone()
    };
    if !parameters_override.is_object() {
        return Err(PlanError::invalid(
            "projectSkillSeed.parametersOverride doit être un objet JSON.",
        ));
    }
    if serde_json::to_string(&parameters_override)
        .map_err(super::serialization_error)?
        .len()
        > 4096
    {
        return Err(PlanError::invalid(
            "projectSkillSeed.parametersOverride ne peut dépasser 4 096 octets.",
        ));
    }
    Ok(TopicSkillSeed {
        title: seed.title.trim().to_owned(),
        objective: seed.objective.trim().to_owned(),
        rules_add,
        parameters_override,
        allowed_commands_add,
        auto_checks_override: seed.auto_checks_override.clone(),
    })
}

fn summarize_patterns_by_category(patterns: &[VideoPatternRecord], category: &str, max: usize) -> String {
    let mut parts = Vec::new();
    for p in patterns {
        if p.category != category {
            continue;
        }
        let text = if !p.technique_notes.trim().is_empty() {
            format!("{} — {}", p.title.trim(), p.technique_notes.trim())
        } else {
            p.title.trim().to_owned()
        };
        if !text.is_empty() && !parts.contains(&text) {
            parts.push(text);
            if parts.len() >= max {
                break;
            }
        }
    }
    parts.join(" | ")
}

impl super::store::ChannelPlanStore {
    pub fn list_items(
        &self,
        channel_id: Option<&str>,
        pillar_id: Option<&str>,
        status: Option<&str>,
    ) -> PlanResult<Vec<ChannelPlanItemRecord>> {
        let context = self.active_context(channel_id)?;
        let status = status.map(str::trim).filter(|value| !value.is_empty());
        if let Some(status) = status
            && status != "all"
            && !ITEM_STATUSES.contains(&status)
        {
            return Err(PlanError::invalid(format!(
                "Statut de sujet inconnu : {status}."
            )));
        }
        let pillar_id = match super::split_channel_id(pillar_id) {
            Some(reference) => Some(self.pillar_id_in_scope(&context, &reference)?),
            None => None,
        };
        let status = status.filter(|value| *value != "all");
        let mut statement = self
            .database
            .connection
            .prepare(&format!(
                "SELECT {ITEM_COLUMNS} FROM channel_plan_items
                 WHERE account_id=?1 AND channel_id=?2
                   AND (?3 IS NULL OR pillar_id=?3)
                   AND (?4 IS NULL OR status=?4)
                 ORDER BY CASE status WHEN 'in_production' THEN 0 WHEN 'scheduled' THEN 1
                     WHEN 'approved' THEN 2 WHEN 'proposed' THEN 3 WHEN 'idea' THEN 4
                     WHEN 'ready_to_publish' THEN 5 WHEN 'published' THEN 6 ELSE 7 END,
                     priority DESC, updated_at_ms DESC, item_id ASC"
            ))
            .map_err(database_error)?;
        let rows = statement
            .query_map(
                params![
                    context.account_id,
                    context.channel_id,
                    pillar_id,
                    status
                ],
                item_from_row,
            )
            .map_err(database_error)?;
        rows.map(|row| row.map_err(database_error))
            .collect::<PlanResult<Vec<_>>>()
    }

    pub fn get_item(
        &self,
        channel_id: Option<&str>,
        item_id: &str,
    ) -> PlanResult<ChannelPlanItemRecord> {
        let context = self.active_context(channel_id)?;
        let reference = item_id.trim();
        if reference.is_empty() {
            return Err(PlanError::invalid("L'identifiant du sujet est requis."));
        }
        self.database
            .connection
            .query_row(
                &format!(
                    "SELECT {ITEM_COLUMNS} FROM channel_plan_items
                     WHERE account_id=?1 AND channel_id=?2 AND item_id=?3"
                ),
                params![context.account_id, context.channel_id, reference],
                item_from_row,
            )
            .optional()
            .map_err(database_error)?
            .ok_or_else(|| {
                PlanError::new(
                    "item_not_found",
                    "Ce sujet n'existe pas dans la chaîne active.",
                )
            })
    }

    pub fn upsert_item(
        &mut self,
        channel_id: Option<&str>,
        payload: &Value,
    ) -> PlanResult<ChannelPlanItemRecord> {
        self.ensure_unlocked()?;
        let context = self.active_context(channel_id)?;
        let request: ItemUpsertRequest = parse_payload(Some(payload), "de sujet")?;
        let existing = match request.item_id.as_deref().map(str::trim) {
            Some(reference) if !reference.is_empty() => Some(self.get_item(
                Some(&context.channel_id),
                reference,
            )?),
            _ => None,
        };
        let title = text_between(&request.title, 1, 140, "title")?;
        let angle = match request.angle {
            Some(value) => clip(&value, 600),
            None => existing
                .as_ref()
                .map(|item| item.angle.clone())
                .unwrap_or_default(),
        };
        let hook_seed = match request.hook_seed {
            Some(value) => clip(&value, 400),
            None => existing
                .as_ref()
                .map(|item| item.hook_seed.clone())
                .unwrap_or_default(),
        };
        let target_audience_promise = match request.target_audience_promise {
            Some(value) => clip(&value, 400),
            None => existing
                .as_ref()
                .map(|item| item.target_audience_promise.clone())
                .unwrap_or_default(),
        };
        let thumbnail_concept = match request.thumbnail_concept {
            Some(value) => clip(&value, 400),
            None => existing
                .as_ref()
                .map(|item| item.thumbnail_concept.clone())
                .unwrap_or_default(),
        };
        let notes = match request.notes {
            Some(value) => clip(&value, 2000),
            None => existing
                .as_ref()
                .map(|item| item.notes.clone())
                .unwrap_or_default(),
        };
        let target_duration_sec = match request.target_duration_sec {
            Some(value) if (MIN_VIDEO_DURATION_SEC..=MAX_VIDEO_DURATION_SEC).contains(&value) => {
                value
            }
            Some(_) => {
                return Err(PlanError::invalid(format!(
                    "targetDurationSec doit être compris entre {MIN_VIDEO_DURATION_SEC} et {MAX_VIDEO_DURATION_SEC}."
                )));
            }
            None => existing
                .as_ref()
                .map(|item| item.target_duration_sec)
                .unwrap_or(context.target_duration_sec),
        };
        let source_video_ids = match request.source_video_ids {
            Some(values) => text_list(&values, 10, 128, "sourceVideoIds")?,
            None => existing
                .as_ref()
                .map(|item| item.source_video_ids.clone())
                .unwrap_or_default(),
        };
        let source_gap_ids = match request.source_gap_ids {
            Some(values) => text_list(&values, 10, 128, "sourceGapIds")?,
            None => existing
                .as_ref()
                .map(|item| item.source_gap_ids.clone())
                .unwrap_or_default(),
        };
        let project_skill_seed = match request.project_skill_seed {
            Some(seed) => validate_seed(&seed)?,
            None => existing
                .as_ref()
                .map(|item| item.project_skill_seed.clone())
                .unwrap_or_default(),
        };
        let priority = request
            .priority
            .or_else(|| existing.as_ref().map(|item| item.priority))
            .unwrap_or(50);
        if !(1..=100).contains(&priority) {
            return Err(PlanError::invalid(
                "priority doit être compris entre 1 et 100.",
            ));
        }
        let planned_publish_date = match request.planned_publish_date {
            Some(value) if value.trim().is_empty() => None,
            Some(value) => Some(validate_iso_date(&value)?),
            None => existing
                .as_ref()
                .and_then(|item| item.planned_publish_date.clone()),
        };
        let created_by = request
            .created_by
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
            .or_else(|| existing.as_ref().map(|item| item.created_by.clone()))
            .unwrap_or_else(|| "agent".to_owned());
        if !ITEM_CREATED_BY.contains(&created_by.as_str()) {
            return Err(PlanError::invalid(format!(
                "createdBy inconnu : {created_by}."
            )));
        }
        let status = match request.status.as_deref().map(str::trim) {
            Some(value) if !value.is_empty() => value.to_owned(),
            _ => existing
                .as_ref()
                .map(|item| item.status.clone())
                .unwrap_or_else(|| "idea".to_owned()),
        };
        if !ITEM_STATUSES.contains(&status.as_str()) {
            return Err(PlanError::invalid(format!("status inconnu : {status}.")));
        }
        let linked_project_id = existing.as_ref().and_then(|item| item.linked_project_id.clone());
        if status == "in_production" && linked_project_id.is_none() {
            return Err(PlanError::new(
                "invalid_status_transition",
                "Utilisez `channel-plan launch <item-id>` pour lancer ce sujet en production.",
            ));
        }
        if matches!(status.as_str(), "ready_to_publish" | "published")
            && linked_project_id.is_none()
        {
            return Err(PlanError::new(
                "project_required_for_publish",
                "Un projet lié est requis avant de marquer ce sujet publiable.",
            ));
        }
        let pillar_id = if request.clear_pillar {
            None
        } else {
            match request
                .pillar_id
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
            {
                Some(reference) => Some(self.pillar_id_in_scope(&context, reference)?),
                None => existing.as_ref().and_then(|item| item.pillar_id.clone()),
            }
        };
        let now = now_ms();
        let monetization_plan = match request.monetization_plan {
            Some(mp) => mp.normalize(target_duration_sec)?,
            None => existing
                .as_ref()
                .map(|i| i.monetization_plan.clone())
                .unwrap_or_default(),
        };
        let style_variation_id = match request.style_variation_id {
            Some(raw) => {
                let value = raw.trim();
                if value.chars().count() > 64 {
                    return Err(PlanError::invalid(
                        "styleVariationId accepte 64 caractères maximum.",
                    ));
                }
                value.to_owned()
            }
            None => existing
                .as_ref()
                .map(|item| item.style_variation_id.clone())
                .unwrap_or_default(),
        };
        let published = PublishedLink::resolve(
            &PublishedLink {
                external_id: request.published_external_id,
                url: request.published_url,
                at_ms: request.published_at_ms,
            },
            existing.as_ref(),
            context.platform,
            now,
        )?;
        published.ensure_unique(
            &self.database.connection,
            &context.account_id,
            &context.channel_id,
            existing.as_ref().map(|item| item.item_id.as_str()),
        )?;
        let record = ChannelPlanItemRecord {
            item_id: existing
                .as_ref()
                .map(|item| item.item_id.clone())
                .unwrap_or_else(|| format!("cpi_{}", Uuid::new_v4().simple())),
            account_id: context.account_id.clone(),
            channel_id: context.channel_id.clone(),
            pillar_id,
            title,
            angle,
            hook_seed,
            target_audience_promise,
            thumbnail_concept,
            target_duration_sec,
            source_video_ids,
            source_gap_ids,
            project_skill_seed,
            monetization_plan,
            style_variation_id,
            published_external_id: published.external_id,
            published_url: published.url,
            published_at_ms: published.at_ms,
            priority,
            status,
            planned_publish_date,
            linked_project_id,
            linked_decision_id: existing
                .as_ref()
                .and_then(|item| item.linked_decision_id.clone()),
            created_by,
            notes,
            created_at_ms: existing.as_ref().map(|item| item.created_at_ms).unwrap_or(now),
            updated_at_ms: now,
        };
        if existing.is_none() {
            let count: i64 = self
                .database
                .connection
                .query_row(
                    "SELECT COUNT(*) FROM channel_plan_items WHERE account_id=?1 AND channel_id=?2",
                    params![context.account_id, context.channel_id],
                    |row| row.get(0),
                )
                .map_err(database_error)?;
            if usize::try_from(count).unwrap_or(usize::MAX) >= MAX_ITEMS_PER_CHANNEL {
                return Err(PlanError::new(
                    "item_limit_reached",
                    format!("Une chaîne accepte au maximum {MAX_ITEMS_PER_CHANNEL} sujets."),
                ));
            }
        }
        self.persist_item(&record)
    }

    pub fn set_item_status(
        &mut self,
        channel_id: Option<&str>,
        item_id: &str,
        status: &str,
        note: Option<&str>,
    ) -> PlanResult<ChannelPlanItemRecord> {
        self.ensure_unlocked()?;
        let context = self.active_context(channel_id)?;
        let status = status.trim();
        if !ITEM_STATUSES.contains(&status) {
            return Err(PlanError::invalid(format!("status inconnu : {status}.")));
        }
        let mut item = self.get_item(Some(&context.channel_id), item_id)?;
        if status == "in_production" && item.linked_project_id.is_none() {
            return Err(PlanError::new(
                "use_launch_required",
                "Utilisez `channel-plan launch` pour lancer ce sujet en production.",
            ));
        }
        if matches!(status, "ready_to_publish" | "published") && item.linked_project_id.is_none() {
            return Err(PlanError::new(
                "project_required_for_publish",
                "Un projet lié est requis avant de marquer ce sujet publiable.",
            ));
        }
        if let Some(note) = note.map(str::trim).filter(|value| !value.is_empty()) {
            if note.chars().count() > 1000 {
                return Err(PlanError::invalid("note accepte 1 000 caractères maximum."));
            }
            item.notes = clip(
                &if item.notes.is_empty() {
                    note.to_owned()
                } else {
                    format!("{}\n{}", item.notes, note)
                },
                2000,
            );
        }
        item.status = status.to_owned();
        item.updated_at_ms = now_ms();
        self.persist_item(&item)
    }

    pub fn reorder_items(
        &mut self,
        channel_id: Option<&str>,
        payload: &Value,
    ) -> PlanResult<Vec<ChannelPlanItemRecord>> {
        self.ensure_unlocked()?;
        let context = self.active_context(channel_id)?;
        let request: ReorderItemsRequest = parse_payload(Some(payload), "de réordonnancement")?;
        if request.item_ids.is_empty() || request.item_ids.len() > 100 {
            return Err(PlanError::invalid(
                "itemIds doit contenir entre 1 et 100 identifiants.",
            ));
        }
        let mut seen: Vec<&str> = Vec::with_capacity(request.item_ids.len());
        for item_id in &request.item_ids {
            let item_id = item_id.trim();
            if item_id.is_empty() || seen.contains(&item_id) {
                return Err(PlanError::invalid(
                    "itemIds doit contenir des identifiants non vides et uniques.",
                ));
            }
            seen.push(item_id);
        }
        let now = now_ms();
        let transaction = self
            .database
            .connection
            .unchecked_transaction()
            .map_err(database_error)?;
        for (index, item_id) in request.item_ids.iter().enumerate() {
            let found: Option<String> = transaction
                .query_row(
                    "SELECT item_id FROM channel_plan_items
                     WHERE account_id=?1 AND channel_id=?2 AND item_id=?3",
                    params![context.account_id, context.channel_id, item_id.trim()],
                    |row| row.get(0),
                )
                .optional()
                .map_err(database_error)?;
            if found.is_none() {
                return Err(PlanError::new(
                    "item_not_found",
                    format!("Le sujet {} n'appartient pas à la chaîne active.", item_id.trim()),
                ));
            }
            let priority = 100u32.saturating_sub(u32::try_from(index).unwrap_or(99).min(99));
            transaction
                .execute(
                    "UPDATE channel_plan_items SET priority=?1, updated_at_ms=?2 WHERE item_id=?3",
                    params![i64::from(priority), now, item_id.trim()],
                )
                .map_err(database_error)?;
        }
        transaction.commit().map_err(database_error)?;
        self.list_items(Some(&context.channel_id), None, None)
    }

    pub fn delete_item(
        &mut self,
        channel_id: Option<&str>,
        item_id: &str,
    ) -> PlanResult<Value> {
        self.ensure_unlocked()?;
        let context = self.active_context(channel_id)?;
        let item = self.get_item(Some(&context.channel_id), item_id)?;
        if item.status == "in_production" {
            return Err(PlanError::new(
                "item_in_production",
                "Un sujet en production protège son montage en cours; terminez ou rouvrez le plan projet.",
            ));
        }
        self.database
            .connection
            .execute(
                "DELETE FROM channel_plan_items
                 WHERE item_id=?1 AND account_id=?2 AND channel_id=?3",
                params![item.item_id, context.account_id, context.channel_id],
            )
            .map_err(database_error)?;
        Ok(json!({ "deleted": true, "itemId": item.item_id }))
    }

    fn lookup_radar_video(
        &self,
        channel_id: &str,
        video_id: &str,
    ) -> PlanResult<Option<CreatorVideoRecord>> {
        let reference = video_id.trim();
        for tab in ["followed", "discovery", "to_study"] {
            let list = self
                .creators
                .list_videos(Some(channel_id), tab, None, true, 500, None, None)
                .map_err(from_radar)?;
            if let Some(found) = list.into_iter().find(|video| video.video_id == reference) {
                return Ok(Some(found));
            }
        }
        Ok(None)
    }

    pub fn create_item_from_video(
        &mut self,
        channel_id: Option<&str>,
        video_id: &str,
        pillar_id: Option<&str>,
    ) -> PlanResult<ChannelPlanItemRecord> {
        self.ensure_unlocked()?;
        let context = self.active_context(channel_id)?;
        let reference = video_id.trim();
        if reference.is_empty() {
            return Err(PlanError::invalid("L'identifiant de la vidéo est requis."));
        }
        let video = self
            .lookup_radar_video(&context.channel_id, reference)?
            .ok_or_else(|| {
                PlanError::new(
                    "video_not_found",
                    "Cette vidéo n'existe pas dans la chaîne active.",
                )
            })?;
        let patterns = self
            .creators
            .list_patterns(Some(&context.channel_id), &video.video_id)
            .map_err(from_radar)?;
        let techniques: Vec<String> = patterns
            .iter()
            .take(3)
            .map(|pattern| {
                let source = if pattern.technique_notes.trim().is_empty() {
                    pattern.title.clone()
                } else {
                    pattern.technique_notes.clone()
                };
                clip(&source, 240)
            })
            .filter(|value| !value.is_empty())
            .collect();
        let origin = if video.platform == crate::creators_radar::PLATFORM_TIKTOK {
            format!("Référence TikTok : {}", video.video_url)
        } else {
            format!("Outlier ×{:.1}", video.outlier_ratio)
        };
        let angle = clip(
            &format!(
                "{origin}. Techniques repérées : {}",
                patterns
                    .iter()
                    .map(|pattern| pattern.title.as_str())
                    .collect::<Vec<_>>()
                    .join(" ; ")
            ),
            600,
        );
        // Une chaîne courte garde la durée d’une vidéo de référence courte.
        let shortest = if context.target_duration_sec < SHORT_VIDEO_MAX_SEC {
            MIN_VIDEO_DURATION_SEC
        } else {
            60
        };
        let mut payload = json!({
            "title": clip(&format!("Angle inspiré : {}", video.title), 140),
            "angle": angle,
            "sourceVideoIds": [video.video_id.clone()],
            "status": "idea",
            "createdBy": "agent",
        });
        // Sans durée connue, le sujet prend celle de la chaîne.
        if video.duration_sec > 0 {
            payload["targetDurationSec"] = json!(video.duration_sec.clamp(shortest, 3600));
        }
        if let Some(pillar_id) = pillar_id.map(str::trim).filter(|value| !value.is_empty()) {
            payload["pillarId"] = json!(pillar_id);
        }
        if !techniques.is_empty() {
            payload["projectSkillSeed"] = json!({ "rulesAdd": techniques });
        }
        self.upsert_item(Some(&context.channel_id), &payload)
    }

    /// Synthétise un Brief Remake structuré (structure narrative + hook + packaging + règles
    /// techniques) depuis 1 outlier ou 3–5 meilleures vidéos d'un créateur suivi (Lot 3A).
    pub fn create_remake_brief(
        &mut self,
        channel_id: Option<&str>,
        payload: &Value,
    ) -> PlanResult<ChannelPlanItemRecord> {
        self.ensure_unlocked()?;
        let context = self.active_context(channel_id)?;
        let req: RemakeBriefRequest = parse_payload(Some(payload), "de brief remake")?;
        let max_videos = req.max_videos.unwrap_or(5).clamp(1, 5);

        let mut selected: Vec<CreatorVideoRecord> = Vec::new();
        if let Some(video_ids) = req.video_ids.as_ref().filter(|ids| !ids.is_empty()) {
            let mut seen = Vec::new();
            for raw_id in video_ids.iter().take(5) {
                let clean = raw_id.trim();
                if clean.is_empty() || seen.iter().any(|s: &String| s == clean) {
                    continue;
                }
                let found = self
                    .lookup_radar_video(&context.channel_id, clean)?
                    .ok_or_else(|| {
                        PlanError::new(
                            "video_not_found",
                            format!("Vidéo de référence introuvable : {clean}."),
                        )
                    })?;
                seen.push(clean.to_owned());
                selected.push(found);
            }
        } else if let Some(creator_id) = req
            .creator_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let mut videos = self
                .creators
                .list_videos(
                    Some(&context.channel_id),
                    "followed",
                    Some(creator_id),
                    false,
                    100,
                    None,
                    None,
                )
                .map_err(from_radar)?;
            videos.sort_by(|a, b| {
                b.outlier_ratio
                    .partial_cmp(&a.outlier_ratio)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then(b.view_count.cmp(&a.view_count))
            });
            videos.truncate(max_videos);
            selected = videos;
        } else {
            return Err(PlanError::invalid(
                "Fournissez videoIds (1..=5) ou creatorId pour synthétiser un Brief Remake.",
            ));
        }

        if selected.is_empty() {
            return Err(PlanError::new(
                "no_reference_videos",
                "Aucune vidéo éligible trouvée pour construire le Brief Remake.",
            ));
        }

        let mut all_patterns: Vec<VideoPatternRecord> = Vec::new();
        for video in &selected {
            let pats = self
                .creators
                .list_patterns(Some(&context.channel_id), &video.video_id)
                .map_err(from_radar)?;
            all_patterns.extend(pats);
        }

        let source_ids: Vec<String> = selected.iter().map(|v| v.video_id.clone()).collect();
        let top = &selected[0];
        let hook_summary = summarize_patterns_by_category(&all_patterns, "hook", 3);
        let narrative_summary = summarize_patterns_by_category(&all_patterns, "narrative", 3);
        let packaging_summary = summarize_patterns_by_category(&all_patterns, "packaging", 3);
        let pacing_summary = summarize_patterns_by_category(&all_patterns, "pacing", 2);

        let title_raw = req
            .title
            .as_deref()
            .or(req.custom_topic.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| {
                if selected.len() == 1 {
                    format!("Remake structuré : {}", top.title)
                } else {
                    format!(
                        "Remake narratif ({} vidéos) : {}",
                        selected.len(),
                        top.creator_title
                    )
                }
            });

        let mut angle_parts = vec![if selected.len() == 1 {
            format!(
                "Outlier ×{:.1} de {} — transposer la structure sur un sujet original.",
                top.outlier_ratio, top.creator_title
            )
        } else {
            let peak = selected
                .iter()
                .map(|v| v.outlier_ratio)
                .fold(0.0_f64, f64::max);
            format!(
                "Synthèse de {} vidéos de {} (pic outlier ×{:.1}) — transposer l'arc narratif et le rythme sur un sujet original.",
                selected.len(),
                top.creator_title,
                peak
            )
        }];
        if !narrative_summary.is_empty() {
            angle_parts.push(format!("Narration : {narrative_summary}"));
        }
        if !pacing_summary.is_empty() {
            angle_parts.push(format!("Rythme : {pacing_summary}"));
        }

        let mut rules_add: Vec<String> = Vec::new();
        for p in &all_patterns {
            let text = if p.technique_notes.trim().is_empty() {
                format!("[{}] {}", p.category, p.title.trim())
            } else {
                format!("[{}] {}", p.category, p.technique_notes.trim())
            };
            let clipped = clip(&text, 240);
            if !clipped.is_empty() && !rules_add.contains(&clipped) {
                rules_add.push(clipped);
                if rules_add.len() >= 8 {
                    break;
                }
            }
        }
        if rules_add.is_empty() {
            rules_add.push(clip(
                &format!(
                    "Transposer la mécanique d'accroche et de structure de « {} » sans copier ni le texte ni les visuels.",
                    top.title
                ),
                240,
            ));
        }

        let mut durations: Vec<u32> = selected
            .iter()
            .filter_map(|v| (v.duration_sec > 0).then_some(v.duration_sec))
            .collect();
        durations.sort_unstable();
        let median_duration = (!durations.is_empty()).then(|| durations[durations.len() / 2]);
        let shortest = if context.target_duration_sec < SHORT_VIDEO_MAX_SEC {
            MIN_VIDEO_DURATION_SEC
        } else {
            60
        };

        let ref_titles = selected
            .iter()
            .map(|v| format!("- {} (×{:.1})", v.title, v.outlier_ratio))
            .collect::<Vec<_>>()
            .join("\n");

        let mut item_payload = json!({
            "title": clip(&title_raw, 140),
            "angle": clip(&angle_parts.join(" "), 600),
            "hookSeed": clip(
                if hook_summary.is_empty() {
                    "Ouvrir sur la promesse concrète + preuve visuelle dès les 5 premières secondes."
                } else {
                    &hook_summary
                },
                400,
            ),
            "thumbnailConcept": clip(
                if packaging_summary.is_empty() {
                    "Contraste fort, 1 point focal lisible et 3–4 mots max inspirés du packaging outlier."
                } else {
                    &packaging_summary
                },
                400,
            ),
            "sourceVideoIds": source_ids,
            "status": "proposed",
            "priority": 75,
            "createdBy": "agent",
            "notes": clip(&format!("Références Remake :\n{ref_titles}"), 2000),
            "projectSkillSeed": {
                "title": clip(&format!("Mécanique Remake — {}", top.creator_title), 100),
                "objective": "Reproduire la structure narrative et rythmique des références sur un contenu 100 % original.",
                "rulesAdd": rules_add,
            },
        });
        if let Some(dur) = median_duration {
            item_payload["targetDurationSec"] = json!(dur.clamp(shortest, 3600));
        }
        if let Some(pillar_id) = req
            .pillar_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            item_payload["pillarId"] = json!(pillar_id);
        }
        self.upsert_item(Some(&context.channel_id), &item_payload)
    }

    fn persist_item(&self, record: &ChannelPlanItemRecord) -> PlanResult<ChannelPlanItemRecord> {
        let seed = seed_json(&record.project_skill_seed)?;
        let source_videos =
            serde_json::to_string(&record.source_video_ids).map_err(super::serialization_error)?;
        let source_gaps =
            serde_json::to_string(&record.source_gap_ids).map_err(super::serialization_error)?;
        self.database
            .connection
            .execute(
                "INSERT INTO channel_plan_items
                 (item_id,account_id,channel_id,pillar_id,title,angle,hook_seed,
                  target_audience_promise,thumbnail_concept,target_duration_sec,
                  source_video_ids_json,source_gap_ids_json,project_skill_seed_json,priority,
                  status,planned_publish_date,linked_project_id,linked_decision_id,created_by,
                  notes,created_at_ms,updated_at_ms,monetization_plan_json,style_variation_id,
                  published_external_id,published_url,published_at_ms)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?23,?24,?25,?26,?27)
                 ON CONFLICT(item_id) DO UPDATE SET
                   pillar_id=excluded.pillar_id,title=excluded.title,angle=excluded.angle,
                   hook_seed=excluded.hook_seed,
                   target_audience_promise=excluded.target_audience_promise,
                   thumbnail_concept=excluded.thumbnail_concept,
                   target_duration_sec=excluded.target_duration_sec,
                   source_video_ids_json=excluded.source_video_ids_json,
                   source_gap_ids_json=excluded.source_gap_ids_json,
                   project_skill_seed_json=excluded.project_skill_seed_json,
                   priority=excluded.priority,status=excluded.status,
                   planned_publish_date=excluded.planned_publish_date,
                   linked_project_id=excluded.linked_project_id,
                   linked_decision_id=excluded.linked_decision_id,
                   created_by=excluded.created_by,notes=excluded.notes,
                   updated_at_ms=excluded.updated_at_ms,
                   monetization_plan_json=excluded.monetization_plan_json,
                   style_variation_id=excluded.style_variation_id,
                   published_external_id=excluded.published_external_id,
                   published_url=excluded.published_url,
                   published_at_ms=excluded.published_at_ms",
                params![
                    record.item_id,
                    record.account_id,
                    record.channel_id,
                    record.pillar_id,
                    record.title,
                    record.angle,
                    record.hook_seed,
                    record.target_audience_promise,
                    record.thumbnail_concept,
                    i64::from(record.target_duration_sec),
                    source_videos,
                    source_gaps,
                    seed,
                    i64::from(record.priority),
                    record.status,
                    record.planned_publish_date,
                    record.linked_project_id,
                    record.linked_decision_id,
                    record.created_by,
                    record.notes,
                    record.created_at_ms,
                    record.updated_at_ms,
                    serde_json::to_string(&record.monetization_plan).unwrap_or_else(|_| "{}".to_owned()),
                    record.style_variation_id,
                    record.published_external_id,
                    record.published_url,
                    record.published_at_ms
                ],
            )
            .map_err(database_error)?;
        self.get_item(Some(&record.channel_id), &record.item_id)
    }
}

#[cfg(test)]
mod remake_tests {
    use super::*;
    use crate::channel_plan::store::ChannelPlanStore;

    #[test]
    fn create_remake_brief_synthesizes_creator_videos_and_patterns() {
        let dir = std::env::temp_dir().join(format!("tc-remake-{}", Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut store = ChannelPlanStore::from_path(&dir).expect("isolated channel plan store");
        let creator = store
            .creators
            .add_creator(
                None,
                &json!({ "channel_input": "https://www.youtube.com/channel/UCaaaaaaaaaaaaaaaaaaaaaa" }),
            )
            .expect("creator");
        let ctx = store.active_context(None).expect("ctx");
        for (idx, (vid, ratio, dur)) in [
            ("vid_r1", 4.2_f64, 720_i64),
            ("vid_r2", 3.1_f64, 840_i64),
            ("vid_r3", 2.5_f64, 780_i64),
        ]
        .into_iter()
        .enumerate()
        {
            store
                .database
                .connection
                .execute(
                    "INSERT INTO radar_videos (video_id,account_id,channel_id,creator_id,youtube_video_id,
                     creator_title,title,description,thumbnail_url,video_url,published_at_ms,duration_sec,
                     is_short,view_count,like_count,comment_count,outlier_ratio,discovery_ratio,
                     source_kind,status,watched,user_notes,sponsors_json,synced_at_ms,created_at_ms,
                     updated_at_ms)
                     VALUES(?1,?2,?3,?4,?1,'Ego',?5,'','','',1000,?6,0,?7,0,0,?8,0,'rss','inbox',0,'','[]',1,1,1)",
                    params![
                        vid,
                        ctx.account_id,
                        ctx.channel_id,
                        creator.creator_id,
                        format!("Enquête #{idx}"),
                        dur,
                        (idx as i64 + 1) * 100_000,
                        ratio
                    ],
                )
                .unwrap();
        }
        store
            .creators
            .add_pattern(
                None,
                "vid_r1",
                &json!({
                    "start_sec": 0,
                    "end_sec": 12,
                    "category": "hook",
                    "title": "Question paradoxe",
                    "technique_notes": "Ouvrir par un chiffre inattendu avant le contexte"
                }),
            )
            .unwrap();
        store
            .creators
            .add_pattern(
                None,
                "vid_r2",
                &json!({
                    "start_sec": 120,
                    "end_sec": 240,
                    "category": "narrative",
                    "title": "Rebondissement acte 2",
                    "technique_notes": "Relance de tension toutes les 90 s"
                }),
            )
            .unwrap();

        let brief = store
            .create_remake_brief(
                None,
                &json!({
                    "creatorId": creator.creator_id,
                    "maxVideos": 3,
                    "customTopic": "L'histoire cachée de la puce EUV"
                }),
            )
            .expect("remake brief");
        assert_eq!(brief.title, "L'histoire cachée de la puce EUV");
        assert_eq!(brief.source_video_ids, vec!["vid_r1", "vid_r2", "vid_r3"]);
        assert!(brief.hook_seed.contains("chiffre inattendu"));
        assert!(brief.angle.contains("Relance de tension"));
        assert_eq!(brief.target_duration_sec, 780);
        assert_eq!(brief.status, "proposed");
        assert!(brief.project_skill_seed.rules_add.len() >= 2);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
