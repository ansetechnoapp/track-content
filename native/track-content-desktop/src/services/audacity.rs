//! Pure Audacity project validation and run-output helpers shared with UI v2.

use std::path::Path;

use serde_json::Value;

const MAX_AUDACITY_DEFAULT_STDOUT_JSON_BYTES: usize = 4 * 1024 * 1024;
const MAX_AUDACITY_PROJECT_INFO_JSON_BYTES: usize = 16 * 1024 * 1024;
const MAX_AUDACITY_RUN_FILES_JSON_BYTES: usize = 1024 * 1024;

/// Extraction du JSON stdout d'un run Audacity, partagée avec le pont UI v2
/// (`ui_bridge::studio_audio`).
pub(crate) fn audacity_stdout_json(run: &Value) -> Result<Option<Value>, String> {
    let script_id = run
        .get("scriptId")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let max_bytes = match script_id {
        "audacity.project-info" => MAX_AUDACITY_PROJECT_INFO_JSON_BYTES,
        "audacity.run-files" => MAX_AUDACITY_RUN_FILES_JSON_BYTES,
        _ => MAX_AUDACITY_DEFAULT_STDOUT_JSON_BYTES,
    };
    let mut oversized = false;
    let parsed = run
        .get("logs")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .rev()
        .filter(|entry| entry.get("stream").and_then(Value::as_str) == Some("stdout"))
        .find_map(|entry| {
            let message = entry.get("message").and_then(Value::as_str)?;
            if message.len() > max_bytes {
                oversized = true;
                return None;
            }
            serde_json::from_str::<Value>(message.trim()).ok()
        });
    if parsed.is_some() {
        Ok(parsed)
    } else if oversized {
        Err(format!(
            "Le résultat JSON stdout de {script_id} dépasse sa limite de {max_bytes} octets."
        ))
    } else {
        Ok(None)
    }
}

/// Validation locale d'un chemin `.aup3`, partagée avec le pont UI v2
/// (`ui_bridge::studio_audio`).
pub(crate) fn validate_audacity_project_path(path: &str) -> Result<std::path::PathBuf, String> {
    let path_ref = Path::new(path);
    let metadata = std::fs::symlink_metadata(path_ref)
        .map_err(|error| format!("Impossible de vérifier le fichier Audacity : {error}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(
            "Le chemin choisi doit désigner un fichier local ordinaire, sans lien symbolique."
                .to_owned(),
        );
    }
    if !path_ref
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("aup3"))
    {
        return Err("Le fichier choisi doit porter l’extension .aup3.".to_owned());
    }
    path_ref
        .canonicalize()
        .map_err(|error| format!("Impossible de résoudre le chemin du projet Audacity : {error}"))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use serde_json::json;

    use super::{audacity_stdout_json, validate_audacity_project_path};

    #[test]
    fn audacity_stdout_json_parses_latest_valid_stdout_entry() {
        let run = json!({
            "scriptId": "audacity.project-info",
            "logs": [
                {"stream": "stderr", "message": "diagnostic"},
                {"stream": "stdout", "message": "{\"old\":true}"},
                {"stream": "stdout", "message": "not json"},
                {"stream": "stdout", "message": "  {\"projectName\":\"Test\"}  "}
            ]
        });
        let parsed = audacity_stdout_json(&run)
            .expect("parse")
            .expect("json value");
        assert_eq!(parsed["projectName"], "Test");
    }

    #[test]
    fn audacity_stdout_json_rejects_oversized_run_files_payload() {
        let oversized = "x".repeat(1024 * 1024 + 1);
        let run = json!({
            "scriptId": "audacity.run-files",
            "logs": [{"stream": "stdout", "message": oversized}]
        });
        let error = audacity_stdout_json(&run).unwrap_err();
        assert!(error.contains("dépasse sa limite"));
    }

    #[test]
    fn validate_audacity_project_path_requires_regular_aup3_file() {
        let root = std::env::temp_dir().join(format!("track-audacity-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let wrong_ext = root.join("voice.wav");
        fs::write(&wrong_ext, b"wav").unwrap();
        assert!(
            validate_audacity_project_path(&wrong_ext.display().to_string())
                .unwrap_err()
                .contains(".aup3")
        );

        let valid = root.join("session.aup3");
        fs::write(&valid, b"sqlite").unwrap();
        let resolved = validate_audacity_project_path(&valid.display().to_string()).unwrap();
        assert_eq!(resolved, valid.canonicalize().unwrap());

        fs::remove_dir_all(root).unwrap();
    }
}
