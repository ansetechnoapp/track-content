//! Native A/B comparison planning model. This module is deliberately read-only
//! with respect to CapCut; it prepares a versioned plan and preserves the web
//! comparison document shape inside the native project's immutable revisions.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::Digest;
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::storage::{ArtifactRecord, Database, OperationRecord};

pub const DEFAULT_TEMPLATE_ID: &str = "fullscreen-then-split-3s-v1";
pub const TIMELINE_MODE: &str = "full-sources-aligned-v1";
const INTRO_SECONDS: f64 = 5.0;
const BLOCK_SECONDS: f64 = 3.0;
const FIXED_BLOCK_COUNT: usize = 16;
const OUTRO_SECONDS: f64 = 8.0;
const EPSILON: f64 = 0.000001;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Template {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub sequence: &'static [Layout],
    pub sequence_label: &'static str,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Layout {
    TextOnly,
    Split,
    SourceAFull,
    SourceBFull,
    SourceAOverlayOnBFull,
}

pub const TEMPLATES: &[Template] = &[
    Template {
        id: "alternating-3s-v1",
        label: "Alternance classique · 3 s",
        description: "Un rythme équilibré entre comparaison et plans plein écran.",
        sequence: &[
            Layout::Split,
            Layout::SourceAFull,
            Layout::Split,
            Layout::SourceBFull,
        ],
        sequence_label: "Vue partagée -> A plein écran -> vue partagée -> B plein écran",
    },
    Template {
        id: DEFAULT_TEMPLATE_ID,
        label: "Plein écran puis comparaison",
        description: "Présente A et B séparément avant de les réunir dans la vue partagée.",
        sequence: &[Layout::SourceAFull, Layout::SourceBFull, Layout::Split],
        sequence_label: "A plein écran -> B plein écran -> vue partagée",
    },
    Template {
        id: "reverse-alternating-3s-v1",
        label: "Alternance inversée · 3 s",
        description: "Commence par la vue partagée et donne la priorité à B au deuxième plan.",
        sequence: &[
            Layout::Split,
            Layout::SourceBFull,
            Layout::Split,
            Layout::SourceAFull,
        ],
        sequence_label: "Vue partagée -> B plein écran -> vue partagée -> A plein écran",
    },
    Template {
        id: "fullscreen-duel-3s-v1",
        label: "Duel plein écran · 3 s",
        description: "Enchaîne les deux vidéos en plein écran pour un rythme plus direct.",
        sequence: &[Layout::SourceAFull, Layout::SourceBFull],
        sequence_label: "A plein écran -> B plein écran",
    },
];
pub const LAYOUTS: &[Layout] = &[
    Layout::TextOnly,
    Layout::Split,
    Layout::SourceAFull,
    Layout::SourceBFull,
    Layout::SourceAOverlayOnBFull,
];

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Source {
    pub source_id: String,
    pub project_id: String,
    pub label: String,
    pub placement: String,
    pub platform: String,
    pub canonical_url: String,
    pub video_id: String,
    pub creator: String,
    pub title: String,
    pub local_path: String,
    pub file_name: String,
    pub duration_seconds: Option<f64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub frame_rate: Option<f64>,
    pub file_size_bytes: Option<u64>,
    pub container_format: Option<String>,
    pub video_codec: Option<String>,
    pub sha256: String,
    pub usage_status: String,
    pub notes: String,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Price {
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub currency: String,
    pub region: String,
    pub confidence: String,
    pub assumptions: String,
    pub includes: String,
    pub excludes: String,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl Default for Price {
    fn default() -> Self {
        Self {
            min: None,
            max: None,
            currency: "EUR".to_owned(),
            region: "À préciser".to_owned(),
            confidence: "inconnue".to_owned(),
            assumptions: String::new(),
            includes: String::new(),
            excludes: String::new(),
            extra: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Audio {
    pub enabled: bool,
    pub label: String,
    pub local_path: String,
    pub file_name: String,
    pub duration_seconds: Option<f64>,
    pub sha256: String,
    pub file_size_bytes: Option<u64>,
    pub container_format: Option<String>,
    pub audio_codecs: Vec<String>,
    pub start_seconds: f64,
    pub volume: f64,
    pub fade_in_seconds: f64,
    pub fade_out_seconds: f64,
    pub notes: String,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl Default for Audio {
    fn default() -> Self {
        Self {
            enabled: false,
            label: "Musique ou voix off".to_owned(),
            local_path: String::new(),
            file_name: String::new(),
            duration_seconds: None,
            sha256: String::new(),
            file_size_bytes: None,
            container_format: None,
            audio_codecs: Vec::new(),
            start_seconds: 0.0,
            volume: 0.75,
            fade_in_seconds: 0.2,
            fade_out_seconds: 0.5,
            notes: String::new(),
            extra: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct IntroMotion {
    pub enabled: bool,
    pub label: String,
    pub local_path: String,
    pub file_name: String,
    pub duration_seconds: Option<f64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub frame_rate: Option<f64>,
    pub sha256: String,
    pub file_size_bytes: Option<u64>,
    pub container_format: Option<String>,
    pub video_codec: Option<String>,
    pub notes: String,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl Default for IntroMotion {
    fn default() -> Self {
        Self {
            enabled: false,
            label: "Intro motion".to_owned(),
            local_path: String::new(),
            file_name: String::new(),
            duration_seconds: None,
            width: None,
            height: None,
            frame_rate: None,
            sha256: String::new(),
            file_size_bytes: None,
            container_format: None,
            video_codec: None,
            notes: String::new(),
            extra: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CapCutSettings {
    pub width: u32,
    pub height: u32,
    pub frame_rate: u32,
    pub split_layout: String,
    pub source_audio_muted: bool,
    pub add_text_overlays: bool,
    pub open_after_create: bool,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl Default for CapCutSettings {
    fn default() -> Self {
        Self {
            width: 1080,
            height: 1920,
            frame_rate: 30,
            split_layout: "a-top-b-bottom".to_owned(),
            source_audio_muted: true,
            add_text_overlays: true,
            open_after_create: false,
            extra: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Segment {
    pub id: String,
    pub start_seconds: f64,
    pub end_seconds: f64,
    pub layout: Layout,
    pub caption: String,
    pub source_a_start_seconds: f64,
    pub source_b_start_seconds: f64,
    pub note: String,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl Default for Segment {
    fn default() -> Self {
        Self {
            id: String::new(),
            start_seconds: 0.0,
            end_seconds: 0.0,
            layout: Layout::TextOnly,
            caption: String::new(),
            source_a_start_seconds: 0.0,
            source_b_start_seconds: 0.0,
            note: String::new(),
            extra: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Draft {
    pub enabled: bool,
    pub target_duration_seconds: f64,
    pub width: u32,
    pub height: u32,
    pub frame_rate: u32,
    pub source_a: Source,
    pub source_b: Source,
    pub price_a: Price,
    pub price_b: Price,
    pub audio: Audio,
    pub intro_motion: IntroMotion,
    pub capcut_settings: CapCutSettings,
    pub hook: String,
    pub reveal: String,
    pub cta: String,
    pub voice_over_note: String,
    pub music_note: String,
    pub timeline: Vec<Segment>,
    pub comparison_template_id: Option<String>,
    pub timeline_mode: Option<String>,
    pub plan_status: String,
    pub capcut_project_path: Option<String>,
    pub capcut_draft_id: Option<String>,
    pub capcut_created_at: Option<String>,
    pub capcut_timeline_profile: Option<String>,
    pub updated_at: String,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl Default for Draft {
    fn default() -> Self {
        let mut draft = Self {
            enabled: true,
            target_duration_seconds: 61.0,
            width: 1080,
            height: 1920,
            frame_rate: 30,
            source_a: blank_source('a'),
            source_b: blank_source('b'),
            price_a: Price::default(),
            price_b: Price::default(),
            audio: Audio::default(),
            intro_motion: IntroMotion::default(),
            capcut_settings: CapCutSettings::default(),
            hook: String::new(),
            reveal: String::new(),
            cta: String::new(),
            voice_over_note: String::new(),
            music_note: String::new(),
            timeline: Vec::new(),
            comparison_template_id: Some(DEFAULT_TEMPLATE_ID.to_owned()),
            timeline_mode: Some(TIMELINE_MODE.to_owned()),
            plan_status: "brouillon".to_owned(),
            capcut_project_path: None,
            capcut_draft_id: None,
            capcut_created_at: None,
            capcut_timeline_profile: Some("alternating-3s-v1".to_owned()),
            updated_at: crate::media::now_iso8601(),
            extra: BTreeMap::new(),
        };
        draft.regenerate_timeline();
        draft
    }
}

fn blank_source(role: char) -> Source {
    Source {
        source_id: format!("comparison-source-{role}"),
        label: format!("Vidéo {}", role.to_ascii_uppercase()),
        placement: if role == 'a' { "top" } else { "bottom" }.to_owned(),
        platform: "Autre".to_owned(),
        usage_status: "à étudier".to_owned(),
        ..Source::default()
    }
}

impl Draft {
    pub fn selected_template(&self) -> Option<&'static Template> {
        self.comparison_template_id
            .as_deref()
            .and_then(|id| TEMPLATES.iter().find(|template| template.id == id))
    }

    pub fn regenerate_timeline(&mut self) {
        if self.comparison_template_id.as_deref() == Some("custom") {
            return;
        }
        let template = self.selected_template().unwrap_or(&TEMPLATES[1]);
        self.comparison_template_id = Some(template.id.to_owned());
        self.timeline_mode = Some(TIMELINE_MODE.to_owned());
        self.timeline = timeline_for_sources(
            template,
            self.source_a.duration_seconds,
            self.source_b.duration_seconds,
        );
        self.target_duration_seconds = self
            .timeline
            .last()
            .map(|segment| segment.end_seconds)
            .unwrap_or(0.0);
        self.updated_at = crate::media::now_iso8601();
    }

    pub fn preflight(&self) -> Preflight {
        let mut blockers = Vec::new();
        let mut warnings = Vec::new();
        if !self.enabled {
            blockers.push("Le comparateur est désactivé dans cette fiche.".to_owned());
        }
        if !self.source_a.source_id.is_empty() && self.source_a.source_id == self.source_b.source_id
        {
            blockers
                .push("Les sources A et B doivent avoir des identifiants distincts.".to_owned());
        }
        check_source("A", &self.source_a, &mut blockers);
        check_source("B", &self.source_b, &mut blockers);
        if !self.width.eq(&self.capcut_settings.width)
            || !self.height.eq(&self.capcut_settings.height)
        {
            warnings.push(
                "Le format de sortie de la fiche est descriptif; l’ajout conserve le canevas et la cadence du brouillon CapCut lié.".to_owned(),
            );
        }
        if self.width == 0 || self.height == 0 || self.width > 3840 || self.height > 3840 {
            blockers
                .push("Les dimensions doivent être comprises entre 1 et 3840 pixels.".to_owned());
        }
        if self.capcut_settings.width == 0
            || self.capcut_settings.height == 0
            || self.capcut_settings.width > 3840
            || self.capcut_settings.height > 3840
        {
            blockers.push(
                "Les dimensions de la copie CapCut doivent être comprises entre 1 et 3840 pixels."
                    .to_owned(),
            );
        }
        if !(1..=120).contains(&self.frame_rate)
            || !(1..=120).contains(&self.capcut_settings.frame_rate)
        {
            blockers.push(
                "La cadence doit être comprise entre 1 et 120 images par seconde.".to_owned(),
            );
        }
        if self.height <= self.width {
            warnings.push(
                "Le canevas n’est pas vertical; le format retenu pour la production est 9:16."
                    .to_owned(),
            );
        }
        if self.capcut_settings.split_layout != "a-top-b-bottom" {
            blockers
                .push("La seule disposition native vérifiée est A en haut et B en bas.".to_owned());
        }
        if self.source_a.placement != "top" || self.source_b.placement != "bottom" {
            blockers.push("La disposition CapCut actuelle exige la source A en haut et B en bas; inverse les fiches de source si tu veux échanger les rôles.".to_owned());
        }
        if self.capcut_settings.add_text_overlays
            && (self.hook.trim().is_empty()
                || self.reveal.trim().is_empty()
                || self.cta.trim().is_empty())
        {
            blockers.push("Renseigne l’accroche, la révélation et l’appel à l’action, ou désactive les incrustations de texte.".to_owned());
        }
        for (name, price) in [("A", &self.price_a), ("B", &self.price_b)] {
            if price
                .min
                .is_some_and(|value| !value.is_finite() || value < 0.0)
                || price
                    .max
                    .is_some_and(|value| !value.is_finite() || value < 0.0)
                || matches!((price.min, price.max), (Some(min), Some(max)) if min > max)
            {
                blockers.push(format!("La fourchette de prix {name} est invalide."));
            }
            if (price.min.is_some() || price.max.is_some())
                && (price.currency.trim().is_empty() || price.region.trim().is_empty())
            {
                blockers.push(format!(
                    "Indique la devise et la région de la donnée comparative {name}."
                ));
            }
            if !["inconnue", "faible", "moyenne", "élevée"].contains(&price.confidence.as_str()) {
                blockers.push(format!(
                    "Le niveau de confiance de la donnée comparative {name} est inconnu."
                ));
            }
        }
        if self.audio.enabled {
            check_optional_asset("Audio", &self.audio.local_path, &mut blockers);
            if !self
                .audio
                .duration_seconds
                .is_some_and(|value| value.is_finite() && value > 0.0)
            {
                blockers.push(
                    "La durée de la piste audio active doit être connue et supérieure à zéro."
                        .to_owned(),
                );
            }
            if !self.audio.start_seconds.is_finite()
                || self.audio.start_seconds < 0.0
                || !self.audio.volume.is_finite()
                || !(0.0..=2.0).contains(&self.audio.volume)
                || !self.audio.fade_in_seconds.is_finite()
                || self.audio.fade_in_seconds < 0.0
                || !self.audio.fade_out_seconds.is_finite()
                || self.audio.fade_out_seconds < 0.0
            {
                blockers.push(
                    "Le placement, le volume ou les fondus audio sont hors limites.".to_owned(),
                );
            }
        }
        if self.intro_motion.enabled {
            check_optional_asset("Intro motion", &self.intro_motion.local_path, &mut blockers);
            if !self
                .intro_motion
                .duration_seconds
                .is_some_and(|value| value.is_finite() && value > 0.0)
            {
                blockers.push(
                    "La durée de l’intro motion active doit être connue et supérieure à zéro."
                        .to_owned(),
                );
            }
        }
        if self.timeline.is_empty() {
            blockers.push("La timeline est vide.".to_owned());
        } else {
            let mut previous_end = 0.0;
            let mut source_a_cursor = 0.0;
            let mut source_b_cursor = 0.0;
            for segment in &self.timeline {
                if !segment.start_seconds.is_finite()
                    || !segment.end_seconds.is_finite()
                    || segment.start_seconds < 0.0
                    || segment.end_seconds <= segment.start_seconds
                    || (segment.start_seconds - previous_end).abs() > EPSILON
                {
                    blockers.push(format!(
                        "La timeline doit être contiguë et positive; segment {} invalide.",
                        segment.id
                    ));
                    break;
                }
                if !segment.source_a_start_seconds.is_finite()
                    || !segment.source_b_start_seconds.is_finite()
                    || segment.source_a_start_seconds < 0.0
                    || segment.source_b_start_seconds < 0.0
                {
                    blockers.push(format!(
                        "Les offsets sources du segment {} sont invalides.",
                        segment.id
                    ));
                    break;
                }
                if segment.layout != Layout::TextOnly {
                    let duration = segment.end_seconds - segment.start_seconds;
                    if (segment.source_a_start_seconds - source_a_cursor).abs() > EPSILON {
                        blockers.push(format!(
                            "Le curseur A saute ou recule au segment {}.",
                            segment.id
                        ));
                        break;
                    }
                    if (segment.source_b_start_seconds - source_b_cursor).abs() > EPSILON {
                        blockers.push(format!(
                            "Le curseur B saute ou recule au segment {}.",
                            segment.id
                        ));
                        break;
                    }
                    if layout_shows_source(segment.layout, true) {
                        source_a_cursor = round(source_a_cursor + duration);
                    }
                    if layout_shows_source(segment.layout, false) {
                        source_b_cursor = round(source_b_cursor + duration);
                    }
                    if self
                        .source_a
                        .duration_seconds
                        .is_some_and(|duration| source_a_cursor > duration + EPSILON)
                        || self
                            .source_b
                            .duration_seconds
                            .is_some_and(|duration| source_b_cursor > duration + EPSILON)
                    {
                        blockers.push(format!(
                            "Le segment {} dépasse la durée d’une source.",
                            segment.id
                        ));
                        break;
                    }
                }
                previous_end = segment.end_seconds;
            }
            if blockers.is_empty() {
                if self
                    .source_a
                    .duration_seconds
                    .is_some_and(|duration| source_a_cursor < duration - EPSILON)
                {
                    blockers.push(
                        "La timeline ne couvre pas toute la durée de la source A.".to_owned(),
                    );
                }
                if self
                    .source_b
                    .duration_seconds
                    .is_some_and(|duration| source_b_cursor < duration - EPSILON)
                {
                    blockers.push(
                        "La timeline ne couvre pas toute la durée de la source B.".to_owned(),
                    );
                }
            }
        }
        Preflight {
            ready: blockers.is_empty(),
            blockers,
            warnings,
        }
    }

    pub fn manifest(&self, project_id: &str, project_title: &str) -> Value {
        let preflight = self.preflight();
        let mut blockers = preflight.blockers;
        let mut comparison = serde_json::to_value(self).unwrap_or_else(|_| json!({}));
        for role in ["sourceA", "sourceB"] {
            if let Some(source) = comparison.get_mut(role).and_then(Value::as_object_mut) {
                match source.get("projectId").and_then(Value::as_str).filter(|value| !value.is_empty()) {
                    Some(source_project_id) if source_project_id != project_id => blockers.push(format!(
                        "La source {role} est liée au projectId {source_project_id}, pas au projet Comparaison actif."
                    )),
                    Some(_) => {}
                    None => { source.insert("projectId".to_owned(), Value::String(project_id.to_owned())); }
                }
            }
        }
        let ready = blockers.is_empty();
        json!({
            "format": "track-content-comparison-plan", "schemaVersion": 1,
            "projectId": project_id, "projectTitle": project_title,
            "comparison": comparison, "preflight": {"ready": ready, "blockers": blockers, "warnings": preflight.warnings},
            "template": self.selected_template().map(|template| json!({
                "id": template.id, "label": template.label, "description": template.description,
                "sequence": template.sequence_label,
            })),
            "sourceCoverage": {
                "mode": self.timeline_mode, "sourceADurationSeconds": self.source_a.duration_seconds,
                "sourceBDurationSeconds": self.source_b.duration_seconds,
                "outputDurationSeconds": self.target_duration_seconds,
            }
        })
    }

    pub fn markdown(&self, project_title: &str) -> String {
        let template = self.selected_template();
        let mut lines = vec![
            format!("# Comparaison A/B · {project_title}"),
            String::new(),
            format!(
                "- Modèle : {}",
                template
                    .map(|item| item.label)
                    .unwrap_or("Plan manuel personnalisé")
            ),
            format!(
                "- Séquence : {}",
                template
                    .map(|item| item.sequence_label)
                    .unwrap_or("timeline personnalisée")
            ),
            format!(
                "- Sortie : {} × {} à {} i/s · {:.3} s",
                self.width, self.height, self.frame_rate, self.target_duration_seconds
            ),
            format!(
                "- Couverture : {}",
                self.timeline_mode.as_deref().unwrap_or("timeline manuelle")
            ),
            format!(
                "- Source A : {} · {} · {}",
                self.source_a.label, self.source_a.file_name, self.source_a.local_path
            ),
            format!(
                "- Source B : {} · {} · {}",
                self.source_b.label, self.source_b.file_name, self.source_b.local_path
            ),
            format!("- Donnée A : {}", price_summary(&self.price_a)),
            format!("- Donnée B : {}", price_summary(&self.price_b)),
            format!("- Accroche : {}", self.hook),
            format!("- Révélation : {}", self.reveal),
            format!("- Appel à l’action : {}", self.cta),
            format!(
                "- Audio : {}{}",
                if self.audio.enabled {
                    "actif"
                } else {
                    "désactivé"
                },
                if self.audio.enabled {
                    format!(
                        " · {} · début {:.3} s · volume {:.2} · fondus {:.2}/{:.2} s",
                        self.audio.local_path,
                        self.audio.start_seconds,
                        self.audio.volume,
                        self.audio.fade_in_seconds,
                        self.audio.fade_out_seconds
                    )
                } else {
                    String::new()
                }
            ),
            format!(
                "- Intro motion : {}{}",
                if self.intro_motion.enabled {
                    "active"
                } else {
                    "désactivée"
                },
                if self.intro_motion.enabled {
                    format!(" · {}", self.intro_motion.local_path)
                } else {
                    String::new()
                }
            ),
            format!(
                "- CapCut : ajout au brouillon lié · canevas et cadence conservés · audio source {} · textes {} · ouverture après ajout {}",
                if self.capcut_settings.source_audio_muted {
                    "coupé"
                } else {
                    "conservé"
                },
                if self.capcut_settings.add_text_overlays {
                    "activés"
                } else {
                    "désactivés"
                },
                if self.capcut_settings.open_after_create {
                    "activée"
                } else {
                    "désactivée"
                }
            ),
            format!("- Notes de voix off : {}", self.voice_over_note),
            format!("- Notes musique : {}", self.music_note),
            String::new(),
            "## Timeline".to_owned(),
            String::new(),
            "| Sortie | Présentation | Source A | Source B | Repère |".to_owned(),
            "|---:|---|---:|---:|---|".to_owned(),
        ];
        for segment in &self.timeline {
            lines.push(format!(
                "| {:.3}–{:.3} s | {} | {:.3} s | {:.3} s | {} |",
                segment.start_seconds,
                segment.end_seconds,
                layout_label(segment.layout),
                segment.source_a_start_seconds,
                segment.source_b_start_seconds,
                segment.caption.replace('|', "\\|")
            ));
        }
        lines.join("\n")
    }
}

fn price_summary(price: &Price) -> String {
    let range = match (price.min, price.max) {
        (Some(min), Some(max)) => format!("{min:.2}–{max:.2} {}", price.currency),
        (Some(min), None) => format!("à partir de {min:.2} {}", price.currency),
        (None, Some(max)) => format!("jusqu’à {max:.2} {}", price.currency),
        (None, None) => "non renseignée".to_owned(),
    };
    format!(
        "{range} · région {} · confiance {} · hypothèses {} · inclus {} · exclus {}",
        price.region,
        price.confidence,
        blank_as_dash(&price.assumptions),
        blank_as_dash(&price.includes),
        blank_as_dash(&price.excludes)
    )
}

fn blank_as_dash(value: &str) -> &str {
    if value.trim().is_empty() {
        "—"
    } else {
        value
    }
}

#[derive(Clone, Debug, Default)]
pub struct Preflight {
    pub ready: bool,
    pub blockers: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Workspace {
    pub draft: Draft,
    pub loaded_project_id: String,
    pub loaded_revision: i64,
    pub dirty: bool,
    pub error: Option<String>,
    pub notice: Option<String>,
    pub artifacts: Vec<ArtifactRecord>,
    pub preview: Option<Value>,
}

/// Stream the selected file into SHA-256 without loading media into memory.
/// The callback is used by the native GUI to show progress and the atomic flag
/// lets the user stop hashing large files.
pub fn sha256_file(
    path: &Path,
    cancelled: &AtomicBool,
    mut progress: impl FnMut(u64, u64),
) -> Result<(String, u64), String> {
    let before = std::fs::metadata(path).map_err(|error| {
        format!(
            "Impossible de lire les métadonnées de {} : {error}",
            path.display()
        )
    })?;
    if !before.is_file() {
        return Err(format!(
            "La source n’est pas un fichier standard : {}",
            path.display()
        ));
    }
    let total = before.len();
    let modified_before = before.modified().ok();
    let mut file = std::fs::File::open(path).map_err(|error| {
        format!(
            "Impossible d’ouvrir {} pour calculer son empreinte : {error}",
            path.display()
        )
    })?;
    let mut hasher = sha2::Sha256::new();
    // The Windows process entry thread can have a small stack; keep the
    // megabyte streaming buffer on the heap rather than risking stack overflow.
    let mut buffer = vec![0_u8; 1024 * 1024];
    let mut read_bytes = 0_u64;
    let mut last_report = std::time::Instant::now();
    loop {
        if cancelled.load(Ordering::Relaxed) {
            return Err("Calcul de l’empreinte annulé.".to_owned());
        }
        let count = file.read(&mut buffer).map_err(|error| {
            format!("Erreur pendant la lecture de {} : {error}", path.display())
        })?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
        read_bytes = read_bytes.saturating_add(count as u64);
        if last_report.elapsed() >= std::time::Duration::from_millis(200) {
            progress(read_bytes.min(total), total);
            last_report = std::time::Instant::now();
        }
    }
    let after = std::fs::metadata(path).map_err(|error| {
        format!(
            "Impossible de revérifier {} après inspection : {error}",
            path.display()
        )
    })?;
    let modified_after = after.modified().ok();
    if after.len() != total || modified_before != modified_after || read_bytes != total {
        return Err("Le fichier a changé pendant l’inspection; ses métadonnées et son empreinte ne sont pas fiables.".to_owned());
    }
    progress(total, total);
    Ok((format!("{:x}", hasher.finalize()), total))
}

fn check_source(role: &str, source: &Source, blockers: &mut Vec<String>) {
    if source.label.trim().is_empty() {
        blockers.push(format!("Le libellé de la source {role} est obligatoire."));
    }
    if !matches!(source.placement.as_str(), "top" | "bottom") {
        blockers.push(format!(
            "La position de la source {role} doit être haut ou bas."
        ));
    }
    if !["TikTok", "Autre"].contains(&source.platform.as_str()) {
        blockers.push(format!("La plateforme de la source {role} est inconnue."));
    }
    if !["à étudier", "étudiée", "utilisée", "publiée"].contains(&source.usage_status.as_str())
    {
        blockers.push(format!(
            "L’état comparatif de la source {role} est inconnu."
        ));
    }
    if !source
        .duration_seconds
        .is_some_and(|value| value.is_finite() && value > 0.0)
    {
        blockers.push(format!(
            "La durée de la source {role} doit être connue et supérieure à zéro."
        ));
    }
    if source.width == Some(0) || source.height == Some(0) {
        blockers.push(format!(
            "Les dimensions de la source {role} doivent être supérieures à zéro."
        ));
    }
    check_optional_asset(&format!("Source {role}"), &source.local_path, blockers);
}

fn check_optional_asset(label: &str, raw_path: &str, blockers: &mut Vec<String>) {
    let path = Path::new(raw_path.trim());
    if raw_path.trim().is_empty() || !path.is_absolute() {
        blockers.push(format!("Sélectionne un chemin local absolu pour {label}."));
        return;
    }
    match std::fs::metadata(path) {
        Ok(metadata) if metadata.is_file() => {
            if std::fs::File::open(path).is_err() {
                blockers.push(format!("Le fichier {label} n’est pas lisible."));
            }
        }
        Ok(_) => blockers.push(format!("Le chemin {label} ne désigne pas un fichier.")),
        Err(_) => blockers.push(format!(
            "Le fichier local {label} est absent ou inaccessible."
        )),
    }
}

pub fn layout_shows_source(layout: Layout, role_a: bool) -> bool {
    matches!(layout, Layout::Split | Layout::SourceAOverlayOnBFull)
        || (role_a && layout == Layout::SourceAFull)
        || (!role_a && layout == Layout::SourceBFull)
}

fn round(value: f64) -> f64 {
    (value * 1_000_000.0).round() / 1_000_000.0
}

pub fn timeline_for_sources(
    template: &Template,
    source_a_duration: Option<f64>,
    source_b_duration: Option<f64>,
) -> Vec<Segment> {
    let (Some(source_a_duration), Some(source_b_duration)) = (
        source_a_duration.filter(|value| value.is_finite() && *value > 0.0),
        source_b_duration.filter(|value| value.is_finite() && *value > 0.0),
    ) else {
        return fixed_timeline(template);
    };
    let mut timeline = vec![segment(
        1,
        0.0,
        INTRO_SECONDS,
        Layout::TextOnly,
        "Accroche · choisir avant la révélation".to_owned(),
        0.0,
        0.0,
        "Aucune vidéo pendant l’accroche : le texte CapCut occupe les cinq premières secondes.",
    )];
    let mut a = 0.0;
    let mut b = 0.0;
    let mut output = INTRO_SECONDS;
    let mut index = 0usize;
    while a < source_a_duration - EPSILON && b < source_b_duration - EPSILON {
        let layout = template.sequence[index % template.sequence.len()];
        let mut length = BLOCK_SECONDS;
        if layout_shows_source(layout, true) {
            length = length.min(source_a_duration - a);
        }
        if layout_shows_source(layout, false) {
            length = length.min(source_b_duration - b);
        }
        length = round(length);
        if length <= EPSILON {
            break;
        }
        let block_no = index + 1;
        let start = round(output);
        let end = round(start + length);
        timeline.push(segment(
            timeline.len() + 1,
            start,
            end,
            layout,
            caption(layout, block_no),
            a,
            b,
            layout_note(layout),
        ));
        if layout_shows_source(layout, true) {
            a = round(a + length);
        }
        if layout_shows_source(layout, false) {
            b = round(b + length);
        }
        output = end;
        index += 1;
        if index > 100_000 {
            break;
        }
    }
    let remaining_role = if a < source_a_duration - EPSILON && b >= source_b_duration - EPSILON {
        Some(true)
    } else if b < source_b_duration - EPSILON && a >= source_a_duration - EPSILON {
        Some(false)
    } else {
        None
    };
    if let Some(role_a) = remaining_role {
        let remaining = if role_a {
            source_a_duration - a
        } else {
            source_b_duration - b
        };
        while if role_a {
            a < source_a_duration - EPSILON
        } else {
            b < source_b_duration - EPSILON
        } {
            let length = round(BLOCK_SECONDS.min(if role_a {
                source_a_duration - a
            } else {
                source_b_duration - b
            }));
            let start = round(output);
            let end = round(start + length);
            let layout = if role_a {
                Layout::SourceAFull
            } else {
                Layout::SourceBFull
            };
            let role = if role_a { "A" } else { "B" };
            let other = if role_a { "B" } else { "A" };
            let note = format!(
                "{role} continue seul(e) pendant le reste de {} s après la fin de l’autre source; aucune image de {other} n’est inventée.",
                round(remaining)
            );
            timeline.push(segment(
                timeline.len() + 1,
                start,
                end,
                layout,
                format!("Reste {role} · séquence {:02}", index + 1),
                a,
                b,
                note,
            ));
            if role_a {
                a = round(a + length);
            } else {
                b = round(b + length);
            }
            output = end;
            index += 1;
        }
    }
    let outro_start = output;
    timeline.push(segment(timeline.len() + 1, outro_start, round(outro_start + OUTRO_SECONDS), Layout::TextOnly,
        "Révélation et appel à l’action".to_owned(), 0.0, 0.0,
        "Aucune vidéo : révélation de la donnée comparative puis appel à l’action à la fin de la timeline."));
    timeline
}

fn fixed_timeline(template: &Template) -> Vec<Segment> {
    let mut timeline = vec![segment(
        1,
        0.0,
        INTRO_SECONDS,
        Layout::TextOnly,
        "Accroche · choisir avant la révélation".to_owned(),
        0.0,
        0.0,
        "Aucune vidéo pendant l’accroche : le texte CapCut occupe les cinq premières secondes.",
    )];
    let mut a = 0.0;
    let mut b = 0.0;
    for index in 0..FIXED_BLOCK_COUNT {
        let start = INTRO_SECONDS + index as f64 * BLOCK_SECONDS;
        let layout = template.sequence[index % template.sequence.len()];
        timeline.push(segment(
            timeline.len() + 1,
            start,
            start + BLOCK_SECONDS,
            layout,
            caption(layout, index + 1),
            a,
            b,
            layout_note(layout),
        ));
        if layout_shows_source(layout, true) {
            a += BLOCK_SECONDS;
        }
        if layout_shows_source(layout, false) {
            b += BLOCK_SECONDS;
        }
    }
    let outro_start = INTRO_SECONDS + FIXED_BLOCK_COUNT as f64 * BLOCK_SECONDS;
    timeline.push(segment(timeline.len() + 1, outro_start, outro_start + OUTRO_SECONDS, Layout::TextOnly,
        "Révélation et appel à l’action".to_owned(), 0.0, 0.0,
        "Aucune vidéo : révélation de la donnée comparative puis appel à l’action à la fin de la timeline."));
    timeline
}

fn segment(
    index: usize,
    start_seconds: f64,
    end_seconds: f64,
    layout: Layout,
    caption: String,
    source_a_start_seconds: f64,
    source_b_start_seconds: f64,
    note: impl Into<String>,
) -> Segment {
    Segment {
        id: format!("comparison-segment-{index:02}"),
        start_seconds,
        end_seconds,
        layout,
        caption,
        source_a_start_seconds,
        source_b_start_seconds,
        note: note.into(),
        extra: BTreeMap::new(),
    }
}

fn caption(layout: Layout, index: usize) -> String {
    match layout {
        Layout::Split => format!("Vue partagée · séquence {index:02}"),
        Layout::SourceAFull => format!("A plein écran · séquence {index:02}"),
        Layout::SourceBFull => format!("B plein écran · séquence {index:02}"),
        Layout::SourceAOverlayOnBFull => format!("A incrustée · séquence {index:02}"),
        Layout::TextOnly => format!("Texte seul · séquence {index:02}"),
    }
}

pub fn layout_label(layout: Layout) -> &'static str {
    match layout {
        Layout::TextOnly => "Texte seul",
        Layout::Split => "A en haut / B en bas",
        Layout::SourceAFull => "A plein écran",
        Layout::SourceBFull => "B plein écran",
        Layout::SourceAOverlayOnBFull => "A incrustée sur B plein écran",
    }
}

#[derive(Clone, Debug)]
pub struct ImportedMedia {
    pub path: PathBuf,
    pub storage_ref: String,
    pub sha256: String,
    pub size_bytes: u64,
    pub name: String,
    pub newly_created: bool,
    pub cleanup_warning: Option<String>,
}

/// Copy a selected comparison input into project-scoped Desktop storage without
/// modifying the source. The hash is computed during the copy, and incomplete
/// imports are removed on cancellation or error.
pub fn import_media_to_desktop(
    source: &Path,
    desktop_root: &Path,
    project_id: &str,
    kind: &str,
    cancelled: &AtomicBool,
    mut progress: impl FnMut(u64, u64),
) -> Result<ImportedMedia, String> {
    if project_id.trim().is_empty() || project_id == "desktop-global" {
        return Err(
            "Un projectId natif actif est obligatoire pour importer un média de comparaison."
                .to_owned(),
        );
    }
    let allowed = match kind {
        "video" => ["mp4", "mov", "m4v", "mkv", "webm", "avi"].as_slice(),
        "audio" => ["wav", "mp3", "m4a", "flac", "ogg", "opus", "aac", "webm"].as_slice(),
        _ => return Err("Le type d’import de comparaison doit être video ou audio.".to_owned()),
    };
    let extension = source
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !allowed.contains(&extension.as_str()) {
        return Err(format!(
            "Extension .{extension} non prise en charge comme média de comparaison {kind}."
        ));
    }
    let source = source
        .canonicalize()
        .map_err(|error| format!("Impossible de résoudre le média source : {error}"))?;
    let source_metadata = std::fs::metadata(&source)
        .map_err(|error| format!("Impossible de lire les métadonnées du média source : {error}"))?;
    if !source_metadata.is_file() || source_metadata.len() == 0 {
        return Err("Le média source doit être un fichier non vide.".to_owned());
    }
    std::fs::create_dir_all(desktop_root)
        .map_err(|error| format!("Impossible de préparer le stockage Desktop : {error}"))?;
    let free_bytes = available_space_bytes(desktop_root)?;
    if source_metadata.len() > free_bytes {
        return Err(format!(
            "Espace Desktop insuffisant : {} Mio requis, {} Mio disponibles.",
            source_metadata.len() / 1_048_576,
            free_bytes / 1_048_576
        ));
    }
    let project_hash = format!("{:x}", sha2::Sha256::digest(project_id.as_bytes()));
    let target_dir = desktop_root
        .join("comparison-media")
        .join(&project_hash[..16]);
    std::fs::create_dir_all(&target_dir)
        .map_err(|error| format!("Impossible de préparer les médias de comparaison : {error}"))?;
    let original_name = source
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("media")
        .to_owned();
    let safe_name: String = original_name
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.') {
                character
            } else {
                '_'
            }
        })
        .collect();
    let temporary = target_dir.join(format!(".import-{}.part", uuid::Uuid::new_v4().simple()));
    let mut temporary_created = false;
    let copy_result = (|| -> Result<(String, u64), String> {
        let mut input = std::fs::File::open(&source)
            .map_err(|error| format!("Impossible d’ouvrir le média source : {error}"))?;
        let mut output = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
            .map_err(|error| format!("Impossible de créer la copie Desktop : {error}"))?;
        temporary_created = true;
        let mut hasher = sha2::Sha256::new();
        let mut copied = 0u64;
        let mut buffer = vec![0u8; 1024 * 1024];
        loop {
            if cancelled.load(Ordering::Relaxed) {
                return Err("Import de média annulé.".to_owned());
            }
            let read = input
                .read(&mut buffer)
                .map_err(|error| format!("Lecture du média source échouée : {error}"))?;
            if read == 0 {
                break;
            }
            copied = copied
                .checked_add(read as u64)
                .ok_or_else(|| "Taille d’import hors limites.".to_owned())?;
            if copied > source_metadata.len() {
                return Err(
                    "Le média source a grandi pendant sa copie; import interrompu.".to_owned(),
                );
            }
            output
                .write_all(&buffer[..read])
                .map_err(|error| format!("Écriture du média Desktop échouée : {error}"))?;
            hasher.update(&buffer[..read]);
            progress(copied, source_metadata.len());
        }
        let after_copy = std::fs::metadata(&source)
            .map_err(|error| format!("Relecture des métadonnées source échouée : {error}"))?;
        let modified_during_copy = source_metadata
            .modified()
            .ok()
            .zip(after_copy.modified().ok())
            .is_some_and(|(before, after)| before != after);
        if copied != source_metadata.len()
            || after_copy.len() != source_metadata.len()
            || modified_during_copy
        {
            return Err("Le média source a changé pendant sa copie; import interrompu.".to_owned());
        }
        output
            .sync_all()
            .map_err(|error| format!("Finalisation de la copie Desktop échouée : {error}"))?;
        Ok((format!("{:x}", hasher.finalize()), copied))
    })();
    let (sha256, size_bytes) = match copy_result {
        Ok(result) => result,
        Err(error) => {
            if !temporary_created {
                return Err(error);
            }
            return Err(preserve_primary_with_temporary_cleanup(
                &error,
                &temporary,
                |path| std::fs::remove_file(path),
            ));
        }
    };
    let file_name = format!("{}-{}", &sha256[..16], safe_name);
    let target = target_dir.join(&file_name);
    let mut cleanup_warning = None;
    let newly_created = if target.exists() {
        if let Err(error) = verify_imported_media(&target, &sha256, size_bytes) {
            return Err(preserve_primary_with_temporary_cleanup(
                &error,
                &temporary,
                |path| std::fs::remove_file(path),
            ));
        }
        cleanup_warning =
            remove_duplicate_import_temporary(&temporary, |path| std::fs::remove_file(path));
        false
    } else {
        match std::fs::rename(&temporary, &target) {
            Ok(()) => true,
            Err(error) if target.exists() => {
                if let Err(verify) = verify_imported_media(&target, &sha256, size_bytes) {
                    let primary =
                        format!("Finalisation concurrente de la copie échouée ({error}); {verify}");
                    return Err(preserve_primary_with_temporary_cleanup(
                        &primary,
                        &temporary,
                        |path| std::fs::remove_file(path),
                    ));
                }
                cleanup_warning = remove_duplicate_import_temporary(&temporary, |path| {
                    std::fs::remove_file(path)
                });
                false
            }
            Err(error) => {
                let primary = format!("Finalisation de la copie Desktop échouée : {error}");
                return Err(preserve_primary_with_temporary_cleanup(
                    &primary,
                    &temporary,
                    |path| std::fs::remove_file(path),
                ));
            }
        }
    };
    let storage_ref = target
        .strip_prefix(desktop_root)
        .map_err(|_| "La copie de comparaison sort du stockage Desktop.".to_owned())?
        .to_string_lossy()
        .replace('\\', "/");
    Ok(ImportedMedia {
        path: target,
        storage_ref,
        sha256,
        size_bytes,
        name: original_name,
        newly_created,
        cleanup_warning,
    })
}

fn remove_duplicate_import_temporary(
    temporary: &Path,
    remove: impl FnOnce(&Path) -> std::io::Result<()>,
) -> Option<String> {
    match remove(temporary) {
        Ok(()) => None,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => Some(format!(
            "Un média Desktop identique est déjà vérifié, mais l’import temporaire {} n’a pas pu être supprimé : {error}",
            temporary.display()
        )),
    }
}

fn preserve_primary_with_temporary_cleanup(
    primary: &str,
    temporary: &Path,
    remove: impl FnOnce(&Path) -> std::io::Result<()>,
) -> String {
    match remove(temporary) {
        Ok(()) => primary.to_owned(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => primary.to_owned(),
        Err(error) => format!(
            "{primary}; nettoyage du fichier temporaire {} impossible : {error}",
            temporary.display()
        ),
    }
}

pub fn remove_imported_media_if_created(
    media: &ImportedMedia,
    desktop_root: &Path,
) -> Result<(), String> {
    if !media.newly_created {
        return Ok(());
    }
    let desktop_root = desktop_root
        .canonicalize()
        .map_err(|error| format!("Stockage Desktop indisponible pendant le nettoyage : {error}"))?;
    let metadata = std::fs::symlink_metadata(&media.path)
        .map_err(|error| format!("Média importé absent pendant le nettoyage : {error}"))?;
    if metadata.file_type().is_symlink()
        || !metadata.is_file()
        || metadata.len() != media.size_bytes
    {
        return Err("Le média importé a changé; nettoyage automatique refusé.".to_owned());
    }
    let canonical = media
        .path
        .canonicalize()
        .map_err(|error| format!("Média importé illisible pendant le nettoyage : {error}"))?;
    if !canonical.starts_with(&desktop_root) {
        return Err("Le média importé sort du stockage Desktop; nettoyage refusé.".to_owned());
    }
    let mut file = std::fs::File::open(&canonical)
        .map_err(|error| format!("Ouverture du média importé échouée : {error}"))?;
    let mut hasher = sha2::Sha256::new();
    let mut buffer = [0u8; 1024 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|error| format!("Vérification du média importé échouée : {error}"))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    if !format!("{:x}", hasher.finalize()).eq_ignore_ascii_case(&media.sha256) {
        return Err(
            "L’empreinte du média importé a changé; nettoyage automatique refusé.".to_owned(),
        );
    }
    std::fs::remove_file(canonical)
        .map_err(|error| format!("Suppression du média importé non référencé échouée : {error}"))
}

fn verify_imported_media(
    path: &Path,
    expected_sha256: &str,
    expected_size: u64,
) -> Result<(), String> {
    let metadata = std::fs::symlink_metadata(path)
        .map_err(|error| format!("Vérification de la copie existante échouée : {error}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() || metadata.len() != expected_size {
        return Err(
            "Une copie existante du média est incompatible; elle a été conservée.".to_owned(),
        );
    }
    let mut file = std::fs::File::open(path)
        .map_err(|error| format!("Ouverture de la copie existante échouée : {error}"))?;
    let mut hasher = sha2::Sha256::new();
    let mut buffer = [0u8; 1024 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|error| format!("Lecture de la copie existante échouée : {error}"))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    if !format!("{:x}", hasher.finalize()).eq_ignore_ascii_case(expected_sha256) {
        return Err(
            "Collision d’empreinte dans les médias Desktop; la copie existante a été conservée."
                .to_owned(),
        );
    }
    Ok(())
}

#[cfg(windows)]
fn encode_windows_directory_path(path: &Path) -> Result<Vec<u16>, String> {
    use std::os::windows::ffi::OsStrExt;
    let mut wide = path.as_os_str().encode_wide().collect::<Vec<_>>();
    if wide.is_empty() {
        return Err("Le chemin Desktop est vide.".to_owned());
    }
    if wide.contains(&0) {
        return Err("Le chemin Desktop contient un caractère NUL non valide.".to_owned());
    }
    let mut append_backslash = false;
    if let Some(last) = wide.last_mut() {
        match *last {
            unit if unit == b'/' as u16 => *last = b'\\' as u16,
            unit if unit != b'\\' as u16 => append_backslash = true,
            _ => {}
        }
    }
    if append_backslash {
        wide.push(b'\\' as u16);
    }
    wide.push(0);
    Ok(wide)
}

#[cfg(windows)]
fn available_space_bytes(path: &Path) -> Result<u64, String> {
    // The declaration matches the Win32 `BOOL WINAPI` ABI and the three
    // `PULARGE_INTEGER` output parameters used by GetDiskFreeSpaceExW.
    unsafe extern "system" {
        fn GetDiskFreeSpaceExW(
            directory: *const u16,
            available: *mut u64,
            total: *mut u64,
            free: *mut u64,
        ) -> i32;
    }
    let wide = encode_windows_directory_path(path)?;
    let mut available = 0u64;
    let mut total = 0u64;
    let mut free = 0u64;
    // SAFETY: `wide` is a live NUL-terminated UTF-16 path without embedded NULs; each output
    // pointer is aligned, writable storage that remains alive for the synchronous API call.
    let success =
        unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut available, &mut total, &mut free) };
    if success == 0 {
        return Err(format!(
            "Impossible de vérifier l’espace disque Desktop avant l’import : {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(available)
}

#[cfg(not(windows))]
fn available_space_bytes(_path: &Path) -> Result<u64, String> {
    Err(
        "L’import natif des médias de comparaison exige l’espace disque Windows vérifiable."
            .to_owned(),
    )
}

fn layout_note(layout: Layout) -> &'static str {
    match layout {
        Layout::Split => {
            "A en haut et B en bas pendant ce plan; les deux sources montrent leur intervalle suivant."
        }
        Layout::SourceAFull => {
            "A occupe tout le cadre; B attend sa propre séquence et n’avance pas pendant ce plan."
        }
        Layout::SourceBFull => {
            "B occupe tout le cadre; A attend sa propre séquence et n’avance pas pendant ce plan."
        }
        Layout::SourceAOverlayOnBFull => {
            "A est incrustée sur B plein écran; les deux sources montrent leur intervalle suivant."
        }
        Layout::TextOnly => "Aucune vidéo pendant ce passage; le texte occupe le cadre.",
    }
}

pub struct SavedOutputs {
    pub operation: OperationRecord,
    pub artifacts: Vec<ArtifactRecord>,
    pub result_dir: PathBuf,
}

pub fn save_outputs(
    project_id: &str,
    expected_revision: i64,
    draft: &Draft,
) -> Result<SavedOutputs, String> {
    let local_app_data = crate::desktop_data::local_root_os()
        .map(PathBuf::from)
        .ok_or_else(|| {
            "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); les résultats Desktop ne peuvent pas être enregistrés."
                .to_owned()
        })?;
    let mut database = Database::open()?;
    save_outputs_with_database(
        &mut database,
        &local_app_data,
        project_id,
        expected_revision,
        draft,
    )
}

fn save_outputs_with_database(
    database: &mut Database,
    local_app_data: &Path,
    project_id: &str,
    expected_revision: i64,
    draft: &Draft,
) -> Result<SavedOutputs, String> {
    if project_id.trim().is_empty() || project_id == "desktop-global" {
        return Err("Un projectId natif actif est obligatoire.".to_owned());
    }
    let project = database
        .list_projects()?
        .into_iter()
        .find(|project| project.project_id == project_id)
        .ok_or_else(|| format!("Le projectId natif {project_id} n’existe pas."))?;
    let (current_revision, _) = database.load_project_revision(project_id)?;
    if current_revision != expected_revision {
        return Err(format!(
            "La révision du projet est passée de {expected_revision} à {current_revision}; recharge la comparaison avant son export."
        ));
    }
    let preflight = draft.preflight();
    if !preflight.ready {
        return Err(format!(
            "Le précontrôle bloque l’export : {}",
            preflight.blockers.join(" ")
        ));
    }
    let project_key = format!("{:x}", sha2::Sha256::digest(project_id.as_bytes()));
    let operation_id = format!("comparison-{}", uuid::Uuid::new_v4());
    let result_dir = local_app_data
        .join("TrackContent")
        .join("Desktop")
        .join("artifacts")
        .join("comparison")
        .join(&project_key[..24])
        .join(&operation_id);
    std::fs::create_dir_all(&result_dir)
        .map_err(|error| format!("Impossible de créer le dossier des résultats : {error}"))?;
    let manifest = serde_json::to_string_pretty(&draft.manifest(project_id, &project.title))
        .map_err(|error| format!("Manifeste invalide : {error}"))?;
    let plan = draft.markdown(&project.title);
    let outputs = [
        (
            "manifest.json",
            "manifest",
            "application/json",
            manifest.as_bytes(),
        ),
        ("plan.md", "plan", "text/markdown", plan.as_bytes()),
    ];
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or_default();
    let mut artifacts = Vec::new();
    let mut result_refs = Vec::new();
    for (name, kind, mime_type, bytes) in outputs {
        let path = result_dir.join(name);
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|error| format!("Écriture de {} impossible : {error}", path.display()))?;
        file.write_all(bytes)
            .map_err(|error| format!("Écriture de {} incomplète : {error}", path.display()))?;
        file.sync_all().map_err(|error| {
            format!("Synchronisation de {} impossible : {error}", path.display())
        })?;
        let sha256 = format!("{:x}", sha2::Sha256::digest(bytes));
        artifacts.push(ArtifactRecord {
            artifact_id: format!("{operation_id}-{kind}"), project_id: project_id.to_owned(), tool_id: "comparison".to_owned(),
            kind: kind.to_owned(), name: name.to_owned(), mime_type: mime_type.to_owned(), storage_ref: path.display().to_string(),
            sha256: sha256.clone(), prompt: None,
            metadata: json!({"operationId": operation_id, "templateId": draft.comparison_template_id, "durationSeconds": draft.target_duration_seconds, "expectedRevision": expected_revision}),
            created_at_ms: now_ms, updated_at_ms: now_ms,
        });
        result_refs.push(json!({"name":name,"path":path.display().to_string(),"sha256":sha256}));
    }
    let operation = OperationRecord {
        operation_id,
        project_id: project_id.to_owned(),
        draft_id: project.draft_id,
        tool_id: "comparison".to_owned(),
        status: "completed".to_owned(),
        settings: json!({"templateId":draft.comparison_template_id,"timelineMode":draft.timeline_mode,"width":draft.width,"height":draft.height,"frameRate":draft.frame_rate}),
        inputs: json!({"sourceA":draft.source_a.local_path,"sourceB":draft.source_b.local_path,"sourceADurationSeconds":draft.source_a.duration_seconds,"sourceBDurationSeconds":draft.source_b.duration_seconds,"expectedRevision":expected_revision}),
        outputs: json!({"segmentCount":draft.timeline.len(),"durationSeconds":draft.target_duration_seconds,"artifacts":result_refs}),
        error: None,
        created_at_ms: now_ms,
        started_at_ms: None,
        completed_at_ms: Some(now_ms),
        duration_ms: None,
    };
    database.save_operation_and_artifacts(&operation, &artifacts)
        .map_err(|error| format!("Les fichiers sont conservés dans {}, mais leur enregistrement SQLite a échoué : {error}", result_dir.display()))?;
    Ok(SavedOutputs {
        operation,
        artifacts,
        result_dir,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_duplicate_import_cleanup_is_returned_as_a_warning() {
        let temporary = Path::new(".import-identical.part");
        let warning = remove_duplicate_import_temporary(temporary, |path| {
            assert_eq!(path, temporary);
            Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "cleanup denied",
            ))
        })
        .expect("failed duplicate cleanup must remain visible");

        assert!(warning.contains("média Desktop identique est déjà vérifié"));
        assert!(warning.contains(".import-identical.part"));
        assert!(warning.contains("cleanup denied"));
    }

    #[test]
    fn missing_duplicate_import_temp_has_no_warning() {
        let warning = remove_duplicate_import_temporary(Path::new(".gone.part"), |_| {
            Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "already gone",
            ))
        });

        assert_eq!(warning, None);
    }

    #[test]
    fn import_error_keeps_primary_and_temporary_cleanup_cause() {
        let temporary = Path::new(".import-test.part");
        let mut cleanup_attempted = false;
        let error =
            preserve_primary_with_temporary_cleanup("source read failed", temporary, |path| {
                cleanup_attempted = true;
                assert_eq!(path, temporary);
                Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "cleanup denied",
                ))
            });

        assert!(cleanup_attempted);
        assert!(error.contains("source read failed"));
        assert!(error.contains(".import-test.part"));
        assert!(error.contains("cleanup denied"));
    }

    #[cfg(windows)]
    #[test]
    fn windows_directory_path_encoding_checks_nul_and_terminates_unc_paths() {
        let error = encode_windows_directory_path(Path::new("Desktop\0invalid")).unwrap_err();
        assert!(error.contains("NUL"));

        let encoded = encode_windows_directory_path(Path::new(r"\\server\share")).unwrap();
        assert_eq!(encoded[encoded.len() - 2], b'\\' as u16);
        assert_eq!(encoded[encoded.len() - 1], 0);

        let encoded = encode_windows_directory_path(Path::new(r"\\server\share/")).unwrap();
        assert_eq!(encoded[encoded.len() - 2], b'\\' as u16);
        assert_eq!(encoded[encoded.len() - 1], 0);
    }

    fn short_source(role: char, duration: f64) -> Source {
        Source {
            source_id: format!("source-{role}"),
            label: format!("Source {role}"),
            placement: if role == 'a' { "top" } else { "bottom" }.to_owned(),
            platform: "Autre".to_owned(),
            local_path: std::env::current_exe().unwrap().display().to_string(),
            file_name: "test.mp4".to_owned(),
            duration_seconds: Some(duration),
            usage_status: "étudiée".to_owned(),
            ..Source::default()
        }
    }

    #[test]
    fn comparison_manifest_binds_unbound_sources_and_rejects_a_foreign_project_id() {
        let mut draft = Draft::default();
        draft.source_a = short_source('a', 20.0);
        draft.source_b = short_source('b', 21.0);
        draft.hook = "Accroche".to_owned();
        draft.reveal = "Révélation".to_owned();
        draft.cta = "Abonne-toi".to_owned();
        draft.regenerate_timeline();

        let manifest = draft.manifest("project-a", "Projet A");
        assert_eq!(manifest["comparison"]["sourceA"]["projectId"], "project-a");
        assert_eq!(manifest["comparison"]["sourceB"]["projectId"], "project-a");
        assert_eq!(manifest["preflight"]["ready"], true);

        draft.source_b.project_id = "project-b".to_owned();
        let foreign = draft.manifest("project-a", "Projet A");
        assert_eq!(foreign["preflight"]["ready"], false);
        assert!(
            foreign["preflight"]["blockers"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item
                    .as_str()
                    .unwrap_or_default()
                    .contains("projectId project-b"))
        );
    }

    #[test]
    fn comparison_capcut_defaults_do_not_request_unsupported_auto_open() {
        assert!(!CapCutSettings::default().open_after_create);
    }

    #[test]
    fn streaming_sha256_reports_progress_and_cancels() {
        let root = std::env::temp_dir().join(format!(
            "track-content-comparison-hash-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("small-media.bin");
        std::fs::write(&file, b"hello").unwrap();
        let cancelled = AtomicBool::new(false);
        let mut progress = Vec::new();
        let (hash, bytes) = sha256_file(&file, &cancelled, |read, total| {
            progress.push((read, total))
        })
        .unwrap();
        assert_eq!(
            hash,
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        );
        assert_eq!(bytes, 5);
        assert_eq!(progress.last(), Some(&(5, 5)));
        cancelled.store(true, Ordering::Relaxed);
        assert!(
            sha256_file(&file, &cancelled, |_, _| {})
                .unwrap_err()
                .contains("annulé")
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn comparison_media_import_is_hash_checked_idempotent_and_cancellable() {
        let root = std::env::temp_dir().join(format!(
            "track-content-comparison-import-{}",
            uuid::Uuid::new_v4()
        ));
        let desktop = root.join("TrackContent").join("Desktop");
        std::fs::create_dir_all(&root).unwrap();
        let source = root.join("source A.mp4");
        let bytes = (0..1_200_000)
            .map(|index| (index % 251) as u8)
            .collect::<Vec<_>>();
        std::fs::write(&source, &bytes).unwrap();
        let original_hash = format!("{:x}", sha2::Sha256::digest(&bytes));
        let cancelled = AtomicBool::new(false);
        let mut progress = Vec::new();
        let first = import_media_to_desktop(
            &source,
            &desktop,
            "project-a",
            "video",
            &cancelled,
            |copied, total| progress.push((copied, total)),
        )
        .unwrap();
        assert!(first.newly_created);
        assert_eq!(first.sha256, original_hash);
        assert_eq!(first.size_bytes, bytes.len() as u64);
        assert!(first.path.starts_with(&desktop));
        assert_eq!(std::fs::read(&first.path).unwrap(), bytes);
        assert_eq!(std::fs::read(&source).unwrap(), bytes);
        assert_eq!(
            progress.last(),
            Some(&(bytes.len() as u64, bytes.len() as u64))
        );

        let duplicate = import_media_to_desktop(
            &source,
            &desktop,
            "project-a",
            "video",
            &cancelled,
            |_, _| {},
        )
        .unwrap();
        assert!(!duplicate.newly_created);
        assert_eq!(duplicate.path, first.path);

        cancelled.store(true, Ordering::Relaxed);
        let cancelled_result = import_media_to_desktop(
            &source,
            &desktop,
            "project-b",
            "video",
            &cancelled,
            |_, _| {},
        );
        assert!(cancelled_result.unwrap_err().contains("annulé"));
        let project_b_dir = desktop
            .join("comparison-media")
            .join(&format!("{:x}", sha2::Sha256::digest(b"project-b"))[..16]);
        assert_eq!(std::fs::read_dir(project_b_dir).unwrap().count(), 0);

        remove_imported_media_if_created(&first, &desktop).unwrap();
        assert!(!first.path.exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn template_timeline_keeps_five_second_hook_and_61_second_fixed_plan() {
        let timeline = fixed_timeline(&TEMPLATES[1]);
        assert_eq!(timeline.len(), 18);
        assert_eq!(timeline[1].layout, Layout::SourceAFull);
        assert_eq!(timeline[2].layout, Layout::SourceBFull);
        assert_eq!(timeline[1].source_a_start_seconds, 0.0);
        assert_eq!(timeline[2].source_b_start_seconds, 0.0);
        assert_eq!(timeline[3].source_a_start_seconds, 3.0);
        assert_eq!(timeline[3].source_b_start_seconds, 3.0);
        assert_eq!(timeline.last().unwrap().end_seconds, 61.0);
    }

    #[test]
    fn every_registered_template_covers_known_source_durations_without_offset_gaps() {
        for template in TEMPLATES {
            let timeline = timeline_for_sources(template, Some(20.0), Some(23.0));
            let mut cursor_a = 0.0;
            let mut cursor_b = 0.0;
            let mut prior_end = 0.0;
            for segment in &timeline {
                assert!(
                    (segment.start_seconds - prior_end).abs() < EPSILON,
                    "{} has an output gap",
                    template.id
                );
                if segment.layout != Layout::TextOnly {
                    assert!(
                        (segment.source_a_start_seconds - cursor_a).abs() < EPSILON,
                        "{} skips source A",
                        template.id
                    );
                    assert!(
                        (segment.source_b_start_seconds - cursor_b).abs() < EPSILON,
                        "{} skips source B",
                        template.id
                    );
                    let duration = segment.end_seconds - segment.start_seconds;
                    if layout_shows_source(segment.layout, true) {
                        cursor_a += duration;
                    }
                    if layout_shows_source(segment.layout, false) {
                        cursor_b += duration;
                    }
                }
                prior_end = segment.end_seconds;
            }
            assert!(
                (cursor_a - 20.0).abs() < EPSILON,
                "{} does not cover A",
                template.id
            );
            assert!(
                (cursor_b - 23.0).abs() < EPSILON,
                "{} does not cover B",
                template.id
            );
        }
    }

    #[test]
    fn variable_durations_preserve_independent_cursors_and_partial_remainder() {
        let timeline = timeline_for_sources(&TEMPLATES[1], Some(20.0), Some(23.0));
        assert_eq!(timeline[1].source_a_start_seconds, 0.0);
        assert_eq!(timeline[2].source_b_start_seconds, 0.0);
        assert_eq!(timeline[3].source_a_start_seconds, 3.0);
        assert_eq!(timeline[3].source_b_start_seconds, 3.0);
        assert_eq!(timeline[timeline.len() - 2].layout, Layout::SourceBFull);
        assert_eq!(
            timeline[timeline.len() - 2].end_seconds - timeline[timeline.len() - 2].start_seconds,
            2.0
        );
        assert_eq!(timeline[timeline.len() - 2].source_b_start_seconds, 21.0);
        assert_eq!(timeline.last().unwrap().start_seconds, 39.0);
        assert_eq!(timeline.last().unwrap().end_seconds, 47.0);
        let split_cycles: Vec<_> = timeline
            .iter()
            .filter(|segment| segment.layout == Layout::Split)
            .collect();
        assert!(
            split_cycles
                .iter()
                .any(|segment| segment.source_a_start_seconds == 3.0
                    && segment.source_b_start_seconds == 3.0)
        );
    }

    #[test]
    fn preflight_requires_real_readable_local_sources_and_text_when_overlays_are_enabled() {
        let mut draft = Draft::default();
        draft.source_a = short_source('a', 20.0);
        draft.source_b = short_source('b', 21.0);
        draft.regenerate_timeline();
        let result = draft.preflight();
        assert!(!result.ready);
        assert!(result.blockers.iter().any(|item| item.contains("accroche")));
        draft.hook = "Accroche".to_owned();
        draft.reveal = "Révélation".to_owned();
        draft.cta = "Abonne-toi".to_owned();
        assert!(draft.preflight().ready);
        draft.timeline[2].source_b_start_seconds = 1.0;
        assert!(
            draft
                .preflight()
                .blockers
                .iter()
                .any(|item| item.contains("curseur B"))
        );
        draft.regenerate_timeline();
        draft.source_b.local_path = "C:\\missing\\video.mp4".to_owned();
        assert!(
            draft
                .preflight()
                .blockers
                .iter()
                .any(|item| item.contains("Source B"))
        );
    }

    #[test]
    fn preflight_rejects_manual_gaps_skips_missing_coverage_and_source_overruns() {
        let mut base = Draft::default();
        base.source_a = short_source('a', 20.0);
        base.source_b = short_source('b', 23.0);
        base.hook = "Accroche".to_owned();
        base.reveal = "Révélation".to_owned();
        base.cta = "Abonne-toi".to_owned();
        base.regenerate_timeline();
        assert!(base.preflight().ready);

        let mut output_gap = base.clone();
        output_gap.timeline[3].start_seconds += 0.5;
        assert!(
            output_gap
                .preflight()
                .blockers
                .iter()
                .any(|item| item.contains("contiguë"))
        );

        let mut source_skip = base.clone();
        source_skip.timeline[2].source_a_start_seconds += 0.5;
        assert!(
            source_skip
                .preflight()
                .blockers
                .iter()
                .any(|item| item.contains("curseur A saute"))
        );

        let mut uncovered = base.clone();
        let remove_at = uncovered.timeline.len() - 2;
        let removed_duration =
            uncovered.timeline[remove_at].end_seconds - uncovered.timeline[remove_at].start_seconds;
        uncovered.timeline.remove(remove_at);
        for segment in uncovered.timeline.iter_mut().skip(remove_at) {
            segment.start_seconds -= removed_duration;
            segment.end_seconds -= removed_duration;
        }
        assert!(
            uncovered
                .preflight()
                .blockers
                .iter()
                .any(|item| item.contains("ne couvre pas toute la durée"))
        );

        let mut overrun = base;
        let index = overrun
            .timeline
            .iter()
            .position(|segment| {
                segment.layout == Layout::SourceAFull && segment.source_a_start_seconds >= 18.0
            })
            .unwrap();
        overrun.timeline[index].end_seconds += 4.0;
        for segment in overrun.timeline.iter_mut().skip(index + 1) {
            segment.start_seconds += 4.0;
            segment.end_seconds += 4.0;
        }
        assert!(
            overrun
                .preflight()
                .blockers
                .iter()
                .any(|item| item.contains("dépasse la durée d’une source"))
        );
    }

    #[test]
    fn browser_comparison_fields_survive_native_round_trip() {
        let legacy = json!({
            "enabled":true,"comparisonTemplateId":"custom","timelineMode":"full-sources-aligned-v1",
            "sourceA":{"sourceId":"a","localPath":"a.mp4","futureSourceFlag":true,"frameRate":29.97,"fileSizeBytes":12345,"containerFormat":"mov","videoCodec":"h264"},
            "sourceB":{"sourceId":"b"},"priceA":{"currency":"EUR","futureCostModel":"v2"},
            "audio":{"enabled":false,"sha256":"audio-hash","fileSizeBytes":321,"containerFormat":"wav","audioCodecs":["pcm_s16le"]},
            "introMotion":{"enabled":false,"frameRate":30.0,"sha256":"intro-hash","fileSizeBytes":456,"containerFormat":"mp4","videoCodec":"h264"},"capcutSettings":{"width":1080},
            "hook":"Hook","reveal":"Révélation","cta":"CTA","timeline":[],"updatedAt":"now","futureDraftFlag":17
        });
        let draft: Draft = serde_json::from_value(legacy).unwrap();
        let saved = serde_json::to_value(draft).unwrap();
        assert_eq!(saved["futureDraftFlag"], 17);
        assert_eq!(saved["sourceA"]["futureSourceFlag"], true);
        assert_eq!(saved["sourceA"]["frameRate"], 29.97);
        assert_eq!(saved["sourceA"]["fileSizeBytes"], 12345);
        assert_eq!(saved["audio"]["sha256"], "audio-hash");
        assert_eq!(saved["introMotion"]["videoCodec"], "h264");
        assert_eq!(saved["priceA"]["futureCostModel"], "v2");
        assert_eq!(saved["sourceB"]["placement"], "");
    }

    #[test]
    fn comparison_cli_request_is_closed_at_the_top_level() {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Request {
            schema_version: u32,
            project_id: String,
            expected_revision: i64,
            comparison: Draft,
        }
        let valid = json!({"schema_version":1,"project_id":"project-a","expected_revision":2,"comparison":Draft::default()});
        let request: Request = serde_json::from_value(valid).unwrap();
        assert_eq!(request.schema_version, 1);
        assert_eq!(request.project_id, "project-a");
        assert_eq!(request.expected_revision, 2);
        assert_eq!(
            request.comparison.timeline_mode.as_deref(),
            Some(TIMELINE_MODE)
        );
        let unknown = json!({"schema_version":1,"project_id":"project-a","expected_revision":2,"comparison":Draft::default(),"command":"cmd.exe"});
        assert!(serde_json::from_value::<Request>(unknown).is_err());
    }

    #[test]
    fn export_registers_hashed_outputs_and_refuses_a_stale_revision() {
        let root =
            std::env::temp_dir().join(format!("track-content-comparison-{}", uuid::Uuid::new_v4()));
        let mut database = Database::open_at(&root).unwrap();
        database.connection.execute(
            "INSERT INTO projects(project_id,title,current_revision,source,created_at_ms,updated_at_ms) VALUES('project-comparison','Comparaison',1,'desktop',1,1)", [],
        ).unwrap();
        database.connection.execute(
            "INSERT INTO project_revisions(project_id,revision,title,content_json,source,created_at_ms) VALUES('project-comparison',1,'Comparaison','{}','desktop',1)", [],
        ).unwrap();
        let current_exe = std::env::current_exe().unwrap().display().to_string();
        let mut draft = Draft::default();
        draft.source_a = short_source('a', 20.0);
        draft.source_b = short_source('b', 23.0);
        draft.source_a.local_path = current_exe.clone();
        draft.source_b.local_path = current_exe;
        draft.hook = "Accroche".to_owned();
        draft.reveal = "Révélation".to_owned();
        draft.cta = "Abonne-toi".to_owned();
        draft.regenerate_timeline();
        let saved =
            save_outputs_with_database(&mut database, &root, "project-comparison", 1, &draft)
                .unwrap();
        assert_eq!(saved.artifacts.len(), 2);
        assert_eq!(
            saved.operation.outputs["segmentCount"].as_u64(),
            Some(draft.timeline.len() as u64)
        );
        for artifact in &saved.artifacts {
            let bytes = std::fs::read(&artifact.storage_ref).unwrap();
            assert_eq!(
                format!("{:x}", sha2::Sha256::digest(&bytes)),
                artifact.sha256
            );
        }
        assert_eq!(
            database
                .list_operations("project-comparison")
                .unwrap()
                .len(),
            1
        );
        let stale_export =
            save_outputs_with_database(&mut database, &root, "project-comparison", 2, &draft);
        assert!(matches!(stale_export, Err(error) if error.contains("révision")));
        assert_eq!(
            database.list_artifacts("project-comparison").unwrap().len(),
            2
        );
        drop(database);
        std::fs::remove_dir_all(root).unwrap();
    }
}
