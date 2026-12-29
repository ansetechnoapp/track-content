//! Double verrou fail-closed du mode `Conseil` (lecture seule stricte).
//!
//! Quand le runner lance un CLI abonné en mode `Conseil`, il injecte
//! `TC_CHAT_ACCESS_MODE=readonly`. Ce module vérifie côté Rust que toute
//! commande CLI ou RPC appelée par le sous-processus reste strictement en lecture seule.

use serde_json::Value;

pub const ENV_ACCESS_MODE: &str = "TC_CHAT_ACCESS_MODE";
pub const ENV_OWNER_ID: &str = "TC_AGENT_OWNER_ID";
pub const ENV_AGENT_LABEL: &str = "TC_AGENT_LABEL";

/// Indique si le processus courant s'exécute sous contrainte lecture seule (`Conseil`).
pub fn is_readonly_env_active() -> bool {
    std::env::var(ENV_ACCESS_MODE)
        .ok()
        .is_some_and(|v| {
            let low = v.trim().to_ascii_lowercase();
            matches!(low.as_str(), "readonly" | "read_only" | "conseil")
        })
}

/// Vérifie en fail-closed si une méthode RPC UI v2 est strictement en lecture seule.
pub fn is_rpc_readonly_allowed(method: &str) -> bool {
    let m = method.trim();
    if m.is_empty() {
        return false;
    }
    const EXPLICIT_RO: &[&str] = &[
        "app.bootstrap",
        "system.ping",
        "system.diagnostics",
        "desktop.inspect",
        "settings.show",
        "connections.status",
        "connections.guide",
        "home.summary",
        "dossier.list",
        "dossier.load",
        "projects.list",
        "project.media_gallery",
        "assisted.list",
        "assisted.show",
        "assisted.copy_batch",
        "chat.status",
        "chat.models.list",
        "chat.threads.list",
        "chat.threads.get",
        "chat.usage.status",
        "chat.fallback.get",
        "agent.registry.index",
        "agent.registry.search",
        "agent.registry.suggest",
        "agent.registry.resolve",
        "studio.bootstrap",
        "studio.sfx.preview",
        "studio.captions.probe",
        "studio.copyright.audit",
        "studio.transcript.list",
        "studio.catalog.search",
        "studio.retention.audit",
        "studio.packaging.audit",
        "studio.intellisearch.query",
        "studio.timeline_diff.inspect",
        "studio.storyboard.state",
        "studio.storyboard.check",
        "studio.storyboard.drift",
        "studio.storyboard.animatic_plan",
        "studio.storyboard.diff_since_visit",
        "active_planner.status",
        "active_planner.list",
        "active_planner.show",
        "active_planner.receipts",
        "active_planner.effective_skill",
        "active_planner.review_policy.get",
        "autopilot.status",
        "autopilot.runs.list",
        "autopilot.decisions.list",
        "channel_plan.summary",
        "channel_plan.board",
        "channel_plan.items.list",
        "channel_plan.items.get",
        "channel_plan.pillars.list",
        "creators.summary",
        "creators.list",
        "creators.health",
        "creators.videos.list",
        "creators.patterns.list",
        "creators.references.top3",
        "niche_forge.summary",
        "niche_forge.style.get",
        "niche_forge.skills.list",
        "niche_forge.template.get",
        "workspace.status",
        "workspace.account.list",
        "workspace.channel.list",
        "workspace.lease.list",
        "workspace.lease.check",
        "workspace.lease.checkpoints",
    ];
    const EXPLICIT_DENY: &[&str] = &[
        "assisted.enqueue",
        "assisted.arm",
        "assisted.disarm",
        "assisted.deliver",
        "assisted.pick_deliver",
        "assisted.cancel",
        "assisted.poll_inbox",
        "chat.usage.refresh",
        "chat.fallback.set",
        "chat.threads.fork_summary",
        "studio.frame_studio.inspect",
        "studio.audio.voice.catalog",
        "drive.probe",
        "capability_lab.tech_watch.check",
        "home.sites.search",
        "studio.sourcing.search",
    ];
    if EXPLICIT_DENY.contains(&m) {
        return false;
    }
    if EXPLICIT_RO.contains(&m) {
        return true;
    }
    const RO_SUFFIXES: &[&str] = &[
        ".status",
        ".list",
        ".show",
        ".get",
        ".state",
        ".check",
        ".inspect",
        ".audit",
        ".search",
        ".summary",
        ".probe",
        ".catalog",
        ".capabilities",
        ".board",
        ".drift",
        ".health",
    ];
    RO_SUFFIXES.iter().any(|suffix| m.ends_with(suffix))
}

/// Bloque tout appel RPC mutant lorsque `TC_CHAT_ACCESS_MODE=readonly`.
pub fn assert_rpc_allowed_in_chat_mode(method: &str, _params: &Value) -> Result<(), String> {
    if !is_readonly_env_active() {
        return Ok(());
    }
    if is_rpc_readonly_allowed(method) {
        return Ok(());
    }
    Err(format!(
        "READONLY_MODE_BLOCKED: l'action RPC « {method} » est bloquée car le Chat est en mode Conseil (lecture seule). Passe en mode Studio pour autoriser les modifications."
    ))
}

/// Vérifie en fail-closed si une commande CLI native est strictement en lecture seule.
pub fn is_cli_readonly_allowed(args: &[String]) -> bool {
    let strs: Vec<&str> = args.iter().map(String::as_str).collect();
    match strs.as_slice() {
        [] => true,
        ["help" | "--help" | "-h" | "recipes" | "tools", ..] => true,
        ["tool", _] => true,
        ["agent", ..] => true,
        ["settings", "show"] => true,
        ["storage", "stats"] => true,
        ["connections", "status" | "guide", ..] => true,
        ["projects", "list" | "show", ..] => true,
        ["dossiers", "list" | "show", ..] => true,
        ["media", "list" | "search" | "validate", ..] => true,
        ["operations", _] | ["operations", "show" | "page", ..] => true,
        ["artifacts", _] | ["artifacts", "page" | "text", ..] => true,
        ["desktop", "status" | "inspect" | "capabilities", ..] => true,
        ["desktop", "rpc", "list", ..] => true,
        ["desktop", "rpc", method, ..] => is_rpc_readonly_allowed(method),
        ["assisted", "list" | "show" | "copy-batch", ..] => true,
        ["chat", "status"] | ["chat", "models"] => true,
        ["chat", "usage", rest @ ..]
            if !rest.contains(&"--refresh")
                && (rest.is_empty()
                    || rest[0] == "--thread-id"
                    || rest[0].starts_with("--thread-id=")) =>
        {
            true
        }
        ["chat", "fallback"] | ["chat", "fallback", "show"] => true,
        ["chat", "threads", rest @ ..]
            if rest.is_empty()
                || rest[0] == "--project-id"
                || rest[0].starts_with("--project-id=") =>
        {
            true
        }
        ["workspace", "status", ..] => true,
        ["workspace", "account" | "channel", "list", ..] => true,
        ["workspace", "lease", "list" | "check" | "checkpoints", ..] => true,
        ["creators", "summary" | "list" | "health" | "videos" | "patterns", ..] => {
            !strs.iter().any(|a| matches!(*a, "add" | "remove" | "update" | "delete" | "sync"))
        }
        ["active-planner", "status" | "list" | "show" | "receipts", ..] => true,
        ["autopilot", "status" | "runs", ..] => true,
        ["autopilot", "decisions", "list", ..] => true,
        ["channel-plan", "summary" | "board", ..] => true,
        ["channel-plan", "pillars" | "items", "list" | "get", ..] => true,
        ["niche-forge", "summary" | "style" | "skills" | "template", ..] => {
            !strs.iter().any(|a| matches!(*a, "save" | "upsert" | "delete" | "compile" | "bootstrap"))
        }
        ["editing-studio", "timeline", "list" | "show" | "cut-candidates", ..] => true,
        ["editing-studio", "storyboard", "state" | "check" | "drift" | "animatic", ..] => true,
        ["editing-studio", "storyboard", "policy", _project_id] => true,
        ["editing-studio", "text-audio", "capabilities" | "show" | "check", ..] => true,
        ["editing-studio", "script-visuals", "capabilities" | "show" | "check", ..] => true,
        ["editing-studio", "skills", "list" | "show", ..] => true,
        ["editing-studio", "audio", "voice", "status", ..] => true,
        ["editing-studio", "copyright", "audit", ..] => true,
        ["editing-studio", "transcript", "list", ..] => true,
        ["editing-studio", "captions", "probe", ..] => true,
        ["editing-studio", "catalog", "search", ..] => true,
        ["editing-studio", "retention" | "packaging", "audit", ..] => true,
        ["editing-studio", "intellisearch", "query", ..] => true,
        ["editing-studio", "code-artefacts", "scan", ..] => true,
        ["editing-studio", "stage", "show" | "world-list", ..] => true,
        ["editing-studio", "renders" | "versions" | "frames" | "comments", ..] => true,
        ["editing-studio", "motion", "capabilities" | "validate", ..] => true,
        ["editing-studio", "template", "list" | "search" | "index" | "show", ..] => true,
        ["editing-studio", "visual-formats", "list" | "show" | "recommend", ..] => true,
        ["editing-studio", "ai-video", "pool-status", ..] => true,
        _ => false,
    }
}

/// Bloque toute commande CLI mutante lorsque `TC_CHAT_ACCESS_MODE=readonly`.
pub fn assert_cli_allowed_in_chat_mode(args: &[String]) -> Result<(), String> {
    if !is_readonly_env_active() {
        return Ok(());
    }
    if is_cli_readonly_allowed(args) {
        return Ok(());
    }
    let head = args.iter().take(3).cloned().collect::<Vec<_>>().join(" ");
    Err(format!(
        "READONLY_MODE_BLOCKED: la commande CLI « {head} » est bloquée car le Chat est en mode Conseil (lecture seule). Passe en mode Studio pour autoriser les modifications."
    ))
}
