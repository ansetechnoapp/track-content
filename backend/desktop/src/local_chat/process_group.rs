//! Groupe de processus (`tc_core::process_control::ProcessGroup`) pour le Chat local.
//!
//! Garantit qu'un clic sur Stop (`chat.cancel`) ou la fermeture de Track Content Desktop
//! termine 100 % de l'arbre de processus enfant (`codex.exe`, `claude.exe`, `agy.exe`,
//! `node.exe`, `pwsh.exe`, etc.) sans jamais laisser de processus orphelin.

pub use crate::process_control::ProcessGroup as ChatProcessGroup;
