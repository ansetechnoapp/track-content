//! Runtime paths and local endpoints that vary by Git worktree.
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

const DEFAULT_PORTS: [u16; 4] = [3100, 8788, 8789, 8790];
const PORT_KEYS: [&str; 4] = [
    "TRACK_APP_PORT",
    "TRACK_VIDEO_PORT",
    "TRACK_SPEECH_PORT",
    "PROJECT_DOSSIER_PORT",
];
const DEFAULT_DESKTOP_RELATIVE: &str = ".track-content/TrackContent/Desktop";
const HYPERFRAMES_PORT_FIRST: u32 = 13002;
const HYPERFRAMES_PORT_LAST: u32 = 23001;

#[derive(Clone)]
struct CheckoutContext {
    root: PathBuf,
    worktrees: Vec<PathBuf>,
    has_git_metadata: bool,
}

struct PortProfile {
    root: PathBuf,
    ports: [u16; 4],
    hyperframes_offset: u16,
}

fn manifest_root() -> Option<PathBuf> {
    // Repository root (holds `.git`, `templates-hub/`, `tools/`): two levels above
    // the desktop workspace, as before the crate split.
    crate::workspace_root()
        .parent()?
        .parent()
        .map(Path::to_path_buf)
}

fn parse_worktree_paths(output: &str) -> Vec<PathBuf> {
    let mut entries = Vec::new();
    let mut current: Option<(PathBuf, bool)> = None;
    for line in output.lines() {
        if let Some(path) = line.strip_prefix("worktree ") {
            if let Some(entry) = current.take() {
                entries.push(entry);
            }
            current = Some((PathBuf::from(path), false));
        } else if line.starts_with("prunable ")
            && let Some(entry) = current.as_mut()
        {
            entry.1 = true;
        }
    }
    if let Some(entry) = current {
        entries.push(entry);
    }
    entries
        .into_iter()
        .filter_map(|(path, prunable)| (!prunable && path.exists()).then_some(path))
        .collect()
}

fn checkout_context() -> Result<CheckoutContext, String> {
    static CHECKOUT: OnceLock<Result<CheckoutContext, String>> = OnceLock::new();
    CHECKOUT.get_or_init(read_checkout_context).clone()
}

fn git_command() -> Command {
    crate::system_command::background_command("git")
}

fn read_checkout_context() -> Result<CheckoutContext, String> {
    let manifest = manifest_root().ok_or("Impossible de localiser la racine Track Content.")?;
    let has_git_metadata = manifest.join(".git").exists();
    if !has_git_metadata {
        // Packaged installations omit .git and behave as a single checkout.
        return Ok(CheckoutContext {
            root: manifest.clone(),
            worktrees: vec![manifest],
            has_git_metadata: false,
        });
    }

    let root_output = git_command()
        .args([
            "-C",
            manifest.to_str().ok_or("Chemin du dépôt invalide.")?,
            "rev-parse",
            "--show-toplevel",
        ])
        .output()
        .map_err(|error| format!("Git est requis pour identifier ce worktree : {error}"))?;
    if !root_output.status.success() {
        return Err("Git n’a pas pu identifier la racine de ce worktree.".to_owned());
    }
    let root_text = String::from_utf8(root_output.stdout)
        .map_err(|_| "Git a renvoyé un chemin de worktree invalide.".to_owned())?;
    let root = PathBuf::from(root_text.trim());

    let worktrees_output = git_command()
        .args([
            "-C",
            root.to_str().ok_or("Chemin du dépôt invalide.")?,
            "worktree",
            "list",
            "--porcelain",
        ])
        .output()
        .map_err(|error| {
            format!("Git est requis pour vérifier les ports des worktrees : {error}")
        })?;
    if !worktrees_output.status.success() {
        return Err("Git n’a pas pu lister les worktrees pour vérifier les ports.".to_owned());
    }
    let worktrees_text = String::from_utf8(worktrees_output.stdout)
        .map_err(|_| "Git a renvoyé une liste de worktrees invalide.".to_owned())?;
    let mut worktrees = parse_worktree_paths(&worktrees_text);
    if !worktrees.iter().any(|path| same_path(path, &root)) {
        worktrees.push(root.clone());
    }
    if worktrees.is_empty() {
        return Err("Aucun worktree Git actif n’a pu être identifié.".to_owned());
    }
    Ok(CheckoutContext {
        root,
        worktrees,
        has_git_metadata,
    })
}

fn parse_env_file_value(root: &Path, key: &str) -> Option<String> {
    let contents = std::fs::read_to_string(root.join(".env")).ok()?;
    contents.lines().find_map(|line| {
        let line = line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with('#') {
            return None;
        }
        let line = line.strip_prefix("export ").unwrap_or(line);
        let (name, value) = line.split_once('=')?;
        if name.trim() != key {
            return None;
        }
        let value = value.trim();
        let value = if value.len() >= 2
            && ((value.starts_with('"') && value.ends_with('"'))
                || (value.starts_with('\'') && value.ends_with('\'')))
        {
            &value[1..value.len() - 1]
        } else {
            value
                .split_once(" #")
                .map_or(value, |(value, _)| value)
                .trim()
        };
        Some(value.to_owned())
    })
}

fn setting_in(root: &Path, key: &str, use_process_environment: bool) -> Option<String> {
    parse_env_file_value(root, key).or_else(|| {
        use_process_environment
            .then(|| std::env::var(key).ok())
            .flatten()
    })
}

fn setting(key: &str) -> Option<String> {
    let context = checkout_context().ok()?;
    setting_in(&context.root, key, true)
}

fn normalized(path: &Path) -> String {
    let mut value = path.to_string_lossy().replace('/', "\\");
    if let Some(without_prefix) = value.strip_prefix("\\\\?\\") {
        value = without_prefix.to_owned();
    }
    let value = value.trim_end_matches('\\');
    if cfg!(windows) {
        value.to_lowercase()
    } else {
        value.to_owned()
    }
}

fn same_path(left: &Path, right: &Path) -> bool {
    normalized(left) == normalized(right)
}

pub fn primary_root() -> Result<PathBuf, String> {
    checkout_context()?
        .worktrees
        .into_iter()
        .next()
        .ok_or("Le worktree principal est introuvable.".to_owned())
}

pub fn is_primary_worktree() -> bool {
    let Ok(context) = checkout_context() else {
        return false;
    };
    context
        .worktrees
        .first()
        .is_some_and(|primary| same_path(&context.root, primary))
}

pub fn worktree_id() -> Option<String> {
    let context = checkout_context().ok()?;
    if !context.has_git_metadata {
        return None;
    }
    let normalized_root = normalized(&context.root);
    let mut hash = 0xcbf29ce484222325_u64;
    for byte in normalized_root.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    Some(format!("{hash:016x}"))
}

fn parse_port(raw: &str, key: &str) -> Result<u16, String> {
    raw.parse::<u16>()
        .ok()
        .filter(|port| *port > 0)
        .ok_or_else(|| {
            format!("{key} doit être un port entier entre 1 et 65535 dans le .env racine.")
        })
}

fn parse_offset(raw: &str) -> Result<u16, String> {
    let offset = raw.parse::<u16>().map_err(|_| {
        "TRACK_HYPERFRAMES_PORT_OFFSET doit être 0, 10000, 20000, 30000 ou 40000 dans .env."
            .to_owned()
    })?;
    if offset > 40000 || offset % 10000 != 0 {
        return Err(
            "TRACK_HYPERFRAMES_PORT_OFFSET doit être 0, 10000, 20000, 30000 ou 40000.".to_owned(),
        );
    }
    Ok(offset)
}

fn read_profile(
    root: &Path,
    is_primary: bool,
    is_current: bool,
) -> Result<Option<PortProfile>, String> {
    let file_values = PORT_KEYS.map(|key| setting_in(root, key, false));
    let file_configured_count = file_values.iter().filter(|value| value.is_some()).count();
    let use_process_environment = is_current && is_primary;
    let values = PORT_KEYS.map(|key| setting_in(root, key, use_process_environment));
    let configured_count = file_configured_count;
    let offset_value = setting_in(
        root,
        "TRACK_HYPERFRAMES_PORT_OFFSET",
        use_process_environment,
    );

    if is_current && !is_primary {
        let missing: Vec<&str> = PORT_KEYS
            .iter()
            .zip(file_values.iter())
            .filter_map(|(key, value)| value.is_none().then_some(*key))
            .chain(
                parse_env_file_value(root, "TRACK_HYPERFRAMES_PORT_OFFSET")
                    .is_none()
                    .then_some("TRACK_HYPERFRAMES_PORT_OFFSET"),
            )
            .collect();
        if !missing.is_empty() {
            return Err(format!(
                "Ce worktree secondaire doit définir dans son .env racine : {}.",
                missing.join(", ")
            ));
        }
    }

    if !is_primary && !is_current && configured_count != PORT_KEYS.len() {
        return Ok(None);
    }
    if !is_primary
        && !is_current
        && parse_env_file_value(root, "TRACK_HYPERFRAMES_PORT_OFFSET").is_none()
    {
        return Ok(None);
    }
    if is_primary && configured_count > 0 && configured_count != PORT_KEYS.len() {
        return Err(format!(
            "Le profil de ports dans {} est incomplet; renseigne les quatre ports ensemble.",
            root.join(".env").display()
        ));
    }

    let mut ports = DEFAULT_PORTS;
    if configured_count > 0 {
        for (index, key) in PORT_KEYS.iter().enumerate() {
            if let Some(raw) = values[index].as_deref() {
                ports[index] = parse_port(raw, key)?;
            } else if !is_primary {
                return Err(format!(
                    "{key} manque dans {}.",
                    root.join(".env").display()
                ));
            }
        }
    } else if is_primary {
        for (index, key) in PORT_KEYS.iter().enumerate() {
            if let Some(raw) = values[index].as_deref() {
                ports[index] = parse_port(raw, key)?;
            }
        }
    }
    if ports
        .iter()
        .copied()
        .collect::<std::collections::HashSet<_>>()
        .len()
        != ports.len()
    {
        return Err(format!(
            "Les quatre ports doivent être distincts dans {}.",
            root.join(".env").display()
        ));
    }
    let offset = match offset_value {
        Some(raw) => parse_offset(&raw)?,
        None if is_primary => 0,
        None if is_current => {
            return Err("TRACK_HYPERFRAMES_PORT_OFFSET manque dans le .env racine.".to_owned());
        }
        None => 0,
    };
    if is_current && !is_primary && offset == 0 {
        return Err("Un worktree secondaire doit avoir son propre TRACK_HYPERFRAMES_PORT_OFFSET dans son .env.".to_owned());
    }
    Ok(Some(PortProfile {
        root: root.to_path_buf(),
        ports,
        hyperframes_offset: offset,
    }))
}

fn profile_hyperframes_range(profile: &PortProfile) -> (u32, u32) {
    let offset = u32::from(profile.hyperframes_offset);
    (
        HYPERFRAMES_PORT_FIRST + offset,
        HYPERFRAMES_PORT_LAST + offset,
    )
}

fn validate_worktree_profiles() -> Result<(), String> {
    let context = checkout_context()?;
    let primary = context
        .worktrees
        .first()
        .ok_or("Le worktree principal est introuvable.")?;
    let mut profiles = Vec::new();
    for root in &context.worktrees {
        let is_primary = same_path(root, primary);
        let is_current = same_path(root, &context.root);
        if let Some(profile) = read_profile(root, is_primary, is_current)? {
            profiles.push(profile);
        }
    }
    if !profiles
        .iter()
        .any(|profile| same_path(&profile.root, &context.root))
    {
        return Err("Le profil de ports du worktree courant n’a pas pu être chargé.".to_owned());
    }

    for profile in &profiles {
        let (first, last) = profile_hyperframes_range(profile);
        for (index, port) in profile.ports.iter().enumerate() {
            let port = u32::from(*port);
            if (first..=last).contains(&port) {
                return Err(format!(
                    "{}={} dans {} recoupe la plage HyperFrames {first}-{last}.",
                    PORT_KEYS[index],
                    port,
                    profile.root.display()
                ));
            }
        }
    }

    for index in 0..profiles.len() {
        let current = &profiles[index];
        let (current_first, current_last) = profile_hyperframes_range(current);
        for other in profiles.iter().skip(index + 1) {
            let (other_first, other_last) = profile_hyperframes_range(other);
            if current.hyperframes_offset == other.hyperframes_offset {
                return Err(format!(
                    "TRACK_HYPERFRAMES_PORT_OFFSET={} est déjà utilisé par {}.",
                    current.hyperframes_offset,
                    other.root.display()
                ));
            }
            for (port_index, port) in current.ports.iter().enumerate() {
                if other.ports.contains(port) {
                    return Err(format!(
                        "{}={} dans {} est déjà réservé par {}.",
                        PORT_KEYS[port_index],
                        port,
                        current.root.display(),
                        other.root.display()
                    ));
                }
                let port = u32::from(*port);
                if (other_first..=other_last).contains(&port) {
                    return Err(format!(
                        "Le port {} dans {} recoupe la plage HyperFrames {other_first}-{other_last} de {}.",
                        PORT_KEYS[port_index],
                        current.root.display(),
                        other.root.display()
                    ));
                }
            }
            for (port_index, port) in other.ports.iter().enumerate() {
                let port = u32::from(*port);
                if (current_first..=current_last).contains(&port) {
                    return Err(format!(
                        "Le port {} dans {} recoupe la plage HyperFrames {current_first}-{current_last} de {}.",
                        PORT_KEYS[port_index],
                        other.root.display(),
                        current.root.display()
                    ));
                }
            }
        }
    }
    Ok(())
}

pub fn desktop_data_dir() -> Result<PathBuf, String> {
    if let Some(value) = std::env::var_os("TRACK_GUI_SNAPSHOT_DESKTOP_DATA_DIR") {
        let root = PathBuf::from(value);
        if !root.is_absolute()
            || root.file_name().is_none_or(|name| name != "Desktop")
            || root
                .parent()
                .and_then(Path::file_name)
                .is_none_or(|name| name != "TrackContent")
        {
            return Err("TRACK_GUI_SNAPSHOT_DESKTOP_DATA_DIR doit être absolu et finir par TrackContent/Desktop.".to_owned());
        }
        return Ok(root);
    }
    if let Some(value) = std::env::var_os("TRACK_CONTENT_DESKTOP_DATA_DIR") {
        let root = PathBuf::from(value);
        if !root.is_absolute()
            || root.file_name().is_none_or(|name| name != "Desktop")
            || root
                .parent()
                .and_then(Path::file_name)
                .is_none_or(|name| name != "TrackContent")
        {
            return Err("TRACK_CONTENT_DESKTOP_DATA_DIR doit être absolu et finir par TrackContent/Desktop.".to_owned());
        }
        return Ok(root);
    }
    let context = checkout_context()?;
    let is_primary = context
        .worktrees
        .first()
        .is_some_and(|primary| same_path(&context.root, primary));
    if is_primary
        && let Some(value) = setting_in(&context.root, "TRACK_CONTENT_DESKTOP_DATA_DIR", true)
    {
        let root = PathBuf::from(value);
        if !root.is_absolute()
            || root.file_name().is_none_or(|name| name != "Desktop")
            || root
                .parent()
                .and_then(Path::file_name)
                .is_none_or(|name| name != "TrackContent")
        {
            return Err("TRACK_CONTENT_DESKTOP_DATA_DIR doit être absolu et finir par TrackContent/Desktop.".to_owned());
        }
        return Ok(root);
    }
    let profile = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .ok_or("Le répertoire utilisateur est introuvable pour le profil Desktop.")?;
    let profile = PathBuf::from(profile);
    if is_primary {
        return Ok(profile.join(DEFAULT_DESKTOP_RELATIVE));
    }
    let id = worktree_id()
        .ok_or("Impossible d’identifier ce worktree pour isoler le profil Desktop.")?;
    Ok(profile
        .join(".track-content/worktrees")
        .join(id)
        .join("TrackContent/Desktop"))
}

pub fn resource_scheduler_dir() -> Result<PathBuf, String> {
    let primary = primary_root()?;
    if let Some(value) = setting_in(&primary, "TRACK_RESOURCE_SCHEDULER_DIR", true) {
        let path = PathBuf::from(value);
        if path.is_absolute() {
            return Ok(path);
        }
        return Ok(primary.join(path));
    }
    Ok(primary.join("work/resource-scheduler"))
}

pub fn templates_hub_dir() -> Result<PathBuf, String> {
    let primary = primary_root()?;
    let configured = setting_in(&primary, "TRACK_CONTENT_TEMPLATES_ROOT", true);
    let hub = match configured {
        Some(value) if !value.trim().is_empty() => {
            let path = PathBuf::from(value.trim());
            if !path.is_absolute() {
                return Err(
                    "TRACK_CONTENT_TEMPLATES_ROOT doit être un chemin absolu partagé.".to_owned(),
                );
            }
            path
        }
        _ => primary.join("templates-hub"),
    };
    for forbidden in ["project", "work", "analysis", "public"] {
        if hub.starts_with(primary.join(forbidden)) {
            return Err(format!(
                "TRACK_CONTENT_TEMPLATES_ROOT ne peut pas résider dans {forbidden}/."
            ));
        }
    }
    Ok(hub)
}

pub fn hyperframes_port_offset() -> Result<u16, String> {
    validate_worktree_profiles()?;
    match setting("TRACK_HYPERFRAMES_PORT_OFFSET") {
        Some(raw) => parse_offset(&raw),
        None if is_primary_worktree() => Ok(0),
        None => Err(
            "Ce worktree secondaire doit définir TRACK_HYPERFRAMES_PORT_OFFSET dans son .env racine."
                .to_owned(),
        ),
    }
}
