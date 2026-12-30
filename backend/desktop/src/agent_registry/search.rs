use super::{
    Category, CommandDescriptor, Domain, HumanGate, Precondition, RiskLevel, RuntimeContext,
    Surface, enum_label, registry,
};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const SKILL_STOP_WORDS: &[&str] = &[
    "a", "au", "aux", "avec", "ce", "cette", "dans", "de", "des", "du", "en", "et", "il", "je",
    "la", "le", "les", "ma", "mon", "ne", "ou", "par", "pas", "pour", "que", "sa", "son", "sur",
    "un", "une", "utiliser", "quand",
];

#[derive(Clone, Debug, Default)]
pub struct SearchQuery {
    pub query: String,
    pub domains: Vec<Domain>,
    pub categories: Vec<Category>,
    pub surfaces: Vec<Surface>,
    pub risks: Vec<RiskLevel>,
    pub screen: Option<String>,
    pub view: Option<String>,
    pub executable_now: bool,
    pub limit: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct SearchHit {
    pub score: u32,
    pub matched_fields: Vec<String>,
    pub executable_now: bool,
    pub unmet_preconditions: Vec<Precondition>,
    pub unblock_with: Vec<String>,
    pub schema_command: Option<String>,
    pub descriptor: CommandDescriptor,
}

pub fn fold_char(c: char) -> &'static str {
    match c {
        'à' | 'á' | 'â' | 'ä' | 'ã' | 'å' | 'À' | 'Á' | 'Â' | 'Ä' | 'Ã' | 'Å' => "a",
        'ç' | 'Ç' => "c",
        'è' | 'é' | 'ê' | 'ë' | 'È' | 'É' | 'Ê' | 'Ë' => "e",
        'ì' | 'í' | 'î' | 'ï' | 'Ì' | 'Í' | 'Î' | 'Ï' => "i",
        'ñ' | 'Ñ' => "n",
        'ò' | 'ó' | 'ô' | 'ö' | 'õ' | 'ø' | 'Ò' | 'Ó' | 'Ô' | 'Ö' | 'Õ' | 'Ø' => "o",
        'ù' | 'ú' | 'û' | 'ü' | 'Ù' | 'Ú' | 'Û' | 'Ü' => "u",
        'ý' | 'ÿ' | 'Ý' | 'Ÿ' => "y",
        'œ' | 'Œ' => "oe",
        'æ' | 'Æ' => "ae",
        _ => "",
    }
}

pub fn normalize_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_space = true;
    for ch in input.chars() {
        let folded = fold_char(ch);
        if !folded.is_empty() {
            out.push_str(folded);
            prev_space = false;
        } else if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_space = false;
        } else if !prev_space {
            out.push(' ');
            prev_space = true;
        }
    }
    out.trim().to_owned()
}

pub fn tokenize(input: &str) -> Vec<String> {
    normalize_text(input)
        .split_whitespace()
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
        .collect()
}

pub fn evaluate_preconditions(
    cmd: &CommandDescriptor,
    ctx: &RuntimeContext,
) -> (bool, Vec<Precondition>) {
    let mut unmet = Vec::new();
    for &pre in &cmd.preconditions {
        let ok = match pre {
            Precondition::DesktopLive => ctx.desktop_live,
            Precondition::ActiveProject => ctx.active_project_id.is_some(),
            Precondition::CompositionLoaded => ctx.has_composition,
            Precondition::ExpectedRevision => ctx.active_composition_revision.is_some(),
            Precondition::LiveHandlerWired => cmd.ui_v2_wired,
            Precondition::LinkedCapcutDraft => ctx.linked_capcut_draft,
            Precondition::BrowserReady => ctx.browser_ready,
            Precondition::DriveConfigured => ctx.drive_configured,
            Precondition::DesignApproved => ctx.design_approved,
        };
        if !ok {
            unmet.push(pre);
        }
    }
    (unmet.is_empty(), unmet)
}

pub fn compute_action_availability(
    ctx: &RuntimeContext,
    max_per_list: usize,
) -> (Vec<Value>, Vec<Value>) {
    let mut ranked: Vec<(bool, &CommandDescriptor)> = super::registry()
        .iter()
        .map(|cmd| {
            let screen_match = ctx
                .active_screen
                .as_deref()
                .is_some_and(|s| cmd.screens.iter().any(|cs| *cs == s));
            let view_match = ctx
                .active_studio_view
                .as_deref()
                .is_some_and(|v| cmd.studio_views.iter().any(|cv| *cv == v));
            let is_relevant = screen_match
                || view_match
                || cmd.human_gate != HumanGate::None;
            (is_relevant, cmd)
        })
        .collect();

    ranked.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.id.cmp(&b.1.id)));

    let mut available = Vec::new();
    let mut blocked = Vec::new();

    for (_, cmd) in ranked {
        let (executable_now, unmet) = evaluate_preconditions(cmd, ctx);
        if executable_now && cmd.human_gate != HumanGate::HumanOnlyUi {
            if available.len() < max_per_list {
                available.push(json!({
                    "command_id": cmd.id,
                    "title": cmd.title,
                    "surface": enum_label(&cmd.surface),
                    "domain": enum_label(&cmd.domain),
                    "risk": enum_label(&cmd.risk),
                    "human_gate": enum_label(&cmd.human_gate),
                    "command_template": cmd.command_template,
                }));
            }
        } else if blocked.len() < max_per_list {
            let remediation_command = if cmd.human_gate == HumanGate::HumanOnlyUi {
                Value::String("Action humaine requise dans l'interface UI v2.".to_owned())
            } else {
                cmd.unblock_with
                    .first()
                    .and_then(|id| super::find_by_id(id))
                    .map(|c| Value::String(c.command_template.to_owned()))
                    .unwrap_or(Value::Null)
            };
            let unmet_labels: Vec<String> = unmet.iter().map(enum_label).collect();
            let reason = if cmd.human_gate == HumanGate::HumanOnlyUi {
                "human_only_ui".to_owned()
            } else if let Some(first) = unmet_labels.first() {
                format!("missing_{first}")
            } else {
                "blocked".to_owned()
            };
            blocked.push(json!({
                "command_id": cmd.id,
                "title": cmd.title,
                "surface": enum_label(&cmd.surface),
                "domain": enum_label(&cmd.domain),
                "reason": reason,
                "unmet_preconditions": unmet_labels,
                "human_gate": enum_label(&cmd.human_gate),
                "remediation_command": remediation_command,
            }));
        }
        if available.len() >= max_per_list && blocked.len() >= max_per_list {
            break;
        }
    }

    (available, blocked)
}

fn score_descriptor(cmd: &CommandDescriptor, tokens: &[String], raw_norm: &str) -> (u32, Vec<String>) {
    if tokens.is_empty() {
        return (0, Vec::new());
    }

    let id_norm = normalize_text(&cmd.id);
    let title_norm = normalize_text(&cmd.title);
    let summary_norm = normalize_text(&cmd.summary);
    let template_norm = normalize_text(&cmd.command_template);
    let domain_norm = enum_label(&cmd.domain).replace('_', " ");
    let category_norm = enum_label(&cmd.category).replace('_', " ");
    let aliases_norm: Vec<String> = cmd.aliases.iter().map(|a| normalize_text(a)).collect();
    let keywords_norm: Vec<String> = cmd.keywords.iter().map(|k| normalize_text(k)).collect();
    let is_skill = cmd.surface == Surface::Skill;
    let use_when_norm = if is_skill && !cmd.use_when_text.is_empty() {
        normalize_text(&cmd.use_when_text)
    } else {
        String::new()
    };
    let not_when_norm = if is_skill && !cmd.not_when_text.is_empty() {
        normalize_text(&cmd.not_when_text)
    } else {
        String::new()
    };

    let mut total_score = 0u32;
    let mut matched_fields: Vec<String> = Vec::new();
    let mut push_field = |field: &str| {
        if !matched_fields.iter().any(|f| f == field) {
            matched_fields.push(field.to_owned());
        }
    };

    if id_norm == raw_norm {
        total_score += 120;
        push_field("id");
    } else if id_norm.starts_with(raw_norm) {
        total_score += 80;
        push_field("id");
    }

    let mut matched_tokens = 0usize;
    for tok in tokens {
        let mut token_hit = false;
        if id_norm.split_whitespace().any(|w| w == tok) {
            total_score += 60;
            push_field("id");
            token_hit = true;
        } else if id_norm.contains(tok.as_str()) {
            total_score += 35;
            push_field("id");
            token_hit = true;
        }

        if aliases_norm.iter().any(|a| a.contains(tok.as_str())) {
            total_score += 70;
            push_field("aliases");
            token_hit = true;
        }
        if title_norm.contains(tok.as_str()) {
            total_score += 50;
            push_field("title");
            token_hit = true;
        }
        if keywords_norm.iter().any(|k| k.contains(tok.as_str())) {
            total_score += 40;
            push_field("keywords");
            token_hit = true;
        }
        if template_norm.contains(tok.as_str()) {
            total_score += 35;
            push_field("command_template");
            token_hit = true;
        }
        if domain_norm.contains(tok.as_str()) || category_norm.contains(tok.as_str()) {
            total_score += 25;
            push_field("domain_category");
            token_hit = true;
        }
        if summary_norm.contains(tok.as_str()) {
            total_score += 15;
            push_field("summary");
            token_hit = true;
        }
        if is_skill
            && tok.len() >= 3
            && !SKILL_STOP_WORDS.contains(&tok.as_str())
            && !use_when_norm.is_empty()
            && use_when_norm.contains(tok.as_str())
        {
            total_score += 25;
            push_field("keywords");
            token_hit = true;
        }

        if token_hit {
            matched_tokens += 1;
        }
    }

    if matched_tokens == 0 {
        return (0, Vec::new());
    }
    if matched_tokens == tokens.len() && tokens.len() > 1 {
        total_score += 30;
    }

    // Pénalité contrastive anti-shadowing (Surface::Skill uniquement) :
    // pénalise un token présent dans `not_when_fr` uniquement s'il est absent du titre,
    // des alias et de `use_when_fr` + `intent_fr`.
    if is_skill && !not_when_norm.is_empty() {
        for tok in tokens {
            if tok.len() >= 4
                && !SKILL_STOP_WORDS.contains(&tok.as_str())
                && not_when_norm.contains(tok.as_str())
                && !title_norm.contains(tok.as_str())
                && !use_when_norm.contains(tok.as_str())
                && !aliases_norm.iter().any(|a| a.contains(tok.as_str()))
            {
                total_score = total_score.saturating_sub(35);
            }
        }
        if total_score == 0 {
            return (0, Vec::new());
        }
    }

    (total_score, matched_fields)
}

pub fn execute_search(query: &SearchQuery, ctx: &RuntimeContext) -> Value {
    let tokens = tokenize(&query.query);
    let raw_norm = normalize_text(&query.query);
    let has_query = !tokens.is_empty();

    let mut hits: Vec<SearchHit> = Vec::new();
    let mut facet_domain: BTreeMap<String, usize> = BTreeMap::new();
    let mut facet_category: BTreeMap<String, usize> = BTreeMap::new();
    let mut facet_surface: BTreeMap<String, usize> = BTreeMap::new();
    let mut facet_risk: BTreeMap<String, usize> = BTreeMap::new();

    for cmd in registry() {
        if !query.domains.is_empty() && !query.domains.contains(&cmd.domain) {
            continue;
        }
        if !query.categories.is_empty() && !query.categories.contains(&cmd.category) {
            continue;
        }
        if !query.surfaces.is_empty() && !query.surfaces.contains(&cmd.surface) {
            continue;
        }
        if !query.risks.is_empty() && !query.risks.contains(&cmd.risk) {
            continue;
        }
        if let Some(screen) = &query.screen
            && !cmd.screens.is_empty()
            && !cmd.screens.iter().any(|s| s == screen)
        {
            continue;
        }
        if let Some(view) = &query.view
            && !cmd.studio_views.iter().any(|v| v == view)
        {
            continue;
        }

        let (executable_now, unmet_preconditions) = evaluate_preconditions(cmd, ctx);
        if query.executable_now && !executable_now {
            continue;
        }

        let (score, matched_fields) = if has_query {
            let (s, fields) = score_descriptor(cmd, &tokens, &raw_norm);
            if s == 0 {
                continue;
            }
            (s, fields)
        } else {
            (0, Vec::new())
        };

        *facet_domain.entry(enum_label(&cmd.domain)).or_insert(0) += 1;
        *facet_category.entry(enum_label(&cmd.category)).or_insert(0) += 1;
        *facet_surface.entry(enum_label(&cmd.surface)).or_insert(0) += 1;
        *facet_risk.entry(enum_label(&cmd.risk)).or_insert(0) += 1;

        let schema_command = cmd
            .schema_id
            .as_ref()
            .map(|id| format!("agent schema show {id}"));

        hits.push(SearchHit {
            score,
            matched_fields,
            executable_now,
            unmet_preconditions,
            unblock_with: cmd.unblock_with.clone(),
            schema_command,
            descriptor: cmd.clone(),
        });
    }

    hits.sort_by(|a, b| {
        if has_query {
            b.score
                .cmp(&a.score)
                .then_with(|| b.executable_now.cmp(&a.executable_now))
                .then_with(|| a.descriptor.risk.cmp(&b.descriptor.risk))
                .then_with(|| a.descriptor.id.cmp(&b.descriptor.id))
        } else {
            b.executable_now
                .cmp(&a.executable_now)
                .then_with(|| a.descriptor.risk.cmp(&b.descriptor.risk))
                .then_with(|| a.descriptor.id.cmp(&b.descriptor.id))
        }
    });

    let total_matches = hits.len();
    let limit = query.limit.clamp(1, 100);
    hits.truncate(limit);

    json!({
        "schema_version": 1,
        "protocol": "track-content-agent-search-response.v1",
        "query": query.query,
        "total_matches": total_matches,
        "returned": hits.len(),
        "runtime_context": ctx,
        "facets": {
            "domain": facet_domain,
            "category": facet_category,
            "surface": facet_surface,
            "risk": facet_risk,
        },
        "results": hits,
    })
}

pub fn parse_domain(s: &str) -> Result<Domain, String> {
    serde_json::from_value(Value::String(s.trim().to_ascii_lowercase())).map_err(|_| {
        format!(
            "Domaine invalide : '{s}'. Valeurs valides : discovery, window, projects, dossiers, media, timeline, montage, motion, text_audio, audio_tts, visuals, rhythm, design_review, video_review, code_artefacts, capcut, browser, sites, drive, hyperframes, scripts, runs, settings."
        )
    })
}

pub fn parse_category(s: &str) -> Result<Category, String> {
    serde_json::from_value(Value::String(s.trim().to_ascii_lowercase())).map_err(|_| {
        format!(
            "Catégorie invalide : '{s}'. Valeurs valides : discover, inspect, navigate, edit, generate, review, render, sync, manage."
        )
    })
}

pub fn parse_surface(s: &str) -> Result<Surface, String> {
    serde_json::from_value(Value::String(s.trim().to_ascii_lowercase())).map_err(|_| {
        format!("Surface invalide : '{s}'. Valeurs valides : cli, live, script, skill.")
    })
}

pub fn parse_risk(s: &str) -> Result<RiskLevel, String> {
    serde_json::from_value(Value::String(s.trim().to_ascii_lowercase())).map_err(|_| {
        format!("Niveau de risque invalide : '{s}'. Valeurs valides : read, write, render, destructive.")
    })
}

pub fn parse_cli_search_args(args: &[String]) -> Result<(SearchQuery, Option<String>), String> {
    let mut query = SearchQuery {
        limit: 20,
        ..SearchQuery::default()
    };
    let mut project_id: Option<String> = None;
    let mut positional_terms: Vec<String> = Vec::new();
    let mut i = 0;

    while i < args.len() {
        let arg = args[i].as_str();
        match arg {
            "--domain" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or_else(|| "Option --domain attend une valeur.".to_owned())?;
                for part in val.split(',').filter(|p| !p.trim().is_empty()) {
                    query.domains.push(parse_domain(part)?);
                }
            }
            "--category" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or_else(|| "Option --category attend une valeur.".to_owned())?;
                for part in val.split(',').filter(|p| !p.trim().is_empty()) {
                    query.categories.push(parse_category(part)?);
                }
            }
            "--surface" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or_else(|| "Option --surface attend une valeur.".to_owned())?;
                for part in val.split(',').filter(|p| !p.trim().is_empty()) {
                    query.surfaces.push(parse_surface(part)?);
                }
            }
            "--risk" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or_else(|| "Option --risk attend une valeur.".to_owned())?;
                for part in val.split(',').filter(|p| !p.trim().is_empty()) {
                    query.risks.push(parse_risk(part)?);
                }
            }
            "--screen" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or_else(|| "Option --screen attend une valeur.".to_owned())?;
                query.screen = Some(val.trim().to_owned());
            }
            "--view" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or_else(|| "Option --view attend une valeur.".to_owned())?;
                query.view = Some(val.trim().to_owned());
            }
            "--project-id" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or_else(|| "Option --project-id attend une valeur.".to_owned())?;
                project_id = Some(val.trim().to_owned());
            }
            "--executable-now" => {
                query.executable_now = true;
            }
            "--limit" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or_else(|| "Option --limit attend un entier.".to_owned())?;
                let parsed = val
                    .parse::<usize>()
                    .map_err(|_| format!("Valeur --limit invalide : {val}"))?;
                if !(1..=100).contains(&parsed) {
                    return Err(format!("--limit doit être compris entre 1 et 100 (reçu {parsed})."));
                }
                query.limit = parsed;
            }
            other if other.starts_with("--") => {
                return Err(format!(
                    "Option inconnue pour `agent search` : {other}. Options valides : --domain, --category, --surface, --risk, --screen, --view, --project-id, --executable-now, --limit."
                ));
            }
            other => {
                positional_terms.push(other.to_owned());
            }
        }
        i += 1;
    }

    query.query = positional_terms.join(" ");
    Ok((query, project_id))
}

pub fn parse_rpc_search_params(params: &Value) -> Result<SearchQuery, String> {
    let mut query = SearchQuery {
        query: params
            .get("query")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
        executable_now: params
            .get("executable_now")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        limit: params
            .get("limit")
            .and_then(Value::as_u64)
            .map(|v| (v as usize).clamp(1, 100))
            .unwrap_or(20),
        screen: params
            .get("screen")
            .and_then(Value::as_str)
            .map(str::to_owned),
        view: params
            .get("view")
            .and_then(Value::as_str)
            .map(str::to_owned),
        ..SearchQuery::default()
    };

    if let Some(arr) = params.get("domains").and_then(Value::as_array) {
        for v in arr {
            if let Some(s) = v.as_str() {
                query.domains.push(parse_domain(s)?);
            }
        }
    }
    if let Some(arr) = params.get("categories").and_then(Value::as_array) {
        for v in arr {
            if let Some(s) = v.as_str() {
                query.categories.push(parse_category(s)?);
            }
        }
    }
    if let Some(arr) = params.get("surfaces").and_then(Value::as_array) {
        for v in arr {
            if let Some(s) = v.as_str() {
                query.surfaces.push(parse_surface(s)?);
            }
        }
    }
    if let Some(arr) = params.get("risks").and_then(Value::as_array) {
        for v in arr {
            if let Some(s) = v.as_str() {
                query.risks.push(parse_risk(s)?);
            }
        }
    }

    Ok(query)
}
