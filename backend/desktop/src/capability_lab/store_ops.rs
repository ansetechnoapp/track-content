use super::{
    BENCHMARK_STATUSES, BENCHMARK_VERDICTS, BacklogExport, CapabilityBenchmarkRecord, GAP_LAYERS,
    GAP_SEVERITIES, GAP_STATUSES, LabError, LabResult, SoftwareGapRecord, database_error,
    serialization_error,
    store::{
        CapabilityLabStore, LabContext, invalid, normalize_gap_filter, overall_score,
        parse_json_column, parse_payload, required_opt, trim_optional, validate_enum,
        validate_payload, validate_scores, validate_segment,
    },
};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use uuid::Uuid;

const BENCHMARK_SCHEMA: &str =
    include_str!("../../schemas/capability-benchmark-request.v1.schema.json");
const GAP_SCHEMA: &str = include_str!("../../schemas/capability-gap-request.v1.schema.json");

const BENCHMARK_COLUMNS: &str = "benchmark_id,account_id,channel_id,video_id,blueprint_id,\
    pattern_id,project_id,title,segment_start_sec,segment_end_sec,target_capability,status,verdict,\
    agent_commands_used_json,comparison_bundle_path,score_visual,score_pacing,score_audio,\
    score_overall,findings,reusable_asset_ref,created_at_ms,updated_at_ms";
const GAP_COLUMNS: &str = "gap_id,account_id,channel_id,benchmark_id,video_id,pattern_id,title,\
    layer,severity,status,reference_timecode,evidence_path,symptom,proposed_solution,target_lot,\
    created_at_ms,updated_at_ms";

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct BenchmarkRequest {
    video_id: Option<String>,
    blueprint_id: Option<String>,
    pattern_id: Option<String>,
    project_id: Option<String>,
    title: Option<String>,
    segment_start_sec: Option<i64>,
    segment_end_sec: Option<i64>,
    target_capability: Option<String>,
    status: Option<String>,
    verdict: Option<String>,
    agent_commands_used: Option<Vec<String>>,
    comparison_bundle_path: Option<String>,
    score_visual: Option<i64>,
    score_pacing: Option<i64>,
    score_audio: Option<i64>,
    score_overall: Option<i64>,
    findings: Option<String>,
    reusable_asset_ref: Option<String>,
    gap: Option<GapRequest>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default, deny_unknown_fields)]
struct GapRequest {
    benchmark_id: Option<String>,
    video_id: Option<String>,
    pattern_id: Option<String>,
    title: Option<String>,
    layer: Option<String>,
    severity: Option<String>,
    status: Option<String>,
    reference_timecode: Option<String>,
    evidence_path: Option<String>,
    symptom: Option<String>,
    proposed_solution: Option<String>,
    target_lot: Option<String>,
}

impl CapabilityLabStore {
    pub fn list_benchmarks(
        &self,
        channel_id: Option<&str>,
        verdict: Option<&str>,
        project_id: Option<&str>,
        limit: usize,
    ) -> LabResult<Vec<CapabilityBenchmarkRecord>> {
        let context = self.active_context(channel_id)?;
        let verdict = verdict.map(str::trim).filter(|value| !value.is_empty());
        if verdict.is_some_and(|value| !BENCHMARK_VERDICTS.contains(&value)) {
            return Err(invalid("verdict", "Valeur de verdict inconnue."));
        }
        let mut statement = self
            .database
            .connection
            .prepare(&format!(
                "SELECT {BENCHMARK_COLUMNS} FROM capability_benchmarks
             WHERE account_id=?1 AND channel_id=?2
               AND (?3 IS NULL OR verdict=?3) AND (?4 IS NULL OR project_id=?4)
             ORDER BY updated_at_ms DESC, benchmark_id LIMIT ?5"
            ))
            .map_err(database_error)?;
        statement
            .query_map(
                params![
                    context.account_id,
                    context.channel_id,
                    verdict,
                    project_id,
                    i64::try_from(limit.clamp(1, 500)).unwrap_or(500)
                ],
                benchmark_from_row,
            )
            .map_err(database_error)?
            .map(|row| row.map_err(database_error))
            .collect()
    }

    pub fn create_benchmark(
        &mut self,
        channel_id: Option<&str>,
        payload: &Value,
    ) -> LabResult<CapabilityBenchmarkRecord> {
        self.ensure_unlocked()?;
        validate_payload(payload, BENCHMARK_SCHEMA)?;
        let request: BenchmarkRequest = parse_payload(payload)?;
        let context = self.active_context(channel_id)?;
        let start = request.segment_start_sec.unwrap_or(0);
        let end = request.segment_end_sec.unwrap_or(15);
        validate_segment(start, end)?;
        let status = request.status.as_deref().unwrap_or("planned");
        let verdict = request.verdict.as_deref().unwrap_or("pending");
        validate_enum(status, &BENCHMARK_STATUSES, "status")?;
        validate_enum(verdict, &BENCHMARK_VERDICTS, "verdict")?;
        validate_scores([
            request.score_visual,
            request.score_pacing,
            request.score_audio,
            request.score_overall,
        ])?;
        let video_id = trim_optional(request.video_id);
        let blueprint_id = trim_optional(request.blueprint_id);
        let pattern_id = trim_optional(request.pattern_id);
        let project_id = trim_optional(request.project_id);
        if let Some(blueprint) = blueprint_id.as_deref()
            && !self.blueprint_exists(&context, blueprint)?
        {
            return Err(LabError::new(
                "blueprint_not_found",
                "Le blueprint n’existe pas dans cette niche.",
            ));
        }
        if let Some(project) = project_id.as_deref()
            && self.project_exists(project)?
        {
            self.hub
                .assign_project(project, &context.channel_id, "benchmark")
                .map_err(super::store::from_hub)?;
        }
        let title = request
            .title
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "Benchmark de référence".to_owned());
        let benchmark_id = format!("bm_{}", Uuid::new_v4().simple());
        let now = super::now_ms();
        let commands = serde_json::to_string(&request.agent_commands_used.unwrap_or_default())
            .map_err(serialization_error)?;
        self.database
            .connection
            .execute(
                "INSERT INTO capability_benchmarks
                 (benchmark_id,account_id,channel_id,video_id,blueprint_id,pattern_id,project_id,
                  title,segment_start_sec,segment_end_sec,target_capability,status,verdict,
                  agent_commands_used_json,comparison_bundle_path,score_visual,score_pacing,
                  score_audio,score_overall,findings,reusable_asset_ref,created_at_ms,updated_at_ms)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?22)",
                params![
                    benchmark_id,
                    context.account_id,
                    context.channel_id,
                    video_id,
                    blueprint_id,
                    pattern_id,
                    project_id,
                    title,
                    start,
                    end,
                    request.target_capability.unwrap_or_default().trim(),
                    status,
                    verdict,
                    commands,
                    request.comparison_bundle_path.unwrap_or_default().trim(),
                    request.score_visual,
                    request.score_pacing,
                    request.score_audio,
                    overall_score(request.score_overall, request.score_visual, request.score_pacing, request.score_audio)?,
                    request.findings.unwrap_or_default().trim(),
                    request.reusable_asset_ref.unwrap_or_default().trim(),
                    now
                ],
            )
            .map_err(database_error)?;
        self.mark_video_benchmarked(&context, video_id.as_deref())?;
        self.get_benchmark(Some(&context.channel_id), &benchmark_id)
    }

    pub fn evaluate_benchmark(
        &mut self,
        channel_id: Option<&str>,
        benchmark_id: &str,
        payload: &Value,
    ) -> LabResult<CapabilityBenchmarkRecord> {
        self.ensure_unlocked()?;
        validate_payload(payload, BENCHMARK_SCHEMA)?;
        let request: BenchmarkRequest = parse_payload(payload)?;
        let context = self.active_context(channel_id)?;
        let existing = self.get_benchmark(Some(&context.channel_id), benchmark_id)?;
        let start = request
            .segment_start_sec
            .unwrap_or(existing.segment_start_sec);
        let end = request.segment_end_sec.unwrap_or(existing.segment_end_sec);
        validate_segment(start, end)?;
        let status = request.status.as_deref().unwrap_or("evaluated");
        let verdict = request.verdict.as_deref().unwrap_or(&existing.verdict);
        validate_enum(status, &BENCHMARK_STATUSES, "status")?;
        validate_enum(verdict, &BENCHMARK_VERDICTS, "verdict")?;
        let visual = request.score_visual.or(existing.score_visual);
        let pacing = request.score_pacing.or(existing.score_pacing);
        let audio = request.score_audio.or(existing.score_audio);
        validate_scores([visual, pacing, audio, request.score_overall])?;
        let overall = overall_score(request.score_overall, visual, pacing, audio)?;
        let tx = self
            .database
            .connection
            .transaction()
            .map_err(database_error)?;
        tx.execute(
            "UPDATE capability_benchmarks SET
             segment_start_sec=?1,segment_end_sec=?2,status=?3,verdict=?4,
             score_visual=?5,score_pacing=?6,score_audio=?7,score_overall=?8,
             findings=COALESCE(?9,findings),reusable_asset_ref=COALESCE(?10,reusable_asset_ref),
             comparison_bundle_path=COALESCE(?11,comparison_bundle_path),
             agent_commands_used_json=COALESCE(?12,agent_commands_used_json),updated_at_ms=?13
             WHERE account_id=?14 AND channel_id=?15 AND benchmark_id=?16",
            params![
                start,
                end,
                status,
                verdict,
                visual,
                pacing,
                audio,
                overall,
                request.findings.map(|value| value.trim().to_owned()),
                request
                    .reusable_asset_ref
                    .map(|value| value.trim().to_owned()),
                request
                    .comparison_bundle_path
                    .map(|value| value.trim().to_owned()),
                request
                    .agent_commands_used
                    .as_ref()
                    .map(serde_json::to_string)
                    .transpose()
                    .map_err(serialization_error)?,
                super::now_ms(),
                context.account_id,
                context.channel_id,
                benchmark_id
            ],
        )
        .map_err(database_error)?;
        let gap = request.gap;
        if matches!(verdict, "missing_gap" | "fragile")
            && let Some(gap) = gap
        {
            let mut gap = gap;
            gap.benchmark_id = Some(benchmark_id.to_owned());
            gap.video_id = gap.video_id.or(existing.video_id.clone());
            gap.pattern_id = gap.pattern_id.or(existing.pattern_id.clone());
            insert_gap(&tx, &context, &gap, true)?;
        }
        tx.commit().map_err(database_error)?;
        self.mark_video_benchmarked(&context, existing.video_id.as_deref())?;
        self.get_benchmark(Some(&context.channel_id), benchmark_id)
    }

    pub fn delete_benchmark(&self, channel_id: Option<&str>, benchmark_id: &str) -> LabResult<()> {
        self.ensure_unlocked()?;
        let context = self.active_context(channel_id)?;
        let tx = self
            .database
            .connection
            .unchecked_transaction()
            .map_err(database_error)?;
        tx.execute(
            "UPDATE capability_software_gaps SET benchmark_id=NULL,updated_at_ms=?1
             WHERE account_id=?2 AND channel_id=?3 AND benchmark_id=?4",
            params![
                super::now_ms(),
                context.account_id,
                context.channel_id,
                benchmark_id
            ],
        )
        .map_err(database_error)?;
        let deleted = tx
            .execute(
                "DELETE FROM capability_benchmarks
                 WHERE account_id=?1 AND channel_id=?2 AND benchmark_id=?3",
                params![context.account_id, context.channel_id, benchmark_id],
            )
            .map_err(database_error)?;
        if deleted == 0 {
            return Err(LabError::new(
                "benchmark_not_found",
                "Benchmark introuvable dans cette niche.",
            ));
        }
        tx.commit().map_err(database_error)
    }

    pub fn list_gaps(
        &self,
        channel_id: Option<&str>,
        status: Option<&str>,
        layer: Option<&str>,
        severity: Option<&str>,
    ) -> LabResult<Vec<SoftwareGapRecord>> {
        let context = self.active_context(channel_id)?;
        let status = normalize_gap_filter(status)?;
        if layer.is_some_and(|value| !GAP_LAYERS.contains(&value)) {
            return Err(invalid("layer", "Valeur de couche inconnue."));
        }
        if severity.is_some_and(|value| !GAP_SEVERITIES.contains(&value)) {
            return Err(invalid("severity", "Valeur de sévérité inconnue."));
        }
        let mut statement = self
            .database
            .connection
            .prepare(&format!(
                "SELECT {GAP_COLUMNS} FROM capability_software_gaps
             WHERE account_id=?1 AND channel_id=?2
               AND (?3 IS NULL OR status=?3) AND (?4 IS NULL OR layer=?4)
               AND (?5 IS NULL OR severity=?5)
             ORDER BY CASE severity WHEN 'critical' THEN 0 WHEN 'high' THEN 1
                    WHEN 'medium' THEN 2 ELSE 3 END, updated_at_ms DESC, gap_id"
            ))
            .map_err(database_error)?;
        statement
            .query_map(
                params![
                    context.account_id,
                    context.channel_id,
                    status,
                    layer,
                    severity
                ],
                gap_from_row,
            )
            .map_err(database_error)?
            .map(|row| row.map_err(database_error))
            .collect()
    }

    pub fn create_gap(
        &self,
        channel_id: Option<&str>,
        payload: &Value,
    ) -> LabResult<SoftwareGapRecord> {
        self.ensure_unlocked()?;
        validate_payload(payload, GAP_SCHEMA)?;
        let request: GapRequest = parse_payload(payload)?;
        let context = self.active_context(channel_id)?;
        let gap_id = insert_gap(&self.database.connection, &context, &request, true)?;
        self.get_gap(&context, &gap_id)
    }

    pub fn update_gap(
        &self,
        channel_id: Option<&str>,
        gap_id: &str,
        payload: &Value,
    ) -> LabResult<SoftwareGapRecord> {
        self.ensure_unlocked()?;
        validate_payload(payload, GAP_SCHEMA)?;
        let request: GapRequest = parse_payload(payload)?;
        let context = self.active_context(channel_id)?;
        let current = self.get_gap(&context, gap_id)?;
        let layer = request.layer.as_deref().unwrap_or(&current.layer);
        let severity = request.severity.as_deref().unwrap_or(&current.severity);
        let status = request.status.as_deref().unwrap_or(&current.status);
        validate_enum(layer, &GAP_LAYERS, "layer")?;
        validate_enum(severity, &GAP_SEVERITIES, "severity")?;
        validate_enum(status, &GAP_STATUSES, "status")?;
        let updated = self
            .database
            .connection
            .execute(
                "UPDATE capability_software_gaps SET
                 benchmark_id=COALESCE(?1,benchmark_id),video_id=COALESCE(?2,video_id),
                 pattern_id=COALESCE(?3,pattern_id),title=COALESCE(?4,title),layer=?5,severity=?6,
                 status=?7,reference_timecode=COALESCE(?8,reference_timecode),
                 evidence_path=COALESCE(?9,evidence_path),symptom=COALESCE(?10,symptom),
                 proposed_solution=COALESCE(?11,proposed_solution),
                 target_lot=COALESCE(?12,target_lot),updated_at_ms=?13
                 WHERE account_id=?14 AND channel_id=?15 AND gap_id=?16",
                params![
                    request.benchmark_id,
                    request.video_id,
                    request.pattern_id,
                    request.title.map(|value| value.trim().to_owned()),
                    layer,
                    severity,
                    status,
                    request
                        .reference_timecode
                        .map(|value| value.trim().to_owned()),
                    request.evidence_path.map(|value| value.trim().to_owned()),
                    request.symptom.map(|value| value.trim().to_owned()),
                    request
                        .proposed_solution
                        .map(|value| value.trim().to_owned()),
                    request.target_lot.map(|value| value.trim().to_owned()),
                    super::now_ms(),
                    context.account_id,
                    context.channel_id,
                    gap_id
                ],
            )
            .map_err(database_error)?;
        if updated == 0 {
            return Err(LabError::new(
                "gap_not_found",
                "Manque logiciel introuvable.",
            ));
        }
        self.get_gap(&context, gap_id)
    }

    pub fn export_gaps_backlog(
        &self,
        channel_id: Option<&str>,
        status: Option<&str>,
        layer: Option<&str>,
        severity: Option<&str>,
    ) -> LabResult<BacklogExport> {
        let context = self.active_context(channel_id)?;
        let mut gaps = self.list_gaps(Some(&context.channel_id), status, layer, severity)?;
        if status.is_none() {
            gaps.retain(|gap| matches!(gap.status.as_str(), "open" | "planned"));
        }
        let mut counts_by_severity = BTreeMap::new();
        let mut counts_by_layer = BTreeMap::new();
        for gap in &gaps {
            *counts_by_severity.entry(gap.severity.clone()).or_insert(0) += 1;
            *counts_by_layer.entry(gap.layer.clone()).or_insert(0) += 1;
        }
        let generated_at_ms = super::now_ms();
        let markdown = backlog_markdown(&context, &gaps, generated_at_ms);
        Ok(BacklogExport {
            channel_id: context.channel_id,
            channel_name: context.channel_name,
            niche_topic: context.niche_topic,
            generated_at_ms,
            total_gaps: gaps.len(),
            counts_by_severity,
            counts_by_layer,
            gaps,
            markdown,
        })
    }

    fn get_benchmark(
        &self,
        channel_id: Option<&str>,
        benchmark_id: &str,
    ) -> LabResult<CapabilityBenchmarkRecord> {
        let context = self.active_context(channel_id)?;
        self.database
            .connection
            .query_row(
                &format!(
                    "SELECT {BENCHMARK_COLUMNS} FROM capability_benchmarks
                     WHERE account_id=?1 AND channel_id=?2 AND benchmark_id=?3"
                ),
                params![context.account_id, context.channel_id, benchmark_id],
                benchmark_from_row,
            )
            .optional()
            .map_err(database_error)?
            .ok_or_else(|| {
                LabError::new(
                    "benchmark_not_found",
                    "Benchmark introuvable dans cette niche.",
                )
            })
    }

    fn get_gap(&self, context: &LabContext, gap_id: &str) -> LabResult<SoftwareGapRecord> {
        self.database
            .connection
            .query_row(
                &format!(
                    "SELECT {GAP_COLUMNS} FROM capability_software_gaps
                     WHERE account_id=?1 AND channel_id=?2 AND gap_id=?3"
                ),
                params![context.account_id, context.channel_id, gap_id],
                gap_from_row,
            )
            .optional()
            .map_err(database_error)?
            .ok_or_else(|| LabError::new("gap_not_found", "Manque logiciel introuvable."))
    }

    fn blueprint_exists(&self, context: &LabContext, id: &str) -> LabResult<bool> {
        self.database
            .connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM capability_blueprints
                 WHERE account_id=?1 AND channel_id=?2 AND blueprint_id=?3)",
                params![context.account_id, context.channel_id, id],
                |row| row.get(0),
            )
            .map_err(database_error)
    }
}

fn insert_gap(
    connection: &Connection,
    context: &LabContext,
    request: &GapRequest,
    require_fields: bool,
) -> LabResult<String> {
    let title = required_opt(request.title.as_deref(), "title", require_fields)?;
    let layer = request.layer.as_deref().unwrap_or("workflow");
    let severity = request.severity.as_deref().unwrap_or("medium");
    let status = request.status.as_deref().unwrap_or("open");
    validate_enum(layer, &GAP_LAYERS, "layer")?;
    validate_enum(severity, &GAP_SEVERITIES, "severity")?;
    validate_enum(status, &GAP_STATUSES, "status")?;
    let symptom = required_opt(request.symptom.as_deref(), "symptom", require_fields)?;
    let gap_id = format!("gap_{}", Uuid::new_v4().simple());
    let now = super::now_ms();
    connection
        .execute(
            "INSERT INTO capability_software_gaps
             (gap_id,account_id,channel_id,benchmark_id,video_id,pattern_id,title,layer,severity,
              status,reference_timecode,evidence_path,symptom,proposed_solution,target_lot,
              created_at_ms,updated_at_ms)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?16)",
            params![
                gap_id,
                context.account_id,
                context.channel_id,
                request.benchmark_id,
                request.video_id,
                request.pattern_id,
                title,
                layer,
                severity,
                status,
                request
                    .reference_timecode
                    .as_deref()
                    .unwrap_or_default()
                    .trim(),
                request.evidence_path.as_deref().unwrap_or_default().trim(),
                symptom,
                request
                    .proposed_solution
                    .as_deref()
                    .unwrap_or_default()
                    .trim(),
                request.target_lot.as_deref().unwrap_or_default().trim(),
                now
            ],
        )
        .map_err(database_error)?;
    Ok(gap_id)
}

fn backlog_markdown(context: &LabContext, gaps: &[SoftwareGapRecord], generated: i64) -> String {
    let mut output = format!(
        "# Backlog logiciel — {}\n\n- Niche : {}\n- Sujet : {}\n- Généré : {}\n- Manques filtrés : {}\n\n| Sévérité | Couche | Statut | Timecode référence | Preuve A/B | Symptôme | Piste de solution |\n|---|---|---|---|---|---|---|\n",
        context.channel_name,
        context.channel_name,
        context.niche_topic,
        generated,
        gaps.len()
    );
    for gap in gaps {
        output.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} |\n",
            markdown_cell(&gap.severity),
            markdown_cell(&gap.layer),
            markdown_cell(&gap.status),
            markdown_cell(&gap.reference_timecode),
            markdown_cell(&gap.evidence_path),
            markdown_cell(&gap.symptom),
            markdown_cell(&gap.proposed_solution)
        ));
    }
    for (severity, heading) in [
        ("critical", "Critique"),
        ("high", "Haut"),
        ("medium", "Moyen"),
        ("low", "Bas"),
    ] {
        output.push_str(&format!("\n## {heading}\n\n"));
        let selected = gaps
            .iter()
            .filter(|gap| gap.severity == severity)
            .collect::<Vec<_>>();
        if selected.is_empty() {
            output.push_str("_Aucun manque dans cette catégorie._\n");
        }
        for gap in selected {
            output.push_str(&format!(
                "- **{}** ({}) · {} · preuve : {} · symptôme : {} · solution : {}\n",
                markdown_cell(&gap.title),
                gap.layer,
                if gap.reference_timecode.is_empty() {
                    "timecode non renseigné"
                } else {
                    &gap.reference_timecode
                },
                if gap.evidence_path.is_empty() {
                    "non fournie"
                } else {
                    &gap.evidence_path
                },
                markdown_cell(&gap.symptom),
                markdown_cell(&gap.proposed_solution)
            ));
        }
    }
    output
}

fn markdown_cell(value: &str) -> String {
    value.replace('|', "\\|").replace(['\r', '\n'], " ")
}

fn benchmark_from_row(row: &Row<'_>) -> rusqlite::Result<CapabilityBenchmarkRecord> {
    Ok(CapabilityBenchmarkRecord {
        benchmark_id: row.get(0)?,
        account_id: row.get(1)?,
        channel_id: row.get(2)?,
        video_id: row.get(3)?,
        blueprint_id: row.get(4)?,
        pattern_id: row.get(5)?,
        project_id: row.get(6)?,
        title: row.get(7)?,
        segment_start_sec: row.get(8)?,
        segment_end_sec: row.get(9)?,
        target_capability: row.get(10)?,
        status: row.get(11)?,
        verdict: row.get(12)?,
        agent_commands_used: parse_json_column(row.get(13)?)?,
        comparison_bundle_path: row.get(14)?,
        score_visual: row.get(15)?,
        score_pacing: row.get(16)?,
        score_audio: row.get(17)?,
        score_overall: row.get(18)?,
        findings: row.get(19)?,
        reusable_asset_ref: row.get(20)?,
        created_at_ms: row.get(21)?,
        updated_at_ms: row.get(22)?,
    })
}

fn gap_from_row(row: &Row<'_>) -> rusqlite::Result<SoftwareGapRecord> {
    Ok(SoftwareGapRecord {
        gap_id: row.get(0)?,
        account_id: row.get(1)?,
        channel_id: row.get(2)?,
        benchmark_id: row.get(3)?,
        video_id: row.get(4)?,
        pattern_id: row.get(5)?,
        title: row.get(6)?,
        layer: row.get(7)?,
        severity: row.get(8)?,
        status: row.get(9)?,
        reference_timecode: row.get(10)?,
        evidence_path: row.get(11)?,
        symptom: row.get(12)?,
        proposed_solution: row.get(13)?,
        target_lot: row.get(14)?,
        created_at_ms: row.get(15)?,
        updated_at_ms: row.get(16)?,
    })
}
