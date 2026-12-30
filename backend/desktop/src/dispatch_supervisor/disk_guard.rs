//! Disk Guard natif (25 Gio libres minimum avant tout job `media_heavy`) + purge
//! sécurisée des profils temporaires `%TEMP%\tc-mc-cdp-*` (0 sous-processus externe).

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Plancher libre relevé à 25 Gio (audit local : 150 Gio sur C:, saturation dès J+3/J+5 à 10/j).
pub const DISK_GUARD_MIN_FREE_GIB: u64 = 25;
const BYTES_PER_GIB: u64 = 1024 * 1024 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskGuardStatus {
    pub path: String,
    pub free_bytes: u64,
    pub free_gib: f64,
    pub min_required_gib: u64,
    pub blocked: bool,
    pub message_fr: Option<String>,
}

impl Default for DiskGuardStatus {
    fn default() -> Self {
        Self {
            path: String::new(),
            free_bytes: 0,
            free_gib: 0.0,
            min_required_gib: DISK_GUARD_MIN_FREE_GIB,
            blocked: false,
            message_fr: None,
        }
    }
}

pub fn check_default_disk_guard() -> DiskGuardStatus {
    let root = crate::desktop_data::root().unwrap_or_else(|_| std::env::temp_dir());
    check_disk_guard_for_path(&root, DISK_GUARD_MIN_FREE_GIB)
}

pub fn check_disk_guard_for_path(path: &Path, min_required_gib: u64) -> DiskGuardStatus {
    match available_disk_bytes(path) {
        Ok(free_bytes) => {
            let free_gib = (free_bytes as f64) / (BYTES_PER_GIB as f64);
            let min_bytes = min_required_gib.saturating_mul(BYTES_PER_GIB);
            let blocked = free_bytes < min_bytes;
            let message_fr = if blocked {
                Some(format!(
                    "Espace disque faible ({free_gib:.1} Gio libres < {min_required_gib} Gio requis) : file media_heavy suspendue."
                ))
            } else {
                None
            };
            DiskGuardStatus {
                path: path.display().to_string(),
                free_bytes,
                free_gib: (free_gib * 10.0).round() / 10.0,
                min_required_gib,
                blocked,
                message_fr,
            }
        }
        Err(error) => DiskGuardStatus {
            path: path.display().to_string(),
            free_bytes: 0,
            free_gib: 0.0,
            min_required_gib,
            blocked: false,
            message_fr: Some(format!("Sonde disque indisponible : {error}")),
        },
    }
}

#[cfg(windows)]
pub fn available_disk_bytes(path: &Path) -> Result<u64, String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

    let mut target = path.to_path_buf();
    while !target.exists() {
        if !target.pop() {
            target = PathBuf::from("C:\\");
            break;
        }
    }
    let wide: Vec<u16> = target
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut free_bytes_available: u64 = 0;
    let mut total_bytes: u64 = 0;
    let mut total_free_bytes: u64 = 0;
    // SAFETY: `wide` est terminé par nul et les pointeurs de sortie sont valides.
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut free_bytes_available,
            &mut total_bytes,
            &mut total_free_bytes,
        )
    };
    if ok == 0 {
        return Err(format!(
            "GetDiskFreeSpaceExW échoué : {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(free_bytes_available)
}

#[cfg(unix)]
pub fn available_disk_bytes(path: &Path) -> Result<u64, String> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;

    let mut target = path.to_path_buf();
    while !target.exists() {
        if !target.pop() {
            target = PathBuf::from("/");
            break;
        }
    }
    let c_path = CString::new(target.as_os_str().as_bytes())
        .map_err(|_| "Chemin disque contient un octet nul.".to_owned())?;
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: `c_path` est terminé par nul et `stat` est valide.
    let rc = unsafe { libc::statvfs(c_path.as_ptr(), &mut stat) };
    if rc != 0 {
        return Err(format!("statvfs échoué : {}", std::io::Error::last_os_error()));
    }
    Ok((stat.f_bavail as u64).saturating_mul(stat.f_frsize as u64))
}

#[cfg(not(any(windows, unix)))]
pub fn available_disk_bytes(_path: &Path) -> Result<u64, String> {
    Ok(100 * BYTES_PER_GIB)
}

/// Purge les dossiers temporaires CDP orphelins (`%TEMP%\tc-mc-cdp-*`) plus vieux que `max_age`.
pub fn cleanup_stale_cdp_temp_dirs(max_age: Duration) -> usize {
    let temp_dir = std::env::temp_dir();
    let Ok(entries) = fs::read_dir(&temp_dir) else {
        return 0;
    };
    let mut removed = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !name.starts_with("tc-mc-cdp-") {
            continue;
        }
        let is_old = fs::metadata(&path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age >= max_age);
        if is_old && fs::remove_dir_all(&path).is_ok() {
            removed += 1;
        }
    }
    removed
}
