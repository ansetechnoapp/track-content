use rusqlite::{OptionalExtension, TransactionBehavior, params};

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
                "SELECT project_id, revision FROM studio_compositions WHERE composition_id = ?1",
                [&composition.composition_id],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
            )
            .optional()
            .map_err(|error| {
                format!("Impossible de vérifier la révision de la composition : {error}")
            })?;

        let next_revision = match current {
            None if composition.revision == 0 => 1_i64,
            None => {
                return Err("La composition a été supprimée ou son brouillon est périmé.".into());
            }
            Some((stored_project, _revision)) if stored_project != composition.project_id => {
                return Err("L’identifiant de la composition appartient à un autre projet.".into());
            }
            Some((_stored_project, revision))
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
        before_commit(&tx)?;
        tx.commit().map_err(|error| {
            format!("Impossible de valider l’enregistrement de la composition : {error}")
        })?;
        Ok(saved)
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(i64::MAX as u128) as i64
}
