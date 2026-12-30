//! Exécuteur CLI éphémère isolé de `local_chat.db` (`run_ephemeral_cli_mission`).
//!
//! Anti-priorité #1 respectée :
//! - Aucune écriture dans `local_chat.db` ni `chat_threads` ni diffusion `chat.stream.delta`.
//! - Protection Win32 Job Object (`tc_core::process_control::ProcessGroup`).
//! - Garde-fous durs `step_timeout` (8/15 min) + `idle_timeout` (180 s) via thread watchdog.
//! - Ouverture explicite de la sandbox Windows (`--add-dir` sur Codex) vers les dossiers Desktop/médias.
//! - Injection de `TC_EXECUTION_SCOPE` + `TC_AGENT_OWNER_ID` + `TC_AGENT_ACCESS_MODE=studio`.

use crate::execution_scope::ExecutionScope;
use crate::local_chat::guard::{ENV_ACCESS_MODE, ENV_AGENT_LABEL, ENV_OWNER_ID};
use crate::local_chat::providers::{
    PROVIDER_ANTIGRAVITY, PROVIDER_CLAUDE, PROVIDER_CODEX, build_binary_command,
    resolve_antigravity_binary, resolve_claude_binary, resolve_codex_binary,
};
use crate::local_chat::runner::parse_stream_json_line;
use crate::local_chat::usage::{QuotaErrorClassification, classify_quota_error};
use crate::process_control::ProcessGroup;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, Ordering},
};
use std::thread;
use std::time::{Duration, Instant};

const MAX_STDOUT_LINE_BYTES: usize = 256 * 1024;

#[derive(Clone, Debug)]
pub struct EphemeralCliRequest {
    pub job_id: String,
    pub provider_id: String,
    pub model_id: String,
    pub effort: String,
    pub scope: ExecutionScope,
    pub prompt: String,
    pub step_timeout: Duration,
    pub idle_timeout: Duration,
}

#[derive(Clone, Debug)]
pub struct EphemeralCliReport {
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    pub idle_timed_out: bool,
    pub cancelled: bool,
    pub output_excerpt: String,
    pub stderr_excerpt: String,
    pub quota_error: Option<QuotaErrorClassification>,
    pub duration_ms: u64,
}

struct TempPromptGuard(Option<PathBuf>);

impl Drop for TempPromptGuard {
    fn drop(&mut self) {
        if let Some(path) = self.0.take() {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// Dossiers autorisés en écriture hors worktree pour la sandbox Windows (Desktop SQLite + médias).
pub fn sandbox_writable_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(root) = crate::desktop_data::root() {
        dirs.push(root);
    }
    if let Ok(raw) = std::env::var("TRACK_CONTENT_MEDIA_ROOT") {
        let p = PathBuf::from(raw.trim());
        if !raw.trim().is_empty() && p.is_dir() {
            dirs.push(p);
        }
    }
    if let Ok(proj_root) = crate::project_root::discover_canonical_project_root() {
        dirs.push(proj_root);
    }
    dirs
}

/// Construit la commande CLI éphémère avec ouverture sandbox Windows et sans reprise de fil.
pub fn build_ephemeral_cli_command(
    provider_id: &str,
    model_id: &str,
    effort: &str,
    cwd: &Path,
    extra_writable_dirs: &[PathBuf],
    agy_prompt_arg: Option<&str>,
) -> Result<(std::process::Command, bool), String> {
    match provider_id {
        PROVIDER_CLAUDE => {
            let bin = resolve_claude_binary().ok_or_else(|| {
                "Claude Code CLI introuvable (`claude.exe`).".to_owned()
            })?;
            let mut args: Vec<String> = vec![
                "-p".to_owned(),
                "--output-format".to_owned(),
                "stream-json".to_owned(),
                "--verbose".to_owned(),
                "--permission-prompts".to_owned(),
                "none".to_owned(),
                "--model".to_owned(),
                model_id.to_owned(),
                "--effort".to_owned(),
                effort.to_owned(),
                "--permission-mode".to_owned(),
                "acceptEdits".to_owned(),
                "--allowedTools".to_owned(),
                "Read,Glob,Grep,Edit,Write,Bash".to_owned(),
            ];
            for dir in extra_writable_dirs {
                args.push("--add-dir".to_owned());
                args.push(dir.to_string_lossy().into_owned());
            }
            let refs: Vec<&str> = args.iter().map(String::as_str).collect();
            let mut cmd = build_binary_command(&bin, &refs);
            cmd.current_dir(cwd);
            Ok((cmd, true))
        }
        PROVIDER_CODEX => {
            let bin = resolve_codex_binary().ok_or_else(|| {
                "Codex CLI introuvable (`codex.exe`).".to_owned()
            })?;
            let effort_cfg = format!("model_reasoning_effort=\"{effort}\"");
            let mut args: Vec<String> = vec![
                "exec".to_owned(),
                "--json".to_owned(),
                "-C".to_owned(),
                cwd.to_string_lossy().into_owned(),
                "-m".to_owned(),
                model_id.to_owned(),
                "-c".to_owned(),
                effort_cfg,
                "-s".to_owned(),
                "workspace-write".to_owned(),
                "-c".to_owned(),
                "approval_policy=\"never\"".to_owned(),
            ];
            for dir in extra_writable_dirs {
                args.push("--add-dir".to_owned());
                args.push(dir.to_string_lossy().into_owned());
            }
            args.push("-".to_owned());
            let refs: Vec<&str> = args.iter().map(String::as_str).collect();
            let mut cmd = build_binary_command(&bin, &refs);
            cmd.current_dir(cwd);
            Ok((cmd, true))
        }
        PROVIDER_ANTIGRAVITY => {
            let bin = resolve_antigravity_binary().ok_or_else(|| {
                "Antigravity CLI (`agy.exe`) introuvable.".to_owned()
            })?;
            let args: Vec<String> = vec![
                "-p".to_owned(),
                agy_prompt_arg.unwrap_or("").to_owned(),
                "--output-format".to_owned(),
                "stream-json".to_owned(),
                "--mode".to_owned(),
                "auto".to_owned(),
                "--sandbox".to_owned(),
                "--model".to_owned(),
                model_id.to_owned(),
                "--effort".to_owned(),
                effort.to_owned(),
            ];
            let refs: Vec<&str> = args.iter().map(String::as_str).collect();
            let mut cmd = build_binary_command(&bin, &refs);
            cmd.current_dir(cwd);
            Ok((cmd, false))
        }
        other => Err(format!("Fournisseur CLI non supporté : {other}")),
    }
}

/// Exécute une micro-mission CLI jetable (1 étape = 1 process, 0 historique cumulé).
pub fn run_ephemeral_cli_mission(
    req: &EphemeralCliRequest,
    cancel_flag: &Arc<AtomicBool>,
) -> Result<EphemeralCliReport, String> {
    req.scope.validate()?;
    let scope_json = req.scope.to_env_json()?;
    let cwd = crate::worktree_runtime::primary_root()
        .unwrap_or_else(|_| crate::workspace_root());
    let writable_dirs = sandbox_writable_dirs();

    let (agy_arg_owned, _temp_guard) = if req.provider_id == PROVIDER_ANTIGRAVITY {
        if req.prompt.len() > 8 * 1024 {
            let dir = crate::desktop_data::root()
                .map(|r| r.join("cache").join("factory-prompts"))
                .unwrap_or_else(|_| std::env::temp_dir().join("tc-factory-prompts"));
            let _ = std::fs::create_dir_all(&dir);
            let fp = dir.join(format!("mission_{}.txt", uuid::Uuid::new_v4().simple()));
            if std::fs::write(&fp, &req.prompt).is_ok() {
                (
                    Some(format!(
                        "Lis intégralement le fichier {} et exécute exactement la mission active qu'il décrit.",
                        fp.display()
                    )),
                    TempPromptGuard(Some(fp)),
                )
            } else {
                (Some(req.prompt.clone()), TempPromptGuard(None))
            }
        } else {
            (Some(req.prompt.clone()), TempPromptGuard(None))
        }
    } else {
        (None, TempPromptGuard(None))
    };

    let (mut cmd, use_stdin) = build_ephemeral_cli_command(
        &req.provider_id,
        &req.model_id,
        &req.effort,
        &cwd,
        &writable_dirs,
        agy_arg_owned.as_deref(),
    )?;

    cmd.env(ENV_ACCESS_MODE, "studio");
    cmd.env(ENV_OWNER_ID, format!("factory_job:{}", req.job_id));
    cmd.env(ENV_AGENT_LABEL, format!("Usine · {}", req.model_id));
    cmd.env(crate::execution_scope::ENV_EXECUTION_SCOPE, &scope_json);
    cmd.stdin(if use_stdin { Stdio::piped() } else { Stdio::null() });
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());

    let group = Arc::new(ProcessGroup::create()?);
    let started = Instant::now();
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Démarrage CLI éphémère {} impossible : {e}", req.provider_id))?;

    if let Err(err) = group.add(&child)
        && !matches!(child.try_wait(), Ok(Some(_)))
    {
        let _ = child.kill();
        let _ = child.wait();
        return Err(err);
    }

    if use_stdin
        && let Some(mut stdin) = child.stdin.take()
    {
        let _ = stdin.write_all(req.prompt.as_bytes());
        let _ = stdin.flush();
        drop(stdin);
    }

    let done_flag = Arc::new(AtomicBool::new(false));
    let timed_out_flag = Arc::new(AtomicBool::new(false));
    let idle_timed_out_flag = Arc::new(AtomicBool::new(false));
    let last_activity_ms = Arc::new(AtomicU64::new(0));

    // Watchdog dédié : coupe l'arbre complet (`ProcessGroup::terminate`) sur step_timeout,
    // idle_timeout ou annulation utilisateur (`cancel_flag`).
    let watchdog = {
        let group = Arc::clone(&group);
        let done = Arc::clone(&done_flag);
        let cancel = Arc::clone(cancel_flag);
        let timed_out = Arc::clone(&timed_out_flag);
        let idle_out = Arc::clone(&idle_timed_out_flag);
        let last_act = Arc::clone(&last_activity_ms);
        let step_timeout = req.step_timeout;
        let idle_timeout = req.idle_timeout;
        thread::Builder::new()
            .name("tc-cli-watchdog".to_owned())
            .spawn(move || {
                while !done.load(Ordering::Acquire) {
                    thread::sleep(Duration::from_millis(500));
                    if done.load(Ordering::Acquire) {
                        break;
                    }
                    let elapsed = started.elapsed();
                    if cancel.load(Ordering::Acquire) {
                        group.terminate();
                        break;
                    }
                    if elapsed >= step_timeout {
                        timed_out.store(true, Ordering::Release);
                        group.terminate();
                        break;
                    }
                    let last = last_act.load(Ordering::Acquire);
                    let elapsed_ms = elapsed.as_millis() as u64;
                    if elapsed_ms.saturating_sub(last) >= idle_timeout.as_millis() as u64 {
                        idle_out.store(true, Ordering::Release);
                        group.terminate();
                        break;
                    }
                }
            })
            .ok()
    };

    let stderr_handle = {
        let stderr_pipe = child.stderr.take();
        let last_act = Arc::clone(&last_activity_ms);
        thread::spawn(move || {
            let mut out = Vec::new();
            let mut buf = [0u8; 4096];
            if let Some(mut pipe) = stderr_pipe {
                while let Ok(n) = pipe.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    last_act.store(started.elapsed().as_millis() as u64, Ordering::Release);
                    out.extend_from_slice(&buf[..n]);
                    if out.len() > 16 * 1024 {
                        let excess = out.len() - 16 * 1024;
                        out.drain(..excess);
                    }
                }
            }
            String::from_utf8_lossy(&out).into_owned()
        })
    };

    let mut output_acc = String::new();
    let mut quota_error: Option<QuotaErrorClassification> = None;

    if let Some(stdout_pipe) = child.stdout.take() {
        let mut reader = BufReader::new(stdout_pipe);
        while let Ok(Some(line)) = read_bounded_line(&mut reader, MAX_STDOUT_LINE_BYTES) {
            last_activity_ms.store(started.elapsed().as_millis() as u64, Ordering::Release);
            let parsed = parse_stream_json_line(&req.provider_id, &line);
            if let Some(q) = parsed.quota_error {
                quota_error = Some(q);
            }
            if let Some(txt) = parsed.delta_text.or(parsed.replace_text)
                && output_acc.len() < 8_000
            {
                output_acc.push_str(&txt);
            }
            if let Some(err) = parsed.error_message {
                if quota_error.is_none() {
                    quota_error = classify_quota_error(&err, None);
                }
                if output_acc.len() < 8_000 {
                    output_acc.push_str("\n[err] ");
                    output_acc.push_str(&err);
                }
            }
        }
    }

    let status = child.wait().ok();
    done_flag.store(true, Ordering::Release);
    if let Some(handle) = watchdog {
        let _ = handle.join();
    }
    let stderr_text = stderr_handle.join().unwrap_or_default();
    if quota_error.is_none() && !stderr_text.is_empty() {
        quota_error = classify_quota_error(&stderr_text, None);
    }

    Ok(EphemeralCliReport {
        exit_code: status.and_then(|s| s.code()),
        timed_out: timed_out_flag.load(Ordering::Acquire),
        idle_timed_out: idle_timed_out_flag.load(Ordering::Acquire),
        cancelled: cancel_flag.load(Ordering::Acquire),
        output_excerpt: output_acc.chars().take(1_500).collect(),
        stderr_excerpt: stderr_text.chars().take(1_000).collect(),
        quota_error,
        duration_ms: started.elapsed().as_millis() as u64,
    })
}

fn read_bounded_line<R: BufRead>(reader: &mut R, max_bytes: usize) -> std::io::Result<Option<String>> {
    let mut raw = Vec::new();
    let mut read_any = false;
    loop {
        let available = reader.fill_buf()?;
        if available.is_empty() {
            if !read_any {
                return Ok(None);
            }
            break;
        }
        if let Some(pos) = available.iter().position(|&b| b == b'\n') {
            let take = pos + 1;
            let keep = max_bytes.saturating_sub(raw.len()).min(take);
            raw.extend_from_slice(&available[..keep]);
            reader.consume(take);
            break;
        }
        let len = available.len();
        let keep = max_bytes.saturating_sub(raw.len()).min(len);
        raw.extend_from_slice(&available[..keep]);
        read_any = true;
        reader.consume(len);
    }
    Ok(Some(String::from_utf8_lossy(&raw).into_owned()))
}
