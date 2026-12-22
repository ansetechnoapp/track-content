//! Synchronisation Gouvernance <-> Voice Studio.
//!
//! Dépendance à sens unique (`voice_studio` -> `autopilot`) et écritures directes
//! dans les stores : aucune des deux directions ne rappelle l'autre.

use super::store::{VoiceSessionRecord, VoiceStudioStore};
use crate::autopilot::{
    HumanDecisionCard,
    store::{AutopilotStore, DecisionResolution},
};
use serde_json::{Value, json};

pub const SESSIONS_CHANGED_EVENT: &str = "studio.audio.voice.sessions.changed";
const APPROVED_NOTE: &str = "Validé depuis Audio → Voix";
const REJECTED_NOTE: &str = "Rejeté depuis Audio → Voix";

pub fn session_event_payload(session: &VoiceSessionRecord) -> Value {
    json!({ "sessionId": session.session_id, "reviewStatus": session.review_status })
}

/// Statut de curation à appliquer et prises visées par une décision résolue.
/// Les options non choisies d'un `choice` ne sont jamais touchées.
fn voice_targets(resolution: &DecisionResolution) -> (&'static str, Vec<&str>) {
    let decision = &resolution.decision;
    match decision.kind.as_str() {
        "choice" => (
            "approved",
            decision
                .options
                .iter()
                .find(|option| option.id == decision.selected_option_id)
                .and_then(|option| option.voice_session_id.as_deref())
                .into_iter()
                .collect(),
        ),
        "review_segment" | "unlock_gate" => (
            if resolution.resolved_outcome == "rejected" {
                "rejected"
            } else {
                "approved"
            },
            decision.audio_session_ids.iter().map(String::as_str).collect(),
        ),
        _ => ("approved", Vec::new()),
    }
}

/// Gouvernance -> Voice Studio. Best-effort : la décision reste résolue même si
/// une prise a disparu. Une prise d'un autre projet est ignorée.
pub fn apply_decision_to_voice(
    store: &VoiceStudioStore,
    resolution: &DecisionResolution,
) -> Vec<VoiceSessionRecord> {
    let (status, session_ids) = voice_targets(resolution);
    let decision = &resolution.decision;
    let note = Some(decision.response_text.as_str()).filter(|note| !note.is_empty());
    session_ids
        .into_iter()
        .filter(|id| {
            matches!(store.get_session(id), Ok(Some(session))
                if session.project_id.is_empty() || session.project_id == decision.project_id)
        })
        .filter_map(|id| store.set_session_review(id, status, note).ok())
        .collect()
}

pub fn sync_decision_to_voice(resolution: &DecisionResolution) -> Vec<VoiceSessionRecord> {
    if voice_targets(resolution).1.is_empty() {
        return Vec::new();
    }
    VoiceStudioStore::open()
        .map(|store| apply_decision_to_voice(&store, resolution))
        .unwrap_or_default()
}

fn linked_session_ids(card: &HumanDecisionCard) -> impl Iterator<Item = &str> {
    card.options
        .iter()
        .filter_map(|option| option.voice_session_id.as_deref())
        .chain(card.audio_session_ids.iter().map(String::as_str))
}

/// Corps de résolution d'une décision en attente après une curation, ou `None`
/// si la curation ne doit pas la fermer.
fn resolve_payload(
    card: &HumanDecisionCard,
    session_id: &str,
    status: &str,
    note: Option<&str>,
) -> Option<Value> {
    if !linked_session_ids(card).any(|id| id == session_id) {
        return None;
    }
    let note = note.map(str::trim).filter(|note| !note.is_empty());
    match (status, card.kind.as_str()) {
        ("approved", "choice") => {
            let option = card
                .options
                .iter()
                .find(|option| option.voice_session_id.as_deref() == Some(session_id))?;
            Some(json!({
                "selectedOptionId": option.id,
                "outcome": "approved",
                "responseText": note.unwrap_or(APPROVED_NOTE),
            }))
        }
        ("approved", "review_segment" | "unlock_gate") => Some(json!({
            "outcome": "approved",
            "responseText": note.unwrap_or(APPROVED_NOTE),
        })),
        ("rejected", "review_segment")
            if linked_session_ids(card).all(|id| id == session_id) =>
        {
            Some(json!({
                "outcome": "rejected",
                "responseText": note.unwrap_or(REJECTED_NOTE),
            }))
        }
        _ => None,
    }
}

/// Voice Studio -> Gouvernance. Retourne le nombre de décisions fermées ;
/// `shortlist` et `inbox` n'en ferment aucune.
pub fn apply_review_to_decisions(
    store: &mut AutopilotStore,
    session: &VoiceSessionRecord,
    note: Option<&str>,
) -> usize {
    let status = session.review_status.as_str();
    if !matches!(status, "approved" | "rejected") || session.project_id.is_empty() {
        return 0;
    }
    let Ok(pending) = store.list_decisions(Some(&session.project_id), Some("pending")) else {
        return 0;
    };
    pending
        .iter()
        .filter_map(|card| {
            let payload = resolve_payload(card, &session.session_id, status, note)?;
            store.resolve_decision(&card.decision_id, &payload).ok()
        })
        .count()
}

/// Variante sur le profil réel : retourne le résumé `autopilot.updated` à émettre
/// quand au moins une décision a été fermée.
pub fn sync_review_to_decisions(session: &VoiceSessionRecord, note: Option<&str>) -> Option<Value> {
    if !matches!(session.review_status.as_str(), "approved" | "rejected") {
        return None;
    }
    let mut store = AutopilotStore::open().ok()?;
    if apply_review_to_decisions(&mut store, session, note) == 0 {
        return None;
    }
    serde_json::to_value(store.status(None).ok()?).ok()
}
