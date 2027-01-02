//! Captures à l'aveugle et regards reçus, dans la base du Desktop.

use rusqlite::{OptionalExtension, params};

use super::observation::{Observation, TileRef};
use crate::storage::Database;

pub struct VoiceImageStore {
    database: Database,
}

fn sql_error(error: impl std::fmt::Display) -> String {
    format!("Base voix-image illisible : {error}")
}

impl VoiceImageStore {
    pub fn open() -> Result<Self, String> {
        Self::from_database(Database::open()?)
    }

    pub fn from_database(database: Database) -> Result<Self, String> {
        crate::sqlite_pragmas::apply_busy_timeout(&database.connection)?;
        database
            .connection
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS voice_image_captures (
                    capture_id TEXT PRIMARY KEY,
                    project_id TEXT NOT NULL,
                    composition_id TEXT NOT NULL,
                    tiles_json TEXT NOT NULL,
                    created_at_ms INTEGER NOT NULL
                );
                CREATE TABLE IF NOT EXISTS voice_image_observations (
                    project_id TEXT NOT NULL,
                    composition_id TEXT NOT NULL,
                    passage_id TEXT NOT NULL,
                    observation_json TEXT NOT NULL,
                    updated_at_ms INTEGER NOT NULL,
                    PRIMARY KEY (project_id, composition_id, passage_id)
                );",
            )
            .map_err(sql_error)?;
        Ok(Self { database })
    }

    pub fn database(&self) -> &Database {
        &self.database
    }

    pub fn save_capture(
        &self,
        capture_id: &str,
        project_id: &str,
        composition_id: &str,
        tiles: &[TileRef],
    ) -> Result<(), String> {
        let tiles_json = serde_json::to_string(tiles).map_err(sql_error)?;
        self.database
            .connection
            .execute(
                "INSERT INTO voice_image_captures(capture_id, project_id, composition_id, tiles_json, created_at_ms)
                 VALUES(?1, ?2, ?3, ?4, ?5)",
                params![capture_id, project_id, composition_id, tiles_json, now_ms()],
            )
            .map_err(sql_error)?;
        Ok(())
    }

    pub fn capture_tiles(
        &self,
        capture_id: &str,
        project_id: &str,
        composition_id: &str,
    ) -> Result<Vec<TileRef>, String> {
        let raw: Option<String> = self
            .database
            .connection
            .query_row(
                "SELECT tiles_json FROM voice_image_captures
                 WHERE capture_id=?1 AND project_id=?2 AND composition_id=?3",
                params![capture_id, project_id, composition_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(sql_error)?;
        let raw = raw.ok_or("Capture inconnue pour ce projet et cette chronologie.")?;
        serde_json::from_str(&raw).map_err(sql_error)
    }

    pub fn observations(
        &self,
        project_id: &str,
        composition_id: &str,
    ) -> Result<Vec<Observation>, String> {
        let mut statement = self
            .database
            .connection
            .prepare(
                "SELECT observation_json FROM voice_image_observations
                 WHERE project_id=?1 AND composition_id=?2",
            )
            .map_err(sql_error)?;
        let rows = statement
            .query_map(params![project_id, composition_id], |row| row.get::<_, String>(0))
            .map_err(sql_error)?;
        rows.map(|raw| serde_json::from_str(&raw.map_err(sql_error)?).map_err(sql_error))
            .collect()
    }

    pub fn save_observations(
        &mut self,
        project_id: &str,
        composition_id: &str,
        observations: &[Observation],
    ) -> Result<(), String> {
        let transaction = self.database.connection.transaction().map_err(sql_error)?;
        for observation in observations {
            let raw = serde_json::to_string(observation).map_err(sql_error)?;
            transaction
                .execute(
                    "INSERT INTO voice_image_observations(project_id, composition_id, passage_id, observation_json, updated_at_ms)
                     VALUES(?1, ?2, ?3, ?4, ?5)
                     ON CONFLICT(project_id, composition_id, passage_id)
                     DO UPDATE SET observation_json=excluded.observation_json, updated_at_ms=excluded.updated_at_ms",
                    params![project_id, composition_id, observation.passage_id, raw, now_ms()],
                )
                .map_err(sql_error)?;
        }
        transaction.commit().map_err(sql_error)
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX))
}
