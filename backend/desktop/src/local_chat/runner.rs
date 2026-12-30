//! Adaptateur d'exécution non-interactive, streaming coalescé (35 ms),
//! extraction Context Window / Quotas, préambule de routage 9 Tops / `agent resolve` / `software_gap`
//! et relais de secours sûr (Lots Q1/Q2 + Lot B).

use super::guard::{ENV_ACCESS_MODE, ENV_AGENT_LABEL, ENV_OWNER_ID};
use super::process_group::ChatProcessGroup;
use super::providers::{
    PROVIDER_ANTIGRAVITY, PROVIDER_CLAUDE, PROVIDER_CODEX, build_binary_command,
    resolve_antigravity_binary, resolve_claude_binary, resolve_codex_binary,
};
use super::store::{ChatMessageRecord, LocalChatStore, now_ms};
use super::usage::{
    QuotaErrorClassification, StreamUsageDelta, classify_quota_error, compute_active_context,
    parse_usage_from_stream_value, suggest_fallback_target,
};
use crate::active_planner::store::ActivePlannerStore;
use crate::editing_studio::ai_video_pool::quota::quick_pool_status;
use crate::events::{EventHub, PushEvent};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::thread;
use std::time::{Duration, Instant};

const MAX_STDOUT_LINE_BYTES: usize = 256 * 1024;
const STREAM_COALESCE_MS: u64 = 35;
const MAX_HANDOFF_CHARS: usize = 4_200;

struct TempFileGuard(Option<PathBuf>);

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        if let Some(path) = self.0.take() {
            let _ = std::fs::remove_file(path);
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatSendRequest {
    pub project_id: String,
    pub thread_id: Option<String>,
    pub prompt: String,
    pub provider_id: String,
    pub model_id: String,
    #[serde(default = "default_effort")]
    pub effort: String,
    #[serde(default = "default_mode")]
    pub mode: String,
    #[serde(default)]
    pub entities: Vec<Value>,
    #[serde(default)]
    pub studio_context: Option<Value>,
}

fn default_effort() -> String {
    "medium".to_owned()
}

fn default_mode() -> String {
    "conseil".to_owned()
}

struct ActiveRun {
    group: ChatProcessGroup,
    cancelled: Arc<AtomicBool>,
}

#[derive(Default)]
pub struct ChatManager {
    active_runs: Mutex<HashMap<String, Arc<ActiveRun>>>,
}

impl Drop for ChatManager {
    fn drop(&mut self) {
        self.cancel_all();
    }
}

impl ChatManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_thread_running(&self, thread_id: &str) -> bool {
        self.active_runs
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .contains_key(thread_id)
    }

    pub fn cancel_thread(&self, thread_id: &str) -> bool {
        let run = self
            .active_runs
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(thread_id)
            .cloned();
        if let Some(active) = run {
            active.cancelled.store(true, Ordering::Release);
            active.group.terminate();
            true
        } else {
            false
        }
    }

    pub fn cancel_all(&self) {
        let runs: Vec<Arc<ActiveRun>> = self
            .active_runs
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .values()
            .cloned()
            .collect();
        for run in runs {
            run.cancelled.store(true, Ordering::Release);
            run.group.terminate();
        }
    }

    /// Lance un tour de conversation asynchrone et retourne immédiatement les IDs persistés.
    pub fn start_turn(
        self: &Arc<Self>,
        req: ChatSendRequest,
        hub: Option<Arc<EventHub>>,
    ) -> Result<Value, String> {
        let prompt_clean = req.prompt.trim();
        if prompt_clean.is_empty() {
            return Err("Le message ne peut pas être vide.".to_owned());
        }
        let provider_id = normalize_provider_id(&req.provider_id)?;
        let mode = normalize_mode(&req.mode);
        let effort = normalize_effort(&req.effort);
        let model_id = req.model_id.trim();
        if model_id.is_empty() {
            return Err("Un modèle doit être sélectionné.".to_owned());
        }

        let mut store = LocalChatStore::open()?;
        let thread = match req.thread_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(tid) => store
                .get_thread_summary(tid)?
                .ok_or_else(|| format!("Fil de discussion introuvable : {tid}"))?,
            None => store.create_thread(
                &req.project_id,
                Some(prompt_clean),
                provider_id,
                model_id,
                effort,
                mode,
            )?,
        };

        if self.is_thread_running(&thread.thread_id) {
            return Err("THREAD_BUSY: une réponse est déjà en cours sur ce fil.".to_owned());
        }

        let prior_messages = store
            .get_thread_detail(&thread.thread_id)?
            .map(|d| d.messages)
            .unwrap_or_default();

        let user_msg = store.insert_message(
            &thread.thread_id,
            "user",
            prompt_clean,
            provider_id,
            model_id,
            effort,
            mode,
            &req.entities,
            "complete",
        )?;
        let assistant_msg = store.insert_message(
            &thread.thread_id,
            "assistant",
            "",
            provider_id,
            model_id,
            effort,
            mode,
            &[],
            "streaming",
        )?;
        let _ = store.save_draft(&thread.thread_id, "", &[]);
        store.update_thread_selection(
            &thread.thread_id,
            provider_id,
            model_id,
            effort,
            mode,
            "running",
            Some(prompt_clean),
        )?;

        let same_provider = thread.provider_session_provider.as_deref() == Some(provider_id);
        let resume_session_id = if same_provider {
            thread.provider_session_id.clone()
        } else {
            None
        };
        let needs_handoff = !prior_messages.is_empty() && resume_session_id.is_none();

        let runtime_brief = build_readonly_runtime_brief(&req.project_id);
        let full_prompt = compose_turn_prompt_with_brief(
            prompt_clean,
            mode,
            &req.project_id,
            req.studio_context.as_ref(),
            runtime_brief.as_deref(),
            &req.entities,
            if needs_handoff { &prior_messages } else { &[] },
        );
        let fallback_prompt = compose_turn_prompt_with_brief(
            prompt_clean,
            mode,
            &req.project_id,
            req.studio_context.as_ref(),
            runtime_brief.as_deref(),
            &req.entities,
            &prior_messages,
        );

        let group = ChatProcessGroup::create()?;
        let cancelled = Arc::new(AtomicBool::new(false));
        let active_run = Arc::new(ActiveRun {
            group,
            cancelled: Arc::clone(&cancelled),
        });
        self.active_runs
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(thread.thread_id.clone(), Arc::clone(&active_run));

        let manager = Arc::clone(self);
        let thread_id = thread.thread_id.clone();
        let assistant_id = assistant_msg.message_id.clone();
        let provider_owned = provider_id.to_owned();
        let model_owned = model_id.to_owned();
        let effort_owned = effort.to_owned();
        let mode_owned = mode.to_owned();

        let spawn_result = thread::Builder::new()
            .name(format!("tc-chat-{}", &thread_id[..thread_id.len().min(10)]))
            .spawn(move || {
                run_worker_turn(WorkerTurnContext {
                    manager,
                    active_run,
                    hub,
                    thread_id,
                    assistant_id,
                    provider_id: provider_owned,
                    model_id: model_owned,
                    effort: effort_owned,
                    mode: mode_owned,
                    resume_session_id,
                    full_prompt,
                    fallback_prompt,
                });
            });
        if let Err(e) = spawn_result {
            self.active_runs
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .remove(&thread.thread_id);
            if let Ok(mut cleanup_store) = LocalChatStore::open() {
                let err_msg = format!("Impossible de lancer le thread Chat : {e}");
                let _ = cleanup_store.finalize_message(
                    &assistant_msg.message_id,
                    "",
                    &[],
                    "error",
                    Some(&err_msg),
                );
                let _ = cleanup_store.update_thread_status_and_session(
                    &thread.thread_id,
                    "error",
                    None,
                    None,
                );
            }
            return Err(format!("Impossible de lancer le thread Chat : {e}"));
        }

        Ok(json!({
            "ok": true,
            "threadId": thread.thread_id,
            "userMessage": user_msg,
            "assistantMessage": assistant_msg,
        }))
    }
}

struct WorkerTurnContext {
    manager: Arc<ChatManager>,
    active_run: Arc<ActiveRun>,
    hub: Option<Arc<EventHub>>,
    thread_id: String,
    assistant_id: String,
    provider_id: String,
    model_id: String,
    effort: String,
    mode: String,
    resume_session_id: Option<String>,
    full_prompt: String,
    fallback_prompt: String,
}

struct TurnSuccess {
    final_text: String,
    tools: Vec<Value>,
    captured_session: Option<String>,
    usage: Option<StreamUsageDelta>,
}

struct TurnFailure {
    partial_text: String,
    tools: Vec<Value>,
    err_msg: String,
    usage: Option<StreamUsageDelta>,
    quota_error: Option<QuotaErrorClassification>,
}

pub fn normalize_provider_id(raw: &str) -> Result<&'static str, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "claude_code" | "claude" => Ok(PROVIDER_CLAUDE),
        "codex_cli" | "codex" => Ok(PROVIDER_CODEX),
        "antigravity_cli" | "antigravity" | "agy" => Ok(PROVIDER_ANTIGRAVITY),
        other => Err(format!(
            "Fournisseur inconnu : {other} (attendu claude_code | codex_cli | antigravity_cli)."
        )),
    }
}

pub fn normalize_mode(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "studio" | "action" | "edit" => "studio",
        _ => "conseil",
    }
}

pub fn normalize_effort(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "low" | "rapide" => "low",
        "high" | "eleve" | "élevé" => "high",
        "xhigh" | "max" => "xhigh",
        _ => "medium",
    }
}

/// Construit en lecture seule pure Rust (`< 2 ms`, 0 sous-processus) un condensé d'état projet
/// et ressources 0 € utilisable en mode `Conseil` (même sans `Bash`) comme en mode `Studio`.
fn build_readonly_runtime_brief(project_id: &str) -> Option<String> {
    let mut lines = Vec::new();
    let pid = project_id.trim();
    if !pid.is_empty()
        && let Ok(store) = ActivePlannerStore::open()
        && let Ok(Some(step)) = store.current_step(pid)
    {
        lines.push(format!(
            "- Étape active : {} (phase={} · {})",
            step.step_key,
            step.phase,
            step.title.chars().take(80).collect::<String>()
        ));
    }
    if let Ok(pool) = quick_pool_status() {
        let pick = |id: &str| {
            pool.providers
                .iter()
                .find(|p| p.id == id)
                .map(|p| format!("{}/{}", p.remaining, p.limit))
                .unwrap_or_else(|| "?".to_owned())
        };
        let peak = if pool.flow_peak_pause_active { "oui (15h-18h WAT)" } else { "non" };
        lines.push(format!(
            "- Pool Vidéo IA 0 € (<=20%, max 8 clips) : Flow {} · LoreMotion {} · TAAFT {} · Upsampler {} · Pause pointe: {}",
            pick("google_flow"),
            pick("loremotion"),
            pick("taaft"),
            pick("upsampler"),
            peak,
        ));
    }
    lines.push(
        "- 6 Routeurs skills (lisibles via Read) : .agents/skills/tc-domain-{pipeline-and-audit,live-scene-and-motion,timeline-editing,voice-and-audio,media-research,packaging-and-niche}/SKILL.md"
            .to_owned(),
    );
    Some(lines.join("\n"))
}

/// Formate proprement `studio_context` en lignes clé/valeur bornées (ne coupe jamais un JSON au milieu).
fn format_studio_context_clean(ctx: &Value) -> Option<String> {
    if ctx.is_null() {
        return None;
    }
    if let Some(obj) = ctx.as_object() {
        let mut lines = Vec::new();
        for (k, v) in obj {
            if v.is_null() {
                continue;
            }
            let val_str = match v {
                Value::String(s) => s.trim().chars().take(120).collect::<String>(),
                Value::Array(arr) if arr.is_empty() => continue,
                other => other.to_string().chars().take(140).collect::<String>(),
            };
            if !val_str.is_empty() {
                lines.push(format!("- {k}: {val_str}"));
            }
        }
        if !lines.is_empty() {
            return Some(lines.join("\n"));
        }
    }
    None
}

pub fn compose_turn_prompt(
    user_prompt: &str,
    mode: &str,
    project_id: &str,
    studio_context: Option<&Value>,
    entities: &[Value],
    handoff_history: &[ChatMessageRecord],
) -> String {
    compose_turn_prompt_with_brief(
        user_prompt,
        mode,
        project_id,
        studio_context,
        None,
        entities,
        handoff_history,
    )
}

fn compose_turn_prompt_with_brief(
    user_prompt: &str,
    mode: &str,
    project_id: &str,
    studio_context: Option<&Value>,
    runtime_brief: Option<&str>,
    entities: &[Value],
    handoff_history: &[ChatMessageRecord],
) -> String {
    let mut parts = Vec::new();
    let mode_rule = if mode == "studio" {
        "Mode Studio (action) : tu agis via les commandes CLI natives `track-content-desktop` en respectant les garde-fous humains. \
         Protocole obligatoire : (1) Avant toute action non évidente, lance `agent resolve --task \"<intention>\" --project-id <id>` (<= 4 Ko) au lieu de lire des docs longues ; \
         (2) Vérifie `active-planner next <id>` pour l'étape courante ; \
         (3) Utilise strictement les 9 Tops natifs 0 € (`video:scene-media`, `media-archive-search.mjs`, `openverse-image-search.mjs`, `web_research_py.py`, `capture-web-proof`, `frame-studio` Flux/Cloudinary/Poof/ImageKit, `cloud_stt`, `voice_studio`, `ai-video pool-status/plan-batch` <= 20 % / 8 clips, `vault`) — zéro script jetable, zéro navigateur externe, zéro délégation de recherche à l'humain ; \
         (4) Si une capacité moteur manque vraiment, logue un ticket `software_gap` dans Capability Lab et utilise le meilleur repli natif. \
         (5) Règle 90/10 : consacre 90 % du budget à exécuter avec les outils/skills actifs et 10 % max à proposer des améliorations durables via `benchmark skill-proposals create` ou `benchmark gaps create` — ne modifie jamais un skill global sans validation humaine. Cite timecodes (MM:SS.cc) et IDs de clips."
    } else {
        "Mode Conseil (lecture seule stricte) : analyse, conseille et réponds sans modifier aucun fichier ni la base SQLite. Cite les timecodes exacts (MM:SS.cc) et clips pertinents."
    };
    parts.push(format!("[Track Content Studio · projet={project_id}]\n{mode_rule}"));

    if let Some(ctx) = studio_context.and_then(format_studio_context_clean) {
        parts.push(format!("[Contexte Studio actif]\n{ctx}"));
    }

    if let Some(brief) = runtime_brief.filter(|s| !s.trim().is_empty()) {
        parts.push(format!("[État Projet & Ressources 0 €]\n{brief}"));
    }

    if !entities.is_empty() {
        let mut lines = vec!["[Éléments glissés/référencés par l'utilisateur]".to_owned()];
        for ent in entities.iter().take(12) {
            if let Ok(s) = serde_json::to_string(ent) {
                lines.push(format!("- {}", s.chars().take(900).collect::<String>()));
            }
        }
        parts.push(lines.join("\n"));
    }

    if !handoff_history.is_empty() {
        let mut summary = String::from("[Reprise de conversation après changement de modèle — derniers échanges]\n");
        let start = handoff_history.len().saturating_sub(8);
        for msg in &handoff_history[start..] {
            if msg.content.trim().is_empty() {
                continue;
            }
            let role = if msg.role == "user" { "Utilisateur" } else { "Assistant" };
            let snippet: String = msg.content.trim().chars().take(480).collect();
            let line = format!("- {role}: {snippet}\n");
            if summary.len() + line.len() > MAX_HANDOFF_CHARS {
                break;
            }
            summary.push_str(&line);
        }
        parts.push(summary);
    }

    parts.push(format!("[Demande utilisateur]\n{user_prompt}"));
    parts.join("\n\n")
}

pub fn build_provider_command(
    provider_id: &str,
    model_id: &str,
    effort: &str,
    mode: &str,
    resume_session_id: Option<&str>,
    cwd: &Path,
    prompt_for_agy_arg: Option<&str>,
) -> Result<(std::process::Command, bool), String> {
    match provider_id {
        PROVIDER_CLAUDE => {
            let bin = resolve_claude_binary().ok_or_else(|| {
                "Claude Code CLI introuvable (`claude.exe`). Vérifie l'installation ou lance `claude login`.".to_owned()
            })?;
            let mut args: Vec<String> = vec![
                "-p".to_owned(),
                "--output-format".to_owned(),
                "stream-json".to_owned(),
                "--include-partial-messages".to_owned(),
                "--verbose".to_owned(),
                "--permission-prompts".to_owned(),
                "none".to_owned(),
                "--model".to_owned(),
                model_id.to_owned(),
                "--effort".to_owned(),
                effort.to_owned(),
            ];
            if mode == "studio" {
                args.extend([
                    "--permission-mode".to_owned(),
                    "acceptEdits".to_owned(),
                    "--allowedTools".to_owned(),
                    "Read,Glob,Grep,Edit,Write,Bash".to_owned(),
                ]);
            } else {
                args.extend([
                    "--permission-mode".to_owned(),
                    "plan".to_owned(),
                    "--tools".to_owned(),
                    "Read,Glob,Grep".to_owned(),
                ]);
            }
            if let Some(sid) = resume_session_id.filter(|s| !s.trim().is_empty()) {
                args.extend(["--resume".to_owned(), sid.to_owned()]);
            }
            let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
            let mut cmd = build_binary_command(&bin, &arg_refs);
            cmd.current_dir(cwd);
            Ok((cmd, true))
        }
        PROVIDER_CODEX => {
            let bin = resolve_codex_binary().ok_or_else(|| {
                "Codex CLI introuvable. Installe Codex CLI et connecte ton abonnement (`codex login`).".to_owned()
            })?;
            let sandbox = if mode == "studio" { "workspace-write" } else { "read-only" };
            let effort_cfg = format!("model_reasoning_effort=\"{effort}\"");
            let sandbox_cfg = format!("sandbox_mode=\"{sandbox}\"");
            let mut args: Vec<String> = vec!["exec".to_owned()];
            if let Some(sid) = resume_session_id.filter(|s| !s.trim().is_empty()) {
                args.extend([
                    "resume".to_owned(),
                    sid.to_owned(),
                    "-".to_owned(),
                    "--json".to_owned(),
                    "-m".to_owned(),
                    model_id.to_owned(),
                    "-c".to_owned(),
                    effort_cfg,
                    "-c".to_owned(),
                    sandbox_cfg,
                    "-c".to_owned(),
                    "approval_policy=\"never\"".to_owned(),
                ]);
            } else {
                args.extend([
                    "--json".to_owned(),
                    "-C".to_owned(),
                    cwd.to_string_lossy().into_owned(),
                    "-m".to_owned(),
                    model_id.to_owned(),
                    "-c".to_owned(),
                    effort_cfg,
                    "-s".to_owned(),
                    sandbox.to_owned(),
                    "-c".to_owned(),
                    "approval_policy=\"never\"".to_owned(),
                    "-".to_owned(),
                ]);
            }
            let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
            let mut cmd = build_binary_command(&bin, &arg_refs);
            cmd.current_dir(cwd);
            Ok((cmd, true))
        }
        PROVIDER_ANTIGRAVITY => {
            let bin = resolve_antigravity_binary().ok_or_else(|| {
                "Antigravity CLI (`agy.exe`) introuvable sur ce poste.".to_owned()
            })?;
            let agy_mode = if mode == "studio" { "auto" } else { "plan" };
            let mut args: Vec<String> = vec![
                "-p".to_owned(),
                prompt_for_agy_arg.unwrap_or("").to_owned(),
                "--output-format".to_owned(),
                "stream-json".to_owned(),
                "--mode".to_owned(),
                agy_mode.to_owned(),
                "--sandbox".to_owned(),
                "--model".to_owned(),
                model_id.to_owned(),
                "--effort".to_owned(),
                effort.to_owned(),
            ];
            if let Some(cid) = resume_session_id.filter(|s| !s.trim().is_empty()) {
                args.extend(["--conversation".to_owned(), cid.to_owned()]);
            }
            let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
            let mut cmd = build_binary_command(&bin, &arg_refs);
            cmd.current_dir(cwd);
            Ok((cmd, false))
        }
        other => Err(format!("Fournisseur non supporté : {other}")),
    }
}

#[derive(Default, Debug, PartialEq)]
pub struct ParsedStreamLine {
    pub delta_text: Option<String>,
    pub replace_text: Option<String>,
    pub is_final_result: bool,
    pub session_id: Option<String>,
    pub tool_event: Option<Value>,
    pub error_message: Option<String>,
    pub usage: Option<StreamUsageDelta>,
    pub quota_error: Option<QuotaErrorClassification>,
}

/// Parse tolérant d'une ligne JSONL multi-harnais (`claude` / `codex` / `agy`).
pub fn parse_stream_json_line(provider_id: &str, raw_line: &str) -> ParsedStreamLine {
    let trimmed = raw_line.trim();
    if trimmed.is_empty() {
        return ParsedStreamLine::default();
    }
    let Ok(val) = serde_json::from_str::<Value>(trimmed) else {
        return ParsedStreamLine {
            delta_text: Some(format!("{trimmed}\n")),
            quota_error: classify_quota_error(trimmed, None),
            ..Default::default()
        };
    };

    let mut parsed = ParsedStreamLine::default();
    parsed.session_id = val
        .get("session_id")
        .or_else(|| val.get("sessionId"))
        .or_else(|| val.get("thread_id"))
        .or_else(|| val.get("conversation_id"))
        .or_else(|| val.get("conversationId"))
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned);
    parsed.usage = parse_usage_from_stream_value(provider_id, &val);

    let kind = val.get("type").and_then(Value::as_str).unwrap_or("");

    if kind == "error"
        || kind == "turn.failed"
        || val.get("is_error").and_then(Value::as_bool) == Some(true)
    {
        let err = val
            .pointer("/error/message")
            .or_else(|| val.get("message"))
            .or_else(|| val.get("result"))
            .and_then(Value::as_str)
            .unwrap_or("Erreur CLI")
            .to_owned();
        parsed.quota_error = classify_quota_error(&err, Some(&val));
        parsed.error_message = Some(err);
        return parsed;
    }

    if kind == "event_msg" || kind == "turn.completed" || kind == "thread.started" {
        return parsed;
    }

    if kind == "stream_event" {
        if let Some(delta) = val.pointer("/event/delta/text").and_then(Value::as_str) {
            parsed.delta_text = Some(delta.to_owned());
            return parsed;
        }
        if let Some(tool_name) = val
            .pointer("/event/content_block/name")
            .and_then(Value::as_str)
        {
            parsed.tool_event = Some(json!({
                "name": tool_name,
                "status": "running",
                "summary": format!("Outil {tool_name}"),
            }));
            return parsed;
        }
        return parsed;
    }

    if kind == "assistant"
        && let Some(content_arr) = val.pointer("/message/content").and_then(Value::as_array)
    {
        let mut text_acc = String::new();
        for block in content_arr {
            match block.get("type").and_then(Value::as_str).unwrap_or("") {
                "text" => {
                    if let Some(t) = block.get("text").and_then(Value::as_str) {
                        text_acc.push_str(t);
                    }
                }
                "tool_use" => {
                    let name = block.get("name").and_then(Value::as_str).unwrap_or("outil");
                    parsed.tool_event = Some(json!({
                        "name": name,
                        "status": "running",
                        "summary": format!("Exécution : {name}"),
                    }));
                }
                _ => {}
            }
        }
        if !text_acc.is_empty() {
            parsed.replace_text = Some(text_acc);
        }
        return parsed;
    }

    if kind == "result"
        && let Some(res_text) = val.get("result").and_then(Value::as_str)
        && !res_text.trim().is_empty()
    {
        parsed.replace_text = Some(res_text.to_owned());
        parsed.is_final_result = true;
        return parsed;
    }

    if provider_id == PROVIDER_CODEX || kind.starts_with("item.") {
        if let Some(delta) = val.get("delta").and_then(Value::as_str) {
            parsed.delta_text = Some(delta.to_owned());
            return parsed;
        }
        if let Some(item) = val.get("item") {
            let item_type = item.get("type").and_then(Value::as_str).unwrap_or("");
            if matches!(item_type, "agent_message" | "message")
                && let Some(txt) = item.get("text").and_then(Value::as_str)
            {
                parsed.replace_text = Some(txt.to_owned());
                return parsed;
            }
            if matches!(item_type, "command_execution" | "tool_call" | "mcp_tool_call") {
                let cmd = item
                    .get("command")
                    .or_else(|| item.get("name"))
                    .and_then(Value::as_str)
                    .unwrap_or("commande");
                let st = item.get("status").and_then(Value::as_str).unwrap_or("done");
                parsed.tool_event = Some(json!({
                    "name": item_type,
                    "status": st,
                    "summary": cmd.chars().take(120).collect::<String>(),
                }));
                return parsed;
            }
        }
        return parsed;
    }

    if let Some(delta) = val
        .get("delta")
        .or_else(|| val.get("text"))
        .or_else(|| val.pointer("/content/text"))
        .and_then(Value::as_str)
        && !delta.is_empty()
    {
        parsed.delta_text = Some(delta.to_owned());
    } else if let Some(tool_name) = val
        .get("tool")
        .or_else(|| val.get("toolName"))
        .and_then(Value::as_str)
    {
        parsed.tool_event = Some(json!({
            "name": tool_name,
            "status": val.get("status").and_then(Value::as_str).unwrap_or("running"),
            "summary": format!("Outil {tool_name}"),
        }));
    }
    parsed
}

fn read_bounded_line<R: BufRead>(reader: &mut R, max_bytes: usize) -> std::io::Result<Option<String>> {
    let mut buf = Vec::new();
    let mut overflowed = false;
    loop {
        let available = reader.fill_buf()?;
        if available.is_empty() {
            if buf.is_empty() {
                return Ok(None);
            }
            break;
        }
        if let Some(pos) = available.iter().position(|&b| b == b'\n') {
            if !overflowed {
                let take = pos.min(max_bytes.saturating_sub(buf.len()));
                buf.extend_from_slice(&available[..take]);
            }
            reader.consume(pos + 1);
            break;
        }
        let len = available.len();
        if !overflowed {
            let room = max_bytes.saturating_sub(buf.len());
            if len <= room {
                buf.extend_from_slice(available);
            } else {
                buf.extend_from_slice(&available[..room]);
                overflowed = true;
            }
        }
        reader.consume(len);
    }
    Ok(Some(String::from_utf8_lossy(&buf).into_owned()))
}

fn resolve_workspace_cwd() -> PathBuf {
    crate::project_root::discover_canonical_project_root()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."))
}

fn persist_usage_telemetry(
    store: &mut LocalChatStore,
    hub: Option<&Arc<EventHub>>,
    thread_id: &str,
    provider_id: &str,
    model_id: &str,
    usage: &StreamUsageDelta,
) {
    let (active_ctx, max_w, _cache_hit) = compute_active_context(provider_id, model_id, usage);
    let turn_total = active_ctx.saturating_add(usage.output_tokens);
    let _ = store.record_usage_event(provider_id, model_id, active_ctx, usage.output_tokens);
    if usage.primary_limit.is_some() || usage.secondary_limit.is_some() {
        let _ = store.save_quota_cache(
            provider_id,
            "default",
            "server",
            usage.primary_limit.as_ref(),
            usage.secondary_limit.as_ref(),
            None,
            Some("Télémétrie serveur en direct"),
        );
    }
    if active_ctx > 0
        && let Ok(snap) = store.record_thread_usage(
            thread_id,
            provider_id,
            model_id,
            active_ctx,
            max_w,
            usage.cache_read_tokens,
            turn_total,
        )
        && let Some(hub) = hub
    {
        hub.broadcast(&PushEvent::new(
            "chat.stream.usage",
            json!({
                "threadId": thread_id,
                "providerId": provider_id,
                "threadContext": snap,
                "primaryLimit": usage.primary_limit,
                "secondaryLimit": usage.secondary_limit,
            }),
        ));
    }
}

fn run_worker_turn(ctx: WorkerTurnContext) {
    let mut current_provider = ctx.provider_id.clone();
    let mut current_model = ctx.model_id.clone();
    let mut outcome = execute_provider_turn(
        &ctx.active_run,
        ctx.hub.as_ref(),
        &ctx.thread_id,
        &ctx.assistant_id,
        &current_provider,
        &current_model,
        &ctx.effort,
        &ctx.mode,
        ctx.resume_session_id.as_deref(),
        &ctx.full_prompt,
    );

    if let Err(ref fail) = outcome
        && !ctx.active_run.cancelled.load(Ordering::Acquire)
        && let Some(ref qerr) = fail.quota_error
        && let Ok(mut store) = LocalChatStore::open()
    {
        let cooldown_until = now_ms().saturating_add(qerr.cooldown_sec * 1_000);
        let _ = store.set_provider_cooldown(&current_provider, cooldown_until, Some(&fail.err_msg));
        let policy = store.get_fallback_policy().unwrap_or_default();
        let safe_auto =
            policy.mode == "auto" && (ctx.mode == "conseil" || fail.tools.is_empty());
        if safe_auto
            && let Some(target) = suggest_fallback_target(&store, &current_provider)
            && let (Some(next_pid), Some(next_mid)) = (
                target.get("providerId").and_then(Value::as_str),
                target.get("modelId").and_then(Value::as_str),
            )
        {
            if let Some(hub) = ctx.hub.as_ref() {
                hub.broadcast(&PushEvent::new(
                    "chat.stream.fallback",
                    json!({
                        "threadId": ctx.thread_id,
                        "messageId": ctx.assistant_id,
                        "fromProviderId": current_provider,
                        "toProviderId": next_pid,
                        "toModelId": next_mid,
                        "reason": qerr.kind,
                    }),
                ));
            }
            current_provider = next_pid.to_owned();
            current_model = next_mid.to_owned();
            let _ = store.update_thread_selection(
                &ctx.thread_id,
                &current_provider,
                &current_model,
                &ctx.effort,
                &ctx.mode,
                "running",
                None,
            );
            outcome = execute_provider_turn(
                &ctx.active_run,
                ctx.hub.as_ref(),
                &ctx.thread_id,
                &ctx.assistant_id,
                &current_provider,
                &current_model,
                &ctx.effort,
                &ctx.mode,
                None,
                &ctx.fallback_prompt,
            );
        }
    }

    ctx.manager
        .active_runs
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .remove(&ctx.thread_id);

    let was_cancelled = ctx.active_run.cancelled.load(Ordering::Acquire);
    let mut store = match LocalChatStore::open() {
        Ok(s) => s,
        Err(_) => return,
    };

    match outcome {
        Ok(ok) => {
            if let Some(ref usage) = ok.usage {
                persist_usage_telemetry(
                    &mut store,
                    ctx.hub.as_ref(),
                    &ctx.thread_id,
                    &current_provider,
                    &current_model,
                    usage,
                );
            }
            let final_status = if was_cancelled { "cancelled" } else { "complete" };
            let _ = store.finalize_message(
                &ctx.assistant_id,
                &ok.final_text,
                &ok.tools,
                final_status,
                None,
            );
            let _ = store.update_thread_status_and_session(
                &ctx.thread_id,
                if was_cancelled { "cancelled" } else { "idle" },
                ok.captured_session.as_deref(),
                ok.captured_session.as_ref().map(|_| current_provider.as_str()),
            );
            if let Some(hub) = ctx.hub.as_ref() {
                hub.broadcast(&PushEvent::new(
                    "chat.stream.done",
                    json!({
                        "threadId": ctx.thread_id,
                        "messageId": ctx.assistant_id,
                        "providerId": current_provider,
                        "modelId": current_model,
                        "status": final_status,
                        "content": ok.final_text,
                        "tools": ok.tools,
                        "sessionId": ok.captured_session,
                    }),
                ));
            }
        }
        Err(fail) => {
            if let Some(ref usage) = fail.usage {
                persist_usage_telemetry(
                    &mut store,
                    ctx.hub.as_ref(),
                    &ctx.thread_id,
                    &current_provider,
                    &current_model,
                    usage,
                );
            }
            let suggested_fallback = if !was_cancelled && fail.quota_error.is_some() {
                suggest_fallback_target(&store, &current_provider)
            } else {
                None
            };
            let final_status = if was_cancelled { "cancelled" } else { "error" };
            let err_opt = (!was_cancelled).then_some(fail.err_msg.as_str());
            let _ = store.finalize_message(
                &ctx.assistant_id,
                &fail.partial_text,
                &fail.tools,
                final_status,
                err_opt,
            );
            let _ = store.update_thread_status_and_session(
                &ctx.thread_id,
                if was_cancelled { "cancelled" } else { "error" },
                None,
                None,
            );
            if let Some(hub) = ctx.hub.as_ref() {
                hub.broadcast(&PushEvent::new(
                    "chat.stream.error",
                    json!({
                        "threadId": ctx.thread_id,
                        "messageId": ctx.assistant_id,
                        "providerId": current_provider,
                        "status": final_status,
                        "content": fail.partial_text,
                        "error": fail.err_msg,
                        "errorKind": fail.quota_error.as_ref().map(|q| q.kind),
                        "resetsAtText": fail.quota_error.as_ref().and_then(|q| q.resets_at_text.clone()),
                        "suggestedFallback": suggested_fallback,
                        "toolsExecutedCount": fail.tools.len(),
                    }),
                ));
            }
        }
    }
}

pub(crate) fn merge_stream_replace_text(
    accumulated: &mut String,
    pending_delta: &mut String,
    block_start: &mut usize,
    after_tool_boundary: &mut bool,
    full: &str,
    is_final_result: bool,
) -> Option<String> {
    if full.is_empty() {
        return None;
    }
    if accumulated.is_empty() {
        accumulated.push_str(full);
        pending_delta.push_str(full);
        *after_tool_boundary = false;
        return None;
    }
    if let Some(suffix) = full.strip_prefix(accumulated.as_str()) {
        if !suffix.is_empty() {
            accumulated.push_str(suffix);
            pending_delta.push_str(suffix);
        }
        *after_tool_boundary = false;
        return None;
    }
    let start = (*block_start).min(accumulated.len());
    let current_block = &accumulated[start..];
    if accumulated.ends_with(full) || current_block == full {
        return None;
    }
    if is_final_result {
        if accumulated.contains(full) {
            return None;
        }
        if *after_tool_boundary {
            let sep = if !accumulated.ends_with('\n') { "\n\n" } else { "" };
            *block_start = accumulated.len() + sep.len();
            accumulated.push_str(sep);
            accumulated.push_str(full);
            pending_delta.push_str(sep);
            pending_delta.push_str(full);
            *after_tool_boundary = false;
        }
        return None;
    }
    if *after_tool_boundary {
        let sep = if !accumulated.ends_with('\n') { "\n\n" } else { "" };
        *block_start = accumulated.len() + sep.len();
        accumulated.push_str(sep);
        accumulated.push_str(full);
        pending_delta.push_str(sep);
        pending_delta.push_str(full);
        *after_tool_boundary = false;
        return None;
    }
    if let Some(suffix) = full.strip_prefix(current_block) {
        if !suffix.is_empty() {
            accumulated.push_str(suffix);
            pending_delta.push_str(suffix);
        }
        return None;
    }
    accumulated.truncate(start);
    accumulated.push_str(full);
    pending_delta.clear();
    Some(accumulated.clone())
}

#[allow(clippy::too_many_arguments)]
fn execute_provider_turn(
    active_run: &Arc<ActiveRun>,
    hub: Option<&Arc<EventHub>>,
    thread_id: &str,
    assistant_id: &str,
    provider_id: &str,
    model_id: &str,
    effort: &str,
    mode: &str,
    resume_session_id: Option<&str>,
    full_prompt: &str,
) -> Result<TurnSuccess, Box<TurnFailure>> {
    let cwd = resolve_workspace_cwd();

    let (agy_arg_owned, _temp_guard): (Option<String>, TempFileGuard) =
        if provider_id == PROVIDER_ANTIGRAVITY {
            if full_prompt.len() > 8 * 1024 {
                let cache_dir = crate::desktop_data::root()
                    .map(|r| r.join("cache").join("local-chat"))
                    .unwrap_or_else(|_| std::env::temp_dir().join("tc-local-chat"));
                let _ = std::fs::create_dir_all(&cache_dir);
                let fp = cache_dir.join(format!("prompt_{}.txt", uuid::Uuid::new_v4().simple()));
                if std::fs::write(&fp, full_prompt).is_ok() {
                    let instr = format!(
                        "Lis intégralement le fichier {} et réponds exactement à la demande utilisateur qu'il contient.",
                        fp.display()
                    );
                    (Some(instr), TempFileGuard(Some(fp)))
                } else {
                    (Some(full_prompt.to_owned()), TempFileGuard(None))
                }
            } else {
                (Some(full_prompt.to_owned()), TempFileGuard(None))
            }
        } else {
            (None, TempFileGuard(None))
        };

    let (mut cmd, use_stdin_prompt) = build_provider_command(
        provider_id,
        model_id,
        effort,
        mode,
        resume_session_id,
        &cwd,
        agy_arg_owned.as_deref(),
    )
    .map_err(|err_msg| Box::new(TurnFailure {
        partial_text: String::new(),
        tools: Vec::new(),
        err_msg,
        usage: None,
        quota_error: None,
    }))?;

    cmd.env(
        ENV_ACCESS_MODE,
        if mode == "studio" { "studio" } else { "readonly" },
    );
    cmd.env(ENV_OWNER_ID, format!("local_chat:{thread_id}"));
    cmd.env(ENV_AGENT_LABEL, format!("Chat · {model_id}"));
    cmd.stdin(if use_stdin_prompt { Stdio::piped() } else { Stdio::null() });
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());

    let mut child = cmd.spawn().map_err(|e| Box::new(TurnFailure {
        partial_text: String::new(),
        tools: Vec::new(),
        err_msg: format!("Lancement CLI {provider_id} impossible : {e}"),
        usage: None,
        quota_error: None,
    }))?;

    if let Err(err) = active_run.group.add(&child)
        && !matches!(child.try_wait(), Ok(Some(_)))
    {
        let _ = child.kill();
        let _ = child.wait();
        return Err(Box::new(TurnFailure {
            partial_text: String::new(),
            tools: Vec::new(),
            err_msg: err,
            usage: None,
            quota_error: None,
        }));
    }
    if active_run.cancelled.load(Ordering::Acquire) {
        active_run.group.terminate();
        let _ = child.wait();
        return Err(Box::new(TurnFailure {
            partial_text: String::new(),
            tools: Vec::new(),
            err_msg: "Annulé par l'utilisateur.".to_owned(),
            usage: None,
            quota_error: None,
        }));
    }

    if use_stdin_prompt
        && let Some(mut stdin_pipe) = child.stdin.take()
    {
        let _ = stdin_pipe.write_all(full_prompt.as_bytes());
        let _ = stdin_pipe.flush();
        drop(stdin_pipe);
    }

    let stderr_handle = {
        let stderr_pipe = child.stderr.take();
        thread::spawn(move || {
            let mut out = Vec::new();
            let mut buf = [0u8; 4096];
            if let Some(mut pipe) = stderr_pipe {
                while let Ok(n) = pipe.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    out.extend_from_slice(&buf[..n]);
                    if out.len() > 32 * 1024 {
                        let excess = out.len() - 32 * 1024;
                        out.drain(..excess);
                    }
                }
            }
            String::from_utf8_lossy(&out).into_owned()
        })
    };

    let mut accumulated = String::new();
    let mut block_start = 0usize;
    let mut after_tool_boundary = false;
    let mut tools: Vec<Value> = Vec::new();
    let mut captured_session: Option<String> = None;
    let mut latest_usage: Option<StreamUsageDelta> = None;
    let mut pending_delta = String::new();
    let mut last_flush = Instant::now();
    let mut stream_error: Option<String> = None;
    let mut quota_error: Option<QuotaErrorClassification> = None;

    if let Some(stdout_pipe) = child.stdout.take() {
        let mut reader = BufReader::new(stdout_pipe);
        while let Ok(Some(line)) = read_bounded_line(&mut reader, MAX_STDOUT_LINE_BYTES) {
            if active_run.cancelled.load(Ordering::Acquire) {
                break;
            }
            let parsed = parse_stream_json_line(provider_id, &line);
            if let Some(sid) = parsed.session_id {
                captured_session = Some(sid);
            }
            if let Some(u) = parsed.usage {
                let merged_primary = u.primary_limit.or_else(|| {
                    latest_usage.as_ref().and_then(|prev| prev.primary_limit.clone())
                });
                let merged_secondary = u.secondary_limit.or_else(|| {
                    latest_usage.as_ref().and_then(|prev| prev.secondary_limit.clone())
                });
                let merged_ctx_max = u
                    .context_window_max
                    .or_else(|| latest_usage.as_ref().and_then(|prev| prev.context_window_max));
                latest_usage = Some(StreamUsageDelta {
                    input_tokens: if u.input_tokens > 0 {
                        u.input_tokens
                    } else {
                        latest_usage.as_ref().map(|p| p.input_tokens).unwrap_or(0)
                    },
                    cache_read_tokens: if u.cache_read_tokens > 0 {
                        u.cache_read_tokens
                    } else {
                        latest_usage.as_ref().map(|p| p.cache_read_tokens).unwrap_or(0)
                    },
                    cache_creation_tokens: if u.cache_creation_tokens > 0 {
                        u.cache_creation_tokens
                    } else {
                        latest_usage.as_ref().map(|p| p.cache_creation_tokens).unwrap_or(0)
                    },
                    output_tokens: u.output_tokens.max(
                        latest_usage.as_ref().map(|p| p.output_tokens).unwrap_or(0),
                    ),
                    reasoning_tokens: u.reasoning_tokens.max(
                        latest_usage.as_ref().map(|p| p.reasoning_tokens).unwrap_or(0),
                    ),
                    context_window_max: merged_ctx_max,
                    primary_limit: merged_primary,
                    secondary_limit: merged_secondary,
                });
            }
            if let Some(q) = parsed.quota_error {
                quota_error = Some(q);
            }
            if let Some(err) = parsed.error_message {
                stream_error = Some(err);
            }
            if let Some(delta) = parsed.delta_text {
                if after_tool_boundary {
                    if !accumulated.is_empty() && !accumulated.ends_with('\n') {
                        accumulated.push_str("\n\n");
                        pending_delta.push_str("\n\n");
                    }
                    block_start = accumulated.len();
                    after_tool_boundary = false;
                }
                accumulated.push_str(&delta);
                pending_delta.push_str(&delta);
            } else if let Some(full) = parsed.replace_text {
                if let Some(replacement) = merge_stream_replace_text(
                    &mut accumulated,
                    &mut pending_delta,
                    &mut block_start,
                    &mut after_tool_boundary,
                    &full,
                    parsed.is_final_result,
                ) && let Some(hub) = hub
                {
                    hub.broadcast(&PushEvent::new(
                        "chat.stream.delta",
                        json!({
                            "threadId": thread_id,
                            "messageId": assistant_id,
                            "replace": true,
                            "content": replacement,
                        }),
                    ));
                }
                if provider_id == PROVIDER_CODEX && !parsed.is_final_result {
                    after_tool_boundary = true;
                }
            }
            if let Some(tool) = parsed.tool_event {
                after_tool_boundary = true;
                tools.push(tool.clone());
                if let Some(hub) = hub {
                    hub.broadcast(&PushEvent::new(
                        "chat.stream.tool",
                        json!({
                            "threadId": thread_id,
                            "messageId": assistant_id,
                            "tool": tool,
                        }),
                    ));
                }
            }

            if !pending_delta.is_empty()
                && last_flush.elapsed() >= Duration::from_millis(STREAM_COALESCE_MS)
            {
                if let Some(hub) = hub {
                    hub.broadcast(&PushEvent::new(
                        "chat.stream.delta",
                        json!({
                            "threadId": thread_id,
                            "messageId": assistant_id,
                            "delta": pending_delta,
                        }),
                    ));
                }
                pending_delta.clear();
                last_flush = Instant::now();
            }
        }
    }

    if !pending_delta.is_empty()
        && let Some(hub) = hub
    {
        hub.broadcast(&PushEvent::new(
            "chat.stream.delta",
            json!({
                "threadId": thread_id,
                "messageId": assistant_id,
                "delta": pending_delta,
            }),
        ));
    }

    let status = child.wait();
    let stderr_text = stderr_handle.join().unwrap_or_default();
    if quota_error.is_none() && !stderr_text.trim().is_empty() {
        quota_error = classify_quota_error(&stderr_text, None);
    }

    if active_run.cancelled.load(Ordering::Acquire) {
        return Err(Box::new(TurnFailure {
            partial_text: accumulated,
            tools,
            err_msg: "Réponse interrompue.".to_owned(),
            usage: latest_usage,
            quota_error: None,
        }));
    }
    if let Some(err) = stream_error {
        return Err(Box::new(TurnFailure {
            partial_text: accumulated,
            tools,
            err_msg: err,
            usage: latest_usage,
            quota_error,
        }));
    }
    match status {
        Ok(st) if st.success() => Ok(TurnSuccess {
            final_text: accumulated,
            tools,
            captured_session,
            usage: latest_usage,
        }),
        Ok(st) => {
            let tail = stderr_text
                .lines()
                .filter(|l| !l.trim().is_empty())
                .rev()
                .take(4)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect::<Vec<_>>()
                .join(" | ");
            let msg = if tail.is_empty() {
                format!("Le CLI {provider_id} s'est arrêté avec le code {st}.")
            } else {
                format!("CLI {provider_id} ({st}) : {tail}")
            };
            Err(Box::new(TurnFailure {
                partial_text: accumulated,
                tools,
                err_msg: msg,
                usage: latest_usage,
                quota_error,
            }))
        }
        Err(e) => Err(Box::new(TurnFailure {
            partial_text: accumulated,
            tools,
            err_msg: format!("Suivi CLI impossible : {e}"),
            usage: latest_usage,
            quota_error,
        })),
    }
}
