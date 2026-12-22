//! File d'attente multi-voix non bloquante, annulation réelle et reprise de lot.
//!
//! Politique 0 € : Gemini Free Tier exécute **une voix à la fois** avec 4 s de
//! pause entre deux voix ; Edge TTS utilise un pool borné de 2 threads (0 quota).

use super::pipeline::{self, VoiceSessionOptions};
use super::store::{
    VoiceBatchRecord, VoiceSessionChunk, VoiceSessionRecord, VoiceStudioStore, now_ms,
};
use super::{
    EDGE_BATCH_PACING_MS, EDGE_MAX_CONCURRENCY, GenerationPurpose, MAX_VOICES_PER_BATCH,
    VoiceError, VoiceErrorKind, VoiceGenerationPlan, VoiceMode, VoicePlanRequest, VoiceProvider,
    VoiceMasteringProfile, VoiceResult, clean_script_for_tts, compute_generation_fingerprint,
    dedup_non_empty, estimate_generation_plan, split_for_generation, validate_gemini_model,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

// ---------------------------------------------------------------------------
// Registre global de jetons d'annulation
// ---------------------------------------------------------------------------

static CANCEL_TOKENS: OnceLock<Mutex<HashMap<String, Arc<AtomicBool>>>> = OnceLock::new();

fn tokens() -> &'static Mutex<HashMap<String, Arc<AtomicBool>>> {
    CANCEL_TOKENS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Enregistre (ou réinitialise) un jeton d'annulation pour `id`.
pub fn register_cancel_token(id: &str) -> Arc<AtomicBool> {
    let token = Arc::new(AtomicBool::new(false));
    let mut guard = tokens()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.insert(id.to_owned(), Arc::clone(&token));
    token
}

/// Demande l'annulation. Retourne `false` si aucun jeton n'existe pour `id`.
pub fn request_cancel(id: &str) -> bool {
    let guard = tokens()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    match guard.get(id) {
        Some(token) => {
            token.store(true, Ordering::SeqCst);
            true
        }
        None => false,
    }
}

pub fn is_cancelled(id: &str) -> bool {
    let guard = tokens()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard
        .get(id)
        .is_some_and(|token| token.load(Ordering::SeqCst))
}

pub fn unregister_cancel_token(id: &str) {
    let mut guard = tokens()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.remove(id);
}

/// Sommeil interruptible par tranches de 200 ms. `true` dès qu'un `id` est annulé.
pub fn interruptible_sleep_ms(duration_ms: u64, ids: &[&str]) -> bool {
    let mut remaining = duration_ms;
    while remaining > 0 {
        if ids.iter().any(|id| is_cancelled(id)) {
            return true;
        }
        let slice = remaining.min(200);
        std::thread::sleep(std::time::Duration::from_millis(slice));
        remaining -= slice;
    }
    ids.iter().any(|id| is_cancelled(id))
}

// ---------------------------------------------------------------------------
// DTO de génération multi-voix
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceBatchGenerateRequest {
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub composition_id: Option<String>,
    pub provider: VoiceProvider,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub mode: Option<VoiceMode>,
    #[serde(default)]
    pub purpose: Option<GenerationPurpose>,
    pub voice_ids: Vec<String>,
    #[serde(default)]
    pub secondary_voice_id: Option<String>,
    pub text: String,
    #[serde(default)]
    pub style: Option<String>,
    #[serde(default)]
    pub edge_profile: Option<String>,
    #[serde(default)]
    pub edge_rate_percent: Option<i32>,
    #[serde(default)]
    pub clean_markdown: Option<bool>,
    #[serde(default)]
    pub chunk_target_chars: Option<usize>,
    #[serde(default)]
    pub pacing_ms: Option<u64>,
    #[serde(default)]
    pub trim_silences_ms: Option<u64>,
    #[serde(default)]
    pub normalize_lufs: Option<bool>,
    #[serde(default)]
    pub mastering_profile: Option<VoiceMasteringProfile>,
    #[serde(default)]
    pub skip_duplicates: Option<bool>,
    #[serde(default)]
    pub user_authorization: Option<String>,
}

/// Lot préparé : sessions en file, prises réutilisées et plan d'estimation.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreparedBatch {
    pub batch: VoiceBatchRecord,
    pub plan: VoiceGenerationPlan,
    pub queued_session_ids: Vec<String>,
    pub reused_sessions: Vec<VoiceSessionRecord>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchEvent {
    pub batch_id: String,
    pub session_id: String,
    pub status: String,
    pub completed: usize,
    pub total: usize,
    #[serde(default)]
    pub message: Option<String>,
}

// ---------------------------------------------------------------------------
// Préparation
// ---------------------------------------------------------------------------

fn batch_options(
    req: &VoiceBatchGenerateRequest,
    purpose: GenerationPurpose,
    plan: &VoiceGenerationPlan,
) -> VoiceSessionOptions {
    VoiceSessionOptions {
        mode: req.mode.unwrap_or_default(),
        secondary_voice_id: req.secondary_voice_id.clone(),
        edge_profile: req.edge_profile.clone(),
        edge_rate_percent: req.edge_rate_percent,
        pacing_ms: plan.pacing_ms,
        trim_silences_ms: req
            .trim_silences_ms
            .unwrap_or(if purpose == GenerationPurpose::FullNarration {
                400
            } else {
                0
            }),
        normalize_lufs: req
            .normalize_lufs
            .unwrap_or(purpose == GenerationPurpose::FullNarration),
        mastering_profile: req.mastering_profile.unwrap_or_default(),
    }
}

/// Prépare, estime et persiste un lot multi-voix (0 requête réseau ici).
pub fn prepare_batch_generation(req: &VoiceBatchGenerateRequest) -> VoiceResult<PreparedBatch> {
    let store = VoiceStudioStore::open()?;
    prepare_batch_generation_with_store(&store, req)
}

/// Variante testable/injectable : même flux, store fourni, 0 écriture disque.
pub(crate) fn prepare_batch_generation_with_store(
    store: &VoiceStudioStore,
    req: &VoiceBatchGenerateRequest,
) -> VoiceResult<PreparedBatch> {
    let voice_ids = dedup_non_empty(&req.voice_ids);
    if voice_ids.is_empty() {
        return Err(VoiceError::invalid("Au moins une voix est requise."));
    }
    if voice_ids.len() > MAX_VOICES_PER_BATCH {
        return Err(VoiceError::invalid("Maximum 10 voix par lot."));
    }
    let purpose = req.purpose.unwrap_or_default();
    let mode = req.mode.unwrap_or_default();
    let cleaned = if req.clean_markdown.unwrap_or(true) {
        clean_script_for_tts(&req.text, req.provider)
    } else {
        req.text.trim().to_owned()
    };
    if cleaned.is_empty() {
        return Err(VoiceError::invalid("Le texte à synthétiser est vide."));
    }

    let plan = estimate_generation_plan(&VoicePlanRequest {
        provider: req.provider,
        model: req.model.clone(),
        mode: req.mode,
        purpose: req.purpose,
        text: req.text.clone(),
        voice_ids: voice_ids.clone(),
        style: req.style.clone(),
        clean_markdown: req.clean_markdown,
        chunk_target_chars: req.chunk_target_chars,
        pacing_ms: req.pacing_ms,
    })?;
    if req.provider == VoiceProvider::Gemini {
        validate_gemini_model(req.model.as_deref())?;
    }

    let batch_id = format!("vb_{}", uuid::Uuid::new_v4().simple());
    register_cancel_token(&batch_id);

    let options = batch_options(req, purpose, &plan);
    let options_json = serde_json::to_string(&options).unwrap_or_else(|_| "{}".to_owned());
    let chunks_text = split_for_generation(
        &cleaned,
        req.provider,
        purpose,
        mode,
        req.chunk_target_chars,
    );

    let mut queued_session_ids: Vec<String> = Vec::new();
    let mut reused_sessions: Vec<VoiceSessionRecord> = Vec::new();
    let mut created_at = now_ms();

    for voice_id in &voice_ids {
        let fingerprint = compute_generation_fingerprint(
            req.provider,
            &plan.model,
            mode,
            voice_id,
            req.secondary_voice_id.as_deref(),
            req.style.as_deref(),
            &cleaned,
            req.edge_profile.as_deref(),
            req.edge_rate_percent,
            options.trim_silences_ms,
            options.normalize_lufs,
            options.mastering_profile,
        );
        if req.skip_duplicates == Some(true) {
            let existing = store.find_completed_by_fingerprint(&fingerprint)?;
            if let Some(found) = existing {
                reused_sessions.push(found);
                continue;
            }
        }

        let session_id = format!("vs_{}", uuid::Uuid::new_v4().simple());
        register_cancel_token(&session_id);

        let chunks: Vec<VoiceSessionChunk> = chunks_text
            .iter()
            .enumerate()
            .map(|(index, text)| VoiceSessionChunk {
                index,
                text: text.clone(),
                style: req.style.clone(),
                wav_path: None,
                status: "pending".to_owned(),
                error: None,
            })
            .collect();

        let session = VoiceSessionRecord {
            session_id: session_id.clone(),
            project_id: req.project_id.clone().unwrap_or_default(),
            composition_id: req.composition_id.clone().unwrap_or_default(),
            provider: req.provider.as_str().to_owned(),
            model: plan.model.clone(),
            voice_id: voice_id.clone(),
            style: req.style.clone(),
            status: "queued".to_owned(),
            total_chunks: chunks.len(),
            completed_chunks: 0,
            chunks_json: serde_json::to_string(&chunks).unwrap_or_else(|_| "[]".to_owned()),
            options_json: options_json.clone(),
            output_wav_path: None,
            duration_sec: None,
            measured_lufs: None,
            true_peak_db: None,
            last_error: None,
            created_at_ms: created_at,
            updated_at_ms: created_at,
            batch_id: Some(batch_id.clone()),
            purpose: purpose_str(purpose).to_owned(),
            pinned: false,
            inserted_count: 0,
            fingerprint: Some(fingerprint),
            display_label: Some(super::format_voice_display_label(
                mode,
                voice_id,
                req.secondary_voice_id.as_deref(),
            )),
            review_status: "inbox".to_owned(),
            review_note: String::new(),
        };
        created_at += 1;
        store.upsert_session(&session)?;
        queued_session_ids.push(session_id);
    }

    let total_items = queued_session_ids.len() + reused_sessions.len();
    let batch = VoiceBatchRecord {
        batch_id: batch_id.clone(),
        project_id: req.project_id.clone().unwrap_or_default(),
        composition_id: req.composition_id.clone().unwrap_or_default(),
        provider: req.provider.as_str().to_owned(),
        model: plan.model.clone(),
        purpose: purpose_str(purpose).to_owned(),
        status: if queued_session_ids.is_empty() {
            "completed".to_owned()
        } else {
            "running".to_owned()
        },
        total_items,
        completed_items: reused_sessions.len(),
        failed_items: 0,
        pacing_ms: plan.pacing_ms,
        concurrency: plan.concurrency,
        created_at_ms: created_at,
        updated_at_ms: created_at,
    };
    store.upsert_batch(&batch)?;

    Ok(PreparedBatch {
        batch,
        plan,
        queued_session_ids,
        reused_sessions,
    })
}

pub fn purpose_str(purpose: GenerationPurpose) -> &'static str {
    match purpose {
        GenerationPurpose::Audition => "audition",
        GenerationPurpose::FullNarration => "full_narration",
        GenerationPurpose::Segment => "segment",
    }
}

/// Repasse en file les prises en pause quota ou interrompues ; jamais les terminées.
pub fn prepare_resume_batch(batch_id: &str) -> VoiceResult<PreparedBatch> {
    let store = VoiceStudioStore::open()?;
    let mut batch = store.get_batch(batch_id)?.ok_or_else(|| {
        VoiceError::new(
            "batch_not_found",
            format!("Lot vocal introuvable : {batch_id}"),
            VoiceErrorKind::NotFound,
        )
    })?;
    register_cancel_token(&batch.batch_id);
    let sessions = store.list_sessions_by_batch(batch_id)?;
    let mut queued_session_ids = Vec::new();
    for mut session in sessions {
        if matches!(session.status.as_str(), "paused_quota" | "interrupted") {
            session.status = "queued".to_owned();
            session.last_error = None;
            session.updated_at_ms = now_ms();
            store.upsert_session(&session)?;
            register_cancel_token(&session.session_id);
            queued_session_ids.push(session.session_id);
        }
    }
    batch.status = if queued_session_ids.is_empty() {
        "completed".to_owned()
    } else {
        "running".to_owned()
    };
    batch.updated_at_ms = now_ms();
    store.upsert_batch(&batch)?;

    let plan = estimate_generation_plan(&VoicePlanRequest {
        provider: VoiceProvider::parse(&batch.provider)?,
        model: Some(batch.model.clone()),
        mode: Some(VoiceMode::Solo),
        purpose: Some(purpose_from_str(&batch.purpose)),
        text: String::new(),
        voice_ids: vec![String::new()],
        style: None,
        clean_markdown: Some(false),
        chunk_target_chars: None,
        pacing_ms: Some(batch.pacing_ms),
    })?;
    Ok(PreparedBatch {
        batch,
        plan,
        queued_session_ids,
        reused_sessions: Vec::new(),
    })
}

fn purpose_from_str(raw: &str) -> GenerationPurpose {
    match raw {
        "full_narration" => GenerationPurpose::FullNarration,
        "segment" => GenerationPurpose::Segment,
        _ => GenerationPurpose::Audition,
    }
}

// ---------------------------------------------------------------------------
// Exécution
// ---------------------------------------------------------------------------

fn update_batch_counts(store: &VoiceStudioStore, batch: &mut VoiceBatchRecord) {
    if let Ok(sessions) = store.list_sessions_by_batch(&batch.batch_id) {
        batch.total_items = sessions.len();
        batch.completed_items = sessions
            .iter()
            .filter(|session| session.status == "completed")
            .count();
        batch.failed_items = sessions
            .iter()
            .filter(|session| session.status == "failed")
            .count();
    }
    batch.updated_at_ms = now_ms();
    let _ = store.upsert_batch(batch);
}

fn finalize_batch_status(store: &VoiceStudioStore, batch: &mut VoiceBatchRecord) {
    update_batch_counts(store, batch);
    let sessions = store.list_sessions_by_batch(&batch.batch_id).unwrap_or_default();
    let paused = sessions
        .iter()
        .any(|session| session.status == "paused_quota" || session.status == "interrupted");
    let cancelled = sessions
        .iter()
        .any(|session| session.status == "cancelled");
    unregister_cancel_token(&batch.batch_id);
    batch.status = if paused {
        "paused_quota".to_owned()
    } else if cancelled && batch.completed_items == 0 {
        "cancelled".to_owned()
    } else if batch.failed_items > 0 && batch.completed_items > 0 {
        "partial".to_owned()
    } else if batch.failed_items > 0 {
        "failed".to_owned()
    } else {
        "completed".to_owned()
    };
    batch.updated_at_ms = now_ms();
    let _ = store.upsert_batch(batch);
}

fn set_sessions_status(
    store: &VoiceStudioStore,
    ids: &[String],
    status: &str,
    message: Option<&str>,
) {
    for id in ids {
        if let Ok(Some(mut session)) = store.get_session(id) {
            if session.status == "completed" {
                continue;
            }
            session.status = status.to_owned();
            session.last_error = message.map(str::to_owned);
            session.updated_at_ms = now_ms();
            let _ = store.upsert_session(&session);
        }
    }
}

/// Exécute un lot préparé. Gemini : séquentiel. Edge : pool borné à 2 threads.
pub fn run_prepared_batch<F>(batch_id: &str, on_event: F) -> VoiceResult<()>
where
    F: Fn(BatchEvent) + Send + Sync + 'static,
{
    let store = VoiceStudioStore::open()?;
    let mut batch = store.get_batch(batch_id)?.ok_or_else(|| {
        VoiceError::new(
            "batch_not_found",
            format!("Lot vocal introuvable : {batch_id}"),
            VoiceErrorKind::NotFound,
        )
    })?;
    let provider = VoiceProvider::parse(&batch.provider)?;
    let pending: Vec<String> = store
        .list_sessions_by_batch(batch_id)?
        .into_iter()
        .filter(|session| matches!(session.status.as_str(), "queued" | "paused_quota" | "interrupted"))
        .map(|session| session.session_id)
        .collect();

    if pending.is_empty() {
        finalize_batch_status(&store, &mut batch);
        on_event(BatchEvent {
            batch_id: batch.batch_id.clone(),
            session_id: String::new(),
            status: "completed".to_owned(),
            completed: batch.completed_items,
            total: batch.total_items,
            message: None,
        });
        return Ok(());
    }

    let lease = prepare_batch_lease(&batch);
    match provider {
        VoiceProvider::Gemini => {
            run_gemini_worker(&store, &mut batch, &pending, &on_event, &lease)
        }
        VoiceProvider::EdgeTts => {
            run_edge_worker(&store, &mut batch, &pending, Arc::new(on_event), &lease)
        }
    }
    drop(lease);
    Ok(())
}

type SharedBatchLease = Arc<Mutex<Option<crate::workspace_leases::scoped::ScopedZoneLease>>>;

/// Sous `cargo test`, aucun bail : la base du profil n'est jamais ouverte.
#[cfg(test)]
fn prepare_batch_lease(_batch: &VoiceBatchRecord) -> SharedBatchLease {
    Arc::new(Mutex::new(None))
}

/// Auto-bail `AudioVoiceQueue` partagé par les workers du lot.
#[cfg(not(test))]
fn prepare_batch_lease(batch: &VoiceBatchRecord) -> SharedBatchLease {
    if batch.project_id.trim().is_empty() {
        return Arc::new(Mutex::new(None));
    }
    {
        let request = crate::workspace_leases::LeaseAcquireRequest {
            account_id: None,
            project_id: batch.project_id.clone(),
            scope_kind: Some(crate::workspace_leases::LeaseScopeKind::AudioVoiceQueue),
            resource_id: Some(batch.project_id.clone()),
            owner_kind: Some(crate::workspace_leases::LeaseOwnerKind::BackgroundJob),
            owner_id: format!("voice_batch_{}", batch.batch_id),
            owner_label: "File Vocale".to_owned(),
            owner_pid: None,
            mode: None,
            task_summary: format!("Génération {} voix", batch.total_items),
            ttl_ms: None,
            progress_current: Some(0),
            progress_total: Some(u32::try_from(batch.total_items).unwrap_or(u32::MAX)),
        };
        let lease = crate::workspace_leases::scoped::ScopedZoneLease::acquire_best_effort(
            request, None, true,
        );
        Arc::new(Mutex::new(lease))
    }
}

/// Heartbeat borné (4 s) : retourne `true` si l'utilisateur veut reprendre la main.
fn lease_cancel_requested(shared: &SharedBatchLease, completed: usize, total: usize) -> bool {
    let Ok(mut guard) = shared.lock() else {
        return false;
    };
    let Some(lease) = guard.as_mut() else {
        return false;
    };
    lease.heartbeat_if_due(
        4_000,
        Some(u32::try_from(completed).unwrap_or(u32::MAX)),
        Some(u32::try_from(total).unwrap_or(u32::MAX)),
        None,
    )
}

fn run_gemini_worker<F>(
    store: &VoiceStudioStore,
    batch: &mut VoiceBatchRecord,
    pending: &[String],
    on_event: &F,
    lease: &SharedBatchLease,
) where
    F: Fn(BatchEvent) + Send + Sync,
{
    let batch_id = batch.batch_id.clone();
    for (index, session_id) in pending.iter().enumerate() {
        if lease_cancel_requested(lease, batch.completed_items, batch.total_items) {
            request_cancel(&batch_id);
        }
        if is_cancelled(&batch_id) {
            let next = pending[index..].to_vec();
            set_sessions_status(store, &next, "cancelled", Some("Lot annulé par l'utilisateur."));
            update_batch_counts(store, batch);
            break;
        }
        if is_cancelled(session_id) {
            set_sessions_status(
                store,
                std::slice::from_ref(session_id),
                "cancelled",
                Some("Prise annulée par l'utilisateur."),
            );
            unregister_cancel_token(session_id);
            update_batch_counts(store, batch);
            continue;
        }

        let session_progress = session_id.clone();
        let batch_progress = batch_id.clone();
        let result = pipeline::run_prepared_session(session_id, |completed, total, stage| {
            on_event(BatchEvent {
                batch_id: batch_progress.clone(),
                session_id: session_progress.clone(),
                status: stage.to_owned(),
                completed,
                total,
                message: None,
            });
        });
        unregister_cancel_token(session_id);

        update_batch_counts(store, batch);

        match result {
            Ok(_) => {}
            Err(error) => {
                if matches!(error.kind, VoiceErrorKind::Cancelled) && !is_cancelled(&batch_id) {
                    continue;
                }
                if matches!(error.kind, VoiceErrorKind::RateLimited { .. }) || is_cancelled(&batch_id)
                {
                    let mut next = pending[index + 1..].to_vec();
                    next.retain(|id| id != session_id);
                    let status = if is_cancelled(&batch_id) {
                        "cancelled"
                    } else {
                        "paused_quota"
                    };
                    set_sessions_status(store, &next, status, Some(&error.message));
                    break;
                }
            }
        }

        if index + 1 < pending.len()
            && interruptible_sleep_ms(batch.pacing_ms, &[&batch_id])
        {
            let next = pending[index + 1..].to_vec();
            set_sessions_status(store, &next, "cancelled", Some("Lot annulé par l'utilisateur."));
            break;
        }
    }
    finalize_batch_status(store, batch);
}

fn run_edge_worker<F>(
    store: &VoiceStudioStore,
    batch: &mut VoiceBatchRecord,
    pending: &[String],
    on_event: Arc<F>,
    lease: &SharedBatchLease,
) where
    F: Fn(BatchEvent) + Send + Sync + 'static,
{
    let ids = Arc::new(pending.to_vec());
    let cursor = Arc::new(AtomicUsize::new(0));
    let batch_id = batch.batch_id.clone();
    let total_items = batch.total_items;
    let workers = EDGE_MAX_CONCURRENCY.min(ids.len().max(1));
    let mut handles = Vec::new();

    for _ in 0..workers {
        let ids = Arc::clone(&ids);
        let cursor = Arc::clone(&cursor);
        let callback = Arc::clone(&on_event);
        let worker_lease = Arc::clone(lease);
        let worker_batch_id = batch_id.clone();
        handles.push(std::thread::spawn(move || {
            loop {
                let index = cursor.fetch_add(1, Ordering::SeqCst);
                if index >= ids.len() {
                    break;
                }
                let session_id = ids[index].clone();
                if is_cancelled(&worker_batch_id) || is_cancelled(&session_id) {
                    continue;
                }
                let _ = interruptible_sleep_ms(
                    EDGE_BATCH_PACING_MS,
                    &[&worker_batch_id, &session_id],
                );
                let progress_session = session_id.clone();
                let progress_batch = worker_batch_id.clone();
                let _ = pipeline::run_prepared_session(&session_id, |completed, total, stage| {
                    callback(BatchEvent {
                        batch_id: progress_batch.clone(),
                        session_id: progress_session.clone(),
                        status: stage.to_owned(),
                        completed,
                        total,
                        message: None,
                    });
                });
                unregister_cancel_token(&session_id);
                if lease_cancel_requested(&worker_lease, index + 1, total_items) {
                    request_cancel(&worker_batch_id);
                }
            }
        }));
    }
    for handle in handles {
        let _ = handle.join();
    }

    let cancelled_ids: Vec<String> = store
        .list_sessions_by_batch(&batch_id)
        .unwrap_or_default()
        .into_iter()
        .filter(|session| session.status == "queued")
        .map(|session| session.session_id)
        .collect();
    if !cancelled_ids.is_empty() {
        set_sessions_status(store, &cancelled_ids, "cancelled", Some("Lot annulé par l'utilisateur."));
    }
    finalize_batch_status(store, batch);
}

// ---------------------------------------------------------------------------
// Annulation
// ---------------------------------------------------------------------------

/// Annule une prise (`vs_*`) ou un lot complet (`vb_*`).
pub fn cancel_target(id: &str) -> bool {
    let trimmed = id.trim();
    if trimmed.is_empty() {
        return false;
    }
    let Ok(store) = VoiceStudioStore::open() else {
        return false;
    };

    if trimmed.starts_with("vb_") {
        if store.get_batch(trimmed).ok().flatten().is_none() {
            return false;
        }
        request_cancel(trimmed);
        let sessions = store.list_sessions_by_batch(trimmed).unwrap_or_default();
        let queued: Vec<String> = sessions
            .iter()
            .filter(|session| session.status == "queued")
            .map(|session| session.session_id.clone())
            .collect();
        for session in &sessions {
            request_cancel(&session.session_id);
        }
        set_sessions_status(&store, &queued, "cancelled", Some("Lot annulé par l'utilisateur."));
        if let Ok(Some(mut batch)) = store.get_batch(trimmed) {
            update_batch_counts(&store, &mut batch);
            batch.status = "cancelled".to_owned();
            batch.updated_at_ms = now_ms();
            let _ = store.upsert_batch(&batch);
        }
        return true;
    }

    if store.get_session(trimmed).ok().flatten().is_none() {
        return false;
    }
    request_cancel(trimmed);
    if let Ok(Some(mut session)) = store.get_session(trimmed)
        && matches!(session.status.as_str(), "queued" | "running")
    {
        session.status = "cancelled".to_owned();
        session.last_error = Some("Génération annulée par l'utilisateur.".to_owned());
        session.updated_at_ms = now_ms();
        let _ = store.upsert_session(&session);
    }
    true
}
