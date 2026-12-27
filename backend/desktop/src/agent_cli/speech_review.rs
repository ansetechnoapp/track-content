use super::print_json;
use crate::storage::Database;
use serde_json::json;

pub(super) fn validate(request_path: &str) -> Result<(), String> {
    let request = crate::speech::read_request(request_path)?;
    let preflight = request.preflight();
    if preflight.ready {
        let database = Database::open()?;
        crate::speech::validate_link(&request, &database)?;
        crate::speech::verify_source(&request)?;
    }
    print_json(&json!({
        "schema_version": 1,
        "tool_id": "speech",
        "project_id": request.project_id,
        "draft_id": request.draft_id,
        "ready": preflight.ready,
        "blockers": preflight.blockers,
        "warnings": preflight.warnings,
        "remove_count": preflight.remove_count,
        "keep_count": preflight.keep_count,
        "removed_duration_seconds": preflight.removed_duration_seconds,
        "report": request.report()
    }))
}

pub(super) fn export(request_path: &str) -> Result<(), String> {
    let request = crate::speech::read_request(request_path)?;
    let saved = crate::speech::save_outputs(&request)?;
    print_json(&json!({
        "schema_version": 1,
        "tool_id": "speech",
        "project_id": request.project_id,
        "operation": saved.operation,
        "artifacts": saved.artifacts,
        "result_dir": saved.result_dir,
        "capcut_write_performed": false
    }))
}

pub(super) fn separation_plan(request_path: &str) -> Result<(), String> {
    let request = crate::speech::read_request(request_path)?;
    let database = Database::open()?;
    crate::speech::validate_link(&request, &database)?;
    crate::speech::verify_source(&request)?;
    let ranges = request.separation_ranges()?;
    print_json(&json!({
        "format": "track-content-speech-separation-plan-v1",
        "schema_version": 1,
        "tool_id": "speech",
        "project_id": request.project_id,
        "draft_id": request.draft_id,
        "expected_revision": request.expected_revision,
        "source_media_id": request.source_media_id,
        "source_sha256": request.source_sha256,
        "ranges": ranges,
        "capcut_write_performed": false
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    fn requests_are_versioned_and_reject_unknown_fields() {
        let valid = br#"{"format":"track-content-speech-review-request-v1","schema_version":1,"project_id":"p1","draft_id":"d1","expected_revision":2,"source_path":"C:/media/source.mp4","source_sha256":null,"duration_seconds":8.0,"sensitivity":"normal","keep_ambiguous":true,"merge_short_gaps":true,"segments":[{"segment_id":"s1","start_seconds":1.0,"end_seconds":2.0,"text":"Bonjour","confidence":0.9,"reason":"confirmed speech","sources":["speech"],"decision":"remove"}]}"#;
        let request = serde_json::from_slice::<crate::speech::ReviewRequest>(valid).unwrap();
        assert_eq!(request.segments.len(), 1);
        let unknown = br#"{"format":"track-content-speech-review-request-v1","schema_version":1,"project_id":"p1","draft_id":"d1","expected_revision":2,"source_path":"C:/media/source.mp4","duration_seconds":8.0,"sensitivity":"normal","keep_ambiguous":true,"merge_short_gaps":true,"segments":[],"shell":"cmd.exe"}"#;
        assert!(serde_json::from_slice::<crate::speech::ReviewRequest>(unknown).is_err());
    }
}
