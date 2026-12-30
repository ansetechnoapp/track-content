//! Quota Gate autonome (réserve humaine 15 % + évaluation par `ModelGroupQuotaSnapshot`
//! + mode Canary `concurrency = 1` quand la sonde est `unavailable` / `local_estimated`).

use super::circuit_breaker;
use super::step_profiles::ExecutionTier;
use crate::dispatch_supervisor::now_ms;
use crate::local_chat::providers::{
    ALL_PROVIDER_IDS, PROVIDER_ANTIGRAVITY, PROVIDER_CLAUDE, PROVIDER_CODEX,
    default_model_id_for, probe_all_fast,
};
use crate::local_chat::store::{CachedProviderQuota, LocalChatStore};
use crate::local_chat::usage::{ModelGroupQuotaSnapshot, QuotaWindowSnapshot};
use serde::{Deserialize, Serialize};

/// Seuil autonome dur : réserve 15 % de la fenêtre 5 h et 10 % de la fenêtre 7 j au Chat humain.
pub const AUTONOMOUS_5H_CAP_PCT: f64 = 85.0;
pub const AUTONOMOUS_7D_CAP_PCT: f64 = 90.0;
pub const CANARY_MAX_5H_TURNS: usize = 25;
pub const CANARY_MAX_5H_TOKENS: u64 = 4_000_000;
const WINDOW_5H_MS: i64 = 5 * 60 * 60 * 1_000;
const DEFAULT_QUOTA_WAIT_MS: i64 = 15 * 60 * 1_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectedCliTarget {
    pub provider_id: String,
    pub model_id: String,
    pub effort: String,
    pub canary_mode: bool,
    pub headroom_pct: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuotaAdmission {
    Admit(SelectedCliTarget),
    WaitQuota {
        reason_fr: String,
        not_before_ms: i64,
    },
    NoProviderInstalled(String),
}

pub fn preferred_model_for_tier(provider_id: &str, tier: ExecutionTier) -> (String, String) {
    match (provider_id, tier) {
        (PROVIDER_CLAUDE, ExecutionTier::Tier2Strong) => ("opus".to_owned(), "high".to_owned()),
        (PROVIDER_CLAUDE, _) => ("sonnet".to_owned(), "medium".to_owned()),
        (PROVIDER_CODEX, ExecutionTier::Tier2Strong) => (
            default_model_id_for(PROVIDER_CODEX),
            "high".to_owned(),
        ),
        (PROVIDER_CODEX, _) => (
            default_model_id_for(PROVIDER_CODEX),
            "medium".to_owned(),
        ),
        (PROVIDER_ANTIGRAVITY, ExecutionTier::Tier2Strong) => {
            ("gemini-4-carbon-high".to_owned(), "high".to_owned())
        }
        (PROVIDER_ANTIGRAVITY, _) => ("gemini-4-neon-medium".to_owned(), "medium".to_owned()),
        _ => (default_model_id_for(provider_id), "medium".to_owned()),
    }
}

/// Résout la fenêtre 5 h / 7 j exacte pour `model_id` afin qu'un bucket Antigravity `"gemini"`
/// saturé ne bloque JAMAIS à tort les modèles `"claude"` ou `"gpt"` (fix D11 audit local).
pub fn resolve_windows_for_model(
    cached: &CachedProviderQuota,
    model_id: &str,
    now: i64,
) -> (Option<QuotaWindowSnapshot>, Option<QuotaWindowSnapshot>) {
    let keep_valid = |w: Option<&QuotaWindowSnapshot>| -> Option<QuotaWindowSnapshot> {
        w.filter(|win| win.resets_at_ms.is_none_or(|ts| ts > now))
            .cloned()
    };

    if !cached.model_groups.is_empty() {
        let needle = model_id.trim().to_ascii_lowercase();
        let matched: Option<&ModelGroupQuotaSnapshot> = cached.model_groups.iter().find(|g| {
            let text = format!(
                "{} {} {}",
                g.id.to_ascii_lowercase(),
                g.name.to_ascii_lowercase(),
                g.description.as_deref().unwrap_or_default().to_ascii_lowercase()
            );
            if needle.contains("gemini") {
                text.contains("gemini")
            } else if needle.contains("claude") || needle.contains("opus") || needle.contains("sonnet") || needle.contains("haiku") {
                text.contains("claude") || text.contains("3p")
            } else if needle.contains("gpt") || needle.contains("codex") {
                text.contains("gpt") || text.contains("3p")
            } else {
                false
            }
        });
        if let Some(group) = matched {
            return (
                keep_valid(group.primary.as_ref()),
                keep_valid(group.secondary.as_ref()),
            );
        }
    }

    (
        keep_valid(cached.primary.as_ref()),
        keep_valid(cached.secondary.as_ref()),
    )
}

#[derive(Clone, Debug)]
pub struct ProviderCandidateEval {
    pub provider_id: String,
    pub model_id: String,
    pub effort: String,
    pub admitted: bool,
    pub canary_mode: bool,
    pub headroom_pct: f64,
    pub blocked_until_ms: Option<i64>,
    pub blocked_reason: Option<String>,
}

/// Évalue purement un fournisseur donné (testable hors-ligne sans disque).
pub fn evaluate_provider_candidate(
    provider_id: &str,
    model_id: &str,
    effort: &str,
    cached: Option<&CachedProviderQuota>,
    local_5h_tokens: u64,
    local_5h_turns: usize,
    active_llm_running: usize,
    now: i64,
) -> ProviderCandidateEval {
    // 1. Disjoncteur global par fournisseur.
    let breaker_key = format!("cli:{provider_id}");
    if let Some((until, reason)) = circuit_breaker::check_open_until(&breaker_key, now) {
        return ProviderCandidateEval {
            provider_id: provider_id.to_owned(),
            model_id: model_id.to_owned(),
            effort: effort.to_owned(),
            admitted: false,
            canary_mode: false,
            headroom_pct: 0.0,
            blocked_until_ms: Some(until),
            blocked_reason: Some(format!("Disjoncteur {provider_id} ouvert : {reason}")),
        };
    }

    // 2. Cooldown explicite après 429 / usageLimitExceeded.
    if let Some(c) = cached
        && let Some(until) = c.cooldown_until_ms
        && until > now
    {
        return ProviderCandidateEval {
            provider_id: provider_id.to_owned(),
            model_id: model_id.to_owned(),
            effort: effort.to_owned(),
            admitted: false,
            canary_mode: false,
            headroom_pct: 0.0,
            blocked_until_ms: Some(until),
            blocked_reason: Some(format!("Cooldown quota actif sur {provider_id}.")),
        };
    }

    // 3. Fenêtres serveur connues (évaluées sur le `ModelGroupQuotaSnapshot` exact).
    if let Some(c) = cached {
        let (primary, secondary) = resolve_windows_for_model(c, model_id, now);
        if let Some(ref w5) = primary
            && let Some(used5) = w5.used_percent
        {
            if used5 >= AUTONOMOUS_5H_CAP_PCT {
                let wait_until = w5
                    .resets_at_ms
                    .filter(|ts| *ts > now)
                    .unwrap_or_else(|| now.saturating_add(DEFAULT_QUOTA_WAIT_MS));
                return ProviderCandidateEval {
                    provider_id: provider_id.to_owned(),
                    model_id: model_id.to_owned(),
                    effort: effort.to_owned(),
                    admitted: false,
                    canary_mode: false,
                    headroom_pct: (100.0 - used5).max(0.0),
                    blocked_until_ms: Some(wait_until),
                    blocked_reason: Some(format!(
                        "{provider_id} à {used5:.0}% (5 h) — 15 % réservés au Chat humain."
                    )),
                };
            }
            if let Some(ref w7) = secondary
                && let Some(used7) = w7.used_percent
                && used7 >= AUTONOMOUS_7D_CAP_PCT
            {
                let wait_until = w7
                    .resets_at_ms
                    .filter(|ts| *ts > now)
                    .unwrap_or_else(|| now.saturating_add(DEFAULT_QUOTA_WAIT_MS));
                return ProviderCandidateEval {
                    provider_id: provider_id.to_owned(),
                    model_id: model_id.to_owned(),
                    effort: effort.to_owned(),
                    admitted: false,
                    canary_mode: false,
                    headroom_pct: (100.0 - used7).max(0.0),
                    blocked_until_ms: Some(wait_until),
                    blocked_reason: Some(format!(
                        "{provider_id} à {used7:.0}% (7 j) — plafond hebdomadaire autonome atteint."
                    )),
                };
            }
            let headroom = (AUTONOMOUS_5H_CAP_PCT - used5).max(1.0);
            return ProviderCandidateEval {
                provider_id: provider_id.to_owned(),
                model_id: model_id.to_owned(),
                effort: effort.to_owned(),
                admitted: true,
                canary_mode: false,
                headroom_pct: headroom,
                blocked_until_ms: None,
                blocked_reason: None,
            };
        }
    }

    // 4. Mode Canary (`unavailable` / `local_estimated` à froid) :
    // n'interdit JAMAIS le 1er tour mais borne strictement à `concurrency = 1` + plafonds locaux 5 h.
    if active_llm_running >= 1 {
        return ProviderCandidateEval {
            provider_id: provider_id.to_owned(),
            model_id: model_id.to_owned(),
            effort: effort.to_owned(),
            admitted: false,
            canary_mode: true,
            headroom_pct: 10.0,
            blocked_until_ms: Some(now.saturating_add(30_000)),
            blocked_reason: Some(format!(
                "{provider_id} en mode Canary (sonde serveur absente : 1 slot max)."
            )),
        };
    }
    if local_5h_turns >= CANARY_MAX_5H_TURNS || local_5h_tokens >= CANARY_MAX_5H_TOKENS {
        return ProviderCandidateEval {
            provider_id: provider_id.to_owned(),
            model_id: model_id.to_owned(),
            effort: effort.to_owned(),
            admitted: false,
            canary_mode: true,
            headroom_pct: 0.0,
            blocked_until_ms: Some(now.saturating_add(DEFAULT_QUOTA_WAIT_MS)),
            blocked_reason: Some(format!(
                "{provider_id} en pause Canary ({local_5h_turns} tours / 5 h atteints sans sonde serveur)."
            )),
        };
    }

    ProviderCandidateEval {
        provider_id: provider_id.to_owned(),
        model_id: model_id.to_owned(),
        effort: effort.to_owned(),
        admitted: true,
        canary_mode: true,
        headroom_pct: 20.0,
        blocked_until_ms: None,
        blocked_reason: None,
    }
}

/// Choisit automatiquement le meilleur abonnement CLI installé et admissible pour `tier`.
pub fn admit_cli_provider(tier: ExecutionTier, active_llm_running: usize) -> QuotaAdmission {
    let store = match LocalChatStore::open() {
        Ok(s) => s,
        Err(e) => return QuotaAdmission::NoProviderInstalled(e),
    };
    let now = now_ms();
    let provider_cache = store.load_provider_cache().unwrap_or_default();
    let probes = probe_all_fast(&provider_cache);
    let quota_cache = store.load_quota_cache().unwrap_or_default();
    let policy = store.get_fallback_policy().unwrap_or_default();

    let mut ordered_ids: Vec<String> = Vec::new();
    for pid in &policy.order {
        if ALL_PROVIDER_IDS.contains(&pid.as_str()) && !ordered_ids.contains(pid) {
            ordered_ids.push(pid.clone());
        }
    }
    for pid in ALL_PROVIDER_IDS {
        if !ordered_ids.iter().any(|p| p == pid) {
            ordered_ids.push((*pid).to_owned());
        }
    }

    let mut installed_any = false;
    let mut best_admitted: Option<ProviderCandidateEval> = None;
    let mut earliest_wait: Option<(i64, String)> = None;

    for pid in ordered_ids {
        let ready = probes.iter().any(|p| p.provider_id == pid && p.ready);
        if !ready {
            continue;
        }
        installed_any = true;
        let (model_id, effort) = preferred_model_for_tier(&pid, tier);
        let (tok_5h, turns_5h) = store
            .sum_local_usage_window(&pid, now.saturating_sub(WINDOW_5H_MS))
            .unwrap_or((0, 0));
        let eval = evaluate_provider_candidate(
            &pid,
            &model_id,
            &effort,
            quota_cache.get(&pid),
            tok_5h,
            turns_5h,
            active_llm_running,
            now,
        );
        if eval.admitted {
            let replace = match &best_admitted {
                None => true,
                Some(prev) => {
                    // Préférer un fournisseur avec sonde serveur confirmée et meilleure marge.
                    (prev.canary_mode && !eval.canary_mode)
                        || (prev.canary_mode == eval.canary_mode
                            && eval.headroom_pct > prev.headroom_pct + 5.0)
                }
            };
            if replace {
                best_admitted = Some(eval);
            }
        } else if let Some(until) = eval.blocked_until_ms {
            let reason = eval
                .blocked_reason
                .unwrap_or_else(|| format!("Quota temporairement saturé sur {pid}."));
            if earliest_wait.as_ref().is_none_or(|(ts, _)| until < *ts) {
                earliest_wait = Some((until, reason));
            }
        }
    }

    if !installed_any {
        return QuotaAdmission::NoProviderInstalled(
            "Aucun abonnement CLI local détecté (claude.exe, codex.exe ou agy.exe).".to_owned(),
        );
    }

    if let Some(best) = best_admitted {
        QuotaAdmission::Admit(SelectedCliTarget {
            provider_id: best.provider_id,
            model_id: best.model_id,
            effort: best.effort,
            canary_mode: best.canary_mode,
            headroom_pct: best.headroom_pct.round().clamp(0.0, 100.0) as u32,
        })
    } else if let Some((not_before_ms, reason_fr)) = earliest_wait {
        QuotaAdmission::WaitQuota {
            reason_fr,
            not_before_ms,
        }
    } else {
        QuotaAdmission::WaitQuota {
            reason_fr: "Quotas CLI autonomes en attente de réinitialisation.".to_owned(),
            not_before_ms: now.saturating_add(DEFAULT_QUOTA_WAIT_MS),
        }
    }
}
