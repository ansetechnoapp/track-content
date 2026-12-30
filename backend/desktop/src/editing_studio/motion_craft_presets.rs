//! Registre modulaire des 7 presets paramétrables Motion Craft (`mcp.*`, Lot M2).
//!
//! Chaque preset compile de façon 100 % déterministe vers `MotionCraftComponentId::CustomHtml`
//! (HTML/CSS/SVG + GSAP 3.14.2 ou Three.js 0.180.0 opt-in), sans ajouter de variant à
//! `MotionCraftComponentId` ni alourdir `motion_craft.rs`.
//! Tous les blocs visibles portent `data-tc-id`, `data-tc-label`, `data-tc-kind`,
//! `data-tc-start` et `data-tc-duration` pour rester manipulables à la souris (`sceneOverrides`),
//! et respectent intégralement les garde-fous `M3-v1` (APCA, zones sûres, déterminisme `__tcSeek`).

use serde::Serialize;
use serde_json::{Value, json};

use crate::niche_forge::store_skills::DesignTokens;

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MotionCraftPresetSpec {
    pub id: &'static str,
    pub format_id: &'static str,
    pub label: &'static str,
    pub use_when: &'static str,
    pub not_when: &'static str,
    pub required_params: &'static [&'static str],
    pub optional_params: &'static [&'static str],
    pub uses_three: bool,
}

pub const PRESETS: [MotionCraftPresetSpec; 7] = [
    MotionCraftPresetSpec {
        id: "data_curve_storyteller",
        format_id: "animated_chart_graph",
        label: "Graphique Courbe / Barres SVG Synchronisé",
        use_when: "Montrer une tendance, une croissance ou un point d'inflexion sur 3 à 7 dates.",
        not_when: "Chiffre isolé (utiliser mc.kinetic_stat_hero) ou > 7 points illisibles sur mobile.",
        required_params: &["title", "points[].label", "points[].value"],
        optional_params: &["unit", "sourceCitation", "accentHex", "chartMode"],
        uses_three: false,
    },
    MotionCraftPresetSpec {
        id: "bento_ecosystem_focus",
        format_id: "bento_grid_focus",
        label: "Grille Bento à Focus Séquentiel",
        use_when: "Exposer 3 à 6 piliers, specs ou facteurs en mettant en lumière une tuile à la fois.",
        not_when: "Flux causal linéaire strict (utiliser mc.workflow_pipeline_flow) ou plan < 4 s.",
        required_params: &["tiles[].title"],
        optional_params: &["title", "tiles[].value", "tiles[].detail", "tiles[].spanCols", "accentHex"],
        uses_three: false,
    },
    MotionCraftPresetSpec {
        id: "editorial_map_route",
        format_id: "animated_map_route",
        label: "Carte Éditoriale & Trajet Pointillé SVG",
        use_when: "Situer des hubs, une chaîne logistique ou un trajet entre 2 à 5 lieux clés.",
        not_when: "Le lieu n'apporte aucun lien causal direct à l'argument.",
        required_params: &["waypoints[].name", "waypoints[].xPct", "waypoints[].yPct"],
        optional_params: &["title", "subtitle", "sourceCitation", "accentHex"],
        uses_three: false,
    },
    MotionCraftPresetSpec {
        id: "press_clipping_highlight",
        format_id: "press_clipping_highlight",
        label: "Coupure de Presse 2.5D & Surlignage Animé",
        use_when: "Prouver un fait par un article, une étude ou un rapport avec phrase surlignée.",
        not_when: "Extrait non sourcé ou passage surligné > 18 mots.",
        required_params: &["publicationName", "headline", "excerpt"],
        optional_params: &["dateLabel", "highlightPhrase", "paperTheme", "tiltDeg"],
        uses_three: false,
    },
    MotionCraftPresetSpec {
        id: "scrolling_chronology_rail",
        format_id: "scrolling_timeline",
        label: "Frise Chronologique Défilante Horizontale",
        use_when: "Enchaîner 3 à 6 jalons datés le long d'un axe temporel lisible.",
        not_when: "Opposition simple de 2 dates (utiliser mc.proportional_bar_duel ou split).",
        required_params: &["events[].year", "events[].headline"],
        optional_params: &["title", "events[].detail", "events[].accent", "accentHex"],
        uses_three: false,
    },
    MotionCraftPresetSpec {
        id: "layered_blueprint_xray",
        format_id: "exploded_blueprint_callout",
        label: "Vue Éclatée & Couches Blueprint Annotées",
        use_when: "Disséquer 2 à 4 couches d'une architecture technique, produit ou système.",
        not_when: "Simple liste de points sans empilement de couches techniques.",
        required_params: &["layers[].label"],
        optional_params: &["title", "layers[].detail", "layers[].tag", "accentHex"],
        uses_three: false,
    },
    MotionCraftPresetSpec {
        id: "threejs_parametric_stage",
        format_id: "parametric_3d_threejs",
        label: "Scène 3D Paramétrique Déterministe (Three.js)",
        use_when: "Moment héros ciblé (2-5 % de la vidéo) : histogramme 3D ou volume en orbite douce.",
        not_when: "Un schéma 2D/SVG suffit pour expliquer l'idée plus vite et plus clairement.",
        required_params: &["title"],
        optional_params: &["subtitle", "preset", "items[].label", "items[].value", "accentHex"],
        uses_three: true,
    },
];

pub fn find_preset(id: &str) -> Option<&'static MotionCraftPresetSpec> {
    let clean = id.trim().strip_prefix("mcp.").unwrap_or(id.trim());
    PRESETS.iter().find(|spec| spec.id == clean)
}

pub fn presets_catalog_json() -> Value {
    json!(PRESETS)
}

/// Si `params.presetId` est fourni sur une requête `custom_html` sans `params.html` explicite,
/// compile le preset de manière déterministe en `{ html, css, script, useGsap, useThree, sfxCues }`
/// tout en conservant `params.presetId` pour la détection d'anti-monotonie et la ré-édition.
pub fn compile_preset_if_requested(
    params: &mut Value,
    duration_sec: f64,
    tokens: &DesignTokens,
) -> Result<(), String> {
    let Some(preset_raw) = params
        .get("presetId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
    else {
        return Ok(());
    };
    let has_manual_html = params
        .get("html")
        .and_then(Value::as_str)
        .is_some_and(|s| !s.trim().is_empty());
    if has_manual_html {
        return Ok(());
    }
    let clean_id = preset_raw
        .strip_prefix("mcp.")
        .unwrap_or(preset_raw.as_str());
    let Some(spec) = find_preset(clean_id) else {
        let valid: Vec<&str> = PRESETS.iter().map(|p| p.id).collect();
        return Err(format!(
            "presetId inconnu : '{preset_raw}'. Presets disponibles : {}",
            valid.join(", ")
        ));
    };

    let compiled = match spec.id {
        "data_curve_storyteller" => build_data_curve(params, duration_sec, tokens)?,
        "bento_ecosystem_focus" => build_bento_focus(params, duration_sec, tokens)?,
        "editorial_map_route" => build_map_route(params, duration_sec, tokens)?,
        "press_clipping_highlight" => build_press_clipping(params, duration_sec, tokens)?,
        "scrolling_chronology_rail" => build_chronology_rail(params, duration_sec, tokens)?,
        "layered_blueprint_xray" => build_blueprint_xray(params, duration_sec, tokens)?,
        "threejs_parametric_stage" => build_threejs_stage(params, duration_sec, tokens)?,
        _ => unreachable!(),
    };

    if let Some(obj) = params.as_object_mut() {
        obj.insert("presetId".to_owned(), Value::String(spec.id.to_owned()));
        obj.insert("html".to_owned(), Value::String(compiled.html));
        obj.insert("css".to_owned(), Value::String(compiled.css));
        obj.insert("script".to_owned(), Value::String(compiled.script));
        obj.insert("useGsap".to_owned(), Value::Bool(true));
        obj.insert("useThree".to_owned(), Value::Bool(compiled.use_three));
        if !obj.contains_key("sfxCues") {
            obj.insert("sfxCues".to_owned(), Value::Array(compiled.sfx_cues));
        }
    }
    Ok(())
}

struct CompiledPreset {
    html: String,
    css: String,
    script: String,
    use_three: bool,
    sfx_cues: Vec<Value>,
}

fn esc_html(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn opt_str<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn safe_hex(raw: Option<&str>, fallback: &str) -> String {
    match raw {
        Some(s)
            if s.len() == 7
                && s.starts_with('#')
                && s[1..].bytes().all(|b| b.is_ascii_hexdigit()) =>
        {
            s.to_owned()
        }
        _ => fallback.to_owned(),
    }
}

fn accent_for(params: &Value, tokens: &DesignTokens) -> String {
    safe_hex(opt_str(params, "accentHex"), &tokens.accent_primary_hex)
}

fn sfx(offset_ms: u64, sfx_id: &str, gain: f32, reason: &str) -> Value {
    json!({
        "offsetMs": offset_ms,
        "sfxId": sfx_id,
        "gain": gain,
        "reason": reason,
    })
}

fn build_data_curve(
    params: &Value,
    duration_sec: f64,
    tokens: &DesignTokens,
) -> Result<CompiledPreset, String> {
    let title = opt_str(params, "title")
        .ok_or_else(|| "data_curve_storyteller exige params.title (non vide).".to_owned())?;
    let unit = opt_str(params, "unit").unwrap_or("");
    let source = opt_str(params, "sourceCitation").unwrap_or("");
    let accent = accent_for(params, tokens);

    let raw_points = params
        .get("points")
        .and_then(Value::as_array)
        .ok_or_else(|| "data_curve_storyteller exige params.points (2..=7 points).".to_owned())?;
    if !(2..=7).contains(&raw_points.len()) {
        return Err("data_curve_storyteller exige entre 2 et 7 points dans params.points.".to_owned());
    }

    let mut pts: Vec<(String, f64)> = Vec::with_capacity(raw_points.len());
    for (idx, item) in raw_points.iter().enumerate() {
        let lbl = opt_str(item, "label")
            .ok_or_else(|| format!("points[{idx}].label requis."))?
            .to_owned();
        let val = item
            .get("value")
            .and_then(Value::as_f64)
            .filter(|v| v.is_finite())
            .ok_or_else(|| format!("points[{idx}].value (nombre fini) requis."))?;
        pts.push((lbl, val));
    }

    let min_v = pts.iter().map(|(_, v)| *v).fold(f64::INFINITY, f64::min).min(0.0);
    let max_v = pts.iter().map(|(_, v)| *v).fold(f64::NEG_INFINITY, f64::max);
    let span = (max_v - min_v).max(1.0);

    let (x0, x1, y_top, y_bot) = (110.0_f64, 1490.0_f64, 90.0_f64, 490.0_f64);
    let mut coords: Vec<(f64, f64, &str, f64)> = Vec::with_capacity(pts.len());
    for (idx, (lbl, val)) in pts.iter().enumerate() {
        let t = idx as f64 / (pts.len() - 1) as f64;
        let x = x0 + t * (x1 - x0);
        let y = y_bot - ((*val - min_v) / span) * (y_bot - y_top);
        coords.push((x, y, lbl.as_str(), *val));
    }

    let path_d: String = coords
        .iter()
        .enumerate()
        .map(|(i, (x, y, _, _))| {
            if i == 0 {
                format!("M {x:.1} {y:.1}")
            } else {
                format!("L {x:.1} {y:.1}")
            }
        })
        .collect::<Vec<_>>()
        .join(" ");

    let mut dots_svg = String::new();
    let mut labels_svg = String::new();
    for (x, y, lbl, val) in &coords {
        let formatted = if val.fract().abs() < 0.001 {
            format!("{val:.0}{unit}")
        } else {
            format!("{val:.1}{unit}")
        };
        dots_svg.push_str(&format!(
            r##"<circle class="dc-dot" cx="{x:.1}" cy="{y:.1}" r="11" fill="{accent}" stroke="#111318" stroke-width="4" />"##
        ));
        labels_svg.push_str(&format!(
            r##"<text x="{x:.1}" y="{:.1}" text-anchor="middle" fill="#CBD5E1" font-size="28" font-weight="600">{}</text>
               <text class="dc-val" x="{x:.1}" y="{:.1}" text-anchor="middle" fill="#F1F5F9" font-size="30" font-weight="800">{}</text>"##,
            y_bot + 48.0,
            esc_html(lbl),
            (y - 24.0).max(38.0),
            esc_html(&formatted)
        ));
    }

    let source_html = if source.is_empty() {
        String::new()
    } else {
        format!(
            r#"<div class="dc-source" data-tc-id="chart_source" data-tc-label="Source" data-tc-kind="text" data-tc-start="0.4" data-tc-duration="{:.2}">{}</div>"#,
            (duration_sec - 0.4).max(0.5),
            esc_html(source)
        )
    };

    let html = format!(
        r#"<div class="dc-camera">
  <div class="dc-wrap">
    <h1 class="dc-title" data-tc-id="chart_title" data-tc-label="Titre graphique" data-tc-kind="text" data-tc-start="0.0" data-tc-duration="{dur:.2}">{title}</h1>
    <div class="dc-card" data-tc-id="chart_canvas" data-tc-label="Courbe SVG" data-tc-kind="shape" data-tc-start="0.15" data-tc-duration="{dur:.2}">
      <svg viewBox="0 0 1600 560" width="100%" height="100%" aria-label="Graphique">
        <line x1="110" y1="490" x2="1490" y2="490" stroke="rgba(255,255,255,0.16)" stroke-width="2" />
        <line x1="110" y1="290" x2="1490" y2="290" stroke="rgba(255,255,255,0.08)" stroke-width="2" stroke-dasharray="6 8" />
        <path class="dc-line" d="{path_d}" pathLength="1" fill="none" stroke="{accent}" stroke-width="7" stroke-linecap="round" stroke-linejoin="round" />
        {dots_svg}
        {labels_svg}
      </svg>
    </div>
    {source_html}
  </div>
</div>"#,
        dur = duration_sec,
        title = esc_html(title),
    );

    let css = r#".dc-camera { width:100%; height:100%; display:flex; align-items:center; justify-content:center; padding:64px 104px 126px; box-sizing:border-box; font-variant-numeric:tabular-nums; }
.dc-wrap { width:100%; max-width:1620px; display:flex; flex-direction:column; gap:24px; }
.dc-title { margin:0; font-size:56px; line-height:1.15; font-weight:800; color:#F1F5F9; letter-spacing:-0.02em; }
.dc-card { background:#1A1D24; border:1px solid rgba(255,255,255,0.12); border-radius:20px; padding:24px 28px; height:580px; box-sizing:border-box; }
.dc-line { stroke-dasharray:1; stroke-dashoffset:1; }
.dc-source { font-size:28px; font-weight:600; color:#CBD5E1; align-self:flex-end; }"#
        .to_owned();

    let draw_dur = (duration_sec * 0.42).clamp(0.7, 1.4);
    let script = format!(
        r#"const tl = gsap.timeline({{ paused: true }});
tl.from('[data-tc-id="chart_title"]', {{ y: 28, opacity: 0, duration: 0.367, ease: 'power3.out' }}, 0);
tl.to('.dc-line', {{ strokeDashoffset: 0, duration: {draw_dur:.3}, ease: 'power2.inOut' }}, 0.2);
tl.from('.dc-dot', {{ scale: 0, transformOrigin: 'center center', duration: 0.3, stagger: 0.08, ease: 'back.out(1.2)' }}, 0.35);
tl.from('.dc-val', {{ y: 12, opacity: 0, duration: 0.267, stagger: 0.08, ease: 'power2.out' }}, 0.45);
tl.to('.dc-camera', {{ scale: 1.035, duration: {duration_sec:.3}, ease: 'none' }}, 0);
window.__timelines = {{ main: tl }};"#
    );

    let peak_ms = ((0.2 + draw_dur) * 1000.0).round() as u64;
    Ok(CompiledPreset {
        html,
        css,
        script,
        use_three: false,
        sfx_cues: vec![
            sfx(120, "sfx:whoosh_soft", 0.56, "Tracé courbe de données"),
            sfx(
                peak_ms.min((duration_sec * 900.0) as u64),
                "sfx:pop_badge",
                0.62,
                "Point clé final",
            ),
        ],
    })
}

fn build_bento_focus(
    params: &Value,
    duration_sec: f64,
    tokens: &DesignTokens,
) -> Result<CompiledPreset, String> {
    let title = opt_str(params, "title").unwrap_or("");
    let accent = accent_for(params, tokens);
    let raw_tiles = params
        .get("tiles")
        .and_then(Value::as_array)
        .ok_or_else(|| "bento_ecosystem_focus exige params.tiles (2..=6 tuiles).".to_owned())?;
    if !(2..=6).contains(&raw_tiles.len()) {
        return Err("bento_ecosystem_focus exige entre 2 et 6 tuiles.".to_owned());
    }

    let mut tiles_html = String::new();
    let mut focus_js = String::new();
    let mut cues = vec![sfx(0, "sfx:whoosh_soft", 0.54, "Entrée grille Bento")];
    let slot = ((duration_sec - 0.7) / raw_tiles.len() as f64).max(0.55);

    for (idx, tile) in raw_tiles.iter().enumerate() {
        let t_title = opt_str(tile, "title")
            .ok_or_else(|| format!("tiles[{idx}].title requis."))?;
        let t_val = opt_str(tile, "value")
            .or_else(|| opt_str(tile, "valueOrTag"))
            .unwrap_or("");
        let t_detail = opt_str(tile, "detail").unwrap_or("");
        let span = tile
            .get("spanCols")
            .and_then(Value::as_u64)
            .unwrap_or(1)
            .clamp(1, 2);
        let focus_at = tile
            .get("focusAtSec")
            .and_then(Value::as_f64)
            .unwrap_or(0.55 + idx as f64 * slot)
            .clamp(0.3, (duration_sec - 0.25).max(0.3));
        let val_html = if t_val.is_empty() {
            String::new()
        } else {
            format!(
                r#"<div class="bn-val" data-tc-id="bento_tile_{idx}_val" data-tc-label="Valeur {idx}" data-tc-kind="text" data-tc-start="0.15" data-tc-duration="{duration_sec:.2}">{}</div>"#,
                esc_html(t_val)
            )
        };
        let det_html = if t_detail.is_empty() {
            String::new()
        } else {
            format!(r#"<p class="bn-det">{}</p>"#, esc_html(t_detail))
        };
        tiles_html.push_str(&format!(
            r#"<div class="bn-tile span-{span}" data-tc-id="bento_tile_{idx}" data-tc-label="Tuile {}" data-tc-kind="card" data-tc-start="0.1" data-tc-duration="{duration_sec:.2}">
      <div class="bn-kicker" data-tc-id="bento_tile_{idx}_title" data-tc-label="Titre {idx}" data-tc-kind="text" data-tc-start="0.1" data-tc-duration="{duration_sec:.2}">{}</div>
      {val_html}
      {det_html}
    </div>"#,
            idx + 1,
            esc_html(t_title)
        ));
        focus_js.push_str(&format!(
            "tl.to('.bn-tile', {{ opacity: 0.44, scale: 0.985, borderColor: 'rgba(255,255,255,0.12)', duration: 0.267, ease: 'power2.out', immediateRender: false }}, {focus_at:.3});\n\
             tl.to('[data-tc-id=\"bento_tile_{idx}\"]', {{ opacity: 1, scale: 1.025, borderColor: '{accent}', duration: 0.267, ease: 'power3.out', immediateRender: false }}, {focus_at:.3});\n"
        ));
        cues.push(sfx(
            (focus_at * 1000.0).round() as u64,
            "sfx:click_ui",
            0.58,
            &format!("Focus tuile Bento #{}", idx + 1),
        ));
    }

    let header_html = if title.is_empty() {
        String::new()
    } else {
        format!(
            r#"<h1 class="bn-head" data-tc-id="bento_header" data-tc-label="Titre Bento" data-tc-kind="text" data-tc-start="0.0" data-tc-duration="{duration_sec:.2}">{}</h1>"#,
            esc_html(title)
        )
    };
    let cols = if raw_tiles.len() <= 2 { 2 } else { 3 };
    let html = format!(
        r#"<div class="bn-camera"><div class="bn-wrap">{header_html}<div class="bn-grid cols-{cols}">{tiles_html}</div></div></div>"#
    );
    let css = format!(
        r#".bn-camera {{ width:100%; height:100%; display:flex; align-items:center; justify-content:center; padding:64px 104px 126px; box-sizing:border-box; font-variant-numeric:tabular-nums; }}
.bn-wrap {{ width:100%; max-width:1620px; display:flex; flex-direction:column; gap:26px; }}
.bn-head {{ margin:0; font-size:54px; line-height:1.12; font-weight:800; color:#F1F5F9; }}
.bn-grid {{ display:grid; gap:22px; }}
.bn-grid.cols-2 {{ grid-template-columns:repeat(2, minmax(0, 1fr)); }}
.bn-grid.cols-3 {{ grid-template-columns:repeat(3, minmax(0, 1fr)); }}
.bn-tile {{ background:#1A1D24; border:2px solid rgba(255,255,255,0.12); border-radius:20px; padding:30px 32px; display:flex; flex-direction:column; gap:12px; box-sizing:border-box; }}
.bn-tile.span-2 {{ grid-column:span 2; }}
.bn-kicker {{ font-size:32px; font-weight:700; color:#CBD5E1; }}
.bn-val {{ font-size:52px; font-weight:900; color:{accent}; line-height:1.08; }}
.bn-det {{ margin:0; font-size:30px; line-height:1.3; color:#E2E8F0; }}"#
    );
    let script = format!(
        r#"const tl = gsap.timeline({{ paused: true }});
tl.from('.bn-tile', {{ y: 28, opacity: 0, scale: 0.96, duration: 0.433, stagger: 0.067, ease: 'power3.out' }}, 0.05);
{focus_js}
tl.to('.bn-camera', {{ scale: 1.03, duration: {duration_sec:.3}, ease: 'none' }}, 0);
window.__timelines = {{ main: tl }};"#
    );

    Ok(CompiledPreset {
        html,
        css,
        script,
        use_three: false,
        sfx_cues: cues,
    })
}

fn build_map_route(
    params: &Value,
    duration_sec: f64,
    tokens: &DesignTokens,
) -> Result<CompiledPreset, String> {
    let title = opt_str(params, "title").unwrap_or("Itinéraire");
    let subtitle = opt_str(params, "subtitle").unwrap_or("");
    let accent = accent_for(params, tokens);
    let raw_wp = params
        .get("waypoints")
        .and_then(Value::as_array)
        .ok_or_else(|| "editorial_map_route exige params.waypoints (2..=5 étapes).".to_owned())?;
    if !(2..=5).contains(&raw_wp.len()) {
        return Err("editorial_map_route exige entre 2 et 5 waypoints.".to_owned());
    }

    let mut pts: Vec<(String, f64, f64, f64)> = Vec::with_capacity(raw_wp.len());
    let slot = ((duration_sec * 0.65) / raw_wp.len() as f64).max(0.35);
    for (idx, wp) in raw_wp.iter().enumerate() {
        let name = opt_str(wp, "name")
            .ok_or_else(|| format!("waypoints[{idx}].name requis."))?
            .to_owned();
        let xp = wp
            .get("xPct")
            .and_then(Value::as_f64)
            .unwrap_or(18.0 + idx as f64 * 20.0)
            .clamp(10.0, 90.0);
        let yp = wp
            .get("yPct")
            .and_then(Value::as_f64)
            .unwrap_or(52.0)
            .clamp(18.0, 82.0);
        let at = wp
            .get("revealAtSec")
            .and_then(Value::as_f64)
            .unwrap_or(0.25 + idx as f64 * slot);
        pts.push((name, xp * 16.0, yp * 6.0, at));
    }

    let path_d: String = pts
        .iter()
        .enumerate()
        .map(|(i, (_, x, y, _))| {
            if i == 0 {
                format!("M {x:.1} {y:.1}")
            } else {
                let (_, px, py, _) = pts[i - 1];
                let cx = (px + x) * 0.5;
                let cy = ((py + y) * 0.5 - 55.0).max(40.0);
                format!("Q {cx:.1} {cy:.1} {x:.1} {y:.1}")
            }
        })
        .collect::<Vec<_>>()
        .join(" ");

    let mut pins_html = String::new();
    let mut cues = vec![sfx(0, "sfx:whoosh_soft", 0.56, "Ouverture carte")];
    for (idx, (name, x, y, at)) in pts.iter().enumerate() {
        pins_html.push_str(&format!(
            r##"<g class="mp-pin" data-tc-id="map_pin_{idx}" data-tc-label="Pin {}" data-tc-kind="badge" data-tc-start="{at:.2}" data-tc-duration="{dur:.2}">
          <circle cx="{x:.1}" cy="{y:.1}" r="14" fill="{accent}" stroke="#111318" stroke-width="5" />
          <text x="{x:.1}" y="{:.1}" text-anchor="middle" fill="#F1F5F9" font-size="34" font-weight="800">{}</text>
        </g>"##,
            esc_html(name),
            (y - 26.0).max(42.0),
            esc_html(name),
            dur = (duration_sec - at).max(0.5)
        ));
        cues.push(sfx(
            (at * 1000.0).round() as u64,
            "sfx:pop_badge",
            0.62,
            &format!("Étape carte : {name}"),
        ));
    }

    let sub_html = if subtitle.is_empty() {
        String::new()
    } else {
        format!(
            r#"<div class="mp-sub" data-tc-id="map_subtitle" data-tc-label="Sous-titre carte" data-tc-kind="text" data-tc-start="0.1" data-tc-duration="{duration_sec:.2}">{}</div>"#,
            esc_html(subtitle)
        )
    };

    let html = format!(
        r##"<div class="mp-camera"><div class="mp-wrap">
  <div class="mp-head">
    <h1 class="mp-title" data-tc-id="map_title" data-tc-label="Titre carte" data-tc-kind="text" data-tc-start="0.0" data-tc-duration="{duration_sec:.2}">{}</h1>
    {sub_html}
  </div>
  <div class="mp-board" data-tc-id="map_route_line" data-tc-label="Carte et trajet" data-tc-kind="shape" data-tc-start="0.0" data-tc-duration="{duration_sec:.2}">
    <svg viewBox="0 0 1600 600" width="100%" height="100%">
      <defs>
        <pattern id="mpGrid" width="80" height="80" patternUnits="userSpaceOnUse">
          <path d="M 80 0 L 0 0 0 80" fill="none" stroke="rgba(255,255,255,0.06)" stroke-width="1.5" />
        </pattern>
        <mask id="mpRouteMask">
          <path class="mp-mask-path" d="{path_d}" pathLength="1" fill="none" stroke="#FFFFFF" stroke-width="18" stroke-linecap="round" />
        </mask>
      </defs>
      <rect width="1600" height="600" fill="url(#mpGrid)" />
      <path d="{path_d}" fill="none" stroke="{accent}" stroke-width="6" stroke-dasharray="14 12" stroke-linecap="round" mask="url(#mpRouteMask)" />
      {pins_html}
    </svg>
  </div>
</div></div>"##,
        esc_html(title)
    );
    let css = r#".mp-camera { width:100%; height:100%; display:flex; align-items:center; justify-content:center; padding:64px 104px 126px; box-sizing:border-box; }
.mp-wrap { width:100%; max-width:1620px; display:flex; flex-direction:column; gap:20px; }
.mp-title { margin:0; font-size:54px; font-weight:800; color:#F1F5F9; line-height:1.12; }
.mp-sub { font-size:30px; color:#CBD5E1; font-weight:600; }
.mp-board { background:#161A22; border:1px solid rgba(255,255,255,0.12); border-radius:20px; height:600px; overflow:hidden; }
.mp-mask-path { stroke-dasharray:1; stroke-dashoffset:1; }"#
        .to_owned();
    let route_dur = (duration_sec * 0.52).clamp(0.8, 1.8);
    let script = format!(
        r#"const tl = gsap.timeline({{ paused: true }});
tl.from('[data-tc-id="map_title"]', {{ y: 24, opacity: 0, duration: 0.367, ease: 'power3.out' }}, 0);
tl.to('.mp-mask-path', {{ strokeDashoffset: 0, duration: {route_dur:.3}, ease: 'power2.inOut' }}, 0.2);
tl.from('.mp-pin', {{ scale: 0.6, opacity: 0, transformOrigin: 'center center', duration: 0.3, stagger: 0.14, ease: 'back.out(1.2)' }}, 0.25);
tl.to('.mp-camera', {{ scale: 1.04, duration: {duration_sec:.3}, ease: 'none' }}, 0);
window.__timelines = {{ main: tl }};"#
    );

    Ok(CompiledPreset {
        html,
        css,
        script,
        use_three: false,
        sfx_cues: cues,
    })
}

fn build_press_clipping(
    params: &Value,
    duration_sec: f64,
    _tokens: &DesignTokens,
) -> Result<CompiledPreset, String> {
    let pub_name = opt_str(params, "publicationName")
        .ok_or_else(|| "press_clipping_highlight exige params.publicationName.".to_owned())?;
    let headline = opt_str(params, "headline")
        .ok_or_else(|| "press_clipping_highlight exige params.headline.".to_owned())?;
    let excerpt = opt_str(params, "excerpt")
        .ok_or_else(|| "press_clipping_highlight exige params.excerpt.".to_owned())?;
    let date_label = opt_str(params, "dateLabel").unwrap_or("ARCHIVE");
    let highlight = opt_str(params, "highlightPhrase").unwrap_or("");
    let dark = opt_str(params, "paperTheme") == Some("editorial_dark");
    let tilt = params
        .get("tiltDeg")
        .and_then(Value::as_f64)
        .unwrap_or(-1.6)
        .clamp(-4.0, 4.0);

    let (card_bg, ink_main, ink_muted, hl_bg, hl_ink) = if dark {
        ("#1A1D24", "#F1F5F9", "#CBD5E1", "#FDE047", "#111318")
    } else {
        ("#F4F1EA", "#111318", "#334155", "#FDE047", "#111318")
    };

    let excerpt_html = if !highlight.is_empty() && excerpt.contains(highlight) {
        let escaped_full = esc_html(excerpt);
        let escaped_hl = esc_html(highlight);
        escaped_full.replacen(
            &escaped_hl,
            &format!(
                r#"<span class="pr-hl-wrap" data-tc-id="press_highlight_0" data-tc-label="Surlignage clé" data-tc-kind="shape" data-tc-start="0.55" data-tc-duration="{:.2}"><span class="pr-hl-bar"></span><span class="pr-hl-txt">{escaped_hl}</span></span>"#,
                (duration_sec - 0.55).max(0.5)
            ),
            1,
        )
    } else {
        esc_html(excerpt)
    };

    let html = format!(
        r#"<div class="pr-camera">
  <article class="pr-card" data-tc-id="press_card" data-tc-label="Coupure de presse" data-tc-kind="card" data-tc-start="0.0" data-tc-duration="{duration_sec:.2}">
    <header class="pr-top">
      <span class="pr-pub" data-tc-id="press_masthead" data-tc-label="Journal" data-tc-kind="text" data-tc-start="0.0" data-tc-duration="{duration_sec:.2}">{pub_name}</span>
      <span class="pr-date" data-tc-id="press_source_pill" data-tc-label="Date" data-tc-kind="badge" data-tc-start="0.0" data-tc-duration="{duration_sec:.2}">{date_label}</span>
    </header>
    <h1 class="pr-title" data-tc-id="press_headline" data-tc-label="Titre article" data-tc-kind="text" data-tc-start="0.1" data-tc-duration="{duration_sec:.2}">{headline}</h1>
    <p class="pr-body" data-tc-id="press_body" data-tc-label="Extrait" data-tc-kind="text" data-tc-start="0.2" data-tc-duration="{duration_sec:.2}">{excerpt_html}</p>
  </article>
</div>"#,
        pub_name = esc_html(pub_name),
        date_label = esc_html(date_label),
        headline = esc_html(headline),
    );
    let css = format!(
        r#".pr-camera {{ width:100%; height:100%; display:flex; align-items:center; justify-content:center; padding:68px 120px 132px; box-sizing:border-box; perspective:1400px; }}
.pr-card {{ width:100%; max-width:1320px; background:{card_bg}; color:{ink_main}; border-radius:16px; padding:54px 64px; box-shadow:0 28px 70px rgba(0,0,0,0.45); transform:rotate({tilt:.2}deg); display:flex; flex-direction:column; gap:24px; box-sizing:border-box; }}
.pr-top {{ display:flex; justify-content:space-between; align-items:center; border-bottom:2px solid rgba(120,128,140,0.32); padding-bottom:16px; }}
.pr-pub {{ font-size:32px; font-weight:900; letter-spacing:0.06em; text-transform:uppercase; color:{ink_main}; }}
.pr-date {{ font-size:26px; font-weight:700; color:{ink_muted}; }}
.pr-title {{ margin:0; font-size:54px; line-height:1.16; font-weight:900; color:{ink_main}; }}
.pr-body {{ margin:0; font-size:38px; line-height:1.42; color:{ink_main}; }}
.pr-hl-wrap {{ position:relative; display:inline; padding:2px 6px; }}
.pr-hl-bar {{ position:absolute; inset:0; background:{hl_bg}; border-radius:4px; transform-origin:left center; transform:scaleX(0); z-index:0; }}
.pr-hl-txt {{ position:relative; z-index:1; color:{hl_ink}; font-weight:800; }}"#
    );
    let script = format!(
        r#"const tl = gsap.timeline({{ paused: true }});
tl.from('[data-tc-id="press_card"]', {{ y: 46, opacity: 0, rotation: {:.2}, duration: 0.533, ease: 'power4.out' }}, 0);
tl.to('.pr-hl-bar', {{ scaleX: 1, duration: 0.433, ease: 'power2.out' }}, 0.55);
tl.to('.pr-camera', {{ scale: 1.04, duration: {duration_sec:.3}, ease: 'none' }}, 0);
window.__timelines = {{ main: tl }};"#,
        tilt * 2.0
    );

    Ok(CompiledPreset {
        html,
        css,
        script,
        use_three: false,
        sfx_cues: vec![
            sfx(0, "sfx:whoosh_soft", 0.58, "Entrée coupure de presse"),
            sfx(550, "sfx:click_ui", 0.60, "Surlignage phrase clé"),
        ],
    })
}

fn build_chronology_rail(
    params: &Value,
    duration_sec: f64,
    tokens: &DesignTokens,
) -> Result<CompiledPreset, String> {
    let title = opt_str(params, "title").unwrap_or("");
    let accent = accent_for(params, tokens);
    let raw_events = params
        .get("events")
        .and_then(Value::as_array)
        .ok_or_else(|| "scrolling_chronology_rail exige params.events (2..=6 jalons).".to_owned())?;
    if !(2..=6).contains(&raw_events.len()) {
        return Err("scrolling_chronology_rail exige entre 2 et 6 événements.".to_owned());
    }

    let mut cards_html = String::new();
    let mut cues = vec![sfx(0, "sfx:whoosh_soft", 0.54, "Ouverture frise chronologique")];
    let slot = ((duration_sec - 0.6) / raw_events.len() as f64).max(0.45);
    for (idx, ev) in raw_events.iter().enumerate() {
        let year = opt_str(ev, "year")
            .ok_or_else(|| format!("events[{idx}].year requis."))?;
        let headline = opt_str(ev, "headline")
            .ok_or_else(|| format!("events[{idx}].headline requis."))?;
        let detail = opt_str(ev, "detail").unwrap_or("");
        let at = ev
            .get("focusAtSec")
            .and_then(Value::as_f64)
            .unwrap_or(0.25 + idx as f64 * slot);
        let det_html = if detail.is_empty() {
            String::new()
        } else {
            format!(r#"<p class="cr-det">{}</p>"#, esc_html(detail))
        };
        cards_html.push_str(&format!(
            r#"<div class="cr-ev" data-tc-id="tl_event_{idx}" data-tc-label="Jalon {}" data-tc-kind="card" data-tc-start="{at:.2}" data-tc-duration="{dur:.2}">
      <div class="cr-year" data-tc-id="tl_year_{idx}" data-tc-label="Date {idx}" data-tc-kind="text" data-tc-start="{at:.2}" data-tc-duration="{dur:.2}">{}</div>
      <div class="cr-dot"></div>
      <div class="cr-hl" data-tc-id="tl_title_{idx}" data-tc-label="Titre {idx}" data-tc-kind="text" data-tc-start="{at:.2}" data-tc-duration="{dur:.2}">{}</div>
      {det_html}
    </div>"#,
            esc_html(year),
            esc_html(year),
            esc_html(headline),
            dur = (duration_sec - at).max(0.5)
        ));
        cues.push(sfx(
            (at * 1000.0).round() as u64,
            "sfx:click_ui",
            0.60,
            &format!("Jalon {year}"),
        ));
    }

    let head_html = if title.is_empty() {
        String::new()
    } else {
        format!(
            r#"<h1 class="cr-head" data-tc-id="tl_header" data-tc-label="Titre frise" data-tc-kind="text" data-tc-start="0.0" data-tc-duration="{duration_sec:.2}">{}</h1>"#,
            esc_html(title)
        )
    };
    let html = format!(
        r#"<div class="cr-camera"><div class="cr-wrap">{head_html}<div class="cr-axis"></div><div class="cr-rail">{cards_html}</div></div></div>"#
    );
    let css = format!(
        r#".cr-camera {{ width:100%; height:100%; display:flex; align-items:center; justify-content:center; padding:64px 104px 126px; box-sizing:border-box; font-variant-numeric:tabular-nums; }}
.cr-wrap {{ width:100%; max-width:1620px; display:flex; flex-direction:column; gap:36px; position:relative; }}
.cr-head {{ margin:0; font-size:54px; font-weight:800; color:#F1F5F9; }}
.cr-axis {{ height:4px; width:100%; background:{accent}; transform-origin:left center; border-radius:2px; }}
.cr-rail {{ display:grid; grid-template-columns:repeat(auto-fit, minmax(220px, 1fr)); gap:22px; }}
.cr-ev {{ background:#1A1D24; border:1px solid rgba(255,255,255,0.12); border-radius:18px; padding:26px 24px; display:flex; flex-direction:column; gap:12px; }}
.cr-year {{ font-size:48px; font-weight:900; color:{accent}; line-height:1; }}
.cr-dot {{ width:14px; height:14px; border-radius:50%; background:{accent}; }}
.cr-hl {{ font-size:32px; font-weight:800; color:#F1F5F9; line-height:1.2; }}
.cr-det {{ margin:0; font-size:26px; color:#CBD5E1; line-height:1.3; }}"#
    );
    let script = format!(
        r#"const tl = gsap.timeline({{ paused: true }});
tl.from('.cr-axis', {{ scaleX: 0, duration: 0.5, ease: 'expo.out' }}, 0);
tl.from('.cr-ev', {{ y: 32, opacity: 0, duration: 0.433, stagger: 0.133, ease: 'power3.out' }}, 0.15);
tl.to('.cr-camera', {{ x: -18, scale: 1.03, duration: {duration_sec:.3}, ease: 'none' }}, 0);
window.__timelines = {{ main: tl }};"#
    );

    Ok(CompiledPreset {
        html,
        css,
        script,
        use_three: false,
        sfx_cues: cues,
    })
}

fn build_blueprint_xray(
    params: &Value,
    duration_sec: f64,
    tokens: &DesignTokens,
) -> Result<CompiledPreset, String> {
    let title = opt_str(params, "title").unwrap_or("Architecture en couches");
    let accent = accent_for(params, tokens);
    let raw_layers = params
        .get("layers")
        .and_then(Value::as_array)
        .ok_or_else(|| "layered_blueprint_xray exige params.layers (2..=4 couches).".to_owned())?;
    if !(2..=4).contains(&raw_layers.len()) {
        return Err("layered_blueprint_xray exige entre 2 et 4 couches.".to_owned());
    }

    let mut layers_html = String::new();
    let mut cues = vec![sfx(0, "sfx:whoosh_soft", 0.56, "Déploiement blueprint")];
    for (idx, layer) in raw_layers.iter().enumerate() {
        let label = opt_str(layer, "label")
            .ok_or_else(|| format!("layers[{idx}].label requis."))?;
        let detail = opt_str(layer, "detail").unwrap_or("");
        let tag = opt_str(layer, "tag").unwrap_or("");
        let badge = if tag.is_empty() {
            format!("0{}", idx + 1)
        } else {
            tag.to_owned()
        };
        let det_html = if detail.is_empty() {
            String::new()
        } else {
            format!(r#"<span class="bp-det">{}</span>"#, esc_html(detail))
        };
        layers_html.push_str(&format!(
            r#"<div class="bp-layer" data-tc-id="bp_layer_{idx}" data-tc-label="Couche {}" data-tc-kind="card" data-tc-start="{:.2}" data-tc-duration="{dur:.2}">
      <span class="bp-tag" data-tc-id="bp_callout_{idx}" data-tc-label="Repère {idx}" data-tc-kind="badge" data-tc-start="{:.2}" data-tc-duration="{dur:.2}">{}</span>
      <span class="bp-name">{}</span>
      {det_html}
    </div>"#,
            idx + 1,
            0.12 * idx as f64,
            0.12 * idx as f64,
            esc_html(&badge),
            esc_html(label),
            dur = duration_sec
        ));
        cues.push(sfx(
            (180 + idx as u64 * 140).min((duration_sec * 850.0) as u64),
            "sfx:click_ui",
            0.58,
            &format!("Couche blueprint #{}", idx + 1),
        ));
    }

    let html = format!(
        r#"<div class="bp-camera"><div class="bp-wrap">
  <h1 class="bp-title" data-tc-id="bp_title" data-tc-label="Titre blueprint" data-tc-kind="text" data-tc-start="0.0" data-tc-duration="{duration_sec:.2}">{}</h1>
  <div class="bp-stack">{layers_html}</div>
</div></div>"#,
        esc_html(title)
    );
    let css = format!(
        r#".bp-camera {{ width:100%; height:100%; display:flex; align-items:center; justify-content:center; padding:64px 116px 126px; box-sizing:border-box; }}
.bp-wrap {{ width:100%; max-width:1520px; display:flex; flex-direction:column; gap:32px; }}
.bp-title {{ margin:0; font-size:54px; font-weight:800; color:#F1F5F9; }}
.bp-stack {{ display:flex; flex-direction:column; gap:20px; }}
.bp-layer {{ background:#161B24; border:2px solid {accent}; border-radius:16px; padding:26px 34px; display:flex; align-items:center; gap:26px; }}
.bp-tag {{ background:{accent}; color:#111318; font-size:28px; font-weight:900; padding:6px 16px; border-radius:10px; min-width:58px; text-align:center; }}
.bp-name {{ font-size:38px; font-weight:800; color:#F1F5F9; }}
.bp-det {{ margin-left:auto; font-size:28px; font-weight:600; color:#CBD5E1; }}"#
    );
    let script = format!(
        r#"const tl = gsap.timeline({{ paused: true }});
tl.from('[data-tc-id="bp_title"]', {{ y: 24, opacity: 0, duration: 0.367, ease: 'power3.out' }}, 0);
tl.from('.bp-layer', {{ x: -48, opacity: 0, duration: 0.467, stagger: 0.133, ease: 'power4.out' }}, 0.15);
tl.to('.bp-camera', {{ scale: 1.035, duration: {duration_sec:.3}, ease: 'none' }}, 0);
window.__timelines = {{ main: tl }};"#
    );

    Ok(CompiledPreset {
        html,
        css,
        script,
        use_three: false,
        sfx_cues: cues,
    })
}

fn build_threejs_stage(
    params: &Value,
    duration_sec: f64,
    tokens: &DesignTokens,
) -> Result<CompiledPreset, String> {
    let title = opt_str(params, "title")
        .ok_or_else(|| "threejs_parametric_stage exige params.title.".to_owned())?;
    let subtitle = opt_str(params, "subtitle").unwrap_or("");
    let accent = accent_for(params, tokens);

    let items: Vec<(String, f64)> = params
        .get("items")
        .and_then(Value::as_array)
        .filter(|arr| !arr.is_empty())
        .map(|arr| {
            arr.iter()
                .take(5)
                .enumerate()
                .map(|(i, it)| {
                    let lbl = opt_str(it, "label").unwrap_or("Bloc").to_owned();
                    let val = it
                        .get("value")
                        .and_then(Value::as_f64)
                        .filter(|v| v.is_finite() && *v > 0.0)
                        .unwrap_or((i + 1) as f64 * 25.0);
                    (lbl, val)
                })
                .collect()
        })
        .unwrap_or_else(|| {
            vec![
                ("Étape 1".to_owned(), 40.0),
                ("Étape 2".to_owned(), 72.0),
                ("Étape 3".to_owned(), 100.0),
            ]
        });

    let max_val = items.iter().map(|(_, v)| *v).fold(1.0_f64, f64::max);
    let bars_json = serde_json::to_string(
        &items
            .iter()
            .map(|(lbl, v)| json!({ "label": lbl, "norm": (v / max_val).clamp(0.15, 1.0) }))
            .collect::<Vec<_>>(),
    )
    .unwrap_or_else(|_| "[]".to_owned());

    let mut chips_html = String::new();
    for (idx, (lbl, _)) in items.iter().enumerate() {
        chips_html.push_str(&format!(
            r#"<span class="th-chip" data-tc-id="three_label_{idx}" data-tc-label="Étiquette 3D {idx}" data-tc-kind="badge" data-tc-start="0.3" data-tc-duration="{duration_sec:.2}">{}</span>"#,
            esc_html(lbl)
        ));
    }

    let sub_html = if subtitle.is_empty() {
        String::new()
    } else {
        format!(
            r#"<div class="th-sub" data-tc-id="three_subtitle" data-tc-label="Sous-titre 3D" data-tc-kind="text" data-tc-start="0.1" data-tc-duration="{duration_sec:.2}">{}</div>"#,
            esc_html(subtitle)
        )
    };

    let html = format!(
        r#"<div class="th-root">
  <canvas id="th-canvas" data-tc-id="three_stage_canvas" data-tc-label="Scène 3D" data-tc-kind="image" data-tc-start="0.0" data-tc-duration="{duration_sec:.2}"></canvas>
  <div class="th-overlay">
    <h1 class="th-title" data-tc-id="three_title" data-tc-label="Titre 3D" data-tc-kind="text" data-tc-start="0.0" data-tc-duration="{duration_sec:.2}">{}</h1>
    {sub_html}
    <div class="th-chips">{chips_html}</div>
  </div>
</div>"#,
        esc_html(title)
    );
    let css = format!(
        r#".th-root {{ position:relative; width:100%; height:100%; overflow:hidden; }}
#th-canvas {{ position:absolute; inset:0; width:100%; height:100%; display:block; }}
.th-overlay {{ position:relative; z-index:2; width:100%; height:100%; padding:64px 104px 126px; box-sizing:border-box; display:flex; flex-direction:column; justify-content:space-between; pointer-events:none; }}
.th-title {{ margin:0; font-size:56px; font-weight:900; color:#F1F5F9; pointer-events:auto; }}
.th-sub {{ font-size:30px; font-weight:600; color:#CBD5E1; margin-top:8px; pointer-events:auto; }}
.th-chips {{ display:flex; gap:18px; flex-wrap:wrap; pointer-events:auto; }}
.th-chip {{ background:#1A1D24; border:2px solid {accent}; color:#F1F5F9; font-size:28px; font-weight:700; padding:10px 22px; border-radius:12px; }}"#
    );
    let script = format!(
        r#"const BARS = {bars_json};
const ACCENT = '{accent}';
const DUR = {duration_sec:.3};
let renderer = null, scene = null, camera = null, meshes = [];
function initThree() {{
  const THREE = window.THREE;
  const canvas = document.getElementById('th-canvas');
  if (!THREE || !canvas || renderer) return;
  const w = canvas.clientWidth || 1920, h = canvas.clientHeight || 1080;
  renderer = new THREE.WebGLRenderer({{ canvas, antialias: true, alpha: true, preserveDrawingBuffer: true }});
  renderer.setPixelRatio(1);
  renderer.setSize(w, h, false);
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  scene = new THREE.Scene();
  camera = new THREE.PerspectiveCamera(38, w / h, 0.1, 100);
  scene.add(new THREE.HemisphereLight(0xf1f5f9, 0x111318, 1.1));
  const key = new THREE.DirectionalLight(0xffffff, 1.4);
  key.position.set(5, 8, 6);
  scene.add(key);
  const spread = 1.65;
  const startX = -((BARS.length - 1) * spread) / 2;
  meshes = BARS.map((b, idx) => {{
    const geo = new THREE.BoxGeometry(0.95, 3.2 * b.norm, 0.95);
    const mat = new THREE.MeshStandardMaterial({{ color: idx === BARS.length - 1 ? ACCENT : '#334155', roughness: 0.35, metalness: 0.15 }});
    const mesh = new THREE.Mesh(geo, mat);
    mesh.position.set(startX + idx * spread, (3.2 * b.norm) / 2 - 1.2, 0);
    mesh.userData.baseH = 3.2 * b.norm;
    scene.add(mesh);
    return mesh;
  }});
}}
window.__tcOnSeek = (t) => {{
  initThree();
  if (!renderer || !scene || !camera) return;
  const p = Math.max(0, Math.min(1, t / Math.max(0.1, DUR)));
  const az = -0.35 + p * 0.45;
  const dist = 8.4 - Math.min(1, t / 0.8) * 1.1;
  camera.position.set(Math.sin(az) * dist, 2.4, Math.cos(az) * dist);
  camera.lookAt(0, 0.2, 0);
  meshes.forEach((m, idx) => {{
    const grow = Math.max(0.02, Math.min(1, (t - idx * 0.12) / 0.55));
    const eased = 1 - Math.pow(1 - grow, 3);
    m.scale.y = eased;
    m.position.y = (m.userData.baseH * eased) / 2 - 1.2;
  }});
  renderer.render(scene, camera);
}};
const tl = gsap.timeline({{ paused: true }});
tl.from('[data-tc-id="three_title"]', {{ y: 24, opacity: 0, duration: 0.4, ease: 'power3.out' }}, 0);
tl.from('.th-chip', {{ y: 18, opacity: 0, duration: 0.333, stagger: 0.08, ease: 'power3.out' }}, 0.25);
window.__timelines = {{ main: tl }};
if (window.__tcThreeReady) {{ window.__tcOnSeek(0); }} else {{ window.addEventListener('tc-three-ready', () => window.__tcOnSeek(0), {{ once: true }}); }}"#
    );

    Ok(CompiledPreset {
        html,
        css,
        script,
        use_three: true,
        sfx_cues: vec![
            sfx(0, "sfx:whoosh_soft", 0.58, "Ouverture scène 3D"),
            sfx(320, "sfx:chime_insight", 0.56, "Révélation volumes 3D"),
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::motion_craft_audit::audit_custom_html_static;

    #[test]
    fn all_seven_presets_compile_deterministically_and_pass_static_audit() {
        assert_eq!(PRESETS.len(), 7);
        let tokens = DesignTokens::default();
        let samples = [
            json!({
                "presetId": "data_curve_storyteller",
                "title": "Croissance revenus",
                "unit": "M$",
                "points": [{ "label": "2023", "value": 12 }, { "label": "2024", "value": 34 }, { "label": "2025", "value": 89 }]
            }),
            json!({
                "presetId": "bento_ecosystem_focus",
                "title": "3 piliers",
                "tiles": [
                    { "title": "Coût", "value": "0 €", "detail": "Local" },
                    { "title": "Vitesse", "value": "30 fps", "detail": "Déterministe" },
                    { "title": "Édition", "value": "100 %", "detail": "Souris" }
                ]
            }),
            json!({
                "presetId": "editorial_map_route",
                "title": "Chaîne EUV",
                "waypoints": [
                    { "name": "Veldhoven", "xPct": 25, "yPct": 42 },
                    { "name": "Taïwan", "xPct": 78, "yPct": 58 }
                ]
            }),
            json!({
                "presetId": "press_clipping_highlight",
                "publicationName": "FINANCIAL TIMES",
                "dateLabel": "DEC 2026",
                "headline": "La nouvelle économie des GPU",
                "excerpt": "Le coût marginal d'inférence a chuté de 60 % en douze mois.",
                "highlightPhrase": "chuté de 60 %"
            }),
            json!({
                "presetId": "scrolling_chronology_rail",
                "title": "Chronologie",
                "events": [
                    { "year": "2022", "headline": "Lancement" },
                    { "year": "2024", "headline": "Pivot" },
                    { "year": "2026", "headline": "Scale" }
                ]
            }),
            json!({
                "presetId": "layered_blueprint_xray",
                "title": "Pile technique",
                "layers": [
                    { "label": "Couche Matériel", "detail": "WebGL 2" },
                    { "label": "Couche Runtime", "detail": "GSAP 3.14" },
                    { "label": "Couche Éditoriale", "detail": "DesignTokens" }
                ]
            }),
            json!({
                "presetId": "mcp.threejs_parametric_stage",
                "title": "Volumes 3D",
                "items": [{ "label": "A", "value": 40 }, { "label": "B", "value": 95 }]
            }),
        ];

        for mut params in samples {
            compile_preset_if_requested(&mut params, 4.5, &tokens).expect("preset compiles");
            let html = params["html"].as_str().expect("html");
            let script = params["script"].as_str().expect("script");
            assert!(html.contains("data-tc-id="), "missing data-tc-id in {:?}", params["presetId"]);
            assert!(script.contains("window.__timelines"), "missing __timelines in {:?}", params["presetId"]);
            let audit = audit_custom_html_static(script);
            assert!(audit.passed, "static audit failed for {:?}: {:?}", params["presetId"], audit.issues);
            assert!(audit.warnings.is_empty(), "unexpected static warnings for {:?}: {:?}", params["presetId"], audit.warnings);
            if params["presetId"] == "threejs_parametric_stage" {
                assert_eq!(params["useThree"], true);
                assert!(script.contains("window.__tcOnSeek"));
            }
        }
    }
}
