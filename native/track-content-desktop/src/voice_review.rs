use reqwest::blocking::Client;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::io::Read;
use std::path::PathBuf;
use std::time::Duration;
use url::Url;

const ARTIFACTS_URL: &str = "http://127.0.0.1:8788/api/tools/artifacts";
const MAX_AUDIO_BYTES: usize = 48 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewStatus {
    Pending,
    Approved,
    Rejected,
    Inconsistent,
}

impl ReviewStatus {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Pending => "En attente de votre choix",
            Self::Approved => "Validé · décision partagée",
            Self::Rejected => "Écarté · décision partagée",
            Self::Inconsistent => "État incohérent · action bloquée",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReviewArtifact {
    pub artifact_id: String,
    pub name: String,
    pub audio_url: Option<String>,
    pub duration_seconds: Option<f64>,
    pub timing_warning: Option<String>,
    pub audio_sha256: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReviewChoice {
    pub group_id: String,
    pub choice_id: String,
    pub action: String,
    pub title: String,
    pub status: ReviewStatus,
    pub artifacts: Vec<ReviewArtifact>,
    pub requested_at: String,
    pub decided_at: Option<String>,
}

fn app_port() -> Result<u16, String> {
    match std::env::var("TRACK_APP_PORT") {
        Ok(value) => value
            .parse::<u16>()
            .ok()
            .filter(|port| *port > 0)
            .ok_or_else(|| "TRACK_APP_PORT doit contenir un port local valide.".to_owned()),
        Err(_) => Ok(3100),
    }
}

fn client() -> Result<Client, String> {
    Client::builder()
        .connect_timeout(Duration::from_secs(2))
        .timeout(Duration::from_secs(8))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|error| format!("Client de revue vocale indisponible : {error}"))
}

fn desktop_owner(client: &Client) -> Result<String, String> {
    let port = app_port()?;
    let response = client
        .get(format!("http://127.0.0.1:{port}/api/desktop/session"))
        .send()
        .map_err(|error| format!("Session Desktop locale indisponible : {error}"))?;
    if !response.status().is_success() {
        return Err(format!(
            "La session Desktop a répondu HTTP {}.",
            response.status()
        ));
    }
    let session: Value = response
        .json()
        .map_err(|error| format!("Réponse de session Desktop illisible : {error}"))?;
    if session.get("service_id").and_then(Value::as_str) != Some("track-content-web-dev")
        || session.get("environment").and_then(Value::as_str) != Some("development")
        || session.pointer("/persistence/kind").and_then(Value::as_str) != Some("cloudflare-d1")
        || session.pointer("/persistence/mode").and_then(Value::as_str) != Some("local-development")
        || session
            .pointer("/persistence/ready")
            .and_then(Value::as_bool)
            != Some(true)
    {
        return Err("La session Desktop n’a pas confirmé le service local attendu.".to_owned());
    }
    session
        .get("owner_key")
        .and_then(Value::as_str)
        .filter(|owner| !owner.trim().is_empty())
        .map(str::to_owned)
        .ok_or_else(|| "La session Desktop n’a pas confirmé son propriétaire.".to_owned())
}

fn artifact_headers(owner: &str) -> Result<reqwest::header::HeaderMap, String> {
    let mut headers = reqwest::header::HeaderMap::new();
    headers.insert(
        "X-Track-Internal",
        reqwest::header::HeaderValue::from_static("tools-v1"),
    );
    let value = reqwest::header::HeaderValue::from_str(owner)
        .map_err(|error| format!("Propriétaire de session invalide : {error}"))?;
    headers.insert("X-Track-Owner", value);
    Ok(headers)
}

fn fetch_artifacts(client: &Client, project_id: &str, owner: &str) -> Result<Vec<Value>, String> {
    let response = client
        .get(ARTIFACTS_URL)
        .query(&[("projectId", project_id)])
        .headers(artifact_headers(owner)?)
        .send()
        .map_err(|error| format!("Registre partagé des résultats indisponible : {error}"))?;
    if !response.status().is_success() {
        return Err(format!(
            "Le registre partagé a répondu HTTP {}.",
            response.status()
        ));
    }
    let payload: Value = response
        .json()
        .map_err(|error| format!("Réponse du registre partagé illisible : {error}"))?;
    payload
        .get("artifacts")
        .and_then(Value::as_array)
        .cloned()
        .ok_or_else(|| "Le registre partagé n’a pas renvoyé la liste des résultats.".to_owned())
}

fn item_group_and_choice(artifact: &Value) -> Option<(String, String, String)> {
    let action = artifact.pointer("/metadata/action")?.as_str()?;
    if !matches!(action, "voice-audition" | "voice-narration") {
        return None;
    }
    let group_id = artifact
        .pointer("/metadata/reviewGroupId")
        .and_then(Value::as_str)
        .or_else(|| artifact.pointer("/review/groupId").and_then(Value::as_str))?;
    let choice_id = artifact
        .pointer("/metadata/reviewChoiceId")
        .and_then(Value::as_str)
        .or_else(|| artifact.pointer("/review/choiceId").and_then(Value::as_str))?;
    Some((action.to_owned(), group_id.to_owned(), choice_id.to_owned()))
}

fn artifact_ids(choice: &ReviewChoice) -> Vec<String> {
    let mut ids = choice
        .artifacts
        .iter()
        .map(|artifact| artifact.artifact_id.clone())
        .collect::<Vec<_>>();
    ids.sort();
    ids
}

pub fn resolve_choices(artifacts: &[Value]) -> Vec<ReviewChoice> {
    let mut items: BTreeMap<(String, String, String), Vec<&Value>> = BTreeMap::new();
    let mut decisions: HashMap<String, Vec<&Value>> = HashMap::new();
    for artifact in artifacts {
        if artifact.pointer("/metadata/action").and_then(Value::as_str)
            == Some("voice-review-decision")
        {
            if let Some(group_id) = artifact
                .pointer("/metadata/reviewGroupId")
                .and_then(Value::as_str)
            {
                decisions
                    .entry(group_id.to_owned())
                    .or_default()
                    .push(artifact);
            }
            continue;
        }
        if let Some((action, group_id, choice_id)) = item_group_and_choice(artifact) {
            items
                .entry((action, group_id, choice_id))
                .or_default()
                .push(artifact);
        }
    }
    for group_decisions in decisions.values_mut() {
        group_decisions.sort_by(|left, right| timestamp(right).cmp(timestamp(left)));
    }

    let mut result = Vec::new();
    for ((action, group_id, choice_id), grouped_items) in items {
        let mut review_artifacts = grouped_items
            .iter()
            .filter_map(|artifact| {
                let artifact_id = artifact.get("artifactId")?.as_str()?.to_owned();
                let data = artifact.get("data");
                let metadata = artifact.get("metadata");
                Some(ReviewArtifact {
                    artifact_id,
                    name: artifact
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or("Résultat vocal")
                        .to_owned(),
                    audio_url: data
                        .and_then(|value| value.get("audioUrl"))
                        .and_then(Value::as_str)
                        .or_else(|| data.and_then(Value::as_str))
                        .map(str::to_owned),
                    duration_seconds: metadata
                        .and_then(|value| value.get("durationSeconds"))
                        .and_then(Value::as_f64),
                    timing_warning: data
                        .and_then(|value| value.get("wordTimingWarning"))
                        .and_then(Value::as_str)
                        .or_else(|| {
                            metadata
                                .and_then(|value| value.get("wordTimingWarning"))
                                .and_then(Value::as_str)
                        })
                        .map(str::to_owned),
                    audio_sha256: metadata
                        .and_then(|value| value.get("audioSha256"))
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                })
            })
            .collect::<Vec<_>>();
        review_artifacts.sort_by(|left, right| left.artifact_id.cmp(&right.artifact_id));
        if review_artifacts.is_empty() {
            continue;
        }
        let group_decisions = decisions.get(&group_id).cloned().unwrap_or_default();
        let newest_group_decision = group_decisions.first().copied();
        let newest_choice_decision = group_decisions.iter().copied().find(|decision| {
            decision
                .pointer("/metadata/reviewChoiceId")
                .and_then(Value::as_str)
                == Some(choice_id.as_str())
        });
        let expected_ids = {
            let mut ids = review_artifacts
                .iter()
                .map(|artifact| artifact.artifact_id.clone())
                .collect::<Vec<_>>();
            ids.sort();
            ids
        };
        let decision_matches = |decision: &Value| {
            let mut ids = decision
                .pointer("/data/artifactIds")
                .and_then(Value::as_array)
                .map(|values| {
                    values
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            ids.sort();
            ids == expected_ids
        };

        let mut status = ReviewStatus::Pending;
        let mut decided_at = None;
        if let Some(decision) = newest_group_decision
            && decision
                .pointer("/metadata/decision")
                .and_then(Value::as_str)
                == Some("approved")
        {
            let approved_choice = decision
                .pointer("/metadata/reviewChoiceId")
                .and_then(Value::as_str);
            if approved_choice == Some(choice_id.as_str()) && decision_matches(decision) {
                status = ReviewStatus::Approved;
            } else if approved_choice == Some(choice_id.as_str()) {
                status = ReviewStatus::Inconsistent;
            } else {
                status = ReviewStatus::Rejected;
            }
            decided_at = Some(timestamp(decision).to_owned());
        } else if let Some(decision) = newest_choice_decision
            && decision
                .pointer("/metadata/decision")
                .and_then(Value::as_str)
                == Some("rejected")
        {
            status = if decision_matches(decision) {
                ReviewStatus::Rejected
            } else {
                ReviewStatus::Inconsistent
            };
            decided_at = Some(timestamp(decision).to_owned());
        }
        let first = grouped_items.first().copied().unwrap();
        let title = first
            .pointer("/metadata/sampleLabel")
            .and_then(Value::as_str)
            .or_else(|| first.get("name").and_then(Value::as_str))
            .unwrap_or("Résultat vocal")
            .to_owned();
        let requested_at = grouped_items
            .iter()
            .map(|artifact| timestamp(artifact))
            .min()
            .unwrap_or_default()
            .to_owned();
        result.push(ReviewChoice {
            group_id,
            choice_id,
            action,
            title,
            status,
            artifacts: review_artifacts,
            requested_at,
            decided_at,
        });
    }
    result.sort_by(|left, right| {
        let left_pending = left.status == ReviewStatus::Pending;
        let right_pending = right.status == ReviewStatus::Pending;
        right_pending
            .cmp(&left_pending)
            .then_with(|| right.requested_at.cmp(&left.requested_at))
    });
    result
}

fn timestamp(artifact: &Value) -> &str {
    artifact
        .get("createdAt")
        .and_then(Value::as_str)
        .or_else(|| artifact.get("updatedAt").and_then(Value::as_str))
        .unwrap_or("")
}

pub fn load(project_id: &str) -> Result<Vec<ReviewChoice>, String> {
    let client = client()?;
    let owner = desktop_owner(&client)?;
    let artifacts = fetch_artifacts(&client, project_id, &owner)?;
    Ok(resolve_choices(&artifacts))
}

pub fn submit_decision(
    project_id: &str,
    target: &ReviewChoice,
    decision: &str,
) -> Result<(), String> {
    if !matches!(decision, "approved" | "rejected") {
        return Err("Décision vocale inconnue.".to_owned());
    }
    let client = client()?;
    let owner = desktop_owner(&client)?;
    let artifacts = fetch_artifacts(&client, project_id, &owner)?;
    let choices = resolve_choices(&artifacts);
    let current = choices
        .iter()
        .find(|choice| choice.group_id == target.group_id && choice.choice_id == target.choice_id)
        .ok_or_else(|| "Cette demande n’existe plus dans le registre partagé.".to_owned())?;
    if current.status != ReviewStatus::Pending || artifact_ids(current) != artifact_ids(target) {
        return Err(
            "La demande a changé depuis son affichage. Actualisez avant de valider.".to_owned(),
        );
    }
    let ids = artifact_ids(current);
    let first_name = current
        .artifacts
        .first()
        .map(|artifact| artifact.name.as_str())
        .unwrap_or("Résultat vocal");
    let artifact_id = format!("voice-review-{}", uuid::Uuid::new_v4());
    let body = json!({
        "artifactId": artifact_id,
        "toolId": "voice",
        "kind": "json",
        "name": format!("Décision de validation · {first_name}"),
        "mimeType": "application/json",
        "data": {
            "schema_version": 1,
            "reviewGroupId": current.group_id,
            "reviewChoiceId": current.choice_id,
            "decision": decision,
            "artifactIds": ids,
        },
        "metadata": {
            "action": "voice-review-decision",
            "reviewGroupId": current.group_id,
            "reviewChoiceId": current.choice_id,
            "decision": decision,
        },
    });
    let response = client
        .post(ARTIFACTS_URL)
        .query(&[("projectId", project_id)])
        .headers(artifact_headers(&owner)?)
        .json(&body)
        .send()
        .map_err(|error| format!("Impossible d’enregistrer la décision partagée : {error}"))?;
    if !response.status().is_success() {
        let status = response.status();
        let message = response
            .json::<Value>()
            .ok()
            .and_then(|payload| {
                payload
                    .get("error")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            })
            .unwrap_or_else(|| format!("HTTP {status}"));
        return Err(format!(
            "Le registre partagé a refusé la décision : {message}"
        ));
    }
    Ok(())
}

pub fn download_audio(project_id: &str, artifact: &ReviewArtifact) -> Result<PathBuf, String> {
    let audio_url = artifact
        .audio_url
        .as_deref()
        .ok_or_else(|| "Ce résultat ne contient pas de lien audio.".to_owned())?;
    let safe_local_path = audio_url.strip_prefix('/').is_some_and(|path| {
        let segments = path.split('/').collect::<Vec<_>>();
        segments.len() >= 4
            && segments.first() == Some(&"production")
            && segments.iter().all(|segment| {
                !segment.is_empty()
                    && *segment != "."
                    && *segment != ".."
                    && segment.bytes().all(|byte| {
                        byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-')
                    })
            })
    });
    if !safe_local_path {
        return Err("Le lien audio ne pointe pas vers les sorties locales du projet.".to_owned());
    }
    let project_id = project_id.to_owned();
    let client = client()?;
    let port = app_port()?;
    let owner = desktop_owner(&client)?;
    let artifacts = fetch_artifacts(&client, &project_id, &owner)?;
    let exists = artifacts.iter().any(|candidate| {
        candidate.get("artifactId").and_then(Value::as_str) == Some(artifact.artifact_id.as_str())
            && item_group_and_choice(candidate).is_some()
    });
    if !exists {
        return Err("L’audio ne correspond plus à un résultat vocal du projet actif.".to_owned());
    }
    let url = Url::parse(&format!("http://127.0.0.1:{port}{audio_url}"))
        .map_err(|error| format!("Lien audio local invalide : {error}"))?;
    let response = client
        .get(url)
        .send()
        .map_err(|error| format!("Audio local indisponible : {error}"))?;
    if !response.status().is_success() {
        return Err(format!(
            "Le serveur audio a répondu HTTP {}.",
            response.status()
        ));
    }
    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");
    if !content_type.starts_with("audio/") && content_type != "application/octet-stream" {
        return Err("Le lien local n’a pas renvoyé un fichier audio.".to_owned());
    }
    if response
        .content_length()
        .is_some_and(|length| length as usize > MAX_AUDIO_BYTES)
    {
        return Err("L’audio dépasse la limite de 48 Mio.".to_owned());
    }
    let mut bytes = Vec::new();
    response
        .take((MAX_AUDIO_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Téléchargement de l’audio incomplet : {error}"))?;
    if bytes.is_empty() || bytes.len() > MAX_AUDIO_BYTES {
        return Err("L’audio téléchargé est vide ou dépasse 48 Mio.".to_owned());
    }
    let actual_sha256 = format!("{:x}", Sha256::digest(&bytes));
    if artifact
        .audio_sha256
        .as_deref()
        .is_some_and(|expected| !expected.eq_ignore_ascii_case(&actual_sha256))
    {
        return Err("L’empreinte de l’audio ne correspond plus à l’artefact partagé.".to_owned());
    }
    let cache = std::env::temp_dir()
        .join("TrackContentDesktop")
        .join("VoiceReview");
    std::fs::create_dir_all(&cache)
        .map_err(|error| format!("Cache temporaire audio indisponible : {error}"))?;
    let safe_artifact_id = artifact
        .artifact_id
        .chars()
        .filter(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_'))
        .take(120)
        .collect::<String>();
    if safe_artifact_id.is_empty() {
        return Err("Identifiant de résultat audio invalide.".to_owned());
    }
    let path = cache.join(format!("{safe_artifact_id}-{}.mp3", uuid::Uuid::new_v4()));
    std::fs::write(&path, bytes)
        .map_err(|error| format!("Impossible de préparer le fichier audio temporaire : {error}"))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::{ReviewStatus, resolve_choices};
    use serde_json::json;

    fn voice(group: &str, choice: &str, id: &str) -> serde_json::Value {
        json!({
            "artifactId": id,
            "name": "extrait.mp3",
            "createdAt": "2026-10-06T10:00:00.000Z",
            "data": {"audioUrl": "/production/test.mp3"},
            "metadata": {
                "action": "voice-audition",
                "reviewStatus": "pending",
                "reviewGroupId": group,
                "reviewChoiceId": choice,
            }
        })
    }

    #[test]
    fn shared_approval_event_updates_native_review_state() {
        let artifacts = vec![
            voice("batch-1", "female", "audio-female"),
            voice("batch-1", "male", "audio-male"),
            json!({
                "artifactId": "decision-1",
                "createdAt": "2026-10-06T10:05:00.000Z",
                "data": {"artifactIds": ["audio-female"]},
                "metadata": {"action": "voice-review-decision", "reviewGroupId": "batch-1", "reviewChoiceId": "female", "decision": "approved"}
            }),
        ];
        let choices = resolve_choices(&artifacts);
        assert_eq!(choices[0].status, ReviewStatus::Approved);
        assert_eq!(choices[1].status, ReviewStatus::Rejected);
    }

    #[test]
    fn mismatched_approved_artifact_is_marked_inconsistent() {
        let artifacts = vec![
            voice("narration-1", "full-narration", "audio-full"),
            json!({
                "artifactId": "decision-1",
                "createdAt": "2026-10-06T10:05:00.000Z",
                "data": {"artifactIds": ["another-audio"]},
                "metadata": {"action": "voice-review-decision", "reviewGroupId": "narration-1", "reviewChoiceId": "full-narration", "decision": "approved"}
            }),
        ];
        assert_eq!(
            resolve_choices(&artifacts)[0].status,
            ReviewStatus::Inconsistent
        );
    }
}
