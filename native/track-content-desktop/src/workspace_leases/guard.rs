//! Détection native des processus morts (sans sous-processus) et garde d'écriture UI v2.

use super::{
    HUMAN_UI_OWNER_ID, LeaseError, LeaseMode, LeaseOwnerKind, LeaseScopeKind,
    store::WorkspaceLeaseStore,
};
use serde_json::Value;

const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
const ERROR_ACCESS_DENIED: u32 = 5;
const STILL_ACTIVE: u32 = 259;

/// Un PID Windows est vivant si `OpenProcess` réussit et si `GetExitCodeProcess`
/// renvoie `STILL_ACTIVE`. Aucun sous-processus n'est lancé.
#[cfg(windows)]
pub fn is_pid_alive(pid: u32) -> bool {
    use std::ffi::{c_int, c_void};

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn OpenProcess(access: u32, inherit: c_int, pid: u32) -> *mut c_void;
        fn GetExitCodeProcess(handle: *mut c_void, exit_code: *mut u32) -> c_int;
        fn CloseHandle(handle: *mut c_void) -> c_int;
        fn GetLastError() -> u32;
    }

    if pid == 0 {
        return false;
    }
    // SAFETY: appels `kernel32` à arguments scalaires; le handle est fermé juste après.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return GetLastError() == ERROR_ACCESS_DENIED;
        }
        let mut exit_code: u32 = 0;
        let queried = GetExitCodeProcess(handle, &mut exit_code);
        CloseHandle(handle);
        queried != 0 && exit_code == STILL_ACTIVE
    }
}

#[cfg(not(windows))]
pub fn is_pid_alive(pid: u32) -> bool {
    let _ = pid;
    true
}

fn is_read_only(method: &str) -> bool {
    const READ_SUFFIXES: &[&str] = &[
        "status",
        "list",
        "show",
        "get",
        "scan",
        "preview",
        "export_status",
        "catalog",
        "plan",
        "state",
        "check",
        "capabilities",
        "world_list",
        "export_motion_scene_json",
        "validate",
        "discover",
        "search",
        "poll",
        "board",
        "comments",
        "sources",
        "meter",
        "monitor",
        "native_transport",
        "copy_prompt",
        "share",
        "share_selection",
        "export_cancel",
        "reveal",
    ];
    const READ_METHODS: &[&str] = &[
        "studio.bootstrap",
        "studio.motion.craft.catalog",
        "studio.motion.craft.get_recipe",
        "studio.motion.craft.preview_html",
        "studio.motion.craft.fast_preview",
        "studio.visual_fx_ir.compile",
        "studio.transitions.list",
        "studio.adjustment_layer.list",
        "studio.subject_mask.probe",
        "studio.subject_mask.extract",
        "studio.timeline_diff.inspect",
        "studio.intellisearch.query",
        "studio.retention.audit",
        "studio.packaging.audit",
        "studio.media.proxies.status",
        "studio.audio.voice.preview_sample",
        "studio.audio.voice.sessions.list",
        "studio.audio.voice.retention.get",
        "studio.audio.voice.niche_voices.list",
        "studio.audio.project_results_refresh",
        "studio.catalog.search",
        "studio.subprojects.list",
        "studio.sfx.preview",
        "studio.captions.probe",
        "studio.copyright.audit",
        "studio.transcript.list",
        "studio.frame_studio.probe",
        "studio.frame_studio.get",
        "studio.frame_studio.list",
        "studio.frame_studio.inspect",
        "studio.frame_studio.components",
    ];
    READ_METHODS.contains(&method)
        || method.starts_with("studio.player.")
        || method.starts_with("studio.playback.")
        || method.starts_with("studio.views.")
        || READ_SUFFIXES
            .iter()
            .any(|suffix| method.ends_with(&format!(".{suffix}")))
}

fn composition_id_or_star(params: &Value) -> String {
    for key in ["compositionId", "composition_id"] {
        if let Some(value) = params.get(key).and_then(Value::as_str)
            && !value.trim().is_empty()
        {
            return value.trim().to_owned();
        }
    }
    "*".to_owned()
}

/// Mappe une méthode RPC d'écriture vers la zone qu'elle protège.
/// `None` signifie « aucune écriture de zone » (lecture seule ou projet inconnu).
pub fn map_ui_rpc_to_write_scope(
    method: &str,
    pid: &str,
    params: &Value,
) -> Option<(LeaseScopeKind, String)> {
    if pid.trim().is_empty() || is_read_only(method) {
        return None;
    }
    let project_id = pid.trim().to_owned();
    match method {
        "artifacts.purge" | "studio.code_artefacts.purge" => {
            return Some((LeaseScopeKind::Cleanup, project_id));
        }
        "studio.composition.export" | "studio.work_area.subrender" => {
            return Some((LeaseScopeKind::Render, composition_id_or_star(params)));
        }
        "studio.motion.craft.update_clip"
        | "studio.motion.craft.save_recipe"
        | "studio.motion.craft.unpack_layers" => {
            return Some((LeaseScopeKind::TimelineAll, composition_id_or_star(params)));
        }
        "studio.motion.craft.render" => {
            let insert = params
                .get("insertOnTimeline")
                .or_else(|| params.get("insert_on_timeline"))
                .or_else(|| params.get("request").and_then(|r| r.get("insertOnTimeline")))
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if insert {
                return Some((LeaseScopeKind::TimelineAll, composition_id_or_star(params)));
            }
            return None;
        }
        "studio.audio.voice.generate"
        | "studio.audio.voice.generate_batch"
        | "studio.audio.voice.session.resume"
        | "studio.audio.voice.batch.resume" => {
            return Some((LeaseScopeKind::AudioVoiceQueue, project_id));
        }
        _ => {}
    }
    if method.starts_with("studio.text_audio.") {
        return Some((LeaseScopeKind::Script, project_id));
    }
    if method.starts_with("studio.visuals.") {
        return Some((LeaseScopeKind::Visuals, project_id));
    }
    let timeline_mutation = method.starts_with("studio.composition.")
        || method.starts_with("studio.timeline.")
        || method.starts_with("studio.stage.")
        || method.starts_with("studio.sequence.")
        || method.starts_with("studio.rhythm.")
        || matches!(
            method,
            "studio.silence.apply"
                | "studio.media.pick_import"
                | "studio.audio.candidate_action"
                | "studio.audio.voice.insert_candidate"
                | "studio.audio.voice.insert_candidates_batch"
                | "studio.sequencer.create"
                | "studio.template.apply"
                | "studio.template.apply_component"
                | "studio.audio.duck_track"
                | "studio.audio.track_flags"
                | "studio.audio.clip_update"
        );
    if timeline_mutation {
        return Some((LeaseScopeKind::TimelineAll, composition_id_or_star(params)));
    }
    None
}

/// Vérifie l'accès en écriture d'une méthode UI v2 sur un magasin donné.
pub fn check_ui_rpc_writable(
    store: &mut WorkspaceLeaseStore,
    account_id: &str,
    method: &str,
    project_id: &str,
    params: &Value,
) -> Result<(), (&'static str, String)> {
    let Some((scope, resource_id)) = map_ui_rpc_to_write_scope(method, project_id, params) else {
        return Ok(());
    };
    let check = store
        .check_access(
            account_id,
            project_id,
            scope,
            &resource_id,
            LeaseMode::Exclusive,
            Some(HUMAN_UI_OWNER_ID),
        )
        .map_err(lease_error)?;
    match check.blocking_lease {
        Some(holder) if holder.owner_kind != LeaseOwnerKind::HumanUi => Err((
            "resource_locked",
            format!(
                "Zone '{}' pilotée par {} ({}). Clique sur 'Reprendre la main' pour éditer.",
                scope.label_fr(),
                holder.owner_label,
                holder.task_summary
            ),
        )),
        _ => Ok(()),
    }
}

/// Garde centralisé du pont UI v2 : ouvre la base de baux du profil Desktop.
#[cfg(not(test))]
pub fn assert_ui_rpc_writable(
    method: &str,
    project_id: &str,
    params: &Value,
) -> Result<(), (&'static str, String)> {
    if map_ui_rpc_to_write_scope(method, project_id, params).is_none() {
        return Ok(());
    }
    let mut store = WorkspaceLeaseStore::open().map_err(lease_error)?;
    let account_id = crate::workspace_leases::active_account_id();
    check_ui_rpc_writable(&mut store, &account_id, method, project_id, params)
}

/// Sous `cargo test`, la base du profil utilisateur n'est jamais ouverte ni purgée;
/// `check_ui_rpc_writable` couvre la garde avec un magasin en mémoire.
#[cfg(test)]
pub fn assert_ui_rpc_writable(
    _method: &str,
    _project_id: &str,
    _params: &Value,
) -> Result<(), (&'static str, String)> {
    Ok(())
}

fn lease_error(error: LeaseError) -> (&'static str, String) {
    (error.code, error.message)
}
