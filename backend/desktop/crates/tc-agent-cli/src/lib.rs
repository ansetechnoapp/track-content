#![recursion_limit = "256"]

pub use tc_core::{
    artifact_access, catalog, desktop_data, dispatch_supervisor, domain, events, execution_scope,
    media, offscreen_renderer_contract, process_control, project_media_paths, project_root,
    runtime_paths, sqlite_pragmas, system_command, text_normalize, worker, worktree_runtime,
    workspace_hub, workspace_root,
};
pub use tc_studio::{
    active_planner, assisted_generation, autopilot, capability_lab, channel_analytics,
    channel_plan, channel_publish, connections_hub, creators_radar, dossiers, editing_studio,
    factory_orchestrator, google_drive, local_chat, memory_index, motion, motion_templates,
    niche_forge, planner, project_coordinator, project_registry_sync, quiz_video, services, speech,
    vision_missions,
};
#[path = "../../../src/agent_cli/mod.rs"]
pub mod agent_cli;
#[path = "../../../src/agent_contract.rs"]
pub mod agent_contract;
#[path = "../../../src/agent_registry/mod.rs"]
pub mod agent_registry;
pub mod agent_runtime;
#[path = "../../../src/layout.rs"]
pub mod layout;
#[cfg(test)]
mod parity_tests;
#[path = "../../../src/dynamic_text_cli_support.rs"]
pub mod dynamic_text_cli_support;
pub mod storage;
pub mod ui_bridge;
pub mod ui_v2;
#[path = "../../../src/native_script_engine/mod.rs"]
pub mod native_script_engine;
#[path = "../../../src/script_bridge.rs"]
pub mod script_bridge;
#[path = "../../../src/tool_catalog.rs"]
pub mod tool_catalog;
pub mod workspace_leases;
