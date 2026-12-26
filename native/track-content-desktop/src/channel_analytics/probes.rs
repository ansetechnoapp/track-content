//! Recettes déterministes « Agent Sonde » (Lot C3, lecture seule, fail-closed).
//!
//! Hiérarchie stricte d'observation :
//! 1. SQLite JSON (`analytics pulse`, 0 Mo CEF)
//! 2. Extraction DOM/CSV ciblée sur recette connue
//! 3. `browser capture-target` recadré uniquement pour l'audit visuel.
//!
//! Ce module prépare et journalise ; l'agent lit ensuite la page avec
//! `browser eval --session <cefSessionId> --background`.

use super::store::{ChannelAnalyticsStore, ProbeRunRecord};
use super::{AnalyticsError, AnalyticsPlatform, AnalyticsResult, ChannelScope};
use crate::creators_radar::youtube::extract_youtube_video_id;
use crate::editing_studio::asset_vault::manifest::write_json_atomic;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProbeRecipeId {
    YtRealtimeH6,
    YtThumbnailAb,
    TiktokStudioOverview,
    TiktokStudioExportAssist,
}

impl ProbeRecipeId {
    pub const ALL: [Self; 4] = [
        Self::YtRealtimeH6,
        Self::YtThumbnailAb,
        Self::TiktokStudioOverview,
        Self::TiktokStudioExportAssist,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::YtRealtimeH6 => "yt_realtime_h6",
            Self::YtThumbnailAb => "yt_thumbnail_ab",
            Self::TiktokStudioOverview => "tiktok_studio_overview",
            Self::TiktokStudioExportAssist => "tiktok_studio_export_assist",
        }
    }

    pub fn parse(raw: &str) -> AnalyticsResult<Self> {
        Self::ALL
            .into_iter()
            .find(|recipe| recipe.as_str() == raw.trim())
            .ok_or_else(|| {
                AnalyticsError::new(
                    "unknown_probe_recipe",
                    format!(
                        "Recette Sonde inconnue : « {raw} » (attendu : {}).",
                        Self::ALL.map(Self::as_str).join(", ")
                    ),
                )
            })
    }

    pub const fn expected_platform(self) -> AnalyticsPlatform {
        match self {
            Self::YtRealtimeH6 | Self::YtThumbnailAb => AnalyticsPlatform::Youtube,
            Self::TiktokStudioOverview | Self::TiktokStudioExportAssist => AnalyticsPlatform::Tiktok,
        }
    }
}

/// Ce que le Navigateur fait en ce moment, tel que le Desktop le publie.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BrowserActivity {
    pub tabs_locked: bool,
    pub manual_session_active: bool,
    pub human_verification_gate: Option<String>,
}

impl BrowserActivity {
    /// Un état incomplet est inconnu : la sonde s’arrête au lieu de supposer que tout est libre.
    pub fn from_snapshot(browser: &Value) -> AnalyticsResult<Self> {
        let flag = |name: &str| browser.get(name).and_then(Value::as_bool);
        let (Some(tabs_locked), Some(manual_session_active), Some(gate)) = (
            flag("tabsLocked"),
            flag("manualSessionActive"),
            browser.get("humanVerificationGate"),
        ) else {
            return Err(Self::unknown("le Desktop ne le publie pas encore"));
        };
        Ok(Self {
            tabs_locked,
            manual_session_active,
            human_verification_gate: gate.as_str().map(str::to_owned),
        })
    }

    pub fn unknown(reason: &str) -> AnalyticsError {
        AnalyticsError::new(
            "browser_state_unknown",
            format!("État du Navigateur inconnu ({reason}) : la sonde s’arrête sans rien ouvrir."),
        )
    }

    /// Plusieurs fenêtres ouvertes : la plus occupée décide.
    pub fn merge(self, other: Self) -> Self {
        Self {
            tabs_locked: self.tabs_locked || other.tabs_locked,
            manual_session_active: self.manual_session_active || other.manual_session_active,
            human_verification_gate: self.human_verification_gate.or(other.human_verification_gate),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProbePreconditions {
    pub channel_id: String,
    pub platform: AnalyticsPlatform,
    pub cef_session_id: Option<String>,
    pub external_video_id: Option<String>,
    pub visual_capture: bool,
    pub browser: BrowserActivity,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProbePlan {
    pub recipe: ProbeRecipeId,
    pub channel_id: String,
    pub cef_session_id: String,
    pub target_url: String,
    pub background_tab: bool,
    pub read_only: bool,
    pub dom_extract_selector: String,
    /// Présent seulement quand une image a été demandée.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capture_target_selector: Option<String>,
    pub expected_output_file: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProbeRun {
    pub run_id: String,
    pub plan_path: String,
    #[serde(flatten)]
    pub plan: ProbePlan,
}

/// Prépare la recette, écrit son plan et la journalise. Un refus est journalisé aussi,
/// sauf compte verrouillé : rien n’y est écrit.
pub fn prepare(
    store: &ChannelAnalyticsStore,
    output_dir: &Path,
    scope: &ChannelScope,
    recipe: ProbeRecipeId,
    external_video_id: Option<String>,
    visual_capture: bool,
    browser: AnalyticsResult<BrowserActivity>,
) -> AnalyticsResult<ProbeRun> {
    scope.ensure_unlocked()?;
    let run_id = format!("prb_{}", uuid::Uuid::new_v4().simple());
    let outcome = browser
        .and_then(|browser| {
            build_probe_plan(
                recipe,
                &ProbePreconditions {
                    channel_id: scope.channel.channel_id.clone(),
                    platform: scope.platform,
                    cef_session_id: scope.channel.cef_session_id.clone(),
                    external_video_id,
                    visual_capture,
                    browser,
                },
            )
        })
        .and_then(|plan| {
            let path = output_dir.join(&plan.expected_output_file);
            write_json_atomic(&path, &plan)
                .map_err(|error| AnalyticsError::new("probe_plan_write_failed", error))?;
            Ok(ProbeRun {
                run_id: run_id.clone(),
                plan_path: path.display().to_string(),
                plan,
            })
        });
    let (status, summary) = match &outcome {
        Ok(run) => (
            "planned",
            json!({ "targetUrl": run.plan.target_url, "cefSessionId": run.plan.cef_session_id }),
        ),
        Err(error) => ("blocked", json!({ "code": error.code, "message": error.message })),
    };
    let journaled = store.record_probe_run(&ProbeRunRecord {
        run_id: &run_id,
        account_id: &scope.account_id,
        channel_id: &scope.channel.channel_id,
        recipe_id: recipe.as_str(),
        status,
        pulse_path: outcome.as_ref().ok().map(|run| run.plan_path.as_str()),
        capture_paths: &[],
        summary: &summary,
    });
    let run = outcome?;
    journaled?;
    Ok(run)
}

pub fn prepare_for_desktop(
    scope: &ChannelScope,
    recipe: ProbeRecipeId,
    external_video_id: Option<String>,
    visual_capture: bool,
    browser: AnalyticsResult<BrowserActivity>,
) -> AnalyticsResult<ProbeRun> {
    let output_dir = crate::desktop_data::root()
        .map_err(|error| AnalyticsError::new("probe_plan_write_failed", error))?
        .join("analytics-probes");
    prepare(
        &ChannelAnalyticsStore::open()?,
        &output_dir,
        scope,
        recipe,
        external_video_id,
        visual_capture,
        browser,
    )
}

/// Valide les garde-fous anti-intrusion (fail-closed) et génère le plan de sonde.
pub fn build_probe_plan(
    recipe: ProbeRecipeId,
    pre: &ProbePreconditions,
) -> AnalyticsResult<ProbePlan> {
    if pre.platform != recipe.expected_platform() {
        return Err(AnalyticsError::new(
            "platform_mismatch",
            format!(
                "La recette « {} » cible {} alors que la chaîne est configurée sur {}.",
                recipe.as_str(),
                recipe.expected_platform().as_str(),
                pre.platform.as_str()
            ),
        ));
    }

    // Jamais de repli silencieux sur "default" (anti-mélange de cookies).
    let cef_session_id = pre
        .cef_session_id
        .as_deref()
        .map(str::trim)
        .filter(|id| !id.is_empty() && *id != "default")
        .ok_or_else(|| {
            AnalyticsError::new(
                "missing_isolated_cef_session",
                "Cette chaîne n'a pas de session CEF isolée liée (repli sur « default » interdit).",
            )
        })?
        .to_owned();

    // La porte d’abord : elle seule dit à l’utilisateur ce qu’il doit faire.
    if let Some(gate) = pre.browser.human_verification_gate.as_deref() {
        return Err(AnalyticsError::new(
            "human_verification_required",
            format!("Vérification humaine requise ({gate}) : la sonde s'arrête immédiatement."),
        ));
    }
    if pre.browser.manual_session_active {
        return Err(AnalyticsError::new(
            "manual_browser_session_active",
            "Une session manuelle utilisateur est active : la sonde agent ne relance jamais Chromium.",
        ));
    }
    if pre.browser.tabs_locked {
        return Err(AnalyticsError::new(
            "browser_capture_locked",
            "Le Navigateur est occupé (sélection, import ou réouverture des onglets) : la sonde agent est refusée.",
        ));
    }

    let (target_url, dom_extract_selector, capture_target_selector) = match recipe {
        ProbeRecipeId::YtRealtimeH6 => {
            let video_id = youtube_video_id(recipe, pre)?;
            (
                format!("https://studio.youtube.com/video/{video_id}/analytics/tab-overview/period-default"),
                "yta-key-metric-block, yta-realtime-card".to_owned(),
                Some("yta-line-chart-base".to_owned()),
            )
        }
        ProbeRecipeId::YtThumbnailAb => {
            let video_id = youtube_video_id(recipe, pre)?;
            (
                format!("https://studio.youtube.com/video/{video_id}/edit"),
                "ytcp-thumbnails-compact-editor-uploader".to_owned(),
                Some("ytcp-thumbnail-ab-test-dialog, ytcp-thumbnails-compact-editor-uploader".to_owned()),
            )
        }
        ProbeRecipeId::TiktokStudioOverview => (
            "https://www.tiktok.com/tiktokstudio/analytics".to_owned(),
            "[data-e2e='analytics-overview'], main".to_owned(),
            None,
        ),
        ProbeRecipeId::TiktokStudioExportAssist => (
            "https://www.tiktok.com/tiktokstudio/analytics/content".to_owned(),
            "[data-e2e='analytics-content'], button".to_owned(),
            None,
        ),
    };

    Ok(ProbePlan {
        recipe,
        channel_id: pre.channel_id.clone(),
        cef_session_id,
        target_url,
        background_tab: true,
        read_only: true,
        dom_extract_selector,
        capture_target_selector: capture_target_selector.filter(|_| pre.visual_capture),
        expected_output_file: output_file_name(&pre.channel_id, recipe),
    })
}

/// L’identifiant entre dans une adresse : seul un vrai identifiant YouTube est accepté.
fn youtube_video_id(recipe: ProbeRecipeId, pre: &ProbePreconditions) -> AnalyticsResult<String> {
    let raw = pre
        .external_video_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            AnalyticsError::new(
                "missing_external_video_id",
                format!("La recette {} exige un --video-id YouTube.", recipe.as_str()),
            )
        })?;
    extract_youtube_video_id(raw)
        .map(|video| video.video_id)
        .ok_or_else(|| {
            AnalyticsError::new(
                "invalid_external_video_id",
                format!("« {raw} » n’est ni un lien ni un identifiant de vidéo YouTube."),
            )
        })
}

fn output_file_name(channel_id: &str, recipe: ProbeRecipeId) -> String {
    let channel: String = channel_id
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_'))
        .collect();
    format!("studio-pulse-{channel}-{}.json", recipe.as_str())
}
