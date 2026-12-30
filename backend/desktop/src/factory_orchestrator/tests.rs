use super::circuit_breaker;
use super::ephemeral_cli::build_ephemeral_cli_command;
use super::quota_gate::{
    AUTONOMOUS_5H_CAP_PCT, CANARY_MAX_5H_TURNS, evaluate_provider_candidate,
    resolve_windows_for_model,
};
use super::step_profiles::{ExecutionTier, profile_for_step};
use crate::local_chat::providers::{PROVIDER_ANTIGRAVITY, PROVIDER_CODEX};
use crate::local_chat::store::CachedProviderQuota;
use crate::local_chat::usage::{ModelGroupQuotaSnapshot, QuotaWindowSnapshot};
use std::path::PathBuf;

#[test]
fn step_profiles_cover_escalation_and_storyboard_gate_b() {
    let hook = profile_for_step("hook_draft", "script");
    assert_eq!(hook.base_tier, ExecutionTier::Tier2Strong);
    assert!(!hook.requires_storyboard_gate_b);

    let sourcing = profile_for_step("broll_and_archive_sourcing", "visuals");
    assert_eq!(sourcing.effective_tier(1), ExecutionTier::Tier1Fast);
    assert_eq!(sourcing.effective_tier(2), ExecutionTier::Tier2Strong);
    assert!(!sourcing.requires_storyboard_gate_b);

    let rough_cut = profile_for_step("timeline_rough_cut", "assembly");
    assert!(rough_cut.requires_storyboard_gate_b);
    assert!(rough_cut.priority() > sourcing.priority());

    let lufs = profile_for_step("audio_lufs_mix", "audio");
    assert_eq!(lufs.base_tier, ExecutionTier::Tier0Rust);
}

#[test]
fn agy_quota_gate_isolates_gemini_bucket_from_claude_bucket() {
    let now = 1_800_000_000_000_i64;
    let cached = CachedProviderQuota {
        provenance: "server".to_owned(),
        primary: Some(QuotaWindowSnapshot {
            label: "5h".to_owned(),
            window_minutes: 300,
            used_percent: Some(98.0),
            resets_at_ms: Some(now + 600_000),
            pace_percent: None,
            source: "server".to_owned(),
            note: None,
        }),
        secondary: None,
        model_groups: vec![
            ModelGroupQuotaSnapshot {
                id: "gemini".to_owned(),
                name: "Gemini Models".to_owned(),
                description: Some("Gemini Neon".to_owned()),
                primary: Some(QuotaWindowSnapshot {
                    label: "5h".to_owned(),
                    window_minutes: 300,
                    used_percent: Some(98.0),
                    resets_at_ms: Some(now + 600_000),
                    pace_percent: None,
                    source: "server".to_owned(),
                    note: None,
                }),
                secondary: None,
            },
            ModelGroupQuotaSnapshot {
                id: "3p".to_owned(),
                name: "Claude and GPT models".to_owned(),
                description: Some("Claude Sonnet".to_owned()),
                primary: Some(QuotaWindowSnapshot {
                    label: "5h".to_owned(),
                    window_minutes: 300,
                    used_percent: Some(12.0),
                    resets_at_ms: Some(now + 600_000),
                    pace_percent: None,
                    source: "server".to_owned(),
                    note: None,
                }),
                secondary: None,
            },
        ],
        cooldown_until_ms: None,
        note: None,
        updated_at_ms: now,
    };

    let (gem_w5, _) = resolve_windows_for_model(&cached, "gemini-4-neon-medium", now);
    assert_eq!(gem_w5.and_then(|w| w.used_percent), Some(98.0));

    let (claude_w5, _) = resolve_windows_for_model(&cached, "claude-sonnet-5", now);
    assert_eq!(claude_w5.and_then(|w| w.used_percent), Some(12.0));

    circuit_breaker::reset_all_for_tests();
    let eval_gemini = evaluate_provider_candidate(
        PROVIDER_ANTIGRAVITY,
        "gemini-4-neon-medium",
        "medium",
        Some(&cached),
        0,
        0,
        0,
        now,
    );
    assert!(!eval_gemini.admitted);

    let eval_claude = evaluate_provider_candidate(
        PROVIDER_ANTIGRAVITY,
        "claude-sonnet-5",
        "medium",
        Some(&cached),
        0,
        0,
        0,
        now,
    );
    assert!(eval_claude.admitted);
    assert!((eval_claude.headroom_pct - (AUTONOMOUS_5H_CAP_PCT - 12.0)).abs() < 0.1);
}

#[test]
fn canary_mode_allows_cold_start_codex_at_concurrency_one_and_caps_turns() {
    circuit_breaker::reset_all_for_tests();
    let now = 1_800_000_000_000_i64;
    let cold = evaluate_provider_candidate(
        PROVIDER_CODEX,
        "gpt-5.4",
        "medium",
        None,
        0,
        0,
        0,
        now,
    );
    assert!(cold.admitted);
    assert!(cold.canary_mode);

    let busy = evaluate_provider_candidate(
        PROVIDER_CODEX,
        "gpt-5.4",
        "medium",
        None,
        0,
        0,
        1,
        now,
    );
    assert!(!busy.admitted);

    let capped = evaluate_provider_candidate(
        PROVIDER_CODEX,
        "gpt-5.4",
        "medium",
        None,
        0,
        CANARY_MAX_5H_TURNS,
        0,
        now,
    );
    assert!(!capped.admitted);
}

#[test]
fn circuit_breaker_opens_on_two_failures_and_detects_identical_error_loops() {
    circuit_breaker::reset_all_for_tests();
    let now = 1_800_000_000_000_i64;
    assert!(circuit_breaker::record_failure("cli:test", "503", false, None, now).is_none());
    assert!(circuit_breaker::record_failure("cli:test", "503", false, None, now).is_some());
    assert!(circuit_breaker::check_open_until("cli:test", now + 1_000).is_some());
    circuit_breaker::record_success("cli:test");
    assert!(circuit_breaker::check_open_until("cli:test", now + 1_000).is_none());

    assert!(!circuit_breaker::record_step_error_fingerprint(
        "proj_1",
        "timeline_rough_cut",
        "max_static_span",
        "5.2"
    ));
    assert!(circuit_breaker::record_step_error_fingerprint(
        "proj_1",
        "timeline_rough_cut",
        "max_static_span",
        "5.2"
    ));
}

#[test]
fn ephemeral_cli_command_rejects_unknown_provider() {
    let err = build_ephemeral_cli_command(
        "unknown_cli",
        "model",
        "medium",
        &PathBuf::from("."),
        &[],
        None,
    )
    .unwrap_err();
    assert!(err.contains("non supporté"));
}
