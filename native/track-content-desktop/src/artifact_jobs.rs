//! One bounded file-access worker shared by the native result surfaces.
use crate::{artifact_access, storage::ArtifactRecord};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
};

#[derive(Clone)]
pub enum Action {
    Video,
    Image,
    Text { copy: bool },
    Export(PathBuf),
}
pub enum Output {
    Video(PathBuf),
    Image(eframe::egui::ColorImage),
    Text(String),
    Exported(PathBuf),
}
pub struct Completion {
    pub artifact: ArtifactRecord,
    pub action: Action,
    pub result: Result<Output, String>,
}

#[derive(Default)]
pub struct Jobs {
    #[allow(clippy::type_complexity)]
    pending: Option<(ArtifactRecord, Action, Receiver<Result<Output, String>>)>,
    cancel: Arc<AtomicBool>,
    project: String,
}

impl Jobs {
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
    pub fn select_project(&mut self, project: &str) {
        if self.project != project {
            self.cancel();
            self.project = project.to_owned();
        }
    }
    pub fn start(&mut self, artifact: ArtifactRecord, action: Action) -> Result<(), String> {
        if self.busy() {
            return Err(
                "Une lecture ou copie est déjà en cours. Attends sa fin ou annule-la.".into(),
            );
        }
        if artifact.project_id != self.project {
            return Err("Le résultat appartient à un autre projet.".into());
        }
        self.cancel = Arc::new(AtomicBool::new(false));
        let cancel = self.cancel.clone();
        let source = artifact.clone();
        let operation = action.clone();
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("artifact-access".into())
            .spawn(move || {
                let checkpoint = || {
                    if cancel.load(Ordering::Relaxed) {
                        Err("Opération annulée.".to_owned())
                    } else {
                        Ok(())
                    }
                };
                let result = (|| {
                    checkpoint()?;
                    let path = artifact_access::local_path(&source.storage_ref)?;
                    match operation {
                        Action::Image => {
                            let (_, image) =
                                artifact_access::image(&source.storage_ref, &source.sha256)?;
                            checkpoint()?;
                            Ok(Output::Image(image))
                        }
                        Action::Video => {
                            artifact_access::verify_controlled(&path, &source.sha256, checkpoint)?;
                            Ok(Output::Video(path))
                        }
                        Action::Text { .. } => {
                            let content = artifact_access::text(&path, &source.sha256)?;
                            checkpoint()?;
                            Ok(Output::Text(content))
                        }
                        Action::Export(destination) => {
                            artifact_access::export_controlled(
                                &path,
                                &source.sha256,
                                &destination,
                                checkpoint,
                            )?;
                            Ok(Output::Exported(destination))
                        }
                    }
                })();
                let _ = tx.send(result);
            })
            .map_err(|e| e.to_string())?;
        self.pending = Some((artifact, action, rx));
        Ok(())
    }
    pub fn poll(&mut self) -> Option<Completion> {
        let (_, _, rx) = self.pending.as_ref()?;
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => {
                Err("La lecture du résultat a été interrompue.".into())
            }
        };
        let (artifact, action, _) = self.pending.take()?;
        // A late completion must never change the clipboard or player of another project,
        // including switching away and back to the original project while a job runs.
        if artifact.project_id != self.project || self.cancel.load(Ordering::Relaxed) {
            return None;
        }
        Some(Completion {
            artifact,
            action,
            result,
        })
    }
}
impl Drop for Jobs {
    fn drop(&mut self) {
        self.cancel();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn artifact() -> ArtifactRecord {
        ArtifactRecord {
            artifact_id: "result".into(),
            project_id: "one".into(),
            tool_id: "test".into(),
            kind: "text".into(),
            name: "result.txt".into(),
            mime_type: "text/plain".into(),
            storage_ref: "unused".into(),
            sha256: "0".repeat(64),
            prompt: None,
            metadata: serde_json::json!({}),
            created_at_ms: 0,
            updated_at_ms: 0,
        }
    }
    fn pending() -> (Jobs, mpsc::Sender<Result<Output, String>>) {
        let (tx, rx) = mpsc::channel();
        let mut jobs = Jobs::default();
        jobs.project = "one".into();
        jobs.pending = Some((artifact(), Action::Text { copy: true }, rx));
        (jobs, tx)
    }
    #[test]
    fn pending_work_is_serial_and_completion_is_delivered_once() {
        let (mut jobs, tx) = pending();
        assert!(jobs.poll().is_none());
        assert!(jobs.start(artifact(), Action::Video).is_err());
        tx.send(Ok(Output::Text("done".into()))).ok().unwrap();
        assert!(matches!(jobs.poll().unwrap().result, Ok(Output::Text(text)) if text == "done"));
        assert!(!jobs.busy());
        assert!(jobs.poll().is_none());
    }
    #[test]
    fn project_changes_and_cancellation_discard_late_completions() {
        for return_to_original in [false, true] {
            let (mut jobs, tx) = pending();
            jobs.select_project("two");
            if return_to_original {
                jobs.select_project("one");
            }
            tx.send(Ok(Output::Text("stale clipboard".into())))
                .ok()
                .unwrap();
            assert!(jobs.poll().is_none());
            assert!(!jobs.busy());
        }
        let (mut jobs, tx) = pending();
        jobs.cancel();
        tx.send(Err("cancelled".into())).ok().unwrap();
        assert!(jobs.poll().is_none());
        assert!(!jobs.busy());
    }
    #[test]
    fn disconnected_worker_releases_slot_and_foreign_project_is_refused() {
        let (mut jobs, tx) = pending();
        drop(tx);
        assert!(jobs.poll().unwrap().result.is_err());
        assert!(!jobs.busy());
        jobs.select_project("two");
        assert!(
            jobs.start(artifact(), Action::Video)
                .unwrap_err()
                .contains("autre projet")
        );
        assert!(!jobs.busy());
    }
}
