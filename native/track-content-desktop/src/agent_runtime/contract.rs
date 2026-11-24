//! Provider-independent commands delivered to the running GUI.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use crate::editing_studio::{BrollPacingStrategy, BrollUnderSupply, VideoScalingMode};

pub const PROTOCOL: &str = "track-content-desktop-live";
pub const SESSION_TTL_MS: i64 = 5_000;
pub const MAX_REQUEST_BYTES: u64 = 128 * 1024;
pub const STUDIO_PREVIEW_MAX_RANGE_US: i64 = 180_000_000;
pub const STUDIO_PREVIEW_AUTO_THRESHOLD_US: i64 = 600_000_000;
pub const STUDIO_PREVIEW_AUTO_DURATION_US: i64 = 180_000_000;
pub const STUDIO_PREVIEW_RANGE_UNSPECIFIED_US: i64 = -1;

const fn unspecified_preview_boundary_us() -> i64 {
    STUDIO_PREVIEW_RANGE_UNSPECIFIED_US
}

const fn is_unspecified_preview_boundary_us(value: &i64) -> bool {
    *value == STUDIO_PREVIEW_RANGE_UNSPECIFIED_US
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub schema_version: u32,
    pub request_id: String,
    pub session_id: String,
    pub agent_id: String,
    #[serde(default)]
    pub expected_project_id: Option<String>,
    #[serde(default = "default_timeout")]
    pub timeout_ms: i64,
    pub command: Command,
}

fn default_timeout() -> i64 {
    15_000
}
fn reveal_default() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    Navigate {
        destination: String,
    },
    SelectProject {
        project_id: String,
    },
    StudioReveal {
        project_id: String,
        #[serde(default = "default_studio_view")]
        view: String,
    },
    StudioTimeline {
        project_id: String,
        composition_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        clip_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        playhead_us: Option<i64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        zoom: Option<f32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        start_seconds: Option<f64>,
    },
    StudioPreview {
        project_id: String,
        composition_id: String,
        expected_revision: u64,
        #[serde(
            default = "unspecified_preview_boundary_us",
            skip_serializing_if = "is_unspecified_preview_boundary_us"
        )]
        start_us: i64,
        #[serde(
            default = "unspecified_preview_boundary_us",
            skip_serializing_if = "is_unspecified_preview_boundary_us"
        )]
        end_us: i64,
        #[serde(default)]
        frame_times_us: Vec<i64>,
    },
    StudioProposalPreview {
        project_id: String,
        composition_id: String,
        set_id: String,
        proposal_id: String,
        expected_revision: u64,
        start_us: i64,
        end_us: i64,
        #[serde(default)]
        frame_times_us: Vec<i64>,
    },
    StudioAssembleBroll {
        project_id: String,
        composition_id: String,
        target_track_id: String,
        #[serde(default)]
        source_media_paths: Vec<String>,
        #[serde(default = "broll_start_unspecified_us")]
        start_us: i64,
        duration_us: i64,
        strategy: BrollPacingStrategy,
        scaling_mode: VideoScalingMode,
        #[serde(default)]
        under_supply: BrollUnderSupply,
    },
    /// Acquire or renew the native CanvasRenderer surface for a bounded render
    /// lease. Repeating the same lease id is idempotent.
    CanvasRendererAcquire {
        project_id: String,
        lease_id: String,
        owner_run_id: String,
    },
    /// Release the matching native CanvasRenderer render lease; the hidden CEF
    /// worker remains warm for the next render.
    CanvasRendererRelease {
        project_id: String,
        lease_id: String,
        owner_run_id: String,
    },
    /// Authorize the single exact loopback page owned by a CanvasRenderer lease.
    CanvasRendererAuthorize {
        project_id: String,
        lease_id: String,
        owner_run_id: String,
        url: String,
    },
    /// Close and quarantine a renderer whose page could not be reset safely.
    CanvasRendererQuarantine {
        project_id: String,
        lease_id: String,
        owner_run_id: String,
    },
    Panel {
        tab: String,
    },
    BrowserNavigate {
        url: String,
    },
    BrowserNavigateInSession {
        url: String,
        browser_session_id: String,
    },
    BrowserMode {
        controlled: bool,
    },
    Refresh,
    Snapshot,
    Input {
        expected_destination: String,
        event: InputEvent,
    },
    Message {
        text: String,
        #[serde(default)]
        project_id: Option<String>,
        #[serde(default)]
        links: Vec<Link>,
        #[serde(default = "reveal_default")]
        reveal: bool,
    },
}

fn default_studio_view() -> String {
    "design".into()
}

fn broll_start_unspecified_us() -> i64 {
    -1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Link {
    pub label: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Modifiers {
    #[serde(default)]
    pub ctrl: bool,
    #[serde(default)]
    pub shift: bool,
    #[serde(default)]
    pub alt: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum InputEvent {
    Click {
        x: f32,
        y: f32,
    },
    Pointer {
        x: f32,
        y: f32,
        phase: String,
    },
    Text {
        text: String,
    },
    Key {
        key: String,
        #[serde(default)]
        modifiers: Modifiers,
    },
    Scroll {
        x: f32,
        y: f32,
        delta_x: f32,
        delta_y: f32,
    },
}
impl InputEvent {
    pub fn validate(&self) -> Result<(), String> {
        match self {
            Self::Text { text } => {
                if text.is_empty() || text.len() > 32768 {
                    return Err("Texte vide ou supérieur à 32 Kio.".into());
                }
            }
            Self::Key { key, .. } => {
                validate_id(key, "key")?;
            }
            Self::Click { x, y } | Self::Pointer { x, y, .. } | Self::Scroll { x, y, .. } => {
                if !x.is_finite()
                    || !y.is_finite()
                    || !(0.0..=20000.0).contains(x)
                    || !(0.0..=20000.0).contains(y)
                {
                    return Err("Coordonnées en points egui hors limites.".into());
                }
            }
        }
        if let Self::Pointer { phase, .. } = self {
            if !matches!(phase.as_str(), "move" | "down" | "up") {
                return Err("phase doit être move, down ou up.".into());
            }
        }
        if let Self::Scroll {
            delta_x, delta_y, ..
        } = self
        {
            if !delta_x.is_finite()
                || !delta_y.is_finite()
                || delta_x.abs() > 10000.0
                || delta_y.abs() > 10000.0
            {
                return Err("Défilement hors limites.".into());
            }
        }
        Ok(())
    }
}

pub fn validate_id(value: &str, name: &str) -> Result<(), String> {
    if value.is_empty()
        || value.len() > 160
        || !value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._:-".contains(&c))
    {
        return Err(format!(
            "{name} doit contenir 1 à 160 caractères ASCII (lettres, chiffres, . _ : -)."
        ));
    }
    Ok(())
}

pub fn validate_text(text: &str) -> Result<(), String> {
    if text.trim().is_empty() || text.len() > 32_768 {
        return Err("Message vide ou supérieur à 32 Kio.".into());
    }
    Ok(())
}

impl Request {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != 1 {
            return Err("Version de commande Desktop inconnue.".into());
        }
        validate_id(&self.request_id, "request_id")?;
        validate_id(&self.session_id, "session_id")?;
        validate_id(&self.agent_id, "agent_id")?;
        let max_timeout_ms = if matches!(
            &self.command,
            Command::StudioPreview { .. }
                | Command::StudioProposalPreview { .. }
                | Command::StudioAssembleBroll { .. }
        ) {
            180_000
        } else {
            60_000
        };
        if !(1_000..=max_timeout_ms).contains(&self.timeout_ms) {
            return Err(format!(
                "timeout_ms doit être compris entre 1000 et {max_timeout_ms}."
            ));
        }
        if let Some(project) = &self.expected_project_id {
            if !project.is_empty() {
                validate_id(project, "expected_project_id")?;
            }
        }
        match &self.command {
            Command::Navigate { destination } => validate_id(destination, "destination")?,
            Command::SelectProject { project_id } => validate_id(project_id, "project_id")?,
            Command::StudioReveal { project_id, view } => {
                validate_id(project_id, "project_id")?;
                if !matches!(
                    view.as_str(),
                    "design"
                        | "frame"
                        | "video"
                        | "montage_video"
                        | "timeline"
                        | "text_audio"
                        | "text_audio_workbench"
                        | "audio"
                        | "audio_workbench"
                        | "audio_workshop"
                        | "audio_tts"
                        | "audio_tts_modal"
                        | "audio_tts_generate"
                        | "audio_tts_approve"
                        | "audio_tts_insert"
                        | "audio_tts_close"
                        | "script_visuals"
                ) && !view.starts_with("audio_tts_voice:")
                {
                    return Err("Vue Studio inconnue : design, frame, video, montage_video, timeline, text_audio, text_audio_workbench, audio_workbench, audio_tts ou script_visuals.".into());
                }
            }
            Command::StudioTimeline {
                project_id,
                composition_id,
                clip_id,
                playhead_us,
                zoom,
                start_seconds,
            } => {
                validate_id(project_id, "project_id")?;
                validate_id(composition_id, "composition_id")?;
                if let Some(id) = clip_id {
                    validate_id(id, "clip_id")?;
                }
                if playhead_us.is_some_and(|v| !(0..=21_600_000_000).contains(&v))
                    || zoom.is_some_and(|v| !v.is_finite() || !(0.1..=1_000_000.0).contains(&v))
                    || start_seconds
                        .is_some_and(|v| !v.is_finite() || !(0.0..=21_600.0).contains(&v))
                {
                    return Err("Paramètres de vue timeline hors limites.".into());
                }
            }
            Command::StudioPreview {
                project_id,
                composition_id,
                start_us,
                end_us,
                frame_times_us,
                ..
            } => {
                validate_id(project_id, "project_id")?;
                validate_id(composition_id, "composition_id")?;
                let range_unspecified = *start_us == STUDIO_PREVIEW_RANGE_UNSPECIFIED_US
                    && *end_us == STUDIO_PREVIEW_RANGE_UNSPECIFIED_US;
                if (range_unspecified && !frame_times_us.is_empty())
                    || (!range_unspecified
                        && (*start_us < 0
                            || *end_us <= *start_us
                            || end_us.saturating_sub(*start_us) > STUDIO_PREVIEW_MAX_RANGE_US
                            || frame_times_us
                                .iter()
                                .any(|time| *time < *start_us || *time >= *end_us)))
                    || frame_times_us.len() > 120
                {
                    return Err("Plage du preview ou images ciblées hors limites.".into());
                }
            }
            Command::StudioProposalPreview {
                project_id,
                composition_id,
                set_id,
                proposal_id,
                start_us,
                end_us,
                frame_times_us,
                ..
            } => {
                validate_id(project_id, "project_id")?;
                validate_id(composition_id, "composition_id")?;
                validate_id(set_id, "set_id")?;
                validate_id(proposal_id, "proposal_id")?;
                if *start_us < 0
                    || *end_us <= *start_us
                    || end_us.saturating_sub(*start_us) > 8_000_000
                    || frame_times_us.len() > 120
                    || frame_times_us
                        .iter()
                        .any(|time| *time < *start_us || *time >= *end_us)
                {
                    return Err(
                        "Plage du preview de proposition ou images ciblées hors limites (8 secondes maximum)."
                            .into(),
                    );
                }
            }
            Command::StudioAssembleBroll {
                project_id,
                composition_id,
                target_track_id,
                source_media_paths,
                start_us,
                duration_us,
                strategy,
                ..
            } => {
                validate_id(project_id, "project_id")?;
                validate_id(composition_id, "composition_id")?;
                validate_id(target_track_id, "target_track_id")?;
                if source_media_paths.len() > 200
                    || source_media_paths.iter().any(|path| {
                        path.trim().is_empty()
                            || path.len() > 4096
                            || !std::path::Path::new(path).is_absolute()
                    })
                {
                    return Err("Les chemins source doivent être absolus, non vides et limités à 200 fichiers.".into());
                }
                if (*start_us < -1 || *start_us > 21_600_000_000)
                    || !((100_000..=21_600_000_000).contains(duration_us))
                {
                    return Err("La plage B-roll doit commencer au curseur (-1) ou après zéro, et durer de 0,1 s à 6 h.".into());
                }
                if let BrollPacingStrategy::CadenceUs { cadence_us } = strategy
                    && !(600_000..=5_000_000).contains(cadence_us)
                {
                    return Err("La cadence B-roll doit être comprise entre 0,6 et 5 secondes.".into());
                }
            }
            Command::CanvasRendererAcquire {
                project_id,
                lease_id,
                owner_run_id,
            }
            | Command::CanvasRendererRelease {
                project_id,
                lease_id,
                owner_run_id,
            } => {
                validate_id(project_id, "project_id")?;
                validate_id(lease_id, "lease_id")?;
                validate_id(owner_run_id, "owner_run_id")?;
            }
            Command::CanvasRendererAuthorize {
                project_id,
                lease_id,
                owner_run_id,
                url,
            } => {
                validate_id(project_id, "project_id")?;
                validate_id(lease_id, "lease_id")?;
                validate_id(owner_run_id, "owner_run_id")?;
                validate_url(url)?;
            }
            Command::CanvasRendererQuarantine {
                project_id,
                lease_id,
                owner_run_id,
            } => {
                validate_id(project_id, "project_id")?;
                validate_id(lease_id, "lease_id")?;
                validate_id(owner_run_id, "owner_run_id")?;
            }
            Command::Panel { tab } => validate_id(tab, "tab")?,
            Command::Input {
                expected_destination,
                event,
            } => {
                validate_id(expected_destination, "expected_destination")?;
                event.validate()?;
            }
            Command::BrowserNavigate { url } => {
                validate_url(url)?;
            }
            Command::BrowserNavigateInSession {
                url,
                browser_session_id,
            } => {
                validate_url(url)?;
                validate_id(browser_session_id, "browser_session_id")?;
            }
            Command::Message {
                text,
                project_id,
                links,
                ..
            } => {
                validate_text(text)?;
                if let Some(project) = project_id {
                    validate_id(project, "project_id")?;
                }
                if links.len() > 20 {
                    return Err("Au plus 20 liens par message.".into());
                }
                for link in links {
                    if link.label.trim().is_empty() || link.label.len() > 200 {
                        return Err("Libellé de lien vide ou trop long.".into());
                    }
                    validate_url(&link.url)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}

pub fn validate_url(value: &str) -> Result<url::Url, String> {
    let url = url::Url::parse(value).map_err(|error| format!("Adresse invalide : {error}"))?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err("Une adresse HTTP/HTTPS sans identifiants intégrés est requise.".into());
    }
    Ok(url)
}

pub fn capabilities() -> Value {
    json!({
        "schema_version":1,"protocol":PROTOCOL,"transport":"shared_desktop_sqlite",
        "commands":["desktop status","desktop capabilities","desktop command <request.json>","desktop result <request_id>","desktop cancel <request_id>","desktop events <session_id> <after_event_id> [wait_ms]"],
        "actions":["navigate","select_project","studio_reveal","studio_timeline","studio_preview","studio_proposal_preview","studio_assemble_broll","canvas_renderer_acquire","canvas_renderer_release","canvas_renderer_authorize","canvas_renderer_quarantine","panel","browser_navigate","browser_navigate_in_session","browser_mode","refresh","message","input","snapshot"],
        "studio":{"reveal":"project_id canonique; view design|frame|video|montage_video|timeline|text_audio_workbench|audio_workbench|script_visuals","preview":"composition_id et expected_revision; start_us/end_us facultatifs (plages explicites de 1 à 180 s); si omis, le runtime choisit les 180 premières secondes uniquement pour une composition de plus de 10 minutes; jusqu’à 120 frame_times_us via CEF CanvasRenderer; PixiJS motion_elements pris en charge, export final motion bloqué","proposal_preview":"set_id/proposal_id du lot actif, fenêtre de 8 s maximum; variante appliquée en mémoire sans enregistrement","broll_assemble":"projet et composition actifs; sources explicites optionnelles (sinon Médias du Studio + hub project/medias/<folderId>/01_sources/b-roll); stratégie voice_sync|cadence_us|fill_selection; durée 0,1 s à 6 h; copie des sources externes dans le hub puis une seule transaction Composition annulable","publish":"editing-studio design plan/present et editing-studio present; fenêtre ouverte autorisée","approval":"Décision humaine dans le Studio, après dépôt"},
        "canvas_renderer":{"acquire":"canvas_renderer_acquire(project_id, lease_id, owner_run_id) démarre/réutilise la surface OSR cachée; le rendu Studio est accepté seulement pour son run_id actif; répéter le même bail et owner_run_id le renouvelle","authorize":"canvas_renderer_authorize(project_id, lease_id, owner_run_id, url) autorise une URL loopback canonique unique pour le projet et le run exacts; Desktop attend l’accusé CEF avant de poursuivre","lease_ttl_ms":120000,"release":"canvas_renderer_release(project_id, lease_id, owner_run_id) efface l’autorisation après le retour au target vide caché; le worker CEF reste chaud","quarantine":"canvas_renderer_quarantine(project_id, lease_id, owner_run_id) ferme CEF si le slot ne peut pas être remis au repos"},
        "destinations":["home","agent-scripts","projects","production","history","settings","tools","editing-studio","hyperframes-studio","sites","import","module:<module_id>","reference:<reference_id>"],
        "panel_tabs":["home","agents","terminal","journal","ports","browser","artifact-preview","media-viewer"],
        "poll_interval_ms":250,"session_ttl_ms":SESSION_TTL_MS,
        "native_input":{"coordinates":"egui_points","events":["click","pointer","text","key","scroll"],"guard":"expected_destination","scope":"native_egui_controls; embedded pages use CDP"},
        "snapshot":{"scope":"egui_framebuffer","embedded_pages":"use CDP screenshot separately","output":"Desktop/agent-snapshots"},
        "browser":{"discovery":"browser cdp","domain_allowlist":false,"separate_approval":false,"helper":"node native/track-content-desktop/agent-control.mjs cdp <request.json>"},
        "execution":"GUI acknowledges actual handling; deferred navigation is reported separately. Business commands use the existing catalog and scheduler.",
        "clients":"Any local agent with access to this Windows profile; no model API or subscription required."
    })
}

#[cfg(test)]
mod tests {
    use super::{Command, Request};
    use crate::editing_studio::{BrollPacingStrategy, BrollUnderSupply, VideoScalingMode};

    fn valid_broll_request() -> Request {
        Request {
            schema_version: 1,
            request_id: "broll-request-1".into(),
            session_id: "broll-session-1".into(),
            agent_id: "broll-test".into(),
            expected_project_id: Some("project-broll-test".into()),
            timeout_ms: 180_000,
            command: Command::StudioAssembleBroll {
                project_id: "project-broll-test".into(),
                composition_id: "composition-broll-test".into(),
                target_track_id: "track-v2".into(),
                source_media_paths: vec!["C:/media/forest.mp4".into()],
                start_us: -1,
                duration_us: 30_000_000,
                strategy: BrollPacingStrategy::VoiceSync,
                scaling_mode: VideoScalingMode::CenterCrop,
                under_supply: BrollUnderSupply::Loop,
            },
        }
    }

    #[test]
    fn studio_broll_agent_command_roundtrips_and_accepts_long_timeout() {
        let request = valid_broll_request();
        request.validate().unwrap();
        let value = serde_json::to_value(&request).unwrap();
        assert_eq!(value["command"]["action"], "studio_assemble_broll");
        assert_eq!(value["command"]["strategy"]["mode"], "voice_sync");
        let decoded: Request = serde_json::from_value(value).unwrap();
        decoded.validate().unwrap();
    }

    #[test]
    fn studio_broll_agent_command_rejects_invalid_source_and_range() {
        let mut request = valid_broll_request();
        if let Command::StudioAssembleBroll {
            source_media_paths,
            ..
        } = &mut request.command
        {
            *source_media_paths = vec!["../outside.mp4".into()];
        }
        assert!(request.validate().is_err());

        let mut request = valid_broll_request();
        if let Command::StudioAssembleBroll { duration_us, .. } = &mut request.command {
            *duration_us = 99_999;
        }
        assert!(request.validate().is_err());
    }
}
