use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc::{self, Receiver, RecvTimeoutError, TryRecvError},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use eframe::egui;
use serde_json::{Value, json};

use crate::editing_studio::{
    Composition, FramePoint, TimelineShareSnapshot, TimelineShareTarget, Version,
    extract_frame_png, extract_frame_png_at_us, hash_file, timeline_share_target_label,
};

#[path = "agent_context_share/continue_cuts.rs"]
mod continue_cuts;
#[path = "agent_context_share/comparison.rs"]
mod comparison;
#[path = "agent_context_share/share_menu.rs"]
mod share_menu;

pub(crate) use comparison::ComparisonExampleTarget;
pub(super) use comparison::comparison_instant_payload;
pub(super) use continue_cuts::{continue_cuts_availability, continue_cuts_payload};
pub(super) use share_menu::share_mode_icon_button;

pub(super) struct ExtraFrameAttachment {
    pub(super) filename: String,
    pub(super) label: String,
    pub(super) source_path: PathBuf,
    pub(super) expected_sha256: String,
    pub(super) timestamp_us: i64,
    pub(super) metadata: Value,
}

pub(super) enum FrameAttachment {
    RenderFile {
        source_path: PathBuf,
        expected_sha256: String,
        frame_index: u64,
        pts: i64,
        timestamp_us: i64,
        time_base_num: u32,
        time_base_den: u32,
    },
    CapturedComposition {
        receiver: Receiver<Result<Vec<u8>, String>>,
        pts: i64,
        timestamp_us: i64,
        time_base_num: u32,
        time_base_den: u32,
    },
}

pub(super) struct ContextSharePayload {
    pub(super) manifest: Value,
    pub(super) summary_markdown: String,
    pub(super) target_label: String,
    pub(super) clipboard_task_prompt: Option<String>,
    pub(super) frame: Option<FrameAttachment>,
    pub(super) extra_frames: Vec<ExtraFrameAttachment>,
}

#[derive(Clone, Debug)]
pub(super) struct ShareBundle {
    pub(super) folder: PathBuf,
    pub(super) manifest_path: PathBuf,
    pub(super) summary_path: PathBuf,
    pub(super) frame_path: Option<PathBuf>,
    pub(super) extra_frame_paths: Vec<(String, PathBuf)>,
    pub(super) clipboard_text: String,
    clipboard_task_prompt: Option<String>,
    target_label: String,
}

#[derive(Clone, Debug)]
pub(crate) struct ComparisonShareReceipt {
    pub folder: PathBuf,
    pub manifest_path: PathBuf,
    pub summary_path: PathBuf,
    pub clipboard_text: String,
    pub target_label: String,
    pub extra_frame_paths: Vec<(String, PathBuf)>,
}

pub(crate) fn share_comparison_bundle_sync(
    project_title: &str,
    composition: &Composition,
    playhead_us: i64,
    montage_png: Vec<u8>,
    examples: &[ComparisonExampleTarget],
) -> Result<ComparisonShareReceipt, String> {
    let (sender, receiver) = mpsc::channel();
    let _ = sender.send(Ok(montage_png));
    let payload = comparison::comparison_instant_payload(
        project_title,
        composition,
        composition.revision,
        false,
        playhead_us,
        receiver,
        examples,
    )?;
    let root = crate::desktop_data::root()?.join("agent-context-shares");
    let bundle = export_bundle_to(&root, payload, now_unix_ms())?;
    Ok(ComparisonShareReceipt {
        folder: bundle.folder,
        manifest_path: bundle.manifest_path,
        summary_path: bundle.summary_path,
        clipboard_text: bundle.clipboard_text,
        target_label: bundle.target_label,
        extra_frame_paths: bundle.extra_frame_paths,
    })
}

#[derive(Clone, Debug)]
pub(crate) struct ReviewInstantShareReceipt {
    pub folder: PathBuf,
    pub manifest_path: PathBuf,
    pub summary_path: PathBuf,
    pub clipboard_text: String,
    pub target_label: String,
}

/// Partage synchrone d’un instant de revue vidéo pour l’UI v2 (`--ui=v2`),
/// même charge utile et même dossier de partage que le bouton `Partager cet
/// instant` d’egui.
pub(crate) fn share_review_instant_sync(
    project_title: &str,
    project_id: &str,
    render_id: &str,
    version: &Version,
    frame: FramePoint,
) -> Result<ReviewInstantShareReceipt, String> {
    let payload = review_instant_payload(
        project_title,
        project_id,
        "editing-studio.video-review",
        render_id,
        version,
        frame,
    )?;
    let root = crate::desktop_data::root()?.join("agent-context-shares");
    let bundle = export_bundle_to(&root, payload, now_unix_ms())?;
    Ok(ReviewInstantShareReceipt {
        folder: bundle.folder,
        manifest_path: bundle.manifest_path,
        summary_path: bundle.summary_path,
        clipboard_text: bundle.clipboard_text,
        target_label: bundle.target_label,
    })
}

/// Partage synchrone d’une sélection de passages/clips pour l’UI v2 (`--ui=v2`),
/// même charge utile et même dossier `agent-context-shares/` que le bouton
/// `Partager cette sélection` d’egui.
pub(crate) fn share_composition_selection_sync(
    project_title: &str,
    composition: &Composition,
    targets: Vec<TimelineShareTarget>,
    dirty: bool,
    playhead_us: i64,
    fallback_clip_id: Option<&str>,
) -> Result<ReviewInstantShareReceipt, String> {
    let snapshot = if targets.is_empty() {
        None
    } else {
        Some(TimelineShareSnapshot {
            context: crate::editing_studio::TimelineShareContext {
                project_id: composition.project_id.clone(),
                composition_id: composition.composition_id.clone(),
                composition_revision: composition.revision,
                edit_revision: composition.revision,
                fps_num: composition.fps_num,
                fps_den: composition.fps_den,
            },
            targets,
        })
    };
    let payload = selection_payload(
        project_title,
        snapshot.as_ref(),
        composition,
        composition.revision,
        dirty,
        playhead_us,
        fallback_clip_id,
    )?;
    let root = crate::desktop_data::root()?.join("agent-context-shares");
    let bundle = export_bundle_to(&root, payload, now_unix_ms())?;
    Ok(ReviewInstantShareReceipt {
        folder: bundle.folder,
        manifest_path: bundle.manifest_path,
        summary_path: bundle.summary_path,
        clipboard_text: bundle.clipboard_text,
        target_label: bundle.target_label,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum ShareSurface {
    ReviewInstant,
    CompositionSelection,
    CompositionShareMenu,
    ComparisonGlobal,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ContinuationAvailabilityKey {
    pub(super) project_id: String,
    pub(super) composition_id: String,
    pub(super) composition_revision: u64,
    pub(super) edit_revision: u64,
    pub(super) dirty: bool,
    pub(super) saving: bool,
    pub(super) selection_fingerprint: u64,
}

enum ShareWorkerEvent {
    Finished(Result<ShareBundle, String>),
}

struct FolderOpenEvent {
    generation: u64,
    folder: PathBuf,
    result: Result<(), String>,
}

#[derive(Default)]
pub(super) struct ContextShareUiState {
    receiver: Option<Receiver<ShareWorkerEvent>>,
    folder_open_receiver: Option<Receiver<FolderOpenEvent>>,
    folder_open_generation: u64,
    folder_open_target: Option<PathBuf>,
    busy: bool,
    feedback_surface: Option<ShareSurface>,
    feedback: Option<ShareFeedback>,
    folder_open_error: Option<String>,
    continuation_availability_key: Option<ContinuationAvailabilityKey>,
    continuation_availability: Option<Result<(usize, usize), String>>,
}

enum ShareFeedback {
    Success(ShareBundle),
    Error(String),
}

impl ContextShareUiState {
    pub(super) fn is_busy(&self) -> bool {
        self.busy
    }

    pub(super) fn report_error(&mut self, surface: ShareSurface, error: String) {
        self.feedback_surface = Some(surface);
        self.feedback = Some(ShareFeedback::Error(error));
    }

    pub(super) fn continuation_availability(
        &mut self,
        menu_open: bool,
        key: impl FnOnce() -> ContinuationAvailabilityKey,
        resolve: impl FnOnce() -> Result<(usize, usize), String>,
    ) -> Option<Result<(usize, usize), String>> {
        if !menu_open {
            self.continuation_availability_key = None;
            self.continuation_availability = None;
            return None;
        }
        let key = key();
        if self.continuation_availability_key.as_ref() != Some(&key) {
            self.continuation_availability_key = Some(key);
            self.continuation_availability = None;
        }
        if self.continuation_availability.is_none() {
            self.continuation_availability = Some(resolve());
        }
        self.continuation_availability.clone()
    }

    pub(super) fn start(
        &mut self,
        surface: ShareSurface,
        payload: ContextSharePayload,
    ) -> Result<(), String> {
        if self.busy {
            return Err("Un partage de contexte est déjà en cours.".into());
        }
        self.folder_open_generation = self.folder_open_generation.wrapping_add(1).max(1);
        self.folder_open_receiver = None;
        self.folder_open_target = None;
        let desktop_root = crate::desktop_data::root()?.join("agent-context-shares");
        let captured_at_unix_ms = now_unix_ms();
        let (sender, receiver) = mpsc::channel();
        thread::Builder::new()
            .name("agent-context-share".into())
            .spawn(move || {
                let result = export_bundle_to(&desktop_root, payload, captured_at_unix_ms);
                let _ = sender.send(ShareWorkerEvent::Finished(result));
            })
            .map_err(|error| format!("Impossible de préparer le partage : {error}"))?;
        self.receiver = Some(receiver);
        self.feedback_surface = Some(surface);
        self.feedback = None;
        self.folder_open_error = None;
        self.busy = true;
        Ok(())
    }

    pub(super) fn poll(&mut self, ctx: &egui::Context) {
        self.poll_folder_open(ctx);
        let Some(receiver) = self.receiver.as_ref() else {
            return;
        };
        let event = receiver.try_recv();
        match event {
            Ok(ShareWorkerEvent::Finished(Ok(bundle))) => {
                ctx.copy_text(bundle.clipboard_text.clone());
                self.feedback = Some(ShareFeedback::Success(bundle));
                self.folder_open_error = None;
                self.busy = false;
                self.receiver = None;
            }
            Ok(ShareWorkerEvent::Finished(Err(error))) => {
                self.feedback = Some(ShareFeedback::Error(error));
                self.busy = false;
                self.receiver = None;
            }
            Err(TryRecvError::Disconnected) => {
                self.feedback = Some(ShareFeedback::Error(
                    "Le partage s’est interrompu avant sa finalisation.".into(),
                ));
                self.busy = false;
                self.receiver = None;
            }
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(80));
            }
        }
    }

    fn poll_folder_open(&mut self, ctx: &egui::Context) {
        let Some(receiver) = self.folder_open_receiver.take() else {
            return;
        };
        match receiver.try_recv() {
            Ok(event) => {
                let is_current =
                    self.folder_open_context_is_current(event.generation, &event.folder);
                if is_current {
                    self.folder_open_error = event.result.err().map(|error| {
                        format!(
                            "Impossible d’ouvrir le dossier de partage {} : {error}",
                            event.folder.display()
                        )
                    });
                }
            }
            Err(TryRecvError::Empty) => {
                self.folder_open_receiver = Some(receiver);
                ctx.request_repaint_after(Duration::from_millis(80));
            }
            Err(TryRecvError::Disconnected) => {
                if let Some(folder) = self.folder_open_target.as_ref()
                    && self.folder_open_context_is_current(self.folder_open_generation, folder) {
                        self.folder_open_error = Some(format!(
                            "Le worker d’ouverture du dossier de partage {} s’est arrêté sans résultat.",
                            folder.display()
                        ));
                    }
            }
        }
    }

    fn folder_open_context_is_current(&self, generation: u64, folder: &Path) -> bool {
        self.folder_open_generation == generation
            && self.folder_open_target.as_deref() == Some(folder)
            && matches!(
                self.feedback.as_ref(),
                Some(ShareFeedback::Success(bundle)) if bundle.folder.as_path() == folder
            )
    }

    fn start_folder_open(&mut self, ctx: &egui::Context, folder: PathBuf) {
        self.start_folder_open_with(
            ctx,
            folder,
            |folder| open_folder(&folder),
            spawn_folder_open_worker,
        );
    }

    fn start_folder_open_with(
        &mut self,
        ctx: &egui::Context,
        folder: PathBuf,
        launch: impl FnOnce(PathBuf) -> Result<(), String> + Send + 'static,
        spawn: impl FnOnce(Box<dyn FnOnce() + Send + 'static>) -> Result<(), String>,
    ) {
        if self.folder_open_receiver.is_some() {
            return;
        }
        self.folder_open_generation = self.folder_open_generation.wrapping_add(1).max(1);
        let generation = self.folder_open_generation;
        self.folder_open_target = Some(folder.clone());
        self.folder_open_error = None;
        let (sender, receiver) = mpsc::channel();
        let worker_ctx = ctx.clone();
        let worker_folder = folder.clone();
        let task = Box::new(move || {
            let result = launch(worker_folder.clone());
            let _ = sender.send(FolderOpenEvent {
                generation,
                folder: worker_folder,
                result,
            });
            worker_ctx.request_repaint();
        });
        match spawn(task) {
            Ok(()) => self.folder_open_receiver = Some(receiver),
            Err(error) => {
                self.folder_open_error = Some(format!(
                    "Impossible de démarrer l’ouverture du dossier de partage {} : {error}",
                    folder.display()
                ));
                ctx.request_repaint();
            }
        }
    }

    pub(super) fn feedback_ui(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        surface: &ShareSurface,
    ) {
        self.poll(ctx);
        if self.feedback_surface.as_ref() != Some(surface) {
            return;
        }
        let success = match self.feedback.as_ref() {
            Some(ShareFeedback::Success(bundle)) => Some((
                bundle.folder.clone(),
                bundle.clipboard_task_prompt.is_some(),
            )),
            _ => None,
        };
        if let Some((folder, includes_task)) = success {
            let message = if includes_task {
                "Consigne et contexte copiés — colle-les dans ton agent"
            } else {
                "Contexte copié — colle-le dans ton agent"
            };
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new(message)
                        .color(egui::Color32::from_rgb(129, 205, 153))
                        .strong(),
                );
                if self.folder_open_receiver.is_some() {
                    ui.label("Ouverture du dossier en cours…");
                } else if ui.small_button("Ouvrir le dossier").clicked() {
                    self.start_folder_open(ctx, folder.clone());
                }
            });
            if let Some(error) = self.folder_open_error.as_deref() {
                ui.label(egui::RichText::new(error).color(ui.visuals().error_fg_color));
            }
        } else if let Some(ShareFeedback::Error(error)) = self.feedback.as_ref() {
            let error = error.clone();
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(error).color(ui.visuals().error_fg_color));
                ui.label("Corrige le problème puis relance le partage.")
                    .on_hover_text("Le montage et le presse-papiers n’ont pas été modifiés.");
            });
        }
    }

    pub(super) fn card_feedback_ui(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        surface: &ShareSurface,
    ) {
        self.poll(ctx);
        if self.feedback_surface.as_ref() != Some(surface) {
            return;
        }
        let success = match self.feedback.as_ref() {
            Some(ShareFeedback::Success(bundle)) => Some((
                bundle.folder.clone(),
                bundle.clipboard_task_prompt.is_some(),
            )),
            _ => None,
        };
        let error = match self.feedback.as_ref() {
            Some(ShareFeedback::Error(error)) => Some(error.clone()),
            _ => None,
        };
        if success.is_none() && error.is_none() {
            return;
        }
        let is_success = success.is_some();
        egui::Frame::new()
            .fill(if is_success {
                egui::Color32::from_rgb(22, 38, 30)
            } else {
                egui::Color32::from_rgb(45, 30, 29)
            })
            .stroke(egui::Stroke::new(
                1.0,
                if is_success {
                    egui::Color32::from_rgb(32, 64, 46)
                } else {
                    egui::Color32::from_rgb(76, 45, 42)
                },
            ))
            .corner_radius(egui::CornerRadius::same(4))
            .inner_margin(egui::Margin::symmetric(8, 5))
            .show(ui, |ui| {
                if let Some((folder, includes_task)) = success {
                    let message = if includes_task {
                        "Consigne et contexte copiés — colle-les dans ton agent"
                    } else {
                        "Contexte copié — colle-le dans ton agent"
                    };
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            egui::RichText::new("•")
                                .color(egui::Color32::from_rgb(74, 222, 128))
                                .size(12.0),
                        );
                        ui.label(
                            egui::RichText::new(message)
                                .color(egui::Color32::from_rgb(129, 205, 153))
                                .size(11.0),
                        );
                        if self.folder_open_receiver.is_some() {
                            ui.label(
                                egui::RichText::new("Ouverture du dossier…")
                                    .color(super::editing_studio_theme::ACCENT())
                                    .size(11.0),
                            );
                        } else if ui
                            .link(
                                egui::RichText::new("Ouvrir le dossier ↗")
                                    .color(super::editing_studio_theme::ACCENT())
                                    .size(11.0),
                            )
                            .clicked()
                        {
                            self.start_folder_open(ctx, folder.clone());
                        }
                    });
                    if let Some(error) = self.folder_open_error.as_deref() {
                        ui.label(
                            egui::RichText::new(error)
                                .color(ui.visuals().error_fg_color)
                                .size(11.0),
                        );
                    }
                } else if let Some(error) = error {
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new(format!("• {error}"))
                                .color(ui.visuals().error_fg_color)
                                .size(11.0),
                        );
                        ui.label("Corrige le problème puis relance le partage.")
                            .on_hover_text(
                                "Le montage et le presse-papiers n’ont pas été modifiés.",
                            );
                    });
                }
            });
    }
}

pub(super) fn share_button(
    ui: &mut egui::Ui,
    state: &mut ContextShareUiState,
    surface: ShareSurface,
    enabled: bool,
    label: &str,
    payload: impl FnOnce() -> Result<ContextSharePayload, String>,
) {
    let button_label = if state.is_busy() {
        "Préparation…"
    } else {
        label
    };
    if ui
        .add_enabled(enabled && !state.is_busy(), egui::Button::new(button_label))
        .clicked()
    {
        match payload().and_then(|payload| state.start(surface.clone(), payload)) {
            Ok(()) => {}
            Err(error) => {
                state.feedback_surface = Some(surface);
                state.feedback = Some(ShareFeedback::Error(error));
            }
        }
    }
}

pub(super) fn selection_payload(
    project_title: &str,
    snapshot: Option<&TimelineShareSnapshot>,
    composition: &Composition,
    edit_revision: u64,
    dirty: bool,
    playhead_us: i64,
    fallback_clip_id: Option<&str>,
) -> Result<ContextSharePayload, String> {
    if let Some(context) = snapshot.map(|snapshot| &snapshot.context)
        && (context.project_id != composition.project_id
            || context.composition_id != composition.composition_id
            || context.composition_revision != composition.revision
            || context.edit_revision != edit_revision)
    {
        return Err("Le projet ou le montage a changé avant la capture du partage.".into());
    }

    let mut targets = snapshot
        .map(|snapshot| snapshot.targets.clone())
        .unwrap_or_default();
    if targets.is_empty()
        && let Some(clip_id) = fallback_clip_id.filter(|id| composition.clip_exists(id))
    {
        targets.push(TimelineShareTarget::Clip {
            clip_id: clip_id.to_owned(),
        });
    }
    if targets.is_empty() {
        return Err("Sélectionne un clip ou une plage dans la timeline.".into());
    }

    let (target_values, useful_paths) = targets
        .iter()
        .enumerate()
        .map(|(index, target)| {
            target_value(composition, target, index)
                .ok_or_else(|| "Une cible de partage n’existe plus dans ce montage.".to_owned())
        })
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .fold((Vec::new(), Vec::new()), |(mut values, mut paths), pair| {
            values.push(pair.0);
            paths.extend(pair.1);
            (values, paths)
        });

    let target_label = if target_values.len() == 1 {
        target_values[0]["label"]
            .as_str()
            .unwrap_or("Sélection")
            .to_owned()
    } else {
        format!("{} cibles de timeline", target_values.len())
    };
    let summary = selection_summary(
        project_title,
        &target_values,
        dirty,
        composition.revision,
        edit_revision,
    );
    Ok(ContextSharePayload {
        manifest: json!({
            "source_surface":"editing-studio.timeline",
            "project":{"project_id":composition.project_id,"title":project_title},
            "composition":{
                "composition_id":composition.composition_id,
                "name":composition.name,
                "saved_revision":composition.revision,
                "edit_revision":edit_revision,
                "has_unsaved_changes":dirty,
                "playhead_us":playhead_us,
                "fps":{"num":composition.fps_num,"den":composition.fps_den},
                "canvas":{"width":composition.width,"height":composition.height}
            },
            "targets":target_values,
            "useful_paths":deduplicate_paths(useful_paths),
            "image":null
        }),
        summary_markdown: summary,
        target_label,
        clipboard_task_prompt: None,
        frame: None,
        extra_frames: Vec::new(),
    })
}

pub(super) fn review_instant_payload(
    project_title: &str,
    project_id: &str,
    surface: &str,
    render_id: &str,
    version: &Version,
    frame: FramePoint,
) -> Result<ContextSharePayload, String> {
    let timecode = format_timestamp_us(frame.timestamp_us);
    let version_value = serde_json::to_value(version)
        .map_err(|error| format!("Lecture des métadonnées du rendu impossible : {error}"))?;
    let source_path = PathBuf::from(&version.storage_path);
    let payload = ContextSharePayload {
        manifest: json!({
            "source_surface":surface,
            "project":{"project_id":project_id,"title":project_title},
            "target":{"kind":"instant","timecode":timecode,"timestamp_us":frame.timestamp_us},
            "render":{"render_id":render_id},
            "version":version_value,
            "frame":{
                "frame_index":frame.frame_index,
                "pts":frame.pts,
                "timestamp_us":frame.timestamp_us,
                "time_base":{"num":version.time_base_num,"den":version.time_base_den}
            },
            "useful_paths":[absolute_path(&version.storage_path)],
            "image":null
        }),
        summary_markdown: format!(
            "# Instant de revue vidéo\n\n- Projet : {project_title}\n- Rendu : `{render_id}`\n- Version : `{}` (`{}`)\n- Timecode exact : {timecode}\n- Index de frame : {}\n- PTS : {}\n\nL’image est extraite du fichier source et vérifiée contre son SHA-256 pendant le partage.",
            version.version_id, version.version_number, frame.frame_index, frame.pts
        ),
        target_label: format!("Instant {timecode}"),
        clipboard_task_prompt: None,
        frame: Some(FrameAttachment::RenderFile {
            source_path,
            expected_sha256: version.sha256.clone(),
            frame_index: frame.frame_index,
            pts: frame.pts,
            timestamp_us: frame.timestamp_us,
            time_base_num: version.time_base_num,
            time_base_den: version.time_base_den,
        }),
        extra_frames: Vec::new(),
    };
    if project_id.trim().is_empty() {
        return Err("Aucun projet actif ne permet de partager cet instant.".into());
    }
    Ok(payload)
}

pub(super) fn composition_instant_payload(
    project_title: &str,
    composition: &Composition,
    edit_revision: u64,
    dirty: bool,
    playhead_us: i64,
    frame_capture: Receiver<Result<Vec<u8>, String>>,
) -> Result<ContextSharePayload, String> {
    if composition.project_id.trim().is_empty() {
        return Err("Aucun projet actif ne permet de partager cet instant.".into());
    }
    let frame_us = ((1_000_000_i128 * i128::from(composition.fps_den.max(1)))
        / i128::from(composition.fps_num.max(1)))
    .max(1) as i64;
    let start_us = playhead_us.max(0);
    let end_us = start_us.saturating_add(frame_us);
    let (mut active_content, useful_paths) = target_value(
        composition,
        &TimelineShareTarget::Range {
            start_us,
            end_us,
            track_ids: None,
        },
        0,
    )
    .ok_or_else(|| "Impossible de figer le contenu visible à cet instant.".to_owned())?;
    active_content["label"] = json!("Instant");
    let timecode = format_timestamp_us(start_us);
    let summary = format!(
        "# Instant du montage\n\n- Projet : {project_title}\n- Composition : `{}`\n- Timecode : {timecode}\n- Révision enregistrée : {}\n- Révision de travail : {edit_revision}\n- Modifications non enregistrées : {}\n- Éléments présents à cet instant : {}\n\nL’image PNG est capturée depuis le moteur PixiJS au timecode exact. Le manifeste décrit aussi les clips actifs, leurs médias, pistes, bornes et réglages.",
        composition.composition_id,
        composition.revision,
        if dirty { "oui" } else { "non" },
        active_content["clips"].as_array().map_or(0, Vec::len)
    );
    Ok(ContextSharePayload {
        manifest: json!({
            "source_surface":"editing-studio.timeline.preview",
            "project":{"project_id":composition.project_id,"title":project_title},
            "target":{"kind":"instant","timecode":timecode,"timestamp_us":start_us,"frame_duration_us":frame_us},
            "composition":{
                "composition_id":composition.composition_id,
                "name":composition.name,
                "saved_revision":composition.revision,
                "edit_revision":edit_revision,
                "has_unsaved_changes":dirty,
                "playhead_us":start_us,
                "fps":{"num":composition.fps_num,"den":composition.fps_den},
                "canvas":{"width":composition.width,"height":composition.height}
            },
            "active_content":active_content,
            "useful_paths":deduplicate_paths(useful_paths),
            "image":null
        }),
        summary_markdown: summary,
        target_label: format!("Instant {timecode}"),
        clipboard_task_prompt: None,
        frame: Some(FrameAttachment::CapturedComposition {
            receiver: frame_capture,
            // The Pixi renderer seeks on the microsecond timeline, so describe
            // its capture using the same exact timestamp rather than a rounded
            // nominal frame index from the composition FPS.
            pts: start_us,
            timestamp_us: start_us,
            time_base_num: 1,
            time_base_den: 1_000_000,
        }),
        extra_frames: Vec::new(),
    })
}

fn target_value(
    composition: &Composition,
    target: &TimelineShareTarget,
    index: usize,
) -> Option<(Value, Vec<String>)> {
    let label = timeline_share_target_label(index);
    match target {
        TimelineShareTarget::Clip { clip_id } => {
            let clip = clip_value(composition, clip_id)?;
            let paths = clip["media"]
                .get("path")
                .and_then(Value::as_str)
                .map(|path| vec![path.to_owned()])
                .unwrap_or_default();
            Some((json!({"label":label,"kind":"clip","clip":clip}), paths))
        }
        TimelineShareTarget::Range {
            start_us,
            end_us,
            track_ids,
        } => {
            if end_us <= start_us {
                return None;
            }
            let mut paths = Vec::new();
            let clips = all_clip_ids(composition)
                .into_iter()
                .filter_map(|clip_id| {
                    let mut clip = clip_value(composition, &clip_id)?;
                    let clip_start = clip["bounds"]["start_us"].as_i64()?;
                    let clip_end = clip["bounds"]["end_us"].as_i64()?;
                    let track_id = clip["track"]["track_id"].as_str().unwrap_or_default();
                    if clip_start >= *end_us
                        || clip_end <= *start_us
                        || track_ids
                            .as_ref()
                            .is_some_and(|tracks| !tracks.iter().any(|id| id == track_id))
                    {
                        return None;
                    }
                    let overlap_start = clip_start.max(*start_us);
                    let overlap_end = clip_end.min(*end_us);
                    clip["timeline_overlap"] = json!({
                        "start_us":overlap_start,
                        "end_us":overlap_end,
                        "duration_us":overlap_end.saturating_sub(overlap_start)
                    });
                    clip["source_overlap"] = source_bounds_for_interval(
                        composition,
                        &clip_id,
                        overlap_start,
                        overlap_end,
                    )
                    .unwrap_or(Value::Null);
                    if let Some(path) = clip["media"]["path"].as_str() {
                        paths.push(path.to_owned());
                    }
                    Some(clip)
                })
                .collect::<Vec<_>>();
            let mut clips = clips;
            clips.sort_by(|left, right| {
                left["bounds"]["start_us"]
                    .as_i64()
                    .unwrap_or_default()
                    .cmp(&right["bounds"]["start_us"].as_i64().unwrap_or_default())
                    .then_with(|| {
                        left["clip_id"]
                            .as_str()
                            .unwrap_or_default()
                            .cmp(right["clip_id"].as_str().unwrap_or_default())
                    })
            });
            Some((
                json!({
                    "label":label,
                    "kind":"range",
                    "timeline_bounds":{"start_us":start_us,"end_us":end_us},
                    "track_ids":track_ids,
                    "clips":clips
                }),
                paths,
            ))
        }
    }
}

fn clip_value(composition: &Composition, clip_id: &str) -> Option<Value> {
    let (kind, clip, start_us, stored_start_us, duration_us, asset_id) = if let Some(clip) =
        composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == clip_id)
    {
        (
            "video",
            serde_json::to_value(clip).ok()?,
            clip.start_us,
            clip.start_us,
            clip.duration_us,
            Some(clip.asset_id.as_str()),
        )
    } else if let Some(clip) = composition
        .image_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
    {
        (
            "image",
            serde_json::to_value(clip).ok()?,
            clip.start_us,
            clip.start_us,
            clip.duration_us,
            Some(clip.asset_id.as_str()),
        )
    } else if let Some(clip) = composition
        .text_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
    {
        (
            "text",
            serde_json::to_value(clip).ok()?,
            clip.start_us,
            clip.start_us,
            clip.duration_us,
            None,
        )
    } else if let Some(clip) = composition
        .audio_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
    {
        (
            "audio",
            serde_json::to_value(clip).ok()?,
            composition.effective_audio_clip_start_us(&clip.clip_id, clip.start_us),
            clip.start_us,
            clip.duration_us,
            Some(clip.asset_id.as_str()),
        )
    } else {
        return None;
    };
    let track_id = composition.track_id_for_clip(clip_id).unwrap_or_default();
    let track = composition
        .tracks
        .iter()
        .find(|track| track.track_id == track_id);
    let asset = asset_id.and_then(|asset_id| composition.asset(asset_id));
    let media = asset.map(|asset| {
        let absolute_path = absolute_path(&asset.path);
        json!({
            "asset_id":asset.asset_id,
            "kind":asset.kind,
            "name":asset.name,
            "path":absolute_path,
            "sha256":asset.sha256,
            "available":Path::new(&absolute_path).is_file(),
            "duration_us":asset.duration_us,
            "width":asset.width,
            "height":asset.height,
            "fps_num":asset.fps_num,
            "fps_den":asset.fps_den,
            "waveform_path":asset.waveform_path
        })
    });
    let keyframes = composition
        .keyframes
        .iter()
        .filter(|keyframe| keyframe.clip_id == clip_id)
        .collect::<Vec<_>>();
    let end_us = start_us.saturating_add(duration_us);
    let source_bounds = source_bounds_for_interval(composition, clip_id, start_us, end_us);
    let mut parameters = json!({
        "keyframes":keyframes,
        "linked_clip_group":composition.linked_clip_group(clip_id),
    });
    if kind == "video" {
        parameters["playback_rate"] = json!(composition.video_playback_rate(clip_id));
    }
    Some(json!({
        "clip_id":clip_id,
        "kind":kind,
        "clip":clip,
        "track":{"track_id":track_id,"name":track.map(|track| track.name.as_str())},
        "bounds":{
            "start_us":start_us,
            "stored_start_us":stored_start_us,
            "start_offset_us":start_us.saturating_sub(stored_start_us),
            "end_us":end_us,
            "duration_us":duration_us
        },
        "source_bounds":source_bounds,
        "parameters":parameters,
        "media":media
    }))
}

fn source_bounds_for_interval(
    composition: &Composition,
    clip_id: &str,
    overlap_start_us: i64,
    overlap_end_us: i64,
) -> Option<Value> {
    if let Some(clip) = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
    {
        let rate = composition.video_playback_rate(clip_id);
        let relative_start = overlap_start_us.saturating_sub(clip.start_us);
        let source_start =
            clip.source_in_us
                .saturating_add(crate::editing_studio::scale_video_time_us(
                    relative_start,
                    rate,
                ));
        let source_end =
            clip.source_in_us
                .saturating_add(crate::editing_studio::scale_video_time_us(
                    overlap_end_us.saturating_sub(clip.start_us),
                    rate,
                ));
        return Some(json!({
            "start_us":source_start,
            "end_us":source_end,
            "playback_rate":rate
        }));
    }
    if let Some(clip) = composition
        .audio_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
    {
        let timeline_start =
            composition.effective_audio_clip_start_us(&clip.clip_id, clip.start_us);
        let source_start = clip
            .source_in_us
            .saturating_add(overlap_start_us.saturating_sub(timeline_start));
        let source_duration = overlap_end_us.saturating_sub(overlap_start_us);
        return Some(json!({
            "start_us":source_start,
            "end_us":source_start.saturating_add(source_duration)
        }));
    }
    None
}

fn all_clip_ids(composition: &Composition) -> Vec<String> {
    composition
        .video_clips
        .iter()
        .map(|clip| clip.clip_id.clone())
        .chain(
            composition
                .image_clips
                .iter()
                .map(|clip| clip.clip_id.clone()),
        )
        .chain(
            composition
                .text_clips
                .iter()
                .map(|clip| clip.clip_id.clone()),
        )
        .chain(
            composition
                .audio_clips
                .iter()
                .map(|clip| clip.clip_id.clone()),
        )
        .collect()
}

fn selection_summary(
    project_title: &str,
    targets: &[Value],
    dirty: bool,
    saved_revision: u64,
    edit_revision: u64,
) -> String {
    let mut lines = vec![
        "# Contexte de montage à partager".to_owned(),
        String::new(),
        format!("- Projet : {project_title}"),
        format!("- Cibles : {}", targets.len()),
        format!(
            "- Modifications non enregistrées : {}",
            if dirty { "oui" } else { "non" }
        ),
        format!("- Révision enregistrée : {saved_revision}"),
        format!("- Révision de travail : {edit_revision}"),
        String::new(),
        "## Repères".to_owned(),
        String::new(),
    ];
    for target in targets {
        let label = target["label"].as_str().unwrap_or("?");
        match target["kind"].as_str() {
            Some("range") => {
                let start_us = target["timeline_bounds"]["start_us"].as_i64().unwrap_or(0);
                let end_us = target["timeline_bounds"]["end_us"].as_i64().unwrap_or(0);
                lines.push(format!(
                    "- **{label}** — {} → {} · {} clip(s)",
                    format_timestamp_us(start_us),
                    format_timestamp_us(end_us),
                    target["clips"].as_array().map_or(0, Vec::len)
                ));
            }
            Some("clip") => {
                let clip = &target["clip"];
                lines.push(format!(
                    "- **{label}** — clip `{}` · {} → {} · piste {}",
                    clip["clip_id"].as_str().unwrap_or("inconnu"),
                    format_timestamp_us(clip["bounds"]["start_us"].as_i64().unwrap_or(0)),
                    format_timestamp_us(clip["bounds"]["end_us"].as_i64().unwrap_or(0)),
                    clip["track"]["name"].as_str().unwrap_or("inconnue")
                ));
            }
            _ => lines.push(format!("- **{label}** — cible non reconnue")),
        }
    }
    lines.push(String::new());
    lines.push("Aucune modification n’a été appliquée au montage. Colle cette référence dans l’agent de ton choix.".to_owned());
    lines.join("\n")
}

fn deduplicate_paths(paths: Vec<String>) -> Vec<String> {
    let mut result = Vec::new();
    for path in paths {
        if !result.contains(&path) {
            result.push(path);
        }
    }
    result
}

fn absolute_path(path: &str) -> String {
    let path = PathBuf::from(path);
    if path.is_absolute() {
        path.to_string_lossy().into_owned()
    } else {
        std::env::current_dir()
            .unwrap_or_default()
            .join(path)
            .to_string_lossy()
            .into_owned()
    }
}

fn export_bundle_to(
    root: &Path,
    payload: ContextSharePayload,
    timestamp_ms: u128,
) -> Result<ShareBundle, String> {
    if payload.manifest["project"]["project_id"]
        .as_str()
        .unwrap_or_default()
        .is_empty()
    {
        return Err("Aucun projet actif ne permet de créer ce contexte.".into());
    }
    fs::create_dir_all(root)
        .map_err(|error| format!("Création du dossier de partage impossible : {error}"))?;
    let root = root
        .canonicalize()
        .map_err(|error| format!("Résolution du stockage local impossible : {error}"))?;
    let share_id = format!("share-{timestamp_ms}-{}", uuid::Uuid::new_v4());
    let staging = root.join(format!(".{share_id}.partial"));
    let folder = root.join(&share_id);
    fs::create_dir(&staging)
        .map_err(|error| format!("Création du dossier de partage impossible : {error}"))?;
    let mut bundle = match write_staged_bundle(&staging, &folder, payload, timestamp_ms) {
        Ok(bundle) => bundle,
        Err(error) => {
            let _ = fs::remove_dir_all(&staging);
            return Err(error);
        }
    };
    if let Err(error) = fs::rename(&staging, &folder) {
        let _ = fs::remove_dir_all(&staging);
        return Err(format!(
            "Publication du dossier de partage impossible : {error}"
        ));
    }
    bundle.folder = folder.clone();
    bundle.manifest_path = folder.join("manifest.json");
    bundle.summary_path = folder.join("summary.md");
    bundle.frame_path = bundle.frame_path.map(|path| {
        folder.join(path.file_name().unwrap_or_else(|| std::ffi::OsStr::new("frame.png")))
    });
    bundle.extra_frame_paths = bundle
        .extra_frame_paths
        .iter()
        .map(|(label, path)| {
            (
                label.clone(),
                folder.join(path.file_name().unwrap_or_else(|| std::ffi::OsStr::new("frame.png"))),
            )
        })
        .collect();
    bundle.clipboard_text = clipboard_reference(
        &folder,
        &bundle,
        &bundle.target_label,
        bundle.clipboard_task_prompt.as_deref(),
    );
    Ok(bundle)
}

fn write_staged_bundle(
    staging: &Path,
    final_folder: &Path,
    mut payload: ContextSharePayload,
    timestamp_ms: u128,
) -> Result<ShareBundle, String> {
    let mut frame_path = None;
    let has_extra_frames = !payload.extra_frames.is_empty();
    let main_frame_name = if has_extra_frames {
        "montage_frame.png"
    } else {
        "frame.png"
    };
    if let Some(frame) = payload.frame.take() {
        let (bytes, image_metadata) = match frame {
            FrameAttachment::RenderFile {
                source_path,
                expected_sha256,
                frame_index,
                pts,
                timestamp_us,
                time_base_num,
                time_base_den,
            } => {
                let source = source_path.canonicalize().map_err(|error| {
                    format!("Le média source de l’image n’est plus accessible : {error}")
                })?;
                let initial_hash = hash_file(&source)?;
                if !initial_hash.eq_ignore_ascii_case(&expected_sha256) {
                    return Err("Le média source a changé depuis la capture de l’instant.".into());
                }
                let bytes = extract_frame_png(&source, frame_index)?;
                let final_hash = hash_file(&source)?;
                if !final_hash.eq_ignore_ascii_case(&initial_hash) {
                    return Err("Le média source a changé pendant l’extraction de l’image.".into());
                }
                (
                    bytes,
                    json!({
                        "frame_index":frame_index,
                        "pts":pts,
                        "timestamp_us":timestamp_us,
                        "time_base":{"num":time_base_num,"den":time_base_den},
                        "source_path":source.to_string_lossy(),
                        "source_sha256":initial_hash
                    }),
                )
            }
            FrameAttachment::CapturedComposition {
                receiver,
                pts,
                timestamp_us,
                time_base_num,
                time_base_den,
            } => {
                let bytes = receiver
                    .recv_timeout(Duration::from_secs(30))
                    .map_err(|error| match error {
                        RecvTimeoutError::Timeout => {
                            "La capture PNG de l’aperçu n’a pas répondu à temps.".to_owned()
                        }
                        RecvTimeoutError::Disconnected => {
                            "La capture PNG de l’aperçu s’est interrompue.".to_owned()
                        }
                    })??;
                if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
                    return Err("Le moteur du Studio n’a pas produit une image PNG valide.".into());
                }
                (
                    bytes,
                    json!({
                        "pts":pts,
                        "timestamp_us":timestamp_us,
                        "time_base":{"num":time_base_num,"den":time_base_den},
                        "source":"editing-studio.pixi-preview"
                    }),
                )
            }
        };
        let path = staging.join(main_frame_name);
        let (image_width, image_height) = png_dimensions(&bytes)
            .ok_or_else(|| "L’en-tête de l’image PNG est invalide.".to_owned())?;
        if image_width == 0
            || image_height == 0
            || image_width > 16_384
            || image_height > 16_384
            || u64::from(image_width) * u64::from(image_height) > 33_177_600
        {
            return Err("Les dimensions de l’image PNG dépassent les limites de partage.".into());
        }
        image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)
            .map_err(|error| format!("L’image PNG est incomplète ou illisible : {error}"))?;
        write_new(&path, &bytes)?;
        frame_path = Some(final_folder.join(main_frame_name));
        payload.manifest["image"] = json!({
            "path":final_folder.join(main_frame_name).to_string_lossy(),
            "mime_type":"image/png",
            "width":image_width,
            "height":image_height,
            "capture":image_metadata
        });
    }
    let mut extra_frame_paths = Vec::new();
    let mut comparison_frames = Vec::new();
    let mut used_names = std::collections::HashSet::new();
    if has_extra_frames {
        used_names.insert(main_frame_name.to_owned());
    }
    for extra in payload.extra_frames {
        if !safe_png_filename(&extra.filename) || !used_names.insert(extra.filename.clone()) {
            return Err(format!("Nom d’image comparative invalide ou répété : {}", extra.filename));
        }
        let source = extra.source_path.canonicalize().map_err(|error| {
            format!("Le média source de {} n’est plus accessible : {error}", extra.label)
        })?;
        let initial_hash = hash_file(&source)?;
        if !initial_hash.eq_ignore_ascii_case(&extra.expected_sha256) {
            return Err(format!("Le média source de {} a changé depuis la capture.", extra.label));
        }
        let bytes = extract_frame_png_at_us(&source, extra.timestamp_us)?;
        let final_hash = hash_file(&source)?;
        if !final_hash.eq_ignore_ascii_case(&initial_hash) {
            return Err(format!("Le média source de {} a changé pendant l’extraction.", extra.label));
        }
        let (image_width, image_height) = png_dimensions(&bytes)
            .ok_or_else(|| format!("L’image PNG de {} est invalide.", extra.label))?;
        if image_width == 0
            || image_height == 0
            || image_width > 16_384
            || image_height > 16_384
            || u64::from(image_width) * u64::from(image_height) > 33_177_600
        {
            return Err(format!("Les dimensions de l’image de {} dépassent la limite.", extra.label));
        }
        image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)
            .map_err(|error| format!("L’image PNG de {} est illisible : {error}", extra.label))?;
        write_new(&staging.join(&extra.filename), &bytes)?;
        let path = final_folder.join(&extra.filename);
        comparison_frames.push(json!({
            "label":extra.label,
            "path":path.to_string_lossy(),
            "filename":extra.filename,
            "mime_type":"image/png",
            "width":image_width,
            "height":image_height,
            "timestamp_us":extra.timestamp_us,
            "source_path":source.to_string_lossy(),
            "source_sha256":initial_hash,
            "capture":extra.metadata
        }));
        extra_frame_paths.push((extra.label, path));
    }
    if !comparison_frames.is_empty() {
        payload.manifest["comparison_frames"] = json!(comparison_frames);
    }
    let summary_path = final_folder.join("summary.md");
    let manifest_path = final_folder.join("manifest.json");
    payload.manifest["manifest_version"] = json!(1);
    payload.manifest["captured_at_unix_ms"] = json!(timestamp_ms);
    payload.manifest["captured_at_utc"] = json!(format_utc(timestamp_ms));
    payload.manifest["files"] = json!({
        "summary_markdown":summary_path.to_string_lossy(),
        "manifest_json":manifest_path.to_string_lossy(),
        "frame_png":frame_path.as_ref().map(|path|path.to_string_lossy().into_owned()),
        "extra_frames":extra_frame_paths.iter().map(|(_, path)|path.to_string_lossy().into_owned()).collect::<Vec<_>>()
    });
    let mut summary = payload.summary_markdown;
    summary.push_str("\n\n## Fichiers produits\n\n");
    summary.push_str(&format!("- Manifeste : `{}`\n", manifest_path.display()));
    summary.push_str(&format!("- Résumé : `{}`\n", summary_path.display()));
    if let Some(path) = &frame_path {
        summary.push_str(&format!("- Image exacte : `{}`\n", path.display()));
    }
    for (label, path) in &extra_frame_paths {
        summary.push_str(&format!("- {label} : `{}`\n", path.display()));
    }
    write_new(
        &staging.join("manifest.json"),
        serde_json::to_vec_pretty(&payload.manifest)
            .map_err(|error| format!("Sérialisation du manifeste impossible : {error}"))?
            .as_slice(),
    )?;
    write_new(&staging.join("summary.md"), summary.as_bytes())?;
    let target_label = payload.target_label;
    Ok(ShareBundle {
        folder: final_folder.to_path_buf(),
        manifest_path,
        summary_path,
        frame_path,
        extra_frame_paths,
        clipboard_text: String::new(),
        clipboard_task_prompt: payload.clipboard_task_prompt,
        target_label,
    })
}

fn write_new(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|error| format!("Écriture de {} impossible : {error}", path.display()))?;
    file.write_all(bytes)
        .map_err(|error| format!("Écriture de {} impossible : {error}", path.display()))?;
    file.sync_all()
        .map_err(|error| format!("Finalisation de {} impossible : {error}", path.display()))
}

fn png_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") || bytes.get(12..16)? != b"IHDR" {
        return None;
    }
    Some((
        u32::from_be_bytes(bytes.get(16..20)?.try_into().ok()?),
        u32::from_be_bytes(bytes.get(20..24)?.try_into().ok()?),
    ))
}

fn safe_png_filename(filename: &str) -> bool {
    !filename.is_empty()
        && filename.len() <= 128
        && filename.ends_with(".png")
        && filename != ".png"
        && filename
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'))
}

fn clipboard_reference(
    folder: &Path,
    bundle: &ShareBundle,
    target: &str,
    task_prompt: Option<&str>,
) -> String {
    let mut lines = vec![format!("Contexte de montage — {target}")];
    if let Some(task_prompt) = task_prompt {
        lines.push(format!("Tâche demandée : {task_prompt}"));
    }
    lines.push(format!("Résumé : {}", folder.join("summary.md").display()));
    lines.push(format!(
        "Manifeste : {}",
        folder.join("manifest.json").display()
    ));
    if let Some(path) = bundle.frame_path.as_ref() {
        lines.push(format!("Image montage : {}", path.display()));
    }
    for (label, path) in &bundle.extra_frame_paths {
        lines.push(format!("Image {label} : {}", path.display()));
    }
    lines.join("\n")
}

fn open_folder(folder: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    let mut command = Command::new("explorer.exe");
    #[cfg(target_os = "macos")]
    let mut command = Command::new("open");
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = Command::new("xdg-open");
    command
        .arg(folder)
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

fn spawn_folder_open_worker(task: Box<dyn FnOnce() + Send + 'static>) -> Result<(), String> {
    thread::Builder::new()
        .name("agent-context-open-folder".into())
        .spawn(task)
        .map(|_| ())
        .map_err(|error| error.to_string())
}

fn now_unix_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

fn format_utc(timestamp_ms: u128) -> String {
    let seconds = (timestamp_ms / 1000) as i64;
    let millis = timestamp_ms % 1000;
    let days = seconds.div_euclid(86_400);
    let day_seconds = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = day_seconds / 3_600;
    let minute = day_seconds % 3_600 / 60;
    let second = day_seconds % 60;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{millis:03}Z")
}

fn civil_from_days(days_since_epoch: i64) -> (i64, i64, i64) {
    let z = days_since_epoch + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    year += i64::from(month <= 2);
    (year, month, day)
}

fn format_timestamp_us(timestamp_us: i64) -> String {
    let millis = timestamp_us.max(0) / 1_000;
    let total_seconds = millis / 1_000;
    let hours = total_seconds / 3_600;
    let minutes = total_seconds % 3_600 / 60;
    let seconds = total_seconds % 60;
    let remainder = millis % 1_000;
    format!("{hours:02}:{minutes:02}:{seconds:02}.{remainder:03}")
}

#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf};

    use eframe::egui;
    use serde_json::json;

    use super::{
        ContextSharePayload, ContextShareUiState, ShareBundle, ShareFeedback,
        composition_instant_payload, export_bundle_to, format_timestamp_us, format_utc,
        now_unix_ms, review_instant_payload, selection_payload,
    };
    use crate::editing_studio::{
        Composition, CompositionAsset, CompositionAssetKind, FramePoint, TimelineShareContext,
        TimelineShareSnapshot, TimelineShareTarget, Version, VideoClip,
    };

    fn temporary_root(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "track-context-share-{label}-{}",
            uuid::Uuid::new_v4()
        ))
    }

    #[test]
    fn folder_open_spawn_refusal_is_visible_and_retryable() {
        let context = egui::Context::default();
        let mut state = ContextShareUiState::default();
        let folder = PathBuf::from("C:/share/result");

        state.start_folder_open_with(
            &context,
            folder.clone(),
            |_| Ok(()),
            |_| Err("thread creation refused".to_owned()),
        );

        assert!(state.folder_open_receiver.is_none());
        assert_eq!(state.folder_open_target, Some(folder));
        assert!(
            state
                .folder_open_error
                .as_deref()
                .is_some_and(|error| error.contains("thread creation refused"))
        );

        state.start_folder_open_with(
            &context,
            PathBuf::from("C:/share/result"),
            |_| Ok(()),
            |task| {
                task();
                Ok(())
            },
        );
        assert!(state.folder_open_receiver.is_some());
        assert_eq!(state.folder_open_error, None);
    }

    #[test]
    fn disconnected_folder_open_worker_reports_recoverable_error() {
        let context = egui::Context::default();
        let mut state = ContextShareUiState::default();
        let folder = PathBuf::from("C:/share/result");
        state.feedback = Some(ShareFeedback::Success(ShareBundle {
            folder: folder.clone(),
            manifest_path: folder.join("manifest.json"),
            summary_path: folder.join("summary.md"),
            frame_path: None,
            extra_frame_paths: Vec::new(),
            clipboard_text: String::new(),
            clipboard_task_prompt: None,
            target_label: "test".to_owned(),
        }));

        state.start_folder_open_with(
            &context,
            folder.clone(),
            |_| Ok(()),
            |task| {
                drop(task);
                Ok(())
            },
        );
        assert!(state.folder_open_receiver.is_some());

        state.poll_folder_open(&context);

        assert!(state.folder_open_receiver.is_none());
        assert!(
            state
                .folder_open_error
                .as_deref()
                .is_some_and(|error| error.contains("s’est arrêté sans résultat"))
        );
        assert_eq!(state.folder_open_target, Some(folder));
    }

    #[test]
    fn disconnected_folder_open_from_old_share_is_ignored() {
        let context = egui::Context::default();
        let mut state = ContextShareUiState::default();
        let folder = PathBuf::from("C:/share/result");
        state.feedback = Some(ShareFeedback::Success(ShareBundle {
            folder: folder.clone(),
            manifest_path: folder.join("manifest.json"),
            summary_path: folder.join("summary.md"),
            frame_path: None,
            extra_frame_paths: Vec::new(),
            clipboard_text: String::new(),
            clipboard_task_prompt: None,
            target_label: "test".to_owned(),
        }));
        state.start_folder_open_with(
            &context,
            folder.clone(),
            |_| Ok(()),
            |task| {
                drop(task);
                Ok(())
            },
        );
        state.feedback = Some(ShareFeedback::Error("new context".to_owned()));

        state.poll_folder_open(&context);

        assert_eq!(state.folder_open_error, None);
        assert!(state.folder_open_receiver.is_none());
    }

    #[test]
    fn folder_open_error_is_reported_only_for_the_current_share_context() {
        let context = egui::Context::default();
        let folder = PathBuf::from("C:/share/result");
        let mut state = ContextShareUiState::default();
        state.feedback = Some(ShareFeedback::Success(ShareBundle {
            folder: folder.clone(),
            manifest_path: folder.join("manifest.json"),
            summary_path: folder.join("summary.md"),
            frame_path: None,
            extra_frame_paths: Vec::new(),
            clipboard_text: String::new(),
            clipboard_task_prompt: None,
            target_label: "test".to_owned(),
        }));
        state.start_folder_open_with(
            &context,
            folder.clone(),
            |_| Err("Explorer refused the directory".to_owned()),
            |task| {
                task();
                Ok(())
            },
        );
        state.poll_folder_open(&context);
        assert!(
            state
                .folder_open_error
                .as_deref()
                .is_some_and(|error| error.contains("Explorer refused the directory"))
        );

        state.folder_open_error = None;
        state.start_folder_open_with(
            &context,
            folder,
            |_| Err("stale Explorer failure".to_owned()),
            |task| {
                task();
                Ok(())
            },
        );
        state.feedback = Some(ShareFeedback::Error(
            "A newer share replaced this one".into(),
        ));
        state.poll_folder_open(&context);
        assert_eq!(state.folder_open_error, None);
    }

    fn sample_payload() -> ContextSharePayload {
        ContextSharePayload {
            manifest: json!({
                "project":{"project_id":"project-test","title":"Projet test"},
                "source_surface":"editing-studio.timeline",
                "composition":{"composition_id":"composition-test","has_unsaved_changes":true},
                "targets":[{"label":"A","kind":"clip","clip_id":"clip-test"}],
                "useful_paths":[]
            }),
            summary_markdown: "# Projet test\n\n- Cible : clip-test".into(),
            target_label: "clip-test".into(),
            clipboard_task_prompt: None,
            frame: None,
            extra_frames: Vec::new(),
        }
    }

    fn png_bytes(width: u32, height: u32) -> Vec<u8> {
        let mut output = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgba8(width, height)
            .write_to(&mut output, image::ImageFormat::Png)
            .unwrap();
        output.into_inner()
    }

    #[test]
    fn bundle_has_versioned_manifest_absolute_paths_and_copy_reference() {
        let root = temporary_root("bundle");
        let bundle = export_bundle_to(&root, sample_payload(), now_unix_ms()).unwrap();
        let manifest: serde_json::Value =
            serde_json::from_slice(&fs::read(&bundle.manifest_path).unwrap()).unwrap();
        let summary = fs::read_to_string(&bundle.summary_path).unwrap();
        assert_eq!(manifest["manifest_version"], 1);
        assert_eq!(manifest["composition"]["has_unsaved_changes"], true);
        let manifest_file = PathBuf::from(manifest["files"]["manifest_json"].as_str().unwrap());
        assert!(manifest_file.is_absolute());
        assert_eq!(manifest_file, bundle.manifest_path);
        assert!(summary.contains("clip-test"));
        assert!(bundle.clipboard_text.contains("Résumé :"));
        assert!(bundle.clipboard_text.contains("Manifeste :"));
        assert!(bundle.frame_path.is_none());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn invalid_storage_path_does_not_return_a_success_bundle() {
        let root = temporary_root("file");
        fs::write(&root, "not a directory").unwrap();
        assert!(export_bundle_to(&root, sample_payload(), now_unix_ms()).is_err());
        fs::remove_file(root).unwrap();
    }

    #[test]
    fn exact_composition_instant_writes_png_and_frozen_dirty_context() {
        let root = temporary_root("instant");
        let mut composition = Composition::blank("project-test", "Montage test");
        composition.revision = 4;
        let (sender, receiver) = std::sync::mpsc::channel();
        let png = png_bytes(1280, 720);
        sender.send(Ok(png.clone())).unwrap();
        let payload =
            composition_instant_payload("Projet test", &composition, 11, true, 250_000, receiver)
                .unwrap();

        let bundle = export_bundle_to(&root, payload, 1_798_000_000_321).unwrap();
        let frame_path = bundle.frame_path.as_ref().unwrap();
        let manifest: serde_json::Value =
            serde_json::from_slice(&fs::read(&bundle.manifest_path).unwrap()).unwrap();
        let written_png = fs::read(frame_path).unwrap();
        assert_eq!(written_png, png);
        assert!(image::load_from_memory(&written_png).is_ok());
        assert_eq!(manifest["target"]["timestamp_us"], 250_000);
        assert_eq!(manifest["target"]["timecode"], "00:00:00.250");
        assert_eq!(manifest["composition"]["edit_revision"], 11);
        assert_eq!(manifest["composition"]["has_unsaved_changes"], true);
        assert_eq!(manifest["image"]["width"], 1280);
        assert_eq!(manifest["image"]["height"], 720);
        assert_eq!(manifest["image"]["capture"]["timestamp_us"], 250_000);
        assert_eq!(manifest["image"]["capture"]["pts"], 250_000);
        assert_eq!(manifest["image"]["capture"]["time_base"]["num"], 1);
        assert_eq!(manifest["image"]["capture"]["time_base"]["den"], 1_000_000);
        assert!(
            bundle
                .clipboard_text
                .contains(&frame_path.display().to_string())
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn failed_expected_composition_image_never_publishes_a_bundle() {
        let root = temporary_root("instant-error");
        let composition = Composition::blank("project-test", "Montage test");
        let (sender, receiver) = std::sync::mpsc::channel();
        sender
            .send(Err("aperçu momentanément indisponible".into()))
            .unwrap();
        let payload =
            composition_instant_payload("Projet test", &composition, 2, false, 0, receiver)
                .unwrap();

        let error = export_bundle_to(&root, payload, now_unix_ms()).unwrap_err();
        assert!(error.contains("aperçu momentanément indisponible"));
        assert_eq!(fs::read_dir(&root).unwrap().count(), 0);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn truncated_png_after_ihdr_does_not_publish_a_bundle() {
        let root = temporary_root("instant-truncated-png");
        let composition = Composition::blank("project-test", "Montage test");
        let (sender, receiver) = std::sync::mpsc::channel();
        let mut png = png_bytes(128, 72);
        png.truncate(33); // Keep the signature and IHDR, but drop IDAT and IEND.
        sender.send(Ok(png)).unwrap();
        let payload =
            composition_instant_payload("Projet test", &composition, 2, false, 0, receiver)
                .unwrap();

        let error = export_bundle_to(&root, payload, now_unix_ms()).unwrap_err();
        assert!(error.contains("PNG est incomplète"));
        assert_eq!(fs::read_dir(&root).unwrap().count(), 0);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn missing_project_and_empty_selection_are_rejected() {
        let composition = Composition::blank("", "Montage test");
        let (_sender, receiver) = std::sync::mpsc::channel();
        let instant =
            composition_instant_payload("Projet test", &composition, 0, false, 0, receiver);
        assert!(instant.err().unwrap().contains("Aucun projet actif"));
        let selection = selection_payload("Projet test", None, &composition, 0, false, 0, None);
        assert!(selection.err().unwrap().contains("Sélectionne un clip"));
    }

    #[test]
    fn review_instant_keeps_exact_version_and_frame_metadata() {
        let version = Version {
            version_id: "version-review".into(),
            render_id: "render-review".into(),
            version_number: 3,
            previous_version_id: Some("version-previous".into()),
            storage_path: std::env::temp_dir()
                .join("context-share-review.mp4")
                .display()
                .to_string(),
            sha256: "b".repeat(64),
            duration_us: 4_000_000,
            width: 1920,
            height: 1080,
            frame_count: 96,
            fps_num: 24,
            fps_den: 1,
            time_base_num: 1,
            time_base_den: 24,
            codec: "h264".into(),
            origin: "test".into(),
            artifact_id: None,
            correction_batch_id: None,
            created_at_ms: 1_798_000_000_000,
        };
        let payload = review_instant_payload(
            "Projet revue",
            "project-review",
            "editing-studio.review",
            "render-review",
            &version,
            FramePoint {
                frame_index: 25,
                pts: 25,
                timestamp_us: 1_041_667,
            },
        )
        .unwrap();

        assert_eq!(payload.manifest["project"]["project_id"], "project-review");
        assert_eq!(payload.manifest["render"]["render_id"], "render-review");
        assert_eq!(payload.manifest["version"]["version_id"], "version-review");
        assert_eq!(payload.manifest["target"]["timestamp_us"], 1_041_667);
        assert_eq!(payload.manifest["target"]["timecode"], "00:00:01.041");
        assert_eq!(payload.manifest["frame"]["frame_index"], 25);
        assert_eq!(payload.manifest["frame"]["pts"], 25);
        assert_eq!(payload.manifest["frame"]["time_base"]["den"], 24);
    }

    #[test]
    fn stale_selection_snapshot_for_another_project_is_rejected() {
        let composition = Composition::blank("current-project", "Montage courant");
        let snapshot = TimelineShareSnapshot {
            context: TimelineShareContext {
                project_id: "previous-project".into(),
                composition_id: composition.composition_id.clone(),
                composition_revision: composition.revision,
                edit_revision: 4,
                fps_num: 30,
                fps_den: 1,
            },
            targets: vec![TimelineShareTarget::Clip {
                clip_id: "previous-clip".into(),
            }],
        };

        let result = selection_payload(
            "Projet courant",
            Some(&snapshot),
            &composition,
            4,
            false,
            0,
            None,
        );
        assert!(result.err().unwrap().contains("a changé avant la capture"));
    }

    #[test]
    fn target_time_and_capture_date_are_machine_readable() {
        assert_eq!(format_timestamp_us(12_433_000), "00:00:12.433");
        assert_eq!(format_utc(1_796_083_200_123), "2026-12-01T00:00:00.123Z");
    }

    #[test]
    fn selection_freezes_dirty_revision_and_exact_video_source_overlap() {
        let mut composition = Composition::blank("project-test", "Montage test");
        composition.revision = 3;
        composition.assets.push(CompositionAsset {
            asset_id: "asset-video".into(),
            kind: CompositionAssetKind::Video,
            name: "Rush test.mp4".into(),
            path: std::env::temp_dir()
                .join("missing-context-share-video.mp4")
                .display()
                .to_string(),
            sha256: "a".repeat(64),
            duration_us: 8_000_000,
            width: 1920,
            height: 1080,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
        });
        composition.video_clips.push(VideoClip {
            clip_id: "clip-video".into(),
            asset_id: "asset-video".into(),
            track_id: "track-1".into(),
            start_us: 2_000_000,
            source_in_us: 500_000,
            duration_us: 4_000_000,
        });
        composition
            .video_playback_rates
            .insert("clip-video".into(), 2.0);
        let snapshot = TimelineShareSnapshot {
            context: TimelineShareContext {
                project_id: "project-test".into(),
                composition_id: composition.composition_id.clone(),
                composition_revision: 3,
                edit_revision: 5,
                fps_num: 30,
                fps_den: 1,
            },
            targets: vec![TimelineShareTarget::Range {
                start_us: 3_000_000,
                end_us: 5_000_000,
                track_ids: None,
            }],
        };
        let payload = selection_payload(
            "Projet test",
            Some(&snapshot),
            &composition,
            5,
            true,
            4_000_000,
            None,
        )
        .unwrap();
        let clip = &payload.manifest["targets"][0]["clips"][0];
        assert_eq!(payload.manifest["composition"]["has_unsaved_changes"], true);
        assert_eq!(payload.manifest["composition"]["edit_revision"], 5);
        assert_eq!(clip["timeline_overlap"]["start_us"], 3_000_000);
        assert_eq!(clip["timeline_overlap"]["end_us"], 5_000_000);
        assert_eq!(clip["source_overlap"]["start_us"], 2_500_000);
        assert_eq!(clip["source_overlap"]["end_us"], 6_500_000);
        assert_eq!(clip["media"]["available"], false);
        assert!(
            clip["media"]["path"]
                .as_str()
                .unwrap()
                .contains("missing-context-share-video.mp4")
        );
    }

    #[test]
    fn selected_clip_fallback_works_without_a_multi_target_snapshot() {
        let mut composition = Composition::blank("project-test", "Montage test");
        composition.revision = 1;
        composition.video_clips.push(VideoClip {
            clip_id: "selected-clip".into(),
            asset_id: "missing-asset".into(),
            track_id: "track-1".into(),
            start_us: 3_000_000,
            source_in_us: 0,
            duration_us: 2_000_000,
        });
        let payload = selection_payload(
            "Projet test",
            None,
            &composition,
            9,
            true,
            3_500_000,
            Some("selected-clip"),
        )
        .unwrap();
        assert_eq!(payload.manifest["targets"][0]["kind"], "clip");
        assert_eq!(
            payload.manifest["targets"][0]["clip"]["clip_id"],
            "selected-clip"
        );
        assert_eq!(payload.manifest["composition"]["edit_revision"], 9);
    }
}
