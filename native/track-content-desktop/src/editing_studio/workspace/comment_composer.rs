use std::sync::mpsc;
use std::time::Instant;

use super::super::CommentDraft;
use super::*;

impl Workspace {
    pub fn cancel_composer(&mut self) {
        let project_id = self.project_id.clone();
        let version_id = self.version_id.clone();
        let key = (project_id.clone(), version_id.clone());
        let pending_save = self.draft_save_rx.take();
        self.composing = false;
        self.draft_text.clear();
        self.draft_anchor = None;
        self.draft_target_point = None;
        self.draft_dirty = false;
        self.draft_save_error = None;
        self.draft_save_at = None;
        self.draft_saving_revision = None;
        self.notice = None;
        self.pending_proof_frame_index = None;
        self.proof_loading = false;
        self.proof_rx = None;
        self.draft_cancel_key = Some(key);
        let (tx, rx) = mpsc::channel();
        self.draft_cancel_rx = Some(rx);
        std::thread::spawn(move || {
            if let Some(receiver) = pending_save {
                let _ = receiver.recv();
            }
            let result =
                StudioStore::open().and_then(|store| store.delete_draft(&project_id, &version_id));
            let _ = tx.send(result);
        });
    }
    pub(super) fn flush_composer_draft_on_shutdown(&mut self) {
        if !self.composing || !self.draft_dirty {
            return;
        }
        let Some(draft) = self.comment_draft_for_current_state() else {
            return;
        };
        let pending_save = self.draft_save_rx.take();
        std::thread::spawn(move || {
            if let Some(receiver) = pending_save {
                let _ = receiver.recv();
            }
            let _ = StudioStore::open().and_then(|store| store.save_draft(&draft));
        });
    }
    pub fn return_to_correction_origin(&mut self) {
        if let Some(review) = self.correction_review.clone() {
            self.select_version(&review.source_version_id);
        }
    }
    pub(super) fn persist_composer_before_navigation(&mut self) -> Result<(), String> {
        if !self.composing && !self.draft_dirty && self.draft_save_rx.is_none() {
            return Ok(());
        }
        if let Some(error) = self.draft_save_error.as_deref() {
            return Err(format!(
                "La sauvegarde Studio du brouillon a échoué : {error}. Le texte est conservé; reprends l’enregistrement dans le panneau Commentaires avant de reprendre la navigation."
            ));
        }
        let Some(_draft) = self.comment_draft_for_current_state() else {
            return if self.draft_text.trim().is_empty() {
                Ok(())
            } else {
                Err(
                    "Le brouillon n’a pas encore d’image cible indexée; le texte reste ouvert."
                        .into(),
                )
            };
        };
        if self.draft_save_rx.is_some() {
            return Err(
                "La sauvegarde Studio du brouillon est en cours; attends sa confirmation avant de changer de version ou de projet.".into(),
            );
        }
        if self.draft_dirty {
            self.draft_save_at = Some(Instant::now());
            return Err(
                "La sauvegarde Studio du brouillon a été lancée; attends sa confirmation avant de changer de version ou de projet."
                    .into(),
            );
        }
        Ok(())
    }
    pub fn retry_comment_draft_save(&mut self) {
        if self.draft_dirty && self.draft_save_rx.is_none() && self.composing {
            self.draft_save_error = None;
            self.draft_save_at = Some(Instant::now());
            self.notice = None;
        }
    }
    pub(super) fn comment_draft_for_current_state(&self) -> Option<CommentDraft> {
        let version = self.current_version()?;
        let target = self
            .draft_target_point
            .or_else(|| self.draft_anchor.as_ref().map(|anchor| anchor.point))?;
        let prepared = self.draft_anchor.as_ref().filter(|anchor| {
            anchor.version_id == version.version_id
                && anchor.point.frame_index == target.frame_index
        });
        Some(CommentDraft {
            project_id: self.project_id.clone(),
            version_id: version.version_id.clone(),
            frame_index: target.frame_index,
            pts: target.pts,
            time_base_num: version.time_base_num,
            time_base_den: version.time_base_den,
            timestamp_us: target.timestamp_us,
            proof_path: prepared
                .map_or_else(String::new, |anchor| anchor.path.display().to_string()),
            proof_sha256: prepared.map_or_else(String::new, |anchor| anchor.sha256.clone()),
            body: self.draft_text.clone(),
            updated_at_ms: 0,
        })
    }
    pub fn clear_composer_state(&mut self) {
        self.composing = false;
        self.draft_text.clear();
        self.draft_anchor = None;
        self.draft_target_point = None;
        self.draft_dirty = false;
        self.draft_save_error = None;
        self.draft_save_at = None;
        self.draft_saving_revision = None;
        self.proof_loading = false;
        self.proof_rx = None;
        self.pending_proof_frame_index = None;
    }
    pub fn point_at_current(&self) -> Option<super::super::media::FramePoint> {
        self.frame_index
            .as_ref()?
            .point(self.current_frame_index)
            .or_else(|| {
                self.frame_index
                    .as_ref()?
                    .nearest(self.current_time_seconds)
            })
    }
    pub fn request_comment(&mut self) {
        if self.draft_cancel_rx.is_some() {
            self.notice = Some("La suppression du brouillon précédent se termine encore.".into());
            return;
        }
        let Some(point) = self.point_at_current() else {
            self.notice = Some("L’indexation précise n’est pas encore prête.".into());
            return;
        };
        let _ = self.player.command("pause", None);
        self.composing = true;
        self.selected_comment_id = None;
        self.draft_target_point = Some(point);
        if self.cancelled_draft_key.as_ref()
            == Some(&(self.project_id.clone(), self.version_id.clone()))
        {
            self.cancelled_draft_key = None;
        }
        self.request_proof(point.frame_index);
    }
    pub fn request_proof(&mut self, frame_index: u64) {
        let Some(version) = self.current_version().cloned() else {
            return;
        };
        let Some(index) = self.frame_index.as_ref() else {
            self.pending_proof_frame_index = Some(frame_index);
            return;
        };
        let Some(point) = index.point(frame_index) else {
            self.notice = Some("Cette image ne figure pas dans l’index décodé.".into());
            return;
        };
        self.draft_target_point = Some(point);
        if self.proof_loading {
            self.pending_proof_frame_index = Some(frame_index);
            return;
        }
        self.proof_loading = true;
        let version_id = version.version_id.clone();
        let (tx, rx) = mpsc::channel();
        self.proof_rx = Some(rx);
        std::thread::spawn(move || {
            let result = (|| {
                let store = StudioStore::open()?;
                super::super::media::save_frame_proof(&store, &version, point)
            })();
            let _ = tx.send(ProofResult {
                version_id,
                point,
                result,
            });
        });
    }
}
