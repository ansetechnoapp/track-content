#[path = "../../../src/artifact_access.rs"]
pub mod artifact_access;
pub mod agent_runtime_contract;
pub mod agent_runtime_status;
#[path = "../../../src/catalog.rs"]
pub mod catalog;
#[path = "../../../src/desktop_data.rs"]
pub mod desktop_data;
#[path = "../../../src/dispatch_supervisor/mod.rs"]
pub mod dispatch_supervisor;
#[path = "../../../src/domain.rs"]
pub mod domain;
pub mod events;
pub mod execution_scope;
#[path = "../../../src/media.rs"]
pub mod media;
pub mod host_wakeup;
#[path = "../../../src/migration/mod.rs"]
pub mod migration;
#[cfg(test)]
#[path = "../../../src/migration_tests.rs"]
mod migration_tests;
#[path = "../../../src/offscreen_renderer_contract.rs"]
pub mod offscreen_renderer_contract;
pub mod observability;
pub mod panic_hook;
pub mod process_control;
#[path = "../../../src/project_media_paths.rs"]
pub mod project_media_paths;
#[path = "../../../src/project_root.rs"]
pub mod project_root;
pub mod runtime_paths;
pub mod sqlite_pragmas;
pub mod text_normalize;
pub mod ui_root;
#[path = "../../../src/storage/mod.rs"]
pub mod storage;
pub mod storage_maintenance {
    pub use crate::storage::maintenance::{
        CompactStorageOptions, CompactStoragePreview, CompactStorageReport, CompactStorageSize,
        CompactStorageTableReport, StorageStatsReport, StorageTableStat,
    };
}
#[path = "../../../src/system_command.rs"]
pub mod system_command;
#[path = "../../../src/worktree_runtime.rs"]
pub mod worktree_runtime;
#[path = "../../../src/worker.rs"]
pub mod worker;
#[path = "../../../src/workspace_hub/mod.rs"]
pub mod workspace_hub;
#[path = "../../../src/workspace_leases/mod.rs"]
pub mod workspace_leases;

use std::path::{Component, Path, PathBuf};

/// Desktop workspace root (`backend/desktop`), lexically normalized
/// so that `.parent()` climbs match the real directory tree.
pub fn workspace_root() -> PathBuf {
    normalize_lexically(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
}

fn normalize_lexically(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}
