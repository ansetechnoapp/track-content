//! Politique dédiée `vision_policy_v1` stockée dans `app_settings`
//! (totalement indépendante de `ReviewPolicy` pour préserver la rétrocompatibilité).
//!
//! Priorité de résolution : mission > projet > global.

use super::{VisionError, VisionResult, database_error, serialization_error};
use crate::storage::Database;
use serde::{Deserialize, Serialize};

pub const GLOBAL_VISION_POLICY_KEY: &str = "vision_policy_v1.global";
const PROJECT_VISION_POLICY_PREFIX: &str = "vision_policy_v1.project.";
const MISSION_VISION_POLICY_PREFIX: &str = "vision_policy_v1.mission.";

pub const HOOK_AUDIT_MODES: [&str; 3] = ["off", "auto", "require"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct VisionPolicy {
    /// Accord opt-in explicite unique pour envoyer des vidéos vers l'API Gemini gratuite.
    pub gemini_api_consent: bool,
    /// Interrupteur 1 : « Continuer auto après rapport Cloud accepté » (Non par défaut).
    pub auto_continue_after_report: bool,
    /// Interrupteur 2 (séparé) : « La revue Cloud remplace ma revue des segments (Étape 16) » (Non par défaut).
    pub cloud_replaces_step16: bool,
    /// Mode d'audit vidéo du Hook 0–30 s (`off | auto | require`, `auto` par défaut).
    pub hook_audit_mode: String,
    /// Plafond de cycles de retouche automatique sur P0/P1 avant pause humaine obligatoire.
    pub max_auto_fix_cycles: u32,
    /// Opt-in : publie automatiquement le Cloud Review Pack dans `_vision_outbox/<projectId>/`
    /// lors des portes humaines (Hook 30 s / Audit Final). Désactivé par défaut.
    pub auto_push_outbox_on_human_gate: bool,
}

impl Default for VisionPolicy {
    fn default() -> Self {
        Self {
            gemini_api_consent: false,
            auto_continue_after_report: false,
            cloud_replaces_step16: false,
            hook_audit_mode: "auto".to_owned(),
            max_auto_fix_cycles: 2,
            auto_push_outbox_on_human_gate: false,
        }
    }
}

impl VisionPolicy {
    pub fn normalize(mut self) -> VisionResult<Self> {
        let mode = self.hook_audit_mode.trim().to_owned();
        if !HOOK_AUDIT_MODES.contains(&mode.as_str()) {
            return Err(VisionError::invalid(format!(
                "hookAuditMode invalide : `{mode}` (attendu: off | auto | require)."
            )));
        }
        self.hook_audit_mode = mode;
        self.max_auto_fix_cycles = self.max_auto_fix_cycles.clamp(1, 2);
        Ok(self)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct VisionPolicyPatch {
    pub gemini_api_consent: Option<bool>,
    pub auto_continue_after_report: Option<bool>,
    pub cloud_replaces_step16: Option<bool>,
    pub hook_audit_mode: Option<String>,
    pub max_auto_fix_cycles: Option<u32>,
    pub auto_push_outbox_on_human_gate: Option<bool>,
}

impl VisionPolicyPatch {
    pub fn apply_onto(&self, mut base: VisionPolicy) -> VisionResult<VisionPolicy> {
        if let Some(v) = self.gemini_api_consent {
            base.gemini_api_consent = v;
        }
        if let Some(v) = self.auto_continue_after_report {
            base.auto_continue_after_report = v;
        }
        if let Some(v) = self.cloud_replaces_step16 {
            base.cloud_replaces_step16 = v;
        }
        if let Some(ref v) = self.hook_audit_mode {
            base.hook_audit_mode = v.clone();
        }
        if let Some(v) = self.max_auto_fix_cycles {
            base.max_auto_fix_cycles = v;
        }
        if let Some(v) = self.auto_push_outbox_on_human_gate {
            base.auto_push_outbox_on_human_gate = v;
        }
        base.normalize()
    }
}

fn scope_key(scope: &str, id: Option<&str>) -> VisionResult<String> {
    match scope.trim() {
        "global" => Ok(GLOBAL_VISION_POLICY_KEY.to_owned()),
        "project" => {
            let pid = id
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .ok_or_else(|| VisionError::invalid("projectId requis pour scope=project."))?;
            Ok(format!("{PROJECT_VISION_POLICY_PREFIX}{pid}"))
        }
        "mission" => {
            let mid = id
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .ok_or_else(|| VisionError::invalid("missionId requis pour scope=mission."))?;
            Ok(format!("{MISSION_VISION_POLICY_PREFIX}{mid}"))
        }
        other => Err(VisionError::invalid(format!(
            "Scope vision_policy_v1 inconnu : `{other}` (attendu: global | project | mission)."
        ))),
    }
}

fn read_patch(db: &Database, key: &str) -> VisionResult<Option<VisionPolicyPatch>> {
    let raw = db.setting_value(key).map_err(database_error)?;
    let Some(value) = raw else {
        return Ok(None);
    };
    let parsed: VisionPolicyPatch =
        serde_json::from_value(value).map_err(serialization_error)?;
    Ok(Some(parsed))
}

/// Résout la politique effective selon la hiérarchie stricte : mission > projet > global > défaut.
pub fn resolve_effective_policy(
    db: &Database,
    project_id: Option<&str>,
    mission_id: Option<&str>,
) -> VisionResult<VisionPolicy> {
    let mut policy = VisionPolicy::default();
    if let Some(global_patch) = read_patch(db, GLOBAL_VISION_POLICY_KEY)? {
        policy = global_patch.apply_onto(policy)?;
    }
    if let Some(pid) = project_id.map(str::trim).filter(|v| !v.is_empty()) {
        let key = format!("{PROJECT_VISION_POLICY_PREFIX}{pid}");
        if let Some(proj_patch) = read_patch(db, &key)? {
            policy = proj_patch.apply_onto(policy)?;
        }
    }
    if let Some(mid) = mission_id.map(str::trim).filter(|v| !v.is_empty()) {
        let key = format!("{MISSION_VISION_POLICY_PREFIX}{mid}");
        if let Some(mission_patch) = read_patch(db, &key)? {
            policy = mission_patch.apply_onto(policy)?;
        }
    }
    Ok(policy)
}

pub fn update_policy_scope(
    db: &mut Database,
    scope: &str,
    scope_id: Option<&str>,
    patch: &VisionPolicyPatch,
) -> VisionResult<VisionPolicy> {
    let key = scope_key(scope, scope_id)?;
    let mut existing = read_patch(db, &key)?.unwrap_or_default();
    if patch.gemini_api_consent.is_some() {
        existing.gemini_api_consent = patch.gemini_api_consent;
    }
    if patch.auto_continue_after_report.is_some() {
        existing.auto_continue_after_report = patch.auto_continue_after_report;
    }
    if patch.cloud_replaces_step16.is_some() {
        existing.cloud_replaces_step16 = patch.cloud_replaces_step16;
    }
    if patch.hook_audit_mode.is_some() {
        existing.hook_audit_mode = patch.hook_audit_mode.clone();
    }
    if patch.max_auto_fix_cycles.is_some() {
        existing.max_auto_fix_cycles = patch.max_auto_fix_cycles;
    }
    if patch.auto_push_outbox_on_human_gate.is_some() {
        existing.auto_push_outbox_on_human_gate = patch.auto_push_outbox_on_human_gate;
    }
    // Valider la combinaison avant écriture
    let _ = existing.apply_onto(VisionPolicy::default())?;
    let val = serde_json::to_value(&existing).map_err(serialization_error)?;
    db.set_setting_value(&key, &val).map_err(database_error)?;
    let project_id = if scope == "project" { scope_id } else { None };
    let mission_id = if scope == "mission" { scope_id } else { None };
    resolve_effective_policy(db, project_id, mission_id)
}
