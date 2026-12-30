//! Exécuteur de l'Usine Autonome Multi-Chaînes (`FactoryDispatchExecutor`) :
//! - Relie `dispatch_jobs` -> `active_planner` (validation SQLite, zéro parsing prose) ;
//! - Préemption humaine douce via `workspace_leases` (`human_ui` -> `WaitingZoneLease`, 0 token) ;
//! - Verrou Porte B Storyboard avant `timeline_rough_cut` et étapes aval ;
//! - Réservoir `approved` + `daily_launch_cap` par chaîne + auto-proposition `proposed` si `< 3`.

use super::circuit_breaker;
use super::ephemeral_cli::{EphemeralCliRequest, run_ephemeral_cli_mission};
use super::quota_gate::{QuotaAdmission, admit_cli_provider};
use super::step_profiles::profile_for_step;
use crate::active_planner::store::ActivePlannerStore;
use crate::channel_plan::store::ChannelPlanStore;
use crate::dispatch_supervisor::store::DispatchStore;
use crate::dispatch_supervisor::supervisor::{
    DispatchJobExecutor, JobExecutionOutcome, register_global_executor,
};
use crate::dispatch_supervisor::{
    DEFAULT_MAX_WIP_PROJECTS, DispatchEnqueueRequest, DispatchJobRecord, JobStatus, QueueLane,
    now_ms,
};
use crate::execution_scope::ExecutionScope;
use crate::storage::Database;
use crate::workspace_hub::store::WorkspaceHubStore;
use crate::workspace_leases::store::WorkspaceLeaseStore;
use crate::workspace_leases::{LeaseMode, LeaseOwnerKind, LeaseScopeKind};
use rusqlite::{OptionalExtension, params};
use serde_json::{Value, json};
use std::sync::{Arc, atomic::AtomicBool};
use std::time::Duration;

pub const DEFAULT_DAILY_LAUNCH_CAP_PER_CHANNEL: usize = 1;
pub const APPROVED_RESERVOIR_LOW_WATERMARK: usize = 3;
const DAY_MS: i64 = 24 * 60 * 60 * 1_000;

pub struct FactoryDispatchExecutor;

pub fn install_factory_executor() {
    register_global_executor(Arc::new(FactoryDispatchExecutor));
}

impl DispatchJobExecutor for FactoryDispatchExecutor {
    fn execute(&self, job: &DispatchJobRecord) -> JobExecutionOutcome {
        match job.kind.as_str() {
            "active_planner_step" => execute_active_planner_step_job(job),
            "channel_reservoir_tick" => execute_channel_reservoir_tick(job),
            "assisted_delivery_seal" => execute_assisted_delivery_seal(job),
            other => JobExecutionOutcome::Failed {
                code: "unsupported_job_kind".to_owned(),
                message: format!("Type de job superviseur non pris en charge : {other}"),
                retry_after_ms: None,
            },
        }
    }
}

/// Vérifie que le compte actif n'est pas verrouillé par PIN (`workspace.session_locked`).
fn is_workspace_locked() -> bool {
    WorkspaceHubStore::open()
        .ok()
        .and_then(|hub| hub.bootstrap_summary().ok())
        .is_some_and(|summary| summary.locked)
}

/// Vérifie la préemption humaine (`human_ui` actif sur la zone du projet).
fn has_human_preemption(account_id: &str, project_id: &str, scope: LeaseScopeKind) -> bool {
    if project_id.trim().is_empty() {
        return false;
    }
    let Ok(mut store) = WorkspaceLeaseStore::open() else {
        return false;
    };
    let Ok(check) = store.check_access(
        account_id,
        project_id,
        scope,
        "*",
        LeaseMode::Exclusive,
        Some("factory_worker"),
    ) else {
        return false;
    };
    check
        .blocking_lease
        .is_some_and(|lease| lease.owner_kind == LeaseOwnerKind::HumanUi)
}

/// Vérifie la Porte B Storyboard (`visual_coverage_check` terminé) avant tout montage 30 fps.
pub fn is_storyboard_gate_b_passed(project_id: &str) -> bool {
    let Ok(db) = Database::open() else {
        return false;
    };
    let status: Option<String> = db
        .connection
        .query_row(
            "SELECT status FROM active_plan_steps
             WHERE project_id = ?1 AND step_key = 'visual_coverage_check'
             LIMIT 1",
            [project_id.trim()],
            |row| row.get(0),
        )
        .optional()
        .ok()
        .flatten();
    matches!(status.as_deref(), Some("done" | "skipped"))
}

fn execute_active_planner_step_job(job: &DispatchJobRecord) -> JobExecutionOutcome {
    let now = now_ms();
    if is_workspace_locked() {
        return JobExecutionOutcome::Waiting {
            status: JobStatus::WaitingAccountUnlock,
            reason_fr: "Compte verrouillé par PIN : déverrouille Track Content pour reprendre."
                .to_owned(),
            not_before_ms: now.saturating_add(30_000),
        };
    }

    let step_key = job.step_key.as_deref().unwrap_or("");
    let phase = job
        .payload_json
        .get("phase")
        .and_then(Value::as_str)
        .unwrap_or("assembly");
    let profile = profile_for_step(step_key, phase);

    // 1. Préemption douce par édition humaine (0 token consommé).
    if has_human_preemption(&job.account_id, &job.project_id, profile.lease_scope) {
        return JobExecutionOutcome::Waiting {
            status: JobStatus::WaitingZoneLease,
            reason_fr: "En pause : tu édites actuellement ce projet (reprise auto dès libération)."
                .to_owned(),
            not_before_ms: now.saturating_add(10_000),
        };
    }

    // 2. Verrou Porte B Storyboard avant tout montage 30 fps.
    if profile.requires_storyboard_gate_b && !is_storyboard_gate_b_passed(&job.project_id) {
        return JobExecutionOutcome::Waiting {
            status: JobStatus::WaitingHuman,
            reason_fr: "Porte B Storyboard non validée : montage bloqué jusqu'à validation."
                .to_owned(),
            not_before_ms: 0,
        };
    }

    // 3. Lire l'étape réelle courante (mono-connexion légère) pour vérifier qu'elle est encore active.
    let current_step = match ActivePlannerStore::current_step_readonly(&job.project_id) {
        Ok(Some(step)) => step,
        Ok(None) => {
            return JobExecutionOutcome::Completed(json!({
                "status": "plan_already_completed_or_empty",
                "projectId": job.project_id,
            }));
        }
        Err(err) => {
            return JobExecutionOutcome::Failed {
                code: "planner_read_failed".to_owned(),
                message: err.message,
                retry_after_ms: Some(15_000),
            };
        }
    };

    if !step_key.is_empty() && current_step.step_key != step_key {
        return JobExecutionOutcome::Completed(json!({
            "status": "step_already_advanced",
            "expectedStep": step_key,
            "currentStep": current_step.step_key,
        }));
    }

    if current_step.status == "waiting_human" {
        return JobExecutionOutcome::Waiting {
            status: JobStatus::WaitingHuman,
            reason_fr: format!("Attend ta décision ◆ sur l'étape « {} ».", current_step.title),
            not_before_ms: 0,
        };
    }

    // 4. Admission Quota Gate (réserve 15 % + Canary + ModelGroupQuotaSnapshot).
    let effective_tier = profile.effective_tier(job.attempt);
    let active_llm_running = DispatchStore::open()
        .ok()
        .and_then(|s| s.summary(0).ok())
        .and_then(|sum| {
            sum.lanes
                .into_iter()
                .find(|l| l.lane == QueueLane::LlmAgent)
                .map(|l| l.running.saturating_sub(1))
        })
        .unwrap_or(0);

    let target = match admit_cli_provider(effective_tier, active_llm_running) {
        QuotaAdmission::Admit(t) => t,
        QuotaAdmission::WaitQuota {
            reason_fr,
            not_before_ms,
        } => {
            return JobExecutionOutcome::Waiting {
                status: JobStatus::WaitingQuota,
                reason_fr,
                not_before_ms,
            };
        }
        QuotaAdmission::NoProviderInstalled(msg) => {
            return JobExecutionOutcome::Failed {
                code: "no_cli_provider".to_owned(),
                message: msg,
                retry_after_ms: None,
            };
        }
    };

    let scope = ExecutionScope::autonomous(
        &job.account_id,
        &job.channel_id,
        Some(job.project_id.clone()),
    );

    let mission_prompt = format!(
        "Mission autonome Track Content Desktop (1 étape atomique, session éphémère).\n\
         Projet : {pid} | Chaîne : {ch} | Étape active : {sk} ({title})\n\
         Protocole obligatoire :\n\
         1. Exécute `active-planner next {pid}` pour lire ton colis borné (<= 6 Ko).\n\
         2. Réalise strictement cette étape via les commandes CLI autorisées (toujours passer `--project-id {pid}`).\n\
         3. Valide via `active-planner complete {pid} {sk} <request.json>`.\n\
         Ne change jamais la chaîne active globale UI et n'ouvre aucun fichier hors périmètre.",
        pid = job.project_id,
        ch = job.channel_id,
        sk = current_step.step_key,
        title = current_step.title,
    );

    let cli_req = EphemeralCliRequest {
        job_id: job.job_id.clone(),
        provider_id: target.provider_id.clone(),
        model_id: target.model_id.clone(),
        effort: target.effort.clone(),
        scope,
        prompt: mission_prompt,
        step_timeout: Duration::from_secs(profile.step_timeout_sec),
        idle_timeout: Duration::from_secs(profile.idle_timeout_sec),
    };

    let cancel_flag = Arc::new(AtomicBool::new(false));
    let report = match run_ephemeral_cli_mission(&cli_req, &cancel_flag) {
        Ok(r) => r,
        Err(err) => {
            let breaker_key = format!("cli:{}", target.provider_id);
            circuit_breaker::record_failure(&breaker_key, &err, false, None, now_ms());
            return JobExecutionOutcome::Failed {
                code: "ephemeral_cli_spawn_failed".to_owned(),
                message: err,
                retry_after_ms: Some(30_000),
            };
        }
    };

    // 5. Gestion quota / timeout / boucle identique.
    if let Some(q_err) = report.quota_error {
        let breaker_key = format!("cli:{}", target.provider_id);
        let until = circuit_breaker::record_failure(
            &breaker_key,
            q_err.kind,
            true,
            Some(q_err.cooldown_sec * 1_000),
            now_ms(),
        )
        .unwrap_or_else(|| now_ms() + q_err.cooldown_sec * 1_000);
        return JobExecutionOutcome::Waiting {
            status: JobStatus::WaitingQuota,
            reason_fr: format!(
                "Quota {} atteint ({}) — bascule ou reprise après cooldown.",
                target.provider_id, q_err.kind
            ),
            not_before_ms: until,
        };
    }

    if report.timed_out || report.idle_timed_out {
        let code = if report.idle_timed_out {
            "cli_idle_timeout"
        } else {
            "cli_step_timeout"
        };
        let is_loop = circuit_breaker::record_step_error_fingerprint(
            &job.project_id,
            &current_step.step_key,
            code,
            &target.provider_id,
        );
        if is_loop {
            return JobExecutionOutcome::Waiting {
                status: JobStatus::WaitingHuman,
                reason_fr: format!(
                    "Coupe-circuit : {code} répété sur « {} » — intervention requise ◆.",
                    current_step.title
                ),
                not_before_ms: 0,
            };
        }
        return JobExecutionOutcome::Failed {
            code: code.to_owned(),
            message: format!(
                "La session CLI {} a expiré ({code}) après {} ms.",
                target.provider_id, report.duration_ms
            ),
            retry_after_ms: Some(15_000),
        };
    }

    circuit_breaker::record_success(&format!("cli:{}", target.provider_id));

    // 6. Validation vérité terrain strictement via SQLite (jamais par prose stdout).
    match ActivePlannerStore::current_step_readonly(&job.project_id) {
        Ok(Some(after_step)) if after_step.step_key != current_step.step_key => {
            // L'étape a avancé proprement -> enfiler automatiquement la suivante (sauf si waiting_human).
            if after_step.status == "active" {
                let _ = enqueue_step_job(
                    &job.account_id,
                    &job.channel_id,
                    &job.project_id,
                    &after_step.step_key,
                    &after_step.phase,
                );
            }
            JobExecutionOutcome::Completed(json!({
                "completedStep": current_step.step_key,
                "nextStep": after_step.step_key,
                "providerId": target.provider_id,
                "modelId": target.model_id,
                "durationMs": report.duration_ms,
            }))
        }
        Ok(None) => {
            // Plan terminé ! Déclencher le contrôle du réservoir `approved` sur cette chaîne.
            let _ = enqueue_reservoir_tick(&job.account_id, &job.channel_id);
            JobExecutionOutcome::Completed(json!({
                "completedStep": current_step.step_key,
                "planCompleted": true,
                "providerId": target.provider_id,
                "durationMs": report.duration_ms,
            }))
        }
        Ok(Some(still_same)) if still_same.status == "waiting_human" => {
            JobExecutionOutcome::Waiting {
                status: JobStatus::WaitingHuman,
                reason_fr: format!(
                    "Décision humaine ◆ requise sur « {} ».",
                    still_same.title
                ),
                not_before_ms: 0,
            }
        }
        Ok(Some(still_same)) => {
            let err_sig = if still_same.last_error.is_empty() {
                "step_not_completed_in_sqlite"
            } else {
                still_same.last_error.as_str()
            };
            let is_loop = circuit_breaker::record_step_error_fingerprint(
                &job.project_id,
                &current_step.step_key,
                "step_incomplete",
                err_sig,
            );
            if is_loop {
                return JobExecutionOutcome::Waiting {
                    status: JobStatus::WaitingHuman,
                    reason_fr: format!(
                        "Même erreur répétée sur « {} » — escaladé en décision humaine ◆.",
                        still_same.title
                    ),
                    not_before_ms: 0,
                };
            }
            JobExecutionOutcome::Failed {
                code: "step_not_completed".to_owned(),
                message: format!(
                    "L'étape {} n'a pas été clôturée dans SQLite (diagnostic : {}).",
                    current_step.step_key, err_sig
                ),
                retry_after_ms: Some(10_000),
            }
        }
        Err(err) => JobExecutionOutcome::Failed {
            code: "planner_postcheck_failed".to_owned(),
            message: err.message,
            retry_after_ms: Some(15_000),
        },
    }
}

/// Contrôle le réservoir `approved` d'une chaîne :
/// - Respecte le plafond WIP global (`DEFAULT_MAX_WIP_PROJECTS`) et `daily_launch_cap` ;
/// - Lance le sujet `approved` prioritaire via `launch_item_for_scope` (zéro mutation UI) ;
/// - Si le réservoir `approved` tombe sous 3 sujets, signale qu'une auto-proposition `proposed` est due.
fn execute_channel_reservoir_tick(job: &DispatchJobRecord) -> JobExecutionOutcome {
    if is_workspace_locked() {
        return JobExecutionOutcome::Waiting {
            status: JobStatus::WaitingAccountUnlock,
            reason_fr: "Compte verrouillé par PIN.".to_owned(),
            not_before_ms: now_ms().saturating_add(30_000),
        };
    }

    let daily_cap = job
        .payload_json
        .get("dailyLaunchCap")
        .and_then(Value::as_u64)
        .map(|v| (v as usize).clamp(1, 2))
        .unwrap_or(DEFAULT_DAILY_LAUNCH_CAP_PER_CHANNEL);

    let wip_now = DispatchStore::open()
        .ok()
        .and_then(|s| s.summary(0).ok())
        .map(|sum| sum.active_wip_projects)
        .unwrap_or(0);
    if wip_now >= DEFAULT_MAX_WIP_PROJECTS {
        return JobExecutionOutcome::Waiting {
            status: JobStatus::WaitingResources,
            reason_fr: format!(
                "Plafond Kanban WIP atteint ({wip_now}/{DEFAULT_MAX_WIP_PROJECTS} projets actifs)."
            ),
            not_before_ms: now_ms().saturating_add(60_000),
        };
    }

    let Ok(db) = Database::open() else {
        return JobExecutionOutcome::Failed {
            code: "db_open_failed".to_owned(),
            message: "Base track-content.db indisponible.".to_owned(),
            retry_after_ms: Some(15_000),
        };
    };
    let since_24h = now_ms().saturating_sub(DAY_MS);
    let launched_today: usize = db
        .connection
        .query_row(
            "SELECT COUNT(*) FROM channel_plan_items
             WHERE account_id = ?1 AND channel_id = ?2
               AND status IN ('in_production', 'ready_to_publish', 'published')
               AND updated_at_ms >= ?3",
            params![job.account_id, job.channel_id, since_24h],
            |row| row.get::<_, i64>(0),
        )
        .unwrap_or(0)
        .max(0) as usize;

    let approved_count: usize = db
        .connection
        .query_row(
            "SELECT COUNT(*) FROM channel_plan_items
             WHERE account_id = ?1 AND channel_id = ?2 AND status = 'approved'",
            params![job.account_id, job.channel_id],
            |row| row.get::<_, i64>(0),
        )
        .unwrap_or(0)
        .max(0) as usize;

    let next_approved_id: Option<String> = if launched_today < daily_cap {
        db.connection
            .query_row(
                "SELECT item_id FROM channel_plan_items
                 WHERE account_id = ?1 AND channel_id = ?2
                   AND status = 'approved' AND linked_project_id IS NULL
                 ORDER BY priority DESC, created_at_ms ASC
                 LIMIT 1",
                params![job.account_id, job.channel_id],
                |row| row.get(0),
            )
            .optional()
            .ok()
            .flatten()
    } else {
        None
    };

    drop(db);

    let mut launched_project_id = None;
    if let Some(item_id) = next_approved_id {
        let scope = ExecutionScope::autonomous(&job.account_id, &job.channel_id, None);
        if let Ok(mut plan_store) = ChannelPlanStore::open()
            && let Ok(report) = plan_store.launch_item_for_scope(&scope, &item_id, None)
        {
            launched_project_id = Some(report.project_id.clone());
            if let Ok(Some(first_step)) =
                ActivePlannerStore::current_step_readonly(&report.project_id)
            {
                let _ = enqueue_step_job(
                    &job.account_id,
                    &job.channel_id,
                    &report.project_id,
                    &first_step.step_key,
                    &first_step.phase,
                );
            }
        }
    }

    let remaining_approved = approved_count.saturating_sub(usize::from(launched_project_id.is_some()));
    let needs_proposed_refill = remaining_approved < APPROVED_RESERVOIR_LOW_WATERMARK;

    JobExecutionOutcome::Completed(json!({
        "channelId": job.channel_id,
        "launchedToday": launched_today + usize::from(launched_project_id.is_some()),
        "dailyLaunchCap": daily_cap,
        "launchedProjectId": launched_project_id,
        "remainingApproved": remaining_approved,
        "needsProposedRefill": needs_proposed_refill,
    }))
}

/// Scellage asynchrone hors callback CEF (déplacement des écritures cross-DB `assisted_generation`).
fn execute_assisted_delivery_seal(job: &DispatchJobRecord) -> JobExecutionOutcome {
    let source_url = job
        .payload_json
        .get("sourcePageUrl")
        .and_then(Value::as_str)
        .unwrap_or("");
    let final_path = job
        .payload_json
        .get("finalMediaPath")
        .and_then(Value::as_str)
        .unwrap_or("");
    let sha256 = job
        .payload_json
        .get("sha256")
        .and_then(Value::as_str)
        .unwrap_or("");
    if job.project_id.is_empty() || final_path.is_empty() || sha256.is_empty() {
        return JobExecutionOutcome::Failed {
            code: "invalid_seal_payload".to_owned(),
            message: "Paramètres de scellage assisté incomplets.".to_owned(),
            retry_after_ms: None,
        };
    }
    if let Ok(mut store) = crate::assisted_generation::store::AssistedGenerationStore::open()
        && let Ok(Some(assisted_job)) =
            store.match_armed_job_for_project_delivery(&job.project_id, source_url)
    {
        let _ = store.mark_delivered_in_place(
            &assisted_job.job_id,
            final_path,
            sha256,
            "cef_armed_download_async",
        );
    }
    JobExecutionOutcome::Completed(json!({
        "sealed": true,
        "projectId": job.project_id,
        "sha256": sha256,
    }))
}

pub fn enqueue_step_job(
    account_id: &str,
    channel_id: &str,
    project_id: &str,
    step_key: &str,
    phase: &str,
) -> Result<DispatchJobRecord, String> {
    let profile = profile_for_step(step_key, phase);
    let mut store = DispatchStore::open()?;
    let req = DispatchEnqueueRequest {
        idempotency_key: format!("ap_step:{project_id}:{step_key}"),
        kind: "active_planner_step".to_owned(),
        queue_lane: profile.lane,
        account_id: account_id.to_owned(),
        channel_id: channel_id.to_owned(),
        project_id: project_id.to_owned(),
        step_key: Some(step_key.to_owned()),
        priority: profile.priority(),
        idempotent_retry: profile.idempotent_retry,
        requires_cef: profile.requires_cef,
        requires_ui_webview: false,
        resource_memory_mib: if profile.lane == QueueLane::MediaHeavy {
            1536
        } else {
            512
        },
        resource_cpu_threads: if profile.lane == QueueLane::MediaHeavy { 2 } else { 1 },
        max_attempts: 3,
        not_before_ms: 0,
        payload_json: json!({
            "phase": phase,
            "stepKey": step_key,
            "tier": profile.base_tier,
        }),
    };
    let job = store.enqueue(&req)?;
    crate::dispatch_supervisor::notify_global_wake();
    Ok(job)
}

pub fn enqueue_reservoir_tick(
    account_id: &str,
    channel_id: &str,
) -> Result<DispatchJobRecord, String> {
    let day_bucket = now_ms() / DAY_MS;
    let mut store = DispatchStore::open()?;
    let req = DispatchEnqueueRequest {
        idempotency_key: format!("reservoir:{channel_id}:{day_bucket}:{}", now_ms() / 60_000),
        kind: "channel_reservoir_tick".to_owned(),
        queue_lane: QueueLane::ApiLight,
        account_id: account_id.to_owned(),
        channel_id: channel_id.to_owned(),
        project_id: String::new(),
        step_key: None,
        priority: 30,
        idempotent_retry: true,
        requires_cef: false,
        requires_ui_webview: false,
        resource_memory_mib: 128,
        resource_cpu_threads: 1,
        max_attempts: 2,
        not_before_ms: 0,
        payload_json: json!({
            "dailyLaunchCap": DEFAULT_DAILY_LAUNCH_CAP_PER_CHANNEL,
        }),
    };
    let job = store.enqueue(&req)?;
    crate::dispatch_supervisor::notify_global_wake();
    Ok(job)
}
