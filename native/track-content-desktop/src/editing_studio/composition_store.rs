use rusqlite::{OptionalExtension, TransactionBehavior, params};
use std::collections::HashMap;

use super::{Composition, StudioStore};

impl StudioStore {
    pub fn list_compositions(&self, project_id: &str) -> Result<Vec<Composition>, String> {
        self.active_project(project_id)?;
        let mut statement = self
            .database
            .connection
            .prepare(
                "SELECT payload_json, revision
                 FROM studio_compositions
                 WHERE project_id = ?1
                 ORDER BY updated_at_ms DESC, composition_id",
            )
            .map_err(|error| {
                format!("Impossible de préparer les compositions du projet : {error}")
            })?;
        let rows = statement
            .query_map([project_id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })
            .map_err(|error| format!("Impossible de lire les compositions du projet : {error}"))?;
        let mut compositions = Vec::new();
        for row in rows {
            let (payload, revision) = row.map_err(|error| {
                format!("Impossible de lire une composition enregistrée : {error}")
            })?;
            let mut composition: Composition = serde_json::from_str(&payload)
                .map_err(|error| format!("Une composition enregistrée est illisible : {error}"))?;
            composition.migrate_legacy_schema()?;
            if composition.project_id != project_id {
                return Err("Une composition enregistrée pointe vers un autre projet.".into());
            }
            composition.revision = u64::try_from(revision)
                .map_err(|_| "La révision d’une composition enregistrée est invalide.")?;
            composition.validate()?;
            compositions.push(composition);
        }
        Ok(compositions)
    }

    pub fn save_composition(&mut self, composition: &Composition) -> Result<Composition, String> {
        self.save_composition_with_transaction(composition, |_| Ok(()))
    }

    pub(crate) fn save_composition_with_transaction<F>(
        &mut self,
        composition: &Composition,
        before_commit: F,
    ) -> Result<Composition, String>
    where
        F: FnOnce(&rusqlite::Transaction<'_>) -> Result<(), String>,
    {
        composition.validate()?;
        let project = self.active_project(&composition.project_id)?;
        if project.archived {
            return Err("Une composition ne peut pas être modifiée dans un projet archivé.".into());
        }

        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| {
                format!("Impossible de verrouiller l’enregistrement de la composition : {error}")
            })?;
        let current = tx
            .query_row(
                "SELECT project_id, revision, payload_json FROM studio_compositions WHERE composition_id = ?1",
                [&composition.composition_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, String>(2)?,
                    ))
                },
            )
            .optional()
            .map_err(|error| {
                format!("Impossible de vérifier la révision de la composition : {error}")
            })?;

        let previous_payload = current
            .as_ref()
            .map(|(_, _, payload)| payload.clone());
        let next_revision = match current {
            None if composition.revision == 0 => 1_i64,
            None => {
                return Err("La composition a été supprimée ou son brouillon est périmé.".into());
            }
            Some((stored_project, _revision, _payload))
                if stored_project != composition.project_id =>
            {
                return Err("L’identifiant de la composition appartient à un autre projet.".into());
            }
            Some((_stored_project, revision, _payload))
                if u64::try_from(revision).ok() == Some(composition.revision) =>
            {
                revision.saturating_add(1)
            }
            Some(_) => {
                return Err(
                    "La composition a été modifiée ailleurs. Recharge-la avant de continuer."
                        .into(),
                );
            }
        };

        let mut saved = composition.clone();
        saved.revision = u64::try_from(next_revision)
            .map_err(|_| "La révision de la composition a dépassé la limite prise en charge.")?;
        saved.updated_at_ms = now_ms();
        let payload = serde_json::to_string(&saved).map_err(|error| {
            format!("Impossible de préparer la composition à enregistrer : {error}")
        })?;

        if composition.revision == 0 {
            tx.execute(
                "INSERT INTO studio_compositions
                   (composition_id, project_id, revision, payload_json, created_at_ms, updated_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    saved.composition_id,
                    saved.project_id,
                    next_revision,
                    payload,
                    saved.created_at_ms,
                    saved.updated_at_ms
                ],
            )
            .map_err(|error| format!("Impossible d’enregistrer la nouvelle composition : {error}"))?;
        } else {
            let updated = tx
                .execute(
                    "UPDATE studio_compositions
                     SET revision = ?3, payload_json = ?4, updated_at_ms = ?5
                     WHERE composition_id = ?1 AND project_id = ?2 AND revision = ?6",
                    params![
                        saved.composition_id,
                        saved.project_id,
                        next_revision,
                        payload,
                        saved.updated_at_ms,
                        i64::try_from(composition.revision)
                            .map_err(|_| "La révision de la composition est invalide.")?
                    ],
                )
                .map_err(|error| {
                    format!("Impossible d’enregistrer les modifications de composition : {error}")
                })?;
            if updated != 1 {
                return Err(
                    "La composition a été modifiée ailleurs. Recharge-la avant de continuer."
                        .into(),
                );
            }
        }
        sync_design_frame_links(&tx, &saved, previous_payload.as_deref())?;
        before_commit(&tx)?;
        tx.commit().map_err(|error| {
            format!("Impossible de valider l’enregistrement de la composition : {error}")
        })?;
        Ok(saved)
    }
}

fn sync_design_frame_links(
    transaction: &rusqlite::Transaction<'_>,
    composition: &Composition,
    previous_payload: Option<&str>,
) -> Result<(), String> {
    let previous_links = previous_payload
        .map(|payload| {
            let previous: Composition = serde_json::from_str(payload).map_err(|error| {
                format!("La composition précédente ne permet pas de vérifier ses frames : {error}")
            })?;
            Ok::<_, String>(
                previous
                    .image_clips
                    .into_iter()
                    .filter_map(|clip| {
                        clip.design_frame_id
                            .map(|frame_id| (frame_id, clip.clip_id))
                    })
                    .collect::<HashMap<_, _>>(),
            )
        })
        .transpose()?
        .unwrap_or_default();
    let next_links = composition
        .image_clips
        .iter()
        .filter_map(|clip| {
            clip.design_frame_id.as_ref().map(|frame_id| {
                (
                    frame_id.clone(),
                    (clip.clip_id.clone(), clip.duration_us),
                )
            })
        })
        .collect::<HashMap<_, _>>();
    if previous_links.is_empty() && next_links.is_empty() {
        return Ok(());
    }

    for (frame_id, previous_clip_id) in &previous_links {
        if !next_links.contains_key(frame_id) {
            transaction
                .execute(
                    "UPDATE studio_design_frames
                     SET clip_id = NULL, duration_us = NULL
                     WHERE project_id = ?1 AND frame_id = ?2 AND clip_id = ?3",
                    params![composition.project_id, frame_id, previous_clip_id],
                )
                .map_err(|error| {
                    format!("Impossible de dissocier le clip de sa frame de conception : {error}")
                })?;
        }
    }

    for (frame_id, (clip_id, duration_us)) in next_links {
        let stored_clip_id: Option<String> = transaction
            .query_row(
                "SELECT clip_id FROM studio_design_frames WHERE project_id = ?1 AND frame_id = ?2",
                params![composition.project_id, frame_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| {
                format!("Impossible de vérifier la liaison de la frame de conception : {error}")
            })?
            .flatten();
        let previous_clip_id = previous_links.get(&frame_id);
        let belongs_to_previous_clip = previous_clip_id
            .is_some_and(|previous_clip_id| {
                stored_clip_id.as_deref() == Some(previous_clip_id.as_str())
            });
        if stored_clip_id
            .as_deref()
            .is_some_and(|stored| stored != clip_id && !belongs_to_previous_clip)
        {
            return Err(format!(
                "La frame {frame_id} est déjà liée à un autre clip de composition. Recharge le montage avant de la réaffecter."
            ));
        }
        let updated = transaction
            .execute(
                "UPDATE studio_design_frames
                 SET clip_id = ?1, duration_us = ?2
                 WHERE project_id = ?3 AND frame_id = ?4
                   AND (clip_id IS NULL OR clip_id = ?5)",
                params![
                    clip_id,
                    duration_us,
                    composition.project_id,
                    frame_id,
                    previous_clip_id.map(String::as_str).unwrap_or("")
                ],
            )
            .map_err(|error| {
                format!("Impossible de synchroniser la durée de la frame de conception : {error}")
            })?;
        if updated != 1 {
            return Err(format!(
                "La frame {frame_id} est absente ou sa liaison a changé pendant l’enregistrement."
            ));
        }
    }
    Ok(())
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(i64::MAX as u128) as i64
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    #[test]
    fn composition_save_links_and_unlinks_design_frames_with_duration_mirrors() {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch(
                "CREATE TABLE studio_design_frames (
                   frame_id TEXT PRIMARY KEY,
                   project_id TEXT NOT NULL,
                   clip_id TEXT,
                   duration_us INTEGER
                 );
                 INSERT INTO studio_design_frames(frame_id,project_id)
                   VALUES('frame-1','project-1');",
            )
            .unwrap();

        let mut composition = Composition::blank("project-1", "Montage principal");
        composition.image_clips.push(super::super::ImageClip {
            clip_id: "clip-1".into(),
            asset_id: "asset-1".into(),
            track_id: "track-v1".into(),
            start_us: 0,
            duration_us: 1_850_000,
            design_frame_id: Some("frame-1".into()),
            scene_id: Some("scene-1".into()),
            auto_timing: true,
        });

        let transaction = connection.unchecked_transaction().unwrap();
        sync_design_frame_links(&transaction, &composition, None).unwrap();
        transaction.commit().unwrap();
        let linked: (Option<String>, Option<i64>) = connection
            .query_row(
                "SELECT clip_id,duration_us FROM studio_design_frames WHERE frame_id='frame-1'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(linked, (Some("clip-1".into()), Some(1_850_000)));

        let previous_payload = serde_json::to_string(&composition).unwrap();
        composition.image_clips.clear();
        let transaction = connection.unchecked_transaction().unwrap();
        sync_design_frame_links(&transaction, &composition, Some(&previous_payload)).unwrap();
        transaction.commit().unwrap();
        let unlinked: (Option<String>, Option<i64>) = connection
            .query_row(
                "SELECT clip_id,duration_us FROM studio_design_frames WHERE frame_id='frame-1'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(unlinked, (None, None));
    }
}
