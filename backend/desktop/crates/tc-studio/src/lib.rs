#![recursion_limit = "256"]

pub use tc_core::{
    artifact_access, catalog, desktop_data, dispatch_supervisor, domain, events, execution_scope,
    media, offscreen_renderer_contract, process_control, project_media_paths, project_root,
    runtime_paths, sqlite_pragmas, storage, system_command, text_normalize, worktree_runtime,
    workspace_hub, workspace_root,
};
pub use tc_core::runtime_paths as script_bridge;
pub use tc_core::{host_wakeup as host_window, worker};
#[path = "../../../src/active_planner/mod.rs"]
pub mod active_planner;
#[path = "../../../src/assisted_generation/mod.rs"]
pub mod assisted_generation;
#[path = "../../../src/autopilot/mod.rs"]
pub mod autopilot;
#[path = "../../../src/capability_lab/mod.rs"]
pub mod capability_lab;
#[path = "../../../src/channel_analytics/mod.rs"]
pub mod channel_analytics;
#[path = "../../../src/channel_plan/mod.rs"]
pub mod channel_plan;
#[path = "../../../src/channel_publish/mod.rs"]
pub mod channel_publish;
#[path = "../../../src/connections_hub/mod.rs"]
pub mod connections_hub;
#[path = "../../../src/creators_radar/mod.rs"]
pub mod creators_radar;
mod cross_crate;
#[path = "../../../src/dossiers.rs"]
pub mod dossiers;
#[path = "../../../src/editing_studio/mod.rs"]
pub mod editing_studio;
#[path = "../../../src/factory_orchestrator/mod.rs"]
pub mod factory_orchestrator;
#[path = "../../../src/google_drive/mod.rs"]
pub mod google_drive;
#[path = "../../../src/local_chat/mod.rs"]
pub mod local_chat;
#[path = "../../../src/memory_index/mod.rs"]
pub mod memory_index;
#[path = "../../../src/motion.rs"]
pub mod motion;
#[path = "../../../src/motion_templates.rs"]
pub mod motion_templates;
#[path = "../../../src/niche_forge/mod.rs"]
pub mod niche_forge;
#[path = "../../../src/planner.rs"]
pub mod planner;
#[path = "../../../src/project_coordinator/mod.rs"]
pub mod project_coordinator;
#[path = "../../../src/project_registry_sync.rs"]
pub mod project_registry_sync;
#[path = "../../../src/quiz_video.rs"]
pub mod quiz_video;
#[path = "../../../src/services/mod.rs"]
pub mod services;
#[path = "../../../src/speech.rs"]
pub mod speech;
#[path = "../../../src/vision_missions/mod.rs"]
pub mod vision_missions;
pub mod workspace_leases;
