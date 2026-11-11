#![allow(dead_code)]
//! Comparison screen behavior, editors, and asynchronous media operations.
//!
//! The parent app retains global navigation, project selection, and shared artifact playback;
//! this module owns the Comparison-specific workflow layered on those shared facilities.

use super::{
    Arc, ArtifactAction, ArtifactRecord, AtomicBool, ComparisonFileDialogAction,
    ComparisonFileDialogMessage, ComparisonImportMessage, ComparisonLoadMessage,
    ComparisonProbeMessage, ComparisonProbeTarget, Database, OperationRecord, Ordering, PathBuf,
    Screen, SystemTime, TrackContentApp, TryRecvError, UNIX_EPOCH, Value, egui, json,
    local_desktop_artifact_path, mpsc, project_tool_artifacts, worker,
};

#[cfg(test)]
std::thread_local! {
    static FAIL_NEXT_COMPARISON_WORKER_START: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn spawn_comparison_worker<F>(
    name: impl Into<String>,
    task: F,
) -> std::io::Result<std::thread::JoinHandle<()>>
where
    F: FnOnce() + Send + 'static,
{
    #[cfg(test)]
    if FAIL_NEXT_COMPARISON_WORKER_START.with(|fail| fail.replace(false)) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::WouldBlock,
            "synthetic comparison worker start refusal",
        ));
    }

    std::thread::Builder::new().name(name.into()).spawn(task)
}

#[cfg(test)]
fn fail_next_comparison_worker_start_for_test() {
    FAIL_NEXT_COMPARISON_WORKER_START.with(|fail| fail.set(true));
}

fn comparison_task_generation_is_current(current: u64, reply: u64) -> bool {
    current == reply
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum ComparisonStep {
    #[default]
    Sources,
    Sequence,
    Story,
    CapCut,
}

impl ComparisonStep {
    const ALL: [Self; 4] = [Self::Sources, Self::Sequence, Self::Story, Self::CapCut];

    const fn index(self) -> usize {
        match self {
            Self::Sources => 0,
            Self::Sequence => 1,
            Self::Story => 2,
            Self::CapCut => 3,
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Sources => "Sources",
            Self::Sequence => "Séquence",
            Self::Story => "Données & récit",
            Self::CapCut => "CapCut & résultats",
        }
    }

    const fn detail(self) -> &'static str {
        match self {
            Self::Sources => "Associer les vidéos A et B",
            Self::Sequence => "Modèle et timeline",
            Self::Story => "Prix, textes et son",
            Self::CapCut => "Précontrôle et exports",
        }
    }
}

#[derive(Debug)]
pub(super) enum ComparisonTaskError {
    MediaProbe(String),
    MediaInspection {
        kind: worker::MediaInspectionErrorKind,
        message: String,
    },
    MediaImport(String),
    CancelledProbe(String),
    CancelledImport(String),
}

impl ComparisonTaskError {
    fn from_probe_message(message: String, cancellation_requested: bool) -> Self {
        if cancellation_requested {
            Self::CancelledProbe(message)
        } else {
            Self::MediaProbe(message)
        }
    }

    fn from_media_inspection_error(
        error: worker::MediaInspectionError,
        cancellation_requested: bool,
    ) -> Self {
        if cancellation_requested {
            Self::CancelledProbe(error.to_string())
        } else {
            Self::MediaInspection {
                kind: error.kind(),
                message: error.to_string(),
            }
        }
    }

    fn from_media_import_error(
        error: worker::MediaInspectionError,
        cancellation_requested: bool,
    ) -> Self {
        if cancellation_requested {
            Self::CancelledImport(error.to_string())
        } else {
            Self::MediaInspection {
                kind: error.kind(),
                message: error.to_string(),
            }
        }
    }

    fn from_import_message(message: String, cancellation_requested: bool) -> Self {
        if cancellation_requested {
            Self::CancelledImport(message)
        } else {
            Self::MediaImport(message)
        }
    }

    fn is_cancelled(&self) -> bool {
        matches!(self, Self::CancelledProbe(_) | Self::CancelledImport(_))
    }
}

impl std::fmt::Display for ComparisonTaskError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MediaProbe(message)
            | Self::MediaImport(message)
            | Self::CancelledProbe(message)
            | Self::CancelledImport(message) => formatter.write_str(message),
            Self::MediaInspection { kind, message } => {
                write!(formatter, "{} : {message}", kind.label())
            }
        }
    }
}

impl std::error::Error for ComparisonTaskError {}

pub(super) type ComparisonProbeResult =
    Result<(worker::MediaProbe, String, u64), ComparisonTaskError>;
pub(super) type ComparisonImportResult =
    Result<(crate::comparison::ImportedMedia, worker::MediaProbe), ComparisonTaskError>;

#[cfg(test)]
mod task_error_tests {
    use super::{ComparisonTaskError, comparison_task_generation_is_current};
    use crate::worker;

    #[test]
    fn probe_error_classification_uses_cancellation_state_not_message_text() {
        let failure = ComparisonTaskError::from_probe_message(
            "La source contient le mot annulé dans son nom.".to_owned(),
            false,
        );
        assert!(matches!(failure, ComparisonTaskError::MediaProbe(_)));
        assert_eq!(
            failure.to_string(),
            "La source contient le mot annulé dans son nom."
        );

        let cancelled = ComparisonTaskError::from_probe_message("probe stopped".to_owned(), true);
        assert!(matches!(cancelled, ComparisonTaskError::CancelledProbe(_)));
    }

    #[test]
    fn media_inspection_keeps_its_error_kind_until_the_ui_boundary() {
        let failure = ComparisonTaskError::from_media_inspection_error(
            worker::MediaInspectionError::invalid_output("sortie JSON illisible"),
            false,
        );
        assert!(matches!(
            &failure,
            ComparisonTaskError::MediaInspection {
                kind: worker::MediaInspectionErrorKind::InvalidOutput,
                ..
            }
        ));
        assert_eq!(
            failure.to_string(),
            "Sortie FFprobe invalide : sortie JSON illisible"
        );

        let cancelled = ComparisonTaskError::from_media_inspection_error(
            worker::MediaInspectionError::invalid_output("sortie stoppée"),
            true,
        );
        assert!(matches!(cancelled, ComparisonTaskError::CancelledProbe(_)));
    }

    #[test]
    fn import_error_classification_uses_cancellation_state_not_message_text() {
        let failure = ComparisonTaskError::from_import_message(
            "Le fournisseur indique une annulation partielle.".to_owned(),
            false,
        );
        assert!(matches!(failure, ComparisonTaskError::MediaImport(_)));
        assert_eq!(
            failure.to_string(),
            "Le fournisseur indique une annulation partielle."
        );

        let cancelled = ComparisonTaskError::from_import_message("copy stopped".to_owned(), true);
        assert!(matches!(cancelled, ComparisonTaskError::CancelledImport(_)));
    }

    #[test]
    fn comparison_reply_generation_rejects_old_a_after_a_to_b_to_a() {
        let old_a = 10_u64;
        let _project_b = 11_u64;
        let new_a = 12_u64;
        assert!(!comparison_task_generation_is_current(new_a, old_a));
        assert!(comparison_task_generation_is_current(new_a, new_a));
        assert_eq!(new_a.checked_add(1), Some(13));
        assert_eq!(u64::MAX.checked_add(1), None);
    }
}

#[cfg(test)]
mod worker_start_failure_tests {
    use super::{
        ComparisonFileDialogAction, ComparisonProbeTarget, FAIL_NEXT_COMPARISON_WORKER_START,
        TrackContentApp, fail_next_comparison_worker_start_for_test,
    };
    use std::path::PathBuf;

    fn app_with_active_comparison() -> TrackContentApp {
        let mut app = TrackContentApp::new();
        app.shell.project_id = "c2-test-project".to_owned();
        app.shell.draft_id = "c2-test-draft".to_owned();
        app.workspaces.comparison.loaded_project_id = app.shell.project_id.clone();
        app.workspaces.comparison.loaded_revision = 7;
        app
    }

    fn assert_start_failure_was_injected() {
        assert!(
            !FAIL_NEXT_COMPARISON_WORKER_START.with(|fail| fail.replace(false)),
            "the action returned before reaching its worker start",
        );
    }

    #[test]
    fn load_worker_refusal_restores_retryable_state_and_keeps_the_draft() {
        let mut app = app_with_active_comparison();
        app.workspaces.comparison.loaded_project_id.clear();
        app.workspaces.comparison.loaded_revision = 0;
        let draft_before = serde_json::to_value(&app.workspaces.comparison.draft).unwrap();

        fail_next_comparison_worker_start_for_test();
        app.ensure_comparison_loaded();

        assert_start_failure_was_injected();
        assert!(app.workspaces.comparison_tasks.load_rx.is_none());
        assert!(app.workspaces.comparison_tasks.loading_project_id.is_none());
        assert_eq!(
            app.workspaces
                .comparison_tasks
                .load_failed_project_id
                .as_deref(),
            Some("c2-test-project")
        );
        assert!(
            app.workspaces
                .comparison
                .error
                .as_deref()
                .is_some_and(|error| {
                    error.contains("synthetic comparison worker start refusal")
                })
        );
        assert!(app.workspaces.comparison.notice.is_none());
        assert_eq!(
            serde_json::to_value(&app.workspaces.comparison.draft).unwrap(),
            draft_before
        );
    }

    #[test]
    fn probe_worker_refusal_clears_running_cancel_and_progress_state() {
        let mut app = app_with_active_comparison();

        fail_next_comparison_worker_start_for_test();
        app.start_comparison_probe(ComparisonProbeTarget::SourceA, "source-a.mp4".to_owned());

        assert_start_failure_was_injected();
        assert!(app.workspaces.comparison_tasks.probe_rx.is_none());
        assert!(app.workspaces.comparison_tasks.probe_running.is_none());
        assert!(app.workspaces.comparison_tasks.probe_cancel.is_none());
        assert!(app.workspaces.comparison_tasks.probe_progress.is_none());
        assert!(
            app.workspaces
                .comparison
                .error
                .as_deref()
                .is_some_and(|error| {
                    error.contains("synthetic comparison worker start refusal")
                })
        );
        assert!(app.workspaces.comparison.notice.is_none());
    }

    #[test]
    fn file_dialog_worker_refusal_clears_pending_dialog_state() {
        let mut app = app_with_active_comparison();

        fail_next_comparison_worker_start_for_test();
        app.start_comparison_file_dialog(
            ComparisonProbeTarget::SourceA,
            ComparisonFileDialogAction::Select,
        );

        assert_start_failure_was_injected();
        assert!(app.workspaces.comparison_tasks.file_dialog_rx.is_none());
        assert!(
            app.workspaces
                .comparison_tasks
                .file_dialog_running
                .is_none()
        );
        assert!(
            app.workspaces
                .comparison
                .error
                .as_deref()
                .is_some_and(|error| {
                    error.contains("synthetic comparison worker start refusal")
                })
        );
        assert!(app.workspaces.comparison.notice.is_none());
    }

    #[test]
    fn import_worker_refusal_clears_cancel_and_progress_state() {
        let mut app = app_with_active_comparison();

        fail_next_comparison_worker_start_for_test();
        app.start_comparison_import(
            ComparisonProbeTarget::SourceA,
            PathBuf::from("source-a.mp4"),
        );

        assert_start_failure_was_injected();
        assert!(app.workspaces.comparison_tasks.import_rx.is_none());
        assert!(app.workspaces.comparison_tasks.import_running.is_none());
        assert!(app.workspaces.comparison_tasks.import_cancel.is_none());
        assert!(app.workspaces.comparison_tasks.import_progress.is_none());
        assert!(
            app.workspaces
                .comparison
                .error
                .as_deref()
                .is_some_and(|error| {
                    error.contains("synthetic comparison worker start refusal")
                })
        );
        assert!(app.workspaces.comparison.notice.is_none());
    }

    #[test]
    fn save_worker_refusal_preserves_the_dirty_draft_and_revision() {
        let mut app = app_with_active_comparison();
        app.workspaces.comparison.dirty = true;
        app.workspaces.comparison.draft.hook = "Draft that must survive".to_owned();
        let draft_before = serde_json::to_value(&app.workspaces.comparison.draft).unwrap();
        let revision_before = app.workspaces.comparison.loaded_revision;

        fail_next_comparison_worker_start_for_test();
        app.save_comparison_draft();

        assert_start_failure_was_injected();
        assert!(app.workspaces.comparison_tasks.io_rx.is_none());
        assert!(app.workspaces.comparison_tasks.io_running.is_none());
        assert!(
            app.workspaces
                .comparison
                .error
                .as_deref()
                .is_some_and(|error| {
                    error.contains("synthetic comparison worker start refusal")
                })
        );
        assert!(app.workspaces.comparison.notice.is_none());
        assert!(app.workspaces.comparison.dirty);
        assert_eq!(app.workspaces.comparison.loaded_revision, revision_before);
        assert_eq!(
            serde_json::to_value(&app.workspaces.comparison.draft).unwrap(),
            draft_before
        );
    }

    #[test]
    fn export_worker_refusal_preserves_the_clean_draft_and_revision() {
        let mut app = app_with_active_comparison();
        app.workspaces.comparison.dirty = false;
        app.workspaces.comparison.draft.hook = "Saved draft that must survive".to_owned();
        let draft_before = serde_json::to_value(&app.workspaces.comparison.draft).unwrap();
        let revision_before = app.workspaces.comparison.loaded_revision;

        fail_next_comparison_worker_start_for_test();
        app.export_comparison_plan();

        assert_start_failure_was_injected();
        assert!(app.workspaces.comparison_tasks.io_rx.is_none());
        assert!(app.workspaces.comparison_tasks.io_running.is_none());
        assert!(
            app.workspaces
                .comparison
                .error
                .as_deref()
                .is_some_and(|error| {
                    error.contains("synthetic comparison worker start refusal")
                })
        );
        assert!(app.workspaces.comparison.notice.is_none());
        assert!(!app.workspaces.comparison.dirty);
        assert_eq!(app.workspaces.comparison.loaded_revision, revision_before);
        assert_eq!(
            serde_json::to_value(&app.workspaces.comparison.draft).unwrap(),
            draft_before
        );
    }
}

fn comparison_text_row(ui: &mut egui::Ui, label: &str, value: &mut String) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(label);
        changed |= ui
            .add(egui::TextEdit::singleline(value).desired_width(360.0))
            .changed();
    });
    changed
}

fn comparison_text_area(ui: &mut egui::Ui, label: &str, value: &mut String, height: f32) -> bool {
    ui.label(label);
    ui.add(
        egui::TextEdit::multiline(value)
            .desired_width(f32::INFINITY)
            .desired_rows((height / 20.0).max(2.0) as usize),
    )
    .changed()
}

fn apply_probe_to_source(
    source: &mut crate::comparison::Source,
    probe: &worker::MediaProbe,
    details: Value,
    sha256: &str,
    file_size_bytes: u64,
) {
    if let Some(duration) = probe.duration_seconds {
        source.duration_seconds = Some(duration);
    }
    if let Some(width) = probe.width {
        source.width = Some(width);
    }
    if let Some(height) = probe.height {
        source.height = Some(height);
    }
    source.frame_rate = probe.frame_rate;
    source.sha256 = sha256.to_owned();
    source.file_size_bytes = Some(file_size_bytes);
    source.container_format = probe.container.clone();
    source.video_codec = probe.video_codec.clone();
    source.extra.insert("desktopMediaProbe".to_owned(), details);
}

fn comparison_registry_source_selector(
    ui: &mut egui::Ui,
    id: &'static str,
    source_id: &str,
    source_label: &str,
    placeholder: &'static str,
    matches: &[crate::media::ContentMediaRecord],
) -> Option<crate::media::ContentMediaRecord> {
    let mut selected = None;
    egui::ComboBox::from_id_salt(id)
        .selected_text(if source_id.starts_with("comparison-source-") {
            placeholder
        } else {
            source_label
        })
        .show_ui(ui, |ui| {
            egui::ScrollArea::vertical()
                .max_height(220.0)
                .show(ui, |ui| {
                    for media in matches {
                        let label = format!("{} · {}", media.label, media.media_id);
                        if ui
                            .selectable_label(source_id == media.media_id, label)
                            .clicked()
                        {
                            selected = Some(media.clone());
                        }
                    }
                });
        });
    selected
}

fn comparison_probe_summary(details: &Value) -> String {
    let mut values = Vec::new();
    if let Some(duration) = details.get("durationSeconds").and_then(Value::as_f64) {
        values.push(format!("{duration:.3} s"));
    }
    if let (Some(width), Some(height)) = (
        details.get("width").and_then(Value::as_u64),
        details.get("height").and_then(Value::as_u64),
    ) {
        values.push(format!("{width}×{height}"));
    }
    if let Some(rate) = details.get("frameRate").and_then(Value::as_f64) {
        values.push(format!("{rate:.3} i/s"));
    }
    if let Some(codec) = details.get("videoCodec").and_then(Value::as_str) {
        values.push(format!("vidéo {codec}"));
    }
    if let Some(codecs) = details
        .get("audioCodecs")
        .and_then(Value::as_array)
        .filter(|items| !items.is_empty())
    {
        values.push(format!(
            "audio {}",
            codecs
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if let Some(container) = details.get("container").and_then(Value::as_str) {
        values.push(container.to_owned());
    }
    values.join(" · ")
}

fn comparison_source_editor(
    ui: &mut egui::Ui,
    role: &str,
    source: &mut crate::comparison::Source,
) -> (bool, bool) {
    let mut changed = false;
    let mut duration_changed = false;
    crate::ui_theme::workspace_panel(ui, |ui| {
        ui.heading(format!("Source {role}"));
        changed |= comparison_text_row(ui, "Libellé", &mut source.label);
        changed |= comparison_text_row(ui, "Chemin local", &mut source.local_path);
        changed |= comparison_text_row(ui, "Nom de fichier", &mut source.file_name);
        changed |= comparison_text_row(ui, "URL canonique", &mut source.canonical_url);
        changed |= comparison_text_row(ui, "Identifiant vidéo", &mut source.video_id);
        changed |= comparison_text_row(ui, "Créateur", &mut source.creator);
        changed |= comparison_text_row(ui, "Titre source", &mut source.title);
        changed |= comparison_text_row(ui, "SHA-256", &mut source.sha256);
        ui.horizontal_wrapped(|ui| {
            ui.label("Plateforme");
            egui::ComboBox::from_id_salt(format!("comparison-platform-{role}"))
                .selected_text(&source.platform)
                .show_ui(ui, |ui| {
                    for option in ["TikTok", "Autre"] {
                        changed |= ui
                            .selectable_value(&mut source.platform, option.to_owned(), option)
                            .changed();
                    }
                });
            ui.label("Position");
            egui::ComboBox::from_id_salt(format!("comparison-placement-{role}"))
                .selected_text(if source.placement == "top" {
                    "Haut"
                } else {
                    "Bas"
                })
                .show_ui(ui, |ui| {
                    changed |= ui
                        .selectable_value(&mut source.placement, "top".to_owned(), "Haut")
                        .changed();
                    changed |= ui
                        .selectable_value(&mut source.placement, "bottom".to_owned(), "Bas")
                        .changed();
                });
            ui.label("Statut");
            egui::ComboBox::from_id_salt(format!("comparison-status-{role}"))
                .selected_text(&source.usage_status)
                .show_ui(ui, |ui| {
                    for option in ["à étudier", "étudiée", "utilisée", "publiée"] {
                        changed |= ui
                            .selectable_value(&mut source.usage_status, option.to_owned(), option)
                            .changed();
                    }
                });
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Durée source (s)");
            let mut duration = source.duration_seconds.unwrap_or(0.0);
            if ui
                .add(
                    egui::DragValue::new(&mut duration)
                        .speed(0.1)
                        .range(0.0..=86400.0),
                )
                .changed()
            {
                source.duration_seconds = (duration > 0.0).then_some(duration);
                duration_changed = true;
                changed = true;
            }
            ui.label("Largeur");
            let mut width = source.width.unwrap_or_default();
            if ui
                .add(egui::DragValue::new(&mut width).range(0..=16384))
                .changed()
            {
                source.width = (width > 0).then_some(width);
                changed = true;
            }
            ui.label("Hauteur");
            let mut height = source.height.unwrap_or_default();
            if ui
                .add(egui::DragValue::new(&mut height).range(0..=16384))
                .changed()
            {
                source.height = (height > 0).then_some(height);
                changed = true;
            }
        });
        if let Some(details) = source.extra.get("desktopMediaProbe") {
            ui.small(format!(
                "Mesure FFprobe : {}",
                comparison_probe_summary(details)
            ));
        }
        if let Some(bytes) = source.file_size_bytes {
            ui.small(format!(
                "Empreinte SHA-256 calculée · {:.2} Mio · {}",
                bytes as f64 / 1_048_576.0,
                &source.sha256[..source.sha256.len().min(12)]
            ));
        }
        changed |= comparison_text_area(ui, "Notes de la source", &mut source.notes, 60.0);
    });
    (changed, duration_changed)
}

fn comparison_price_editor(
    ui: &mut egui::Ui,
    role: &str,
    price: &mut crate::comparison::Price,
) -> bool {
    let mut changed = false;
    crate::ui_theme::workspace_panel(ui, |ui| {
        ui.heading(format!("Donnée comparative {role}"));
        ui.horizontal_wrapped(|ui| {
            ui.label("Minimum");
            let mut has_min = price.min.is_some();
            if ui.checkbox(&mut has_min, "défini").changed() {
                price.min = has_min.then_some(0.0);
                changed = true;
            }
            if let Some(value) = &mut price.min {
                changed |= ui
                    .add(
                        egui::DragValue::new(value)
                            .speed(1.0)
                            .range(0.0..=1_000_000_000.0),
                    )
                    .changed();
            }
            ui.label("Maximum");
            let mut has_max = price.max.is_some();
            if ui.checkbox(&mut has_max, "défini").changed() {
                price.max = has_max.then_some(price.min.unwrap_or(0.0));
                changed = true;
            }
            if let Some(value) = &mut price.max {
                changed |= ui
                    .add(
                        egui::DragValue::new(value)
                            .speed(1.0)
                            .range(0.0..=1_000_000_000.0),
                    )
                    .changed();
            }
        });
        changed |= comparison_text_row(ui, "Devise", &mut price.currency);
        changed |= comparison_text_row(ui, "Région", &mut price.region);
        ui.horizontal(|ui| {
            ui.label("Confiance");
            egui::ComboBox::from_id_salt(format!("comparison-confidence-{role}"))
                .selected_text(&price.confidence)
                .show_ui(ui, |ui| {
                    for option in ["inconnue", "faible", "moyenne", "élevée"] {
                        changed |= ui
                            .selectable_value(&mut price.confidence, option.to_owned(), option)
                            .changed();
                    }
                });
        });
        changed |= comparison_text_area(ui, "Hypothèses", &mut price.assumptions, 56.0);
        changed |= comparison_text_area(ui, "Inclus", &mut price.includes, 48.0);
        changed |= comparison_text_area(ui, "Exclus", &mut price.excludes, 48.0);
    });
    changed
}

fn comparison_audio_editor(
    ui: &mut egui::Ui,
    label: &str,
    enabled: &mut bool,
    path: &mut String,
    file_name: &mut String,
    duration: &mut Option<f64>,
    start: Option<&mut f64>,
    volume: Option<&mut f64>,
    fade_in: Option<&mut f64>,
    fade_out: Option<&mut f64>,
    notes: &mut String,
) -> bool {
    let mut changed = false;
    crate::ui_theme::workspace_panel(ui, |ui| {
        ui.horizontal(|ui| {
            ui.heading(label);
            changed |= ui.checkbox(enabled, "Actif").changed();
        });
        changed |= comparison_text_row(ui, "Chemin local", path);
        changed |= comparison_text_row(ui, "Nom de fichier", file_name);
        ui.horizontal_wrapped(|ui| {
            ui.label("Durée (s)");
            let mut seconds = duration.unwrap_or(0.0);
            if ui
                .add(
                    egui::DragValue::new(&mut seconds)
                        .speed(0.1)
                        .range(0.0..=86400.0),
                )
                .changed()
            {
                *duration = (seconds > 0.0).then_some(seconds);
                changed = true;
            }
            if let Some(value) = start {
                ui.label("Début");
                changed |= ui
                    .add(egui::DragValue::new(value).speed(0.1).range(0.0..=86400.0))
                    .changed();
            }
            if let Some(value) = volume {
                ui.label("Volume");
                changed |= ui
                    .add(egui::DragValue::new(value).speed(0.01).range(0.0..=2.0))
                    .changed();
            }
            if let Some(value) = fade_in {
                ui.label("Fondu entrée");
                changed |= ui
                    .add(egui::DragValue::new(value).speed(0.05).range(0.0..=30.0))
                    .changed();
            }
            if let Some(value) = fade_out {
                ui.label("Fondu sortie");
                changed |= ui
                    .add(egui::DragValue::new(value).speed(0.05).range(0.0..=30.0))
                    .changed();
            }
        });
        changed |= comparison_text_area(ui, "Notes", notes, 56.0);
    });
    changed
}

pub(super) fn comparison_preview_artifact_record(
    project_id: &str,
    target: ComparisonProbeTarget,
    file_name: &str,
    local_path: &str,
    sha256: &str,
    duration_seconds: Option<f64>,
) -> Result<ArtifactRecord, String> {
    if target == ComparisonProbeTarget::Audio {
        return Err("Utilise la préécoute audio pour une piste audio de comparaison.".into());
    }
    if project_id.trim().is_empty() || project_id == "desktop-global" {
        return Err(
            "Un projectId natif actif est obligatoire pour prévisualiser une source comparative."
                .into(),
        );
    }
    if local_path.trim().is_empty() {
        return Err(format!(
            "Sélectionne et importe la {} dans Desktop avant son aperçu.",
            target.label()
        ));
    }
    if sha256.len() != 64 || !sha256.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(format!(
            "La {} doit être importée ou mesurée pour obtenir un SHA-256 valide avant son aperçu.",
            target.label()
        ));
    }
    let path = PathBuf::from(local_path);
    if !path.is_absolute() {
        return Err("Le média de comparaison n’a pas un chemin absolu Desktop vérifiable.".into());
    }
    Ok(ArtifactRecord {
        artifact_id: format!("comparison-preview-{}-{}", target.key(), &sha256[..16]),
        project_id: project_id.to_owned(),
        tool_id: "comparison-preview".to_owned(),
        kind: "preview".to_owned(),
        name: if file_name.trim().is_empty() {
            target.label().to_owned()
        } else {
            file_name.to_owned()
        },
        mime_type: "video/*".to_owned(),
        storage_ref: local_path.to_owned(),
        sha256: sha256.to_owned(),
        prompt: None,
        metadata: json!({"durationSeconds":duration_seconds,"target":target.key()}),
        created_at_ms: 0,
        updated_at_ms: 0,
    })
}

pub(super) fn comparison_audio_preview_artifact_record(
    project_id: &str,
    file_name: &str,
    local_path: &str,
    sha256: &str,
    duration_seconds: Option<f64>,
) -> Result<ArtifactRecord, String> {
    if project_id.trim().is_empty() || project_id == "desktop-global" {
        return Err("Un projectId natif actif est obligatoire pour préécouter l’audio.".into());
    }
    if local_path.trim().is_empty() || !PathBuf::from(local_path).is_absolute() {
        return Err(
            "Sélectionne et importe l’audio dans Desktop avant son écoute intégrée.".into(),
        );
    }
    if sha256.len() != 64 || !sha256.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("L’audio doit être importé ou mesuré pour obtenir un SHA-256 valide.".into());
    }
    Ok(ArtifactRecord {
        artifact_id: format!("comparison-audio-preview-{}", &sha256[..16]),
        project_id: project_id.to_owned(),
        tool_id: "comparison-audio-preview".to_owned(),
        kind: "preview".to_owned(),
        name: if file_name.trim().is_empty() {
            "Audio de comparaison".to_owned()
        } else {
            file_name.to_owned()
        },
        mime_type: "audio/*".to_owned(),
        storage_ref: local_path.to_owned(),
        sha256: sha256.to_owned(),
        prompt: None,
        metadata: json!({"durationSeconds":duration_seconds,"target":"audio"}),
        created_at_ms: 0,
        updated_at_ms: 0,
    })
}

pub(super) fn comparison_audio_preview_matches(
    active_project_id: &str,
    loaded_project_id: &str,
    current_path: &str,
    current_sha256: &str,
    preview_project_id: &str,
    preview_path: &str,
    preview_sha256: &str,
) -> bool {
    !preview_path.is_empty()
        && active_project_id == preview_project_id
        && loaded_project_id == active_project_id
        && current_path == preview_path
        && current_sha256.eq_ignore_ascii_case(preview_sha256)
}

pub(super) fn assign_comparison_registry_media(
    source: &mut crate::comparison::Source,
    media: &crate::media::ContentMediaRecord,
) {
    source.source_id = media.media_id.clone();
    source.label = media.label.clone();
    let path = PathBuf::from(&media.source_ref);
    source.local_path = if path.is_absolute() {
        path.display().to_string()
    } else {
        String::new()
    };
    source.file_name = if path.is_absolute() {
        path.file_name()
            .and_then(|name| name.to_str())
            .filter(|name| !name.is_empty())
            .unwrap_or(&media.label)
            .to_owned()
    } else {
        media.label.clone()
    };
    source.sha256.clear();
    source.duration_seconds = None;
    source.width = None;
    source.height = None;
    source.frame_rate = None;
    source.file_size_bytes = None;
    source.container_format = None;
    source.video_codec = None;
    source.extra.remove("desktopMediaProbe");
    source.extra.insert(
        "mediaRegistryId".to_owned(),
        Value::String(media.media_id.clone()),
    );
}

impl TrackContentApp {
    pub(super) fn comparison_audio_preview_is_current(&self) -> bool {
        let (Some(storage_ref), Some(sha256)) = (
            self.workspaces
                .comparison_tasks
                .audio_preview_ref
                .as_deref(),
            self.workspaces
                .comparison_tasks
                .audio_preview_sha256
                .as_deref(),
        ) else {
            return false;
        };
        comparison_audio_preview_matches(
            &self.shell.project_id,
            &self.workspaces.comparison.loaded_project_id,
            &self.workspaces.comparison.draft.audio.local_path,
            &self.workspaces.comparison.draft.audio.sha256,
            &self.workspaces.comparison_tasks.audio_preview_project_id,
            storage_ref,
            sha256,
        )
    }

    fn invalidate_stale_comparison_audio_preview(&mut self) {
        if self.workspaces.comparison_tasks.audio_preview_ref.is_some()
            && !self.comparison_audio_preview_is_current()
        {
            if let Err(error) = self.close_artifact_audio_preview() {
                self.workspaces.comparison.error = Some(error);
            }
        }
    }

    fn start_comparison_audio_preview(&mut self) {
        let project_id = self.workspaces.comparison.loaded_project_id.clone();
        if project_id.is_empty() || project_id != self.shell.project_id {
            self.workspaces.comparison.error = Some(
                "Charge le projet actif avant de préécouter l’audio de comparaison.".to_owned(),
            );
            return;
        }
        let storage_ref = self.workspaces.comparison.draft.audio.local_path.clone();
        let sha256 = self.workspaces.comparison.draft.audio.sha256.clone();
        let audio = match comparison_audio_preview_artifact_record(
            &project_id,
            &self.workspaces.comparison.draft.audio.file_name,
            &storage_ref,
            &sha256,
            self.workspaces.comparison.draft.audio.duration_seconds,
        ) {
            Ok(audio) => audio,
            Err(error) => {
                self.workspaces.comparison.error = Some(error);
                return;
            }
        };
        if let Err(error) = local_desktop_artifact_path(&audio.storage_ref) {
            self.workspaces.comparison.error = Some(format!(
                "L’écoute intégrée exige une copie audio gérée par Desktop : {error}"
            ));
            return;
        }
        self.start_artifact_audio_preview(
            audio.name,
            audio.storage_ref.clone(),
            audio.sha256.clone(),
        );
        if self.artifacts.audio_preview_loading {
            self.workspaces.comparison_tasks.audio_preview_project_id = project_id;
            self.workspaces.comparison_tasks.audio_preview_ref = Some(storage_ref);
            self.workspaces.comparison_tasks.audio_preview_sha256 = Some(sha256);
            self.workspaces.comparison.notice =
                Some("Vérification SHA-256 puis préparation de l’écoute audio…".to_owned());
            self.workspaces.comparison.error = None;
        }
    }

    fn ensure_comparison_loaded(&mut self) {
        if self.shell.project_id.trim().is_empty() {
            self.workspaces.comparison.error =
                Some("Sélectionne un projet natif pour préparer une comparaison.".to_owned());
            return;
        }
        if self.workspaces.comparison.loaded_project_id == self.shell.project_id {
            return;
        }
        if self.workspaces.comparison.dirty
            && !self.workspaces.comparison.loaded_project_id.is_empty()
        {
            self.workspaces.comparison.error = Some(format!(
                "La comparaison non enregistrée appartient à {}; enregistre-la ou recharge explicitement le projet actif.",
                self.workspaces.comparison.loaded_project_id
            ));
            return;
        }
        let project_id = self.shell.project_id.clone();
        if self
            .workspaces
            .comparison_tasks
            .loading_project_id
            .as_deref()
            == Some(&project_id)
            || self
                .workspaces
                .comparison_tasks
                .load_failed_project_id
                .as_deref()
                == Some(&project_id)
        {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        self.workspaces.comparison.notice = Some(format!(
            "Chargement de la comparaison du projet {project_id}…"
        ));
        self.workspaces.comparison.error = None;
        let worker_project_id = project_id.clone();
        let worker = spawn_comparison_worker("comparison-load", move || {
            let result = Database::open().and_then(|database| {
                let (revision, content) = database.load_project_revision(&worker_project_id)?;
                let artifacts = database.list_artifacts(&worker_project_id)?;
                Ok((revision, content, artifacts))
            });
            let _ = sender.send(ComparisonLoadMessage::Finished {
                project_id: worker_project_id,
                result,
            });
        });
        match worker {
            Ok(_) => {
                self.workspaces.comparison_tasks.loading_project_id = Some(project_id.clone());
                self.workspaces.comparison_tasks.load_failed_project_id = None;
                self.workspaces.comparison_tasks.load_rx = Some(receiver);
            }
            Err(error) => {
                self.workspaces.comparison_tasks.loading_project_id = None;
                self.workspaces.comparison_tasks.load_failed_project_id = Some(project_id.clone());
                self.workspaces.comparison_tasks.load_rx = None;
                self.workspaces.comparison.error = Some(format!(
                    "Impossible de démarrer le chargement de la comparaison pour {project_id} : {error}"
                ));
                self.workspaces.comparison.notice = None;
            }
        }
    }

    pub(super) fn poll_comparison_load(&mut self, ctx: &egui::Context) {
        let Some(receiver) = self.workspaces.comparison_tasks.load_rx.take() else {
            return;
        };
        match receiver.try_recv() {
            Ok(ComparisonLoadMessage::Finished { project_id, result }) => {
                self.workspaces.comparison_tasks.loading_project_id = None;
                if project_id != self.shell.project_id {
                    return;
                }
                match result {
                    Ok((revision, content, artifacts)) => {
                        let draft = match content
                            .get("comparison")
                            .filter(|value| value.is_object())
                        {
                            Some(value) => {
                                match serde_json::from_value::<crate::comparison::Draft>(
                                    value.clone(),
                                ) {
                                    Ok(draft) => draft,
                                    Err(error) => {
                                        self.workspaces.comparison_tasks.load_failed_project_id =
                                            Some(project_id);
                                        self.workspaces.comparison.error = Some(format!(
                                            "La fiche de comparaison existante est illisible et reste intacte : {error}"
                                        ));
                                        return;
                                    }
                                }
                            }
                            _ => crate::comparison::Draft::default(),
                        };
                        self.workspaces.comparison_tasks.load_failed_project_id = None;
                        self.workspaces.comparison = crate::comparison::Workspace {
                            draft,
                            loaded_project_id: project_id,
                            loaded_revision: revision,
                            dirty: false,
                            error: None,
                            notice: Some(format!("Fiche chargée depuis la révision {revision}.")),
                            artifacts: artifacts
                                .into_iter()
                                .filter(|artifact| artifact.tool_id == "comparison")
                                .collect(),
                            preview: None,
                        };
                    }
                    Err(error) => {
                        self.workspaces.comparison_tasks.load_failed_project_id = Some(project_id);
                        self.workspaces.comparison.error = Some(error);
                    }
                }
            }
            Err(TryRecvError::Empty) => {
                self.workspaces.comparison_tasks.load_rx = Some(receiver);
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
            Err(TryRecvError::Disconnected) => {
                if let Some(project_id) = self.workspaces.comparison_tasks.loading_project_id.take()
                    && project_id == self.shell.project_id
                {
                    self.workspaces.comparison_tasks.load_failed_project_id = Some(project_id);
                    self.workspaces.comparison.error = Some(
                        "Le chargement du projet s’est interrompu avant son résultat.".to_owned(),
                    );
                }
            }
        }
    }

    fn start_comparison_preview(&mut self, target: ComparisonProbeTarget) {
        if self.workspaces.comparison.loaded_project_id.is_empty()
            || self.workspaces.comparison.loaded_project_id != self.shell.project_id
        {
            self.workspaces.comparison.error = Some(
                "Charge le projet actif avant de prévisualiser une source comparative.".into(),
            );
            return;
        }
        let (file_name, local_path, sha256, duration_seconds) = match target {
            ComparisonProbeTarget::SourceA => (
                self.workspaces.comparison.draft.source_a.file_name.as_str(),
                self.workspaces
                    .comparison
                    .draft
                    .source_a
                    .local_path
                    .as_str(),
                self.workspaces.comparison.draft.source_a.sha256.as_str(),
                self.workspaces.comparison.draft.source_a.duration_seconds,
            ),
            ComparisonProbeTarget::SourceB => (
                self.workspaces.comparison.draft.source_b.file_name.as_str(),
                self.workspaces
                    .comparison
                    .draft
                    .source_b
                    .local_path
                    .as_str(),
                self.workspaces.comparison.draft.source_b.sha256.as_str(),
                self.workspaces.comparison.draft.source_b.duration_seconds,
            ),
            ComparisonProbeTarget::Intro => (
                self.workspaces
                    .comparison
                    .draft
                    .intro_motion
                    .file_name
                    .as_str(),
                self.workspaces
                    .comparison
                    .draft
                    .intro_motion
                    .local_path
                    .as_str(),
                self.workspaces
                    .comparison
                    .draft
                    .intro_motion
                    .sha256
                    .as_str(),
                self.workspaces
                    .comparison
                    .draft
                    .intro_motion
                    .duration_seconds,
            ),
            ComparisonProbeTarget::Audio => {
                self.workspaces.comparison.error =
                    Some("L’aperçu vidéo ne peut pas ouvrir une piste audio.".into());
                return;
            }
        };
        let artifact = match comparison_preview_artifact_record(
            &self.shell.project_id,
            target,
            file_name,
            local_path,
            sha256,
            duration_seconds,
        ) {
            Ok(artifact) => artifact,
            Err(error) => {
                self.workspaces.comparison.error = Some(error);
                return;
            }
        };
        if let Err(error) = self.close_artifact_audio_preview() {
            self.workspaces.comparison.error = Some(error);
            return;
        }
        self.stop_artifact_video_player();
        self.workspaces.comparison_tasks.preview_ref = None;
        self.artifacts.video_preview_name = None;
        self.artifacts.video_preview_project_id.clear();
        if self.start_artifact_job(&artifact, ArtifactAction::Video) {
            self.workspaces.comparison_tasks.preview_pending =
                Some((self.shell.project_id.clone(), target, artifact.storage_ref));
            self.workspaces.comparison.notice = Some(format!(
                "Vérification SHA-256 puis préparation de l’aperçu de la {}…",
                target.label()
            ));
            self.workspaces.comparison.error = None;
        } else if let Some(Err(reason)) = &self.artifacts.job_status {
            self.workspaces.comparison.error = Some(format!(
                "Aperçu de la {} impossible : {reason}",
                target.label()
            ));
        }
    }

    pub(super) fn comparison_preview_is_current(
        &self,
        project_id: &str,
        target: ComparisonProbeTarget,
        storage_ref: &str,
    ) -> bool {
        if self.shell.project_id != project_id
            || self.workspaces.comparison.loaded_project_id != project_id
        {
            return false;
        }
        let current_path = match target {
            ComparisonProbeTarget::SourceA => self
                .workspaces
                .comparison
                .draft
                .source_a
                .local_path
                .as_str(),
            ComparisonProbeTarget::SourceB => self
                .workspaces
                .comparison
                .draft
                .source_b
                .local_path
                .as_str(),
            ComparisonProbeTarget::Intro => self
                .workspaces
                .comparison
                .draft
                .intro_motion
                .local_path
                .as_str(),
            ComparisonProbeTarget::Audio => return false,
        };
        current_path == storage_ref
    }

    fn invalidate_stale_comparison_preview(&mut self) {
        let pending_is_stale = self
            .workspaces
            .comparison_tasks
            .preview_pending
            .as_ref()
            .is_some_and(|(project_id, target, storage_ref)| {
                !self.comparison_preview_is_current(project_id, *target, storage_ref)
            });
        if pending_is_stale {
            self.artifacts.jobs.cancel();
            self.workspaces.comparison_tasks.preview_pending = None;
        }
        let loaded_is_stale = self
            .workspaces
            .comparison_tasks
            .preview_ref
            .as_ref()
            .is_some_and(|storage_ref| {
                self.workspaces.comparison.loaded_project_id != self.shell.project_id
                    || self.workspaces.comparison.draft.source_a.local_path != *storage_ref
                        && self.workspaces.comparison.draft.source_b.local_path != *storage_ref
                        && self.workspaces.comparison.draft.intro_motion.local_path != *storage_ref
            });
        if loaded_is_stale {
            self.stop_artifact_video_player();
            self.workspaces.comparison_tasks.preview_ref = None;
            self.artifacts.video_preview_name = None;
            self.artifacts.video_preview_project_id.clear();
        }
    }

    fn start_comparison_probe(&mut self, target: ComparisonProbeTarget, path: String) {
        if self.workspaces.comparison_tasks.probe_running.is_some()
            || self.workspaces.comparison_tasks.import_running.is_some()
        {
            return;
        }
        let path = path.trim().to_owned();
        if path.is_empty() {
            self.workspaces.comparison.error = Some(format!(
                "Sélectionne le fichier de {} avant de mesurer ses médias.",
                target.label()
            ));
            return;
        }
        let project_id = self.workspaces.comparison.loaded_project_id.clone();
        if project_id.is_empty() || project_id != self.shell.project_id {
            self.workspaces.comparison.error = Some(
                "Charge le projet actif avant d’inspecter un média de comparaison.".to_owned(),
            );
            return;
        }
        let draft_id = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == project_id)
            .and_then(|project| project.draft_id.clone());
        let path_buf = PathBuf::from(&path);
        let Some(generation) = self
            .workspaces
            .comparison_tasks
            .probe_generation
            .checked_add(1)
        else {
            self.workspaces.comparison.error = Some(
                "Le compteur d’inspections médias a atteint sa limite; redémarre l’application pour continuer."
                    .to_owned(),
            );
            return;
        };
        self.workspaces.comparison_tasks.probe_generation = generation;
        let started_at_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
            .unwrap_or_default();
        let (sender, receiver) = mpsc::channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        let worker_cancelled = Arc::clone(&cancelled);
        self.workspaces.comparison_tasks.probe_running = Some((
            project_id.clone(),
            target,
            path.clone(),
            path_buf.clone(),
            started_at_ms,
        ));
        self.workspaces.comparison_tasks.probe_rx = Some(receiver);
        self.workspaces.comparison_tasks.probe_cancel = Some(cancelled);
        self.workspaces.comparison_tasks.probe_progress = Some((0, 0));
        self.workspaces.comparison.notice = Some(format!(
            "FFprobe mesure {}, puis calcule SHA-256 en arrière-plan…",
            target.label()
        ));
        self.workspaces.comparison.error = None;
        let target_label = target.label().to_owned();
        let worker = spawn_comparison_worker("comparison-probe", move || {
            let progress_sender = sender.clone();
            let result = (|| {
                let probe = worker::inspect_media_file_cancellable(&path_buf, &worker_cancelled)
                    .map_err(|error| {
                        ComparisonTaskError::from_media_inspection_error(
                            error,
                            worker_cancelled.load(Ordering::Relaxed),
                        )
                    })?;
                if worker_cancelled.load(Ordering::Relaxed) {
                    return Err(ComparisonTaskError::CancelledProbe(
                        "Inspection annulée à la demande de l’utilisateur.".to_owned(),
                    ));
                }
                let compatible = match target {
                    ComparisonProbeTarget::SourceA
                    | ComparisonProbeTarget::SourceB
                    | ComparisonProbeTarget::Intro => probe.has_video,
                    ComparisonProbeTarget::Audio => probe.has_audio,
                };
                if !compatible {
                    return Err(ComparisonTaskError::MediaProbe(format!(
                        "FFprobe n’a trouvé aucune piste {} dans {}.",
                        if matches!(target, ComparisonProbeTarget::Audio) {
                            "audio"
                        } else {
                            "vidéo"
                        },
                        path
                    )));
                }
                let (sha256, size) = crate::comparison::sha256_file(
                    &path_buf,
                    &worker_cancelled,
                    |read_bytes, total_bytes| {
                        let _ = progress_sender.send(ComparisonProbeMessage::Progress {
                            read_bytes,
                            total_bytes,
                        });
                    },
                )
                .map_err(|message| {
                    ComparisonTaskError::from_probe_message(
                        message,
                        worker_cancelled.load(Ordering::Relaxed),
                    )
                })?;
                Ok((probe, sha256, size))
            })();
            let operation = Self::comparison_probe_operation(
                &project_id,
                draft_id,
                target,
                &path,
                started_at_ms,
                &result,
            );
            let history_result = Database::open()
                .and_then(|mut database| database.save_operation_record(&operation));
            let _ = sender.send(ComparisonProbeMessage::Finished((
                project_id,
                target,
                path,
                path_buf,
                started_at_ms,
                result,
                history_result,
                generation,
            )));
        });
        if let Err(error) = worker {
            self.workspaces.comparison_tasks.probe_rx = None;
            self.workspaces.comparison_tasks.probe_running = None;
            self.workspaces.comparison_tasks.probe_cancel = None;
            self.workspaces.comparison_tasks.probe_progress = None;
            self.workspaces.comparison.error = Some(format!(
                "Impossible de démarrer l’inspection {} en arrière-plan : {error}",
                target_label
            ));
            self.workspaces.comparison.notice = None;
        }
    }

    fn comparison_target_path(&self, target: ComparisonProbeTarget) -> &str {
        match target {
            ComparisonProbeTarget::SourceA => &self.workspaces.comparison.draft.source_a.local_path,
            ComparisonProbeTarget::SourceB => &self.workspaces.comparison.draft.source_b.local_path,
            ComparisonProbeTarget::Audio => &self.workspaces.comparison.draft.audio.local_path,
            ComparisonProbeTarget::Intro => {
                &self.workspaces.comparison.draft.intro_motion.local_path
            }
        }
    }

    fn start_comparison_file_dialog(
        &mut self,
        target: ComparisonProbeTarget,
        action: ComparisonFileDialogAction,
    ) {
        if self
            .workspaces
            .comparison_tasks
            .file_dialog_running
            .is_some()
        {
            return;
        }
        let project_id = self.workspaces.comparison.loaded_project_id.clone();
        if project_id != self.shell.project_id {
            self.workspaces.comparison.error =
                Some("Charge le brouillon du projet actif avant de choisir un média.".to_owned());
            return;
        }
        let (title, filter, extensions): (&str, &str, &[&str]) = match (action, target) {
            (ComparisonFileDialogAction::Select, ComparisonProbeTarget::SourceA) => (
                "Sélectionner la vidéo A",
                "Vidéos",
                &["mp4", "mov", "m4v", "mkv", "webm", "avi"],
            ),
            (ComparisonFileDialogAction::Select, ComparisonProbeTarget::SourceB) => (
                "Sélectionner la vidéo B",
                "Vidéos",
                &["mp4", "mov", "m4v", "mkv", "webm", "avi"],
            ),
            (ComparisonFileDialogAction::Import, ComparisonProbeTarget::SourceA) => (
                "Importer la source A dans Desktop",
                "Vidéos",
                &["mp4", "mov", "m4v", "mkv", "webm", "avi"],
            ),
            (ComparisonFileDialogAction::Import, ComparisonProbeTarget::SourceB) => (
                "Importer la source B dans Desktop",
                "Vidéos",
                &["mp4", "mov", "m4v", "mkv", "webm", "avi"],
            ),
            (ComparisonFileDialogAction::Select, ComparisonProbeTarget::Audio) => (
                "Sélectionner la piste audio",
                "Audio",
                &["wav", "mp3", "m4a", "flac", "ogg", "opus", "aac", "webm"],
            ),
            (ComparisonFileDialogAction::Import, ComparisonProbeTarget::Audio) => (
                "Importer l’audio dans Desktop",
                "Audio",
                &["wav", "mp3", "m4a", "flac", "ogg", "opus", "aac", "webm"],
            ),
            (ComparisonFileDialogAction::Select, ComparisonProbeTarget::Intro) => (
                "Sélectionner l’intro motion",
                "Vidéos",
                &["mp4", "mov", "m4v", "mkv", "webm", "avi"],
            ),
            (ComparisonFileDialogAction::Import, ComparisonProbeTarget::Intro) => (
                "Importer l’intro motion dans Desktop",
                "Vidéos",
                &["mp4", "mov", "m4v", "mkv", "webm", "avi"],
            ),
        };
        let dialog = rfd::AsyncFileDialog::new()
            .set_title(title)
            .add_filter(filter, extensions)
            .pick_file();
        let generation = self
            .workspaces
            .comparison_tasks
            .file_dialog_generation
            .wrapping_add(1);
        self.workspaces.comparison_tasks.file_dialog_generation = generation;
        let (sender, receiver) = mpsc::channel();
        self.workspaces.comparison_tasks.file_dialog_rx = Some(receiver);
        self.workspaces.comparison_tasks.file_dialog_running =
            Some((generation, project_id.clone(), target, action));
        self.workspaces.comparison.notice =
            Some(format!("Sélection du média pour {}…", target.label()));
        self.workspaces.comparison.error = None;
        let worker =
            spawn_comparison_worker(format!("comparison-file-dialog-{generation}"), move || {
                let path =
                    super::block_on_file_dialog(dialog).map(|file| file.path().to_path_buf());
                let _ = sender.send(ComparisonFileDialogMessage::Finished {
                    generation,
                    project_id,
                    target,
                    action,
                    path,
                });
            });
        if let Err(error) = worker {
            self.workspaces.comparison_tasks.file_dialog_rx = None;
            self.workspaces.comparison_tasks.file_dialog_running = None;
            self.workspaces.comparison.error = Some(format!(
                "Impossible de démarrer le sélecteur de fichier : {error}"
            ));
            self.workspaces.comparison.notice = None;
        }
    }

    pub(super) fn poll_comparison_file_dialog(&mut self, ctx: &egui::Context) {
        let Some(receiver) = self.workspaces.comparison_tasks.file_dialog_rx.take() else {
            return;
        };
        match receiver.try_recv() {
            Ok(ComparisonFileDialogMessage::Finished {
                generation,
                project_id,
                target,
                action,
                path,
            }) => {
                let expected = self.workspaces.comparison_tasks.file_dialog_running.take();
                let matches_request = expected.is_some_and(
                    |(expected_generation, expected_project, expected_target, expected_action)| {
                        expected_generation == generation
                            && expected_project == project_id
                            && expected_target == target
                            && expected_action == action
                    },
                );
                if !matches_request
                    || self.shell.project_id != project_id
                    || self.workspaces.comparison.loaded_project_id != project_id
                {
                    return;
                }
                if let Some(path) = path {
                    match action {
                        ComparisonFileDialogAction::Select => {
                            self.apply_comparison_file_selection(target, &path);
                        }
                        ComparisonFileDialogAction::Import => {
                            self.start_comparison_import(target, path);
                        }
                    }
                } else {
                    self.workspaces.comparison.notice =
                        Some("Sélection de média annulée.".to_owned());
                }
            }
            Err(TryRecvError::Empty) => {
                self.workspaces.comparison_tasks.file_dialog_rx = Some(receiver);
                ctx.request_repaint_after(std::time::Duration::from_millis(50));
            }
            Err(TryRecvError::Disconnected) => {
                self.workspaces.comparison_tasks.file_dialog_running = None;
                self.workspaces.comparison.error = Some(
                    "Le sélecteur de fichier s’est arrêté sans transmettre de résultat.".to_owned(),
                );
            }
        }
    }

    fn apply_comparison_file_selection(&mut self, target: ComparisonProbeTarget, path: &PathBuf) {
        let file_name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
            .to_owned();
        let local_path = path.display().to_string();
        match target {
            ComparisonProbeTarget::SourceA | ComparisonProbeTarget::SourceB => {
                let source = if target == ComparisonProbeTarget::SourceA {
                    &mut self.workspaces.comparison.draft.source_a
                } else {
                    &mut self.workspaces.comparison.draft.source_b
                };
                source.local_path = local_path;
                source.file_name = file_name;
                source.sha256.clear();
                source.duration_seconds = None;
                source.width = None;
                source.height = None;
                source.frame_rate = None;
                source.file_size_bytes = None;
                source.container_format = None;
                source.video_codec = None;
                source.extra.remove("desktopMediaProbe");
            }
            ComparisonProbeTarget::Audio => {
                let audio = &mut self.workspaces.comparison.draft.audio;
                audio.local_path = local_path;
                audio.file_name = file_name;
                audio.duration_seconds = None;
                audio.sha256.clear();
                audio.file_size_bytes = None;
                audio.container_format = None;
                audio.audio_codecs.clear();
                audio.extra.remove("desktopMediaProbe");
                audio.enabled = true;
            }
            ComparisonProbeTarget::Intro => {
                let intro = &mut self.workspaces.comparison.draft.intro_motion;
                intro.local_path = local_path;
                intro.file_name = file_name;
                intro.duration_seconds = None;
                intro.width = None;
                intro.height = None;
                intro.frame_rate = None;
                intro.sha256.clear();
                intro.file_size_bytes = None;
                intro.container_format = None;
                intro.video_codec = None;
                intro.extra.remove("desktopMediaProbe");
                intro.enabled = true;
            }
        }
        self.workspaces.comparison.draft.updated_at = crate::media::now_iso8601();
        self.workspaces.comparison.draft.plan_status = "brouillon".to_owned();
        self.workspaces.comparison.dirty = true;
        self.workspaces.comparison.preview = None;
        self.workspaces.comparison.notice = Some(format!(
            "{} sélectionné. Lance FFprobe pour valider les pistes et calculer son empreinte.",
            target.label()
        ));
        self.workspaces.comparison.error = None;
    }

    fn start_comparison_import(&mut self, target: ComparisonProbeTarget, source: PathBuf) {
        if self.workspaces.comparison_tasks.import_running.is_some()
            || self.workspaces.comparison_tasks.probe_running.is_some()
        {
            return;
        }
        let project_id = self.workspaces.comparison.loaded_project_id.clone();
        if project_id.is_empty()
            || project_id != self.shell.project_id
            || self.workspaces.comparison.loaded_revision < 1
        {
            self.workspaces.comparison.error =
                Some("Charge une fiche du projet actif avant d’importer ses médias.".to_owned());
            return;
        }
        let draft_id = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == project_id)
            .and_then(|project| project.draft_id.clone());
        let expected_selected_path = self.comparison_target_path(target).to_owned();
        let expected_revision = self.workspaces.comparison.loaded_revision;
        let Some(generation) = self
            .workspaces
            .comparison_tasks
            .import_generation
            .checked_add(1)
        else {
            self.workspaces.comparison.error = Some(
                "Le compteur d’imports médias a atteint sa limite; redémarre l’application pour continuer."
                    .to_owned(),
            );
            return;
        };
        self.workspaces.comparison_tasks.import_generation = generation;
        let started_at_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
            .unwrap_or_default();
        let (sender, receiver) = mpsc::channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        let worker_cancelled = Arc::clone(&cancelled);
        self.workspaces.comparison_tasks.import_running = Some((
            project_id.clone(),
            target,
            source.clone(),
            expected_selected_path.clone(),
            expected_revision,
            started_at_ms,
        ));
        self.workspaces.comparison_tasks.import_rx = Some(receiver);
        self.workspaces.comparison_tasks.import_cancel = Some(cancelled);
        self.workspaces.comparison_tasks.import_progress = Some((0, 0));
        self.workspaces.comparison.notice = Some(format!(
            "Copie de {} dans le stockage Desktop, puis vérification FFprobe et SHA-256…",
            target.label()
        ));
        self.workspaces.comparison.error = None;
        let target_label = target.label().to_owned();
        let worker = spawn_comparison_worker("comparison-import", move || {
            let progress_sender = sender.clone();
            let (operation_source, result) =
                match (crate::desktop_data::root(), source.canonicalize()) {
                    (Ok(desktop_root), Ok(resolved_source)) => {
                        let result = crate::comparison::import_media_to_desktop(
                        &resolved_source,
                        &desktop_root,
                        &project_id,
                        target.media_kind(),
                        &worker_cancelled,
                        |copied_bytes, total_bytes| {
                            let _ = progress_sender.send(ComparisonImportMessage::Progress {
                                copied_bytes,
                                total_bytes,
                            });
                        },
                    )
                    .map_err(|message| {
                        ComparisonTaskError::from_import_message(
                            message,
                            worker_cancelled.load(Ordering::Relaxed),
                        )
                    })
                    .and_then(|media| {
                if worker_cancelled.load(Ordering::Relaxed) {
                    let cleanup =
                        crate::comparison::remove_imported_media_if_created(&media, &desktop_root)
                            .err();
                    return Err(ComparisonTaskError::CancelledImport(format!(
                        "Import de média annulé.{}",
                        cleanup
                            .map(|error| format!(" Nettoyage incomplet : {error}"))
                            .unwrap_or_default()
                    )));
                }
                match worker::inspect_media_file_cancellable(&media.path, &worker_cancelled) {
                    Ok(probe) => {
                        let compatible = match target {
                            ComparisonProbeTarget::Audio => probe.has_audio,
                            _ => probe.has_video,
                        };
                        if !compatible {
                            let cleanup = crate::comparison::remove_imported_media_if_created(
                                &media,
                                &desktop_root,
                            )
                            .err();
                            return Err(ComparisonTaskError::MediaProbe(format!(
                                "FFprobe n’a trouvé aucune piste {} dans le média importé.{}",
                                target.media_kind(),
                                cleanup
                                    .map(|error| format!(" Nettoyage incomplet : {error}"))
                                    .unwrap_or_default()
                            )));
                        }
                        if worker_cancelled.load(Ordering::Relaxed) {
                            let cleanup = crate::comparison::remove_imported_media_if_created(
                                &media,
                                &desktop_root,
                            )
                            .err();
                            return Err(ComparisonTaskError::CancelledImport(format!(
                                "Import de média annulé après le contrôle FFprobe.{}",
                                cleanup
                                    .map(|error| format!(" Nettoyage incomplet : {error}"))
                                    .unwrap_or_default()
                            )));
                        }
                        Ok((media, probe))
                    }
                    Err(error) => {
                        let cleanup = crate::comparison::remove_imported_media_if_created(
                            &media,
                            &desktop_root,
                        )
                        .err();
                        let error =
                            error.with_context("Inspection FFprobe du média importé échouée : ");
                        let error = match cleanup {
                            Some(cleanup_error) => error
                                .with_suffix(&format!(" Nettoyage incomplet : {cleanup_error}")),
                            None => error,
                        };
                        Err(ComparisonTaskError::from_media_import_error(
                            error,
                            worker_cancelled.load(Ordering::Relaxed),
                        ))
                    }
                }
                    });
                        (resolved_source, result)
                    }
                    (Err(error), _) => (
                        source.clone(),
                        Err(ComparisonTaskError::MediaImport(format!(
                            "Impossible de localiser le profil Desktop partagé : {error}"
                        ))),
                    ),
                    (_, Err(error)) => (
                        source.clone(),
                        Err(ComparisonTaskError::MediaImport(format!(
                            "Impossible de résoudre le média choisi : {error}"
                        ))),
                    ),
                };
            let operation = Self::comparison_import_operation(
                &project_id,
                draft_id,
                target,
                &operation_source,
                expected_revision,
                started_at_ms,
                &result,
            );
            let (current_revision, history_result) = match Database::open() {
                Ok(mut database) => (
                    database
                        .load_project_revision(&project_id)
                        .map(|(revision, _)| revision),
                    database.save_operation_record(&operation),
                ),
                Err(error) => (Err(error.clone()), Err(error)),
            };
            let _ = sender.send(ComparisonImportMessage::Finished((
                project_id,
                target,
                source,
                expected_selected_path,
                expected_revision,
                started_at_ms,
                result,
                current_revision,
                history_result,
                generation,
            )));
        });
        if let Err(error) = worker {
            self.workspaces.comparison_tasks.import_rx = None;
            self.workspaces.comparison_tasks.import_running = None;
            self.workspaces.comparison_tasks.import_cancel = None;
            self.workspaces.comparison_tasks.import_progress = None;
            self.workspaces.comparison.error = Some(format!(
                "Impossible de démarrer l’import de {} en arrière-plan : {error}",
                target_label
            ));
            self.workspaces.comparison.notice = None;
        }
    }

    fn comparison_import_operation(
        project_id: &str,
        draft_id: Option<String>,
        target: ComparisonProbeTarget,
        source: &PathBuf,
        expected_revision: i64,
        started_at_ms: i64,
        result: &ComparisonImportResult,
    ) -> OperationRecord {
        let completed_at_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
            .unwrap_or(started_at_ms);
        let error = result.as_ref().err().map(ToString::to_string);
        let outputs = match result {
            Ok((media, probe)) => json!({
                "storageRef":media.storage_ref, "path":media.path, "sha256":media.sha256,
                "fileSizeBytes":media.size_bytes, "mediaProbe":probe,
                "cleanupWarning":media.cleanup_warning,
            }),
            Err(error) => json!({"ready":false,"error":error.to_string()}),
        };
        OperationRecord {
            operation_id: format!("comparison-import-{}", uuid::Uuid::new_v4().simple()),
            project_id: project_id.to_owned(),
            draft_id,
            tool_id: "comparison".to_owned(),
            status: if result
                .as_ref()
                .err()
                .is_some_and(ComparisonTaskError::is_cancelled)
            {
                "cancelled"
            } else if error.is_some() {
                "failed"
            } else {
                "completed"
            }
            .to_owned(),
            settings: json!({"action":"import-managed-media","target":target.key(),"expectedRevision":expected_revision}),
            inputs: json!({"sourcePath":source.display().to_string()}),
            outputs,
            error,
            created_at_ms: started_at_ms,
            started_at_ms: Some(started_at_ms),
            completed_at_ms: Some(completed_at_ms),
            duration_ms: Some(completed_at_ms.saturating_sub(started_at_ms).max(0)),
        }
    }

    pub(super) fn poll_comparison_import(&mut self) {
        let Some(receiver) = self.workspaces.comparison_tasks.import_rx.take() else {
            return;
        };
        match receiver.try_recv() {
            Ok(ComparisonImportMessage::Progress {
                copied_bytes,
                total_bytes,
            }) => {
                self.workspaces.comparison_tasks.import_progress =
                    Some((copied_bytes, total_bytes));
                self.workspaces.comparison_tasks.import_rx = Some(receiver);
            }
            Ok(ComparisonImportMessage::Finished((
                project_id,
                target,
                _,
                expected_selected_path,
                expected_revision,
                _,
                result,
                current_revision,
                history_result,
                generation,
            ))) => {
                if !comparison_task_generation_is_current(
                    self.workspaces.comparison_tasks.import_generation,
                    generation,
                ) {
                    return;
                }
                self.workspaces.comparison_tasks.import_running = None;
                self.workspaces.comparison_tasks.import_cancel = None;
                self.workspaces.comparison_tasks.import_progress = None;
                let history_error = history_result.err();
                self.refresh_operations();
                if self.workspaces.comparison.loaded_project_id != project_id
                    || self.workspaces.comparison.loaded_project_id != self.shell.project_id
                {
                    self.workspaces.comparison.error = Some(format!(
                        "L’import est terminé pour un ancien projet; la fiche active n’a pas été modifiée.{}",
                        history_error
                            .map(|error| format!(
                                " L’enregistrement de l’opération a échoué : {error}"
                            ))
                            .unwrap_or_default()
                    ));
                    return;
                }
                if self.workspaces.comparison.loaded_revision != expected_revision
                    || self.comparison_target_path(target) != expected_selected_path
                {
                    self.workspaces.comparison.error = Some(format!(
                        "La révision ou le chemin de {} a changé pendant l’import; le résultat n’a pas été attaché à la fiche.{}",
                        target.label(),
                        history_error
                            .map(|error| format!(
                                " L’enregistrement de l’opération a échoué : {error}"
                            ))
                            .unwrap_or_default()
                    ));
                    return;
                }
                match result {
                    Ok((media, probe)) => {
                        if current_revision.as_ref().ok() != Some(&expected_revision) {
                            self.workspaces.comparison.error = Some(format!(
                                "La révision SQLite a changé pendant l’import; le résultat est conservé sous Desktop, mais n’a pas été attaché.{}",
                                current_revision
                                    .err()
                                    .map(|error| format!(
                                        " Contrôle de révision impossible : {error}"
                                    ))
                                    .unwrap_or_default()
                            ));
                            return;
                        }
                        let details = serde_json::to_value(&probe).unwrap_or(Value::Null);
                        let media_name_for_notice = media.name.clone();
                        let media_hash_for_notice = media.sha256.clone();
                        let cleanup_warning_for_notice = media.cleanup_warning.clone();
                        match target {
                            ComparisonProbeTarget::SourceA => {
                                self.workspaces.comparison.draft.source_a.local_path =
                                    media.path.display().to_string();
                                apply_probe_to_source(
                                    &mut self.workspaces.comparison.draft.source_a,
                                    &probe,
                                    details,
                                    &media.sha256,
                                    media.size_bytes,
                                );
                            }
                            ComparisonProbeTarget::SourceB => {
                                self.workspaces.comparison.draft.source_b.local_path =
                                    media.path.display().to_string();
                                apply_probe_to_source(
                                    &mut self.workspaces.comparison.draft.source_b,
                                    &probe,
                                    details,
                                    &media.sha256,
                                    media.size_bytes,
                                );
                            }
                            ComparisonProbeTarget::Audio => {
                                let audio = &mut self.workspaces.comparison.draft.audio;
                                audio.local_path = media.path.display().to_string();
                                audio.file_name = media.name;
                                audio.duration_seconds = probe.duration_seconds;
                                audio.sha256 = media.sha256;
                                audio.file_size_bytes = Some(media.size_bytes);
                                audio.container_format = probe.container.clone();
                                audio.audio_codecs = probe.audio_codecs.clone();
                                audio.extra.insert("desktopMediaProbe".to_owned(), details);
                                audio.enabled = true;
                            }
                            ComparisonProbeTarget::Intro => {
                                let intro = &mut self.workspaces.comparison.draft.intro_motion;
                                intro.local_path = media.path.display().to_string();
                                intro.file_name = media.name;
                                intro.duration_seconds = probe.duration_seconds;
                                intro.width = probe.width;
                                intro.height = probe.height;
                                intro.frame_rate = probe.frame_rate;
                                intro.sha256 = media.sha256;
                                intro.file_size_bytes = Some(media.size_bytes);
                                intro.container_format = probe.container.clone();
                                intro.video_codec = probe.video_codec.clone();
                                intro.extra.insert("desktopMediaProbe".to_owned(), details);
                                intro.enabled = true;
                            }
                        }
                        self.workspaces.comparison.draft.updated_at = crate::media::now_iso8601();
                        self.workspaces.comparison.draft.plan_status = "brouillon".to_owned();
                        if matches!(
                            target,
                            ComparisonProbeTarget::SourceA | ComparisonProbeTarget::SourceB
                        ) && self
                            .workspaces
                            .comparison
                            .draft
                            .comparison_template_id
                            .as_deref()
                            != Some("custom")
                        {
                            self.workspaces.comparison.draft.regenerate_timeline();
                        }
                        self.workspaces.comparison.dirty = true;
                        self.workspaces.comparison.preview = None;
                        self.workspaces.comparison.error = history_error.map(|error| format!("Média importé et attaché, mais l’opération n’a pas pu être inscrite dans l’historique : {error}"));
                        let notice = format!(
                            "{} importé dans Desktop : {} · SHA-256 {} · {:.2} Mio. Enregistre la fiche pour valider la nouvelle révision.",
                            target.label(),
                            media_name_for_notice,
                            &media_hash_for_notice[..12],
                            media.size_bytes as f64 / 1_048_576.0
                        );
                        self.workspaces.comparison.notice =
                            Some(match cleanup_warning_for_notice {
                                Some(warning) => format!("{notice} Avertissement : {warning}"),
                                None => notice,
                            });
                    }
                    Err(error) => {
                        let status = if error.is_cancelled() {
                            "annulé"
                        } else {
                            "échoué"
                        };
                        self.workspaces.comparison.error = Some(format!(
                            "Import de {} {status} : {error}{}",
                            target.label(),
                            history_error
                                .map(|history| format!(
                                    " · enregistrement de l’opération impossible : {history}"
                                ))
                                .unwrap_or_default()
                        ));
                    }
                }
            }
            Err(TryRecvError::Empty) => self.workspaces.comparison_tasks.import_rx = Some(receiver),
            Err(TryRecvError::Disconnected) => {
                self.workspaces.comparison_tasks.import_running = None;
                self.workspaces.comparison_tasks.import_cancel = None;
                self.workspaces.comparison_tasks.import_progress = None;
                self.workspaces.comparison.error =
                    Some("L’import du média s’est arrêté avant de retourner son reçu.".to_owned());
            }
        }
    }

    fn comparison_probe_operation(
        project_id: &str,
        draft_id: Option<String>,
        target: ComparisonProbeTarget,
        path: &str,
        started_at_ms: i64,
        result: &ComparisonProbeResult,
    ) -> OperationRecord {
        let completed_at_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
            .unwrap_or(started_at_ms);
        let error = result.as_ref().err().map(ToString::to_string);
        let outputs = match result {
            Ok((probe, sha256, file_size_bytes)) => json!({
                "probe": probe, "sha256": sha256, "fileSizeBytes": file_size_bytes
            }),
            Err(error) => json!({"ready":false,"error":error.to_string()}),
        };
        OperationRecord {
            operation_id: format!("comparison-inspect-{}", uuid::Uuid::new_v4().simple()),
            project_id: project_id.to_owned(),
            draft_id,
            tool_id: "comparison".to_owned(),
            status: if result
                .as_ref()
                .err()
                .is_some_and(ComparisonTaskError::is_cancelled)
            {
                "cancelled"
            } else if error.is_some() {
                "failed"
            } else {
                "completed"
            }
            .to_owned(),
            settings: json!({"action":"ffprobe-inspect","target":target.key()}),
            inputs: json!({"path":path}),
            outputs,
            error,
            created_at_ms: started_at_ms,
            started_at_ms: Some(started_at_ms),
            completed_at_ms: Some(completed_at_ms),
            duration_ms: Some(completed_at_ms.saturating_sub(started_at_ms).max(0)),
        }
    }

    pub(super) fn poll_comparison_probe(&mut self) {
        let Some(receiver) = self.workspaces.comparison_tasks.probe_rx.take() else {
            return;
        };
        match receiver.try_recv() {
            Ok(ComparisonProbeMessage::Progress {
                read_bytes,
                total_bytes,
            }) => {
                self.workspaces.comparison_tasks.probe_progress = Some((read_bytes, total_bytes));
                self.workspaces.comparison_tasks.probe_rx = Some(receiver);
            }
            Ok(ComparisonProbeMessage::Finished((
                project_id,
                target,
                original_path,
                path,
                _,
                result,
                history_result,
                generation,
            ))) => {
                if !comparison_task_generation_is_current(
                    self.workspaces.comparison_tasks.probe_generation,
                    generation,
                ) {
                    return;
                }
                self.workspaces.comparison_tasks.probe_running = None;
                self.workspaces.comparison_tasks.probe_cancel = None;
                self.workspaces.comparison_tasks.probe_progress = None;
                let history_error = history_result.err();
                self.refresh_operations();
                if self.workspaces.comparison.loaded_project_id != project_id
                    || self.workspaces.comparison.loaded_project_id != self.shell.project_id
                {
                    self.workspaces.comparison.error = Some(format!(
                        "Inspection terminée pour un ancien projet; ses résultats n’ont pas été appliqués.{}",
                        history_error
                            .map(|error| format!(
                                " L’enregistrement de l’opération a échoué : {error}"
                            ))
                            .unwrap_or_default()
                    ));
                    return;
                }
                let current_path = match target {
                    ComparisonProbeTarget::SourceA => self
                        .workspaces
                        .comparison
                        .draft
                        .source_a
                        .local_path
                        .as_str(),
                    ComparisonProbeTarget::SourceB => self
                        .workspaces
                        .comparison
                        .draft
                        .source_b
                        .local_path
                        .as_str(),
                    ComparisonProbeTarget::Audio => {
                        self.workspaces.comparison.draft.audio.local_path.as_str()
                    }
                    ComparisonProbeTarget::Intro => self
                        .workspaces
                        .comparison
                        .draft
                        .intro_motion
                        .local_path
                        .as_str(),
                };
                if current_path != original_path || path.to_string_lossy() != original_path {
                    self.workspaces.comparison.error = Some(format!(
                        "Le chemin du média a changé pendant l’inspection; les résultats périmés ont été ignorés.{}",
                        history_error
                            .map(|error| format!(
                                " L’enregistrement de l’opération a échoué : {error}"
                            ))
                            .unwrap_or_default()
                    ));
                    return;
                }
                match result {
                    Ok((probe, sha256, file_size_bytes)) => {
                        let details = serde_json::to_value(&probe).unwrap_or(Value::Null);
                        match target {
                            ComparisonProbeTarget::SourceA => apply_probe_to_source(
                                &mut self.workspaces.comparison.draft.source_a,
                                &probe,
                                details,
                                &sha256,
                                file_size_bytes,
                            ),
                            ComparisonProbeTarget::SourceB => apply_probe_to_source(
                                &mut self.workspaces.comparison.draft.source_b,
                                &probe,
                                details,
                                &sha256,
                                file_size_bytes,
                            ),
                            ComparisonProbeTarget::Audio => {
                                let audio = &mut self.workspaces.comparison.draft.audio;
                                if let Some(duration) = probe.duration_seconds {
                                    audio.duration_seconds = Some(duration);
                                }
                                audio.sha256 = sha256.clone();
                                audio.file_size_bytes = Some(file_size_bytes);
                                audio.container_format = probe.container.clone();
                                audio.audio_codecs = probe.audio_codecs.clone();
                                audio.extra.insert("desktopMediaProbe".to_owned(), details);
                            }
                            ComparisonProbeTarget::Intro => {
                                let intro = &mut self.workspaces.comparison.draft.intro_motion;
                                if let Some(duration) = probe.duration_seconds {
                                    intro.duration_seconds = Some(duration);
                                }
                                if let Some(width) = probe.width {
                                    intro.width = Some(width);
                                }
                                if let Some(height) = probe.height {
                                    intro.height = Some(height);
                                }
                                intro.frame_rate = probe.frame_rate;
                                intro.sha256 = sha256.clone();
                                intro.file_size_bytes = Some(file_size_bytes);
                                intro.container_format = probe.container.clone();
                                intro.video_codec = probe.video_codec.clone();
                                intro.extra.insert("desktopMediaProbe".to_owned(), details);
                            }
                        }
                        self.workspaces.comparison.draft.updated_at = crate::media::now_iso8601();
                        self.workspaces.comparison.draft.plan_status = "brouillon".to_owned();
                        self.workspaces.comparison.dirty = true;
                        self.workspaces.comparison.preview = None;
                        if matches!(
                            target,
                            ComparisonProbeTarget::SourceA | ComparisonProbeTarget::SourceB
                        ) && self
                            .workspaces
                            .comparison
                            .draft
                            .comparison_template_id
                            .as_deref()
                            != Some("custom")
                        {
                            self.workspaces.comparison.draft.regenerate_timeline();
                        }
                        self.workspaces.comparison.error = None;
                        self.workspaces.comparison.notice = Some(format!(
                            "{} inspecté : {}{}{}{} · SHA-256 {} · {:.2} Mio.",
                            target.label(),
                            probe
                                .duration_seconds
                                .map(|value| format!("{value:.3} s"))
                                .unwrap_or_else(|| "durée inconnue".to_owned()),
                            probe
                                .width
                                .zip(probe.height)
                                .map(|(w, h)| format!(" · {w}×{h}"))
                                .unwrap_or_default(),
                            probe
                                .frame_rate
                                .map(|value| format!(" · {value:.3} i/s"))
                                .unwrap_or_default(),
                            probe
                                .video_codec
                                .as_deref()
                                .map(|codec| format!(" · {codec}"))
                                .unwrap_or_else(|| probe
                                    .audio_codecs
                                    .first()
                                    .map(|codec| format!(" · {codec}"))
                                    .unwrap_or_default()),
                            &sha256[..12],
                            file_size_bytes as f64 / 1_048_576.0
                        ));
                        if let Some(error) = history_error {
                            self.workspaces.comparison.error = Some(format!(
                                "Métadonnées appliquées, mais l’opération n’a pas pu être inscrite dans l’historique : {error}"
                            ));
                        }
                    }
                    Err(error) => {
                        let status = if error.is_cancelled() {
                            "annulée"
                        } else {
                            "échouée"
                        };
                        self.workspaces.comparison.error = Some(format!(
                            "Inspection de {} {status} : {error}{}",
                            target.label(),
                            history_error
                                .map(|history| format!(
                                    " · enregistrement de l’opération impossible : {history}"
                                ))
                                .unwrap_or_default()
                        ));
                    }
                }
            }
            Err(TryRecvError::Empty) => self.workspaces.comparison_tasks.probe_rx = Some(receiver),
            Err(TryRecvError::Disconnected) => {
                self.workspaces.comparison_tasks.probe_running = None;
                self.workspaces.comparison_tasks.probe_cancel = None;
                self.workspaces.comparison_tasks.probe_progress = None;
                self.workspaces.comparison.error = Some(
                    "FFprobe s’est arrêté avant de retourner les métadonnées du média.".to_owned(),
                );
            }
        }
    }

    fn save_comparison_draft(&mut self) {
        if self.workspaces.comparison_tasks.io_rx.is_some() {
            self.workspaces.comparison.error =
                Some("Une opération de comparaison est déjà en cours.".to_owned());
            return;
        }
        if self.workspaces.comparison.loaded_project_id.is_empty()
            || self.workspaces.comparison.loaded_revision < 1
        {
            self.workspaces.comparison.error =
                Some("Charge un projet actif avant d’enregistrer la comparaison.".to_owned());
            return;
        }
        if !self.workspaces.comparison.dirty {
            self.workspaces.comparison.notice = Some(format!(
                "Aucune modification à enregistrer · révision {}.",
                self.workspaces.comparison.loaded_revision
            ));
            return;
        }
        let project_id = self.workspaces.comparison.loaded_project_id.clone();
        let expected_revision = self.workspaces.comparison.loaded_revision;
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
            .unwrap_or_default();
        let operation = OperationRecord {
            operation_id: format!("comparison-draft-{}", uuid::Uuid::new_v4().simple()),
            project_id: project_id.clone(),
            draft_id: self
                .project_catalog
                .projects
                .iter()
                .find(|project| project.project_id == project_id)
                .and_then(|project| project.draft_id.clone()),
            tool_id: "comparison".to_owned(),
            status: "completed".to_owned(),
            settings: json!({"templateId":self.workspaces.comparison.draft.comparison_template_id,"timelineMode":self.workspaces.comparison.draft.timeline_mode}),
            inputs: json!({"expectedRevision":expected_revision,"segmentCount":self.workspaces.comparison.draft.timeline.len()}),
            outputs: json!({"localRevision":expected_revision+1}),
            error: None,
            created_at_ms: timestamp,
            started_at_ms: Some(timestamp),
            completed_at_ms: Some(timestamp),
            duration_ms: Some(0),
        };
        let serialized = match serde_json::to_value(&self.workspaces.comparison.draft) {
            Ok(value) => value,
            Err(error) => {
                self.workspaces.comparison.error = Some(format!(
                    "Impossible de sérialiser la fiche comparaison : {error}"
                ));
                return;
            }
        };
        let draft_snapshot = serialized.clone();
        let (sender, receiver) = mpsc::channel();
        self.workspaces.comparison_tasks.io_rx = Some(receiver);
        self.workspaces.comparison_tasks.io_running = Some(super::ComparisonIoKind::SaveDraft);
        self.workspaces.comparison.notice =
            Some("Enregistrement de la fiche comparaison en arrière-plan…".to_owned());
        self.workspaces.comparison.error = None;
        let worker = spawn_comparison_worker("comparison-save", move || {
            let save_result = Database::open().and_then(|mut database| {
                let (revision, mut content) = database.load_project_revision(&project_id)?;
                if revision != expected_revision {
                    return Err(format!("Le projet a changé : révision chargée {expected_revision}, révision active {revision}. Tes modifications restent en mémoire."));
                }
                let object = content.as_object_mut().ok_or_else(|| {
                    "Le contenu du projet n’est pas un objet JSON.".to_owned()
                })?;
                object.insert("comparison".to_owned(), serialized);
                database.save_project_revision_and_operation_for_tool(
                    &project_id,
                    revision,
                    &content,
                    &operation,
                    "comparison",
                )
            });
            let result = match save_result {
                Ok(revision) => Ok(revision),
                Err(error) => {
                    let mut failed = operation;
                    failed.status = "failed".to_owned();
                    failed.error = Some(error.clone());
                    failed.completed_at_ms = Some(
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
                            .unwrap_or(timestamp),
                    );
                    let journal_error = Database::open()
                        .and_then(|mut database| database.save_operation_record(&failed))
                        .err();
                    Err(journal_error.map_or(error.clone(), |journal_error| {
                        format!(
                            "{error} · l’échec du journal local est aussi visible : {journal_error}"
                        )
                    }))
                }
            };
            let _ = sender.send(super::ComparisonIoMessage::DraftSaved {
                project_id,
                draft_snapshot,
                result,
            });
        });
        if let Err(error) = worker {
            self.workspaces.comparison_tasks.io_rx = None;
            self.workspaces.comparison_tasks.io_running = None;
            self.workspaces.comparison.error = Some(format!(
                "Impossible de démarrer l’enregistrement de la comparaison : {error}"
            ));
            self.workspaces.comparison.notice = None;
        }
    }

    fn export_comparison_plan(&mut self) {
        if self.workspaces.comparison_tasks.io_rx.is_some() {
            self.workspaces.comparison.error =
                Some("Une opération de comparaison est déjà en cours.".to_owned());
            return;
        }
        if self.workspaces.comparison.dirty {
            self.workspaces.comparison.error = Some(
                "Enregistre la fiche dans la révision du projet avant d’exporter son manifeste."
                    .to_owned(),
            );
            return;
        }
        if self.workspaces.comparison.loaded_project_id != self.shell.project_id {
            self.workspaces.comparison.error =
                Some("Le projet comparaison chargé ne correspond plus au projet actif.".to_owned());
            return;
        }
        let project_id = self.workspaces.comparison.loaded_project_id.clone();
        let expected_revision = self.workspaces.comparison.loaded_revision;
        let draft = self.workspaces.comparison.draft.clone();
        let draft_snapshot = match serde_json::to_value(&draft) {
            Ok(value) => value,
            Err(error) => {
                self.workspaces.comparison.error = Some(format!(
                    "Impossible de sérialiser la fiche comparaison : {error}"
                ));
                return;
            }
        };
        let (sender, receiver) = mpsc::channel();
        self.workspaces.comparison_tasks.io_rx = Some(receiver);
        self.workspaces.comparison_tasks.io_running = Some(super::ComparisonIoKind::ExportPlan);
        self.workspaces.comparison.notice =
            Some("Export du manifeste de comparaison en arrière-plan…".to_owned());
        self.workspaces.comparison.error = None;
        let worker = spawn_comparison_worker("comparison-export", move || {
            let result = crate::comparison::save_outputs(&project_id, expected_revision, &draft);
            let _ = sender.send(super::ComparisonIoMessage::PlanExported {
                project_id,
                expected_revision,
                draft_snapshot,
                result,
            });
        });
        if let Err(error) = worker {
            self.workspaces.comparison_tasks.io_rx = None;
            self.workspaces.comparison_tasks.io_running = None;
            self.workspaces.comparison.error = Some(format!(
                "Impossible de démarrer l’export du manifeste de comparaison : {error}"
            ));
            self.workspaces.comparison.notice = None;
        }
    }

    pub(super) fn poll_comparison_io(&mut self, ctx: &egui::Context) {
        let Some(receiver) = self.workspaces.comparison_tasks.io_rx.take() else {
            return;
        };
        match receiver.try_recv() {
            Ok(message) => {
                self.workspaces.comparison_tasks.io_running = None;
                match message {
                    super::ComparisonIoMessage::DraftSaved {
                        project_id,
                        draft_snapshot,
                        result,
                    } => match result {
                        Ok(revision) => {
                            if self.workspaces.comparison.loaded_project_id == project_id
                                && self.shell.project_id == project_id
                            {
                                self.workspaces.comparison.loaded_revision = revision;
                                let unchanged =
                                    serde_json::to_value(&self.workspaces.comparison.draft)
                                        .is_ok_and(|current| current == draft_snapshot);
                                self.workspaces.comparison.dirty = !unchanged;
                                self.workspaces.comparison.error = None;
                                self.workspaces.comparison.notice = Some(if unchanged {
                                    format!(
                                        "Fiche comparaison sauvegardée dans la révision locale {revision}."
                                    )
                                } else {
                                    format!(
                                        "La révision locale {revision} est sauvegardée; les modifications faites pendant l’enregistrement restent à enregistrer."
                                    )
                                });
                            } else {
                                self.shell.notice = Some(format!(
                                    "La comparaison du projectId {project_id} a été sauvegardée dans la révision locale {revision}.",
                                ));
                            }
                            self.refresh_projects();
                            self.refresh_operations();
                        }
                        Err(error) => {
                            if self.workspaces.comparison.loaded_project_id == project_id
                                && self.shell.project_id == project_id
                            {
                                self.workspaces.comparison.error = Some(error);
                            } else {
                                self.shell.error = Some(format!(
                                    "Enregistrement de la comparaison pour {project_id} impossible : {error}"
                                ));
                            }
                            self.refresh_operations();
                        }
                    },
                    super::ComparisonIoMessage::PlanExported {
                        project_id,
                        expected_revision,
                        draft_snapshot,
                        result,
                    } => match result {
                        Ok(saved) => {
                            let active_project = self.workspaces.comparison.loaded_project_id
                                == project_id
                                && self.shell.project_id == project_id;
                            if active_project {
                                self.workspaces.comparison.artifacts.extend(saved.artifacts);
                                let unchanged =
                                    serde_json::to_value(&self.workspaces.comparison.draft)
                                        .is_ok_and(|current| current == draft_snapshot);
                                self.workspaces.comparison.error = None;
                                self.workspaces.comparison.notice = Some(if unchanged {
                                    format!(
                                        "Plan exporté pour la révision {expected_revision} : {} · {} segment(s).",
                                        saved.result_dir.display(),
                                        self.workspaces.comparison.draft.timeline.len()
                                    )
                                } else {
                                    format!(
                                        "Le plan issu de la révision {expected_revision} est exporté dans {}. Les modifications ultérieures de la fiche ne sont pas incluses.",
                                        saved.result_dir.display()
                                    )
                                });
                            } else {
                                self.shell.notice = Some(format!(
                                    "Le plan du projectId {project_id}, révision {expected_revision}, a été exporté dans {}.",
                                    saved.result_dir.display()
                                ));
                            }
                            self.refresh_operations();
                        }
                        Err(error) => {
                            if self.workspaces.comparison.loaded_project_id == project_id
                                && self.shell.project_id == project_id
                            {
                                self.workspaces.comparison.error = Some(error);
                            } else {
                                self.shell.error = Some(format!(
                                    "Export de la comparaison pour {project_id} impossible : {error}"
                                ));
                            }
                        }
                    },
                }
            }
            Err(TryRecvError::Empty) => {
                self.workspaces.comparison_tasks.io_rx = Some(receiver);
                ctx.request_repaint_after(std::time::Duration::from_millis(50));
            }
            Err(TryRecvError::Disconnected) => {
                self.workspaces.comparison_tasks.io_running = None;
                self.workspaces.comparison.error = Some(
                    "Le worker d’enregistrement ou d’export comparaison s’est arrêté sans résultat."
                        .to_owned(),
                );
            }
        }
    }

    fn comparison_step_navigation(&mut self, ui: &mut egui::Ui, compact: bool) {
        let active_step = self.workspaces.comparison_tasks.active_step;
        if compact {
            ui.label(
                egui::RichText::new("PARCOURS")
                    .small()
                    .strong()
                    .color(crate::ui_theme::accent(ui)),
            );
            for row in ComparisonStep::ALL.chunks(2) {
                ui.horizontal(|ui| {
                    let width =
                        ((ui.available_width() - ui.spacing().item_spacing.x) / 2.0).max(120.0);
                    for step in row {
                        let label = match step {
                            ComparisonStep::Story => "Données &\nrécit",
                            ComparisonStep::CapCut => "CapCut &\nrésultats",
                            _ => step.label(),
                        };
                        let response = ui.add_sized(
                            egui::vec2(width, 42.0),
                            egui::Button::new(format!("{:02}  {label}", step.index() + 1))
                                .selected(active_step == *step),
                        );
                        if response.clicked() {
                            self.workspaces.comparison_tasks.active_step = *step;
                        }
                    }
                });
            }
            return;
        }

        ui.set_min_width(176.0);
        ui.set_max_width(176.0);
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(
                egui::RichText::new("PARCOURS")
                    .small()
                    .strong()
                    .color(crate::ui_theme::accent(ui)),
            );
            for step in ComparisonStep::ALL {
                let response = ui.add_sized(
                    egui::vec2(ui.available_width(), 62.0),
                    egui::Button::new(format!(
                        "{:02}  {}\n{}",
                        step.index() + 1,
                        step.label(),
                        step.detail()
                    ))
                    .selected(active_step == step),
                );
                if response.clicked() {
                    self.workspaces.comparison_tasks.active_step = step;
                }
            }
        });
    }

    pub(super) fn comparison_module_screen(&mut self, ui: &mut egui::Ui) {
        self.ensure_comparison_loaded();
        if self.artifacts.audio_preview_name.is_some()
            && self.workspaces.comparison_tasks.audio_preview_ref.is_none()
        {
            if let Err(error) = self.close_artifact_audio_preview() {
                self.workspaces.comparison.error = Some(error);
            }
        }
        self.invalidate_stale_comparison_audio_preview();
        ui.heading("Comparaison vidéo A + vidéo B");
        ui.label("Prépare la timeline comparative. Le précontrôle et l’ajout CapCut sont des actions séparées : seules les sources déjà présentes dans le brouillon lié peuvent être réutilisées, sans importer de nouveaux médias vidéo.");
        if let Some(kind) = self.workspaces.comparison_tasks.io_running {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(match kind {
                    super::ComparisonIoKind::SaveDraft => "Enregistrement de la fiche comparaison…",
                    super::ComparisonIoKind::ExportPlan => "Export du plan de comparaison…",
                });
            });
        }
        if let Some((_, _, target, action)) = &self.workspaces.comparison_tasks.file_dialog_running
        {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(match *action {
                    ComparisonFileDialogAction::Select => {
                        format!("Sélection d’un fichier pour {}…", target.label())
                    }
                    ComparisonFileDialogAction::Import => {
                        format!("Sélection d’un import pour {}…", target.label())
                    }
                });
            });
        }
        crate::ui_theme::workspace_panel(ui, |ui| {
            let loaded =
                self.project_catalog.projects.iter().find(|project| {
                    project.project_id == self.workspaces.comparison.loaded_project_id
                });
            ui.horizontal_wrapped(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new(
                            loaded
                                .map(|project| project.title.as_str())
                                .unwrap_or("Contexte projet"),
                        )
                        .strong(),
                    );
                    ui.small(format!(
                        "projectId : {} · révision comparaison : {}",
                        if self.workspaces.comparison.loaded_project_id.is_empty() {
                            "aucun"
                        } else {
                            &self.workspaces.comparison.loaded_project_id
                        },
                        self.workspaces.comparison.loaded_revision
                    ));
                    if let Some(project) = loaded {
                        ui.small(format!(
                            "draftId CapCut lié : {}",
                            project.draft_id.as_deref().unwrap_or("aucune liaison")
                        ));
                    }
                    if self.workspaces.comparison.loaded_project_id != self.shell.project_id
                        && !self.workspaces.comparison.loaded_project_id.is_empty()
                    {
                        ui.colored_label(crate::ui_theme::warning(ui), "Le projet actif a changé. Enregistre l’ancien brouillon ou recharge explicitement le projet actif.");
                    }
                });
                if ui.button("Changer de projet actif…").clicked() {
                    self.shell.screen = Screen::Projects;
                }
            });
        });
        if self
            .workspaces
            .comparison_tasks
            .loading_project_id
            .as_deref()
            == Some(self.shell.project_id.as_str())
            && self.workspaces.comparison.loaded_project_id != self.shell.project_id
        {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.spinner();
                ui.label("Chargement du brouillon et des artefacts du projet…");
            });
            return;
        }
        if self
            .workspaces
            .comparison_tasks
            .load_failed_project_id
            .as_deref()
            == Some(self.shell.project_id.as_str())
            && self.workspaces.comparison.loaded_project_id != self.shell.project_id
        {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.colored_label(
                    crate::ui_theme::error(ui),
                    self.workspaces.comparison.error.as_deref().unwrap_or(
                        "Le chargement a échoué. Réessaie après avoir vérifié le stockage Desktop.",
                    ),
                );
                if ui.button("Réessayer le chargement").clicked() {
                    self.workspaces.comparison_tasks.load_failed_project_id = None;
                    self.workspaces.comparison.error = None;
                    self.ensure_comparison_loaded();
                }
            });
            return;
        }
        if self.workspaces.comparison.loaded_project_id.is_empty() {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("CONTEXTE REQUIS")
                            .small()
                            .strong()
                            .color(crate::ui_theme::accent(ui)),
                    );
                    ui.separator();
                    ui.heading("Aucune comparaison à afficher");
                });
                ui.label(
                    "Le brouillon de comparaison appartient à un projet Desktop. Sélectionne un projet pour consulter ou reprendre ses sources et sa timeline.",
                );
                if ui.button("Choisir un projet Desktop").clicked() {
                    self.shell.screen = Screen::Projects;
                }
            });
            return;
        }

        let project_title = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.workspaces.comparison.loaded_project_id)
            .map(|project| project.title.clone())
            .unwrap_or_default();
        let active_matches = self.workspaces.comparison.loaded_project_id == self.shell.project_id;
        if active_matches
            && self.media.loaded_project_id != self.shell.project_id
            && !self.media.dirty
        {
            self.ensure_media_catalog_loaded();
        }
        let comparison_registry_ready =
            self.media.loaded_project_id == self.workspaces.comparison.loaded_project_id;
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    self.workspaces.comparison.dirty,
                    egui::Button::new("Enregistrer le brouillon dans le projet"),
                )
                .clicked()
            {
                self.save_comparison_draft();
            }
            if ui
                .add_enabled(
                    !self.workspaces.comparison.dirty && active_matches,
                    egui::Button::new("Exporter manifeste et plan"),
                )
                .clicked()
            {
                self.export_comparison_plan();
            }
            if ui
                .add_enabled(
                    !self.workspaces.comparison.dirty,
                    egui::Button::new("Recharger explicitement le projet actif"),
                )
                .clicked()
            {
                self.workspaces.comparison = crate::comparison::Workspace::default();
                self.workspaces.comparison_tasks.load_failed_project_id = None;
                self.ensure_comparison_loaded();
            }
            ui.label(format!(
                "{}{}",
                if self.workspaces.comparison.dirty {
                    "Modifications non enregistrées"
                } else {
                    "Fiche enregistrée"
                },
                if self.workspaces.comparison.loaded_revision > 0 {
                    format!(" · révision {}", self.workspaces.comparison.loaded_revision)
                } else {
                    String::new()
                }
            ));
        });
        if let Some(error) = &self.workspaces.comparison.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = &self.workspaces.comparison.notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }

        let active_step = self.workspaces.comparison_tasks.active_step;
        if ui.available_width() >= 900.0 {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    self.comparison_step_navigation(ui, false);
                });
                ui.separator();
                ui.vertical(|ui| {
                    self.comparison_module_step_content(
                        ui,
                        active_step,
                        &project_title,
                        active_matches,
                        comparison_registry_ready,
                    );
                });
            });
        } else {
            self.comparison_step_navigation(ui, true);
            ui.add_space(8.0);
            self.comparison_module_step_content(
                ui,
                active_step,
                &project_title,
                active_matches,
                comparison_registry_ready,
            );
        }
    }

    fn comparison_module_step_content(
        &mut self,
        ui: &mut egui::Ui,
        step: ComparisonStep,
        project_title: &str,
        active_matches: bool,
        comparison_registry_ready: bool,
    ) {
        let mut changed = false;
        if step == ComparisonStep::Sequence {
            ui.add_space(8.0);
            ui.heading("Modèle et format");
            let mut template_id = self
                .workspaces
                .comparison
                .draft
                .comparison_template_id
                .clone()
                .unwrap_or_else(|| crate::comparison::DEFAULT_TEMPLATE_ID.to_owned());
            let mut template_changed = false;
            egui::ComboBox::from_id_salt("comparison-template-selector")
                .selected_text(
                    self.workspaces
                        .comparison
                        .draft
                        .selected_template()
                        .map(|template| template.label)
                        .unwrap_or("Plan manuel personnalisé"),
                )
                .show_ui(ui, |ui| {
                    for template in crate::comparison::TEMPLATES {
                        template_changed |= ui
                            .selectable_value(
                                &mut template_id,
                                template.id.to_owned(),
                                template.label,
                            )
                            .changed();
                    }
                    template_changed |= ui
                        .selectable_value(
                            &mut template_id,
                            "custom".to_owned(),
                            "Plan manuel personnalisé",
                        )
                        .changed();
                });
            if template_changed {
                self.workspaces.comparison.draft.comparison_template_id = Some(template_id);
                if self
                    .workspaces
                    .comparison
                    .draft
                    .comparison_template_id
                    .as_deref()
                    != Some("custom")
                {
                    self.workspaces.comparison.draft.regenerate_timeline();
                } else {
                    self.workspaces.comparison.draft.timeline_mode = None;
                }
                self.workspaces.comparison.draft.plan_status = "brouillon".to_owned();
                self.workspaces.comparison.dirty = true;
            }
            if let Some(template) = self.workspaces.comparison.draft.selected_template() {
                ui.label(template.description);
                ui.small(format!(
                    "Séquence : {} · profil CapCut historique : {}",
                    template.sequence_label,
                    self.workspaces
                        .comparison
                        .draft
                        .capcut_timeline_profile
                        .as_deref()
                        .unwrap_or("non défini")
                ));
            }
            changed |= ui
                .checkbox(
                    &mut self.workspaces.comparison.draft.enabled,
                    "Comparateur actif dans la fiche",
                )
                .changed();
            ui.horizontal_wrapped(|ui| {
                ui.label("Format indicatif du plan");
                changed |= ui
                    .add_enabled(
                        false,
                        egui::DragValue::new(&mut self.workspaces.comparison.draft.width)
                            .prefix("L ")
                            .range(1..=3840),
                    )
                    .changed();
                changed |= ui
                    .add_enabled(
                        false,
                        egui::DragValue::new(&mut self.workspaces.comparison.draft.height)
                            .prefix("H ")
                            .range(1..=3840),
                    )
                    .changed();
                changed |= ui
                    .add_enabled(
                        false,
                        egui::DragValue::new(&mut self.workspaces.comparison.draft.frame_rate)
                            .prefix("i/s ")
                            .range(1..=120),
                    )
                    .changed();
            });
            ui.small("Ces valeurs décrivent le plan. L’ajout conserve exactement le canevas et la cadence du brouillon CapCut déjà lié.");
            ui.horizontal_wrapped(|ui| {
                ui.label("Options appliquées aux nouvelles pistes CapCut");
                changed |= ui
                    .checkbox(
                        &mut self
                            .workspaces
                            .comparison
                            .draft
                            .capcut_settings
                            .source_audio_muted,
                        "Couper l’audio des sources",
                    )
                    .changed();
                changed |= ui
                    .checkbox(
                        &mut self
                            .workspaces
                            .comparison
                            .draft
                            .capcut_settings
                            .add_text_overlays,
                        "Ajouter les textes",
                    )
                    .changed();
                changed |= ui
                    .checkbox(
                        &mut self
                            .workspaces
                            .comparison
                            .draft
                            .capcut_settings
                            .open_after_create,
                        "Ouvrir le brouillon lié après l’ajout",
                    )
                    .changed();
            });
        }

        if step == ComparisonStep::Sources {
            ui.add_space(8.0);
            ui.heading("Sources");
            ui.small("Choisis une vidéo du registre média du projet ou depuis Windows. L’import crée une copie dans Desktop et ne l’ajoute pas à CapCut; le précontrôle exige ensuite le même fichier, avec son SHA-256, déjà présent dans le brouillon CapCut lié.");
            let mut selected_registry_source_a = None;
            let mut selected_registry_source_b = None;
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(egui::RichText::new("Registre média du projet actif").strong());
                if comparison_registry_ready {
                    ui.add(
                        egui::TextEdit::singleline(
                            &mut self.workspaces.comparison_tasks.media_search,
                        )
                        .hint_text("Rechercher une vidéo par nom, identifiant ou chemin")
                        .desired_width(f32::INFINITY),
                    );
                    let query = self
                        .workspaces
                        .comparison_tasks
                        .media_search
                        .trim()
                        .to_lowercase();
                    let mut matches = self
                        .media
                        .records
                        .iter()
                        .filter(|media| media.kind == "video")
                        .filter(|media| {
                            query.is_empty()
                                || media.label.to_lowercase().contains(&query)
                                || media.media_id.to_lowercase().contains(&query)
                                || media.source_ref.to_lowercase().contains(&query)
                        })
                        .take(101)
                        .cloned()
                        .collect::<Vec<_>>();
                    let truncated = matches.len() > 100;
                    matches.truncate(100);
                    ui.small(if truncated {
                    "Plus de 100 vidéos correspondent; précise la recherche pour réduire la liste."
                } else {
                    "Les choix restent limités aux entrées vidéo de ce projectId."
                });
                    let source_a_id = self.workspaces.comparison.draft.source_a.source_id.clone();
                    let source_a_label = self.workspaces.comparison.draft.source_a.label.clone();
                    let source_b_id = self.workspaces.comparison.draft.source_b.source_id.clone();
                    let source_b_label = self.workspaces.comparison.draft.source_b.label.clone();
                    if ui.available_width() < 700.0 {
                        ui.vertical(|ui| {
                            selected_registry_source_a = comparison_registry_source_selector(
                                ui,
                                "comparison-registry-source-a",
                                &source_a_id,
                                &source_a_label,
                                "Choisir la source A du registre…",
                                &matches,
                            );
                            selected_registry_source_b = comparison_registry_source_selector(
                                ui,
                                "comparison-registry-source-b",
                                &source_b_id,
                                &source_b_label,
                                "Choisir la source B du registre…",
                                &matches,
                            );
                        });
                    } else {
                        ui.horizontal_wrapped(|ui| {
                            selected_registry_source_a = comparison_registry_source_selector(
                                ui,
                                "comparison-registry-source-a",
                                &source_a_id,
                                &source_a_label,
                                "Choisir la source A du registre…",
                                &matches,
                            );
                            selected_registry_source_b = comparison_registry_source_selector(
                                ui,
                                "comparison-registry-source-b",
                                &source_b_id,
                                &source_b_label,
                                "Choisir la source B du registre…",
                                &matches,
                            );
                        });
                    }
                    if matches.is_empty() {
                        ui.small("Aucune vidéo correspondante dans le registre. Tu peux choisir un fichier Windows ci-dessous.");
                    }
                } else if self.media.dirty {
                    ui.colored_label(
                    crate::ui_theme::warning(ui),
                    "Le registre chargé appartient à un autre projet et contient des changements non enregistrés; enregistre-les ou recharge ce projet avant de choisir une source.",
                );
                } else {
                    ui.colored_label(
                        crate::ui_theme::warning(ui),
                        self.media
                            .error
                            .as_deref()
                            .unwrap_or("Le registre média du projet n’est pas disponible."),
                    );
                    if ui
                        .add_enabled(
                            active_matches,
                            egui::Button::new("Recharger le registre média"),
                        )
                        .clicked()
                    {
                        self.ensure_media_catalog_loaded();
                    }
                }
            });
            if let Some(media) = selected_registry_source_a {
                assign_comparison_registry_media(
                    &mut self.workspaces.comparison.draft.source_a,
                    &media,
                );
                changed = true;
            }
            if let Some(media) = selected_registry_source_b {
                assign_comparison_registry_media(
                    &mut self.workspaces.comparison.draft.source_b,
                    &media,
                );
                changed = true;
            }
            let source_a_path_before = self.workspaces.comparison.draft.source_a.local_path.clone();
            let mut source_a_result = (false, false);
            let mut source_b_result = (false, false);
            {
                let source_a = &mut self.workspaces.comparison.draft.source_a;
                let source_b = &mut self.workspaces.comparison.draft.source_b;
                if ui.available_width() >= 700.0 {
                    ui.columns(2, |columns| {
                        source_a_result = comparison_source_editor(&mut columns[0], "A", source_a);
                        source_b_result = comparison_source_editor(&mut columns[1], "B", source_b);
                    });
                } else {
                    ui.vertical(|ui| {
                        source_a_result = comparison_source_editor(ui, "A", source_a);
                        source_b_result = comparison_source_editor(ui, "B", source_b);
                    });
                }
            }
            let (source_a_changed, duration_a_changed) = source_a_result;
            if source_a_path_before != self.workspaces.comparison.draft.source_a.local_path {
                self.workspaces.comparison.draft.source_a.source_id =
                    format!("comparison-source-a-{}", uuid::Uuid::new_v4().simple());
                self.workspaces.comparison.draft.source_a.file_name =
                    std::path::Path::new(&self.workspaces.comparison.draft.source_a.local_path)
                        .file_name()
                        .and_then(|name| name.to_str())
                        .unwrap_or_default()
                        .to_owned();
                self.workspaces.comparison.draft.source_a.sha256.clear();
                self.workspaces.comparison.draft.source_a.duration_seconds = None;
                self.workspaces.comparison.draft.source_a.width = None;
                self.workspaces.comparison.draft.source_a.height = None;
                self.workspaces.comparison.draft.source_a.frame_rate = None;
                self.workspaces.comparison.draft.source_a.file_size_bytes = None;
                self.workspaces.comparison.draft.source_a.container_format = None;
                self.workspaces.comparison.draft.source_a.video_codec = None;
                self.workspaces
                    .comparison
                    .draft
                    .source_a
                    .extra
                    .remove("desktopMediaProbe");
                self.workspaces
                    .comparison
                    .draft
                    .source_a
                    .extra
                    .remove("mediaRegistryId");
            }
            let source_b_path_before = self.workspaces.comparison.draft.source_b.local_path.clone();
            let (source_b_changed, duration_b_changed) = source_b_result;
            if source_b_path_before != self.workspaces.comparison.draft.source_b.local_path {
                self.workspaces.comparison.draft.source_b.source_id =
                    format!("comparison-source-b-{}", uuid::Uuid::new_v4().simple());
                self.workspaces.comparison.draft.source_b.file_name =
                    std::path::Path::new(&self.workspaces.comparison.draft.source_b.local_path)
                        .file_name()
                        .and_then(|name| name.to_str())
                        .unwrap_or_default()
                        .to_owned();
                self.workspaces.comparison.draft.source_b.sha256.clear();
                self.workspaces.comparison.draft.source_b.duration_seconds = None;
                self.workspaces.comparison.draft.source_b.width = None;
                self.workspaces.comparison.draft.source_b.height = None;
                self.workspaces.comparison.draft.source_b.frame_rate = None;
                self.workspaces.comparison.draft.source_b.file_size_bytes = None;
                self.workspaces.comparison.draft.source_b.container_format = None;
                self.workspaces.comparison.draft.source_b.video_codec = None;
                self.workspaces
                    .comparison
                    .draft
                    .source_b
                    .extra
                    .remove("desktopMediaProbe");
                self.workspaces
                    .comparison
                    .draft
                    .source_b
                    .extra
                    .remove("mediaRegistryId");
            }
            changed |= source_a_changed || source_b_changed;
            let mut file_dialog_request = None;
            let mut inspect_source_a = false;
            let mut inspect_source_b = false;
            let can_choose_media = self
                .workspaces
                .comparison_tasks
                .file_dialog_running
                .is_none();
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(can_choose_media, egui::Button::new("Choisir la vidéo A…"))
                    .clicked()
                {
                    file_dialog_request = Some((
                        ComparisonProbeTarget::SourceA,
                        ComparisonFileDialogAction::Select,
                    ));
                }
                if ui
                    .add_enabled(can_choose_media, egui::Button::new("Choisir la vidéo B…"))
                    .clicked()
                {
                    file_dialog_request = Some((
                        ComparisonProbeTarget::SourceB,
                        ComparisonFileDialogAction::Select,
                    ));
                }
                let can_import = self.workspaces.comparison_tasks.import_running.is_none()
                    && self.workspaces.comparison_tasks.probe_running.is_none()
                    && active_matches
                    && can_choose_media;
                if ui
                    .add_enabled(can_import, egui::Button::new("Importer A dans Desktop…"))
                    .clicked()
                {
                    file_dialog_request = Some((
                        ComparisonProbeTarget::SourceA,
                        ComparisonFileDialogAction::Import,
                    ));
                }
                if ui
                    .add_enabled(can_import, egui::Button::new("Importer B dans Desktop…"))
                    .clicked()
                {
                    file_dialog_request = Some((
                        ComparisonProbeTarget::SourceB,
                        ComparisonFileDialogAction::Import,
                    ));
                }
                let can_probe = self.workspaces.comparison_tasks.probe_running.is_none()
                    && self.workspaces.comparison_tasks.import_running.is_none();
                inspect_source_a = ui
                    .add_enabled(can_probe, egui::Button::new("Mesurer A avec FFprobe"))
                    .clicked();
                inspect_source_b = ui
                    .add_enabled(can_probe, egui::Button::new("Mesurer B avec FFprobe"))
                    .clicked();
            });
            if let Some((target, action)) = file_dialog_request {
                self.start_comparison_file_dialog(target, action);
            }
            if inspect_source_a {
                self.start_comparison_probe(
                    ComparisonProbeTarget::SourceA,
                    self.workspaces.comparison.draft.source_a.local_path.clone(),
                );
            } else if inspect_source_b {
                self.start_comparison_probe(
                    ComparisonProbeTarget::SourceB,
                    self.workspaces.comparison.draft.source_b.local_path.clone(),
                );
            }
            if (duration_a_changed || duration_b_changed)
                && self
                    .workspaces
                    .comparison
                    .draft
                    .comparison_template_id
                    .as_deref()
                    != Some("custom")
            {
                self.workspaces.comparison.draft.regenerate_timeline();
            }
            for (label, path) in [
                (
                    "Ouvrir la source A",
                    self.workspaces.comparison.draft.source_a.local_path.clone(),
                ),
                (
                    "Ouvrir la source B",
                    self.workspaces.comparison.draft.source_b.local_path.clone(),
                ),
            ] {
                if !path.trim().is_empty() && ui.small_button(label).clicked() {
                    self.reveal_desktop_path(ui.ctx(), std::path::Path::new(&path), false);
                }
            }
            self.invalidate_stale_comparison_preview();
            let mut preview_target = None;
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(egui::RichText::new("Aperçu des vidéos importées").strong());
                ui.small("L’aperçu intégré vérifie à nouveau le SHA-256 et n’ouvre que les copies gérées dans Track Content Desktop. Importe d’abord le média s’il est encore référencé à son emplacement d’origine.");
                let can_preview = active_matches && !self.artifacts.jobs.busy();
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(
                            can_preview,
                            egui::Button::new("Prévisualiser A dans Desktop"),
                        )
                        .clicked()
                    {
                        preview_target = Some(ComparisonProbeTarget::SourceA);
                    }
                    if ui
                        .add_enabled(
                            can_preview,
                            egui::Button::new("Prévisualiser B dans Desktop"),
                        )
                        .clicked()
                    {
                        preview_target = Some(ComparisonProbeTarget::SourceB);
                    }
                    if ui
                        .add_enabled(
                            can_preview,
                            egui::Button::new("Prévisualiser l’intro dans Desktop"),
                        )
                        .clicked()
                    {
                        preview_target = Some(ComparisonProbeTarget::Intro);
                    }
                    if self.workspaces.comparison_tasks.preview_pending.is_some()
                        && ui.button("Annuler l’aperçu").clicked()
                    {
                        self.artifacts.jobs.cancel();
                        self.workspaces.comparison_tasks.preview_pending = None;
                        self.workspaces.comparison.notice =
                            Some("Préparation de l’aperçu annulée.".to_owned());
                    }
                });
                if let Some((_, target, _)) = &self.workspaces.comparison_tasks.preview_pending {
                    ui.small(format!(
                        "Vérification et décodage de la {} en arrière-plan…",
                        target.label()
                    ));
                }
            });
            if let Some(target) = preview_target {
                self.start_comparison_preview(target);
            }
            let show_comparison_preview = self
                .workspaces
                .comparison_tasks
                .preview_ref
                .as_ref()
                .is_some_and(|storage_ref| {
                    self.artifacts.video_preview_project_id
                        == self.workspaces.comparison.loaded_project_id
                        && self.comparison_preview_is_current(
                            &self.workspaces.comparison.loaded_project_id,
                            if self.workspaces.comparison.draft.source_a.local_path == *storage_ref
                            {
                                ComparisonProbeTarget::SourceA
                            } else if self.workspaces.comparison.draft.source_b.local_path
                                == *storage_ref
                            {
                                ComparisonProbeTarget::SourceB
                            } else {
                                ComparisonProbeTarget::Intro
                            },
                            storage_ref,
                        )
                });
            if show_comparison_preview {
                self.artifact_video_preview_screen(ui);
            }
        }

        if step == ComparisonStep::Story {
            ui.add_space(8.0);
            ui.heading("Données comparatives");
            changed |=
                comparison_price_editor(ui, "A", &mut self.workspaces.comparison.draft.price_a);
            changed |=
                comparison_price_editor(ui, "B", &mut self.workspaces.comparison.draft.price_b);

            ui.add_space(8.0);
            ui.heading("Textes et son");
            changed |= comparison_text_area(
                ui,
                "Accroche",
                &mut self.workspaces.comparison.draft.hook,
                65.0,
            );
            changed |= comparison_text_area(
                ui,
                "Révélation",
                &mut self.workspaces.comparison.draft.reveal,
                65.0,
            );
            changed |= comparison_text_area(
                ui,
                "Appel à l’action",
                &mut self.workspaces.comparison.draft.cta,
                65.0,
            );
            changed |= comparison_text_area(
                ui,
                "Note de voix off",
                &mut self.workspaces.comparison.draft.voice_over_note,
                55.0,
            );
            changed |= comparison_text_area(
                ui,
                "Note musique",
                &mut self.workspaces.comparison.draft.music_note,
                55.0,
            );
            let audio_path_before = self.workspaces.comparison.draft.audio.local_path.clone();
            let intro_path_before = self
                .workspaces
                .comparison
                .draft
                .intro_motion
                .local_path
                .clone();
            let audio_changed = {
                let audio = &mut self.workspaces.comparison.draft.audio;
                comparison_audio_editor(
                    ui,
                    "Audio optionnel",
                    &mut audio.enabled,
                    &mut audio.local_path,
                    &mut audio.file_name,
                    &mut audio.duration_seconds,
                    Some(&mut audio.start_seconds),
                    Some(&mut audio.volume),
                    Some(&mut audio.fade_in_seconds),
                    Some(&mut audio.fade_out_seconds),
                    &mut audio.notes,
                )
            };
            let intro_changed = {
                let intro = &mut self.workspaces.comparison.draft.intro_motion;
                comparison_audio_editor(
                    ui,
                    "Intro motion optionnelle",
                    &mut intro.enabled,
                    &mut intro.local_path,
                    &mut intro.file_name,
                    &mut intro.duration_seconds,
                    None,
                    None,
                    None,
                    None,
                    &mut intro.notes,
                )
            };
            if audio_path_before != self.workspaces.comparison.draft.audio.local_path {
                self.workspaces.comparison.draft.audio.duration_seconds = None;
                self.workspaces.comparison.draft.audio.sha256.clear();
                self.workspaces.comparison.draft.audio.file_size_bytes = None;
                self.workspaces.comparison.draft.audio.container_format = None;
                self.workspaces.comparison.draft.audio.audio_codecs.clear();
                self.workspaces
                    .comparison
                    .draft
                    .audio
                    .extra
                    .remove("desktopMediaProbe");
            }
            if intro_path_before != self.workspaces.comparison.draft.intro_motion.local_path {
                self.workspaces
                    .comparison
                    .draft
                    .intro_motion
                    .duration_seconds = None;
                self.workspaces.comparison.draft.intro_motion.width = None;
                self.workspaces.comparison.draft.intro_motion.height = None;
                self.workspaces.comparison.draft.intro_motion.frame_rate = None;
                self.workspaces.comparison.draft.intro_motion.sha256.clear();
                self.workspaces
                    .comparison
                    .draft
                    .intro_motion
                    .file_size_bytes = None;
                self.workspaces
                    .comparison
                    .draft
                    .intro_motion
                    .container_format = None;
                self.workspaces.comparison.draft.intro_motion.video_codec = None;
                self.workspaces
                    .comparison
                    .draft
                    .intro_motion
                    .extra
                    .remove("desktopMediaProbe");
            }
            changed |= audio_changed || intro_changed;
            if let Some(details) = self
                .workspaces
                .comparison
                .draft
                .audio
                .extra
                .get("desktopMediaProbe")
            {
                ui.small(format!(
                    "Mesure FFprobe audio : {}",
                    comparison_probe_summary(details)
                ));
            }
            if let Some(bytes) = self.workspaces.comparison.draft.audio.file_size_bytes {
                ui.small(format!(
                    "SHA-256 audio {} · {:.2} Mio",
                    &self.workspaces.comparison.draft.audio.sha256
                        [..self.workspaces.comparison.draft.audio.sha256.len().min(12)],
                    bytes as f64 / 1_048_576.0
                ));
            }
            if let Some(details) = self
                .workspaces
                .comparison
                .draft
                .intro_motion
                .extra
                .get("desktopMediaProbe")
            {
                ui.small(format!(
                    "Mesure FFprobe intro : {}",
                    comparison_probe_summary(details)
                ));
            }
            if let Some(bytes) = self
                .workspaces
                .comparison
                .draft
                .intro_motion
                .file_size_bytes
            {
                ui.small(format!(
                    "SHA-256 intro {} · {:.2} Mio",
                    &self.workspaces.comparison.draft.intro_motion.sha256[..self
                        .workspaces
                        .comparison
                        .draft
                        .intro_motion
                        .sha256
                        .len()
                        .min(12)],
                    bytes as f64 / 1_048_576.0
                ));
            }
            let mut file_dialog_request = None;
            let can_choose_media = self
                .workspaces
                .comparison_tasks
                .file_dialog_running
                .is_none();
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        can_choose_media,
                        egui::Button::new("Choisir un fichier audio…"),
                    )
                    .clicked()
                {
                    file_dialog_request = Some((
                        ComparisonProbeTarget::Audio,
                        ComparisonFileDialogAction::Select,
                    ));
                }
                if ui
                    .add_enabled(
                        can_choose_media,
                        egui::Button::new("Choisir une intro motion…"),
                    )
                    .clicked()
                {
                    file_dialog_request = Some((
                        ComparisonProbeTarget::Intro,
                        ComparisonFileDialogAction::Select,
                    ));
                }
                let can_import = self.workspaces.comparison_tasks.import_running.is_none()
                    && self.workspaces.comparison_tasks.probe_running.is_none()
                    && active_matches
                    && can_choose_media;
                if ui
                    .add_enabled(
                        can_import,
                        egui::Button::new("Importer l’audio dans Desktop…"),
                    )
                    .clicked()
                {
                    file_dialog_request = Some((
                        ComparisonProbeTarget::Audio,
                        ComparisonFileDialogAction::Import,
                    ));
                }
                if ui
                    .add_enabled(
                        can_import,
                        egui::Button::new("Importer l’intro dans Desktop…"),
                    )
                    .clicked()
                {
                    file_dialog_request = Some((
                        ComparisonProbeTarget::Intro,
                        ComparisonFileDialogAction::Import,
                    ));
                }
            });
            if let Some((target, action)) = file_dialog_request {
                self.start_comparison_file_dialog(target, action);
            }
            let mut inspect_audio = false;
            let mut inspect_intro = false;
            ui.horizontal_wrapped(|ui| {
                let can_probe = self.workspaces.comparison_tasks.probe_running.is_none()
                    && self.workspaces.comparison_tasks.import_running.is_none();
                inspect_audio = ui
                    .add_enabled(can_probe, egui::Button::new("Mesurer l’audio avec FFprobe"))
                    .clicked();
                inspect_intro = ui
                    .add_enabled(can_probe, egui::Button::new("Mesurer l’intro avec FFprobe"))
                    .clicked();
            });
            if inspect_audio {
                self.start_comparison_probe(
                    ComparisonProbeTarget::Audio,
                    self.workspaces.comparison.draft.audio.local_path.clone(),
                );
            } else if inspect_intro {
                self.start_comparison_probe(
                    ComparisonProbeTarget::Intro,
                    self.workspaces
                        .comparison
                        .draft
                        .intro_motion
                        .local_path
                        .clone(),
                );
            }
            let audio_preview_ready = active_matches
                && self.workspaces.comparison.draft.audio.sha256.len() == 64
                && self
                    .workspaces
                    .comparison
                    .draft
                    .audio
                    .sha256
                    .bytes()
                    .all(|byte| byte.is_ascii_hexdigit())
                && local_desktop_artifact_path(&self.workspaces.comparison.draft.audio.local_path)
                    .is_ok();
            if ui
                .add_enabled(
                    audio_preview_ready,
                    egui::Button::new("Écouter l’audio importé dans Desktop"),
                )
                .clicked()
            {
                self.start_comparison_audio_preview();
            }
            for (label, path) in [
                (
                    "Ouvrir l’audio",
                    self.workspaces.comparison.draft.audio.local_path.clone(),
                ),
                (
                    "Ouvrir l’intro motion",
                    self.workspaces
                        .comparison
                        .draft
                        .intro_motion
                        .local_path
                        .clone(),
                ),
            ] {
                if !path.trim().is_empty() && ui.small_button(label).clicked() {
                    self.reveal_desktop_path(ui.ctx(), std::path::Path::new(&path), false);
                }
            }
        }

        if changed {
            self.workspaces.comparison.draft.updated_at = crate::media::now_iso8601();
            self.workspaces.comparison.draft.plan_status = "brouillon".to_owned();
            self.workspaces.comparison.dirty = true;
            self.workspaces.comparison.preview = None;
        }
        if let Some((_, target, source, _, _, _)) = &self.workspaces.comparison_tasks.import_running
        {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!(
                        "Import Desktop · {} · {}",
                        target.label(),
                        source
                            .file_name()
                            .and_then(|name| name.to_str())
                            .unwrap_or("média")
                    ));
                    if ui.button("Annuler l’import").clicked() {
                        if let Some(cancelled) = &self.workspaces.comparison_tasks.import_cancel {
                            cancelled.store(true, Ordering::Relaxed);
                        }
                    }
                });
                if let Some((copied, total)) = self.workspaces.comparison_tasks.import_progress {
                    if total > 0 {
                        let fraction = (copied as f32 / total as f32).clamp(0.0, 1.0);
                        ui.add(
                            egui::ProgressBar::new(fraction)
                                .show_percentage()
                                .text(format!(
                                    "{:.2}/{:.2} Mio · copie et SHA-256",
                                    copied as f64 / 1_048_576.0,
                                    total as f64 / 1_048_576.0
                                )),
                        );
                    } else {
                        ui.small("Préparation de la copie…");
                    }
                }
                ui.small("Après la copie, FFprobe vérifie la piste attendue. Une annulation pendant FFprobe est appliquée à sa fin, au plus tard après le contrôle borné.");
            });
        }
        if let Some((_, target, _, path, _)) = &self.workspaces.comparison_tasks.probe_running {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!(
                        "Inspection de {} : FFprobe, puis empreinte complète SHA-256",
                        target.label()
                    ));
                    if ui.button("Annuler le calcul d’empreinte").clicked() {
                        if let Some(cancelled) = &self.workspaces.comparison_tasks.probe_cancel {
                            cancelled.store(true, Ordering::Relaxed);
                        }
                    }
                });
                if let Some((read, total)) = self.workspaces.comparison_tasks.probe_progress {
                    if total > 0 {
                        let fraction = (read as f32 / total as f32).clamp(0.0, 1.0);
                        ui.add(
                            egui::ProgressBar::new(fraction)
                                .show_percentage()
                                .text(format!(
                                    "{} · {:.2}/{:.2} Mio",
                                    path.file_name()
                                        .and_then(|name| name.to_str())
                                        .unwrap_or("média"),
                                    read as f64 / 1_048_576.0,
                                    total as f64 / 1_048_576.0
                                )),
                        );
                    } else {
                        ui.small("Lecture du fichier en cours…");
                    }
                }
                if self
                    .workspaces
                    .comparison_tasks
                    .probe_cancel
                    .as_ref()
                    .is_some_and(|cancelled| cancelled.load(Ordering::Relaxed))
                {
                    ui.small("Annulation demandée; FFprobe termine son contrôle borné avant l’arrêt du calcul SHA-256.");
                }
            });
        }

        if step == ComparisonStep::CapCut {
            ui.add_space(10.0);
            ui.heading("Précontrôle des sources et du plan");
            let preflight = self.workspaces.comparison.draft.preflight();
            if preflight.ready {
                ui.colored_label(
                    crate::ui_theme::success(ui),
                    "Sources présentes et plan cohérent.",
                );
            } else {
                for blocker in &preflight.blockers {
                    ui.colored_label(crate::ui_theme::error(ui), format!("Bloqué : {blocker}"));
                }
            }
            for warning in &preflight.warnings {
                ui.colored_label(
                    crate::ui_theme::warning(ui),
                    format!("À vérifier : {warning}"),
                );
            }
        }

        if step == ComparisonStep::Sequence {
            ui.label(format!(
                "{} segment(s) · {:.3} secondes · mode {}",
                self.workspaces.comparison.draft.timeline.len(),
                self.workspaces.comparison.draft.target_duration_seconds,
                self.workspaces
                    .comparison
                    .draft
                    .timeline_mode
                    .as_deref()
                    .unwrap_or("manuel")
            ));
            let mut timeline_changed = false;
            let mut remove_segment = None;
            let mut add_segment = false;
            let mut cursor_a = 0.0;
            let mut cursor_b = 0.0;
            let before_outro = self
                .workspaces
                .comparison
                .draft
                .timeline
                .last()
                .is_some_and(|segment| segment.layout == crate::comparison::Layout::TextOnly)
                && self.workspaces.comparison.draft.timeline.len() > 1;
            let insert_at = if before_outro {
                self.workspaces.comparison.draft.timeline.len() - 1
            } else {
                self.workspaces.comparison.draft.timeline.len()
            };
            for segment in self
                .workspaces
                .comparison
                .draft
                .timeline
                .iter()
                .take(insert_at)
            {
                if segment.layout == crate::comparison::Layout::TextOnly {
                    continue;
                }
                let duration = segment.end_seconds - segment.start_seconds;
                cursor_a = if crate::comparison::layout_shows_source(segment.layout, true) {
                    segment.source_a_start_seconds + duration
                } else {
                    segment.source_a_start_seconds
                };
                cursor_b = if crate::comparison::layout_shows_source(segment.layout, false) {
                    segment.source_b_start_seconds + duration
                } else {
                    segment.source_b_start_seconds
                };
            }
            let remaining_a = self
                .workspaces
                .comparison
                .draft
                .source_a
                .duration_seconds
                .map(|duration| (duration - cursor_a).max(0.0))
                .unwrap_or(0.0);
            let remaining_b = self
                .workspaces
                .comparison
                .draft
                .source_b
                .duration_seconds
                .map(|duration| (duration - cursor_b).max(0.0))
                .unwrap_or(0.0);
            let (add_layout, add_duration) = if remaining_a > 0.000001 && remaining_b > 0.000001 {
                (
                    crate::comparison::Layout::Split,
                    3.0f64.min(remaining_a).min(remaining_b),
                )
            } else if remaining_a > 0.000001 {
                (
                    crate::comparison::Layout::SourceAFull,
                    3.0f64.min(remaining_a),
                )
            } else if remaining_b > 0.000001 {
                (
                    crate::comparison::Layout::SourceBFull,
                    3.0f64.min(remaining_b),
                )
            } else {
                (crate::comparison::Layout::TextOnly, 0.0)
            };
            ui.horizontal_wrapped(|ui| {
            ui.label("Disposition A/B : curseurs indépendants, segments contigus, sources couvertes sans saut.");
            add_segment = ui.add_enabled(add_duration > 0.000001, egui::Button::new("+ Ajouter le prochain plan source")).clicked();
            if add_duration <= 0.000001 { ui.small("Les deux sources sont déjà entièrement couvertes."); }
        });
            let timeline_count = self.workspaces.comparison.draft.timeline.len();
            egui::ScrollArea::vertical()
                .max_height(460.0)
                .show(ui, |ui| {
                    for (index, segment) in self
                        .workspaces
                        .comparison
                        .draft
                        .timeline
                        .iter_mut()
                        .enumerate()
                    {
                        crate::ui_theme::workspace_panel(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(&segment.id);
                                ui.label("Sortie (s)");
                                timeline_changed |= ui
                                    .add(
                                        egui::DragValue::new(&mut segment.start_seconds)
                                            .speed(0.1)
                                            .range(0.0..=86400.0),
                                    )
                                    .changed();
                                ui.label("vers");
                                timeline_changed |= ui
                                    .add(
                                        egui::DragValue::new(&mut segment.end_seconds)
                                            .speed(0.1)
                                            .range(0.0..=86400.0),
                                    )
                                    .changed();
                                egui::ComboBox::from_id_salt(format!(
                                    "comparison-layout-{}",
                                    segment.id
                                ))
                                .selected_text(crate::comparison::layout_label(segment.layout))
                                .show_ui(ui, |ui| {
                                    for layout in crate::comparison::LAYOUTS {
                                        timeline_changed |= ui
                                            .selectable_value(
                                                &mut segment.layout,
                                                *layout,
                                                crate::comparison::layout_label(*layout),
                                            )
                                            .changed();
                                    }
                                });
                                if index > 0
                                    && index + 1 < timeline_count
                                    && ui.small_button("Supprimer").clicked()
                                {
                                    remove_segment = Some(segment.id.clone());
                                }
                            });
                            ui.horizontal_wrapped(|ui| {
                                ui.label("Départ A / B (s)");
                                timeline_changed |= ui
                                    .add(
                                        egui::DragValue::new(&mut segment.source_a_start_seconds)
                                            .speed(0.1)
                                            .range(0.0..=86400.0),
                                    )
                                    .changed();
                                timeline_changed |= ui
                                    .add(
                                        egui::DragValue::new(&mut segment.source_b_start_seconds)
                                            .speed(0.1)
                                            .range(0.0..=86400.0),
                                    )
                                    .changed();
                                timeline_changed |= ui
                                    .add(
                                        egui::TextEdit::singleline(&mut segment.caption)
                                            .desired_width(280.0)
                                            .hint_text("Texte / intention du plan"),
                                    )
                                    .changed();
                            });
                            timeline_changed |=
                                comparison_text_area(ui, "Note CapCut", &mut segment.note, 48.0);
                        });
                    }
                });
            if let Some(segment_id) = remove_segment {
                if let Some(index) = self
                    .workspaces
                    .comparison
                    .draft
                    .timeline
                    .iter()
                    .position(|segment| segment.id == segment_id)
                {
                    if index > 0 && index + 1 < self.workspaces.comparison.draft.timeline.len() {
                        let removed = self.workspaces.comparison.draft.timeline[index].clone();
                        let duration = removed.end_seconds - removed.start_seconds;
                        self.workspaces.comparison.draft.timeline.remove(index);
                        for segment in self
                            .workspaces
                            .comparison
                            .draft
                            .timeline
                            .iter_mut()
                            .skip(index)
                        {
                            segment.start_seconds -= duration;
                            segment.end_seconds -= duration;
                            if segment.layout != crate::comparison::Layout::TextOnly {
                                if crate::comparison::layout_shows_source(removed.layout, true) {
                                    segment.source_a_start_seconds -= duration;
                                }
                                if crate::comparison::layout_shows_source(removed.layout, false) {
                                    segment.source_b_start_seconds -= duration;
                                }
                            }
                        }
                        timeline_changed = true;
                    }
                }
            }
            if add_segment {
                let timeline = &mut self.workspaces.comparison.draft.timeline;
                let before_outro = timeline
                    .last()
                    .is_some_and(|segment| segment.layout == crate::comparison::Layout::TextOnly);
                let insert_at = if before_outro && timeline.len() > 1 {
                    timeline.len() - 1
                } else {
                    timeline.len()
                };
                let start = insert_at
                    .checked_sub(1)
                    .and_then(|index| timeline.get(index))
                    .map(|segment| segment.end_seconds)
                    .unwrap_or(0.0);
                if before_outro {
                    for segment in timeline.iter_mut().skip(insert_at) {
                        segment.start_seconds += add_duration;
                        segment.end_seconds += add_duration;
                    }
                }
                if add_duration > 0.000001 {
                    timeline.insert(
                        insert_at,
                        crate::comparison::Segment {
                            id: format!("comparison-segment-{}", uuid::Uuid::new_v4().simple()),
                            start_seconds: start,
                            end_seconds: start + add_duration,
                            layout: add_layout,
                            caption: "Nouveau plan".to_owned(),
                            source_a_start_seconds: 0.0,
                            source_b_start_seconds: 0.0,
                            note: String::new(),
                            extra: Default::default(),
                        },
                    );
                    if let Some(inserted) = timeline.get_mut(insert_at) {
                        inserted.source_a_start_seconds = cursor_a;
                        inserted.source_b_start_seconds = cursor_b;
                    }
                    timeline_changed = true;
                }
            }
            if timeline_changed {
                self.workspaces.comparison.draft.comparison_template_id = Some("custom".to_owned());
                self.workspaces.comparison.draft.timeline_mode = None;
                self.workspaces.comparison.draft.target_duration_seconds = self
                    .workspaces
                    .comparison
                    .draft
                    .timeline
                    .last()
                    .map(|segment| segment.end_seconds)
                    .unwrap_or(0.0);
                self.workspaces.comparison.draft.updated_at = crate::media::now_iso8601();
                self.workspaces.comparison.draft.plan_status = "brouillon".to_owned();
                self.workspaces.comparison.dirty = true;
            }
        }

        if step == ComparisonStep::CapCut {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Copier le manifeste JSON").clicked() {
                    let manifest = self.workspaces.comparison.draft.manifest(
                        &self.workspaces.comparison.loaded_project_id,
                        &project_title,
                    );
                    ui.ctx()
                        .copy_text(serde_json::to_string_pretty(&manifest).unwrap_or_default());
                }
                if ui.button("Copier le plan Markdown").clicked() {
                    ui.ctx()
                        .copy_text(self.workspaces.comparison.draft.markdown(&project_title));
                }
            });

            ui.add_space(10.0);
            ui.heading("Résultats récupérables");
            let comparison_artifacts = project_tool_artifacts(
                &self.workspaces.comparison.artifacts,
                &self.workspaces.comparison.loaded_project_id,
                "comparison",
            );
            if comparison_artifacts.is_empty() {
                ui.label("Aucun manifeste ou plan exporté pour ce projet.");
            } else {
                for artifact in &comparison_artifacts {
                    crate::ui_theme::workspace_panel(ui, |ui| {
                        self.module_artifact_actions(ui, artifact);
                    });
                }
            }
            let operations: Vec<_> = self
                .shell
                .operations
                .iter()
                .filter(|operation| {
                    operation.project_id == self.workspaces.comparison.loaded_project_id
                        && operation.tool_id == "comparison"
                })
                .cloned()
                .collect();
            if !operations.is_empty() {
                ui.add_space(8.0);
                ui.heading("Historique du projet");
                for operation in operations {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("{} · {}", operation.status, operation.operation_id));
                        if let Some(error) = operation.error {
                            ui.colored_label(crate::ui_theme::error(ui), error);
                        }
                    });
                }
            }
            self.artifact_audio_preview_screen(ui);
            self.render_module_action_shortcuts(ui, "comparison");
        }
    }
}
