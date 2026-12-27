//! Catalogue déclaratif JSON SSOT des scripts agents (`tools/registry/*.json`).
//! Charge les 5 modules JSON avec repli embarqué (`include_str!`), valide les
//! entrées, résout les exécutables (`$node`, `$python_kokoro`) et les budgets.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

const EMBEDDED_REGISTRIES: &[(&str, &str)] = &[
    (
        "diagnostics-and-media.json",
        include_str!("../../../../tools/registry/diagnostics-and-media.json"),
    ),
    (
        "motion-and-canvas.json",
        include_str!("../../../../tools/registry/motion-and-canvas.json"),
    ),
    (
        "audio-and-speech.json",
        include_str!("../../../../tools/registry/audio-and-speech.json"),
    ),
    (
        "projects-and-studio.json",
        include_str!("../../../../tools/registry/projects-and-studio.json"),
    ),
    (
        "capcut-and-legacy.json",
        include_str!("../../../../tools/registry/capcut-and-legacy.json"),
    ),
];

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptDefinition {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub script_type: String,
    pub family: String,
    pub description: String,
    #[serde(default)]
    pub agent_role: Option<String>,
    #[serde(default)]
    pub language: Option<String>,
    pub risk: String,
    #[serde(default)]
    pub legacy: Option<bool>,
    #[serde(default)]
    pub desktop_approval_only: Option<bool>,
    #[serde(default)]
    pub conversation_approval_allowed: Option<bool>,
    #[serde(default)]
    pub automatic_maintenance: Option<bool>,
    #[serde(default)]
    pub graceful_cancellation: Option<bool>,
    #[serde(default)]
    pub register_project_artifacts: Option<bool>,
    #[serde(default)]
    pub execution_disabled_reason: Option<String>,
    #[serde(default)]
    pub resources: Option<DeclaredResources>,
    #[serde(default)]
    pub entrypoint: Option<String>,
    #[serde(default)]
    pub command: Option<ScriptCommand>,
    #[serde(default)]
    pub inputs: Vec<ScriptInput>,
    #[serde(default)]
    pub steps: Vec<WorkflowStep>,
    #[serde(default)]
    pub outputs: Vec<String>,
    #[serde(default)]
    pub estimated_duration_seconds: Option<u64>,
    #[serde(default)]
    pub timeout_seconds: Option<u64>,
    #[serde(default)]
    pub reversible: Option<bool>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DeclaredResources {
    #[serde(default)]
    pub profile: Option<String>,
    #[serde(default)]
    pub memory_mi_b: Option<u64>,
    #[serde(default)]
    pub cpu_threads: Option<u32>,
    #[serde(default)]
    pub locks: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedResources {
    pub profile: String,
    #[serde(rename = "memoryMiB")]
    pub memory_mi_b: u64,
    pub cpu_threads: u32,
    pub locks: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ScriptCommand {
    pub executable: String,
    #[serde(default)]
    pub args: Vec<ScriptArgToken>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(untagged)]
pub enum ScriptArgToken {
    Literal(String),
    InputRef {
        input: String,
        #[serde(default)]
        flag: Option<String>,
    },
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptInput {
    pub id: String,
    pub label: String,
    #[serde(rename = "type", default = "default_input_type")]
    pub input_type: String,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub integer: bool,
    #[serde(default)]
    pub minimum: Option<f64>,
    #[serde(default)]
    pub maximum: Option<f64>,
    #[serde(default)]
    pub choices: Option<Vec<String>>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

fn default_input_type() -> String {
    "text".to_owned()
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(untagged)]
pub enum WorkflowStep {
    Executable {
        #[serde(rename = "scriptId")]
        script_id: String,
        label: String,
        #[serde(default)]
        inputs: BTreeMap<String, Value>,
    },
    Informational {
        title: String,
        #[serde(default)]
        tool: Option<String>,
        #[serde(default)]
        deliverable: Option<String>,
        #[serde(flatten)]
        extra: BTreeMap<String, Value>,
    },
    Text(String),
}

impl WorkflowStep {
    pub fn as_executable(&self) -> Option<(&str, &str, &BTreeMap<String, Value>)> {
        match self {
            Self::Executable {
                script_id,
                label,
                inputs,
            } => Some((script_id.as_str(), label.as_str(), inputs)),
            Self::Informational { .. } | Self::Text(_) => None,
        }
    }

    pub fn display_label(&self) -> &str {
        match self {
            Self::Executable { label, .. } => label.as_str(),
            Self::Informational { title, .. } => title.as_str(),
            Self::Text(text) => text.as_str(),
        }
    }

    pub fn step_id_or_fallback(&self, idx: usize) -> String {
        match self {
            Self::Executable { script_id, .. } => script_id.clone(),
            Self::Informational { .. } | Self::Text(_) => format!("step-{}", idx + 1),
        }
    }
}

#[derive(Clone, Debug)]
pub struct ResolvedCommand {
    pub executable: String,
    pub args: Vec<String>,
    pub cwd: PathBuf,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandPlanEntry {
    pub script_id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub template: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub risk: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resources: Option<ResolvedResources>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub executable: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub args: Option<Vec<String>>,
}

pub fn load_catalog(root: &Path) -> Result<Vec<ScriptDefinition>, String> {
    let dir = root.join("tools").join("registry");
    let mut all = Vec::new();
    for (file_name, embedded) in EMBEDDED_REGISTRIES {
        let disk_path = dir.join(file_name);
        let raw = if disk_path.is_file() {
            fs::read_to_string(&disk_path)
                .map_err(|err| format!("Impossible de lire {} : {err}", disk_path.display()))?
        } else {
            (*embedded).to_owned()
        };
        let mut entries: Vec<ScriptDefinition> = serde_json::from_str(&raw)
            .map_err(|err| format!("Catalogue JSON invalide ({file_name}) : {err}"))?;
        all.append(&mut entries);
    }
    Ok(all)
}

pub fn find_script<'a>(
    catalog: &'a [ScriptDefinition],
    script_id: &str,
) -> Option<&'a ScriptDefinition> {
    catalog.iter().find(|entry| entry.id == script_id)
}

pub fn resolve_script_resources(script: &ScriptDefinition, project_id: &str) -> ResolvedResources {
    let (def_profile, def_mem, def_cpu, mut locks) = match script.risk.as_str() {
        "render" => ("render", 4096u64, 3u32, vec!["heavy-render".to_owned()]),
        "write" => ("write", 512u64, 1u32, Vec::new()),
        _ => ("light", 256u64, 1u32, Vec::new()),
    };

    let (profile, memory_mi_b, cpu_threads) = if let Some(ref decl) = script.resources {
        locks.extend(decl.locks.iter().cloned());
        (
            decl.profile
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or(def_profile),
            decl.memory_mi_b.unwrap_or(def_mem),
            decl.cpu_threads.unwrap_or(def_cpu),
        )
    } else {
        (def_profile, def_mem, def_cpu)
    };

    if script.risk == "write" && !project_id.trim().is_empty() {
        let sanitized: String = project_id
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                    c
                } else {
                    '_'
                }
            })
            .take(100)
            .collect();
        locks.push(format!("project-write:{sanitized}"));
    }
    if script.id.starts_with("capcut.") && script.risk != "read" {
        locks.push("capcut-write".to_owned());
    }
    if matches!(
        script.id.as_str(),
        "project.dossier-index" | "project.type-reconcile" | "project.dossier-create"
    ) {
        locks.push("project-dossier-index".to_owned());
        locks.push("project-registry-write".to_owned());
    }

    let unique: HashSet<String> = locks
        .into_iter()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .collect();
    let mut sorted: Vec<String> = unique.into_iter().collect();
    sorted.sort();

    ResolvedResources {
        profile: profile.chars().take(40).collect(),
        memory_mi_b: memory_mi_b.max(1),
        cpu_threads: cpu_threads.max(1),
        locks: sorted,
    }
}

fn all_scripts_are_read_only(
    catalog: &[ScriptDefinition],
    script: &ScriptDefinition,
    visited: &mut HashSet<String>,
) -> bool {
    if script.script_type == "template" {
        return true;
    }
    if script.risk != "read" {
        return false;
    }
    if !visited.insert(script.id.clone()) {
        return false;
    }
    script.steps.iter().all(|step| match step.as_executable() {
        Some((script_id, _, _)) => find_script(catalog, script_id)
            .is_some_and(|child| all_scripts_are_read_only(catalog, child, visited)),
        None => true,
    })
}

pub fn needs_human_approval(catalog: &[ScriptDefinition], script_id: &str) -> Result<bool, String> {
    let script = find_script(catalog, script_id)
        .ok_or_else(|| format!("Script agent introuvable : {script_id}"))?;
    if script.id == "project.registry-sync"
        && script.automatic_maintenance == Some(true)
        && script.risk == "write"
        && script
            .resources
            .as_ref()
            .is_some_and(|r| r.locks.iter().any(|l| l == "project-registry-write"))
    {
        return Ok(false);
    }
    let mut visited = HashSet::new();
    Ok(!all_scripts_are_read_only(catalog, script, &mut visited))
}

fn scalar_to_trimmed_string(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(s) => s.trim().to_owned(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::Array(arr) => arr
            .iter()
            .map(scalar_to_trimmed_string)
            .collect::<Vec<_>>()
            .join("\n"),
        Value::Object(_) => value.to_string(),
    }
}

pub fn validate_inputs(
    script: &ScriptDefinition,
    raw_inputs: Option<&Value>,
) -> Result<BTreeMap<String, String>, String> {
    let known: HashSet<&str> = script.inputs.iter().map(|def| def.id.as_str()).collect();
    let empty_map = Map::new();
    let obj = match raw_inputs {
        None | Some(Value::Null) => &empty_map,
        Some(Value::Object(map)) => map,
        Some(_) => {
            return Err("Les paramètres du script doivent être un objet JSON.".to_owned());
        }
    };

    if let Some(unknown) = obj.keys().find(|k| !known.contains(k.as_str())) {
        return Err(format!(
            "Entrée inconnue pour {} : {unknown}. Utilise « show {} » pour voir les paramètres disponibles.",
            script.id, script.id
        ));
    }

    let mut normalized = BTreeMap::new();
    for def in &script.inputs {
        let value = obj
            .get(&def.id)
            .map(scalar_to_trimmed_string)
            .unwrap_or_default();
        if def.required && value.is_empty() {
            return Err(format!("L’entrée « {} » est obligatoire.", def.label));
        }
        if value.chars().count() > 10_000 {
            return Err(format!("L’entrée « {} » est trop longue.", def.label));
        }
        if !value.is_empty() && def.input_type == "number" {
            let num: f64 = value
                .parse()
                .map_err(|_| format!("L’entrée « {} » doit être un nombre.", def.label))?;
            if !num.is_finite() {
                return Err(format!("L’entrée « {} » doit être un nombre.", def.label));
            }
            if def.integer && num.fract() != 0.0 {
                return Err(format!(
                    "L’entrée « {} » doit être un nombre entier.",
                    def.label
                ));
            }
            if let Some(min) = def.minimum
                && num < min
            {
                return Err(format!(
                    "L’entrée « {} » doit être au moins {min}.",
                    def.label
                ));
            }
            if let Some(max) = def.maximum
                && num > max
            {
                return Err(format!(
                    "L’entrée « {} » doit être au plus {max}.",
                    def.label
                ));
            }
        }
        if !value.is_empty()
            && let Some(ref choices) = def.choices
            && !choices.iter().any(|c| c == &value)
        {
            return Err(format!(
                "Valeur invalide pour « {} ». Choix possibles : {}.",
                def.label,
                choices.join(", ")
            ));
        }
        normalized.insert(def.id.clone(), value);
    }
    Ok(normalized)
}

/// Empreinte SHA-256 déterministe respectant l'ordre exact de déclaration de `script.inputs`
/// (parité stricte avec `JSON.stringify(normalizedInputs)` côté Node).
pub fn inputs_fingerprint(script: &ScriptDefinition, inputs: &BTreeMap<String, String>) -> String {
    let mut parts = Vec::with_capacity(script.inputs.len());
    for def in &script.inputs {
        let k = serde_json::to_string(&def.id).unwrap_or_else(|_| "\"\"".to_owned());
        let v = inputs.get(&def.id).map(String::as_str).unwrap_or("");
        let v_json = serde_json::to_string(v).unwrap_or_else(|_| "\"\"".to_owned());
        parts.push(format!("{k}:{v_json}"));
    }
    let json_text = format!("{{{}}}", parts.join(","));
    format!("{:x}", Sha256::digest(json_text.as_bytes()))
}

pub fn hydrate_executable(token: &str, root: &Path, node_exe: &Path) -> String {
    match token {
        "$node" => node_exe.to_string_lossy().into_owned(),
        "$python_kokoro" => {
            if cfg!(windows) {
                root.join(".venv-kokoro")
                    .join("Scripts")
                    .join("python.exe")
                    .to_string_lossy()
                    .into_owned()
            } else {
                root.join(".venv-kokoro")
                    .join("bin")
                    .join("python")
                    .to_string_lossy()
                    .into_owned()
            }
        }
        other => other.to_owned(),
    }
}

pub fn resolve_command(
    script: &ScriptDefinition,
    values: &BTreeMap<String, String>,
    root: &Path,
    node_exe: &Path,
) -> Result<Option<ResolvedCommand>, String> {
    if matches!(script.script_type.as_str(), "workflow" | "template") {
        return Ok(None);
    }
    let Some(ref cmd) = script.command else {
        return Ok(None);
    };
    if cmd.executable.is_empty() {
        return Ok(None);
    }
    let input_defs: BTreeMap<&str, &ScriptInput> = script
        .inputs
        .iter()
        .map(|def| (def.id.as_str(), def))
        .collect();
    let mut args = Vec::new();
    for token in &cmd.args {
        match token {
            ScriptArgToken::Literal(s) => args.push(s.clone()),
            ScriptArgToken::InputRef { input, flag } => {
                let def = input_defs.get(input.as_str()).ok_or_else(|| {
                    format!("L’entrée « {input} » n’est pas déclarée par {}.", script.id)
                })?;
                let value = values.get(input).map(|s| s.trim()).unwrap_or("");
                if value.is_empty() {
                    if def.required {
                        return Err(format!("L’entrée « {} » est obligatoire.", def.label));
                    }
                    continue;
                }
                if let Some(f) = flag.as_deref().filter(|s| !s.is_empty()) {
                    args.push(f.to_owned());
                }
                args.push(value.to_owned());
            }
        }
    }
    Ok(Some(ResolvedCommand {
        executable: hydrate_executable(&cmd.executable, root, node_exe),
        args,
        cwd: root.to_path_buf(),
    }))
}

pub fn command_preview(script: &ScriptDefinition, root: &Path, node_exe: &Path) -> String {
    if script.script_type == "workflow" {
        return format!("workflow · {} étapes séquentielles", script.steps.len());
    }
    if script.script_type == "template" {
        return script.entrypoint.clone().unwrap_or_default();
    }
    let Some(ref cmd) = script.command else {
        return String::new();
    };
    let mut parts = Vec::with_capacity(cmd.args.len() + 1);
    parts.push(hydrate_executable(&cmd.executable, root, node_exe));
    for token in &cmd.args {
        match token {
            ScriptArgToken::Literal(s) => parts.push(s.clone()),
            ScriptArgToken::InputRef { input, flag } => {
                if let Some(f) = flag.as_deref().filter(|s| !s.is_empty()) {
                    parts.push(format!("{f} <{input}>"));
                } else {
                    parts.push(format!("<{input}>"));
                }
            }
        }
    }
    parts.join(" ")
}

pub fn serialize_script(
    script: &ScriptDefinition,
    root: &Path,
    node_exe: &Path,
    requires_human_approval: Option<bool>,
) -> Value {
    let mut val = serde_json::to_value(script).unwrap_or_else(|_| json!({}));
    if let Some(obj) = val.as_object_mut() {
        obj.remove("command");
        obj.insert(
            "resources".to_owned(),
            serde_json::to_value(resolve_script_resources(script, "")).unwrap_or(Value::Null),
        );
        obj.insert(
            "commandPreview".to_owned(),
            Value::String(command_preview(script, root, node_exe)),
        );
        if let Some(needs) = requires_human_approval {
            obj.insert("requires_human_approval".to_owned(), Value::Bool(needs));
        }
    }
    val
}

pub fn resolve_workflow_step_inputs(
    step: &WorkflowStep,
    child: &ScriptDefinition,
    parent_values: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>, String> {
    let (_, _, step_inputs) = step
        .as_executable()
        .ok_or_else(|| format!("Étape non exécutable pour {}.", child.id))?;
    let child_ids: HashSet<&str> = child.inputs.iter().map(|d| d.id.as_str()).collect();
    let mut child_map = Map::new();
    for def in &child.inputs {
        if let Some(val) = parent_values.get(&def.id) {
            child_map.insert(def.id.clone(), Value::String(val.clone()));
        }
    }
    for (child_input_id, source) in step_inputs {
        if !child_ids.contains(child_input_id.as_str()) {
            return Err(format!(
                "L’entrée « {child_input_id} » n’existe pas dans l’étape {}.",
                child.id
            ));
        }
        if let Some(parent_key) = source.get("input").and_then(Value::as_str) {
            let val = parent_values.get(parent_key).ok_or_else(|| {
                format!(
                    "L’étape {} attend l’entrée parent « {parent_key} », qui n’est pas fournie.",
                    child.id
                )
            })?;
            child_map.insert(child_input_id.clone(), Value::String(val.clone()));
        } else {
            child_map.insert(
                child_input_id.clone(),
                Value::String(scalar_to_trimmed_string(source)),
            );
        }
    }
    validate_inputs(child, Some(&Value::Object(child_map)))
}

pub fn build_command_plan(
    catalog: &[ScriptDefinition],
    script: &ScriptDefinition,
    values: &BTreeMap<String, String>,
    root: &Path,
    node_exe: &Path,
) -> Result<Vec<CommandPlanEntry>, String> {
    fn visit(
        catalog: &[ScriptDefinition],
        current: &ScriptDefinition,
        current_values: &BTreeMap<String, String>,
        root: &Path,
        node_exe: &Path,
        plan: &mut Vec<CommandPlanEntry>,
    ) -> Result<(), String> {
        if current.script_type == "template" {
            plan.push(CommandPlanEntry {
                script_id: current.id.clone(),
                name: current.name.clone(),
                template: Some(current.entrypoint.clone().unwrap_or_default()),
                risk: None,
                resources: None,
                executable: None,
                args: None,
            });
            return Ok(());
        }
        if current.script_type == "workflow" {
            for step in &current.steps {
                let (script_id, _, _) = step.as_executable().ok_or_else(|| {
                    format!(
                        "Le workflow {} contient une étape non exécutable : « {} ».",
                        current.id,
                        step.display_label()
                    )
                })?;
                let child = find_script(catalog, script_id)
                    .ok_or_else(|| format!("Étape inconnue : {script_id}."))?;
                let child_values = resolve_workflow_step_inputs(step, child, current_values)?;
                visit(catalog, child, &child_values, root, node_exe, plan)?;
            }
            return Ok(());
        }
        let command = resolve_command(current, current_values, root, node_exe)?
            .ok_or_else(|| format!("Le script {} ne possède pas de commande exécutable.", current.id))?;
        plan.push(CommandPlanEntry {
            script_id: current.id.clone(),
            name: current.name.clone(),
            template: None,
            risk: Some(current.risk.clone()),
            resources: Some(resolve_script_resources(current, "")),
            executable: Some(command.executable),
            args: Some(command.args),
        });
        Ok(())
    }

    let mut plan = Vec::new();
    visit(catalog, script, values, root, node_exe, &mut plan)?;
    Ok(plan)
}
