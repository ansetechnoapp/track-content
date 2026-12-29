//! Orchestrateur Vision (Lots V2 & V4) :
//! - Visionne par l'API gratuite toutes les vidéos encore incomplètes, passe après passe
//!   (Hook 0–30 s, puis vidéo entière ou tranches de 4 min). Sur 429, clé absente ou accord
//!   absent, la mission part dans la File Cloud et garde les tranches déjà reçues.
//! - Applique un rapport complet :
//!   * met en cache les rapports de référence de la niche ;
//!   * regroupe les P0/P1 dans UNE SEULE étape du plan actif ;
//!   * attend l'utilisateur si « Continuer auto » est sur Non ; son accord explicite
//!     (`manual_approval`) applique alors réellement ;
//!   * ne passe jamais en `applied` si l'étape n'a pas pu être ajoutée au plan ;
//!   * laisse en attente un projet d'une autre niche que la niche active.
//! - Ne modifie jamais `niche_style` ni `niche_skill`, et ne valide jamais l'étape 16.
//! - Commentaires horodatés, `project_skill` et `software_gap` ne sont PAS créés ici : l'agent
//!   local les tire de `vision show`.

use super::contract::{AssembledVisionReport, FindingSeverity, MissionKind, MissionState};
use super::engine_gemini::{
    GeminiPartCallOutcome, GeminiPartCallRequest, call_gemini_free_for_part,
};
use super::niche_cache::upsert_cached_reference_report;
use super::policy::{VisionPolicy, resolve_effective_policy};
use super::quota::VisionQuotaState;
use super::rubric::build_mission_rubric;
use super::store::{VisionMissionRecord, VisionMissionStore};
use super::{VisionError, VisionResult, database_error, now_ms, serialization_error};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::Path;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunMissionApiOutcome {
    pub mission: VisionMissionRecord,
    pub engine_used: String,
    pub fallback_to_chat: bool,
    pub passes_received: usize,
    pub message: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyReportOutcome {
    pub mission_id: String,
    /// Vrai seulement si la mission est passée en `applied`.
    pub applied: bool,
    pub deferred_other_niche: bool,
    pub auto_continued: bool,
    pub grouped_fix_step_inserted: bool,
    pub p0_p1_count: usize,
    pub cached_references_updated: usize,
    pub notes: Vec<String>,
}

/// Appel d'une passe : l'API réelle, ou une doublure dans les tests.
pub type PassCaller<'a> =
    dyn FnMut(&GeminiPartCallRequest<'_>) -> VisionResult<GeminiPartCallOutcome> + 'a;

/// Le premier tour lit tout ce qui manque ; le second redemande seulement ce qui a été refusé.
const API_ROUNDS: usize = 2;
/// Au-delà, l'API est jugée indisponible : on n'use pas le quota gratuit pour rien.
const MAX_CONSECUTIVE_API_ERRORS: usize = 3;

/// Ces erreurs toucheraient aussi toutes les passes suivantes.
fn stops_the_run(code: &str) -> bool {
    matches!(
        code,
        "consent_required" | "api_key_missing" | "billing_blocked" | "quota_exhausted"
            | "network_error" | "http_error"
    )
}

/// Visionne une mission avec le Moteur 1 (`gemini_api_free`), vidéo par vidéo.
pub fn run_mission_with_api(
    store: &mut VisionMissionStore,
    mission_id: &str,
    output_dir: Option<&Path>,
) -> VisionResult<RunMissionApiOutcome> {
    run_mission_with_api_observed(store, mission_id, output_dir, &mut || {})
}

/// `on_progress` est appelé à chaque changement visible (réservation, tranche reçue).
pub fn run_mission_with_api_observed(
    store: &mut VisionMissionStore,
    mission_id: &str,
    output_dir: Option<&Path>,
    on_progress: &mut dyn FnMut(),
) -> VisionResult<RunMissionApiOutcome> {
    let mission = store
        .get_mission(mission_id)?
        .ok_or_else(|| VisionError::not_found(format!("Mission `{mission_id}` inconnue.")))?;
    let policy = policy_for(store, &mission)?;
    let mut quota = VisionQuotaState::load_default();
    let mut uploads = HashMap::new();
    let mut outcome = run_mission_passes(
        store,
        mission_id,
        output_dir,
        &mut |request| call_gemini_free_for_part(request, &policy, &mut quota, &mut uploads),
        on_progress,
    )?;
    if outcome.mission.state == MissionState::Accepted && outcome.passes_received > 0 {
        let applied = apply_accepted_report(store, mission_id, false)?;
        outcome.message = format!("{} {}", outcome.message, applied.notes.join(" "));
        outcome.mission = store.get_mission(mission_id)?.unwrap_or(outcome.mission);
    }
    Ok(outcome)
}

fn policy_for(store: &VisionMissionStore, mission: &VisionMissionRecord) -> VisionResult<VisionPolicy> {
    resolve_effective_policy(
        &store.database,
        Some(mission.project_id.as_str()).filter(|id| !id.is_empty()),
        Some(&mission.mission_id),
    )
}

pub fn run_mission_passes(
    store: &mut VisionMissionStore,
    mission_id: &str,
    output_dir: Option<&Path>,
    call: &mut PassCaller<'_>,
    on_progress: &mut dyn FnMut(),
) -> VisionResult<RunMissionApiOutcome> {
    let mission = store
        .get_mission(mission_id)?
        .ok_or_else(|| VisionError::not_found(format!("Mission `{mission_id}` inconnue.")))?;
    let idle = |mission: VisionMissionRecord, engine: &str, message: &str| RunMissionApiOutcome {
        mission,
        engine_used: engine.to_owned(),
        fallback_to_chat: false,
        passes_received: 0,
        message: message.to_owned(),
    };

    if mission.state == MissionState::NeedsMedia {
        return Ok(idle(
            mission,
            "none",
            "MP4 local requis avant exécution (ex. référence TikTok).",
        ));
    }
    if mission.state == MissionState::InChat {
        return Ok(idle(
            mission,
            "cloud_chat_drive_auto",
            "Mission réservée au Chat Cloud (verrou 24 h actif).",
        ));
    }
    if !store.reserve_for_api(mission_id, None)? {
        let current = store.get_mission(mission_id)?.unwrap_or(mission);
        return Ok(idle(
            current,
            "none",
            "Mission non réservable par l'API dans son état actuel.",
        ));
    }
    on_progress();

    let rubric = build_mission_rubric(
        &mission.mission_id,
        mission.mission_kind,
        &mission.videos,
        &mission.facts,
    );
    let mut received = 0_usize;
    let mut api_errors = 0_usize;
    let mut model_used = String::new();
    let mut problem: Option<String> = None;
    let mut feedback: HashMap<(String, String), String> = HashMap::new();

    'rounds: for _ in 0..API_ROUNDS {
        let passes = store.mission_progress(&mission)?.missing_passes();
        for pass in passes {
            let Some(video) = mission.videos.iter().find(|v| v.video_ref == pass.video_ref) else {
                continue;
            };
            if !store.renew_api_lease(mission_id)? {
                break 'rounds;
            }
            let key = (pass.video_ref.clone(), pass.part_key.clone());
            let answer = call(&GeminiPartCallRequest {
                mission_id: &mission.mission_id,
                video,
                part_key: &pass.part_key,
                part_kind: pass.part_kind,
                range_start_ms: pass.range_start_ms,
                range_end_ms: pass.range_end_ms,
                rubric: &rubric,
                model_override: None,
                feedback: feedback.get(&key).map(String::as_str),
            });
            let outcome = match answer {
                Ok(outcome) => outcome,
                Err(err) => {
                    problem = Some(format!("[{}] {}", err.code, err.message));
                    api_errors += 1;
                    if stops_the_run(err.code) || api_errors >= MAX_CONSECUTIVE_API_ERRORS {
                        break 'rounds;
                    }
                    continue;
                }
            };
            api_errors = 0;
            model_used = outcome.model_used;
            match store.ingest_report_part(&outcome.raw_json, output_dir) {
                Ok(ingested) => {
                    on_progress();
                    if ingested.part_status == "rejected" {
                        problem = Some(ingested.mission.last_error.clone());
                    } else {
                        received += 1;
                    }
                    if let Some(verdict) = ingested.validation.filter(|v| !v.issues.is_empty()) {
                        let text: Vec<String> =
                            verdict.issues.into_iter().map(|issue| issue.message).collect();
                        feedback.insert(key, text.join(" "));
                    }
                    if ingested.mission.state == MissionState::Accepted {
                        return Ok(RunMissionApiOutcome {
                            mission: ingested.mission,
                            engine_used: format!("gemini_api_free:{model_used}"),
                            fallback_to_chat: false,
                            passes_received: received,
                            message: format!(
                                "Rapport complet : {} vidéo(s), {received} tranche(s) reçue(s).",
                                mission.videos.len()
                            ),
                        });
                    }
                }
                Err(err) if err.code == "database_error" => return Err(err),
                Err(err) => {
                    feedback.insert(key, err.message.clone());
                    problem = Some(format!("[{}] {}", err.code, err.message));
                }
            }
        }
    }

    let progress = store.mission_progress(&mission)?;
    let reason = match problem {
        Some(text) => format!("{} Dernier problème : {text}", progress.summary_fr()),
        None => progress.summary_fr(),
    };
    let moved = store.move_to_ready_chat(mission_id, &reason)?;
    on_progress();
    let refreshed = store.get_mission(mission_id)?.unwrap_or(mission);
    Ok(RunMissionApiOutcome {
        mission: refreshed,
        engine_used: if model_used.is_empty() {
            "cloud_chat_drive_auto".to_owned()
        } else {
            format!("gemini_api_free:{model_used}")
        },
        fallback_to_chat: moved,
        passes_received: received,
        message: if moved {
            format!(
                "Basculée dans la File Cloud (« À copier »), {received} tranche(s) gardée(s). {reason}"
            )
        } else {
            // La mission a changé de main pendant la lecture (rapport arrivé par Drive, par ex.).
            progress.summary_fr()
        },
    })
}

/// Ajoute l'étape de retouches au plan du projet.
type StepInserter<'a> = dyn FnMut(&str, &Value) -> Result<(), String> + 'a;

/// Applique un rapport complet selon `vision_policy_v1`.
/// - `manual_approval = true` : l'utilisateur vient de demander l'application. Accepte aussi une
///   mission `waiting_human` et ne la remet pas en attente.
/// - `manual_approval = false` : suite automatique (guetteur, API, agent).
pub fn apply_accepted_report(
    store: &mut VisionMissionStore,
    mission_id: &str,
    manual_approval: bool,
) -> VisionResult<ApplyReportOutcome> {
    let active_channel = crate::workspace_hub::store::WorkspaceHubStore::open()
        .ok()
        .and_then(|hub| hub.bootstrap_summary().ok())
        .map(|summary| summary.active_channel.channel_id);
    apply_report_with(
        store,
        mission_id,
        manual_approval,
        active_channel.as_deref(),
        &mut |project_id, payload| {
            let mut planner = crate::active_planner::store::ActivePlannerStore::open()
                .map_err(|error| error.message)?;
            match planner.insert_step(project_id, Some(payload)) {
                Ok(_) => Ok(()),
                // L'étape de cette mission est déjà dans le plan : rien à refaire.
                Err(error) if error.code == "duplicate_step_key" => Ok(()),
                Err(error) => Err(error.message),
            }
        },
    )
}

pub(super) fn apply_report_with(
    store: &mut VisionMissionStore,
    mission_id: &str,
    manual_approval: bool,
    active_channel: Option<&str>,
    insert_step: &mut StepInserter<'_>,
) -> VisionResult<ApplyReportOutcome> {
    let mission = store
        .get_mission(mission_id)?
        .ok_or_else(|| VisionError::not_found(format!("Mission `{mission_id}` inconnue.")))?;
    let allowed = mission.state == MissionState::Accepted
        || (manual_approval && mission.state == MissionState::WaitingHuman);
    if !allowed {
        return Err(VisionError::conflict(match mission.state {
            MissionState::WaitingHuman => {
                "Cette mission attend l'accord de l'utilisateur : bouton « Appliquer », ou `vision apply <mission-id> --user-authorization \"<ses mots>\"`.".to_owned()
            }
            other => format!(
                "Seul un rapport complet peut être appliqué (état actuel : {}).",
                other.as_str()
            ),
        }));
    }
    let progress = store.mission_progress(&mission)?;
    if !progress.complete {
        return Err(VisionError::conflict(format!(
            "Rapport incomplet, rien n'a été appliqué. {}",
            progress.summary_fr()
        )));
    }

    let mut outcome = ApplyReportOutcome {
        mission_id: mission.mission_id.clone(),
        ..Default::default()
    };

    // 1. Mise en cache par niche des rapports de références (toujours sûr hors chaîne active).
    // 2. Collecte des P0/P1 sur nos vidéos.
    let mut fixes = Vec::new();
    for video in &mission.videos {
        let report = store.assemble_video_report(&mission, &video.video_ref)?;
        if video.is_our_video {
            collect_p0_p1(&report, &mut fixes);
            continue;
        }
        let json_str = serde_json::to_string(&report).map_err(serialization_error)?;
        upsert_cached_reference_report(
            &store.database,
            &mission.account_id,
            &mission.channel_id,
            &video.video_ref,
            video.creator_id.as_deref().unwrap_or(""),
            video.creator_title.as_deref().unwrap_or(&video.label),
            &json_str,
        )?;
        outcome.cached_references_updated += 1;
    }
    outcome.p0_p1_count = fixes.len();

    let policy = policy_for(store, &mission)?;
    if !manual_approval && !policy.auto_continue_after_report {
        set_state(store, &mission, MissionState::WaitingHuman)?;
        outcome.notes.push(
            "« Continuer auto » est sur Non : le rapport attend ton clic sur « Appliquer »."
                .to_owned(),
        );
        return Ok(outcome);
    }

    if !mission.project_id.is_empty() {
        if active_channel != Some(mission.channel_id.as_str()) {
            outcome.deferred_other_niche = true;
            outcome.notes.push(
                "Rapport gardé : ce projet appartient à une autre niche. Ouvre cette niche, puis clique sur « Appliquer »."
                    .to_owned(),
            );
            return Ok(outcome);
        }
        if !fixes.is_empty() {
            if !manual_approval && mission.retry_count >= policy.max_auto_fix_cycles {
                set_state(store, &mission, MissionState::WaitingHuman)?;
                outcome.notes.push(
                    "Rapport obtenu après plusieurs reprises : ton accord est nécessaire avant les retouches."
                        .to_owned(),
                );
                return Ok(outcome);
            }
            if let Err(reason) = insert_step(&mission.project_id, &fix_step_payload(&mission, fixes.len())) {
                set_state(store, &mission, MissionState::WaitingHuman)?;
                outcome.notes.push(format!(
                    "Rien n'a été appliqué : l'étape de retouches n'a pas pu être ajoutée au plan ({reason})."
                ));
                return Ok(outcome);
            }
            outcome.grouped_fix_step_inserted = true;
            outcome.notes.push(format!(
                "{} retouche(s) P0/P1 ajoutée(s) au plan en une seule étape.",
                fixes.len()
            ));
        } else if policy.cloud_replaces_step16 && mission.mission_kind == MissionKind::FinalAbAudit {
            outcome.notes.push(
                "Aucun P0/P1. L'étape 16 reste à valider dans le plan : la revue Cloud ne la clôt pas."
                    .to_owned(),
            );
        }
    }

    set_state(store, &mission, MissionState::Applied)?;
    outcome.applied = true;
    outcome.auto_continued = !manual_approval;
    if outcome.notes.is_empty() {
        outcome.notes.push("Rapport appliqué.".to_owned());
    }
    Ok(outcome)
}

fn set_state(
    store: &VisionMissionStore,
    mission: &VisionMissionRecord,
    state: MissionState,
) -> VisionResult<()> {
    store
        .database
        .connection
        .execute(
            "UPDATE vision_missions SET state = ?1, updated_at_ms = ?2 WHERE mission_id = ?3",
            rusqlite::params![state.as_str(), now_ms(), mission.mission_id],
        )
        .map_err(database_error)?;
    Ok(())
}

fn fix_step_payload(mission: &VisionMissionRecord, count: usize) -> Value {
    let show = format!("vision show {} --section corrections", mission.mission_id);
    json!({
        "stepKey": format!("vision_fix_{}", mission.mission_id.trim_start_matches("vm_")),
        "phase": "benchmark_audit",
        "title": format!("Retouches Vision ({count} P0/P1)"),
        "objective": format!(
            "Corriger les {count} point(s) P0/P1 du rapport Vision {} (lire via `{show}`).",
            mission.mission_id
        ),
        "requiresHumanGate": false,
        "allowedCommands": [show, "editing-studio timeline preview <request.json>"],
        "autoChecks": []
    })
}

fn collect_p0_p1(report: &AssembledVisionReport, out: &mut Vec<String>) {
    for corr in &report.corrections {
        if matches!(corr.severity, FindingSeverity::P0 | FindingSeverity::P1) {
            out.push(format!(
                "[{:?} {:.1}s-{:.1}s] {} -> {} ({})",
                corr.severity,
                corr.start_ms as f64 / 1_000.0,
                corr.end_ms as f64 / 1_000.0,
                corr.observation,
                corr.exact_change,
                corr.tool
            ));
        }
    }
}
