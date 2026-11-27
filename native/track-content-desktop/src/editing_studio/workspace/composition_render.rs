use std::{
    collections::HashSet,
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender, TryRecvError},
    },
    thread,
    time::Duration,
};

use eframe::egui;
use serde_json::{Value, json};

use super::Workspace;
use crate::agent_runtime::contract::{
    STUDIO_PREVIEW_AUTO_DURATION_US, STUDIO_PREVIEW_AUTO_THRESHOLD_US, STUDIO_PREVIEW_MAX_RANGE_US,
    STUDIO_PREVIEW_RANGE_UNSPECIFIED_US,
};
use crate::editing_studio::{Composition, CompositionRenderEngine, MotionAnchorKind, Version};

const MAX_RENDER_SECONDS: f64 = 3_600.0;
const MAX_RENDER_FRAMES: u128 = 216_000;
const MAX_RENDER_BYTES: f64 = 24.0 * 1024.0 * 1024.0 * 1024.0;

pub struct CompositionRenderState {
    pub status: Option<CompositionRenderStatus>,
    // A worker may still be cancelling after the active project changes.
    status_project_id: Option<String>,
    receiver: Option<Receiver<RenderWorkerEvent>>,
    command_sender: Option<Sender<Value>>,
    manifest_path: Option<PathBuf>,
    raw_path: Option<PathBuf>,
    output_path: Option<PathBuf>,
    report_path: Option<PathBuf>,
    worker_report_path: Option<PathBuf>,
    composition: Option<Composition>,
    preview_spec: Option<PreviewSpec>,
    preview_edit_revision: Option<u64>,
    cancelled: Option<Arc<AtomicBool>>,
    pending_full_render: Option<QueuedCompositionSnapshot>,
    finalizing: bool,
    finalization_fallback: Option<FinalizationFallback>,
    residual_artifacts: Vec<PathBuf>,
}

#[derive(Clone, Debug, Default)]
pub struct CompositionRenderStatus {
    pub run_id: String,
    pub running: bool,
    pub progress: f32,
    pub message: String,
    pub error: Option<String>,
    pub completed_version: Option<Version>,
    pub preview_asset: Option<CompositionPreviewAsset>,
    cancel_requested: bool,
}

impl CompositionRenderStatus {
    pub fn cancel_requested(&self) -> bool {
        self.cancel_requested
    }

    pub fn completed_file_name(&self) -> Option<&str> {
        self.completed_version
            .as_ref()
            .and_then(|version| Path::new(&version.storage_path).file_name())
            .and_then(|name| name.to_str())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompositionPreviewAsset {
    pub run_id: String,
    pub project_id: String,
    pub composition_id: String,
    pub revision: u64,
    pub edit_revision: u64,
    pub path: PathBuf,
    pub start_us: i64,
    pub end_us: i64,
    pub width: u32,
    pub height: u32,
    pub fps_num: u32,
    pub fps_den: u32,
}

impl CompositionPreviewAsset {
    pub fn duration_us(&self) -> i64 {
        self.end_us.saturating_sub(self.start_us).max(0)
    }
}

enum RenderWorkerEvent {
    ResidualArtifactsChecked(Vec<PathBuf>),
    Ready {
        engine: CompositionRenderEngine,
        version: String,
    },
    Progress(String),
    Finished(Result<RenderWorkerResult, String>),
    Finalized {
        result: Result<RenderWorkerResult, String>,
        cleanup_warning: Option<String>,
        cancelled: bool,
        residual_artifacts: Vec<PathBuf>,
    },
}

#[derive(Clone, Debug)]
struct PreviewSpec {
    desktop_session_id: String,
    start_us: i64,
    end_us: i64,
    source_duration_us: i64,
    frame_times_us: Vec<i64>,
    track_ids: Option<Vec<String>>,
}

#[derive(Clone, Debug)]
struct QueuedCompositionSnapshot {
    project_id: String,
    composition_id: String,
    revision: u64,
    edit_revision: u64,
}

impl QueuedCompositionSnapshot {
    fn matches(
        &self,
        project_id: &str,
        composition_id: &str,
        revision: u64,
        edit_revision: u64,
    ) -> bool {
        self.project_id == project_id
            && self.composition_id == composition_id
            && self.revision == revision
            && self.edit_revision == edit_revision
    }

    fn matches_workspace(&self, workspace: &Workspace) -> bool {
        workspace
            .composition
            .active
            .as_ref()
            .is_some_and(|composition| {
                !workspace.composition.dirty
                    && !workspace.composition.saving
                    && !workspace.composition.loading
                    && composition.project_id == workspace.project_id
                    && self.matches(
                        &workspace.project_id,
                        &composition.composition_id,
                        composition.revision,
                        workspace.composition.edit_revision(),
                    )
            })
    }
}

#[derive(Clone, Debug)]
enum RenderWorkerResult {
    Published(Version),
    Preview,
}

#[derive(Clone, Debug)]
struct PreviewHandle {
    pub run_id: String,
    pub report_path: PathBuf,
}

impl Default for CompositionRenderState {
    fn default() -> Self {
        Self {
            status: None,
            status_project_id: None,
            receiver: None,
            command_sender: None,
            manifest_path: None,
            raw_path: None,
            output_path: None,
            report_path: None,
            worker_report_path: None,
            composition: None,
            preview_spec: None,
            preview_edit_revision: None,
            cancelled: None,
            pending_full_render: None,
            finalizing: false,
            finalization_fallback: None,
            residual_artifacts: Vec::new(),
        }
    }
}

fn scope_preview_composition(
    composition: &Composition,
    track_ids: &[String],
) -> Result<Composition, String> {
    if track_ids.is_empty() {
        return Err("Sélectionne au moins une piste pour le rendu test.".into());
    }
    if track_ids.iter().any(|track_id| {
        !composition
            .tracks
            .iter()
            .any(|track| track.track_id == *track_id)
    }) {
        return Err("Une piste du périmètre In/Out n’existe plus dans le montage actif.".into());
    }
    let mut scoped = composition.clone();
    for track in &mut scoped.tracks {
        if !track_ids.iter().any(|track_id| track_id == &track.track_id) {
            track.visible = false;
            track.muted = true;
        }
    }
    let is_in_scope = |track_id: &str| {
        track_ids
            .iter()
            .any(|selected| selected.as_str() == track_id)
    };
    // Disabled clips are dropped rather than flagged: every renderer, current or legacy, then
    // excludes them without having to understand `disabled_clip_ids`.
    scoped
        .video_clips
        .retain(|clip| is_in_scope(&clip.track_id) && !composition.clip_is_disabled(&clip.clip_id));
    scoped
        .image_clips
        .retain(|clip| is_in_scope(&clip.track_id) && !composition.clip_is_disabled(&clip.clip_id));
    scoped
        .text_clips
        .retain(|clip| is_in_scope(&clip.track_id) && !composition.clip_is_disabled(&clip.clip_id));
    scoped
        .graphic_clips
        .retain(|clip| is_in_scope(&clip.track_id) && !composition.clip_is_disabled(&clip.clip_id));
    scoped
        .quiz_clips
        .retain(|clip| is_in_scope(&clip.track_id) && !composition.clip_is_disabled(&clip.clip_id));
    scoped
        .audio_clips
        .retain(|clip| is_in_scope(&clip.track_id) && !composition.clip_is_disabled(&clip.clip_id));
    scoped.image_sequencers.retain(|instance| {
        is_in_scope(&instance.track_id) && !composition.clip_is_disabled(&instance.instance_id)
    });
    scoped.disabled_clip_ids.clear();

    let video_clip_ids = scoped
        .video_clips
        .iter()
        .map(|clip| clip.clip_id.clone())
        .collect::<HashSet<_>>();
    let visual_clip_ids = scoped
        .video_clips
        .iter()
        .map(|clip| clip.clip_id.clone())
        .chain(scoped.image_clips.iter().map(|clip| clip.clip_id.clone()))
        .chain(scoped.quiz_clips.iter().map(|clip| clip.clip_id.clone()))
        .collect::<HashSet<_>>();
    let clip_ids = scoped
        .video_clips
        .iter()
        .map(|clip| clip.clip_id.clone())
        .chain(scoped.image_clips.iter().map(|clip| clip.clip_id.clone()))
        .chain(scoped.text_clips.iter().map(|clip| clip.clip_id.clone()))
        .chain(scoped.graphic_clips.iter().map(|clip| clip.clip_id.clone()))
        .chain(scoped.quiz_clips.iter().map(|clip| clip.clip_id.clone()))
        .chain(scoped.audio_clips.iter().map(|clip| clip.clip_id.clone()))
        .chain(
            scoped
                .image_sequencers
                .iter()
                .map(|instance| instance.instance_id.clone()),
        )
        .collect::<HashSet<_>>();
    scoped
        .video_playback_rates
        .retain(|clip_id, _| video_clip_ids.contains(clip_id));
    scoped
        .video_fit_modes
        .retain(|clip_id, _| video_clip_ids.contains(clip_id));
    scoped
        .source_audio_muted_clip_ids
        .retain(|clip_id| video_clip_ids.contains(clip_id));
    scoped
        .visual_fit_modes
        .retain(|clip_id, _| visual_clip_ids.contains(clip_id));
    scoped
        .canvas_background_modes
        .retain(|clip_id, _| visual_clip_ids.contains(clip_id));
    scoped
        .canvas_background_colors
        .retain(|clip_id, _| visual_clip_ids.contains(clip_id));
    scoped
        .clip_effects
        .retain(|clip_id, _| visual_clip_ids.contains(clip_id));
    scoped
        .clip_blend_modes
        .retain(|clip_id, _| visual_clip_ids.contains(clip_id));
    scoped
        .clip_masks
        .retain(|clip_id, _| visual_clip_ids.contains(clip_id));
    for group in &mut scoped.transform_groups {
        group
            .member_clip_ids
            .retain(|member_id| visual_clip_ids.contains(member_id));
    }
    scoped
        .transform_groups
        .retain(|group| !group.member_clip_ids.is_empty());
    let group_ids = scoped
        .transform_groups
        .iter()
        .map(|group| group.group_id.clone())
        .collect::<HashSet<_>>();
    scoped
        .keyframes
        .retain(|keyframe| clip_ids.contains(&keyframe.clip_id) || group_ids.contains(&keyframe.clip_id));
    scoped
        .text_audio
        .treatments
        .retain(|treatment| clip_ids.contains(&treatment.clip_id));
    scoped
        .text_audio
        .decorations
        .retain(|decoration| clip_ids.contains(&decoration.clip_id));
    scoped
        .text_audio
        .audio
        .retain(|treatment| clip_ids.contains(&treatment.clip_id));
    scoped
        .text_audio
        .animations
        .retain(|animation| clip_ids.contains(&animation.clip_id));
    for passage in &mut scoped.text_audio.passages {
        passage
            .linked_clip_ids
            .retain(|clip_id| clip_ids.contains(clip_id));
    }
    scoped.text_audio.motion_elements.retain(|element| {
        element.anchor.kind != MotionAnchorKind::Clip
            || element
                .anchor
                .clip_id
                .as_ref()
                .is_some_and(|clip_id| clip_ids.contains(clip_id))
    });
    Ok(scoped)
}

fn has_visible_visual_content(composition: &Composition) -> bool {
    composition
        .tracks
        .iter()
        .filter(|track| track.visible)
        .any(|track| {
            composition.video_clips.iter().any(|clip| {
                clip.track_id == track.track_id && !composition.clip_is_disabled(&clip.clip_id)
            }) || composition.image_clips.iter().any(|clip| {
                clip.track_id == track.track_id && !composition.clip_is_disabled(&clip.clip_id)
            }) || composition.text_clips.iter().any(|clip| {
                clip.track_id == track.track_id && !composition.clip_is_disabled(&clip.clip_id)
            }) || composition.graphic_clips.iter().any(|clip| {
                clip.track_id == track.track_id && !composition.clip_is_disabled(&clip.clip_id)
            }) || composition.quiz_clips.iter().any(|clip| {
                clip.track_id == track.track_id && !composition.clip_is_disabled(&clip.clip_id)
            }) || composition.image_sequencers.iter().any(|instance| {
                instance.track_id == track.track_id
                    && !composition.clip_is_disabled(&instance.instance_id)
            })
        })
}

impl CompositionRenderState {
    pub fn status_for_project(&self, project_id: &str) -> Option<&CompositionRenderStatus> {
        self.status
            .as_ref()
            .filter(|_| self.status_project_id.as_deref() == Some(project_id))
    }

    #[cfg(test)]
    pub fn is_active_preview_for_project(&self, project_id: &str, run_id: &str) -> bool {
        self.preview_spec.is_some()
            && self.status_project_id.as_deref() == Some(project_id)
            && self
                .status
                .as_ref()
                .is_some_and(|status| status.running && status.run_id == run_id)
            && self
                .composition
                .as_ref()
                .is_some_and(|composition| composition.project_id == project_id)
    }

    #[cfg(test)]
    pub fn active_preview_matches(
        &self,
        project_id: &str,
        composition_id: &str,
        revision: u64,
        run_id: &str,
    ) -> bool {
        self.is_active_preview_for_project(project_id, run_id)
            && self.composition.as_ref().is_some_and(|composition| {
                composition.composition_id == composition_id && composition.revision == revision
            })
    }

    pub fn status_project_id(&self) -> Option<&str> {
        self.status_project_id.as_deref()
    }

    pub fn running_for_other_project(&self, project_id: &str) -> bool {
        self.running()
            && self
                .status_project_id
                .as_deref()
                .is_some_and(|status_project_id| status_project_id != project_id)
    }

    pub fn running(&self) -> bool {
        self.pending_full_render.is_some()
            || self.finalizing
            || self.status.as_ref().is_some_and(|status| status.running)
    }

    pub fn has_pending_full_render(&self) -> bool {
        self.pending_full_render.is_some()
    }

    fn queue_full_render(&mut self, snapshot: QueuedCompositionSnapshot) -> Result<(), String> {
        if self.running() {
            return Err("Un rendu est déjà en cours dans ce Studio.".into());
        }
        let project_id = snapshot.project_id.clone();
        self.pending_full_render = Some(snapshot);
        self.status_project_id = Some(project_id);
        self.status = Some(CompositionRenderStatus {
            message: "Démarrage du moteur de rendu natif…".into(),
            ..CompositionRenderStatus::default()
        });
        self.set_status_message("Démarrage du moteur de rendu natif…".into());
        Ok(())
    }

    pub fn set_start_error(&mut self, error: String, project_id: &str) {
        if self.running() {
            // Preserve the active worker's status; the rejected request returns its own error.
            return;
        }
        self.finalizing = false;
        self.finalization_fallback = None;
        self.pending_full_render = None;
        self.status_project_id = Some(project_id.to_owned());
        self.status = Some(CompositionRenderStatus {
            message: "Le rendu n’a pas démarré.".into(),
            error: Some(error),
            ..CompositionRenderStatus::default()
        });
        self.append_residual_artifacts_to_status();
    }

    pub fn start(&mut self, workspace: &mut Workspace) -> Result<(), String> {
        self.start_with_preview(workspace, None).map(|_| ())
    }

    pub fn start_queued_full_render(&mut self, workspace: &mut Workspace) -> Result<bool, String> {
        let Some(snapshot) = self.pending_full_render.take() else {
            return Ok(false);
        };
        if !snapshot.matches_workspace(workspace) {
            let error = "Le projet ou le montage a changé avant le démarrage du rendu; le rendu a été annulé.";
            self.set_start_error(error.into(), &snapshot.project_id);
            return Err(error.into());
        }
        self.status = None;
        self.status_project_id = None;
        self.start(workspace)?;
        Ok(true)
    }

    fn start_preview(
        &mut self,
        workspace: &mut Workspace,
        desktop_session_id: &str,
        start_us: i64,
        end_us: i64,
        frame_times_us: Vec<i64>,
        track_ids: Option<Vec<String>>,
    ) -> Result<PreviewHandle, String> {
        let source_duration_us = workspace
            .composition
            .active
            .as_ref()
            .map(Composition::duration_us)
            .ok_or("Crée ou sélectionne un montage avant de le rendre.")?;
        let preview = PreviewSpec {
            desktop_session_id: desktop_session_id.to_owned(),
            start_us,
            end_us,
            source_duration_us,
            frame_times_us,
            track_ids,
        };
        let handle = self.start_with_preview(workspace, Some(preview))?;
        handle.ok_or("Le moteur n’a pas préparé le rendu d’aperçu demandé.".into())
    }

    fn completed_preview_asset(&self) -> Option<CompositionPreviewAsset> {
        let composition = self.composition.as_ref()?;
        let preview = self.preview_spec.as_ref()?;
        let path = self.output_path.clone()?;
        let run_id = self.status.as_ref()?.run_id.clone();
        let edit_revision = self.preview_edit_revision?;
        let (width, height) = preview_encoded_dimensions_with_limit(
            composition.width,
            composition.height,
            composition
                .text_audio
                .creative
                .cost_profile
                .preview_short_side_px(),
        )
        .ok()?;
        Some(CompositionPreviewAsset {
            run_id,
            project_id: composition.project_id.clone(),
            composition_id: composition.composition_id.clone(),
            revision: composition.revision,
            edit_revision,
            path,
            start_us: preview.start_us,
            end_us: preview.end_us,
            width,
            height,
            fps_num: composition.fps_num,
            fps_den: composition.fps_den,
        })
    }

    fn start_with_preview(
        &mut self,
        workspace: &mut Workspace,
        mut preview_spec: Option<PreviewSpec>,
    ) -> Result<Option<PreviewHandle>, String> {
        if self.running() {
            return Err("Un rendu est déjà en cours dans ce Studio.".into());
        }
        let composition = workspace
            .composition
            .active
            .clone()
            .ok_or("Crée ou sélectionne un montage avant de le rendre.")?;
        if composition.project_id != workspace.project_id || workspace.project_id.is_empty() {
            return Err("Le montage actif n’appartient pas au projet actuellement ouvert.".into());
        }
        if composition.revision == 0 || workspace.composition.dirty || workspace.composition.saving
        {
            return Err(
                "Enregistre le montage et attends la confirmation avant de lancer le rendu.".into(),
            );
        }
        if workspace.composition.loading {
            return Err("Attends la fin du chargement du montage avant de le rendre.".into());
        }
        if workspace.composition.media_import_pending() {
            return Err("Attends la fin de l’import du média avant de rendre le montage.".into());
        }
        composition.validate()?;
        composition.validate_render_support()?;
        if let Some(preview) = &mut preview_spec {
            resolve_preview_range(&composition, preview)?;
        }
        if let Some(preview) = &preview_spec {
            validate_preview_range(&composition, preview)?;
        }
        let preview_duration_us = preview_spec
            .as_ref()
            .map(|preview| preview.end_us.saturating_sub(preview.start_us));
        if composition.video_clips.is_empty()
            && composition.image_clips.is_empty()
            && composition.text_clips.is_empty()
            && composition.graphic_clips.is_empty()
            && composition.quiz_clips.is_empty()
            && composition.image_sequencers.is_empty()
        {
            return Err("Ajoute une image, une vidéo ou un titre avant de lancer le rendu.".into());
        }
        let render_composition = match preview_spec
            .as_ref()
            .and_then(|preview| preview.track_ids.as_deref())
        {
            Some(track_ids) => scope_preview_composition(&composition, track_ids)?,
            None => composition.clone(),
        };
        if preview_spec.is_some() && !has_visible_visual_content(&render_composition) {
            return Err(
                "Le périmètre du rendu test doit inclure une piste avec une image, une vidéo ou un titre visible."
                    .into(),
            );
        }
        if preview_spec.is_some() {
            validate_render_limits_for_duration(&render_composition, true, preview_duration_us)?;
        } else {
            validate_render_limits(&composition, false)?;
        }
        let preview_edit_revision = preview_spec
            .as_ref()
            .map(|_| workspace.composition.edit_revision());

        let run_id = uuid::Uuid::new_v4().to_string();
        let desktop = crate::desktop_data::root()?;
        let render_root = desktop.join("editing-studio");
        let composition_root = render_root
            .join(safe_component(&composition.project_id)?)
            .join("compositions")
            .join(safe_component(&composition.composition_id)?);
        let output_dir = if preview_spec.is_some() {
            composition_root.join("previews").join(&run_id)
        } else {
            composition_root.join("exports")
        };
        let stem = safe_file_stem(&composition.name);
        let suffix = &run_id[..8];
        let manifest_path = output_dir.join(format!(".{run_id}.manifest.json"));
        let raw_path = output_dir.join(format!(".{run_id}.h264"));
        let output_path = if preview_spec.is_some() {
            output_dir.join("preview.mp4")
        } else {
            output_dir.join(format!("{stem}-{suffix}.mp4"))
        };
        let report_path = if preview_spec.is_some() {
            output_dir.join("report.json")
        } else {
            output_dir.join(format!("{stem}-{suffix}.render.json"))
        };
        let worker_report_path = if preview_spec.is_some() {
            output_dir.join(format!(".{run_id}.worker-report.json"))
        } else {
            report_path.clone()
        };
        let paths = WorkerPaths {
            manifest: manifest_path.clone(),
            raw: raw_path.clone(),
            output: output_path.clone(),
            report: worker_report_path.clone(),
        };
        let (event_sender, receiver) = mpsc::channel();
        let (command_sender, command_receiver) = mpsc::channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        let worker_cancelled = Arc::clone(&cancelled);
        let job = RenderWorkerJob {
            desktop,
            composition_root,
            output_dir,
            paths,
            composition: render_composition,
            run_id: run_id.clone(),
            preview_spec: preview_spec.clone(),
            cancelled: worker_cancelled,
            residual_artifacts: self.residual_artifacts.clone(),
        };
        let spawn_result = thread::Builder::new()
            .name("studio-composition-render".into())
            .spawn(move || supervise_render(job, command_receiver, event_sender));
        if let Err(error) = spawn_result {
            return Err(format!("Impossible de lancer le moteur de rendu : {error}"));
        }
        self.status = Some(CompositionRenderStatus {
            run_id: run_id.clone(),
            running: true,
            progress: 0.0,
            message: "Préparation du rendu et réservation des ressources…".into(),
            error: None,
            completed_version: None,
            preview_asset: None,
            cancel_requested: false,
        });
        self.status_project_id = Some(workspace.project_id.clone());
        self.set_status_message("Préparation du rendu et réservation des ressources…".into());
        self.receiver = Some(receiver);
        self.command_sender = Some(command_sender);
        self.manifest_path = Some(manifest_path);
        self.raw_path = Some(raw_path);
        self.output_path = Some(output_path);
        self.report_path = Some(report_path.clone());
        self.worker_report_path = Some(worker_report_path);
        self.composition = Some(composition);
        self.preview_spec = preview_spec.clone();
        self.preview_edit_revision = preview_edit_revision;
        self.cancelled = Some(cancelled);
        self.finalizing = false;
        self.finalization_fallback = None;
        Ok(preview_spec.map(|_| PreviewHandle {
            run_id,
            report_path,
        }))
    }

    pub fn cancel(&mut self) {
        if self.finalizing {
            self.set_status_message(
                "La finalisation est en cours et ne peut plus être annulée.".into(),
            );
            return;
        }
        if let Some(snapshot) = self.pending_full_render.take() {
            self.status_project_id = Some(snapshot.project_id);
            self.status = Some(CompositionRenderStatus {
                message: "Rendu annulé.".into(),
                ..CompositionRenderStatus::default()
            });
            self.append_residual_artifacts_to_status();
            return;
        }
        let Some(status) = self.status.as_mut().filter(|status| status.running) else {
            return;
        };
        if status.cancel_requested {
            return;
        }
        status.cancel_requested = true;
        status.message = "Annulation du rendu…".into();
        if let Some(cancelled) = &self.cancelled {
            cancelled.store(true, Ordering::Release);
        }
        if let Some(sender) = &self.command_sender {
            let _ = sender.send(json!({"type":"cancel"}));
        }
        self.set_status_message("Annulation du rendu…".into());
    }

    fn abort_with_error(&mut self, error: String) {
        let Some(status) = self.status.as_mut().filter(|status| status.running) else {
            return;
        };
        status.error = Some(error);
        status.message = "Le rendu s’interrompt après une erreur…".into();
        if let Some(cancelled) = &self.cancelled {
            cancelled.store(true, Ordering::Release);
        }
        if let Some(sender) = &self.command_sender {
            let _ = sender.send(json!({"type":"cancel"}));
        }
        self.set_status_message("Le rendu s’interrompt après une erreur…".into());
    }

    fn preview_stale_reason(&self, workspace: &Workspace) -> Option<String> {
        if self.preview_spec.is_none() {
            return None;
        }
        let (Some(started), Some(started_edit_revision)) =
            (self.composition.as_ref(), self.preview_edit_revision)
        else {
            return Some("le snapshot initial du preview est absent".into());
        };
        let Some(current) = workspace.composition.active.as_ref() else {
            return Some("la composition active a disparu".into());
        };
        let current_edit_revision = workspace.composition.edit_revision();
        if preview_snapshot_is_current(
            started,
            started_edit_revision,
            &workspace.project_id,
            Some(current),
            current_edit_revision,
            workspace.composition.dirty,
            workspace.composition.saving,
            workspace.composition.loading,
        ) {
            return None;
        }
        if workspace.composition.dirty {
            return Some("la composition est devenue modifiée localement".into());
        }
        if workspace.composition.saving {
            return Some("une sauvegarde de composition est en cours".into());
        }
        if workspace.composition.loading {
            return Some("un chargement de composition est en cours".into());
        }
        if started.project_id != workspace.project_id || started.project_id != current.project_id {
            return Some(format!(
                "le projet actif a changé ({} → {})",
                started.project_id, workspace.project_id
            ));
        }
        if started.composition_id != current.composition_id {
            return Some(format!(
                "la composition active a changé ({} → {})",
                started.composition_id, current.composition_id
            ));
        }
        if started.revision != current.revision {
            return Some(format!(
                "la révision persistée a changé ({} → {})",
                started.revision, current.revision
            ));
        }
        if started_edit_revision != current_edit_revision {
            return Some(format!(
                "la génération d’édition a changé ({started_edit_revision} → {current_edit_revision})"
            ));
        }
        Some("l’état actif ne correspond pas au snapshot initial".into())
    }

    pub fn poll(&mut self, workspace: &mut Workspace, ctx: &egui::Context) {
        if self.running()
            && !self.finalizing
            && let Some(reason) = self.preview_stale_reason(workspace)
        {
            self.abort_with_error(format!(
                "La composition a changé pendant le preview; son résultat est invalidé : {reason}."
            ));
        }
        if self.receiver.is_none() {
            return;
        }
        loop {
            let next = self.receiver.as_ref().map(Receiver::try_recv);
            match next {
                Some(Ok(RenderWorkerEvent::ResidualArtifactsChecked(remaining))) => {
                    self.residual_artifacts = remaining;
                    self.refresh_status_message_for_residuals();
                    ctx.request_repaint();
                }
                Some(Ok(RenderWorkerEvent::Ready { engine, version })) => {
                    self.set_status_message(format!("Rendu {} {version}…", engine.label()));
                    ctx.request_repaint();
                }
                Some(Ok(RenderWorkerEvent::Progress(message))) => {
                    if let Some(status) = self.status.as_mut() {
                        status.progress = status.progress.max(0.97);
                    }
                    self.set_status_message(message);
                    ctx.request_repaint();
                }
                Some(Ok(RenderWorkerEvent::Finished(result))) => {
                    self.start_finalization(result, false, workspace, ctx);
                    return;
                }
                Some(Ok(RenderWorkerEvent::Finalized {
                    result,
                    cleanup_warning,
                    cancelled,
                    residual_artifacts,
                })) => {
                    let completed_preview_asset =
                        matches!(&result, Ok(RenderWorkerResult::Preview))
                            .then(|| self.completed_preview_asset())
                            .flatten();
                    if cleanup_warning.is_some() || !residual_artifacts.is_empty() {
                        self.remember_residual_artifacts(residual_artifacts);
                    }
                    self.finalizing = false;
                    self.finalization_fallback = None;
                    self.receiver = None;
                    self.command_sender = None;
                    self.cancelled = None;
                    if let Some(status) = self.status.as_mut() {
                        status.running = false;
                        if let Err(error) = &result {
                            status.message = if cancelled {
                                "Rendu annulé.".into()
                            } else {
                                "Le rendu a échoué.".into()
                            };
                            status.error = if cancelled && error == "Rendu annulé." {
                                None
                            } else {
                                Some(error.clone())
                            };
                        } else if let Ok(result) = result {
                            status.progress = 1.0;
                            status.error = None;
                            match result {
                                RenderWorkerResult::Published(version) => {
                                    status.message =
                                        "Rendu vérifié et ajouté à la bibliothèque Rendus.".into();
                                    status.completed_version = Some(version);
                                    workspace.notice = Some(
                                        "Le rendu a été vérifié et ajouté à la bibliothèque Rendus.".into(),
                                    );
                                    workspace.refresh(true);
                                }
                                RenderWorkerResult::Preview => {
                                    status.message =
                                        "Aperçu ciblé vérifié et prêt dans le dossier du projet."
                                            .into();
                                    status.preview_asset = completed_preview_asset;
                                    workspace.notice = Some(status.message.clone());
                                }
                            }
                        }
                    }
                    if let Some(warning) = cleanup_warning {
                        let notice = workspace.notice.take().unwrap_or_default();
                        workspace.notice = Some(if notice.is_empty() {
                            warning
                        } else {
                            format!("{notice} {warning}")
                        });
                    }
                    self.append_residual_artifacts_to_status();
                    self.clear_finished_job();
                    ctx.request_repaint();
                    return;
                }
                Some(Err(TryRecvError::Disconnected)) | None => {
                    if self.finalizing {
                        let fallback =
                            self.finalization_fallback
                                .take()
                                .unwrap_or(FinalizationFallback {
                                    result: Err(
                                        "Le worker de finalisation s’est interrompu sans résultat."
                                            .into(),
                                    ),
                                    cancelled: false,
                                });
                        self.fail_finalization(
                            fallback,
                            "Le worker de finalisation s’est interrompu sans confirmer le reçu et le nettoyage.".into(),
                            workspace,
                            ctx,
                        );
                    } else {
                        self.start_finalization(
                            Err("Le superviseur du rendu s’est interrompu.".into()),
                            true,
                            workspace,
                            ctx,
                        );
                    }
                    return;
                }
                Some(Err(TryRecvError::Empty)) => {
                    ctx.request_repaint_after(Duration::from_millis(100));
                    return;
                }
            }
        }
    }

    fn start_finalization(
        &mut self,
        mut result: Result<RenderWorkerResult, String>,
        worker_interrupted: bool,
        workspace: &mut Workspace,
        ctx: &egui::Context,
    ) {
        if matches!(&result, Err(error) if error == "Rendu annulé.")
            && let Some(error) = self
                .status
                .as_ref()
                .and_then(|status| status.error.as_ref())
        {
            result = Err(error.clone());
        }
        if matches!(result, Ok(RenderWorkerResult::Preview))
            && let Some(reason) = self.preview_stale_reason(workspace)
        {
            result = Err(format!(
                "La composition a changé pendant le preview; son résultat est invalidé : {reason}."
            ));
        }
        let (Some(manifest), Some(raw), Some(output), Some(worker_report), Some(public_report)) = (
            self.manifest_path.clone(),
            self.raw_path.clone(),
            self.output_path.clone(),
            self.worker_report_path.clone(),
            self.report_path.clone(),
        ) else {
            self.finalizing = false;
            if let Some(status) = self.status.as_mut() {
                status.running = false;
                status.message = "Le rendu a échoué.".into();
                status.error = Some("Chemins de finalisation du rendu incomplets.".into());
            }
            ctx.request_repaint();
            return;
        };
        let Some(run_id) = self.status.as_ref().map(|status| status.run_id.clone()) else {
            self.finalizing = false;
            return;
        };
        let job = RenderFinalizationJob {
            paths: WorkerPaths {
                manifest,
                raw,
                output,
                report: worker_report,
            },
            public_report,
            composition: self.composition.clone(),
            run_id,
            preview_spec: self.preview_spec.clone(),
            worker_interrupted,
        };
        let cancelled = matches!(&result, Err(error) if error == "Rendu annulé.")
            && self
                .status
                .as_ref()
                .is_some_and(|status| status.cancel_requested && status.error.is_none());
        let fallback_result = result.clone();
        let (sender, receiver) = mpsc::channel();
        let worker_context = ctx.clone();
        self.receiver = Some(receiver);
        self.command_sender = None;
        self.cancelled = None;
        self.finalizing = true;
        self.finalization_fallback = Some(FinalizationFallback {
            result: fallback_result.clone(),
            cancelled,
        });
        if let Some(status) = self.status.as_mut() {
            status.message = if matches!(result, Ok(RenderWorkerResult::Preview)) {
                "Publication du reçu du preview…".into()
            } else {
                "Finalisation du rendu…".into()
            };
        }
        let finalization_message = if matches!(result, Ok(RenderWorkerResult::Preview)) {
            "Publication du reçu du preview…"
        } else {
            "Finalisation du rendu…"
        };
        self.set_status_message(finalization_message.into());
        let spawn = thread::Builder::new()
            .name("studio-render-finalize".into())
            .spawn(move || {
                let finalized = finalize_render(job, result, cancelled);
                let _ = sender.send(RenderWorkerEvent::Finalized {
                    result: finalized.result,
                    cleanup_warning: finalized.cleanup_warning,
                    cancelled: finalized.cancelled,
                    residual_artifacts: finalized.residual_artifacts,
                });
                worker_context.request_repaint();
            });
        if let Err(error) = spawn {
            let fallback = self
                .finalization_fallback
                .take()
                .unwrap_or(FinalizationFallback {
                    result: fallback_result,
                    cancelled,
                });
            self.fail_finalization(
                fallback,
                format!(
                    "Impossible de démarrer le worker de publication/nettoyage : {error}. Le nettoyage n’a pas été exécuté."
                ),
                workspace,
                ctx,
            );
        }
    }

    fn fail_finalization(
        &mut self,
        fallback: FinalizationFallback,
        reason: String,
        workspace: &mut Workspace,
        ctx: &egui::Context,
    ) {
        self.finalizing = false;
        self.receiver = None;
        self.command_sender = None;
        self.cancelled = None;
        self.finalization_fallback = None;
        let published = matches!(&fallback.result, Ok(RenderWorkerResult::Published(_)));
        let artifacts = self.finalization_artifact_paths(published);
        self.remember_residual_artifacts(artifacts);
        let detail = reason;

        if let Some(status) = self.status.as_mut() {
            status.running = false;
            match fallback.result {
                Ok(RenderWorkerResult::Published(version)) => {
                    status.progress = 1.0;
                    status.message = "Rendu vérifié et ajouté à la bibliothèque Rendus.".into();
                    status.completed_version = Some(version);
                    status.error = Some(format!(
                        "Le rendu est publié, mais sa finalisation ou son nettoyage n’est pas confirmé. {detail}"
                    ));
                    workspace.notice = Some(
                        "Le rendu a été publié; la bibliothèque n’a pas été actualisée automatiquement car la finalisation a échoué."
                            .into(),
                    );
                }
                Ok(RenderWorkerResult::Preview) => {
                    status.message = "La finalisation de l’aperçu s’est interrompue.".into();
                    status.error = Some(format!(
                        "La publication du reçu du preview n’est pas confirmée. {detail}"
                    ));
                }
                Err(primary) => {
                    status.message = if fallback.cancelled {
                        "Rendu annulé; finalisation incomplète.".into()
                    } else {
                        "Le rendu a échoué.".into()
                    };
                    status.error = Some(format!("{primary} {detail}"));
                }
            }
        }
        self.append_residual_artifacts_to_status();
        ctx.request_repaint();
    }

    fn finalization_artifact_paths(&self, published: bool) -> Vec<PathBuf> {
        let mut paths = Vec::new();
        for path in [self.manifest_path.as_deref(), self.raw_path.as_deref()]
            .into_iter()
            .flatten()
        {
            if !paths.iter().any(|existing| existing == path) {
                paths.push(path.to_path_buf());
            }
        }
        if !published {
            for path in [
                self.output_path.as_deref(),
                self.worker_report_path.as_deref(),
            ]
            .into_iter()
            .flatten()
            {
                if !paths.iter().any(|existing| existing == path) {
                    paths.push(path.to_path_buf());
                }
            }
        }
        if self.preview_spec.is_some()
            && let Some(path) = self.report_path.as_deref()
        {
            if !paths.iter().any(|existing| existing == path) {
                paths.push(path.to_path_buf());
            }
            if let Some(run_id) = self.status.as_ref().map(|status| status.run_id.as_str()) {
                for suffix in ["publish", "failure"] {
                    let temporary = path.with_file_name(format!(".{run_id}.{suffix}.tmp"));
                    if !paths.contains(&temporary) {
                        paths.push(temporary);
                    }
                }
            }
        }
        paths
    }

    fn remember_residual_artifacts(&mut self, artifacts: Vec<PathBuf>) {
        for path in artifacts {
            if !self.residual_artifacts.contains(&path) {
                self.residual_artifacts.push(path);
            }
        }
    }

    fn residual_artifact_list(&self) -> String {
        self.residual_artifacts
            .iter()
            .map(|path| path.display().to_string())
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn append_residual_artifacts_to_status(&mut self) {
        let artifacts = self.residual_artifact_list();
        if artifacts.is_empty() {
            return;
        }
        let warning = format!("Chemins de rendus précédents à vérifier : {artifacts}.");
        if let Some(status) = self.status.as_mut() {
            match status.error.as_mut() {
                Some(error) if !error.contains("Chemins de rendus précédents à vérifier") => {
                    error.push(' ');
                    error.push_str(&warning);
                }
                Some(_) => {}
                None => status.error = Some(warning),
            }
        }
    }

    fn set_status_message(&mut self, message: String) {
        let artifacts = self.residual_artifact_list();
        let message = if artifacts.is_empty() {
            message
        } else {
            format!("{message} Chemins de rendus précédents à vérifier : {artifacts}.")
        };
        if let Some(status) = self.status.as_mut() {
            status.message = message;
        }
    }

    fn refresh_status_message_for_residuals(&mut self) {
        let message = self.status.as_ref().map(|status| {
            status
                .message
                .split(" Chemins de rendus précédents à vérifier :")
                .next()
                .unwrap_or(&status.message)
                .to_owned()
        });
        if let Some(message) = message {
            self.set_status_message(message);
        }
    }

    fn clear_finished_job(&mut self) {
        self.finalization_fallback = None;
        self.manifest_path = None;
        self.raw_path = None;
        self.output_path = None;
        self.report_path = None;
        self.worker_report_path = None;
        self.composition = None;
        self.preview_spec = None;
        self.preview_edit_revision = None;
    }
}

impl Workspace {
    pub fn start_composition_render(&mut self) -> Result<(), String> {
        let snapshot =
            self.composition
                .active
                .as_ref()
                .map(|composition| QueuedCompositionSnapshot {
                    project_id: self.project_id.clone(),
                    composition_id: composition.composition_id.clone(),
                    revision: composition.revision,
                    edit_revision: self.composition.edit_revision(),
                });
        let mut state = std::mem::take(&mut self.composition_render);
        let result = snapshot
            .ok_or_else(|| "Crée ou sélectionne un montage avant de le rendre.".to_owned())
            .and_then(|snapshot| state.queue_full_render(snapshot));
        if let Err(error) = &result {
            state.set_start_error(error.clone(), &self.project_id);
        }
        self.composition_render = state;
        result
    }

    pub fn start_queued_composition_render(&mut self) -> Result<bool, String> {
        let mut state = std::mem::take(&mut self.composition_render);
        let result = state.start_queued_full_render(self);
        if let Err(error) = &result
            && state.status.is_none()
        {
            state.set_start_error(error.clone(), &self.project_id);
        }
        self.composition_render = state;
        result
    }

    pub fn start_composition_preview(
        &mut self,
        desktop_session_id: &str,
        start_us: i64,
        end_us: i64,
        frame_times_us: Vec<i64>,
    ) -> Result<(String, PathBuf), String> {
        self.start_composition_preview_with_scope(
            desktop_session_id,
            start_us,
            end_us,
            frame_times_us,
            None,
        )
    }

    fn start_composition_preview_with_scope(
        &mut self,
        desktop_session_id: &str,
        start_us: i64,
        end_us: i64,
        frame_times_us: Vec<i64>,
        track_ids: Option<Vec<String>>,
    ) -> Result<(String, PathBuf), String> {
        let mut state = std::mem::take(&mut self.composition_render);
        let result = state
            .start_preview(
                self,
                desktop_session_id,
                start_us,
                end_us,
                frame_times_us,
                track_ids,
            )
            .map(|handle| (handle.run_id, handle.report_path));
        if let Err(error) = &result {
            state.set_start_error(error.clone(), &self.project_id);
        }
        self.composition_render = state;
        result
    }

    pub fn start_work_area_preview(&mut self) -> Result<(String, PathBuf), String> {
        let (start_us, end_us, track_ids) = self
            .composition
            .work_area
            .as_ref()
            .and_then(|area| {
                area.bounds()
                    .map(|(start_us, end_us)| (start_us, end_us, area.track_ids.clone()))
            })
            .ok_or("Définis une plage In/Out complète avant de lancer le rendu test.")?;
        let composition = self
            .composition
            .active
            .as_ref()
            .ok_or("Aucun montage actif ne peut recevoir le rendu test.")?;
        if composition.project_id != self.project_id {
            return Err("Le montage actif n’appartient pas au projet actuellement ouvert.".into());
        }
        if start_us < 0
            || end_us > composition.duration_us()
            || !(1_000_000..=30_000_000).contains(&end_us.saturating_sub(start_us))
        {
            return Err("Le rendu test exige une plage valide de 1 à 30 secondes, comprise dans la durée du montage.".into());
        }
        let session_id = resolve_preview_session_id(&self.project_id)?;
        self.stop_subrender_preview();
        let result = self.start_composition_preview_with_scope(
            &session_id,
            start_us,
            end_us,
            Vec::new(),
            track_ids,
        );
        if result.is_ok() {
            self.subrender_preview_pending = true;
        }
        result
    }

    pub fn cancel_composition_render(&mut self) {
        self.composition_render.cancel();
    }

    pub fn poll_composition_render(&mut self, ctx: &egui::Context) {
        let mut state = std::mem::take(&mut self.composition_render);
        state.poll(self, ctx);
        self.composition_render = state;
        if self.subrender_preview_pending {
            let status = self.composition_render.status.as_ref();
            if let Some(asset) = status.and_then(|status| status.preview_asset.clone()) {
                let start_us = asset.start_us;
                self.subrender_preview = Some(asset);
                self.subrender_preview_pending = false;
                self.current_time_seconds = start_us as f64 / 1_000_000.0;
                self.composition.set_playhead_us(start_us.max(0));
                self.is_playing = true;
                let _ = self.player.command("seek", Some(0.0));
                let _ = self.player.command("play", None);
                ctx.request_repaint();
            } else if status.is_some_and(|status| !status.running) {
                self.subrender_preview_pending = false;
            }
        }
    }
}

fn resolve_preview_session_id(project_id: &str) -> Result<String, String> {
    let status = crate::agent_runtime::store::Store::open()?.status()?;
    let sessions = status["sessions"]
        .as_array()
        .ok_or("Le registre des sessions Desktop ne renvoie pas sa liste de sessions.")?;
    let matches = sessions
        .iter()
        .filter(|session| session["state"]["studio"]["project_id"].as_str() == Some(project_id))
        .collect::<Vec<_>>();
    match matches.as_slice() {
        [session] => session["session_id"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| "La session Desktop du projet n’a pas d’identifiant valide.".into()),
        [] => Err("Aucune session Desktop active n’affiche ce projet. Ouvre-le dans le Studio puis réessaie.".into()),
        _ => Err("Plusieurs sessions Desktop affichent ce projet; ferme les fenêtres en double pour choisir le lecteur sans ambiguïté.".into()),
    }
}

fn preview_snapshot_is_current(
    started: &Composition,
    started_edit_revision: u64,
    current_project_id: &str,
    current: Option<&Composition>,
    current_edit_revision: u64,
    dirty: bool,
    saving: bool,
    loading: bool,
) -> bool {
    let Some(current) = current else {
        return false;
    };
    !dirty
        && !saving
        && !loading
        && started.project_id == current_project_id
        && started.project_id == current.project_id
        && started.composition_id == current.composition_id
        && started.revision == current.revision
        && started_edit_revision == current_edit_revision
}

struct WorkerPaths {
    manifest: PathBuf,
    raw: PathBuf,
    output: PathBuf,
    report: PathBuf,
}

struct RenderWorkerJob {
    desktop: PathBuf,
    composition_root: PathBuf,
    output_dir: PathBuf,
    paths: WorkerPaths,
    composition: Composition,
    run_id: String,
    preview_spec: Option<PreviewSpec>,
    cancelled: Arc<AtomicBool>,
    residual_artifacts: Vec<PathBuf>,
}

struct RenderFinalizationJob {
    paths: WorkerPaths,
    public_report: PathBuf,
    composition: Option<Composition>,
    run_id: String,
    preview_spec: Option<PreviewSpec>,
    worker_interrupted: bool,
}

struct FinalizedRender {
    result: Result<RenderWorkerResult, String>,
    cleanup_warning: Option<String>,
    cancelled: bool,
    residual_artifacts: Vec<PathBuf>,
}

#[derive(Clone, Debug)]
struct FinalizationFallback {
    result: Result<RenderWorkerResult, String>,
    cancelled: bool,
}

fn supervise_render(
    job: RenderWorkerJob,
    commands: Receiver<Value>,
    events: Sender<RenderWorkerEvent>,
) {
    let remaining_residuals = existing_or_unverifiable_artifacts(&job.residual_artifacts);
    let _ = events.send(RenderWorkerEvent::ResidualArtifactsChecked(
        remaining_residuals,
    ));
    if job.cancelled.load(Ordering::Acquire) {
        let _ = events.send(RenderWorkerEvent::Finished(Err("Rendu annulé.".into())));
        return;
    }
    let result = (|| {
        std::fs::create_dir_all(&job.output_dir)
            .map_err(|error| format!("Impossible de préparer le dossier des rendus : {error}"))?;
        std::fs::create_dir_all(&job.composition_root)
            .map_err(|error| format!("Impossible de préparer le dossier du montage : {error}"))?;

        let manifest = serde_json::to_vec(&job.composition)
            .map_err(|error| format!("Impossible de préparer le manifeste du rendu : {error}"))?;
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&job.paths.manifest)
            .and_then(|mut file| file.write_all(&manifest))
            .map_err(|error| {
                format!("Impossible d’enregistrer le manifeste temporaire du rendu : {error}")
            })?;

        #[cfg(not(windows))]
        {
            let engine = job.composition.render_engine;
            let _ = &commands;
            let _ = &events;
            Err(match engine {
                CompositionRenderEngine::PixiWebcodecs => "Le rendu PixiJS/WebGL 2/WebCodecs du Studio est disponible dans l’application Desktop Windows.",
                CompositionRenderEngine::Hyperframes => "Le rendu HyperFrames du Studio est disponible dans l’application Desktop Windows.",
            }.into())
        }

        #[cfg(windows)]
        {
            let executable = std::env::current_exe().map_err(|error| {
                format!("Impossible de localiser l’application Desktop : {error}")
            })?;
            let root = crate::script_bridge::distribution_root(&executable)?;
            let runner_name = match job.composition.render_engine {
                CompositionRenderEngine::PixiWebcodecs => "tools/studio-composition-render.mjs",
                CompositionRenderEngine::Hyperframes => {
                    "tools/studio-hyperframes-composition-render.mjs"
                }
            };
            let runner = root.join(runner_name);
            if !runner.is_file() {
                return Err(format!(
                    "Le moteur de rendu du Studio est absent : {}.",
                    runner.display()
                ));
            }
            let bundled_node = root.join("runtime/node.exe");
            let node = if bundled_node.is_file() {
                bundled_node
            } else if cfg!(debug_assertions) {
                PathBuf::from("node")
            } else {
                return Err("Le runtime Node.js embarqué du Studio est absent du paquet.".into());
            };

            supervise_render_process(
                &node,
                &runner,
                &root,
                &job.desktop,
                &executable,
                &job.paths,
                &job.run_id,
                &job.composition.project_id,
                &job.composition.name,
                job.composition.render_engine,
                job.preview_spec.as_ref(),
                &job.cancelled,
                commands,
                &events,
            )
        }
    })();
    let _ = events.send(RenderWorkerEvent::Finished(result));
}

fn existing_or_unverifiable_artifacts(paths: &[PathBuf]) -> Vec<PathBuf> {
    paths
        .iter()
        .filter(|path| !matches!(path.try_exists(), Ok(false)))
        .cloned()
        .collect()
}

fn finalize_render(
    job: RenderFinalizationJob,
    mut result: Result<RenderWorkerResult, String>,
    cancelled: bool,
) -> FinalizedRender {
    let mut residual_artifacts = Vec::new();
    if matches!(result, Ok(RenderWorkerResult::Preview)) {
        if let Err(error) = publish_preview_report(&job, &mut residual_artifacts) {
            result = Err(error);
        }
    }

    let succeeded = result.is_ok();
    let mut cleanup_errors = Vec::new();
    if succeeded {
        cleanup_file(
            &job.paths.manifest,
            &mut cleanup_errors,
            &mut residual_artifacts,
        );
        if job.preview_spec.is_some() {
            cleanup_file(
                &job.paths.report,
                &mut cleanup_errors,
                &mut residual_artifacts,
            );
        }
    } else if job.worker_interrupted {
        cleanup_errors.push(
            "nettoyage omis car l’activité du superviseur et de son processus enfant est inconnue; les fichiers de travail sont conservés pour diagnostic"
                .into(),
        );
        residual_artifacts.extend([
            job.paths.raw.clone(),
            job.paths.output.clone(),
            job.paths.report.clone(),
            job.paths.manifest.clone(),
        ]);
    } else {
        cleanup_file(&job.paths.raw, &mut cleanup_errors, &mut residual_artifacts);
        cleanup_file(
            &job.paths.output,
            &mut cleanup_errors,
            &mut residual_artifacts,
        );
        cleanup_file(
            &job.paths.report,
            &mut cleanup_errors,
            &mut residual_artifacts,
        );
        cleanup_file(
            &job.paths.manifest,
            &mut cleanup_errors,
            &mut residual_artifacts,
        );
    }

    let mut cleanup_warning = None;
    if let Err(primary) = &mut result {
        if !cleanup_errors.is_empty() {
            primary.push_str(&format!(
                " Nettoyage incomplet : {}.",
                cleanup_errors.join("; ")
            ));
        }
        if let Some(preview) = job.preview_spec.as_ref() {
            match write_preview_failure(&job, preview, primary, cancelled, &mut residual_artifacts)
            {
                Ok(()) => {}
                Err(error) => primary.push_str(&format!(" Reçu d’échec non publié : {error}.")),
            }
        }
    } else if !cleanup_errors.is_empty() {
        cleanup_warning = Some(format!(
            "Nettoyage incomplet du rendu : {}.",
            cleanup_errors.join("; ")
        ));
    }

    FinalizedRender {
        result,
        cleanup_warning,
        cancelled,
        residual_artifacts,
    }
}

fn publish_preview_report(
    job: &RenderFinalizationJob,
    residual_artifacts: &mut Vec<PathBuf>,
) -> Result<(), String> {
    let bytes = std::fs::read(&job.paths.report)
        .map_err(|error| format!("Reçu interne du preview inaccessible : {error}"))?;
    let temporary_path = job
        .public_report
        .with_file_name(format!(".{}.publish.tmp", job.run_id));
    let result = (|| {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary_path)
            .map_err(|error| format!("Impossible de préparer le reçu du preview : {error}"))?;
        file.write_all(&bytes)
            .and_then(|_| file.sync_all())
            .map_err(|error| format!("Impossible d’écrire le reçu du preview : {error}"))?;
        std::fs::rename(&temporary_path, &job.public_report)
            .map_err(|error| format!("Impossible de publier le reçu validé du preview : {error}"))
    })();
    if let Err(primary) = result {
        let mut cleanup_errors = Vec::new();
        cleanup_file(&temporary_path, &mut cleanup_errors, residual_artifacts);
        return Err(append_cleanup_errors(primary, cleanup_errors));
    }
    Ok(())
}

fn write_preview_failure(
    job: &RenderFinalizationJob,
    preview: &PreviewSpec,
    message: &str,
    cancelled: bool,
    residual_artifacts: &mut Vec<PathBuf>,
) -> Result<(), String> {
    let Some(composition) = job.composition.as_ref() else {
        return Err("snapshot du montage absent".into());
    };
    let report = json!({
        "status": if cancelled { "cancelled" } else { "error" },
        "runId": job.run_id,
        "projectId": composition.project_id,
        "compositionId": composition.composition_id,
        "compositionRevision": composition.revision,
        "requestedRange": {"startUs": preview.start_us, "endUs": preview.end_us},
        "error": message,
    });
    let bytes = serde_json::to_vec_pretty(&report)
        .map_err(|error| format!("Impossible de sérialiser le reçu d’échec : {error}"))?;
    if let Some(parent) = job.public_report.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("Impossible de préparer le reçu d’échec : {error}"))?;
    }
    let temporary_path = job
        .public_report
        .with_file_name(format!(".{}.failure.tmp", job.run_id));
    let result = (|| {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary_path)
            .map_err(|error| format!("Impossible de préparer le reçu d’échec : {error}"))?;
        file.write_all(&bytes)
            .and_then(|_| file.sync_all())
            .map_err(|error| format!("Impossible d’écrire le reçu d’échec : {error}"))?;
        std::fs::rename(&temporary_path, &job.public_report)
            .map_err(|error| format!("Impossible de publier le reçu d’échec : {error}"))
    })();
    if let Err(primary) = result {
        let mut cleanup_errors = Vec::new();
        cleanup_file(&temporary_path, &mut cleanup_errors, residual_artifacts);
        return Err(append_cleanup_errors(primary, cleanup_errors));
    }
    Ok(())
}

fn cleanup_file(path: &Path, errors: &mut Vec<String>, residual_artifacts: &mut Vec<PathBuf>) {
    if let Err(error) = std::fs::remove_file(path)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        errors.push(format!("{} ({error})", path.display()));
        residual_artifacts.push(path.to_path_buf());
    }
}

fn append_cleanup_errors(primary: String, cleanup_errors: Vec<String>) -> String {
    if cleanup_errors.is_empty() {
        primary
    } else {
        format!(
            "{primary} Nettoyage incomplet : {}.",
            cleanup_errors.join("; ")
        )
    }
}

fn add_preview_session_env(command: &mut Command, preview_spec: Option<&PreviewSpec>) {
    if let Some(preview) = preview_spec {
        command.env(
            "TRACK_CONTENT_DESKTOP_SESSION_ID",
            &preview.desktop_session_id,
        );
    }
}

fn add_preview_args(command: &mut Command, preview: &PreviewSpec) -> Result<(), String> {
    let frame_times = serde_json::to_string(&preview.frame_times_us)
        .map_err(|error| format!("Instants de preview illisibles : {error}"))?;
    let start_us = preview.start_us.to_string();
    let end_us = preview.end_us.to_string();
    let source_duration_us = preview.source_duration_us.to_string();
    command.args([
        "--preview-start-us",
        &start_us,
        "--preview-end-us",
        &end_us,
        "--preview-source-duration-us",
        &source_duration_us,
        "--preview-frame-times-us",
        &frame_times,
    ]);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn supervise_render_process(
    node: &Path,
    runner: &Path,
    root: &Path,
    desktop: &Path,
    executable: &Path,
    paths: &WorkerPaths,
    run_id: &str,
    project_id: &str,
    name: &str,
    expected_engine: CompositionRenderEngine,
    preview_spec: Option<&PreviewSpec>,
    cancelled: &AtomicBool,
    commands: Receiver<Value>,
    events: &Sender<RenderWorkerEvent>,
) -> Result<RenderWorkerResult, String> {
    let mut command = crate::system_command::background_command(node);
    command
        .arg(runner)
        .args([
            "--manifest",
            paths
                .manifest
                .to_str()
                .ok_or("Le chemin du manifeste n’est pas encodable.")?,
        ])
        .args([
            "--raw",
            paths
                .raw
                .to_str()
                .ok_or("Le chemin du flux temporaire n’est pas encodable.")?,
        ])
        .args([
            "--output",
            paths
                .output
                .to_str()
                .ok_or("Le chemin du MP4 n’est pas encodable.")?,
        ])
        .args([
            "--report",
            paths
                .report
                .to_str()
                .ok_or("Le chemin du reçu n’est pas encodable.")?,
        ])
        .args(["--run-id", run_id])
        .current_dir(root)
        .env("TRACK_CONTENT_DESKTOP_DATA_DIR", desktop)
        .env("TRACK_CONTENT_DESKTOP_RUNTIME_DIR", root.join("runtime"))
        .env("TRACK_CONTENT_DESKTOP_EXECUTABLE", executable)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    add_preview_session_env(&mut command, preview_spec);
    if let Some(preview) = preview_spec {
        add_preview_args(&mut command, preview)?;
    }
    if root.join("runtime/node.exe").is_file() {
        let path = crate::script_bridge::runtime_search_path(root, std::env::var_os("PATH"))?;
        command.env("PATH", path);
    }
    if cancelled.load(Ordering::Acquire) {
        return Err("Rendu annulé.".into());
    }
    let mut child = command.spawn().map_err(|error| {
        format!("Impossible de démarrer le superviseur Node.js du rendu : {error}")
    })?;
    let mut stdin = child
        .stdin
        .take()
        .ok_or("L’entrée du superviseur du rendu est inaccessible.")?;
    let stdout = child
        .stdout
        .take()
        .ok_or("La sortie du superviseur du rendu est inaccessible.")?;
    let stderr = child
        .stderr
        .take()
        .ok_or("Les diagnostics du superviseur du rendu sont inaccessibles.")?;
    let (line_sender, line_receiver) = mpsc::channel::<String>();
    let stdout_thread = match thread::Builder::new()
        .name("studio-render-supervisor-output".into())
        .spawn(move || {
            for line in BufReader::new(stdout).lines() {
                match line {
                    Ok(line) => {
                        if line_sender.send(line).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        }) {
        Ok(thread) => thread,
        Err(error) => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!(
                "Impossible de lire les événements du rendu : {error}"
            ));
        }
    };
    let stderr_thread = match thread::Builder::new()
        .name("studio-render-supervisor-diagnostics".into())
        .spawn(move || {
            let mut reader = BufReader::new(stderr);
            let mut buffer = [0u8; 4096];
            let mut tail = Vec::with_capacity(64 * 1024);
            loop {
                match reader.read(&mut buffer) {
                    Ok(0) | Err(_) => break,
                    Ok(read) => {
                        tail.extend_from_slice(&buffer[..read]);
                        if tail.len() > 64 * 1024 {
                            let excess = tail.len() - 64 * 1024;
                            tail.drain(..excess);
                        }
                    }
                }
            }
            String::from_utf8_lossy(&tail).trim().to_owned()
        }) {
        Ok(thread) => thread,
        Err(error) => {
            let _ = child.kill();
            let _ = child.wait();
            let _ = stdout_thread.join();
            return Err(format!(
                "Impossible de lire les diagnostics du rendu : {error}"
            ));
        }
    };

    let mut ready_seen = false;
    let mut complete_seen = false;
    let mut runner_error = None;
    let mut command_disconnected = false;
    let mut cancel_sent = false;
    let child_status = loop {
        if cancelled.load(Ordering::Acquire) && !cancel_sent {
            let _ = writeln!(stdin, "{{\"type\":\"cancel\"}}");
            let _ = stdin.flush();
            cancel_sent = true;
        } else if !command_disconnected {
            loop {
                match commands.try_recv() {
                    Ok(value) => {
                        if value.get("type").and_then(Value::as_str) == Some("cancel") {
                            cancelled.store(true, Ordering::Release);
                            cancel_sent = true;
                        }
                        if serde_json::to_writer(&mut stdin, &value).is_err()
                            || stdin.write_all(b"\n").is_err()
                        {
                            runner_error.get_or_insert_with(|| {
                                "Le superviseur du rendu a fermé son entrée.".to_owned()
                            });
                            break;
                        }
                        let _ = stdin.flush();
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        command_disconnected = true;
                        let _ = writeln!(stdin, "{{\"type\":\"cancel\"}}");
                        let _ = stdin.flush();
                        break;
                    }
                }
            }
        }
        while let Ok(line) = line_receiver.try_recv() {
            match serde_json::from_str::<Value>(&line) {
                Ok(message) => {
                    let kind = message
                        .get("type")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    let message_run_id = message.get("runId").and_then(Value::as_str);
                    if message_run_id.is_some_and(|value| value != run_id) {
                        runner_error =
                            Some("Le superviseur a renvoyé un autre identifiant de rendu.".into());
                        continue;
                    }
                    match kind {
                        "ready" => {
                            let engine_id = message
                                .get("engine")
                                .and_then(|engine| engine.get("id"))
                                .and_then(Value::as_str);
                            let engine_version = message
                                .get("engine")
                                .and_then(|engine| engine.get("version"))
                                .and_then(Value::as_str);
                            let expected_version = match expected_engine {
                                CompositionRenderEngine::PixiWebcodecs => "8.19.0",
                                CompositionRenderEngine::Hyperframes => "0.8.41",
                            };
                            if engine_id != Some(expected_engine.as_str())
                                || engine_version != Some(expected_version)
                            {
                                runner_error = Some(format!(
                                    "Le superviseur a annoncé un moteur inattendu : {:?} {:?}.",
                                    engine_id, engine_version
                                ));
                                continue;
                            }
                            ready_seen = true;
                            let _ = events.send(RenderWorkerEvent::Ready {
                                engine: expected_engine,
                                version: expected_version.to_owned(),
                            });
                        }
                        "progress" | "resource" | "waiting" => {
                            if let Some(message) = message
                                .get("progress")
                                .or_else(|| message.get("message"))
                                .and_then(Value::as_str)
                            {
                                let _ =
                                    events.send(RenderWorkerEvent::Progress(message.to_owned()));
                            }
                        }
                        "complete" => {
                            complete_seen = message
                                .get("output")
                                .and_then(Value::as_str)
                                .is_some_and(|path| PathBuf::from(path) == paths.output);
                            if !complete_seen {
                                runner_error = Some(
                                    "Le superviseur a confirmé un chemin MP4 inattendu.".into(),
                                );
                            }
                        }
                        "error" => {
                            runner_error = Some(
                                message
                                    .get("message")
                                    .and_then(Value::as_str)
                                    .unwrap_or("Le rendu a échoué.")
                                    .to_owned(),
                            );
                        }
                        _ => {}
                    }
                }
                Err(_) => {
                    runner_error =
                        Some("Le superviseur du rendu a envoyé un événement illisible.".into())
                }
            }
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                break status;
            }
            Ok(None) => thread::sleep(Duration::from_millis(60)),
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "Impossible de suivre le superviseur du rendu : {error}"
                ));
            }
        }
    };
    drop(stdin);
    let _ = stdout_thread.join();
    let stderr_tail = stderr_thread.join().unwrap_or_default();
    while let Ok(line) = line_receiver.try_recv() {
        if let Ok(message) = serde_json::from_str::<Value>(&line) {
            if message.get("type").and_then(Value::as_str) == Some("complete")
                && message
                    .get("output")
                    .and_then(Value::as_str)
                    .is_some_and(|path| PathBuf::from(path) == paths.output)
            {
                complete_seen = true;
            }
            if message.get("type").and_then(Value::as_str) == Some("error") {
                runner_error = message
                    .get("message")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                    .or(runner_error);
            }
        }
    }
    if cancelled.load(Ordering::Acquire) {
        return Err("Rendu annulé.".into());
    }
    if !child_status.success() {
        return Err(runner_error.unwrap_or_else(|| {
            if stderr_tail.is_empty() {
                "Le superviseur du rendu s’est terminé en erreur.".into()
            } else {
                format!(
                    "Le superviseur du rendu : {}",
                    stderr_tail
                        .chars()
                        .rev()
                        .take(1200)
                        .collect::<String>()
                        .chars()
                        .rev()
                        .collect::<String>()
                )
            }
        }));
    }
    if !ready_seen || !complete_seen {
        return Err(runner_error
            .unwrap_or_else(|| "Le superviseur n’a pas terminé la vérification du MP4.".into()));
    }
    if cancelled.load(Ordering::Acquire) {
        return Err("Rendu annulé.".into());
    }
    let report: Value = serde_json::from_slice(
        &std::fs::read(&paths.report)
            .map_err(|error| format!("Reçu du rendu inaccessible : {error}"))?,
    )
    .map_err(|error| format!("Reçu du rendu illisible : {error}"))?;
    let rendered_composition: Composition =
        serde_json::from_slice(&std::fs::read(&paths.manifest).map_err(|error| error.to_string())?)
            .map_err(|error| error.to_string())?;
    let expected_engine_version = match rendered_composition.render_engine {
        CompositionRenderEngine::PixiWebcodecs => "8.19.0",
        CompositionRenderEngine::Hyperframes => "0.8.41",
    };
    let report_engine_version = report["engine"]["version"].as_str().unwrap_or_default();
    let report_output = report["renderedVideo"]["path"].as_str().map(PathBuf::from);
    if report["status"] != "completed"
        || report["runId"] != run_id
        || report["projectId"] != project_id
        || report["compositionId"] != rendered_composition.composition_id
        || report["compositionRevision"].as_u64() != Some(rendered_composition.revision)
        || report["engine"]["id"] != rendered_composition.render_engine.as_str()
        || !report_engine_version.contains(expected_engine_version)
        || report_output.as_deref() != Some(paths.output.as_path())
        || !report["renderedVideo"]["sha256"]
            .as_str()
            .is_some_and(|hash| {
                hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit())
            })
    {
        return Err("Le reçu ne correspond pas au moteur, au projet, à la composition ou à la révision demandée.".into());
    }
    if let Some(preview) = preview_spec {
        if report["requestedRange"]["startUs"].as_i64() != Some(preview.start_us)
            || report["requestedRange"]["endUs"].as_i64() != Some(preview.end_us)
        {
            return Err("Le reçu du preview ne correspond pas à la plage demandée.".into());
        }
        return Ok(RenderWorkerResult::Preview);
    }
    let version = super::super::import_request(
        project_id.to_owned(),
        None,
        Some(name.to_owned()),
        None,
        paths.output.clone(),
    )?;
    Ok(RenderWorkerResult::Published(version))
}

fn safe_component(value: &str) -> Result<String, String> {
    if value.is_empty()
        || value.len() > 120
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(
            "L’identifiant du projet ou du montage ne peut pas former un chemin sûr.".into(),
        );
    }
    Ok(value.to_owned())
}

fn validate_render_limits(composition: &Composition, is_preview: bool) -> Result<(), String> {
    validate_render_limits_for_duration(composition, is_preview, None)
}

fn validate_render_limits_for_duration(
    composition: &Composition,
    is_preview: bool,
    rendered_duration_us: Option<i64>,
) -> Result<(), String> {
    if composition.render_engine == CompositionRenderEngine::Hyperframes
        && composition
            .video_clips
            .iter()
            .any(|clip| (composition.video_playback_rate(&clip.clip_id) - 1.0).abs() > f64::EPSILON)
    {
        return Err(
            "HyperFrames ne prend pas encore en charge la vitesse variable des clips vidéo.".into(),
        );
    }
    if composition.render_engine == CompositionRenderEngine::Hyperframes
        && composition.audio_clips.len() > 48
    {
        return Err("HyperFrames accepte au plus 48 clips audio sources par rendu.".into());
    }
    if !is_preview
        && composition.render_engine == CompositionRenderEngine::PixiWebcodecs
        && !composition.text_audio.motion_elements.is_empty()
    {
        return Err(
            "L’export final avec motion design reste bloqué jusqu’à la validation visuelle du parcours PixiJS/WebGL 2/WebCodecs.".into(),
        );
    }
    let width = composition.width;
    let height = composition.height;
    let minimum_side = if is_preview { 2 } else { 360 };
    let maximum_side = if is_preview { 8192 } else { 3840 };
    if width < minimum_side
        || height < minimum_side
        || width > maximum_side
        || height > maximum_side
        || (!is_preview && (width % 2 != 0 || height % 2 != 0))
    {
        let mode = if is_preview {
            "La source de l’aperçu"
        } else {
            "La résolution du rendu final"
        };
        let constraint = if is_preview {
            "doit avoir des côtés entiers"
        } else {
            "doit être paire et avoir des côtés"
        };
        return Err(format!(
            "{mode} {constraint} compris entre {minimum_side} et {maximum_side} px."
        ));
    }

    let fps_num = composition.fps_num;
    let fps_den = composition.fps_den;
    let fps = f64::from(fps_num) / f64::from(fps_den);
    if fps_num == 0 || fps_den == 0 || !fps.is_finite() || fps < 1.0 || fps > 60.0 {
        return Err(
            "La cadence du rendu doit être comprise entre 1 et 60 images par seconde.".into(),
        );
    }

    let duration_us = rendered_duration_us
        .unwrap_or_else(|| composition.duration_us())
        .max(0) as u128;
    let denominator = 1_000_000_u128 * u128::from(fps_den);
    let numerator = duration_us * u128::from(fps_num);
    let frame_count = numerator.div_ceil(denominator);
    let duration_seconds = frame_count as f64 * f64::from(fps_den) / f64::from(fps_num);
    if frame_count == 0 || frame_count > MAX_RENDER_FRAMES || duration_seconds > MAX_RENDER_SECONDS
    {
        return Err("La durée du rendu doit être comprise entre une image et 60 minutes.".into());
    }

    let (encoded_width, encoded_height) = if is_preview {
        preview_encoded_dimensions_with_limit(
            width,
            height,
            composition
                .text_audio
                .creative
                .cost_profile
                .preview_short_side_px(),
        )?
    } else {
        (width, height)
    };
    let estimated_video_bytes =
        f64::from(encoded_width) * f64::from(encoded_height) * fps * 0.24 * duration_seconds / 8.0
            * 1.25;
    if !estimated_video_bytes.is_finite() || estimated_video_bytes > MAX_RENDER_BYTES * 0.8 {
        return Err("Le flux H.264 temporaire estimé dépasserait la limite de 24 Gio. Réduis la résolution ou la durée du montage.".into());
    }

    let mut video_clips = composition.video_clips.iter().collect::<Vec<_>>();
    video_clips.sort_by(|left, right| {
        left.track_id
            .cmp(&right.track_id)
            .then_with(|| left.start_us.cmp(&right.start_us))
            .then_with(|| left.duration_us.cmp(&right.duration_us))
    });
    for pair in video_clips.windows(2) {
        if pair[0].track_id == pair[1].track_id
            && pair[1].start_us < pair[0].start_us.saturating_add(pair[0].duration_us)
        {
            return Err(
                "La composition contient des clips vidéo qui se chevauchent; déplace-les avant le rendu."
                    .into(),
            );
        }
    }
    Ok(())
}

/// Règle jumelle de `tools/render-dimensions.mjs` : mise à l’échelle uniforme,
/// sans agrandissement, petit côté plafonné par le profil (360/450/540 px), grand côté à 3840 px,
/// sortie paire. Refuse les sources extrêmes si l’arrondi demanderait un
/// agrandissement pour atteindre le minimum encodable de 2 px.
#[cfg(test)]
fn preview_encoded_dimensions(width: u32, height: u32) -> Result<(u32, u32), String> {
    preview_encoded_dimensions_with_limit(width, height, 360)
}

fn preview_encoded_dimensions_with_limit(
    width: u32,
    height: u32,
    max_short_side_px: u32,
) -> Result<(u32, u32), String> {
    if width < 2 || height < 2 || width > 8192 || height > 8192 {
        return Err("La source de l’aperçu doit mesurer entre 2 et 8192 px par côté.".into());
    }
    let short_side = f64::from(width.min(height));
    let long_side = f64::from(width.max(height));
    let scale = (f64::from(max_short_side_px) / short_side)
        .min(3840.0 / long_side)
        .min(1.0);
    let scaled_width = f64::from(width) * scale;
    let scaled_height = f64::from(height) * scale;
    if scaled_width < 2.0 || scaled_height < 2.0 {
        return Err(
            "L’aperçu ne peut pas respecter le ratio source tout en gardant au moins 2 px par côté.".into(),
        );
    }
    let even_nearest_without_upscale = |scaled: f64, source: u32| {
        let nearest = (scaled / 2.0).round() * 2.0;
        (nearest as u32).min((source / 2) * 2)
    };
    let encoded = (
        even_nearest_without_upscale(scaled_width, width),
        even_nearest_without_upscale(scaled_height, height),
    );
    if encoded.0 < 2 || encoded.1 < 2 || encoded.0 > 3840 || encoded.1 > 3840 {
        return Err(
            "L’aperçu ne peut pas respecter le ratio source dans les dimensions encodables.".into(),
        );
    }
    Ok(encoded)
}

fn resolve_preview_range(
    composition: &Composition,
    preview: &mut PreviewSpec,
) -> Result<(), String> {
    if preview.start_us == STUDIO_PREVIEW_RANGE_UNSPECIFIED_US
        && preview.end_us == STUDIO_PREVIEW_RANGE_UNSPECIFIED_US
    {
        let duration_us = composition.duration_us();
        if duration_us <= STUDIO_PREVIEW_AUTO_THRESHOLD_US {
            return Err(
                "Indique une plage de preview; l’aperçu automatique de 180 secondes est réservé aux compositions de plus de 10 minutes.".into(),
            );
        }
        preview.start_us = 0;
        preview.end_us = duration_us.min(STUDIO_PREVIEW_AUTO_DURATION_US);
    }
    Ok(())
}

fn validate_preview_range(composition: &Composition, preview: &PreviewSpec) -> Result<(), String> {
    if preview.start_us < 0
        || preview.end_us <= preview.start_us
        || preview.end_us.saturating_sub(preview.start_us) > STUDIO_PREVIEW_MAX_RANGE_US
        || preview.source_duration_us != composition.duration_us()
        || preview.end_us > preview.source_duration_us
    {
        return Err(
            "Le preview doit rester dans la composition et couvrir de 1 à 180 secondes.".into(),
        );
    }
    if preview.frame_times_us.len() > 120
        || preview
            .frame_times_us
            .iter()
            .any(|time| *time < preview.start_us || *time >= preview.end_us)
    {
        return Err(
            "Les images ciblées doivent rester dans la plage et ne pas dépasser 120 instants."
                .into(),
        );
    }
    Ok(())
}

#[cfg(test)]
mod preview_freshness_tests {
    use super::{
        Composition, CompositionRenderEngine, PreviewSpec, STUDIO_PREVIEW_RANGE_UNSPECIFIED_US,
        add_preview_args, add_preview_session_env, preview_encoded_dimensions,
        preview_encoded_dimensions_with_limit, preview_snapshot_is_current, resolve_preview_range,
        validate_preview_range, validate_render_limits, validate_render_limits_for_duration,
    };
    use std::ffi::OsStr;

    fn composition_with_text_duration(duration_us: i64) -> Composition {
        let mut composition = Composition::blank("project-a", "Preview range");
        composition
            .text_clips
            .push(crate::editing_studio::TextClip {
                clip_id: "duration-title".into(),
                track_id: crate::editing_studio::composition::DEFAULT_TRACK_ID.into(),
                start_us: 0,
                duration_us,
                text: "Preview test".into(),
                font_size_px: 48.0,
                color_hex: "#FFFFFF".into(),
                x_percent: 50.0,
                y_percent: 50.0,
                alignment: crate::editing_studio::TextAlignment::Center,
                bold: true,
                box_style: None,
            });
        composition
    }

    fn preview_range(composition: &Composition, start_us: i64, end_us: i64) -> PreviewSpec {
        PreviewSpec {
            desktop_session_id: "session-a".into(),
            start_us,
            end_us,
            source_duration_us: composition.duration_us(),
            frame_times_us: Vec::new(),
            track_ids: None,
        }
    }

    fn published_render_version() -> super::Version {
        super::Version {
            version_id: "version-a".into(),
            render_id: "render-a".into(),
            version_number: 1,
            previous_version_id: None,
            storage_path: "render.mp4".into(),
            sha256: "hash".into(),
            duration_us: 1_000_000,
            width: 1280,
            height: 720,
            frame_count: 30,
            fps_num: 30,
            fps_den: 1,
            time_base_num: 1,
            time_base_den: 30,
            codec: "h264".into(),
            origin: "studio".into(),
            artifact_id: None,
            correction_batch_id: None,
            created_at_ms: 0,
        }
    }

    #[test]
    fn render_status_is_visible_only_for_its_project() {
        let mut render = super::CompositionRenderState::default();
        render.status_project_id = Some("project-a".into());
        render.status = Some(super::CompositionRenderStatus {
            message: "Le rendu a échoué.".into(),
            error: Some("Détail de l’échec.".into()),
            ..super::CompositionRenderStatus::default()
        });

        assert!(render.status_for_project("project-a").is_some());
        assert!(render.status_for_project("project-b").is_none());
        assert!(!render.running_for_other_project("project-b"));
    }

    #[test]
    fn renderer_ownership_requires_exact_active_preview_not_final_render() {
        let mut render = super::CompositionRenderState::default();
        let mut composition = Composition::blank("project-a", "Preview");
        composition.composition_id = "composition-a".into();
        composition.revision = 7;
        render.status_project_id = Some("project-a".into());
        render.status = Some(super::CompositionRenderStatus {
            run_id: "run-a".into(),
            running: true,
            ..super::CompositionRenderStatus::default()
        });
        render.composition = Some(composition);
        render.preview_spec = Some(PreviewSpec {
            desktop_session_id: "session-a".into(),
            start_us: 0,
            end_us: 1_000_000,
            source_duration_us: 1_000_000,
            frame_times_us: Vec::new(),
            track_ids: None,
        });

        assert!(render.is_active_preview_for_project("project-a", "run-a"));
        assert!(render.active_preview_matches("project-a", "composition-a", 7, "run-a"));
        assert!(!render.active_preview_matches("project-b", "composition-a", 7, "run-a"));
        assert!(!render.active_preview_matches("project-a", "composition-b", 7, "run-a"));
        assert!(!render.active_preview_matches("project-a", "composition-a", 8, "run-a"));
        assert!(!render.active_preview_matches("project-a", "composition-a", 7, "run-b"));

        render.preview_spec = None;
        assert!(!render.is_active_preview_for_project("project-a", "run-a"));
        assert!(!render.active_preview_matches("project-a", "composition-a", 7, "run-a"));
    }

    #[test]
    fn render_limits_allow_hyperframes_and_keep_unqualified_pixi_motion_blocked() {
        let mut composition = Composition::blank("project", "Moteur créatif");
        composition
            .text_clips
            .push(crate::editing_studio::TextClip {
                clip_id: "base-title".into(),
                track_id: crate::editing_studio::composition::DEFAULT_TRACK_ID.into(),
                start_us: 0,
                duration_us: 1_000_000,
                text: "Titre de test".into(),
                font_size_px: 48.0,
                color_hex: "#FFFFFF".into(),
                x_percent: 50.0,
                y_percent: 50.0,
                alignment: crate::editing_studio::TextAlignment::Center,
                bold: true,
                box_style: None,
            });
        composition.render_engine = CompositionRenderEngine::Hyperframes;
        assert!(validate_render_limits(&composition, true).is_ok());
        assert!(validate_render_limits(&composition, false).is_ok());

        composition.render_engine = CompositionRenderEngine::PixiWebcodecs;
        composition.width = 240;
        composition.height = 426;
        composition
            .text_clips
            .push(crate::editing_studio::TextClip {
                clip_id: "preview-title".into(),
                track_id: crate::editing_studio::composition::DEFAULT_TRACK_ID.into(),
                start_us: 0,
                duration_us: 1_000_000,
                text: "Aperçu court".into(),
                font_size_px: 48.0,
                color_hex: "#FFFFFF".into(),
                x_percent: 50.0,
                y_percent: 50.0,
                alignment: crate::editing_studio::TextAlignment::Center,
                bold: true,
                box_style: None,
            });
        composition
            .text_audio
            .motion_elements
            .push(crate::editing_studio::MotionElement {
                element_id: "frame-1".into(),
                label: "Cadre".into(),
                anchor: crate::editing_studio::MotionAnchor {
                    kind: crate::editing_studio::MotionAnchorKind::Time,
                    clip_id: None,
                    passage_id: None,
                    token_id: None,
                    start_us: Some(0),
                    end_us: Some(1_000_000),
                    offset_us: 0,
                },
                style: crate::editing_studio::MotionElementStyle::Accent {
                    shape: crate::editing_studio::AccentShape::Line,
                    color_hex: "#FFFFFF".into(),
                    thickness_px: 2.0,
                    length_percent: 20.0,
                },
                x_percent: 50.0,
                y_percent: 50.0,
                keys: Vec::new(),
                note: String::new(),
            });
        assert!(validate_render_limits(&composition, true).is_ok());
        assert!(
            validate_render_limits(&composition, false)
                .unwrap_err()
                .contains("export final avec motion design")
        );
        composition.text_audio.motion_elements.clear();
        assert!(validate_render_limits(&composition, true).is_ok());
        composition.width = 1081;
        composition.height = 1921;
        assert!(validate_render_limits(&composition, true).is_ok());
        assert_eq!(preview_encoded_dimensions(8192, 8192).unwrap(), (360, 360));
        assert_eq!(
            preview_encoded_dimensions_with_limit(1920, 1080, 450).unwrap(),
            (800, 450)
        );
        assert_eq!(
            preview_encoded_dimensions_with_limit(1920, 1080, 540).unwrap(),
            (960, 540)
        );
        composition.width = 8192;
        composition.height = 8192;
        assert!(validate_render_limits(&composition, true).is_ok());
        composition.width = 1;
        let preview_error = validate_render_limits(&composition, true).unwrap_err();
        assert!(preview_error.contains("2 et 8192"));
        composition.width = 240;
        composition.height = 426;
        assert!(
            validate_render_limits(&composition, false)
                .unwrap_err()
                .contains("360")
        );
    }

    #[test]
    fn render_limits_accept_a_one_hour_1080p_60_fps_composition() {
        let mut composition = Composition::blank("project", "Une heure");
        composition.width = 1920;
        composition.height = 1080;
        composition.fps_num = 60;
        composition.fps_den = 1;
        composition
            .text_clips
            .push(crate::editing_studio::TextClip {
                clip_id: "hour-long-title".into(),
                track_id: crate::editing_studio::composition::DEFAULT_TRACK_ID.into(),
                start_us: 0,
                duration_us: 3_600_000_000,
                text: "Rendu documentaire".into(),
                font_size_px: 48.0,
                color_hex: "#FFFFFF".into(),
                x_percent: 50.0,
                y_percent: 50.0,
                alignment: crate::editing_studio::TextAlignment::Center,
                bold: true,
                box_style: None,
            });

        assert!(validate_render_limits(&composition, false).is_ok());
    }

    #[test]
    fn automatic_preview_defaults_to_first_180_seconds_only_above_ten_minutes() {
        let longer = composition_with_text_duration(600_000_001);
        let mut automatic = preview_range(
            &longer,
            STUDIO_PREVIEW_RANGE_UNSPECIFIED_US,
            STUDIO_PREVIEW_RANGE_UNSPECIFIED_US,
        );
        resolve_preview_range(&longer, &mut automatic).unwrap();
        assert_eq!((automatic.start_us, automatic.end_us), (0, 180_000_000));
        validate_preview_range(&longer, &automatic).unwrap();

        let mut explicit = preview_range(&longer, 360_000_000, 540_000_000);
        resolve_preview_range(&longer, &mut explicit).unwrap();
        assert_eq!(
            (explicit.start_us, explicit.end_us),
            (360_000_000, 540_000_000)
        );

        let exactly_ten_minutes = composition_with_text_duration(600_000_000);
        let mut automatic = preview_range(
            &exactly_ten_minutes,
            STUDIO_PREVIEW_RANGE_UNSPECIFIED_US,
            STUDIO_PREVIEW_RANGE_UNSPECIFIED_US,
        );
        assert!(resolve_preview_range(&exactly_ten_minutes, &mut automatic).is_err());
    }

    #[test]
    fn preview_range_accepts_180_seconds_and_rejects_a_longer_range() {
        let composition = composition_with_text_duration(600_000_000);
        let preview = preview_range(&composition, 60_000_000, 240_000_000);
        validate_preview_range(&composition, &preview).unwrap();

        let too_long = preview_range(&composition, 60_000_000, 240_000_001);
        assert!(validate_preview_range(&composition, &too_long).is_err());
    }

    #[test]
    fn short_preview_limits_use_range_duration_for_a_composition_over_one_hour() {
        let mut composition = composition_with_text_duration(3_600_000_001);
        composition.width = 1920;
        composition.height = 1080;
        composition.fps_num = 60;
        composition.fps_den = 1;

        assert!(validate_render_limits_for_duration(&composition, true, Some(180_000_000)).is_ok());
        assert!(validate_render_limits(&composition, false).is_err());
    }

    #[test]
    fn extreme_portrait_and_landscape_previews_reject_aspect_distortion() {
        for (width, height) in [(2, 8192), (8192, 2)] {
            let error = preview_encoded_dimensions(width, height).unwrap_err();
            assert!(error.contains("ratio source"), "{width}x{height}: {error}");

            let mut composition = Composition::blank("project", "Ratio extrême");
            composition.width = width;
            composition.height = height;
            composition
                .text_clips
                .push(crate::editing_studio::TextClip {
                    clip_id: "one-second".into(),
                    track_id: crate::editing_studio::composition::DEFAULT_TRACK_ID.into(),
                    start_us: 0,
                    duration_us: 1_000_000,
                    text: "Test dimensions".into(),
                    font_size_px: 48.0,
                    color_hex: "#FFFFFF".into(),
                    x_percent: 50.0,
                    y_percent: 50.0,
                    alignment: crate::editing_studio::TextAlignment::Center,
                    bold: true,
                    box_style: None,
                });
            let error = validate_render_limits(&composition, true).unwrap_err();
            assert!(error.contains("ratio source"), "{width}x{height}: {error}");
        }
    }

    #[test]
    fn active_render_from_another_project_is_still_reported() {
        let mut render = super::CompositionRenderState::default();
        render.status_project_id = Some("project-a".into());
        render.status = Some(super::CompositionRenderStatus {
            running: true,
            message: "Annulation du rendu…".into(),
            ..super::CompositionRenderStatus::default()
        });

        assert!(render.running_for_other_project("project-b"));
        assert!(!render.running_for_other_project("project-a"));
    }

    #[test]
    fn rejected_start_does_not_replace_a_running_render_status() {
        let mut render = super::CompositionRenderState::default();
        render.status_project_id = Some("project-a".into());
        render.status = Some(super::CompositionRenderStatus {
            running: true,
            message: "Préparation du rendu…".into(),
            ..super::CompositionRenderStatus::default()
        });

        render.set_start_error(
            "Un rendu est déjà en cours dans ce Studio.".into(),
            "project-a",
        );

        assert!(render.running());
        let status = render.status.as_ref().unwrap();
        assert_eq!(status.message, "Préparation du rendu…");
        assert!(status.error.is_none());
    }

    #[test]
    fn queued_full_render_blocks_duplicates_and_can_be_cancelled_before_start() {
        let snapshot = super::QueuedCompositionSnapshot {
            project_id: "project-a".into(),
            composition_id: "composition-a".into(),
            revision: 7,
            edit_revision: 3,
        };
        let mut render = super::CompositionRenderState::default();
        render.queue_full_render(snapshot.clone()).unwrap();

        assert!(render.running());
        assert!(render.has_pending_full_render());
        assert!(render.status_for_project("project-a").is_some());
        assert!(render.status_for_project("project-b").is_none());
        assert!(render.queue_full_render(snapshot).is_err());

        render.cancel();

        assert!(!render.running());
        assert!(!render.has_pending_full_render());
        assert_eq!(
            render.status.as_ref().map(|status| status.message.as_str()),
            Some("Rendu annulé.")
        );
        assert!(render.status_for_project("project-a").is_some());
    }

    #[test]
    fn queued_render_snapshot_rejects_project_composition_and_revision_changes() {
        let snapshot = super::QueuedCompositionSnapshot {
            project_id: "project-a".into(),
            composition_id: "composition-a".into(),
            revision: 7,
            edit_revision: 3,
        };

        assert!(snapshot.matches("project-a", "composition-a", 7, 3));
        assert!(!snapshot.matches("project-b", "composition-a", 7, 3));
        assert!(!snapshot.matches("project-a", "composition-b", 7, 3));
        assert!(!snapshot.matches("project-a", "composition-a", 8, 3));
        assert!(!snapshot.matches("project-a", "composition-a", 7, 4));
    }

    #[test]
    fn targeted_preview_passes_its_desktop_session_to_the_renderer() {
        let preview = PreviewSpec {
            desktop_session_id: "desktop-session-exact".into(),
            start_us: 0,
            end_us: 1_000_000,
            source_duration_us: 1_000_000,
            frame_times_us: Vec::new(),
            track_ids: None,
        };
        let mut command = crate::system_command::background_command("node");
        add_preview_session_env(&mut command, Some(&preview));

        assert!(command.get_envs().any(|(key, value)| {
            key == OsStr::new("TRACK_CONTENT_DESKTOP_SESSION_ID")
                && value == Some(OsStr::new("desktop-session-exact"))
        }));
    }

    #[test]
    fn targeted_preview_passes_source_duration_to_the_renderer() {
        let preview = PreviewSpec {
            desktop_session_id: "desktop-session-exact".into(),
            start_us: 3_000_000,
            end_us: 5_000_000,
            source_duration_us: 5_000_000,
            frame_times_us: Vec::new(),
            track_ids: Some(vec!["selected-track".into()]),
        };
        let mut command = crate::system_command::background_command("node");
        add_preview_args(&mut command, &preview).unwrap();
        let args = command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect::<Vec<_>>();

        assert_eq!(
            args.windows(2)
                .find(|pair| pair[0] == "--preview-source-duration-us")
                .map(|pair| pair[1].as_str()),
            Some("5000000")
        );
    }

    #[test]
    fn targeted_preview_requires_the_same_clean_composition_and_edit_generation() {
        let started = Composition::blank("project", "Timeline");
        assert!(preview_snapshot_is_current(
            &started,
            7,
            "project",
            Some(&started),
            7,
            false,
            false,
            false,
        ));

        assert!(!preview_snapshot_is_current(
            &started,
            7,
            "project",
            Some(&started),
            8,
            false,
            false,
            false,
        ));
        assert!(!preview_snapshot_is_current(
            &started,
            7,
            "project",
            Some(&started),
            7,
            true,
            false,
            false,
        ));
        assert!(!preview_snapshot_is_current(
            &started,
            7,
            "project",
            Some(&started),
            7,
            false,
            true,
            false,
        ));
        assert!(!preview_snapshot_is_current(
            &started,
            7,
            "project",
            Some(&started),
            7,
            false,
            false,
            true,
        ));

        let mut newer = started.clone();
        newer.revision += 1;
        assert!(!preview_snapshot_is_current(
            &started,
            7,
            "project",
            Some(&newer),
            7,
            false,
            false,
            false,
        ));
        let mut different = started.clone();
        different.composition_id.push_str("-other");
        assert!(!preview_snapshot_is_current(
            &started,
            7,
            "project",
            Some(&different),
            7,
            false,
            false,
            false,
        ));
        assert!(!preview_snapshot_is_current(
            &started,
            7,
            "another-project",
            Some(&started),
            7,
            false,
            false,
            false,
        ));
        assert!(!preview_snapshot_is_current(
            &started, 7, "project", None, 7, false, false, false,
        ));
    }

    #[test]
    fn interrupted_finalizer_keeps_published_render_visible_and_reports_residual_files() {
        let (sender, receiver) = std::sync::mpsc::channel();
        drop(sender);
        let mut render = super::CompositionRenderState {
            status: Some(super::CompositionRenderStatus {
                run_id: "run-a".into(),
                running: true,
                ..super::CompositionRenderStatus::default()
            }),
            receiver: Some(receiver),
            manifest_path: Some(std::path::PathBuf::from("manifest.json")),
            finalizing: true,
            finalization_fallback: Some(super::FinalizationFallback {
                result: Ok(super::RenderWorkerResult::Published(
                    published_render_version(),
                )),
                cancelled: false,
            }),
            ..super::CompositionRenderState::default()
        };
        let mut workspace = super::Workspace::default();
        let ctx = eframe::egui::Context::default();

        render.poll(&mut workspace, &ctx);

        let status = render.status.as_ref().unwrap();
        assert!(!status.running);
        assert_eq!(
            status
                .completed_version
                .as_ref()
                .map(|version| version.version_id.as_str()),
            Some("version-a")
        );
        assert!(status.error.as_deref().is_some_and(|error| {
            error.contains("manifest.json") && error.contains("finalisation")
        }));
        assert!(
            render
                .residual_artifacts
                .contains(&std::path::PathBuf::from("manifest.json"))
        );
        assert!(!render.finalizing);
    }

    #[test]
    fn worker_confirmation_removes_missing_residual_paths_from_running_status() {
        let (sender, receiver) = std::sync::mpsc::channel();
        let _ = sender.send(super::RenderWorkerEvent::ResidualArtifactsChecked(
            Vec::new(),
        ));
        let mut render = super::CompositionRenderState {
            status: Some(super::CompositionRenderStatus {
                running: true,
                message: "Rendu en cours. Chemins de rendus précédents à vérifier : missing.tmp."
                    .into(),
                ..super::CompositionRenderStatus::default()
            }),
            receiver: Some(receiver),
            residual_artifacts: vec![std::path::PathBuf::from("missing.tmp")],
            ..super::CompositionRenderState::default()
        };
        let mut workspace = super::Workspace::default();
        let ctx = eframe::egui::Context::default();

        render.poll(&mut workspace, &ctx);

        assert!(render.residual_artifacts.is_empty());
        assert_eq!(
            render.status.as_ref().map(|status| status.message.as_str()),
            Some("Rendu en cours.")
        );
    }

    #[test]
    fn residual_path_scan_drops_missing_files_and_retains_present_files() {
        let directory = std::env::temp_dir().join(format!(
            "track-content-residual-scan-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&directory).unwrap();
        let present = directory.join("present.tmp");
        let missing = directory.join("missing.tmp");
        std::fs::write(&present, b"residual").unwrap();

        let remaining = super::existing_or_unverifiable_artifacts(&[present.clone(), missing]);

        assert_eq!(remaining, vec![present]);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn render_residual_cleanup_failure_preserves_primary_error() {
        let directory = std::env::temp_dir().join(format!(
            "track-content-render-cleanup-failure-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&directory).unwrap();
        let raw_path = directory.join("raw");
        std::fs::create_dir_all(&raw_path).unwrap();

        let finalized = super::finalize_render(
            super::RenderFinalizationJob {
                paths: super::WorkerPaths {
                    manifest: directory.join("missing-manifest.json"),
                    raw: raw_path.clone(),
                    output: directory.join("missing-output.mp4"),
                    report: directory.join("missing-report.json"),
                },
                public_report: directory.join("public-report.json"),
                composition: None,
                run_id: "cleanup-failure".into(),
                preview_spec: None,
                worker_interrupted: false,
            },
            Err("Échec primaire du rendu.".into()),
            false,
        );
        let result = finalized.result;
        let residual_artifacts = finalized.residual_artifacts;
        std::fs::remove_dir_all(&directory).unwrap();

        let Err(error) = result else {
            panic!("l’échec primaire du rendu doit rester une erreur");
        };
        assert!(error.starts_with("Échec primaire du rendu."));
        assert!(error.contains(&raw_path.display().to_string()));
        assert!(residual_artifacts.contains(&raw_path));
    }

    #[test]
    fn published_render_survives_residual_cleanup_failure() {
        let directory = std::env::temp_dir().join(format!(
            "track-content-render-published-cleanup-failure-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&directory).unwrap();
        let manifest_path = directory.join("manifest.json");
        std::fs::create_dir_all(&manifest_path).unwrap();

        let finalized = super::finalize_render(
            super::RenderFinalizationJob {
                paths: super::WorkerPaths {
                    manifest: manifest_path.clone(),
                    raw: directory.join("raw.mp4"),
                    output: directory.join("output.mp4"),
                    report: directory.join("report.json"),
                },
                public_report: directory.join("public-report.json"),
                composition: None,
                run_id: "published-cleanup-failure".into(),
                preview_spec: None,
                worker_interrupted: false,
            },
            Ok(super::RenderWorkerResult::Published(
                published_render_version(),
            )),
            false,
        );
        let result = finalized.result;
        let cleanup_warning = finalized.cleanup_warning;
        let residual_artifacts = finalized.residual_artifacts;
        std::fs::remove_dir_all(&directory).unwrap();

        let Ok(super::RenderWorkerResult::Published(version)) = result else {
            panic!("un nettoyage incomplet ne doit pas invalider un rendu publié");
        };
        assert_eq!(version.version_id, "version-a");
        assert!(
            cleanup_warning
                .as_deref()
                .is_some_and(|warning| warning.contains(&manifest_path.display().to_string()))
        );
        assert!(residual_artifacts.contains(&manifest_path));
    }
}

#[cfg(test)]
mod work_area_preview_scope_tests {
    use super::{
        Composition, PreviewSpec, has_visible_visual_content, scope_preview_composition,
        validate_preview_range, validate_render_limits_for_duration,
    };
    use crate::editing_studio::{
        AccentShape, AnimationProperty, AudioClip, AudioClipKind, CanvasBackgroundMode,
        CompositionClipEffect, CompositionClipEffectKind, CompositionKeyframe,
        CompositionRenderEngine, CompositionTrack, KeyframeInterpolation, MediaFitMode,
        MotionAnchor, MotionAnchorKind, MotionElement, MotionElementStyle, TextAlignment,
        TextAnimation, TextAnimationTarget, TextClip, VideoClip,
        image_sequencer::{ImageSequencerInstance, SequencerSlot},
    };

    fn motion_element(
        element_id: &str,
        kind: MotionAnchorKind,
        clip_id: Option<&str>,
    ) -> MotionElement {
        let anchor = match kind {
            MotionAnchorKind::Clip => MotionAnchor {
                kind,
                clip_id: clip_id.map(str::to_owned),
                passage_id: None,
                token_id: None,
                start_us: None,
                end_us: None,
                offset_us: 0,
            },
            MotionAnchorKind::Passage => MotionAnchor {
                kind,
                clip_id: None,
                passage_id: Some("passage-1".into()),
                token_id: None,
                start_us: None,
                end_us: None,
                offset_us: 0,
            },
            MotionAnchorKind::Token => MotionAnchor {
                kind,
                clip_id: None,
                passage_id: None,
                token_id: Some("token-1".into()),
                start_us: None,
                end_us: None,
                offset_us: 0,
            },
            MotionAnchorKind::Time => MotionAnchor {
                kind,
                clip_id: None,
                passage_id: None,
                token_id: None,
                start_us: Some(0),
                end_us: Some(1_000_000),
                offset_us: 0,
            },
        };
        MotionElement {
            element_id: element_id.into(),
            label: element_id.into(),
            anchor,
            style: MotionElementStyle::Accent {
                shape: AccentShape::Line,
                color_hex: "#FFFFFF".into(),
                thickness_px: 2.0,
                length_percent: 20.0,
            },
            x_percent: 50.0,
            y_percent: 50.0,
            keys: Vec::new(),
            note: String::new(),
        }
    }

    #[test]
    fn work_area_preview_filters_unselected_tracks_without_mutating_the_source() {
        let mut composition = Composition::blank("project", "Périmètre");
        let video_track_id = composition.tracks[0].track_id.clone();
        composition.tracks.push(CompositionTrack {
            track_id: "audio-track".into(),
            name: "Audio".into(),
            locked: false,
            visible: true,
            muted: false,
        });
        composition.video_clips.push(VideoClip {
            clip_id: "video-1".into(),
            asset_id: "asset-1".into(),
            track_id: video_track_id.clone(),
            start_us: 0,
            source_in_us: 0,
            duration_us: 2_000_000,
        });

        let preview = scope_preview_composition(&composition, &[video_track_id.clone()]).unwrap();

        assert!(preview.tracks[0].visible);
        assert!(!preview.tracks[1].visible);
        assert!(preview.tracks[1].muted);
        assert!(has_visible_visual_content(&preview));
        assert!(composition.tracks[1].visible);
        assert!(!composition.tracks[1].muted);
    }

    #[test]
    fn work_area_preview_scopes_and_recognizes_image_sequencers() {
        let mut composition = Composition::blank("project", "Séquenceur preview");
        let selected_track_id = composition.tracks[0].track_id.clone();
        composition.tracks.push(CompositionTrack {
            track_id: "other-visuals".into(),
            name: "Autres visuels".into(),
            locked: false,
            visible: true,
            muted: false,
        });
        composition
            .image_sequencers
            .push(ImageSequencerInstance::new(
                "sequence-selected",
                selected_track_id.clone(),
                0,
                1_000_000,
                vec![SequencerSlot::new("selected-slot", 0, None, 1_000_000)],
            ));
        composition
            .image_sequencers
            .push(ImageSequencerInstance::new(
                "sequence-excluded",
                "other-visuals",
                0,
                2_000_000,
                vec![SequencerSlot::new("excluded-slot", 0, None, 2_000_000)],
            ));
        composition
            .image_sequencers
            .push(ImageSequencerInstance::new(
                "sequence-disabled",
                selected_track_id.clone(),
                0,
                1_000_000,
                vec![SequencerSlot::new("disabled-slot", 0, None, 1_000_000)],
            ));
        composition
            .disabled_clip_ids
            .insert("sequence-disabled".into());

        let scoped = scope_preview_composition(&composition, &[selected_track_id]).unwrap();

        assert_eq!(
            scoped
                .image_sequencers
                .iter()
                .map(|instance| instance.instance_id.as_str())
                .collect::<Vec<_>>(),
            ["sequence-selected"]
        );
        assert!(scoped.disabled_clip_ids.is_empty());
        assert!(has_visible_visual_content(&scoped));
    }

    #[test]
    fn work_area_preview_prunes_excluded_clip_metadata_and_only_clip_anchors() {
        let mut composition = Composition::blank("project", "Métadonnées scoped");
        let selected_track_id = composition.tracks[0].track_id.clone();
        let excluded_track_id = "excluded-track".to_owned();
        composition.tracks.push(CompositionTrack {
            track_id: excluded_track_id.clone(),
            name: "Hors périmètre".into(),
            locked: false,
            visible: true,
            muted: false,
        });
        composition.video_clips.extend([
            VideoClip {
                clip_id: "selected-video".into(),
                asset_id: "selected-asset".into(),
                track_id: selected_track_id.clone(),
                start_us: 0,
                source_in_us: 0,
                duration_us: 2_000_000,
            },
            VideoClip {
                clip_id: "excluded-video".into(),
                asset_id: "excluded-asset".into(),
                track_id: excluded_track_id.clone(),
                start_us: 0,
                source_in_us: 0,
                duration_us: 2_000_000,
            },
        ]);
        composition.text_clips.extend([
            TextClip {
                clip_id: "selected-text".into(),
                track_id: selected_track_id.clone(),
                start_us: 0,
                duration_us: 2_000_000,
                text: "Sélectionné".into(),
                font_size_px: 48.0,
                color_hex: "#FFFFFF".into(),
                x_percent: 50.0,
                y_percent: 50.0,
                alignment: TextAlignment::Center,
                bold: false,
                box_style: None,
            },
            TextClip {
                clip_id: "excluded-text".into(),
                track_id: excluded_track_id,
                start_us: 0,
                duration_us: 2_000_000,
                text: "Exclu".into(),
                font_size_px: 48.0,
                color_hex: "#FFFFFF".into(),
                x_percent: 50.0,
                y_percent: 50.0,
                alignment: TextAlignment::Center,
                bold: false,
                box_style: None,
            },
        ]);

        for clip_id in ["selected-video", "excluded-video"] {
            composition
                .video_playback_rates
                .insert(clip_id.into(), 1.25);
            composition
                .video_fit_modes
                .insert(clip_id.into(), MediaFitMode::Cover);
            composition
                .visual_fit_modes
                .insert(clip_id.into(), MediaFitMode::Cover);
            composition
                .canvas_background_modes
                .insert(clip_id.into(), CanvasBackgroundMode::SolidColor);
            composition
                .canvas_background_colors
                .insert(clip_id.into(), "#102030".into());
            composition
                .source_audio_muted_clip_ids
                .insert(clip_id.into());
            composition.clip_effects.insert(
                clip_id.into(),
                vec![CompositionClipEffect {
                    effect_id: format!("effect-{clip_id}"),
                    kind: CompositionClipEffectKind::Grayscale,
                    intensity: 0.5,
                    enabled: true,
                }],
            );
            composition.keyframes.push(CompositionKeyframe {
                keyframe_id: format!("key-{clip_id}"),
                clip_id: clip_id.into(),
                property: AnimationProperty::Opacity,
                frame: 0,
                value: 1.0,
                interpolation: KeyframeInterpolation::default(),
            });
        }
        for clip_id in ["selected-text", "excluded-text"] {
            composition.text_audio.animations.push(TextAnimation {
                animation_id: format!("animation-{clip_id}"),
                clip_id: clip_id.into(),
                target: TextAnimationTarget::Block,
                target_id: None,
                recipe: None,
                keys: Vec::new(),
            });
        }
        composition.text_audio.motion_elements.extend([
            motion_element(
                "selected-clip-anchor",
                MotionAnchorKind::Clip,
                Some("selected-video"),
            ),
            motion_element(
                "excluded-clip-anchor",
                MotionAnchorKind::Clip,
                Some("excluded-video"),
            ),
            motion_element("time-anchor", MotionAnchorKind::Time, None),
            motion_element("passage-anchor", MotionAnchorKind::Passage, None),
            motion_element("token-anchor", MotionAnchorKind::Token, None),
        ]);

        let scoped = scope_preview_composition(&composition, &[selected_track_id]).unwrap();

        assert!(scoped.video_playback_rates.contains_key("selected-video"));
        assert!(!scoped.video_playback_rates.contains_key("excluded-video"));
        assert!(scoped.video_fit_modes.contains_key("selected-video"));
        assert!(!scoped.video_fit_modes.contains_key("excluded-video"));
        assert!(scoped.visual_fit_modes.contains_key("selected-video"));
        assert!(!scoped.visual_fit_modes.contains_key("excluded-video"));
        assert!(
            scoped
                .canvas_background_modes
                .contains_key("selected-video")
        );
        assert!(
            !scoped
                .canvas_background_modes
                .contains_key("excluded-video")
        );
        assert!(
            scoped
                .canvas_background_colors
                .contains_key("selected-video")
        );
        assert!(
            !scoped
                .canvas_background_colors
                .contains_key("excluded-video")
        );
        assert!(
            scoped
                .source_audio_muted_clip_ids
                .contains("selected-video")
        );
        assert!(
            !scoped
                .source_audio_muted_clip_ids
                .contains("excluded-video")
        );
        assert!(scoped.clip_effects.contains_key("selected-video"));
        assert!(!scoped.clip_effects.contains_key("excluded-video"));
        assert_eq!(scoped.keyframes.len(), 1);
        assert_eq!(scoped.keyframes[0].clip_id, "selected-video");
        assert_eq!(scoped.text_audio.animations.len(), 1);
        assert_eq!(scoped.text_audio.animations[0].clip_id, "selected-text");
        assert_eq!(
            scoped
                .text_audio
                .motion_elements
                .iter()
                .map(|element| element.element_id.as_str())
                .collect::<Vec<_>>(),
            [
                "selected-clip-anchor",
                "time-anchor",
                "passage-anchor",
                "token-anchor",
            ]
        );
        assert!(
            composition
                .video_playback_rates
                .contains_key("excluded-video")
        );
        assert!(
            composition
                .keyframes
                .iter()
                .any(|key| key.clip_id == "excluded-video")
        );
        assert_eq!(composition.text_audio.animations.len(), 2);
        assert_eq!(composition.text_audio.motion_elements.len(), 5);
    }

    #[test]
    fn audio_only_or_invalid_work_area_scope_cannot_create_a_blank_preview() {
        let mut composition = Composition::blank("project", "Périmètre");
        composition.tracks.push(CompositionTrack {
            track_id: "audio-track".into(),
            name: "Audio".into(),
            locked: false,
            visible: true,
            muted: false,
        });
        let audio_only = scope_preview_composition(&composition, &["audio-track".into()]).unwrap();

        assert!(!has_visible_visual_content(&audio_only));
        assert!(scope_preview_composition(&composition, &[]).is_err());
        assert!(scope_preview_composition(&composition, &["missing-track".into()]).is_err());
    }

    #[test]
    fn scoped_preview_ignores_excluded_hyperframes_limits_but_full_render_keeps_them() {
        let mut composition = Composition::blank("project", "Périmètre");
        composition.render_engine = CompositionRenderEngine::Hyperframes;
        let selected_track_id = composition.tracks[0].track_id.clone();
        let excluded_track_id = "excluded-track".to_owned();
        composition.tracks.push(CompositionTrack {
            track_id: excluded_track_id.clone(),
            name: "Hors périmètre".into(),
            locked: false,
            visible: true,
            muted: false,
        });
        composition.video_clips.extend([
            VideoClip {
                clip_id: "selected-video".into(),
                asset_id: "selected-asset".into(),
                track_id: selected_track_id.clone(),
                start_us: 0,
                source_in_us: 0,
                duration_us: 2_000_000,
            },
            VideoClip {
                clip_id: "excluded-variable-video".into(),
                asset_id: "excluded-asset".into(),
                track_id: excluded_track_id.clone(),
                start_us: 0,
                source_in_us: 0,
                duration_us: 2_000_000,
            },
        ]);
        composition
            .video_playback_rates
            .insert("excluded-variable-video".into(), 2.0);
        composition
            .audio_clips
            .extend((0..49).map(|index| AudioClip {
                clip_id: format!("excluded-audio-{index}"),
                asset_id: format!("excluded-audio-asset-{index}"),
                track_id: excluded_track_id.clone(),
                kind: AudioClipKind::Effect,
                start_us: 0,
                source_in_us: 0,
                duration_us: 2_000_000,
                gain: 1.0,
                fade_in_us: 0,
                fade_out_us: 0,
                narration_text: String::new(),
                voiceover_generation: None,
            }));

        composition.video_clips[1].duration_us = 5_000_000;
        let source_duration_us = composition.duration_us();
        let scoped = scope_preview_composition(&composition, &[selected_track_id.clone()]).unwrap();
        assert_eq!(scoped.video_clips.len(), 1);
        assert!(scoped.audio_clips.is_empty());
        assert_eq!(scoped.duration_us(), 2_000_000);
        assert_eq!(source_duration_us, 5_000_000);
        assert!(validate_render_limits_for_duration(&scoped, true, Some(1_000_000)).is_ok());

        let preview = PreviewSpec {
            desktop_session_id: "session-a".into(),
            start_us: 3_000_000,
            end_us: source_duration_us,
            source_duration_us,
            frame_times_us: Vec::new(),
            track_ids: Some(vec![selected_track_id]),
        };
        assert!(validate_preview_range(&composition, &preview).is_ok());

        let variable_speed_error =
            validate_render_limits_for_duration(&composition, false, None).unwrap_err();
        assert!(variable_speed_error.contains("vitesse variable"));

        composition
            .video_playback_rates
            .insert("excluded-variable-video".into(), 1.0);
        let audio_limit_error =
            validate_render_limits_for_duration(&composition, false, None).unwrap_err();
        assert!(audio_limit_error.contains("48 clips audio"));
    }
}

fn safe_file_stem(value: &str) -> String {
    let stem = value
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_'))
        .take(64)
        .collect::<String>();
    if stem.is_empty() {
        "montage".into()
    } else {
        stem
    }
}
