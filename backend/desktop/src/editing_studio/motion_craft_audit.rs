//! Pré-filtre statique Rust (< 1 ms) pour les scènes LiveScene `custom_html`,
//! construction sécurisée du contrat `job.json` (fix fuite `overriddenElementIds` / `strictEditability`),
//! et détection d'anti-monotonie LiveScene (`S_max <= 2`) pour `retention_audit.rs` (Lot M3-v1).

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::composition::Composition;
use crate::niche_forge::store_skills::DesignTokens;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaticScriptIssue {
    pub code: String,
    pub severity: String,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaticScriptAuditReport {
    pub passed: bool,
    pub issues: Vec<StaticScriptIssue>,
    pub warnings: Vec<StaticScriptIssue>,
}

/// Pré-filtre statique pur (< 1 ms, avant tout spawn Edge) appliqué uniquement aux scripts
/// `custom_html` (jamais aux 8 composants natifs de `motion-craft-stage.html`).
pub fn audit_custom_html_static(script: &str) -> StaticScriptAuditReport {
    let mut issues = Vec::new();
    let mut warnings = Vec::new();

    if script.trim().is_empty() {
        return StaticScriptAuditReport {
            passed: true,
            issues,
            warnings,
        };
    }

    let stripped = strip_js_comments(script);

    let blocking_rules: [(&str, &str, &str); 7] = [
        (
            "requestAnimationFrame",
            "NON_DETERMINISTIC_RAF",
            "requestAnimationFrame est interdit : piloter l'animation uniquement via window.__timelines / window.__tcOnSeek(t).",
        ),
        (
            "setInterval(",
            "NON_DETERMINISTIC_TIMER",
            "setInterval est interdit : utiliser des horodatages absolus dans gsap.timeline({ paused: true }).",
        ),
        (
            "setTimeout(",
            "NON_DETERMINISTIC_TIMER",
            "setTimeout est interdit : utiliser la timeline déterministe GSAP.",
        ),
        (
            "Date.now(",
            "NON_DETERMINISTIC_CLOCK",
            "Date.now() est interdit : utiliser le temps t fourni par window.__tcSeek(t).",
        ),
        (
            "performance.now(",
            "NON_DETERMINISTIC_CLOCK",
            "performance.now() est interdit : utiliser le temps déterministe t.",
        ),
        (
            "Math.random(",
            "NON_DETERMINISTIC_RANDOM",
            "Math.random() nu est interdit : utiliser un PRNG déterministe seedé (ex. mulberry32).",
        ),
        (
            "new Date(",
            "NON_DETERMINISTIC_CLOCK",
            "new Date() sans horodatage fixe compromet le déterminisme frame-par-frame.",
        ),
    ];

    let mut seen_codes: HashSet<&str> = HashSet::new();
    for (needle, code, msg) in blocking_rules {
        if contains_identifier_or_call(&stripped, needle) && seen_codes.insert(code) {
            issues.push(StaticScriptIssue {
                code: code.to_owned(),
                severity: "blocking".to_owned(),
                message: msg.to_owned(),
            });
        }
    }

    if has_infinite_gsap_repeat(&stripped) {
        issues.push(StaticScriptIssue {
            code: "INFINITE_REPEAT".to_owned(),
            severity: "blocking".to_owned(),
            message: "repeat: -1 est interdit sous __tcSeek(t) : calculer un nombre fini d'itérations dérivé de durationSec.".to_owned(),
        });
    }

    if stripped.contains(".fromTo(") && !stripped.contains("immediateRender") {
        warnings.push(StaticScriptIssue {
            code: "LATE_FROMTO_NO_IMMEDIATE_RENDER".to_owned(),
            severity: "warning".to_owned(),
            message: "Un appel .fromTo() sans immediateRender: false peut écraser l'état initial avant son déclenchement.".to_owned(),
        });
    }

    if has_linear_ease(&stripped) && !stripped.contains("living") && !stripped.contains("camera") {
        warnings.push(StaticScriptIssue {
            code: "LINEAR_EASE_USED".to_owned(),
            severity: "warning".to_owned(),
            message: "ease: \"linear\" / \"none\" détecté : réserver strictement au Living Hold caméra ou curseur continu, jamais aux entrées/sorties.".to_owned(),
        });
    }

    StaticScriptAuditReport {
        passed: issues.is_empty(),
        issues,
        warnings,
    }
}

/// Valide un script `custom_html` et retourne une erreur JSON structurée lisible en cas de blocage.
pub fn validate_custom_html_static_blocking(script: &str) -> Result<StaticScriptAuditReport, String> {
    let report = audit_custom_html_static(script);
    if report.passed {
        Ok(report)
    } else {
        let payload = json!({
            "ok": false,
            "stage": "static_script_audit",
            "audit": report,
        });
        Err(format!(
            "Rendu Motion Craft refusé (pré-filtre statique Rust) : {}",
            serde_json::to_string(&payload).unwrap_or_default()
        ))
    }
}

/// Construit les champs d'audit transmis à `job.json` pour `studio-motion-craft-render.mjs`.
/// Corrige la fuite `C4` :
/// - `strictEditability` reste actif pour tout appel agent même si un autre élément porte une retouche humaine.
/// - Seuls les `overriddenElementIds` sont exemptés de collision/marge (sauf geste humain direct `from_studio_ui`).
pub fn build_renderer_audit_job_fields(
    tokens: &DesignTokens,
    from_studio_ui: bool,
    overridden_element_ids: &[String],
    strict_editability: bool,
    full_bleed: bool,
    use_three: bool,
) -> Value {
    json!({
        "bottomSafeZonePx": tokens.bottom_safe_zone_px,
        "allowHumanOverrideWarnings": from_studio_ui,
        "fromStudioUi": from_studio_ui,
        "overriddenElementIds": overridden_element_ids,
        "strictEditability": strict_editability,
        "fullBleed": full_bleed,
        "useThree": use_three,
        "designTokens": tokens,
    })
}

/// Série consécutive monotone de `>= 3` clips LiveScene partageant le même `(component, presetId)`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveSceneMonotonyRun {
    pub signature: String,
    pub count: usize,
    pub start_us: i64,
    pub duration_us: i64,
    pub clip_ids: Vec<String>,
}

/// Détecte la première série de `>= 3` clips LiveScene consécutifs partageant le même
/// `(component, presetId)` sur les pistes visibles et actives.
pub fn detect_livescene_format_monotony(
    comp: &Composition,
    visible_tracks: &HashSet<&str>,
) -> Option<LiveSceneMonotonyRun> {
    if comp.motion_craft_recipes.len() < 3 {
        return None;
    }
    let mut clips: Vec<(&str, i64, i64, String)> = comp
        .video_clips
        .iter()
        .filter(|clip| {
            visible_tracks.contains(clip.track_id.as_str())
                && !comp.disabled_clip_ids.contains(&clip.clip_id)
        })
        .filter_map(|clip| {
            let recipe = comp.motion_craft_recipes.get(&clip.clip_id)?;
            let preset_id = recipe
                .params
                .get("presetId")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let sig = match preset_id {
                Some(pid) => format!("{}:{pid}", recipe.component.as_str()),
                None => recipe.component.as_str().to_owned(),
            };
            Some((clip.clip_id.as_str(), clip.start_us, clip.duration_us, sig))
        })
        .collect();

    clips.sort_by_key(|(_, start_us, _, _)| *start_us);

    let mut run_sig = String::new();
    let mut run_ids: Vec<String> = Vec::new();
    let mut run_start = 0i64;
    let mut run_end = 0i64;

    for (clip_id, start_us, duration_us, sig) in clips {
        if sig == run_sig {
            run_ids.push(clip_id.to_owned());
            run_end = run_end.max(start_us + duration_us);
        } else {
            if run_ids.len() >= 3 {
                return Some(LiveSceneMonotonyRun {
                    signature: run_sig,
                    count: run_ids.len(),
                    start_us: run_start,
                    duration_us: (run_end - run_start).max(0),
                    clip_ids: run_ids,
                });
            }
            run_sig = sig;
            run_ids = vec![clip_id.to_owned()];
            run_start = start_us;
            run_end = start_us + duration_us;
        }
    }

    if run_ids.len() >= 3 {
        Some(LiveSceneMonotonyRun {
            signature: run_sig,
            count: run_ids.len(),
            start_us: run_start,
            duration_us: (run_end - run_start).max(0),
            clip_ids: run_ids,
        })
    } else {
        None
    }
}

fn strip_js_comments(src: &str) -> String {
    let bytes = src.as_bytes();
    let mut out = String::with_capacity(src.len());
    let mut i = 0usize;
    let mut in_single = false;
    let mut in_double = false;
    let mut in_template = false;
    let mut escaped = false;

    while i < bytes.len() {
        let ch = bytes[i] as char;
        if in_single || in_double || in_template {
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if (in_single && ch == '\'')
                || (in_double && ch == '"')
                || (in_template && ch == '`')
            {
                in_single = false;
                in_double = false;
                in_template = false;
            }
            i += 1;
            continue;
        }
        if ch == '/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if ch == '/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
            out.push(' ');
            continue;
        }
        if ch == '\'' {
            in_single = true;
        } else if ch == '"' {
            in_double = true;
        } else if ch == '`' {
            in_template = true;
        }
        out.push(ch);
        i += 1;
    }
    out
}

fn contains_identifier_or_call(src: &str, needle: &str) -> bool {
    let mut start = 0usize;
    while let Some(pos) = src[start..].find(needle) {
        let abs = start + pos;
        let prev_ok = abs == 0
            || !src[..abs]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$');
        if prev_ok {
            return true;
        }
        start = abs + needle.len();
    }
    false
}

fn has_infinite_gsap_repeat(src: &str) -> bool {
    let compact: String = src.chars().filter(|c| !c.is_whitespace()).collect();
    compact.contains("repeat:-1")
}

fn has_linear_ease(src: &str) -> bool {
    let compact: String = src.chars().filter(|c| !c.is_whitespace()).collect();
    compact.contains("ease:\"linear\"")
        || compact.contains("ease:'linear'")
        || compact.contains("ease:\"none\"")
        || compact.contains("ease:'none'")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::composition::VideoClip;
    use crate::editing_studio::motion_craft::MotionCraftComponentId;
    use crate::editing_studio::motion_craft_recipes::MotionCraftClipRecipe;

    #[test]
    fn static_audit_blocks_non_deterministic_apis_and_ignores_comments() {
        let clean = r#"
            // requestAnimationFrame interdit dans un commentaire uniquement
            /* Date.now() dans un bloc commentaire */
            const tl = gsap.timeline({ paused: true });
            tl.fromTo('#hero', { opacity: 0 }, { opacity: 1, duration: 0.4, immediateRender: false }, 0.2);
            window.__timelines = { main: tl };
        "#;
        let ok = audit_custom_html_static(clean);
        assert!(ok.passed, "{ok:?}");
        assert!(ok.warnings.is_empty(), "{ok:?}");

        let bad = r#"
            requestAnimationFrame(() => {});
            const t = Date.now();
            const r = Math.random();
            gsap.to('#a', { x: 10, repeat: -1 });
        "#;
        let fail = audit_custom_html_static(bad);
        assert!(!fail.passed);
        let codes: Vec<&str> = fail.issues.iter().map(|i| i.code.as_str()).collect();
        assert!(codes.contains(&"NON_DETERMINISTIC_RAF"));
        assert!(codes.contains(&"NON_DETERMINISTIC_CLOCK"));
        assert!(codes.contains(&"NON_DETERMINISTIC_RANDOM"));
        assert!(codes.contains(&"INFINITE_REPEAT"));
    }

    #[test]
    fn static_audit_warns_on_fromto_without_immediate_render() {
        let script = r#"tl.fromTo('#box', { y: 20 }, { y: 0, duration: 0.4 }, 0.5);"#;
        let rep = audit_custom_html_static(script);
        assert!(rep.passed);
        assert!(
            rep.warnings
                .iter()
                .any(|w| w.code == "LATE_FROMTO_NO_IMMEDIATE_RENDER")
        );
    }

    #[test]
    fn job_fields_preserve_strict_editability_when_agent_updates_scene_with_human_overrides() {
        let tokens = DesignTokens::default();
        let fields = build_renderer_audit_job_fields(
            &tokens,
            false,
            &["hero_title".to_owned()],
            true,
            false,
            false,
        );
        assert_eq!(fields["allowHumanOverrideWarnings"], false);
        assert_eq!(fields["strictEditability"], true);
        assert_eq!(fields["overriddenElementIds"], json!(["hero_title"]));
        assert_eq!(fields["designTokens"]["allowNeonGlow"], false);
        assert_eq!(fields["designTokens"]["maxNestedBoxes"], 1);
    }

    #[test]
    fn monotony_detector_flags_three_consecutive_identical_livescenes() {
        let mut comp = Composition::blank("proj_mono", "Mono");
        let track_id = comp.tracks[0].track_id.clone();
        for idx in 0..3 {
            let clip_id = format!("mc_{idx}");
            comp.video_clips.push(VideoClip {
                clip_id: clip_id.clone(),
                asset_id: format!("a_{idx}"),
                track_id: track_id.clone(),
                start_us: (idx as i64) * 3_000_000,
                duration_us: 3_000_000,
                source_in_us: 0,
            });
            comp.motion_craft_recipes.insert(
                clip_id,
                MotionCraftClipRecipe {
                    component: MotionCraftComponentId::KineticStatHero,
                    duration_sec: 3.0,
                    fps: 30,
                    aspect_ratio: "16:9".to_owned(),
                    width: 1920,
                    height: 1080,
                    channel_id: None,
                    params: json!({ "targetValue": 42 }),
                    scene_overrides: None,
                    design_tokens_override: None,
                    linked_sfx_clip_ids: Vec::new(),
                    output_mp4_path: String::new(),
                    cache_key: String::new(),
                    updated_at_ms: 0,
                    source_in_sec: 0.0,
                    scene_duration_sec: None,
                    mp4_dirty: false,
                },
            );
        }
        let visible: HashSet<&str> = comp
            .tracks
            .iter()
            .filter(|t| t.visible)
            .map(|t| t.track_id.as_str())
            .collect();
        let run = detect_livescene_format_monotony(&comp, &visible).expect("monotony expected");
        assert_eq!(run.signature, "kinetic_stat_hero");
        assert_eq!(run.count, 3);
        assert_eq!(run.duration_us, 9_000_000);
    }
}
