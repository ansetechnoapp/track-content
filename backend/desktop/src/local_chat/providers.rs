//! Détection locale des 3 abonnements CLI (`Claude Code`, `Codex`, `Antigravity agy.exe`)
//! et catalogue unifié des modèles (0 € d'API payante au token).
//!
//! Règles terrain Windows validées (Lot A) :
//! - Sonde rapide `< 2 ms` purement disque (aucun sous-processus au démarrage ni dans `connections.status`).
//! - Élection par `mtime` le plus récent pour `agy.exe` (`%LOCALAPPDATA%\agy\bin\agy.exe` 1.6.5 > `.gemini\bin` 1.5.2),
//!   `codex.exe` (`%LOCALAPPDATA%\Programs\OpenAI\Codex\bin\codex.exe` 0.180.0 > pnpm 0.104.0) et `claude.exe`.
//! - Jamais de repli sur `gemini.exe` (shim Bun souvent cassé) ni `--bare`.

use super::store::CachedProviderMeta;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

pub const PROVIDER_CLAUDE: &str = "claude_code";
pub const PROVIDER_CODEX: &str = "codex_cli";
pub const PROVIDER_ANTIGRAVITY: &str = "antigravity_cli";

pub const ALL_PROVIDER_IDS: &[&str] = &[
    PROVIDER_CLAUDE,
    PROVIDER_CODEX,
    PROVIDER_ANTIGRAVITY,
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatModelSpec {
    pub provider_id: String,
    pub provider_label: String,
    pub model_id: String,
    pub display_name: String,
    pub description: String,
    pub context_label: String,
    pub supports_effort: bool,
    pub default_effort: String,
    pub discovered: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalProviderProbe {
    pub provider_id: String,
    pub label: String,
    pub short_label: String,
    pub installed: bool,
    pub ready: bool,
    pub status_label: String,
    pub binary_path: Option<String>,
    pub version: Option<String>,
    pub subscription_note: String,
    pub install_hint: String,
    pub models: Vec<ChatModelSpec>,
}

pub(crate) fn user_home_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
}

fn local_app_data_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
}

fn roaming_app_data_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
}

pub(crate) fn file_mtime_ms(path: &Path) -> Option<i64> {
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() {
        return None;
    }
    let modified = meta.modified().ok()?;
    let ms = modified.duration_since(UNIX_EPOCH).ok()?.as_millis();
    Some(ms.min(i64::MAX as u128) as i64)
}

fn collect_in_path(names: &[&str]) -> Vec<PathBuf> {
    let Some(raw_path) = std::env::var_os("PATH") else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for dir in std::env::split_paths(&raw_path) {
        for name in names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                found.push(candidate);
            }
        }
    }
    found
}

fn find_in_path(names: &[&str]) -> Option<PathBuf> {
    collect_in_path(names).into_iter().next()
}

/// Élit parmi les fichiers existants celui dont le `mtime` est le plus récent
/// (à `mtime` égal, conserve l'ordre prioritaire initial).
pub(crate) fn pick_newest_binary(candidates: Vec<PathBuf>) -> Option<PathBuf> {
    let mut seen = HashSet::new();
    let mut best: Option<(i64, usize, PathBuf)> = None;
    for (idx, cand) in candidates.into_iter().enumerate() {
        if !cand.is_file() {
            continue;
        }
        let key = cand
            .canonicalize()
            .unwrap_or_else(|_| cand.clone())
            .to_string_lossy()
            .to_ascii_lowercase();
        if !seen.insert(key) {
            continue;
        }
        let mtime = file_mtime_ms(&cand).unwrap_or(0);
        let replace = match best {
            None => true,
            Some((best_mtime, best_idx, _)) => {
                mtime > best_mtime || (mtime == best_mtime && idx < best_idx)
            }
        };
        if replace {
            best = Some((mtime, idx, cand));
        }
    }
    best.map(|(_, _, p)| p)
}

/// Résout `claude.exe` natif en élisant le binaire le plus récent (`PATH` + `~/.local/bin`).
pub fn resolve_claude_binary() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(home) = user_home_dir() {
        candidates.push(home.join(".local").join("bin").join("claude.exe"));
    }
    candidates.extend(collect_in_path(&["claude.exe", "claude"]));
    pick_newest_binary(candidates)
}

/// Collecte les binaires Rust natifs `codex.exe` dans les dossiers vendor npm/pnpm
/// pour éviter l'empilement `cmd.exe -> node.exe -> codex.exe`.
fn collect_codex_native_vendor_exes() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(local) = local_app_data_dir() {
        roots.push(local.join("pnpm").join("global"));
        roots.push(local.join("pnpm"));
    }
    if let Some(roaming) = roaming_app_data_dir() {
        roots.push(roaming.join("npm").join("node_modules"));
    }
    let rel_candidates = [
        "@openai/codex/node_modules/@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc/codex/codex.exe",
        "@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc/codex/codex.exe",
    ];
    let pnpm_pkg_candidates = [
        "node_modules/@openai/codex/vendor/x86_64-pc-windows-msvc/codex/codex.exe",
        "node_modules/@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc/codex/codex.exe",
    ];
    let mut found = Vec::new();
    for root in &roots {
        for rel in &rel_candidates {
            let candidate = root.join(rel);
            if candidate.is_file() {
                found.push(candidate);
            }
        }
        if let Ok(entries) = fs::read_dir(root) {
            for entry in entries.flatten() {
                let entry_path = entry.path();
                let nm = entry_path.join("node_modules");
                if nm.is_dir() {
                    for rel in &rel_candidates {
                        let direct = nm.join(rel);
                        if direct.is_file() {
                            found.push(direct);
                        }
                    }
                }
                for pnpm_store in [entry_path.join(".pnpm"), nm.join(".pnpm")] {
                    let Ok(pkgs) = fs::read_dir(&pnpm_store) else {
                        continue;
                    };
                    for pkg in pkgs.flatten() {
                        let name = pkg.file_name().to_string_lossy().to_ascii_lowercase();
                        if !name.contains("codex") {
                            continue;
                        }
                        for rel in &pnpm_pkg_candidates {
                            let cand = pkg.path().join(rel);
                            if cand.is_file() {
                                found.push(cand);
                            }
                        }
                    }
                }
            }
        }
    }
    found
}

/// Résout `codex` en élisant le binaire natif `.exe` le plus récent
/// (`%LOCALAPPDATA%\Programs\OpenAI\Codex\bin\codex.exe` 0.180.0, `PATH`, puis vendor pnpm/npm),
/// avec repli sur les wrappers `.cmd` uniquement si aucun `.exe` natif n'existe.
pub fn resolve_codex_binary() -> Option<PathBuf> {
    let mut native_candidates = Vec::new();
    if let Some(local) = local_app_data_dir() {
        native_candidates.push(
            local
                .join("Programs")
                .join("OpenAI")
                .join("Codex")
                .join("bin")
                .join("codex.exe"),
        );
    }
    native_candidates.extend(collect_in_path(&["codex.exe", "codex"]));
    native_candidates.extend(collect_codex_native_vendor_exes());
    if let Some(newest) = pick_newest_binary(native_candidates) {
        return Some(newest);
    }
    find_in_path(&["codex.CMD", "codex.cmd"])
}

/// Résout `agy.exe` d'Antigravity en élisant le binaire le plus récent
/// (`%LOCALAPPDATA%\agy\bin\agy.exe` 1.6.5, `PATH`, `~/.gemini/bin/agy.exe`, `Programs/...`).
/// Ne retombe JAMAIS sur `gemini.exe` (shim Bun souvent cassé).
pub fn resolve_antigravity_binary() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(local) = local_app_data_dir() {
        candidates.push(local.join("agy").join("bin").join("agy.exe"));
    }
    candidates.extend(collect_in_path(&["agy.exe", "antigravity.exe", "agy"]));
    if let Some(home) = user_home_dir() {
        candidates.push(home.join(".gemini").join("bin").join("agy.exe"));
    }
    if let Some(local) = local_app_data_dir() {
        for rel in [
            "Programs/Antigravity/bin/agy.exe",
            "Programs/Antigravity IDE/bin/agy.exe",
        ] {
            candidates.push(local.join(rel));
        }
    }
    pick_newest_binary(candidates)
}

fn read_agy_version_fast(binary: &Path) -> Option<String> {
    let version_file = binary.parent()?.join("agy.version.json");
    let raw = fs::read_to_string(version_file).ok()?;
    let val: serde_json::Value = serde_json::from_str(&raw).ok()?;
    val.get("version")
        .or_else(|| val.get("agyVersion"))
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

/// Extrait le numéro de version semver (ex. `2.1.358`) d'une chaîne `--version`.
pub fn extract_semver_token(raw: &str) -> Option<String> {
    for token in raw.split(|c: char| c.is_whitespace() || matches!(c, '(' | ')' | ',' | ';')) {
        let clean = token.trim_start_matches('v').trim();
        let parts: Vec<&str> = clean.split('.').collect();
        if parts.len() >= 2
            && parts.iter().all(|p| {
                !p.is_empty() && p.chars().all(|c| c.is_ascii_digit())
            })
        {
            return Some(clean.to_owned());
        }
    }
    None
}

/// Retourne la version courante de `claude.exe` pour le `User-Agent` OAuth (fallback `"2.1"`).
pub fn claude_user_agent_version(cached_meta: Option<&CachedProviderMeta>) -> String {
    cached_meta
        .and_then(|m| m.version.as_deref())
        .and_then(extract_semver_token)
        .unwrap_or_else(|| "2.1".to_owned())
}

fn cached_version_if_fresh(
    bin: Option<&Path>,
    meta: Option<&CachedProviderMeta>,
) -> Option<String> {
    let meta = meta?;
    let ver = meta.version.as_deref()?.trim();
    if ver.is_empty() {
        return None;
    }
    let Some(bin_path) = bin else {
        return Some(ver.to_owned());
    };
    let current_path = bin_path.to_string_lossy();
    let current_mtime = file_mtime_ms(bin_path);
    match (&meta.binary_path, meta.binary_mtime_ms) {
        (Some(saved_path), Some(saved_mtime)) => {
            if saved_path.eq_ignore_ascii_case(&current_path) && current_mtime == Some(saved_mtime)
            {
                Some(ver.to_owned())
            } else {
                None
            }
        }
        (Some(saved_path), None) => saved_path
            .eq_ignore_ascii_case(&current_path)
            .then(|| ver.to_owned()),
        (None, _) => Some(ver.to_owned()),
    }
}

/// Lit passivement le modèle configuré dans `~/.codex/config.toml` (0 sous-processus).
fn read_codex_configured_model() -> Option<String> {
    let path = user_home_dir()?.join(".codex").join("config.toml");
    let raw = fs::read_to_string(path).ok()?;
    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("model") {
            let rest = rest.trim_start();
            if let Some(rhs) = rest.strip_prefix('=') {
                let val = rhs.trim().trim_matches('"').trim_matches('\'').trim();
                if !val.is_empty() && val.len() <= 80 {
                    return Some(val.to_owned());
                }
            }
        }
    }
    None
}

/// Lit passivement la fenêtre de contexte (`context_window`) d'un modèle Codex depuis
/// `~/.codex/models_cache.json` (`< 1 ms`, 0 sous-processus).
pub fn read_codex_model_context_window(model_id: &str) -> Option<u64> {
    let path = user_home_dir()?.join(".codex").join("models_cache.json");
    let raw = fs::read_to_string(path).ok()?;
    let val: serde_json::Value = serde_json::from_str(&raw).ok()?;
    let models = val.get("models").and_then(serde_json::Value::as_array)?;
    let needle = model_id.trim().to_ascii_lowercase();
    let mut fallback_window = None;
    for item in models {
        let cw = item
            .get("context_window")
            .and_then(serde_json::Value::as_u64)
            .filter(|v| *v > 0);
        if fallback_window.is_none() {
            fallback_window = cw;
        }
        let slug = item
            .get("slug")
            .or_else(|| item.get("id"))
            .or_else(|| item.get("model"))
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        if !needle.is_empty() && slug == needle && cw.is_some() {
            return cw;
        }
    }
    fallback_window
}

fn make_model(
    provider_id: &str,
    provider_label: &str,
    model_id: &str,
    display_name: &str,
    description: &str,
    context_label: &str,
    default_effort: &str,
    discovered: bool,
) -> ChatModelSpec {
    ChatModelSpec {
        provider_id: provider_id.to_owned(),
        provider_label: provider_label.to_owned(),
        model_id: model_id.to_owned(),
        display_name: display_name.to_owned(),
        description: description.to_owned(),
        context_label: context_label.to_owned(),
        supports_effort: true,
        default_effort: default_effort.to_owned(),
        discovered,
    }
}

pub fn default_model_id_for(provider_id: &str) -> String {
    match provider_id {
        PROVIDER_CLAUDE => "sonnet".to_owned(),
        PROVIDER_CODEX => read_codex_configured_model().unwrap_or_else(|| "gpt-5.4".to_owned()),
        PROVIDER_ANTIGRAVITY => "gemini-4-neon-medium".to_owned(),
        _ => "sonnet".to_owned(),
    }
}

pub fn provider_display_label(provider_id: &str) -> &'static str {
    match provider_id {
        PROVIDER_CLAUDE => "Claude Code",
        PROVIDER_CODEX => "Codex CLI",
        PROVIDER_ANTIGRAVITY => "Antigravity (agy)",
        _ => "Abonnement CLI",
    }
}

pub fn curated_models_for(provider_id: &str) -> Vec<ChatModelSpec> {
    match provider_id {
        PROVIDER_CLAUDE => vec![
            make_model(
                PROVIDER_CLAUDE,
                "Claude Code",
                "sonnet",
                "Claude Sonnet (Abonnement)",
                "Rapide et équilibré pour script, montage et retouches quotidiennes",
                "200k",
                "medium",
                false,
            ),
            make_model(
                PROVIDER_CLAUDE,
                "Claude Code",
                "opus",
                "Claude Opus (Abonnement)",
                "Raisonnement créatif et direction éditoriale approfondie",
                "200k",
                "high",
                false,
            ),
            make_model(
                PROVIDER_CLAUDE,
                "Claude Code",
                "haiku",
                "Claude Haiku (Abonnement)",
                "Réponses instantanées pour questions rapides et vérifications",
                "200k",
                "low",
                false,
            ),
        ],
        PROVIDER_CODEX => {
            let mut list = Vec::new();
            let cw_label = read_codex_model_context_window("")
                .map(|cw| format!("{}k", cw / 1_000))
                .unwrap_or_else(|| "272k".to_owned());
            if let Some(cfg_model) = read_codex_configured_model() {
                list.push(make_model(
                    PROVIDER_CODEX,
                    "Codex",
                    &cfg_model,
                    &format!("{cfg_model} (Configuré)"),
                    "Modèle par défaut détecté dans ~/.codex/config.toml",
                    &cw_label,
                    "medium",
                    true,
                ));
            }
            for (id, name, desc, eff) in [
                (
                    "gpt-5.4",
                    "GPT-5.4 (Codex)",
                    "Polyvalent haute précision pour planification et code LiveScene",
                    "medium",
                ),
                (
                    "gpt-5.3-codex",
                    "GPT-5.3 Codex",
                    "Spécialisé code HTML/GSAP/SVG et automatisation Studio",
                    "high",
                ),
                (
                    "gpt-5.1-codex-mini",
                    "GPT-5.1 Codex Mini",
                    "Très rapide pour ajustements ciblés et diagnostics",
                    "low",
                ),
            ] {
                if !list.iter().any(|m| m.model_id == id) {
                    list.push(make_model(
                        PROVIDER_CODEX,
                        "Codex",
                        id,
                        name,
                        desc,
                        &cw_label,
                        eff,
                        false,
                    ));
                }
            }
            list
        }
        PROVIDER_ANTIGRAVITY => vec![
            make_model(
                PROVIDER_ANTIGRAVITY,
                "Antigravity",
                "gemini-4-neon-medium",
                "Gemini 4 Neon (Antigravity)",
                "Modèle principal multimodal rapide sur abonnement Antigravity",
                "1M",
                "medium",
                false,
            ),
            make_model(
                PROVIDER_ANTIGRAVITY,
                "Antigravity",
                "gemini-4-carbon-high",
                "Gemini 4 Carbon (Antigravity)",
                "Analyse approfondie, recherche visuelle et planification longue",
                "1M",
                "high",
                false,
            ),
            make_model(
                PROVIDER_ANTIGRAVITY,
                "Antigravity",
                "gemini-4-hydrogen-low",
                "Gemini 4 Hydrogen (Antigravity)",
                "Exécution rapide pour tâches légères du Studio",
                "1M",
                "low",
                false,
            ),
        ],
        _ => Vec::new(),
    }
}

/// Sonde rapide `< 2 ms` purement disque (0 sous-processus, sûre pour `connections.status`).
pub fn probe_all_fast(
    cached_models: &HashMap<String, CachedProviderMeta>,
) -> Vec<LocalProviderProbe> {
    let claude_bin = resolve_claude_binary();
    let codex_bin = resolve_codex_binary();
    let agy_bin = resolve_antigravity_binary();

    let merge_models = |pid: &str| -> Vec<ChatModelSpec> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        if let Some(meta) = cached_models.get(pid) {
            for m in &meta.models {
                if m.model_id.eq_ignore_ascii_case("fetching") {
                    continue;
                }
                if seen.insert(m.model_id.clone()) {
                    out.push(m.clone());
                }
            }
        }
        for m in curated_models_for(pid) {
            if seen.insert(m.model_id.clone()) {
                out.push(m);
            }
        }
        out
    };

    let claude_ver = cached_version_if_fresh(
        claude_bin.as_deref(),
        cached_models.get(PROVIDER_CLAUDE),
    );
    let codex_ver = cached_version_if_fresh(
        codex_bin.as_deref(),
        cached_models.get(PROVIDER_CODEX),
    );
    let agy_ver = agy_bin
        .as_deref()
        .and_then(read_agy_version_fast)
        .or_else(|| {
            cached_version_if_fresh(
                agy_bin.as_deref(),
                cached_models.get(PROVIDER_ANTIGRAVITY),
            )
        });

    vec![
        LocalProviderProbe {
            provider_id: PROVIDER_CLAUDE.to_owned(),
            label: "Claude Code".to_owned(),
            short_label: "Claude".to_owned(),
            installed: claude_bin.is_some(),
            ready: claude_bin.is_some(),
            status_label: if claude_bin.is_some() {
                "Abonnement prêt".to_owned()
            } else {
                "CLI non détecté".to_owned()
            },
            binary_path: claude_bin.map(|p| p.to_string_lossy().into_owned()),
            version: claude_ver,
            subscription_note: "Utilise votre abonnement Claude Code local (OAuth / Keychain, 0 € API)."
                .to_owned(),
            install_hint: "Installer Claude Code (`claude`) puis lancer `claude login` une fois."
                .to_owned(),
            models: merge_models(PROVIDER_CLAUDE),
        },
        LocalProviderProbe {
            provider_id: PROVIDER_CODEX.to_owned(),
            label: "Codex CLI".to_owned(),
            short_label: "Codex".to_owned(),
            installed: codex_bin.is_some(),
            ready: codex_bin.is_some(),
            status_label: if codex_bin.is_some() {
                "Abonnement prêt".to_owned()
            } else {
                "CLI non détecté".to_owned()
            },
            binary_path: codex_bin.map(|p| p.to_string_lossy().into_owned()),
            version: codex_ver,
            subscription_note: "Utilise votre abonnement Codex local (0 € API).".to_owned(),
            install_hint: "Installer Codex CLI puis lancer `codex login` une fois.".to_owned(),
            models: merge_models(PROVIDER_CODEX),
        },
        LocalProviderProbe {
            provider_id: PROVIDER_ANTIGRAVITY.to_owned(),
            label: "Antigravity (agy)".to_owned(),
            short_label: "Antigravity".to_owned(),
            installed: agy_bin.is_some(),
            ready: agy_bin.is_some(),
            status_label: if agy_bin.is_some() {
                "Abonnement prêt".to_owned()
            } else {
                "CLI non détecté".to_owned()
            },
            binary_path: agy_bin.map(|p| p.to_string_lossy().into_owned()),
            version: agy_ver,
            subscription_note: "Utilise votre abonnement Antigravity local via agy.exe (0 € API)."
                .to_owned(),
            install_hint: "Installer Antigravity CLI (`%LOCALAPPDATA%\\agy\\bin\\agy.exe`) et se connecter."
                .to_owned(),
            models: merge_models(PROVIDER_ANTIGRAVITY),
        },
    ]
}

/// Parse la sortie texte ou JSON de `agy.exe models` pour découvrir dynamiquement
/// les modèles accessibles par l'abonnement Antigravity (filtre les lignes de statut).
pub fn parse_agy_models_output(raw: &str) -> Vec<ChatModelSpec> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    if let Ok(json_val) = serde_json::from_str::<serde_json::Value>(trimmed) {
        let items = json_val
            .as_array()
            .or_else(|| json_val.get("models").and_then(serde_json::Value::as_array));
        if let Some(arr) = items {
            for item in arr {
                let id = item
                    .get("id")
                    .or_else(|| item.get("model"))
                    .or_else(|| item.get("name"))
                    .and_then(serde_json::Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty());
                if let Some(model_id) = id
                    && seen.insert(model_id.to_owned())
                {
                    let display = item
                        .get("displayName")
                        .or_else(|| item.get("label"))
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or(model_id);
                    let desc = item
                        .get("description")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or("Modèle détecté dynamiquement sur votre abonnement Antigravity");
                    out.push(make_model(
                        PROVIDER_ANTIGRAVITY,
                        "Antigravity",
                        model_id,
                        display,
                        desc,
                        "1M",
                        "medium",
                        true,
                    ));
                }
            }
            if !out.is_empty() {
                return out;
            }
        }
    }

    for line in trimmed.lines() {
        let clean = line
            .trim()
            .trim_start_matches(['-', '*', '•', '▸'])
            .trim();
        let low = clean.to_ascii_lowercase();
        if clean.is_empty()
            || low.starts_with("available")
            || low.starts_with("model")
            || low.starts_with("fetching")
            || low.starts_with("loading")
            || low.starts_with("checking")
            || low.starts_with("warning")
            || low.starts_with("error")
            || clean.ends_with("...")
            || clean.starts_with('─')
            || clean.starts_with('=')
        {
            continue;
        }
        let first_token = clean.split_whitespace().next().unwrap_or("");
        let looks_like_id = first_token.len() >= 3
            && first_token
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/'))
            && (first_token.contains('-')
                || first_token.contains('_')
                || first_token.contains('.')
                || first_token.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()));
        if looks_like_id && seen.insert(first_token.to_owned()) {
            let rest = clean[first_token.len()..].trim();
            let display = if rest.is_empty() {
                first_token.to_owned()
            } else {
                format!("{first_token} — {}", rest.chars().take(48).collect::<String>())
            };
            out.push(make_model(
                PROVIDER_ANTIGRAVITY,
                "Antigravity",
                first_token,
                &display,
                "Modèle détecté dynamiquement via agy.exe models",
                "1M",
                "medium",
                true,
            ));
        }
    }
    out
}

pub(crate) fn probe_binary_version_blocking(bin: &Path) -> Option<String> {
    let out = build_binary_command(bin, &["--version"]).output().ok()?;
    out.status.success().then(|| {
        let raw = String::from_utf8_lossy(&out.stdout);
        raw.lines().next().unwrap_or("").trim().to_owned()
    }).filter(|s| !s.is_empty())
}

/// Rafraîchit en arrière-plan version + modèles dynamiques (`agy.exe models`, `--version`)
/// via `system_command::background_command` (zéro fenêtre console).
pub fn refresh_provider_metadata_blocking(
    provider_id: &str,
) -> (Option<String>, Option<String>, Option<i64>, Vec<ChatModelSpec>) {
    match provider_id {
        PROVIDER_CLAUDE => {
            let bin = resolve_claude_binary();
            let path_str = bin.as_ref().map(|p| p.to_string_lossy().into_owned());
            let mtime = bin.as_deref().and_then(file_mtime_ms);
            let ver = bin.as_deref().and_then(probe_binary_version_blocking);
            (ver, path_str, mtime, curated_models_for(PROVIDER_CLAUDE))
        }
        PROVIDER_CODEX => {
            let bin = resolve_codex_binary();
            let path_str = bin.as_ref().map(|p| p.to_string_lossy().into_owned());
            let mtime = bin.as_deref().and_then(file_mtime_ms);
            let ver = bin.as_deref().and_then(probe_binary_version_blocking);
            (ver, path_str, mtime, curated_models_for(PROVIDER_CODEX))
        }
        PROVIDER_ANTIGRAVITY => {
            let Some(bin) = resolve_antigravity_binary() else {
                return (None, None, None, curated_models_for(PROVIDER_ANTIGRAVITY));
            };
            let path_str = Some(bin.to_string_lossy().into_owned());
            let mtime = file_mtime_ms(&bin);
            let ver = read_agy_version_fast(&bin)
                .or_else(|| probe_binary_version_blocking(&bin));
            let discovered = crate::system_command::background_command(&bin)
                .arg("models")
                .output()
                .ok()
                .filter(|out| out.status.success())
                .map(|out| parse_agy_models_output(&String::from_utf8_lossy(&out.stdout)))
                .unwrap_or_default();
            let models = if discovered.is_empty() {
                curated_models_for(PROVIDER_ANTIGRAVITY)
            } else {
                discovered
            };
            (ver, path_str, mtime, models)
        }
        _ => (None, None, None, Vec::new()),
    }
}

/// Construit une `Command` sans fenêtre console pour un exécutable `.exe` ou wrapper `.cmd`.
pub fn build_binary_command(binary: &Path, args: &[&str]) -> std::process::Command {
    let is_cmd = binary
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("cmd") || e.eq_ignore_ascii_case("bat"));
    if is_cmd && cfg!(windows) {
        let mut cmd = crate::system_command::background_command("cmd.exe");
        cmd.arg("/C").arg(binary);
        cmd.args(args);
        cmd
    } else {
        let mut cmd = crate::system_command::background_command(binary);
        cmd.args(args);
        cmd
    }
}
