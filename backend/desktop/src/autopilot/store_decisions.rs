use super::*;
use crate::autopilot::{
    DECISION_KINDS, DECISION_STATUSES, DecisionOption, HumanDecisionCard, NextActionBrief,
};
use rusqlite::{OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const DECISION_COLUMNS: &str = "decision_id,run_id,account_id,channel_id,project_id,stage,\
    kind,title,prompt,options_json,target_screen,target_studio_view,target_timecode_sec,\
    expected_asset_kind,blocking,status,requested_by_agent,selected_option_id,response_text,\
    provided_path,remembered_directive,created_at_ms,resolved_at_ms,updated_at_ms,\
    audio_session_ids_json";

#[derive(Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct DecisionRequest {
    stage: Option<String>,
    kind: String,
    title: String,
    prompt: String,
    options: Vec<DecisionOption>,
    #[serde(alias = "target_screen")]
    target_screen: String,
    #[serde(alias = "target_studio_view")]
    target_studio_view: String,
    #[serde(alias = "target_timecode_sec")]
    target_timecode_sec: Option<f64>,
    #[serde(alias = "expected_asset_kind")]
    expected_asset_kind: String,
    blocking: bool,
    #[serde(alias = "requested_by_agent")]
    requested_by_agent: String,
    #[serde(alias = "audio_session_ids")]
    audio_session_ids: Vec<String>,
}

impl Default for DecisionRequest {
    fn default() -> Self {
        Self {
            stage: None,
            kind: String::new(),
            title: String::new(),
            prompt: String::new(),
            options: Vec::new(),
            target_screen: String::new(),
            target_studio_view: String::new(),
            target_timecode_sec: None,
            expected_asset_kind: String::new(),
            blocking: true,
            requested_by_agent: String::new(),
            audio_session_ids: Vec::new(),
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct ResolveRequest {
    #[serde(alias = "selected_option_id")]
    selected_option_id: String,
    #[serde(alias = "response_text")]
    response_text: String,
    #[serde(alias = "provided_path")]
    provided_path: String,
    #[serde(alias = "remember_directive")]
    remember_directive: bool,
    #[serde(alias = "directive_text")]
    directive_text: String,
    #[serde(alias = "save_as_project_skill")]
    save_as_project_skill: bool,
    #[serde(alias = "project_skill_scope")]
    project_skill_scope: String,
    outcome: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DecisionResolution {
    pub decision: HumanDecisionCard,
    pub directive_saved: bool,
    pub project_skill_saved: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project_skill_candidate: Option<crate::autopilot::ProjectSkillCandidate>,
    /// `""`, `"approved"` ou `"rejected"` : verdict transmis à la résolution.
    pub resolved_outcome: String,
}

fn validate_decision_payload(request: &DecisionRequest) -> AutopilotResult<()> {
    validate_decision_request(request)?;
    if !DECISION_KINDS.contains(&request.kind.as_str()) {
        return Err(AutopilotError::new("invalid_kind", "Type de décision inconnu."));
    }
    if request.title.trim().is_empty() || request.prompt.trim().is_empty() {
        return Err(AutopilotError::new(
            "invalid_decision",
            "Le titre et la question de la décision sont requis.",
        ));
    }
    if request.kind == "choice" && !(2..=6).contains(&request.options.len()) {
        return Err(AutopilotError::new(
            "invalid_options",
            "Une décision de type choice exige de 2 à 6 options.",
        ));
    }
    let mut option_ids = std::collections::HashSet::new();
    if request.options.iter().any(|option| {
        option.id.trim().is_empty()
            || option.label.trim().is_empty()
            || !option_ids.insert(option.id.to_lowercase())
    }) {
        return Err(AutopilotError::new(
            "invalid_options",
            "Chaque option doit avoir un identifiant unique et un libellé.",
        ));
    }
    if request
        .target_timecode_sec
        .is_some_and(|time| !time.is_finite() || time < 0.0)
    {
        return Err(AutopilotError::new(
            "invalid_timecode",
            "Le timecode doit être un nombre positif fini.",
        ));
    }
    Ok(())
}

impl AutopilotStore {
    pub fn list_decisions(
        &self,
        project_id: Option<&str>,
        status: Option<&str>,
    ) -> AutopilotResult<Vec<HumanDecisionCard>> {
        let context = self.active_context(None)?;
        let status = match status {
            Some("all") | None => None,
            Some(status) if DECISION_STATUSES.contains(&status) => Some(status),
            Some(_) => {
                return Err(AutopilotError::new(
                    "invalid_status",
                    "Statut de décision inconnu.",
                ));
            }
        };
        list_decisions_in_context(self, project_id, status, &context, None)
    }

    pub fn request_decision(
        &mut self,
        project_id: &str,
        payload: &Value,
    ) -> AutopilotResult<HumanDecisionCard> {
        self.ensure_unlocked()?;
        let project_id = valid_project_id(project_id)?;
        let request: DecisionRequest = parse_payload(payload)?;
        validate_decision_payload(&request)?;
        let context = self.active_context(None)?;
        let run = self.start_or_resume_run(project_id, &json!({}))?;
        ensure_run_scope(&run, &context)?;
        let stage = request.stage.unwrap_or_else(|| run.current_stage.clone());
        if !AUTOPILOT_STAGES.contains(&stage.as_str()) {
            return Err(AutopilotError::new("invalid_stage", "Étape de décision inconnue."));
        }
        let options_json =
            serde_json::to_string(&request.options).map_err(serialization_error)?;
        let audio_session_ids_json =
            serde_json::to_string(&request.audio_session_ids).map_err(serialization_error)?;
        let decision_id = format!("decision_{}", Uuid::new_v4().simple());
        let now = now_ms();
        self.database
            .connection
            .execute(
                "INSERT INTO autopilot_decisions
                 (decision_id,run_id,account_id,channel_id,project_id,stage,kind,title,prompt,
                  options_json,target_screen,target_studio_view,target_timecode_sec,
                  expected_asset_kind,blocking,status,requested_by_agent,selected_option_id,
                  response_text,provided_path,remembered_directive,created_at_ms,resolved_at_ms,
                  updated_at_ms,audio_session_ids_json)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,
                        'pending',?16,'','','','',?17,NULL,?17,?18)",
                params![
                    decision_id,
                    run.run_id,
                    context.account_id,
                    context.channel_id,
                    project_id,
                    stage,
                    request.kind,
                    request.title.trim(),
                    request.prompt.trim(),
                    options_json,
                    request.target_screen,
                    request.target_studio_view,
                    request.target_timecode_sec,
                    request.expected_asset_kind,
                    i64::from(request.blocking),
                    request.requested_by_agent,
                    now,
                    audio_session_ids_json
                ],
            )
            .map_err(database_error)?;
        if request.blocking {
            self.database
                .connection
                .execute(
                    "UPDATE autopilot_runs SET status='waiting_human',updated_at_ms=?1
                     WHERE run_id=?2 AND account_id=?3 AND channel_id=?4",
                    params![now, run.run_id, context.account_id, context.channel_id],
                )
                .map_err(database_error)?;
        }
        self.database
            .connection
            .query_row(
                &format!("SELECT {DECISION_COLUMNS} FROM autopilot_decisions WHERE decision_id=?1"),
                [&decision_id],
                decision_from_row,
            )
            .map_err(database_error)
    }

    /// Enrichit en place une carte `pending` existante (idempotence `HG-1`, zéro doublon).
    pub fn update_pending_decision(
        &mut self,
        decision_id: &str,
        payload: &Value,
    ) -> AutopilotResult<HumanDecisionCard> {
        self.ensure_unlocked()?;
        let request: DecisionRequest = parse_payload(payload)?;
        validate_decision_payload(&request)?;
        let context = self.active_context(None)?;
        let existing = self.decision_in_context(decision_id, &context)?;
        if existing.status != "pending" {
            return Err(AutopilotError::new(
                "decision_already_closed",
                "Cette décision a déjà été résolue ou ignorée.",
            ));
        }
        let stage = request.stage.unwrap_or_else(|| existing.stage.clone());
        if !AUTOPILOT_STAGES.contains(&stage.as_str()) {
            return Err(AutopilotError::new("invalid_stage", "Étape de décision inconnue."));
        }
        let options_json =
            serde_json::to_string(&request.options).map_err(serialization_error)?;
        let audio_session_ids_json =
            serde_json::to_string(&request.audio_session_ids).map_err(serialization_error)?;
        let now = now_ms();
        self.database
            .connection
            .execute(
                "UPDATE autopilot_decisions
                 SET stage=?1,kind=?2,title=?3,prompt=?4,options_json=?5,
                     target_screen=?6,target_studio_view=?7,target_timecode_sec=?8,
                     expected_asset_kind=?9,blocking=?10,requested_by_agent=?11,
                     updated_at_ms=?12,audio_session_ids_json=?13
                 WHERE decision_id=?14 AND account_id=?15 AND channel_id=?16 AND status='pending'",
                params![
                    stage,
                    request.kind,
                    request.title.trim(),
                    request.prompt.trim(),
                    options_json,
                    request.target_screen,
                    request.target_studio_view,
                    request.target_timecode_sec,
                    request.expected_asset_kind,
                    i64::from(request.blocking),
                    request.requested_by_agent,
                    now,
                    audio_session_ids_json,
                    decision_id,
                    context.account_id,
                    context.channel_id
                ],
            )
            .map_err(database_error)?;
        if request.blocking {
            self.database
                .connection
                .execute(
                    "UPDATE autopilot_runs SET status='waiting_human',updated_at_ms=?1
                     WHERE run_id=?2 AND account_id=?3 AND channel_id=?4",
                    params![now, existing.run_id, context.account_id, context.channel_id],
                )
                .map_err(database_error)?;
        }
        self.decision_in_context(decision_id, &context)
    }

    pub fn resolve_decision(
        &mut self,
        decision_id: &str,
        payload: &Value,
    ) -> AutopilotResult<DecisionResolution> {
        self.ensure_unlocked()?;
        let request: ResolveRequest = parse_payload(payload)?;
        validate_resolve_request(&request)?;
        let context = self.active_context(None)?;
        let decision = self.decision_in_context(decision_id, &context)?;
        if decision.status != "pending" {
            return Err(AutopilotError::new(
                "decision_already_closed",
                "Cette décision a déjà été résolue ou ignorée.",
            ));
        }
        let selected = request.selected_option_id.trim();
        if decision.kind == "choice"
            && !decision.options.iter().any(|option| option.id == selected)
            && request.response_text.trim().is_empty()
        {
            return Err(AutopilotError::new(
                "invalid_choice",
                "Choisissez une option proposée ou fournissez une réponse libre.",
            ));
        }
        let directive = if request.remember_directive {
            let raw = if request.directive_text.trim().is_empty() {
                request.response_text.trim()
            } else {
                request.directive_text.trim()
            };
            raw.chars().take(240).collect::<String>()
        } else {
            String::new()
        };
        let directive_saved = if directive.is_empty() {
            false
        } else {
            self.remember_directive(&context.account_id, &directive)?
        };
        let now = now_ms();
        self.database
            .connection
            .execute(
                "UPDATE autopilot_decisions
                 SET status='resolved',selected_option_id=?1,response_text=?2,provided_path=?3,
                     remembered_directive=?4,resolved_at_ms=?5,updated_at_ms=?5
                 WHERE decision_id=?6 AND account_id=?7 AND channel_id=?8 AND status='pending'",
                params![
                    selected,
                    request.response_text.trim(),
                    request.provided_path.trim(),
                    if directive_saved { directive.as_str() } else { "" },
                    now,
                    decision_id,
                    context.account_id,
                    context.channel_id
                ],
            )
            .map_err(database_error)?;
        self.resume_if_unblocked(&decision, &context, now)?;
        let raw_candidate = if !request.directive_text.trim().is_empty() {
            request.directive_text.trim()
        } else {
            request.response_text.trim()
        };
        let candidate_text: String = raw_candidate.chars().take(240).collect();
        let project_skill_candidate = if request.save_as_project_skill && !candidate_text.is_empty() {
            let scope_kind = if request.project_skill_scope.trim() == "project" {
                "project".to_owned()
            } else {
                "phase".to_owned()
            };
            let scope_value = if scope_kind == "project" {
                String::new()
            } else {
                decision.stage.clone()
            };
            Some(crate::autopilot::ProjectSkillCandidate {
                project_id: decision.project_id.clone(),
                decision_id: decision.decision_id.clone(),
                stage: decision.stage.clone(),
                scope_kind,
                scope_value,
                directive_text: candidate_text,
            })
        } else {
            None
        };
        let decision = self.decision_in_context(decision_id, &context)?;
        Ok(DecisionResolution {
            decision,
            directive_saved,
            project_skill_saved: false,
            project_skill_candidate,
            resolved_outcome: request.outcome,
        })
    }

    pub fn dismiss_decision(
        &mut self,
        decision_id: &str,
        reason: Option<&str>,
    ) -> AutopilotResult<HumanDecisionCard> {
        self.ensure_unlocked()?;
        let context = self.active_context(None)?;
        let decision = self.decision_in_context(decision_id, &context)?;
        if decision.status != "pending" {
            return Err(AutopilotError::new(
                "decision_already_closed",
                "Cette décision a déjà été résolue ou ignorée.",
            ));
        }
        let now = now_ms();
        self.database
            .connection
            .execute(
                "UPDATE autopilot_decisions
                 SET status='dismissed',response_text=?1,resolved_at_ms=?2,updated_at_ms=?2
                 WHERE decision_id=?3 AND account_id=?4 AND channel_id=?5 AND status='pending'",
                params![
                    reason.unwrap_or_default().trim(),
                    now,
                    decision_id,
                    context.account_id,
                    context.channel_id
                ],
            )
            .map_err(database_error)?;
        self.resume_if_unblocked(&decision, &context, now)?;
        self.decision_in_context(decision_id, &context)
    }

    fn decision_in_context(
        &self,
        decision_id: &str,
        context: &AutopilotContext,
    ) -> AutopilotResult<HumanDecisionCard> {
        self.database
            .connection
            .query_row(
                &format!(
                    "SELECT {DECISION_COLUMNS} FROM autopilot_decisions
                     WHERE decision_id=?1 AND account_id=?2 AND channel_id=?3"
                ),
                params![decision_id, context.account_id, context.channel_id],
                decision_from_row,
            )
            .optional()
            .map_err(database_error)?
            .ok_or_else(|| {
                AutopilotError::new(
                    "decision_not_found",
                    "Cette décision n’existe pas dans le compte et la niche actifs.",
                )
            })
    }

    fn resume_if_unblocked(
        &self,
        decision: &HumanDecisionCard,
        context: &AutopilotContext,
        now: i64,
    ) -> AutopilotResult<()> {
        if decision.blocking && !self.has_blocking_decisions(&decision.project_id, context)? {
            self.database
                .connection
                .execute(
                    "UPDATE autopilot_runs SET status='running',updated_at_ms=?1
                     WHERE run_id=?2 AND account_id=?3 AND channel_id=?4
                       AND status='waiting_human'",
                    params![now, decision.run_id, context.account_id, context.channel_id],
                )
                .map_err(database_error)?;
        }
        let _ = ();
        Ok(())
    }

    fn remember_directive(
        &mut self,
        account_id: &str,
        directive: &str,
    ) -> AutopilotResult<bool> {
        let mut summary = self.hub.bootstrap_summary().map_err(from_hub)?;
        if summary.active_account.account_id != account_id {
            return Err(AutopilotError::new(
                "account_not_active",
                "Connectez-vous au compte concerné avant d’enregistrer une directive.",
            ));
        }
        let preferences = &mut summary.active_account.collab_preferences;
        if preferences
            .agent_directives
            .iter()
            .any(|existing| existing.to_lowercase() == directive.to_lowercase())
            || preferences.agent_directives.len() >= 20
        {
            return Ok(false);
        }
        preferences.agent_directives.push(directive.to_owned());
        let payload = json!({
            "collabPreferences": preferences,
        });
        self.hub
            .update_account(account_id, &payload)
            .map_err(from_hub)?;
        Ok(true)
    }
}

pub(super) fn next_action(
    store: &AutopilotStore,
    project_id: Option<&str>,
) -> AutopilotResult<NextActionBrief> {
    let workspace = active_summary(&store.hub)?;
    let context = store.active_context(None)?;
    let runs = store.list_runs(None, None)?;
    let selected_project = project_id
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .or_else(|| {
            runs.iter()
                .find(|run| matches!(run.status.as_str(), "running" | "waiting_human"))
                .or_else(|| runs.first())
                .map(|run| run.project_id.clone())
        });
    let run = selected_project
        .as_deref()
        .map(|id| store.scoped_run_optional(id, &context))
        .transpose()?
        .flatten();
    let pending_decisions = list_decisions_in_context(
        store,
        selected_project.as_deref(),
        Some("pending"),
        &context,
        None,
    )?;
    let recently_resolved_decisions = list_decisions_in_context(
        store,
        selected_project.as_deref(),
        Some("resolved"),
        &context,
        Some(5),
    )?;
    let recommended_mode = if pending_decisions.iter().any(|decision| decision.blocking) {
        "wait_for_human"
    } else {
        match run.as_ref().map(|run| run.status.as_str()) {
            Some("running") => "execute_stage",
            Some("completed") => "done",
            Some("paused" | "failed" | "idle") => "paused",
            Some("waiting_human") => "wait_for_human",
            None if selected_project.is_none() => "start_run",
            None => "start_run",
            _ => "paused",
        }
    };
    Ok(NextActionBrief {
        account_id: context.account_id,
        autonomy_mode: match workspace.active_account.collab_preferences.autonomy_mode {
            crate::workspace_hub::AutonomyMode::Autopilot => "autopilot",
            crate::workspace_hub::AutonomyMode::Guided => "guided",
            crate::workspace_hub::AutonomyMode::ReviewAll => "review_all",
        }
        .to_owned(),
        agent_directives: workspace
            .active_account
            .collab_preferences
            .agent_directives,
        channel_id: context.channel_id,
        channel_name: context.channel_name,
        channel_dna: workspace.active_channel.dna,
        project_id: selected_project,
        run,
        pending_decisions,
        recently_resolved_decisions,
        recommended_mode: recommended_mode.to_owned(),
    })
}

fn list_decisions_in_context(
    store: &AutopilotStore,
    project_id: Option<&str>,
    status: Option<&str>,
    context: &AutopilotContext,
    limit: Option<usize>,
) -> AutopilotResult<Vec<HumanDecisionCard>> {
    let mut statement = store
        .database
        .connection
        .prepare(&format!(
            "SELECT {DECISION_COLUMNS} FROM autopilot_decisions
             WHERE account_id=?1 AND channel_id=?2
               AND (?3 IS NULL OR project_id=?3) AND (?4 IS NULL OR status=?4)
             ORDER BY CASE status WHEN 'pending' THEN 0 ELSE 1 END,
                      COALESCE(resolved_at_ms,created_at_ms) DESC,decision_id
             LIMIT COALESCE(?5,-1)"
        ))
        .map_err(database_error)?;
    let rows = statement
        .query_map(
            params![
                context.account_id,
                context.channel_id,
                project_id,
                status,
                limit.map(|value| value as i64)
            ],
            decision_from_row,
        )
        .map_err(database_error)?;
    rows.map(|row| row.map_err(database_error))
        .collect::<AutopilotResult<Vec<_>>>()
}

fn validate_decision_request(request: &DecisionRequest) -> AutopilotResult<()> {
    for (field, value, limit) in [
        ("kind", Some(request.kind.as_str()), 32),
        ("title", Some(request.title.as_str()), 500),
        ("prompt", Some(request.prompt.as_str()), 4000),
        ("targetScreen", Some(request.target_screen.as_str()), 128),
        ("targetStudioView", Some(request.target_studio_view.as_str()), 128),
        ("expectedAssetKind", Some(request.expected_asset_kind.as_str()), 128),
        ("requestedByAgent", Some(request.requested_by_agent.as_str()), 128),
    ] {
        validate_optional_text(field, value, limit)?;
    }
    if request.options.len() > 6 {
        return Err(AutopilotError::new(
            "invalid_options",
            "Une décision ne peut contenir plus de 6 options.",
        ));
    }
    for option in &request.options {
        validate_optional_text("option.id", Some(&option.id), 128)?;
        validate_optional_text("option.label", Some(&option.label), 500)?;
        validate_optional_text("option.summary", option.summary.as_deref(), 2000)?;
        validate_optional_text(
            "option.voiceSessionId",
            option.voice_session_id.as_deref(),
            128,
        )?;
    }
    if request.audio_session_ids.len() > 8
        || request
            .audio_session_ids
            .iter()
            .any(|id| id.trim().is_empty() || id.chars().count() > 128)
    {
        return Err(AutopilotError::new(
            "invalid_payload",
            "audioSessionIds accepte au plus 8 identifiants non vides de 128 caractères.",
        ));
    }
    if request
        .target_timecode_sec
        .is_some_and(|time| !time.is_finite() || !(0.0..=86400.0).contains(&time))
    {
        return Err(AutopilotError::new(
            "invalid_timecode",
            "Le timecode doit être compris entre 0 et 86400 secondes.",
        ));
    }
    let _ = ();
    Ok(())
}

fn validate_resolve_request(request: &ResolveRequest) -> AutopilotResult<()> {
    for (field, value, limit) in [
        ("selectedOptionId", Some(request.selected_option_id.as_str()), 128),
        ("responseText", Some(request.response_text.as_str()), 4000),
        ("providedPath", Some(request.provided_path.as_str()), 2000),
        ("directiveText", Some(request.directive_text.as_str()), 240),
    ] {
        validate_optional_text(field, value, limit)?;
    }
    if !matches!(request.outcome.as_str(), "" | "approved" | "rejected") {
        return Err(AutopilotError::new(
            "invalid_payload",
            "outcome doit valoir approved ou rejected.",
        ));
    }
    let scope = request.project_skill_scope.trim();
    if !matches!(scope, "" | "phase" | "project") {
        return Err(AutopilotError::new(
            "invalid_payload",
            "projectSkillScope doit valoir phase ou project.",
        ));
    }
    Ok(())
}

fn decision_from_row(row: &Row<'_>) -> rusqlite::Result<HumanDecisionCard> {
    let options_json: String = row.get(9)?;
    let options = serde_json::from_str(&options_json).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(
            9,
            rusqlite::types::Type::Text,
            Box::new(error),
        )
    })?;
    let audio_json: String = row.get(24)?;
    let audio_session_ids = serde_json::from_str(&audio_json).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(
            24,
            rusqlite::types::Type::Text,
            Box::new(error),
        )
    })?;
    Ok(HumanDecisionCard {
        decision_id: row.get(0)?,
        run_id: row.get(1)?,
        account_id: row.get(2)?,
        channel_id: row.get(3)?,
        project_id: row.get(4)?,
        stage: row.get(5)?,
        kind: row.get(6)?,
        title: row.get(7)?,
        prompt: row.get(8)?,
        options,
        target_screen: row.get(10)?,
        target_studio_view: row.get(11)?,
        target_timecode_sec: row.get(12)?,
        expected_asset_kind: row.get(13)?,
        blocking: row.get::<_, i64>(14)? != 0,
        status: row.get(15)?,
        requested_by_agent: row.get(16)?,
        selected_option_id: row.get(17)?,
        response_text: row.get(18)?,
        provided_path: row.get(19)?,
        remembered_directive: row.get(20)?,
        created_at_ms: row.get(21)?,
        resolved_at_ms: row.get(22)?,
        updated_at_ms: row.get(23)?,
        audio_session_ids,
    })
}
