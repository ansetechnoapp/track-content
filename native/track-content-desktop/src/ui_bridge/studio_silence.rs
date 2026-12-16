//! Asynchronous silence analysis and ripple-cut jobs for UI v2.

use super::studio_data::mutate_composition;
use super::ws::EventHub;
use crate::editing_studio::{
    Composition, SilenceAnalysisParams, SilenceAnalysisReview, StudioStore, TimelineEdit,
    run_clip_silence_analysis, validate_clip_silence_analysis, verify_clip_silence_source,
};
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::thread;

const MAX_SILENCE_JOBS: usize = 32;

type RpcResult<T = Value> = Result<T, (&'static str, String)>;

#[derive(Clone)]
pub struct SilenceJobManager {
    jobs: Arc<Mutex<HashMap<String, Arc<SilenceJob>>>>,
    hub: Option<Arc<EventHub>>,
}

impl SilenceJobManager {
    pub fn latest_summary_for_project(&self, project_id: &str) -> Value {
        let jobs_guard = self
            .jobs
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut non_terminal: Option<Arc<SilenceJob>> = None;
        let mut fallback: Option<Arc<SilenceJob>> = None;
        for job in jobs_guard.values() {
            if job.project_id != project_id {
                continue;
            }
            let status = job
                .state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .status();
            if matches!(status, "analyzing" | "cancelling" | "ready" | "applying") {
                non_terminal = Some(job.clone());
                break;
            }
            fallback = Some(job.clone());
        }
        drop(jobs_guard);

        if let Some(job) = non_terminal.or(fallback) {
            let snap = self.snapshot(&job);
            let status = snap
                .get("status")
                .and_then(|v| v.as_str())
                .unwrap_or("idle");
            let raw_ranges = snap
                .get("ranges")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            let normalized_ranges: Vec<Value> = raw_ranges
                .iter()
                .enumerate()
                .map(|(idx, r)| {
                    let start_us = r
                        .get("startUs")
                        .or_else(|| r.get("start_us"))
                        .and_then(|v| v.as_i64())
                        .unwrap_or(0);
                    let end_us = r
                        .get("endUs")
                        .or_else(|| r.get("end_us"))
                        .and_then(|v| v.as_i64())
                        .unwrap_or(0);
                    let duration_us = r
                        .get("durationUs")
                        .or_else(|| r.get("duration_us"))
                        .and_then(|v| v.as_i64())
                        .unwrap_or_else(|| (end_us - start_us).max(0));
                    let included = r
                        .get("included")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(true);
                    json!({
                        "index": r.get("index").and_then(|v| v.as_u64()).unwrap_or(idx as u64),
                        "start_us": start_us,
                        "end_us": end_us,
                        "duration_us": duration_us,
                        "included": included,
                    })
                })
                .collect();
            let ranges_count = normalized_ranges.len();
            return json!({
                "running": matches!(status, "analyzing" | "applying"),
                "cancelling": status == "cancelling",
                "status": status,
                "job_id": snap.get("jobId").cloned().unwrap_or(Value::Null),
                "composition_id": snap.get("compositionId").cloned().unwrap_or(Value::Null),
                "linked_clip_id": snap.get("clipId").cloned().unwrap_or(Value::Null),
                "threshold_db": snap.get("thresholdDb").cloned().unwrap_or_else(|| json!(-36.0)),
                "minimum_silence_seconds": snap.get("minimumSilenceSeconds").cloned().unwrap_or_else(|| json!(0.6)),
                "edge_padding_seconds": snap.get("edgePaddingSeconds").cloned().unwrap_or_else(|| json!(0.12)),
                "result_current": status == "ready",
                "full_clip_removal_requires_confirmation": snap.get("fullClipRemovalRequiresConfirmation").cloned().unwrap_or(Value::Bool(false)),
                "selected_total_us": snap.get("selectedRemovedUs").cloned().unwrap_or_else(|| json!(0)),
                "ranges_count": ranges_count,
                "ranges": normalized_ranges,
                "blockers": snap.get("blockers").cloned().unwrap_or_else(|| json!([])),
                "error": snap.get("error").cloned().unwrap_or(Value::Null),
            });
        }

        json!({
            "running": false,
            "cancelling": false,
            "status": "idle",
            "job_id": null,
            "composition_id": null,
            "linked_clip_id": null,
            "threshold_db": -36.0,
            "minimum_silence_seconds": 0.6,
            "edge_padding_seconds": 0.12,
            "result_current": false,
            "full_clip_removal_requires_confirmation": false,
            "selected_total_us": 0,
            "ranges_count": 0,
            "ranges": [],
            "blockers": [],
            "error": null,
        })
    }
}

struct SilenceJob {
    id: String,
    project_id: String,
    composition: Composition,
    clip_id: String,
    params: SilenceAnalysisParams,
    cancellation: Arc<AtomicBool>,
    included_ranges: Mutex<BTreeSet<usize>>,
    state: Mutex<SilenceJobState>,
}

enum SilenceJobState {
    Running,
    Cancelling,
    Ready(SilenceAnalysisReview),
    Applying,
    Applied(Value),
    Cancelled,
    Failed(String),
}

impl SilenceJobState {
    fn status(&self) -> &'static str {
        match self {
            Self::Running => "analyzing",
            Self::Cancelling => "cancelling",
            Self::Ready(_) => "ready",
            Self::Applying => "applying",
            Self::Applied(_) => "applied",
            Self::Cancelled => "cancelled",
            Self::Failed(_) => "failed",
        }
    }

    fn terminal(&self) -> bool {
        matches!(self, Self::Applied(_) | Self::Cancelled | Self::Failed(_))
    }
}

impl SilenceJobManager {
    pub fn new(hub: Option<Arc<EventHub>>) -> Self {
        Self {
            jobs: Arc::new(Mutex::new(HashMap::new())),
            hub,
        }
    }

    pub fn analyze(&self, project_id: &str, params: &Value) -> RpcResult {
        let composition_id = required_string(params, "compositionId")?;
        let clip_id = required_string(params, "clipId")?;
        let analysis_params = parse_params(params)?;
        analysis_params
            .validate()
            .map_err(|message| ("invalid_silence_params", message))?;
        let composition = load_composition(project_id, &composition_id)?;
        validate_clip_silence_analysis(&composition, project_id, &clip_id, analysis_params)
            .map_err(|message| ("invalid_silence_target", message))?;

        let id = uuid::Uuid::new_v4().to_string();
        let job = Arc::new(SilenceJob {
            id: id.clone(),
            project_id: project_id.to_owned(),
            composition,
            clip_id,
            params: analysis_params,
            cancellation: Arc::new(AtomicBool::new(false)),
            included_ranges: Mutex::new(BTreeSet::new()),
            state: Mutex::new(SilenceJobState::Running),
        });
        self.insert_job(Arc::clone(&job))?;

        let manager = self.clone();
        let worker_job = Arc::clone(&job);
        if let Err(error) = thread::Builder::new()
            .name("ui-v2-silence-analysis".to_owned())
            .spawn(move || {
                let result = run_clip_silence_analysis(
                    &worker_job.composition,
                    &worker_job.project_id,
                    &worker_job.clip_id,
                    worker_job.params,
                    &worker_job.cancellation,
                );
                let mut state = worker_job
                    .state
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                if worker_job.cancellation.load(Ordering::Acquire) {
                    *state = SilenceJobState::Cancelled;
                } else {
                    match result {
                        Ok(review) => {
                            *worker_job
                                .included_ranges
                                .lock()
                                .unwrap_or_else(std::sync::PoisonError::into_inner) =
                                (0..review.ranges.len()).collect();
                            *state = SilenceJobState::Ready(review);
                        }
                        Err(error) => *state = SilenceJobState::Failed(error),
                    }
                }
                drop(state);
                manager.publish(&worker_job);
            })
        {
            self.remove_job(&id);
            return Err((
                "silence_worker_start_failed",
                format!("Impossible de lancer l’analyse des silences : {error}"),
            ));
        }
        self.publish(&job);
        Ok(self.snapshot(&job))
    }

    pub fn status(&self, project_id: &str, params: &Value) -> RpcResult {
        let job = self.find_job(project_id, params)?;
        if let Some(indices) = included_indices(params)? {
            let count = ready_range_count(&job)?;
            if indices.iter().any(|index| *index >= count) {
                return Err((
                    "invalid_silence_selection",
                    "Une plage sélectionnée n’existe plus dans cette analyse.".to_owned(),
                ));
            }
            *job.included_ranges
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = indices;
        }
        Ok(self.snapshot(&job))
    }

    pub fn cancel(&self, project_id: &str, params: &Value) -> RpcResult {
        let job = self.find_job(project_id, params)?;
        let mut state = job
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match state.status() {
            "analyzing" => {
                job.cancellation.store(true, Ordering::Release);
                *state = SilenceJobState::Cancelling;
            }
            "cancelling" | "cancelled" => {}
            _ => {
                return Err((
                    "silence_job_not_cancellable",
                    "Cette analyse ne peut plus être annulée.".to_owned(),
                ));
            }
        }
        drop(state);
        self.publish(&job);
        Ok(self.snapshot(&job))
    }

    pub fn apply(&self, project_id: &str, params: &Value) -> RpcResult {
        let job = self.find_job(project_id, params)?;
        let indices = included_indices(params)?.ok_or((
            "invalid_silence_selection",
            "La sélection des plages est manquante.".to_owned(),
        ))?;
        let review = match &*job
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
        {
            SilenceJobState::Ready(review) => review.clone(),
            _ => {
                return Err((
                    "silence_job_not_ready",
                    "L’analyse des silences n’est pas prête à être appliquée.".to_owned(),
                ));
            }
        };
        if indices.iter().any(|index| *index >= review.ranges.len()) {
            return Err((
                "invalid_silence_selection",
                "Une plage sélectionnée n’existe plus dans cette analyse.".to_owned(),
            ));
        }
        let ranges = ranges_for_indices(&review, &indices);
        let full_clip_confirmed = params
            .get("confirmFullClip")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let full_clip = validate_remove_ranges(&job.composition, &job.clip_id, &ranges)
            .map_err(|message| ("silence_apply_blocked", message))?;
        if full_clip && !full_clip_confirmed {
            return Err((
                "full_clip_confirmation_required",
                "Confirme le retrait complet du clip avant d’appliquer ces coupes.".to_owned(),
            ));
        }

        // Auto-bail `TimelineAll` : saute sous `cargo test`, déplacé dans le worker pour durer toute la mutation.
        #[cfg(not(test))]
        let apply_lease = Some(
            crate::workspace_leases::scoped::ScopedZoneLease::acquire(
                crate::workspace_leases::LeaseAcquireRequest {
                    account_id: None,
                    project_id: job.project_id.clone(),
                    scope_kind: Some(crate::workspace_leases::LeaseScopeKind::TimelineAll),
                    resource_id: Some(job.composition.composition_id.clone()),
                    owner_kind: Some(crate::workspace_leases::LeaseOwnerKind::BackgroundJob),
                    owner_id: format!("silence_{}", job.id),
                    owner_label: "Nettoyage silences".to_owned(),
                    owner_pid: None,
                    mode: None,
                    task_summary: "Suppression des silences".to_owned(),
                    ttl_ms: None,
                    progress_current: None,
                    progress_total: None,
                },
                self.hub.clone(),
                false,
            )
            .map_err(|error| ("resource_locked", error.message))?,
        );
        #[cfg(test)]
        let apply_lease: Option<crate::workspace_leases::scoped::ScopedZoneLease> = None;

        {
            let mut state = job
                .state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if !matches!(&*state, SilenceJobState::Ready(_)) {
                return Err((
                    "silence_job_not_ready",
                    "L’analyse des silences n’est plus disponible.".to_owned(),
                ));
            }
            *job.included_ranges
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = indices;
            *state = SilenceJobState::Applying;
        }
        self.publish(&job);

        let manager = self.clone();
        let worker_job = Arc::clone(&job);
        let worker_review = review.clone();
        if let Err(error) = thread::Builder::new()
            .name("ui-v2-silence-apply".to_owned())
            .spawn(move || {
                let _worker_lease = apply_lease;
                let result = apply_ranges(&worker_job, &ranges);
                let mut state = worker_job
                    .state
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                match result {
                    Ok(composition) => {
                        if let Some(hub) = manager.hub.as_ref() {
                            hub.broadcast(&super::protocol::PushEvent::new(
                                "studio.composition.updated",
                                json!({
                                    "projectId": worker_job.project_id,
                                    "composition": composition
                                }),
                            ));
                        }
                        *state = SilenceJobState::Applied(json!({ "composition": composition }));
                    }
                    Err(error) => {
                        *state = SilenceJobState::Ready(worker_review);
                        drop(state);
                        manager.publish_error(&worker_job, error);
                        return;
                    }
                }
                drop(state);
                manager.publish(&worker_job);
            })
        {
            let mut state = job
                .state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            *state = SilenceJobState::Ready(review);
            drop(state);
            let message = format!("Impossible de lancer l’application des coupes : {error}");
            self.publish_error(&job, message.clone());
            return Err(("silence_worker_start_failed", message));
        }
        Ok(self.snapshot(&job))
    }

    fn insert_job(&self, job: Arc<SilenceJob>) -> RpcResult {
        let mut jobs = self
            .jobs
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        jobs.retain(|_, candidate| {
            !candidate
                .state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .terminal()
        });
        if jobs.len() >= MAX_SILENCE_JOBS {
            return Err((
                "silence_job_limit",
                "Trop d’analyses de silences sont encore actives. Ferme ou annule une analyse existante."
                    .to_owned(),
            ));
        }
        jobs.insert(job.id.clone(), job);
        Ok(Value::Null)
    }

    fn remove_job(&self, id: &str) {
        self.jobs
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(id);
    }

    fn find_job(&self, project_id: &str, params: &Value) -> RpcResult<Arc<SilenceJob>> {
        let id = required_string(params, "jobId")?;
        let job = self
            .jobs
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&id)
            .cloned()
            .ok_or((
                "silence_job_not_found",
                "Cette analyse des silences n’existe plus.".to_owned(),
            ))?;
        if job.project_id != project_id {
            return Err((
                "silence_job_project_mismatch",
                "Cette analyse appartient à un autre projet.".to_owned(),
            ));
        }
        Ok(job)
    }

    fn snapshot(&self, job: &SilenceJob) -> Value {
        let state = job
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let included = job
            .included_ranges
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let review = match &*state {
            SilenceJobState::Ready(review) => Some(review),
            SilenceJobState::Applied(result) => {
                return json!({
                    "jobId": job.id,
                    "projectId": job.project_id,
                    "compositionId": job.composition.composition_id,
                    "clipId": job.clip_id,
                    "status": state.status(),
                    "composition": result.get("composition"),
                    "ranges": [],
                    "blockers": [],
                    "error": Value::Null
                });
            }
            _ => None,
        };
        let ranges = review
            .map(|review| {
                review
                    .ranges
                    .iter()
                    .enumerate()
                    .map(|(index, (start_us, end_us))| {
                        json!({
                            "startUs": start_us,
                            "endUs": end_us,
                            "included": included.contains(&index)
                        })
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let selected = review
            .map(|review| {
                ranges_for_indices(review, &included)
                    .iter()
                    .map(|(start, end)| end.saturating_sub(*start))
                    .fold(0_i64, i64::saturating_add)
            })
            .unwrap_or_default();
        let total = review
            .map(|review| review.total_removed_us)
            .unwrap_or_default();
        let blockers = review
            .map(|review| {
                let selected_ranges = ranges_for_indices(review, &included);
                removal_blockers(&job.composition, &job.clip_id, &selected_ranges)
            })
            .unwrap_or_default();
        let full_clip_requires_confirmation = review
            .map(|review| {
                let selected_ranges = ranges_for_indices(review, &included);
                selection_covers_entire_clip(&job.composition, &job.clip_id, &selected_ranges)
            })
            .unwrap_or(false);
        let error = match &*state {
            SilenceJobState::Failed(message) => json!(message),
            _ => Value::Null,
        };
        json!({
            "jobId": job.id,
            "projectId": job.project_id,
            "compositionId": job.composition.composition_id,
            "clipId": job.clip_id,
            "status": state.status(),
            "thresholdDb": job.params.threshold_db,
            "minimumSilenceSeconds": job.params.minimum_silence_seconds,
            "edgePaddingSeconds": job.params.edge_padding_seconds,
            "ranges": ranges,
            "totalRemovedUs": total,
            "selectedRemovedUs": selected,
            "blockers": blockers,
            "fullClipRemovalRequiresConfirmation": full_clip_requires_confirmation,
            "error": error
        })
    }

    fn publish(&self, job: &SilenceJob) {
        if let Some(hub) = self.hub.as_ref() {
            hub.broadcast(&super::protocol::PushEvent::new(
                "studio.silence.changed",
                self.snapshot(job),
            ));
        }
    }

    fn publish_error(&self, job: &SilenceJob, error: String) {
        if let Some(hub) = self.hub.as_ref() {
            let mut payload = self.snapshot(job);
            payload["error"] = json!(error);
            hub.broadcast(&super::protocol::PushEvent::new(
                "studio.silence.changed",
                payload,
            ));
        }
    }
}

fn required_string(params: &Value, key: &str) -> Result<String, (&'static str, String)> {
    params
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .ok_or((
            "missing_parameter",
            format!("Le paramètre « {key} » est obligatoire."),
        ))
}

fn parse_params(params: &Value) -> Result<SilenceAnalysisParams, (&'static str, String)> {
    let number = |key: &str, default: f64| {
        params
            .get(key)
            .map(Value::as_f64)
            .unwrap_or(Some(default))
            .ok_or((
                "invalid_silence_params",
                format!("Le paramètre « {key} » doit être un nombre."),
            ))
    };
    Ok(SilenceAnalysisParams {
        threshold_db: number("thresholdDb", -36.0)?,
        minimum_silence_seconds: number("minimumSilenceSeconds", 0.60)?,
        edge_padding_seconds: number("edgePaddingSeconds", 0.12)?,
    })
}

fn included_indices(params: &Value) -> Result<Option<BTreeSet<usize>>, (&'static str, String)> {
    let Some(value) = params.get("includedIndices") else {
        return Ok(None);
    };
    let Some(indices) = value.as_array() else {
        return Err((
            "invalid_silence_selection",
            "La sélection des plages doit être une liste d’indices.".to_owned(),
        ));
    };
    indices
        .iter()
        .map(|index| {
            index
                .as_u64()
                .and_then(|value| usize::try_from(value).ok())
                .ok_or((
                    "invalid_silence_selection",
                    "Chaque plage sélectionnée doit être un indice entier positif.".to_owned(),
                ))
        })
        .collect::<Result<BTreeSet<_>, _>>()
        .map(Some)
}

fn ready_range_count(job: &SilenceJob) -> Result<usize, (&'static str, String)> {
    match &*job
        .state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
    {
        SilenceJobState::Ready(review) => Ok(review.ranges.len()),
        _ => Err((
            "silence_job_not_ready",
            "Les plages de l’analyse ne sont pas encore disponibles.".to_owned(),
        )),
    }
}

fn load_composition(project_id: &str, composition_id: &str) -> RpcResult<Composition> {
    let store = StudioStore::open().map_err(|error| ("store_open_failed", error))?;
    store
        .list_compositions(project_id)
        .map_err(|error| ("compositions_load_failed", error))?
        .into_iter()
        .find(|composition| composition.composition_id == composition_id)
        .ok_or((
            "composition_not_found",
            "Composition introuvable.".to_owned(),
        ))
}

fn ranges_for_indices(
    review: &SilenceAnalysisReview,
    indices: &BTreeSet<usize>,
) -> Vec<(i64, i64)> {
    review
        .ranges
        .iter()
        .enumerate()
        .filter_map(|(index, range)| indices.contains(&index).then_some(*range))
        .collect()
}

fn selection_covers_entire_clip(
    composition: &Composition,
    clip_id: &str,
    ranges: &[(i64, i64)],
) -> bool {
    let Some((clip_start, clip_duration, _)) = composition.clip_timing_on_track(clip_id) else {
        return false;
    };
    let clip_end = clip_start.saturating_add(clip_duration);
    let mut covered_until = clip_start;
    for (start, end) in ranges {
        if *start > covered_until {
            return false;
        }
        covered_until = covered_until.max(*end);
        if covered_until >= clip_end {
            return true;
        }
    }
    false
}

fn removal_blockers(
    composition: &Composition,
    clip_id: &str,
    ranges: &[(i64, i64)],
) -> Vec<String> {
    if ranges.is_empty() {
        return Vec::new();
    }
    let mut candidate = composition.clone();
    candidate
        .apply_timeline_edit(&TimelineEdit::RemoveRanges {
            clip_id: clip_id.to_owned(),
            ranges: ranges.to_vec(),
        })
        .err()
        .into_iter()
        .collect()
}

fn validate_remove_ranges(
    composition: &Composition,
    clip_id: &str,
    ranges: &[(i64, i64)],
) -> Result<bool, String> {
    if ranges.is_empty() {
        return Err("Coche au moins une plage de silence à retirer.".to_owned());
    }
    let blockers = removal_blockers(composition, clip_id, ranges);
    if let Some(reason) = blockers.into_iter().next() {
        return Err(reason);
    }
    Ok(selection_covers_entire_clip(composition, clip_id, ranges))
}

fn apply_ranges(job: &SilenceJob, ranges: &[(i64, i64)]) -> Result<Value, String> {
    verify_clip_silence_source(
        &job.composition,
        &job.project_id,
        &job.clip_id,
        job.params,
        &job.cancellation,
    )?;
    let expected_revision = job.composition.revision;
    let mut response = mutate_composition(
        &job.project_id,
        &job.composition.composition_id,
        |composition| {
            if composition.revision != expected_revision {
                return Err(
                    "Le montage a changé depuis l’analyse. Relance l’analyse des pauses.".into(),
                );
            }
            validate_remove_ranges(composition, &job.clip_id, ranges)?;
            composition.apply_timeline_edit(&TimelineEdit::RemoveRanges {
                clip_id: job.clip_id.clone(),
                ranges: ranges.to_vec(),
            })?;
            Ok(())
        },
    )
    .map_err(|(_, message)| message)?;
    let composition = response
        .get_mut("composition")
        .ok_or("La mutation n’a pas retourné la composition enregistrée.")?
        .take();
    Ok(composition)
}

#[cfg(test)]
mod tests {
    use super::{removal_blockers, validate_remove_ranges};
    use crate::editing_studio::{
        Composition, CompositionAsset, CompositionAssetKind, CompositionSequence, VideoClip,
    };

    fn video_composition() -> Composition {
        let mut composition = Composition::blank("project", "Timeline");
        let track_id = composition.tracks[0].track_id.clone();
        composition.assets.push(CompositionAsset {
            asset_id: "asset".into(),
            kind: CompositionAssetKind::Video,
            name: "Source".into(),
            path: "source.mp4".into(),
            sha256: "a".repeat(64),
            duration_us: 5_000_000,
            width: 1920,
            height: 1080,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
            source_path: None,
        });
        composition.video_clips.push(VideoClip {
            clip_id: "clip".into(),
            asset_id: "asset".into(),
            track_id,
            start_us: 0,
            source_in_us: 0,
            duration_us: 5_000_000,
        });
        composition
    }

    #[test]
    fn reports_ripple_conflicts_from_locked_tracks_and_narrative_sequences() {
        let mut composition = video_composition();
        composition.tracks[0].locked = true;
        assert!(!removal_blockers(&composition, "clip", &[(1_000_000, 2_000_000)]).is_empty());

        composition.tracks[0].locked = false;
        composition.sequences.push(CompositionSequence {
            sequence_id: "sequence".into(),
            name: "Narration".into(),
            clip_ids: vec!["clip".into()],
        });
        assert!(!removal_blockers(&composition, "clip", &[(1_000_000, 2_000_000)]).is_empty());
    }

    #[test]
    fn validates_and_applies_multiple_remove_ranges_as_one_timeline_edit() {
        let mut composition = video_composition();
        let ranges = vec![(1_000_000, 2_000_000), (3_000_000, 4_000_000)];
        assert!(!validate_remove_ranges(&composition, "clip", &ranges).unwrap());
        composition
            .apply_timeline_edit(&crate::editing_studio::TimelineEdit::RemoveRanges {
                clip_id: "clip".into(),
                ranges,
            })
            .unwrap();
        assert_eq!(
            composition
                .video_clips
                .iter()
                .map(|clip| clip.duration_us)
                .sum::<i64>(),
            3_000_000
        );
    }

    #[test]
    fn latest_summary_for_project_reads_ready_job_camel_case_fields() {
        use super::*;
        let mgr = SilenceJobManager::new(None);
        let mut included = BTreeSet::new();
        included.insert(0usize);
        let params = SilenceAnalysisParams {
            threshold_db: -32.0,
            minimum_silence_seconds: 0.5,
            edge_padding_seconds: 0.1,
        };
        let review = SilenceAnalysisReview {
            ranges: vec![(1_000_000, 2_500_000)],
            total_removed_us: 1_500_000,
        };
        let comp = video_composition();
        let comp_id = comp.composition_id.clone();
        let job = Arc::new(SilenceJob {
            id: "job-123".to_owned(),
            project_id: "proj-1".to_owned(),
            composition: comp,
            clip_id: "clip-1".to_owned(),
            params,
            cancellation: Arc::new(AtomicBool::new(false)),
            included_ranges: Mutex::new(included),
            state: Mutex::new(SilenceJobState::Ready(review)),
        });
        mgr.jobs.lock().unwrap().insert("job-123".to_owned(), job);

        let summary = mgr.latest_summary_for_project("proj-1");
        assert_eq!(summary["status"], "ready");
        assert_eq!(summary["job_id"], "job-123");
        assert_eq!(summary["composition_id"], comp_id);
        assert_eq!(summary["linked_clip_id"], "clip-1");
        assert_eq!(summary["threshold_db"], -32.0);
        assert_eq!(summary["result_current"], true);
        assert_eq!(summary["ranges_count"], 1);
        assert_eq!(summary["selected_total_us"], 1_500_000);
        assert_eq!(summary["ranges"][0]["start_us"], 1_000_000);
        assert_eq!(summary["ranges"][0]["end_us"], 2_500_000);
    }
}
