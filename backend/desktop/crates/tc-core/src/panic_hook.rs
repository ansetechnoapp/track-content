//! Hook de panique non-bloquant et journal de crash borné (`logs/panic.log`).
//!
//! Sous Windows avec `#![windows_subsystem = "windows"]`, une panique GUI sans
//! console attachée disparaît silencieusement. Ce module capture la localisation,
//! le fil d'exécution, le message et la trace de pile dans un fichier rotatif borné
//! (512 KiB) avant de déléguer au hook précédent.

use std::backtrace::Backtrace;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::panic::PanicHookInfo;
use std::path::{Path, PathBuf};
use std::sync::Once;
use std::time::{SystemTime, UNIX_EPOCH};

/// Taille maximale du fichier `panic.log` avant rotation vers `panic.log.1`.
pub const MAX_PANIC_LOG_BYTES: u64 = 512 * 1024;

static PANIC_HOOK_INSTALLED: Once = Once::new();

/// Formate une entrée de panique lisible et structurée pour `panic.log`.
pub fn format_panic_entry(
    timestamp_unix_ms: u128,
    thread_name: &str,
    location: Option<(&str, u32, u32)>,
    message: &str,
    backtrace: &str,
) -> String {
    let loc = match location {
        Some((file, line, col)) => format!("{file}:{line}:{col}"),
        None => "<unknown>".to_owned(),
    };
    let clean_msg = message.trim();
    let msg = if clean_msg.is_empty() {
        "<empty panic payload>"
    } else {
        clean_msg
    };
    let clean_bt = backtrace.trim();
    if clean_bt.is_empty() {
        format!(
            "=== PANIC unix_ms={timestamp_unix_ms} thread={thread_name} location={loc} ===\nmessage: {msg}\n\n"
        )
    } else {
        format!(
            "=== PANIC unix_ms={timestamp_unix_ms} thread={thread_name} location={loc} ===\nmessage: {msg}\nbacktrace:\n{clean_bt}\n\n"
        )
    }
}

/// Ajoute une entrée dans `log_path` avec rotation bornée vers `<name>.1` si la taille dépasse `max_bytes`.
pub fn append_bounded_panic_log(
    log_path: &Path,
    entry: &str,
    max_bytes: u64,
) -> std::io::Result<()> {
    if let Some(parent) = log_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    if max_bytes > 0
        && let Ok(meta) = fs::metadata(log_path)
        && meta.len() >= max_bytes
    {
        let rotated = rotated_backup_path(log_path);
        let _ = fs::remove_file(&rotated);
        let _ = fs::rename(log_path, &rotated);
    }
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)?;
    file.write_all(entry.as_bytes())?;
    file.flush()
}

fn rotated_backup_path(log_path: &Path) -> PathBuf {
    let mut os = log_path.as_os_str().to_os_string();
    os.push(".1");
    PathBuf::from(os)
}

fn extract_panic_message(info: &PanicHookInfo<'_>) -> String {
    if let Some(s) = info.payload().downcast_ref::<&str>() {
        (*s).to_owned()
    } else if let Some(s) = info.payload().downcast_ref::<String>() {
        s.clone()
    } else {
        "<non-string panic payload>".to_owned()
    }
}

fn default_panic_log_path() -> PathBuf {
    crate::desktop_data::root()
        .map(|root| root.join("logs").join("panic.log"))
        .unwrap_or_else(|_| std::env::temp_dir().join("track-content-panic.log"))
}

/// Installe le hook de panique une seule fois (idempotent), en chaînant le hook précédent.
pub fn install_panic_hook() {
    PANIC_HOOK_INSTALLED.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let timestamp_unix_ms = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0);
            let current = std::thread::current();
            let thread_name = current.name().unwrap_or("unnamed");
            let location = info.location().map(|loc| (loc.file(), loc.line(), loc.column()));
            let message = extract_panic_message(info);
            let backtrace = Backtrace::force_capture().to_string();
            let entry = format_panic_entry(
                timestamp_unix_ms,
                thread_name,
                location,
                &message,
                &backtrace,
            );
            let log_path = default_panic_log_path();
            let _ = append_bounded_panic_log(&log_path, &entry, MAX_PANIC_LOG_BYTES);
            previous(info);
        }));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_panic_entry_includes_thread_location_message_and_backtrace() {
        let entry = format_panic_entry(
            1_735_600_000_000,
            "ui-v2-main",
            Some(("src/desktop_main.rs", 42, 7)),
            "unexpected invariant",
            "0: demo_frame",
        );
        assert!(entry.contains("unix_ms=1735600000000"));
        assert!(entry.contains("thread=ui-v2-main"));
        assert!(entry.contains("location=src/desktop_main.rs:42:7"));
        assert!(entry.contains("message: unexpected invariant"));
        assert!(entry.contains("0: demo_frame"));
    }

    #[test]
    fn append_bounded_panic_log_rotates_when_exceeding_max_bytes() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "tc-panic-hook-test-{}-{nanos}",
            std::process::id()
        ));
        let log_path = dir.join("logs").join("panic.log");
        let backup_path = rotated_backup_path(&log_path);

        let first = "A".repeat(80);
        let second = "B".repeat(40);
        append_bounded_panic_log(&log_path, &first, 64).expect("write first");
        append_bounded_panic_log(&log_path, &second, 64).expect("write second with rotation");

        let rotated = fs::read_to_string(&backup_path).expect("rotated backup exists");
        let current = fs::read_to_string(&log_path).expect("current log exists");
        assert_eq!(rotated, first);
        assert_eq!(current, second);

        let _ = fs::remove_dir_all(&dir);
    }
}
