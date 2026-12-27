use crate::{
    agent_runtime_contract::{PROTOCOL, SESSION_TTL_MS},
    storage::Database,
};
use serde_json::{Value, json};

pub fn current_status() -> Result<Value, String> {
    let database = Database::open()?;
    status(&database)
}

pub fn status(database: &Database) -> Result<Value, String> {
    let mut query = database
        .connection
        .prepare(
            "SELECT session_id,process_id,started_at_ms,updated_at_ms,state_json
             FROM desktop_agent_sessions
             WHERE active=1 AND updated_at_ms>=?1
             ORDER BY started_at_ms",
        )
        .map_err(|error| error.to_string())?;
    let rows = query
        .query_map([now_ms() - SESSION_TTL_MS], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, u32>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, i64>(3)?,
                row.get::<_, String>(4)?,
            ))
        })
        .map_err(|error| error.to_string())?;
    let mut sessions = Vec::new();
    for row in rows {
        let (id, process_id, started, updated, state) = row.map_err(|error| error.to_string())?;
        let state: Value = serde_json::from_str(&state)
            .map_err(|error| format!("État de session illisible : {error}"))?;
        sessions.push(json!({
            "session_id": id,
            "process_id": process_id,
            "started_at_ms": started,
            "updated_at_ms": updated,
            "state": state,
        }));
    }
    Ok(json!({
        "schema_version": 1,
        "protocol": PROTOCOL,
        "running": !sessions.is_empty(),
        "sessions": sessions,
    }))
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}
