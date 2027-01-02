use rusqlite::{OptionalExtension, TransactionBehavior, params};
use std::collections::{HashMap, HashSet};

use super::{Composition, StudioStore};

const MAX_COMPOSITION_JSON_BYTES: usize = 64 * 1024 * 1024;
pub const COMPOSITION_PAGE_SIZE: usize = 50;
pub const MAX_COMPOSITION_PAGE_SIZE: usize = 100;
const MAX_COMPOSITION_PAGE_BYTES: usize = 64 * 1024 * 1024;
const COMPOSITION_ORDER_SETTING_PREFIX: &str = "studio:composition-order:";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompositionCursor {
    pub created_at_ms: i64,
    pub composition_id: String,
}

#[derive(Clone, Debug)]
pub struct CompositionPage {
    /// Rows contain the assets stored on those compositions. Call `merge_project_composition_assets`
    /// after exhausting all pages when a caller needs the legacy project-wide asset union.
    pub items: Vec<Composition>,
    pub next_cursor: Option<CompositionCursor>,
}

pub fn merge_project_composition_assets(compositions: &mut [Composition]) {
    let mut project_assets = Vec::new();
    let mut project_asset_ids = HashSet::new();
    for composition in compositions.iter() {
        for asset in &composition.assets {
            if project_asset_ids.insert(asset.asset_id.clone()) {
                project_assets.push(asset.clone());
            }
        }
    }
    for composition in compositions {
        composition.assets = project_assets.clone();
    }
}

fn validate_composition_payload_size(bytes: usize, maximum: usize) -> Result<(), String> {
    if bytes > maximum {
        return Err(format!(
            "Le JSON d’une composition dépasse la limite autorisée de {maximum} octets."
        ));
    }
    Ok(())
}

/// Relit une composition enregistrée : schéma, projet et révision contrôlés.
fn decode_stored_composition(
    project_id: &str,
    composition_id: &str,
    created_at_ms: i64,
    revision: i64,
    payload: Option<String>,
) -> Result<Composition, String> {
    let payload = payload.ok_or_else(|| {
        format!("La composition {composition_id} n’a pas de contenu JSON lisible.")
    })?;
    let mut composition: Composition = serde_json::from_str(&payload)
        .map_err(|error| format!("Une composition enregistrée est illisible : {error}"))?;
    composition.migrate_legacy_schema()?;
    if composition.project_id != project_id {
        return Err("Une composition enregistrée pointe vers un autre projet.".into());
    }
    composition.created_at_ms = created_at_ms;
    composition.revision = u64::try_from(revision)
        .map_err(|_| "La révision d’une composition enregistrée est invalide.")?;
    composition.validate()?;
    Ok(composition)
}

impl StudioStore {
    pub fn list_compositions(&self, project_id: &str) -> Result<Vec<Composition>, String> {
        self.list_compositions_with_payload_limit(project_id, MAX_COMPOSITION_JSON_BYTES)
    }

    /// Reads one keyset page. The legacy full-list API remains available for callers that require
    /// the complete project-wide asset union.
    pub fn list_composition_page(
        &self,
        project_id: &str,
        after: Option<&CompositionCursor>,
        limit: usize,
    ) -> Result<CompositionPage, String> {
        self.list_composition_page_with_payload_limit(
            project_id,
            after,
            limit,
            MAX_COMPOSITION_JSON_BYTES,
        )
    }

    pub(super) fn list_composition_page_with_payload_limit(
        &self,
        project_id: &str,
        after: Option<&CompositionCursor>,
        limit: usize,
        maximum_payload_bytes: usize,
    ) -> Result<CompositionPage, String> {
        self.active_project(project_id)?;
        if !(1..=MAX_COMPOSITION_PAGE_SIZE).contains(&limit) {
            return Err(format!(
                "La taille de page des compositions doit être comprise entre 1 et {MAX_COMPOSITION_PAGE_SIZE}."
            ));
        }
        if after.is_some_and(|cursor| cursor.composition_id.is_empty()) {
            return Err("Le curseur de composition est incomplet.".into());
        }
        let maximum_payload_bytes = i64::try_from(maximum_payload_bytes)
            .map_err(|_| "La limite de lecture des compositions est invalide.".to_owned())?;
        let query_limit = i64::try_from(limit.saturating_add(1))
            .map_err(|_| "La taille de page des compositions est invalide.".to_owned())?;
        let (after_created_at, after_id) = after
            .map(|cursor| {
                (
                    Some(cursor.created_at_ms),
                    Some(cursor.composition_id.as_str()),
                )
            })
            .unwrap_or((None, None));
        let mut statement = self
            .database
            .connection
            .prepare(
                "SELECT composition_id, created_at_ms, length(CAST(payload_json AS BLOB)),
                        revision,
                        CASE WHEN length(CAST(payload_json AS BLOB)) <= ?5
                             THEN payload_json ELSE NULL END
                 FROM studio_compositions
                 WHERE project_id = ?1
                   AND (?2 IS NULL OR created_at_ms > ?2
                        OR (created_at_ms = ?2 AND composition_id > ?3))
                 ORDER BY created_at_ms ASC, composition_id ASC
                 LIMIT ?4",
            )
            .map_err(|error| {
                format!("Impossible de préparer une page de compositions : {error}")
            })?;
        let rows = statement
            .query_map(
                params![
                    project_id,
                    after_created_at,
                    after_id,
                    query_limit,
                    maximum_payload_bytes
                ],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, i64>(2)?,
                        row.get::<_, i64>(3)?,
                        row.get::<_, Option<String>>(4)?,
                    ))
                },
            )
            .map_err(|error| format!("Impossible de lire une page de compositions : {error}"))?;

        let mut items = Vec::with_capacity(limit);
        let mut page_payload_bytes = 0usize;
        let mut has_more = false;
        for row in rows {
            let (composition_id, created_at_ms, payload_bytes, revision, payload) =
                row.map_err(|error| {
                    format!("Impossible de lire une composition de la page : {error}")
                })?;
            if items.len() == limit {
                has_more = true;
                break;
            }
            let payload_bytes = usize::try_from(payload_bytes)
                .map_err(|_| "La taille d’une composition enregistrée est invalide.".to_owned())?;
            validate_composition_payload_size(payload_bytes, maximum_payload_bytes as usize)?;
            if !items.is_empty()
                && page_payload_bytes.saturating_add(payload_bytes) > MAX_COMPOSITION_PAGE_BYTES
            {
                has_more = true;
                break;
            }
            let composition = decode_stored_composition(
                project_id,
                &composition_id,
                created_at_ms,
                revision,
                payload,
            )?;
            page_payload_bytes = page_payload_bytes.saturating_add(payload_bytes);
            items.push(composition);
        }
        let next_cursor = if has_more {
            items.last().map(|composition| CompositionCursor {
                created_at_ms: composition.created_at_ms,
                composition_id: composition.composition_id.clone(),
            })
        } else {
            None
        };
        Ok(CompositionPage { items, next_cursor })
    }

    /// Lit une seule composition par sa clé, sans charger les autres chronologies du projet.
    pub fn get_composition(
        &self,
        project_id: &str,
        composition_id: &str,
    ) -> Result<Option<Composition>, String> {
        self.active_project(project_id)?;
        let row = self
            .database
            .connection
            .query_row(
                "SELECT created_at_ms, length(CAST(payload_json AS BLOB)), revision,
                        CASE WHEN length(CAST(payload_json AS BLOB)) <= ?3
                             THEN payload_json ELSE NULL END
                 FROM studio_compositions
                 WHERE project_id = ?1 AND composition_id = ?2",
                params![
                    project_id,
                    composition_id,
                    i64::try_from(MAX_COMPOSITION_JSON_BYTES).unwrap_or(i64::MAX)
                ],
                |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, i64>(2)?,
                        row.get::<_, Option<String>>(3)?,
                    ))
                },
            )
            .optional()
            .map_err(|error| format!("Impossible de lire la composition : {error}"))?;
        let Some((created_at_ms, payload_bytes, revision, payload)) = row else {
            return Ok(None);
        };
        validate_composition_payload_size(
            usize::try_from(payload_bytes)
                .map_err(|_| "La taille d’une composition enregistrée est invalide.".to_owned())?,
            MAX_COMPOSITION_JSON_BYTES,
        )?;
        decode_stored_composition(project_id, composition_id, created_at_ms, revision, payload)
            .map(Some)
    }

    pub(super) fn list_compositions_with_payload_limit(
        &self,
        project_id: &str,
        maximum_payload_bytes: usize,
    ) -> Result<Vec<Composition>, String> {
        self.active_project(project_id)?;
        // Keep the same read snapshot for every continuation page. The public
        // page API remains available to incremental consumers, while callers
        // that need the complete collection retain their original contract.
        let read_snapshot = self
            .database
            .connection
            .unchecked_transaction()
            .map_err(|error| {
                format!("Impossible de verrouiller la lecture des compositions : {error}")
            })?;
        let mut compositions = Vec::new();
        let mut cursor = None;
        loop {
            let page = if maximum_payload_bytes == MAX_COMPOSITION_JSON_BYTES {
                self.list_composition_page(project_id, cursor.as_ref(), COMPOSITION_PAGE_SIZE)?
            } else {
                self.list_composition_page_with_payload_limit(
                    project_id,
                    cursor.as_ref(),
                    COMPOSITION_PAGE_SIZE,
                    maximum_payload_bytes,
                )?
            };
            compositions.extend(page.items);
            match page.next_cursor {
                Some(next_cursor) => cursor = Some(next_cursor),
                None => break,
            }
        }
        // Creation order is the stable fallback. A project-specific ID list
        // preserves an explicit "make primary" reorder across reloads; IDs
        // that were deleted or never saved are ignored, and newly saved rows
        // stay at the end in creation order.
        let positions = self.saved_composition_positions(project_id)?;
        compositions.sort_by_key(|composition| {
            positions
                .get(&composition.composition_id)
                .copied()
                .unwrap_or(usize::MAX)
        });
        merge_project_composition_assets(&mut compositions);
        read_snapshot.commit().map_err(|error| {
            format!("Impossible de terminer la lecture des compositions : {error}")
        })?;
        Ok(compositions)
    }

    /// Rang de chaque chronologie dans l'ordre explicite du projet (vide si aucun).
    fn saved_composition_positions(
        &self,
        project_id: &str,
    ) -> Result<HashMap<String, usize>, String> {
        let saved_order: Option<String> = self
            .database
            .connection
            .query_row(
                "SELECT value_json FROM app_settings WHERE setting_key = ?1",
                [composition_order_setting_key(project_id)],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| format!("Impossible de lire l’ordre des chronologies : {error}"))?;
        Ok(saved_order
            .and_then(|value| serde_json::from_str::<Vec<String>>(&value).ok())
            .unwrap_or_default()
            .into_iter()
            .enumerate()
            .map(|(index, composition_id)| (composition_id, index))
            .collect())
    }

    /// Identifiants des chronologies dans leur ordre d'affichage, sans lire `payload_json`.
    pub fn list_composition_ids(&self, project_id: &str) -> Result<Vec<String>, String> {
        self.active_project(project_id)?;
        let mut ids = composition_ids_by_creation(&self.database.connection, project_id)?;
        let positions = self.saved_composition_positions(project_id)?;
        ids.sort_by_key(|id| positions.get(id).copied().unwrap_or(usize::MAX));
        Ok(ids)
    }

    pub fn reorder_composition_ids(
        &mut self,
        project_id: &str,
        composition_ids: &[String],
    ) -> Result<Vec<String>, String> {
        // `active_project` refuse un projet archivé ou absent du registre canonique.
        self.active_project(project_id)?;
        let serialized = serde_json::to_string(composition_ids).map_err(|error| {
            format!("Impossible de préparer l’ordre des chronologies : {error}")
        })?;
        let transaction = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| format!("Impossible de verrouiller les chronologies : {error}"))?;
        let existing = composition_ids_by_creation(&transaction, project_id)?;
        validate_composition_order(&existing, composition_ids)?;
        transaction
            .execute(
                "INSERT INTO app_settings(setting_key, value_json, updated_at_ms)
                 VALUES(?1, ?2, ?3)
                 ON CONFLICT(setting_key) DO UPDATE SET
                    value_json=excluded.value_json,
                    updated_at_ms=excluded.updated_at_ms",
                params![
                    composition_order_setting_key(project_id),
                    serialized,
                    now_ms()
                ],
            )
            .and_then(|_| transaction.commit())
            .map_err(|error| {
                format!("Impossible d’enregistrer l’ordre des chronologies : {error}")
            })?;
        Ok(composition_ids.to_vec())
    }

    /// Place une chronologie en tête (chronologie principale).
    pub fn pin_composition_id(
        &mut self,
        project_id: &str,
        composition_id: &str,
    ) -> Result<Vec<String>, String> {
        let mut ids = self.list_composition_ids(project_id)?;
        let position = ids
            .iter()
            .position(|id| id == composition_id)
            .ok_or_else(|| "Chronologie introuvable.".to_owned())?;
        ids[..=position].rotate_right(1);
        self.reorder_composition_ids(project_id, &ids)
    }

    pub fn save_composition_order(
        &mut self,
        project_id: &str,
        composition_ids: &[String],
    ) -> Result<(), String> {
        if self.active_project(project_id)?.archived {
            return Err(
                "Une chronologie ne peut pas être réordonnée dans un projet archivé.".into(),
            );
        }
        if composition_ids.len() > 10_000
            || composition_ids
                .iter()
                .any(|composition_id| composition_id.trim().is_empty())
        {
            return Err("L’ordre des chronologies est invalide.".into());
        }
        let unique_ids = composition_ids.iter().collect::<HashSet<_>>();
        if unique_ids.len() != composition_ids.len() {
            return Err("L’ordre des chronologies contient un identifiant en double.".into());
        }
        let serialized = serde_json::to_string(composition_ids).map_err(|error| {
            format!("Impossible de préparer l’ordre des chronologies : {error}")
        })?;
        self.database
            .connection
            .execute(
                "INSERT INTO app_settings(setting_key, value_json, updated_at_ms)
                 VALUES(?1, ?2, ?3)
                 ON CONFLICT(setting_key) DO UPDATE SET
                    value_json=excluded.value_json,
                    updated_at_ms=excluded.updated_at_ms",
                params![
                    composition_order_setting_key(project_id),
                    serialized,
                    now_ms()
                ],
            )
            .map_err(|error| {
                format!("Impossible d’enregistrer l’ordre des chronologies : {error}")
            })?;
        Ok(())
    }
}

fn composition_ids_by_creation(
    connection: &rusqlite::Connection,
    project_id: &str,
) -> Result<Vec<String>, String> {
    let read = || -> rusqlite::Result<Vec<String>> {
        connection
            .prepare(
                "SELECT composition_id FROM studio_compositions WHERE project_id = ?1
                 ORDER BY created_at_ms ASC, composition_id ASC",
            )?
            .query_map([project_id], |row| row.get(0))?
            .collect()
    };
    read().map_err(|error| format!("Impossible de lire les chronologies : {error}"))
}

pub fn validate_composition_order(
    existing: &[String],
    requested: &[String],
) -> Result<(), String> {
    if requested.is_empty() {
        return Err("composition_ids doit contenir l’ordre complet des chronologies.".into());
    }
    let mut seen = HashSet::with_capacity(requested.len());
    for composition_id in requested {
        if !seen.insert(composition_id.as_str()) {
            return Err("L’ordre des chronologies contient un identifiant en double.".into());
        }
        if !existing.iter().any(|existing| existing == composition_id) {
            return Err(format!(
                "La chronologie {composition_id} n’appartient pas à ce projet."
            ));
        }
    }
    if seen.len() != existing.len() {
        return Err(
            "composition_ids doit lister chaque chronologie du projet exactement une fois.".into(),
        );
    }
    Ok(())
}

impl StudioStore {
    pub fn save_composition(&mut self, composition: &Composition) -> Result<Composition, String> {
        self.save_composition_with_transaction(composition, |_| Ok(()))
    }

    pub fn save_composition_with_transaction<F>(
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

        let previous_payload = current.as_ref().map(|(_, _, payload)| payload.clone());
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
        validate_composition_payload_size(payload.len(), MAX_COMPOSITION_JSON_BYTES)?;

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
        crate::events::cli_notify::notify_composition_changed(
            &saved.project_id,
            &saved.composition_id,
            saved.revision,
            false,
        );
        Ok(saved)
    }

    pub fn delete_composition(
        &mut self,
        project_id: &str,
        composition_id: &str,
    ) -> Result<(), String> {
        self.delete_composition_inner(project_id, composition_id, None, false)
    }

    pub fn delete_composition_checked(
        &mut self,
        project_id: &str,
        composition_id: &str,
        expected_revision: u64,
        require_not_last: bool,
    ) -> Result<(), String> {
        self.delete_composition_inner(
            project_id,
            composition_id,
            Some(expected_revision),
            require_not_last,
        )
    }

    fn delete_composition_inner(
        &mut self,
        project_id: &str,
        composition_id: &str,
        expected_revision: Option<u64>,
        require_not_last: bool,
    ) -> Result<(), String> {
        let project = self.active_project(project_id)?;
        if project.archived {
            return Err(
                "Une composition ne peut pas être supprimée dans un projet archivé.".into(),
            );
        }
        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| {
                format!("Impossible de verrouiller la suppression de la composition : {error}")
            })?;
        let existing: Option<(i64, String)> = tx
            .query_row(
                "SELECT revision, payload_json FROM studio_compositions WHERE composition_id = ?1 AND project_id = ?2",
                params![composition_id, project_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|error| {
                format!("Impossible de vérifier la composition à supprimer : {error}")
            })?;
        let Some((stored_revision, previous_payload)) = existing else {
            return Err("La chronologie à supprimer est introuvable.".into());
        };
        if let Some(expected_revision) = expected_revision
            && u64::try_from(stored_revision).ok() != Some(expected_revision)
        {
            return Err(format!(
                "Révision périmée : attendue {expected_revision}, actuelle {stored_revision}. Recharge la composition avant de réessayer."
            ));
        }
        if require_not_last {
            let remaining: i64 = tx
                .query_row(
                    "SELECT COUNT(*) FROM studio_compositions WHERE project_id = ?1",
                    [project_id],
                    |row| row.get(0),
                )
                .map_err(|error| {
                    format!("Impossible de compter les chronologies du projet : {error}")
                })?;
            if remaining <= 1 {
                return Err(
                    "Impossible de supprimer la dernière chronologie du projet; conserve au moins un montage."
                        .into(),
                );
            }
        }
        if let Ok(previous) = serde_json::from_str::<Composition>(&previous_payload) {
            let mut cleared = previous;
            cleared.image_clips.clear();
            sync_design_frame_links(&tx, &cleared, Some(&previous_payload))?;
        }
        tx.execute(
            "DELETE FROM studio_compositions WHERE composition_id = ?1 AND project_id = ?2",
            params![composition_id, project_id],
        )
        .map_err(|error| {
            if error.sqlite_error_code() == Some(rusqlite::ErrorCode::ConstraintViolation) {
                return "Cette chronologie garde l’historique des images posées depuis « Visuels du script » : elle ne peut pas être supprimée. Renomme-la ou place-la en dernier."
                    .to_owned();
            }
            format!("Impossible de supprimer la chronologie : {error}")
        })?;
        let order_key = composition_order_setting_key(project_id);
        let saved_order: Option<String> = tx
            .query_row(
                "SELECT value_json FROM app_settings WHERE setting_key = ?1",
                [&order_key],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| format!("Impossible de lire l’ordre des chronologies : {error}"))?;
        if let Some(saved_order) = saved_order {
            match serde_json::from_str::<Vec<String>>(&saved_order) {
                Ok(mut composition_ids) => {
                    composition_ids.retain(|id| id != composition_id);
                    let serialized = serde_json::to_string(&composition_ids).map_err(|error| {
                        format!("Impossible de préparer l’ordre des chronologies : {error}")
                    })?;
                    tx.execute(
                        "UPDATE app_settings SET value_json = ?2, updated_at_ms = ?3
                         WHERE setting_key = ?1",
                        params![order_key, serialized, now_ms()],
                    )
                    .map_err(|error| {
                        format!("Impossible de mettre à jour l’ordre des chronologies : {error}")
                    })?;
                }
                Err(_) => {
                    tx.execute(
                        "DELETE FROM app_settings WHERE setting_key = ?1",
                        [&order_key],
                    )
                    .map_err(|error| {
                        format!("Impossible de nettoyer l’ordre des chronologies : {error}")
                    })?;
                }
            }
        }
        tx.commit().map_err(|error| {
            format!("Impossible de valider la suppression de la chronologie : {error}")
        })?;
        crate::events::cli_notify::notify_composition_changed(
            project_id,
            composition_id,
            0,
            true,
        );
        Ok(())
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
            clip.design_frame_id
                .as_ref()
                .map(|frame_id| (frame_id.clone(), (clip.clip_id.clone(), clip.duration_us)))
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
        let belongs_to_previous_clip = previous_clip_id.is_some_and(|previous_clip_id| {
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

fn composition_order_setting_key(project_id: &str) -> String {
    format!("{COMPOSITION_ORDER_SETTING_PREFIX}{project_id}")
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

    #[test]
    fn delete_composition_checked_enforces_revision_and_last_composition_inside_tx() {
        let root = std::env::temp_dir().join(format!(
            "track-content-composition-store-delete-{}",
            uuid::Uuid::new_v4()
        ));
        let project_dir = root.join("project").join("00000001");
        std::fs::create_dir_all(&project_dir).unwrap();
        std::fs::write(
            project_dir.join("Info.md"),
            "# Fixture\n\n- Identifiant local du dossier : `00000001`\n- Titre exact du projet : Fixture\n- Identifiant Studio (`projectId`) : `studio-fixture`\n- Identifiant CapCut (`draftId`) :\n- État de la liaison : non vérifiée\n- Statut du projet : actif\n",
        )
        .unwrap();
        let canonical_project_root = root.join("project").canonicalize().unwrap();
        let database_path = root.join("studio-test.sqlite");
        let connection = Connection::open(&database_path).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE project_registry(folder_id TEXT,project_id TEXT,title TEXT,draft_id TEXT,archived INTEGER,link_status TEXT,observed_capcut_title TEXT,link_issue TEXT);
                 INSERT INTO project_registry VALUES('fixture','studio-fixture','Fixture',NULL,0,'missing',NULL,NULL);
                 CREATE TABLE app_settings(setting_key TEXT PRIMARY KEY,value_json TEXT NOT NULL,updated_at_ms INTEGER NOT NULL);
                 CREATE TABLE studio_compositions(composition_id TEXT PRIMARY KEY,project_id TEXT,revision INTEGER,payload_json TEXT,created_at_ms INTEGER,updated_at_ms INTEGER);
                 CREATE TABLE studio_design_frames(frame_id TEXT PRIMARY KEY,project_id TEXT NOT NULL,clip_id TEXT,duration_us INTEGER);",
            )
            .unwrap();
        let mut store = StudioStore {
            database: crate::storage::Database { connection },
            desktop_root: root.clone(),
            canonical_project_root: Some(canonical_project_root),
        };
        let first = store
            .save_composition(&Composition::blank("studio-fixture", "Principale"))
            .unwrap();
        assert!(
            store
                .delete_composition_checked(
                    "studio-fixture",
                    &first.composition_id,
                    first.revision,
                    true
                )
                .is_err()
        );
        let second = store
            .save_composition(&Composition::blank("studio-fixture", "Variante"))
            .unwrap();
        assert!(
            store
                .delete_composition_checked(
                    "studio-fixture",
                    &second.composition_id,
                    second.revision + 1,
                    true,
                )
                .is_err()
        );
        store
            .delete_composition_checked(
                "studio-fixture",
                &second.composition_id,
                second.revision,
                true,
            )
            .unwrap();
        assert_eq!(store.list_compositions("studio-fixture").unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn composition_ids_are_listed_reordered_and_pinned_without_reading_payloads() {
        let root = std::env::temp_dir().join(format!(
            "track-content-composition-store-order-{}",
            uuid::Uuid::new_v4()
        ));
        let project_dir = root.join("project").join("00000001");
        std::fs::create_dir_all(&project_dir).unwrap();
        std::fs::write(
            project_dir.join("Info.md"),
            "# Fixture\n\n- Identifiant local du dossier : `00000001`\n- Titre exact du projet : Fixture\n- Identifiant Studio (`projectId`) : `studio-fixture`\n- Identifiant CapCut (`draftId`) :\n- État de la liaison : non vérifiée\n- Statut du projet : actif\n",
        )
        .unwrap();
        let connection = Connection::open_in_memory().unwrap();
        // Des `payload_json` illisibles : toute désérialisation ferait échouer le test.
        connection
            .execute_batch(
                "CREATE TABLE project_registry(folder_id TEXT,project_id TEXT,title TEXT,draft_id TEXT,archived INTEGER,link_status TEXT,observed_capcut_title TEXT,link_issue TEXT);
                 INSERT INTO project_registry VALUES('fixture','studio-fixture','Fixture',NULL,0,'missing',NULL,NULL);
                 CREATE TABLE app_settings(setting_key TEXT PRIMARY KEY,value_json TEXT NOT NULL,updated_at_ms INTEGER NOT NULL);
                 CREATE TABLE studio_compositions(composition_id TEXT PRIMARY KEY,project_id TEXT,revision INTEGER,payload_json TEXT,created_at_ms INTEGER,updated_at_ms INTEGER);
                 INSERT INTO studio_compositions VALUES('b','studio-fixture',1,'illisible',2,2);
                 INSERT INTO studio_compositions VALUES('a','studio-fixture',1,'illisible',1,1);
                 INSERT INTO studio_compositions VALUES('c','studio-fixture',1,'illisible',3,3);
                 INSERT INTO studio_compositions VALUES('x','autre-projet',1,'illisible',0,0);",
            )
            .unwrap();
        let mut store = StudioStore {
            database: crate::storage::Database { connection },
            desktop_root: root.clone(),
            canonical_project_root: Some(root.join("project").canonicalize().unwrap()),
        };
        let ids = |values: &[&str]| values.iter().map(|v| (*v).to_owned()).collect::<Vec<_>>();
        let project = "studio-fixture";
        assert_eq!(store.list_composition_ids(project).unwrap(), ids(&["a", "b", "c"]));

        let order = ids(&["c", "a", "b"]);
        assert_eq!(store.reorder_composition_ids(project, &order).unwrap(), order);
        assert_eq!(store.list_composition_ids(project).unwrap(), order);

        for invalid in [&["c", "a", "x"][..], &["c", "a", "a"], &["c", "a"], &[]] {
            assert!(store.reorder_composition_ids(project, &ids(invalid)).is_err());
        }
        assert_eq!(store.list_composition_ids(project).unwrap(), order);

        assert_eq!(
            store.pin_composition_id(project, "b").unwrap(),
            ids(&["b", "c", "a"])
        );
        assert_eq!(
            store.pin_composition_id(project, "x").unwrap_err(),
            "Chronologie introuvable."
        );
        assert_eq!(store.list_composition_ids(project).unwrap(), ids(&["b", "c", "a"]));
        assert!(store.list_composition_ids("inconnu").is_err());
        let _ = std::fs::remove_dir_all(&root);
    }
}
