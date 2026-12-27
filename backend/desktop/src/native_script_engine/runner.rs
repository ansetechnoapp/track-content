//! Exécuteur natif de runs agents (`agent-script-runner.mjs` porté en Rust).
//! Persiste les runs atomiquement au format JSON v1 partagé avec l'historique Node.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use uuid::Uuid;

use super::catalog::{
    ResolvedResources, ScriptDefinition, build_command_plan, find_script, resolve_command,
    resolve_script_resources, resolve_workflow_step_inputs,
};
use super::scheduler::{NativeResourceScheduler, now_iso8601, process_is_running};

const MAX_RUN_LOGS: usize = 500;
const MAX_LINE_CHARS: usize = 4_000;
const MAX_STRUCTURED_LINE_CHARS: usize = 16_384;
const MAX_OUTPUT_BYTES: usize = 200_000;
const MAX_ERROR_BYTES: usize = 50_000;

const STRUCTURED_STDOUT_SCRIPT_IDS: &[&str] = &[
    "audacity.run-files",
    "audio.tts-preflight",
    "audio.tts-generate",
    "audio.voice-narration-duo",
];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RunLogEntry {
    pub timestamp: String,
    pub stream: String,
    pub message: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunStep {
    pub step_id: String,
    pub label: String,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentRunRecord {
    pub run_id: String,
    pub process_id: u32,
    pub project_id: String,
    pub script_id: String,
    pub script_type: String,
    pub status: String,
    pub dry_run: bool,
    pub inputs: BTreeMap<String, String>,
    #[serde(default)]
    pub human_approval: Option<Value>,
    pub resources: ResolvedResources,
    pub command_preview: Vec<String>,
    #[serde(default)]
    pub steps: Vec<RunStep>,
    #[serde(default)]
    pub logs: Vec<RunLogEntry>,
    #[serde(default)]
    pub logs_truncated: bool,
    #[serde(default)]
    pub dropped_log_lines: u64,
    #[serde(default)]
    pub dropped_log_characters: u64,
    pub created_at: String,
    pub updated_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

pub fn safe_id(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 150 {
        return Err("Identifiant de script invalide.".to_owned());
    }
    let mut chars = trimmed.chars();
    let Some(first) = chars.next() else {
        return Err("Identifiant de script invalide.".to_owned());
    };
    if !first.is_ascii_alphanumeric()
        || !chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        return Err("Identifiant de script invalide.".to_owned());
    }
    Ok(trimmed.to_owned())
}

fn owner_folder(owner: &str) -> String {
    format!("{:x}", Sha256::digest(owner.as_bytes()))
}

fn run_file(runs_dir: &Path, owner: &str, project_id: &str, run_id: &str) -> PathBuf {
    runs_dir
        .join(owner_folder(owner))
        .join(project_id)
        .join(format!("{run_id}.json"))
}

fn cancel_file(runs_dir: &Path, owner: &str, project_id: &str, run_id: &str) -> PathBuf {
    runs_dir
        .join(owner_folder(owner))
        .join(project_id)
        .join(format!("{run_id}.json.cancel"))
}

pub fn persist_run(runs_dir: &Path, owner: &str, run: &AgentRunRecord) -> Result<(), String> {
    let target = run_file(runs_dir, owner, &run.project_id, &run.run_id);
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("Création du dossier de runs impossible : {err}"))?;
    }
    let pending = target.with_extension(format!("json.{}.pending", Uuid::new_v4()));
    let bytes = serde_json::to_vec_pretty(run)
        .map_err(|err| format!("Sérialisation du run impossible : {err}"))?;
    fs::write(&pending, bytes)
        .map_err(|err| format!("Écriture temporaire du run impossible : {err}"))?;
    let mut last_err = None;
    for attempt in 0..6 {
        match fs::rename(&pending, &target) {
            Ok(()) => return Ok(()),
            Err(err) => {
                last_err = Some(err);
                thread::sleep(Duration::from_millis(25 * (1 << attempt)));
            }
        }
    }
    let _ = fs::remove_file(&pending);
    Err(format!(
        "Remplacement atomique du run impossible : {}",
        last_err.map_or_else(|| "erreur inconnue".to_owned(), |e| e.to_string())
    ))
}

fn truncate_chars(text: &str, max_chars: usize) -> (String, u64) {
    let total = text.chars().count();
    if total <= max_chars {
        return (text.to_owned(), 0);
    }
    let kept: String = text.chars().take(max_chars).collect();
    (kept, (total - max_chars) as u64)
}

pub fn append_log(run: &mut AgentRunRecord, stream: &str, message: &str) {
    if message.is_empty() {
        return;
    }
    let max_chars = if stream == "stdout"
        && STRUCTURED_STDOUT_SCRIPT_IDS.contains(&run.script_id.as_str())
    {
        MAX_STRUCTURED_LINE_CHARS
    } else {
        MAX_LINE_CHARS
    };
    let now = now_iso8601();
    let trimmed = message.strip_suffix('\n').unwrap_or(message);
    for line in trimmed.split('\n') {
        let clean = line.strip_suffix('\r').unwrap_or(line);
        let (stored, dropped) = truncate_chars(clean, max_chars);
        run.dropped_log_characters += dropped;
        run.logs.push(RunLogEntry {
            timestamp: now.clone(),
            stream: stream.to_owned(),
            message: stored,
        });
    }
    if run.logs.len() > MAX_RUN_LOGS {
        let extra = run.logs.len() - MAX_RUN_LOGS;
        run.logs.drain(0..extra);
        run.dropped_log_lines += extra as u64;
    }
    if run.dropped_log_lines > 0 || run.dropped_log_characters > 0 {
        run.logs_truncated = true;
    }
    run.updated_at = now;
}

fn execution_timeout(script: &ScriptDefinition) -> Duration {
    let is_heavy = script.risk == "render"
        && script
            .resources
            .as_ref()
            .is_some_and(|r| r.locks.iter().any(|l| l == "heavy-render"));
    let max_secs = if is_heavy { 90 * 60 } else { 30 * 60 };
    let secs = script.timeout_seconds.unwrap_or(600).clamp(600, max_secs);
    Duration::from_secs(secs)
}

fn kill_process_tree(pid: u32) {
    #[cfg(windows)]
    {
        let _ = crate::system_command::background_command("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
    }
}

fn drain_bounded<R: Read + Send + 'static>(mut reader: R, max_bytes: usize) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let mut buf = Vec::new();
        let mut chunk = [0u8; 8192];
        while let Ok(n) = reader.read(&mut chunk) {
            if n == 0 {
                break;
            }
            buf.extend_from_slice(&chunk[..n]);
            if buf.len() > max_bytes {
                let drop_len = buf.len() - max_bytes;
                buf.drain(0..drop_len);
            }
        }
        String::from_utf8_lossy(&buf).into_owned()
    })
}

pub struct RunnerContext {
    pub root: PathBuf,
    pub runs_dir: PathBuf,
    pub data_dir: PathBuf,
    pub desktop_exe: PathBuf,
    pub node_exe: PathBuf,
    pub scheduler: Arc<NativeResourceScheduler>,
    pub catalog: Arc<Vec<ScriptDefinition>>,
    pub active_cancels: Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>,
}

impl RunnerContext {
    pub fn hydrate_and_recover(runs_dir: &Path, mut run: AgentRunRecord) -> AgentRunRecord {
        if matches!(run.status.as_str(), "queued" | "running")
            && run.process_id != std::process::id()
            && !process_is_running(run.process_id)
        {
            let now = now_iso8601();
            let msg = "Le service local s’est arrêté avant la fin de cette exécution. Relance le script après vérification.";
            run.status = "failed".to_owned();
            run.error = Some(msg.to_owned());
            run.completed_at = Some(now.clone());
            run.updated_at = now;
            append_log(&mut run, "system", msg);
            let _ = runs_dir;
        }
        run
    }

    pub fn get_run(&self, owner: &str, project_id: &str, run_id: &str) -> Result<Option<AgentRunRecord>, String> {
        let pid = safe_id(project_id)?;
        let rid = safe_id(run_id)?;
        let path = run_file(&self.runs_dir, owner, &pid, &rid);
        let Ok(raw) = fs::read_to_string(&path) else {
            return Ok(None);
        };
        let run: AgentRunRecord = serde_json::from_str(&raw)
            .map_err(|err| format!("Journal de run illisible : {err}"))?;
        Ok(Some(Self::hydrate_and_recover(&self.runs_dir, run)))
    }

    pub fn list_runs(&self, owner: &str, project_id: &str, limit: usize) -> Result<Vec<AgentRunRecord>, String> {
        let pid = safe_id(project_id)?;
        let dir = self.runs_dir.join(owner_folder(owner)).join(pid);
        let Ok(entries) = fs::read_dir(&dir) else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() || path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            if let Ok(raw) = fs::read_to_string(&path)
                && let Ok(run) = serde_json::from_str::<AgentRunRecord>(&raw)
            {
                out.push(Self::hydrate_and_recover(&self.runs_dir, run));
            }
        }
        out.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        if limit > 0 {
            out.truncate(limit);
        }
        Ok(out)
    }

    pub fn list_all_runs(&self, owner: &str, limit: usize) -> Result<Vec<AgentRunRecord>, String> {
        let owner_dir = self.runs_dir.join(owner_folder(owner));
        let Ok(projects) = fs::read_dir(&owner_dir) else {
            return Ok(Vec::new());
        };
        let bounded = limit.clamp(1, 500);
        let mut collected = Vec::new();
        for entry in projects.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if let Ok(pid) = safe_id(&name)
                && let Ok(mut runs) = self.list_runs(owner, &pid, 0)
            {
                collected.append(&mut runs);
            }
        }
        collected.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        collected.truncate(bounded);
        Ok(collected)
    }

    pub fn cancel_run(&self, owner: &str, project_id: &str, run_id: &str) -> Result<AgentRunRecord, String> {
        let pid = safe_id(project_id)?;
        let rid = safe_id(run_id)?;
        if let Some(flag) = self
            .active_cancels
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&rid)
            .cloned()
        {
            flag.store(true, Ordering::Relaxed);
        }
        let marker = cancel_file(&self.runs_dir, owner, &pid, &rid);
        if let Some(parent) = marker.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(&marker, now_iso8601());
        self.get_run(owner, &pid, &rid)?
            .ok_or_else(|| "Exécution de script introuvable.".to_owned())
    }

    pub fn start_run(
        self: &Arc<Self>,
        owner: String,
        project_id: String,
        script: ScriptDefinition,
        inputs: BTreeMap<String, String>,
        dry_run: bool,
        human_approval: Option<Value>,
    ) -> Result<AgentRunRecord, String> {
        let normalized_project = safe_id(&project_id)?;
        let plan = build_command_plan(&self.catalog, &script, &inputs, &self.root, &self.node_exe)?;
        let previews: Vec<String> = plan
            .into_iter()
            .map(|entry| {
                if let Some(tpl) = entry.template {
                    tpl
                } else {
                    let mut arr = vec![entry.executable.unwrap_or_default()];
                    arr.extend(entry.args.unwrap_or_default());
                    serde_json::to_string(&arr).unwrap_or_default()
                }
            })
            .collect();

        let now = now_iso8601();
        let run_id = format!("agent-run-{}", Uuid::new_v4());
        let steps = script
            .steps
            .iter()
            .enumerate()
            .map(|(idx, s)| RunStep {
                step_id: s.step_id_or_fallback(idx),
                label: s.display_label().to_owned(),
                status: "queued".to_owned(),
                started_at: None,
                completed_at: None,
                exit_code: None,
                error: None,
            })
            .collect();
        let record = AgentRunRecord {
            run_id: run_id.clone(),
            process_id: std::process::id(),
            project_id: normalized_project,
            script_id: script.id.clone(),
            script_type: script.script_type.clone(),
            status: "queued".to_owned(),
            dry_run,
            inputs,
            human_approval,
            resources: resolve_script_resources(&script, &project_id),
            command_preview: previews,
            steps,
            logs: Vec::new(),
            logs_truncated: false,
            dropped_log_lines: 0,
            dropped_log_characters: 0,
            created_at: now.clone(),
            updated_at: now,
            started_at: None,
            completed_at: None,
            error: None,
        };
        persist_run(&self.runs_dir, &owner, &record)?;

        let cancel_flag = Arc::new(AtomicBool::new(false));
        self.active_cancels
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(run_id.clone(), Arc::clone(&cancel_flag));

        let ctx = Arc::clone(self);
        let initial = record.clone();
        thread::Builder::new()
            .name(format!("native-script-{}", &run_id[..run_id.len().min(18)]))
            .spawn(move || {
                ctx.execute_run(initial, owner, script, cancel_flag);
            })
            .map_err(|err| format!("Impossible de démarrer le thread d’exécution : {err}"))?;

        Ok(record)
    }

    fn execute_run(
        &self,
        mut run: AgentRunRecord,
        owner: String,
        script: ScriptDefinition,
        cancel: Arc<AtomicBool>,
    ) {
        run.status = "running".to_owned();
        run.started_at = Some(now_iso8601());
        let _ = persist_run(&self.runs_dir, &owner, &run);

        let result = if run.dry_run {
            append_log(&mut run, "system", "Simulation dry-run : aucune commande exécutée.");
            Ok(())
        } else {
            let root_inputs = run.inputs.clone();
            self.execute_definition(&script, &mut run, &owner, &cancel, &root_inputs, None)
        };

        let finished = now_iso8601();
        match result {
            Ok(()) => {
                run.status = "completed".to_owned();
            }
            Err(err) => {
                if cancel.load(Ordering::Relaxed) {
                    run.status = "cancelled".to_owned();
                } else {
                    run.status = "failed".to_owned();
                }
                run.error = Some(err.clone());
                append_log(&mut run, "system", &err);
            }
        }
        run.completed_at = Some(finished.clone());
        run.updated_at = finished;
        let _ = persist_run(&self.runs_dir, &owner, &run);
        self.active_cancels
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&run.run_id);
        let _ = fs::remove_file(cancel_file(&self.runs_dir, &owner, &run.project_id, &run.run_id));
    }

    fn execute_definition(
        &self,
        script: &ScriptDefinition,
        run: &mut AgentRunRecord,
        owner: &str,
        cancel: &AtomicBool,
        inputs: &BTreeMap<String, String>,
        step_index: Option<usize>,
    ) -> Result<(), String> {
        if cancel.load(Ordering::Relaxed) {
            return Err("Exécution annulée.".to_owned());
        }
        if let Some(ref disabled) = script.execution_disabled_reason {
            return Err(disabled.clone());
        }
        if script.script_type == "template" {
            return Err("Un template est un plan consultatif. Utilise « plan »; il ne peut pas exécuter ses étapes automatiquement.".to_owned());
        }
        if script.script_type == "workflow" {
            for idx in 0..script.steps.len() {
                let step = script.steps[idx].clone();
                let (script_id, step_label, _) = step.as_executable().ok_or_else(|| {
                    format!(
                        "Le workflow {} contient une étape non exécutable : « {} ».",
                        script.id,
                        step.display_label()
                    )
                })?;
                let child = find_script(&self.catalog, script_id)
                    .ok_or_else(|| format!("Étape inconnue : {script_id}."))?
                    .clone();
                let child_inputs = resolve_workflow_step_inputs(&step, &child, inputs)?;
                if let Some(st) = run.steps.get_mut(idx) {
                    st.status = "running".to_owned();
                    st.started_at = Some(now_iso8601());
                }
                append_log(run, "system", &format!("Étape : {step_label}"));
                let _ = persist_run(&self.runs_dir, owner, run);
                match self.execute_definition(&child, run, owner, cancel, &child_inputs, Some(idx)) {
                    Ok(()) => {
                        if let Some(st) = run.steps.get_mut(idx) {
                            st.status = "completed".to_owned();
                            st.completed_at = Some(now_iso8601());
                        }
                    }
                    Err(err) => {
                        if let Some(st) = run.steps.get_mut(idx) {
                            st.status = if cancel.load(Ordering::Relaxed) {
                                "skipped".to_owned()
                            } else {
                                "failed".to_owned()
                            };
                            st.completed_at = Some(now_iso8601());
                            st.error = Some(err.clone());
                        }
                        return Err(err);
                    }
                }
                let _ = persist_run(&self.runs_dir, owner, run);
            }
            return Ok(());
        }

        let resolved = resolve_command(script, inputs, &self.root, &self.node_exe)?
            .ok_or_else(|| format!("Le script {} ne possède pas de commande exécutable.", script.id))?;
        append_log(
            run,
            "system",
            &format!("Commande autorisée : {} {}", resolved.executable, resolved.args.join(" ")),
        );
        let _ = persist_run(&self.runs_dir, owner, run);

        let resources = resolve_script_resources(script, &run.project_id);
        let lease = self.scheduler.acquire_lease(
            &resources,
            None,
            cancel,
            |acquired| {
                if acquired {
                    run.status = "running".to_owned();
                    append_log(
                        run,
                        "system",
                        &format!(
                            "Ressources réservées · {} Mio RAM · {} threads.",
                            resources.memory_mi_b, resources.cpu_threads
                        ),
                    );
                } else {
                    run.status = "queued".to_owned();
                    append_log(
                        run,
                        "system",
                        &format!(
                            "En attente du budget partagé · {} Mio RAM · {} threads · {}.",
                            resources.memory_mi_b,
                            resources.cpu_threads,
                            if resources.locks.is_empty() {
                                "aucun verrou exclusif".to_owned()
                            } else {
                                resources.locks.join(", ")
                            }
                        ),
                    );
                }
                let _ = persist_run(&self.runs_dir, owner, run);
            },
        )?;

        let mut command = crate::system_command::background_command(&resolved.executable);
        command
            .args(&resolved.args)
            .current_dir(&resolved.cwd)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .env("TRACK_AGENT_SCRIPT_RUNS_DIR", &self.runs_dir)
            .env("TRACK_CONTENT_DESKTOP_DATA_DIR", &self.data_dir)
            .env("TRACK_CONTENT_DESKTOP_EXECUTABLE", &self.desktop_exe)
            .env("TRACK_AGENT_SCRIPT_RUN_ID", &run.run_id)
            .env("TRACK_AGENT_SCRIPT_PROJECT_ID", &run.project_id)
            .env("TRACK_AGENT_SCRIPT_ID", &run.script_id);

        let runtime = crate::runtime_paths::resolve_runtime_dir(&self.root)
            .unwrap_or_else(|| self.root.join("runtime"));
        let resources_dir = {
            let packaged = self.root.join("resources");
            if packaged.is_dir() {
                packaged
            } else {
                crate::runtime_paths::desktop_path(&self.root, "resources")
            }
        };
        command
            .env("TRACK_CONTENT_DESKTOP_RUNTIME_DIR", &runtime)
            .env("TRACK_CONTENT_DESKTOP_RESOURCES_DIR", &resources_dir);
        if runtime.join("node.exe").is_file() {
            if let Ok(path_env) = crate::script_bridge::runtime_search_path(&self.root, std::env::var_os("PATH")) {
                command.env("PATH", path_env);
            }
            crate::script_bridge::apply_bundled_ffmpeg_environment(&mut command, &self.root);
        }

        if script.desktop_approval_only == Some(true)
            && let Some(ref approval) = run.human_approval
            && approval.get("approvedBy").and_then(Value::as_str) == Some("desktop-user")
            && let Some(approval_id) = approval.get("approvalId").and_then(Value::as_str)
            && approval.get("scriptId").and_then(Value::as_str) == Some(script.id.as_str())
            && approval.get("projectId").and_then(Value::as_str) == Some(run.project_id.as_str())
        {
            command
                .env("TRACK_AGENT_DESKTOP_APPROVAL_ID", approval_id)
                .env("TRACK_AGENT_DESKTOP_APPROVED_SCRIPT_ID", &script.id)
                .env("TRACK_AGENT_DESKTOP_APPROVED_PROJECT_ID", &run.project_id);
        }
        let child_cancel = cancel_file(&self.runs_dir, owner, &run.project_id, &run.run_id)
            .with_extension("cancel.child");
        if script.graceful_cancellation == Some(true) {
            command.env("TRACK_AGENT_CANCEL_FILE", &child_cancel);
        }
        for (k, v) in lease.child_env() {
            command.env(k, v);
        }

        let mut child: Child = command
            .spawn()
            .map_err(|err| format!("Impossible de lancer {} : {err}", resolved.executable))?;
        let pid = child.id();
        let stdout_handle = child.stdout.take().map(|s| drain_bounded(s, MAX_OUTPUT_BYTES));
        let stderr_handle = child.stderr.take().map(|s| drain_bounded(s, MAX_ERROR_BYTES));

        let timeout = execution_timeout(script);
        let started = Instant::now();
        let marker = cancel_file(&self.runs_dir, owner, &run.project_id, &run.run_id);
        let exit_status = loop {
            if let Ok(Some(status)) = child.try_wait() {
                break Ok(status);
            }
            if cancel.load(Ordering::Relaxed) || marker.is_file() {
                cancel.store(true, Ordering::Relaxed);
                if script.graceful_cancellation == Some(true) {
                    let _ = fs::write(&child_cancel, now_iso8601());
                }
                kill_process_tree(pid);
                let _ = child.wait();
                break Err("Exécution annulée.".to_owned());
            }
            if started.elapsed() >= timeout {
                kill_process_tree(pid);
                let _ = child.wait();
                break Err(format!("Délai dépassé ({} s).", timeout.as_secs()));
            }
            thread::sleep(Duration::from_millis(25));
        };
        let _ = fs::remove_file(&child_cancel);

        let stdout_text = stdout_handle
            .and_then(|h| h.join().ok())
            .unwrap_or_default();
        let stderr_text = stderr_handle
            .and_then(|h| h.join().ok())
            .unwrap_or_default();
        append_log(run, "stdout", &stdout_text);
        append_log(run, "stderr", &stderr_text);

        let status = exit_status?;
        let code = status.code().unwrap_or(-1);
        if let Some(idx) = step_index
            && let Some(st) = run.steps.get_mut(idx)
        {
            st.exit_code = Some(code);
        }
        if !status.success() {
            let tail = [stderr_text.trim(), stdout_text.trim()]
                .into_iter()
                .filter(|s| !s.is_empty())
                .map(|s| s.chars().rev().take(2000).collect::<String>().chars().rev().collect::<String>())
                .collect::<Vec<_>>()
                .join(" · ");
            return Err(format!(
                "{} a échoué avec le code {code}.{}",
                script.name,
                if tail.is_empty() {
                    String::new()
                } else {
                    format!(" Sortie : {tail}")
                }
            ));
        }
        Ok(())
    }
}
