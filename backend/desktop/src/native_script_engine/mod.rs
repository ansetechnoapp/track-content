//! Moteur natif Rust de scripts agents (catalogue JSON SSOT + scheduler + runner).
//! Remplace le démon Node persistant `script-bridge.mjs` pour les 10 commandes cœur.

pub mod catalog;
pub mod runner;
pub mod scheduler;

use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use uuid::Uuid;

use catalog::{
    ScriptDefinition, build_command_plan, find_script, inputs_fingerprint, load_catalog,
    needs_human_approval, resolve_command, serialize_script, validate_inputs,
};
use runner::RunnerContext;
use scheduler::{NativeResourceScheduler, default_scheduler_root, now_iso8601};

#[derive(Clone, Debug)]
struct ApprovalEntry {
    script_id: String,
    project_id: String,
    inputs_fingerprint: String,
    approved_at: String,
    expires_at: Instant,
}

pub struct NativeScriptEngine {
    root: PathBuf,
    node_exe: PathBuf,
    catalog: Arc<Vec<ScriptDefinition>>,
    scheduler: Arc<NativeResourceScheduler>,
    runner: Arc<RunnerContext>,
    approvals: Mutex<HashMap<String, ApprovalEntry>>,
}

impl NativeScriptEngine {
    pub fn new(
        root: PathBuf,
        runs_dir: PathBuf,
        data_dir: PathBuf,
        desktop_exe: PathBuf,
        node_exe: PathBuf,
    ) -> Result<Self, String> {
        let catalog = Arc::new(load_catalog(&root)?);
        let scheduler_root = default_scheduler_root(&data_dir);
        let scheduler = Arc::new(NativeResourceScheduler::new(scheduler_root));
        let runner = Arc::new(RunnerContext {
            root: root.clone(),
            runs_dir,
            data_dir,
            desktop_exe,
            node_exe: node_exe.clone(),
            scheduler: Arc::clone(&scheduler),
            catalog: Arc::clone(&catalog),
            active_cancels: Arc::new(Mutex::new(HashMap::new())),
        });
        Ok(Self {
            root,
            node_exe,
            catalog,
            scheduler,
            runner,
            approvals: Mutex::new(HashMap::new()),
        })
    }

    pub fn is_native_command(command: &str) -> bool {
        matches!(
            command,
            "catalog"
                | "plan"
                | "approve"
                | "run"
                | "runs"
                | "runs_all"
                | "scheduler.status"
                | "diagnostics"
                | "status"
                | "cancel"
        )
    }

    pub fn dispatch(&self, request: &Value) -> Option<Result<Value, String>> {
        let command = request.get("command").and_then(Value::as_str)?;
        if !Self::is_native_command(command) {
            return None;
        }
        let id = request.get("id").and_then(Value::as_str).unwrap_or("");
        Some(self.handle(id, command, request))
    }

    fn enabled_script(&self, script_id: &str) -> Result<ScriptDefinition, String> {
        let script = find_script(&self.catalog, script_id)
            .ok_or_else(|| format!("Script agent introuvable : {script_id}"))?;
        if let Some(ref reason) = script.execution_disabled_reason {
            return Err(reason.clone());
        }
        Ok(script.clone())
    }

    fn handle(&self, id: &str, command: &str, request: &Value) -> Result<Value, String> {
        match command {
            "catalog" => {
                let active_only = request
                    .get("active_only")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let mut scripts = Vec::new();
                for script in self.catalog.iter() {
                    if script.execution_disabled_reason.is_some() {
                        continue;
                    }
                    if active_only && script.legacy == Some(true) {
                        continue;
                    }
                    let req_approval = needs_human_approval(&self.catalog, &script.id).unwrap_or(true);
                    scripts.push(serialize_script(script, &self.root, &self.node_exe, Some(req_approval)));
                }
                Ok(json!({ "schema_version": 1, "scripts": scripts }))
            }
            "plan" => {
                let script_id = request
                    .get("script_id")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let script = self.enabled_script(script_id)?;
                let inputs = validate_inputs(&script, request.get("inputs"))?;
                let commands = build_command_plan(
                    &self.catalog,
                    &script,
                    &inputs,
                    &self.root,
                    &self.node_exe,
                )?;
                Ok(json!({
                    "schema_version": 1,
                    "script": serialize_script(&script, &self.root, &self.node_exe, None),
                    "requires_human_approval": needs_human_approval(&self.catalog, &script.id)?,
                    "resolved_inputs": inputs,
                    "resolved_commands": commands,
                }))
            }
            "approve" => {
                let script_id = request
                    .get("script_id")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let script = self.enabled_script(script_id)?;
                if !needs_human_approval(&self.catalog, &script.id)? {
                    return Err("Un script en lecture seule ne demande pas de validation d’écriture.".to_owned());
                }
                let inputs = validate_inputs(&script, request.get("inputs"))?;
                let project_id = request
                    .get("project_id")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("desktop-global")
                    .to_owned();
                let approval_id = Uuid::new_v4().to_string();
                let approved_at = now_iso8601();
                let fp = inputs_fingerprint(&script, &inputs);
                self.approvals
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .insert(
                        approval_id.clone(),
                        ApprovalEntry {
                            script_id: script.id,
                            project_id,
                            inputs_fingerprint: fp,
                            approved_at: approved_at.clone(),
                            expires_at: Instant::now() + Duration::from_secs(600),
                        },
                    );
                Ok(json!({
                    "schema_version": 1,
                    "approval_id": approval_id,
                    "approved_at": approved_at,
                    "expires_in_seconds": 600,
                }))
            }
            "run" => {
                let script_id = request
                    .get("script_id")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let script = self.enabled_script(script_id)?;
                let inputs = validate_inputs(&script, request.get("inputs"))?;
                let dry_run = request.get("dry_run").and_then(Value::as_bool).unwrap_or(false);
                let project_id = request
                    .get("project_id")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("desktop-global")
                    .to_owned();
                let mut human_approval = None;
                if needs_human_approval(&self.catalog, &script.id)? && !dry_run {
                    let approval_id = request
                        .get("approval_id")
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    let fp = inputs_fingerprint(&script, &inputs);
                    let entry = self
                        .approvals
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .remove(approval_id);
                    let Some(entry) = entry else {
                        return Err("Cette exécution exige une confirmation humaine récente dans Track Content Desktop.".to_owned());
                    };
                    if entry.expires_at < Instant::now() {
                        return Err("Cette exécution exige une confirmation humaine récente dans Track Content Desktop.".to_owned());
                    }
                    if entry.script_id != script.id
                        || entry.project_id != project_id
                        || entry.inputs_fingerprint != fp
                    {
                        return Err("La confirmation ne correspond plus au script, au projet ou aux paramètres affichés.".to_owned());
                    }
                    human_approval = Some(json!({
                        "approvedBy": "desktop-user",
                        "approvedAt": entry.approved_at,
                        "approvalId": approval_id,
                        "scriptId": script.id,
                        "projectId": entry.project_id,
                        "inputsFingerprint": fp,
                    }));
                }
                let rec = self
                    .runner
                    .start_run("desktop".to_owned(), project_id, script, inputs, dry_run, human_approval)?;
                serde_json::to_value(rec).map_err(|err| err.to_string())
            }
            "runs" => {
                let project_id = request
                    .get("project_id")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("desktop-global");
                let limit = request.get("limit").and_then(Value::as_u64).unwrap_or(0) as usize;
                let list = self.runner.list_runs("desktop", project_id, limit)?;
                serde_json::to_value(list).map_err(|err| err.to_string())
            }
            "runs_all" => {
                if !id.starts_with("hub.") {
                    return Err("La commande runs_all est réservée au cockpit Scripts agents.".to_owned());
                }
                let limit = request.get("limit").and_then(Value::as_u64).unwrap_or(120) as usize;
                let list = self.runner.list_all_runs("desktop", limit)?;
                Ok(json!({ "schema_version": 1, "runs": list }))
            }
            "scheduler.status" => {
                if !id.starts_with("hub.") {
                    return Err("L’état du scheduler est réservé au cockpit Scripts agents.".to_owned());
                }
                self.scheduler.status()
            }
            "diagnostics" => {
                if !id.starts_with("hub.") {
                    return Err("Les diagnostics de runtimes sont réservés au cockpit Scripts agents.".to_owned());
                }
                Ok(self.inspect_runtimes())
            }
            "status" => {
                let project_id = request
                    .get("project_id")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("desktop-global");
                let run_id = request.get("run_id").and_then(Value::as_str).unwrap_or("");
                let run = self
                    .runner
                    .get_run("desktop", project_id, run_id)?
                    .ok_or_else(|| "Exécution de script introuvable.".to_owned())?;
                serde_json::to_value(run).map_err(|err| err.to_string())
            }
            "cancel" => {
                let project_id = request
                    .get("project_id")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("desktop-global");
                let run_id = request.get("run_id").and_then(Value::as_str).unwrap_or("");
                let run = self.runner.cancel_run("desktop", project_id, run_id)?;
                serde_json::to_value(run).map_err(|err| err.to_string())
            }
            _ => Err(format!("Commande du moteur natif inconnue : {command}")),
        }
    }

    fn inspect_runtimes(&self) -> Value {
        let probes = [
            ("runtime.node-version", "Node.js"),
            ("runtime.python-version", "Python"),
            ("video.ffmpeg-version", "FFmpeg"),
            ("video.tools-check", "Outils vidéo"),
        ];
        let handles: Vec<_> = probes
            .into_iter()
            .map(|(script_id, label)| {
                let root = self.root.clone();
                let node_exe = self.node_exe.clone();
                let catalog = Arc::clone(&self.catalog);
                std::thread::spawn(move || inspect_one(&catalog, script_id, label, &root, &node_exe))
            })
            .collect();
        let runtimes: Vec<Value> = handles
            .into_iter()
            .filter_map(|h| h.join().ok())
            .collect();
        json!({ "schema_version": 1, "runtimes": runtimes })
    }
}

fn inspect_one(
    catalog: &[ScriptDefinition],
    script_id: &str,
    label: &str,
    root: &Path,
    node_exe: &Path,
) -> Value {
    let Some(script) = find_script(catalog, script_id) else {
        return json!({ "id": script_id, "label": label, "available": false, "error": "Diagnostic absent du registre." });
    };
    let empty = std::collections::BTreeMap::new();
    let Ok(Some(cmd)) = resolve_command(script, &empty, root, node_exe) else {
        return json!({ "id": script_id, "label": label, "available": false, "error": "Commande de diagnostic indisponible." });
    };
    match crate::system_command::background_command(&cmd.executable)
        .args(&cmd.args)
        .current_dir(&cmd.cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
    {
        Ok(output) if output.status.success() => {
            let text = format!(
                "{}\n{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            let first = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("Disponible");
            json!({ "id": script_id, "label": label, "available": true, "version": first })
        }
        Ok(output) => json!({
            "id": script_id,
            "label": label,
            "available": false,
            "error": String::from_utf8_lossy(&output.stderr).trim().to_owned()
        }),
        Err(err) => json!({ "id": script_id, "label": label, "available": false, "error": err.to_string() }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::Duration;

    fn temp_engine() -> (PathBuf, NativeScriptEngine) {
        let dir = std::env::temp_dir().join(format!("tc_native_engine_{}", Uuid::new_v4()));
        let runs_dir = dir.join("runs");
        let data_dir = dir.join("data");
        fs::create_dir_all(&runs_dir).unwrap();
        fs::create_dir_all(&data_dir).unwrap();
        let repo_root = crate::workspace_root()
            .parent()
            .and_then(Path::parent)
            .expect("repo root")
            .to_path_buf();
        let engine = NativeScriptEngine::new(
            repo_root,
            runs_dir,
            data_dir,
            std::env::current_exe().unwrap(),
            PathBuf::from("node"),
        )
        .expect("engine should initialize");
        (dir, engine)
    }

    #[test]
    fn loads_full_json_ssot_catalog_and_hides_disabled_scripts() {
        let (dir, engine) = temp_engine();
        assert_eq!(engine.catalog.len(), 118);
        let res = engine
            .dispatch(&json!({"id": "t1", "command": "catalog"}))
            .expect("handled natively")
            .expect("catalog ok");
        let scripts = res["scripts"].as_array().unwrap();
        assert!(scripts.len() >= 110);
        assert!(!scripts.iter().any(|s| s["id"] == "capcut.split-apply"));
        assert!(scripts.iter().any(|s| s["id"] == "video.script-visuals-execute-route"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn approve_and_run_enforces_exact_input_fingerprint() {
        let (dir, engine) = temp_engine();
        let req_plan = json!({
            "id": "t2",
            "command": "plan",
            "script_id": "capcut.transitions-apply",
            "inputs": {
                "projectId": "p1",
                "draftId": "d1",
                "projectTitle": "Projet",
                "transitionSlug": "fondu-panneau"
            }
        });
        let plan = engine.dispatch(&req_plan).unwrap().unwrap();
        assert_eq!(plan["requires_human_approval"], true);

        let approval = engine
            .dispatch(&json!({
                "id": "t3",
                "command": "approve",
                "script_id": "capcut.transitions-apply",
                "project_id": "p1",
                "inputs": {
                    "projectId": "p1",
                    "draftId": "d1",
                    "projectTitle": "Projet",
                    "transitionSlug": "fondu-panneau"
                }
            }))
            .unwrap()
            .unwrap();
        let approval_id = approval["approval_id"].as_str().unwrap().to_owned();

        let err = engine
            .dispatch(&json!({
                "id": "t4",
                "command": "run",
                "script_id": "capcut.transitions-apply",
                "project_id": "p1",
                "approval_id": approval_id,
                "inputs": {
                    "projectId": "p1",
                    "draftId": "d1",
                    "projectTitle": "Projet",
                    "transitionSlug": "fuite-solaire"
                }
            }))
            .unwrap()
            .expect_err("divergent input fingerprint must fail");
        assert!(err.contains("ne correspond plus"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn executes_readonly_script_natively_and_reports_scheduler_status() {
        let (dir, engine) = temp_engine();
        let sched = engine
            .dispatch(&json!({"id": "hub.s", "command": "scheduler.status"}))
            .unwrap()
            .unwrap();
        assert!(sched["limits"]["cpuThreads"].as_u64().unwrap() >= 1);

        let started = engine
            .dispatch(&json!({
                "id": "t5",
                "command": "run",
                "script_id": "runtime.node-version",
                "project_id": "test-proj",
                "inputs": {}
            }))
            .unwrap()
            .unwrap();
        let run_id = started["runId"].as_str().unwrap().to_owned();

        let mut final_status = String::new();
        for _ in 0..80 {
            let st = engine
                .dispatch(&json!({
                    "id": "t6",
                    "command": "status",
                    "project_id": "test-proj",
                    "run_id": run_id
                }))
                .unwrap()
                .unwrap();
            final_status = st["status"].as_str().unwrap_or("").to_owned();
            if !matches!(final_status.as_str(), "queued" | "running") {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(final_status, "completed");

        let runs = engine
            .dispatch(&json!({"id": "t7", "command": "runs", "project_id": "test-proj"}))
            .unwrap()
            .unwrap();
        assert_eq!(runs.as_array().unwrap().len(), 1);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn catalog_active_only_filters_legacy_scripts() {
        let (dir, engine) = temp_engine();
        let all = engine
            .dispatch(&json!({"id": "c1", "command": "catalog"}))
            .unwrap()
            .unwrap();
        let active = engine
            .dispatch(&json!({"id": "c2", "command": "catalog", "active_only": true}))
            .unwrap()
            .unwrap();
        let all_scripts = all["scripts"].as_array().unwrap();
        let active_scripts = active["scripts"].as_array().unwrap();
        assert!(all_scripts.len() > active_scripts.len());
        assert!(all_scripts.iter().any(|s| s["legacy"] == true));
        assert!(active_scripts.iter().all(|s| s["legacy"] != true));
        let _ = fs::remove_dir_all(dir);
    }
}
