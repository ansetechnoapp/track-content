//! Orchestrateur Usine Autonome Multi-Chaînes (Lots 2A + 2B).
//!
//! Coordonne :
//! - `step_profiles` : table déterministe `19 étapes -> Tier0/1/2` (escalade `attempt == 2`) + Porte B ;
//! - `quota_gate` : réserve humaine 15 %, évaluation par `ModelGroupQuotaSnapshot` et mode Canary ;
//! - `circuit_breaker` : disjoncteurs CLI / YouTube 10k / Gemini 300 / CEF + anti-boucle identique ;
//! - `ephemeral_cli` : runner CLI jetable isolé de `local_chat.db` (+ timeouts + `--add-dir`) ;
//! - `factory_planner` : exécuteur branché sur `dispatch_supervisor`, réservoir `approved` & préemption humaine.

pub mod circuit_breaker;
pub mod ephemeral_cli;
pub mod factory_planner;
pub mod quota_gate;
pub mod step_profiles;
#[cfg(test)]
mod tests;

pub use factory_planner::{enqueue_reservoir_tick, enqueue_step_job, install_factory_executor};
