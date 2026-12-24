//! [GELÉ / LEGACY — Lot LS4-C] Aucun nouvel usage : toute nouvelle scène animée passe par
//! `motion_craft.rs` (LiveScene, composant `custom_html` pour du HTML/CSS/SVG + GSAP libre).
//! Ce module reste en service pour les compositions et gabarits existants.
//!
//! Contrat déclaratif unique pour les animations riches rendues hors Rust
//! (`CodeMotionSpec`), afin de ne pas ajouter de motif ad hoc aux moteurs
//! egui/PixiJS/HyperFrames.
//!
//! Le code fourni par un template est une source locale, bornée, sans accès
//! réseau ni horloge implicite : les runtimes ne peuvent évaluer la scène que
//! via le harnais déterministe `renderAt(timeUs, durationUs, width, height,
//! params, seed)`.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const MAX_ENTRY_SOURCE_BYTES: usize = 64 * 1024;
const HTML_CSS_RUNTIME_VERSION: &str = "html-css-1";
const HTML_CSS_RUNTIME_SHA256: &str =
    "ae9565ca307e03c210be8d992319dfa2b073695a52097a14b64580827b12d5ee";
const MOTION_TIMELINE_RUNTIME_VERSION: &str = "motion-timeline-1";
const MOTION_TIMELINE_RUNTIME_SHA256: &str =
    "55d3ce2f02052ee18493d789a7fb4f3e2da57f6297b5c418278e4b8a757f94eb";
const GSAP_RUNTIME_VERSION: &str = "gsap-3.14.2";
const GSAP_RUNTIME_SHA256: &str =
    "c174bfce53a729418d57a8ad8625e7247c793a22fef8e2851e3cfa3de9cd8280";
const THREE_RUNTIME_VERSION: &str = "three-0.180.0";
const THREE_RUNTIME_SHA256: &str =
    "e2b5ee6bccd38fd6d8a2428546b83c5f2426d84b152ef82be8055556e3b40eb6";

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CodeMotionEngine {
    HtmlCssAnimated,
    MotionLocal,
    GsapLocal,
    ThreeLocal,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CodeMotionSpec {
    pub engine: CodeMotionEngine,
    /// HTML/CSS/JS local pur, borné à 64 Ko.
    pub entry_source: String,
    /// Version épinglée du runtime local (auto-résolue si omise en CLI).
    #[serde(default)]
    pub runtime_version: String,
    /// SHA-256 du bundle de runtime local autorisé (auto-résolu si omis en CLI).
    #[serde(default)]
    pub runtime_sha256: String,
    #[serde(default)]
    pub deterministic_seed: u64,
    #[serde(default)]
    pub badge_label: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodeMotionRuntimeInfo {
    pub engine: CodeMotionEngine,
    pub runtime_version: &'static str,
    pub runtime_sha256: &'static str,
    pub entry_contract: &'static str,
    pub recommended_for: &'static str,
}

pub fn canonical_runtime(engine: CodeMotionEngine) -> (&'static str, &'static str) {
    match engine {
        CodeMotionEngine::HtmlCssAnimated => (HTML_CSS_RUNTIME_VERSION, HTML_CSS_RUNTIME_SHA256),
        CodeMotionEngine::MotionLocal => (
            MOTION_TIMELINE_RUNTIME_VERSION,
            MOTION_TIMELINE_RUNTIME_SHA256,
        ),
        CodeMotionEngine::GsapLocal => (GSAP_RUNTIME_VERSION, GSAP_RUNTIME_SHA256),
        CodeMotionEngine::ThreeLocal => (THREE_RUNTIME_VERSION, THREE_RUNTIME_SHA256),
    }
}

pub fn normalize_code_motion(spec: &mut CodeMotionSpec) {
    let (canonical_version, canonical_sha256) = canonical_runtime(spec.engine);
    if spec.runtime_version.trim().is_empty() {
        spec.runtime_version = canonical_version.to_owned();
    }
    if spec.runtime_sha256.trim().is_empty() {
        spec.runtime_sha256 = canonical_sha256.to_owned();
    }
}

pub fn code_motion_runtimes_summary() -> Vec<CodeMotionRuntimeInfo> {
    vec![
        CodeMotionRuntimeInfo {
            engine: CodeMotionEngine::HtmlCssAnimated,
            runtime_version: HTML_CSS_RUNTIME_VERSION,
            runtime_sha256: HTML_CSS_RUNTIME_SHA256,
            entry_contract: "HTML/CSS pur avec animations CSS/WAAPI déterministes (sans <script>).",
            recommended_for: "Cartes UI, badges, tableaux, mises en page CSS animées légères.",
        },
        CodeMotionRuntimeInfo {
            engine: CodeMotionEngine::MotionLocal,
            runtime_version: MOTION_TIMELINE_RUNTIME_VERSION,
            runtime_sha256: MOTION_TIMELINE_RUNTIME_SHA256,
            entry_contract: "JS local exposant globalThis.renderAt(timeUs, durationUs, width, height, params, seed) et optionnellement globalThis.init(stage, width, height, params, seed) avec TrackContentTimeline.",
            recommended_for: "Animations JS légères, SVG paramétriques et timelines TrackContentTimeline.",
        },
        CodeMotionRuntimeInfo {
            engine: CodeMotionEngine::GsapLocal,
            runtime_version: GSAP_RUNTIME_VERSION,
            runtime_sha256: GSAP_RUNTIME_SHA256,
            entry_contract: "JS local avec GSAP 3.14.2 embarqué exposant globalThis.init(stage, width, height, params, seed) (avec gsap.timeline()) et/ou globalThis.renderAt(timeUs, durationUs, width, height, params, seed).",
            recommended_for: "Infographies SVG multicouches, stagger, Trim Paths, chorégraphies complexes niveau After Effects + Illustrator.",
        },
        CodeMotionRuntimeInfo {
            engine: CodeMotionEngine::ThreeLocal,
            runtime_version: THREE_RUNTIME_VERSION,
            runtime_sha256: THREE_RUNTIME_SHA256,
            entry_contract: "Module ES avec `import * as THREE from 'three'` exposant globalThis.renderAt(...) (et optionnellement globalThis.init(...)).",
            recommended_for: "Scènes 3D produit, caméras 3D, géométries et éclairages Three.js.",
        },
    ]
}

pub(crate) fn bundled_runtime(
    engine: CodeMotionEngine,
    version: &str,
    expected_sha256: &str,
) -> Result<&'static [u8], String> {
    let (allowed_version, allowed_sha256, bytes): (&str, &str, &[u8]) = match engine {
        CodeMotionEngine::HtmlCssAnimated => (
            HTML_CSS_RUNTIME_VERSION,
            HTML_CSS_RUNTIME_SHA256,
            include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../resources/motion-runtimes/html-css-1/runtime.js"
            )),
        ),
        CodeMotionEngine::MotionLocal => (
            MOTION_TIMELINE_RUNTIME_VERSION,
            MOTION_TIMELINE_RUNTIME_SHA256,
            include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../resources/motion-runtimes/motion-timeline-1/runtime.js"
            )),
        ),
        CodeMotionEngine::GsapLocal => (
            GSAP_RUNTIME_VERSION,
            GSAP_RUNTIME_SHA256,
            include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../resources/motion-runtimes/gsap-3.14.2/gsap.min.js"
            )),
        ),
        CodeMotionEngine::ThreeLocal => (
            THREE_RUNTIME_VERSION,
            THREE_RUNTIME_SHA256,
            include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../resources/motion-runtimes/three-0.180.0/three.module.min.js"
            )),
        ),
    };
    if version != allowed_version {
        return Err(format!(
            "Le runtime « {version} » n'est pas embarqué pour le moteur {engine:?}."
        ));
    }
    if !expected_sha256.eq_ignore_ascii_case(allowed_sha256) {
        return Err(format!(
            "Le SHA-256 déclaré pour « {version} » ne correspond pas au runtime local autorisé."
        ));
    }
    let actual_sha256 = format!("{:x}", Sha256::digest(bytes));
    if !actual_sha256.eq_ignore_ascii_case(expected_sha256) {
        return Err(format!(
            "L'intégrité du runtime embarqué « {version} » est invalide."
        ));
    }
    Ok(bytes)
}

/// Refuse toute construction non déterministe ou toute sortie réseau.
pub fn validate_code_motion(spec: &CodeMotionSpec) -> Result<(), String> {
    let source = spec.entry_source.trim();
    if source.is_empty() || spec.entry_source.len() > MAX_ENTRY_SOURCE_BYTES {
        return Err("Le code de motion doit être renseigné et tenir sous 64 Ko.".into());
    }
    if source.chars().any(|character| {
        character.is_control() && !character.is_ascii_whitespace()
    }) {
        return Err("Le code de motion contient un caractère de contrôle interdit.".into());
    }
    if spec.runtime_version.trim().is_empty() || spec.runtime_version.len() > 64 {
        return Err("La version du runtime de motion est invalide.".into());
    }
    if spec.runtime_sha256.len() != 64
        || !spec
            .runtime_sha256
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit())
    {
        return Err("Le SHA-256 du runtime de motion est invalide.".into());
    }
    bundled_runtime(
        spec.engine,
        &spec.runtime_version,
        &spec.runtime_sha256,
    )?;
    if let Some(label) = &spec.badge_label
        && (label.trim().is_empty() || label.len() > 120)
    {
        return Err("Le badge du motion est invalide.".into());
    }
    let compact = source
        .chars()
        .filter(|character| !character.is_ascii_whitespace())
        .collect::<String>()
        .to_ascii_lowercase();
    for forbidden in [
        "http:",
        "https:",
        "ws:",
        "wss:",
        "://",
        "\"//",
        "'//",
        "`//",
        "(//",
        "src=//",
        "href=//",
        "fetch(",
        "xmlhttprequest",
        "websocket",
        "eventsource",
        "sendbeacon",
        "math.random(",
        "date.now(",
        "performance.now(",
        "timeorigin",
        "crypto.",
        "randomuuid",
        "getrandomvalues",
        "requestanimationframe(",
        "settimeout(",
        "setinterval(",
        "import(",
        "eval(",
        "newfunction(",
        "@import",
        "document.cookie",
        "localstorage",
        "indexeddb",
        "window.parent",
        "window.top",
        "window.opener",
        "<iframe",
        "<object",
        "<embed",
        "<link",
        "<meta",
    ] {
        if compact.contains(forbidden) {
            return Err(format!(
                "Le code de motion contient une instruction non déterministe ou réseau interdite : {forbidden}."
            ));
        }
    }
    let mut scan = compact.as_str();
    while let Some(pos) = scan.find("url(") {
        let after = scan[pos + 4..].trim_start_matches(['"', '\'']);
        if !after.starts_with('#') {
            return Err(
                "Le code de motion n'autorise url(...) que pour les références SVG locales (#id)."
                    .into(),
            );
        }
        scan = &scan[pos + 4..];
    }
    if spec.engine == CodeMotionEngine::HtmlCssAnimated
        && (compact.contains("<script") || compact.contains("</script"))
    {
        return Err(
            "Le moteur HTML/CSS animé n'accepte pas de balise <script> : utilisez motion_local."
                .into(),
        );
    }
    if spec.engine == CodeMotionEngine::GsapLocal {
        if !compact.contains("renderat") && !compact.contains("init") {
            return Err(
                "Le source gsap_local doit exposer globalThis.init(stage, width, height, params, seed) ou globalThis.renderAt(timeUs, durationUs, width, height, params, seed)."
                    .into(),
            );
        }
    } else if spec.engine != CodeMotionEngine::HtmlCssAnimated && !compact.contains("renderat") {
        return Err(
            "Le source motion_local/Three.js doit exposer globalThis.renderAt(timeUs, durationUs, width, height, params, seed)."
                .into(),
        );
    }
    if compact.contains("import")
        && (spec.engine != CodeMotionEngine::ThreeLocal
            || compact.matches("import").count() != compact.matches("import*as").count()
            || compact.replace("from\"three\"", "").replace("from'three'", "").contains("from\"")
            || compact.replace("from\"three\"", "").replace("from'three'", "").contains("from'"))
        {
            return Err("Seul un import statique local du bundle three est autorisé.".into());
        }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(source: &str) -> CodeMotionSpec {
        CodeMotionSpec {
            engine: CodeMotionEngine::HtmlCssAnimated,
            entry_source: source.into(),
            runtime_version: HTML_CSS_RUNTIME_VERSION.into(),
            runtime_sha256: HTML_CSS_RUNTIME_SHA256.into(),
            deterministic_seed: 7,
            badge_label: None,
        }
    }

    #[test]
    fn accepts_local_deterministic_css_and_comments_and_svg_local_urls() {
        validate_code_motion(&spec(
            ".card { opacity: 0.5; clip-path: url(#mask); fill: url('#grad'); }",
        ))
        .unwrap();
        let mut commented = spec("// entrée fluide\nglobalThis.renderAt = () => {};");
        commented.engine = CodeMotionEngine::MotionLocal;
        commented.runtime_version = MOTION_TIMELINE_RUNTIME_VERSION.into();
        commented.runtime_sha256 = MOTION_TIMELINE_RUNTIME_SHA256.into();
        validate_code_motion(&commented).unwrap();
    }

    #[test]
    fn rejects_network_and_implicit_clock() {
        for forbidden in [
            "<img src=\"https://example.com/x.png\">",
            "fetch('/api')",
            "Math.random()",
            "requestAnimationFrame(tick)",
            "Date.now()",
            "performance.timeOrigin",
            "crypto.getRandomValues(new Uint8Array(1))",
            "background:url(//example.com/x.png)",
            "background:url(https://example.com/x.png)",
        ] {
            assert!(
                validate_code_motion(&spec(forbidden)).is_err(),
                "{forbidden} doit être refusé"
            );
        }
    }

    #[test]
    fn rejects_mismatched_runtime_and_oversized_source() {
        let mut bad = spec(".card{}");
        bad.runtime_version = "motion-timeline-0".into();
        assert!(validate_code_motion(&bad).is_err());
        let mut bad_digest = spec(".card{}");
        bad_digest.runtime_sha256 = "a".repeat(64);
        assert!(validate_code_motion(&bad_digest).is_err());
        assert!(validate_code_motion(&spec(&"x".repeat(MAX_ENTRY_SOURCE_BYTES + 1))).is_err());
    }

    #[test]
    fn accepts_only_pinned_motion_gsap_and_three_runtimes() {
        for (engine, version, digest) in [
            (
                CodeMotionEngine::MotionLocal,
                MOTION_TIMELINE_RUNTIME_VERSION,
                MOTION_TIMELINE_RUNTIME_SHA256,
            ),
            (
                CodeMotionEngine::GsapLocal,
                GSAP_RUNTIME_VERSION,
                GSAP_RUNTIME_SHA256,
            ),
            (
                CodeMotionEngine::ThreeLocal,
                THREE_RUNTIME_VERSION,
                THREE_RUNTIME_SHA256,
            ),
        ] {
            let mut motion = spec("globalThis.renderAt = () => {};");
            motion.engine = engine;
            motion.runtime_version = version.into();
            motion.runtime_sha256 = digest.into();
            validate_code_motion(&motion).unwrap();
            assert!(!bundled_runtime(engine, version, digest).unwrap().is_empty());

            motion.entry_source = "globalThis.animate = () => {};".into();
            assert!(validate_code_motion(&motion).is_err());
            if engine == CodeMotionEngine::GsapLocal {
                motion.entry_source = "globalThis.init = (stage) => { gsap.to(stage, { opacity: 1 }); };".into();
                validate_code_motion(&motion).unwrap();
            }
            if engine == CodeMotionEngine::ThreeLocal {
                motion.entry_source = "import { Scene } from 'three';globalThis.renderAt = () => {};".into();
                assert!(validate_code_motion(&motion).is_err());
                motion.entry_source = "import * as THREE from 'https://example.test/three.js';globalThis.renderAt = () => {};".into();
                assert!(validate_code_motion(&motion).is_err());
            }
        }
    }

    #[test]
    fn normalizes_omitted_runtime_metadata_to_canonical_bundle() {
        let mut gsap: CodeMotionSpec = serde_json::from_str(
            r#"{"engine":"gsap_local","entrySource":"globalThis.init=(stage)=>{gsap.to(stage,{opacity:1});};"}"#,
        )
        .unwrap();
        assert!(gsap.runtime_version.is_empty());
        assert!(gsap.runtime_sha256.is_empty());
        normalize_code_motion(&mut gsap);
        assert_eq!(gsap.runtime_version, GSAP_RUNTIME_VERSION);
        assert_eq!(gsap.runtime_sha256, GSAP_RUNTIME_SHA256);
        validate_code_motion(&gsap).unwrap();
    }
}
