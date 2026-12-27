//! Bibliothèque de 6 Composants Éditoriaux Paramétriques en SVG déterministe synchronisés sur `ChannelDna`.

use super::FrameComponentSpec;
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorialComponentInfo {
    pub id: &'static str,
    pub label_fr: &'static str,
    pub description_fr: &'static str,
    pub default_w_norm: f32,
    pub default_h_norm: f32,
    pub default_props: serde_json::Value,
}

pub fn editorial_components_catalog() -> Vec<EditorialComponentInfo> {
    vec![
        EditorialComponentInfo {
            id: "kpi_stat_card",
            label_fr: "Carte Chiffre Clé",
            description_fr: "Indicateur chiffré fort avec libellé, source et tendance.",
            default_w_norm: 0.28,
            default_h_norm: 0.18,
            default_props: serde_json::json!({ "value": "+42%", "label": "Croissance", "source": "Étude 2026", "trend": "up" }),
        },
        EditorialComponentInfo {
            id: "source_citation_pill",
            label_fr: "Cartel Source / Preuve",
            description_fr: "Pilule de citation avec nom de source, date et extrait.",
            default_w_norm: 0.42,
            default_h_norm: 0.12,
            default_props: serde_json::json!({ "sourceName": "Source officielle", "dateLabel": "2026", "excerpt": "Fait vérifié" }),
        },
        EditorialComponentInfo {
            id: "magnifier_callout",
            label_fr: "Loupe de Zoom",
            description_fr: "Cercle de mise en évidence relié à une étiquette.",
            default_w_norm: 0.24,
            default_h_norm: 0.20,
            default_props: serde_json::json!({ "label": "Détail clé" }),
        },
        EditorialComponentInfo {
            id: "curved_arrow_note",
            label_fr: "Flèche d'Annotation",
            description_fr: "Flèche vectorielle courbée accompagnée d'un libellé court.",
            default_w_norm: 0.26,
            default_h_norm: 0.14,
            default_props: serde_json::json!({ "label": "Regardez ici", "direction": "right" }),
        },
        EditorialComponentInfo {
            id: "chapter_tag_badge",
            label_fr: "Badge Chapitre / Acte",
            description_fr: "Marqueur de chapitre compact pour ouverture d'acte.",
            default_w_norm: 0.30,
            default_h_norm: 0.12,
            default_props: serde_json::json!({ "index": "01", "title": "LE TOURNANT", "subtitle": "Acte I" }),
        },
        EditorialComponentInfo {
            id: "compare_split_pill",
            label_fr: "Comparateur Avant / Après",
            description_fr: "Pastille comparative double colonne.",
            default_w_norm: 0.38,
            default_h_norm: 0.14,
            default_props: serde_json::json!({ "leftLabel": "Avant", "leftValue": "12", "rightLabel": "Après", "rightValue": "84" }),
        },
    ]
}

fn xml_escape(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn render_component_svg(spec: &FrameComponentSpec, w: u32, h: u32) -> String {
    let accent = spec.accent_hex.as_deref().unwrap_or("#38bdf8");
    let surface = spec.surface_hex.as_deref().unwrap_or("#0f172a");
    let text = spec.text_hex.as_deref().unwrap_or("#f8fafc");
    let p = &spec.props;
    let w = w.max(120);
    let h = h.max(48);

    match spec.component_id.as_str() {
        "kpi_stat_card" => {
            let val = xml_escape(p["value"].as_str().unwrap_or("+42%"));
            let label = xml_escape(p["label"].as_str().unwrap_or("Indicateur"));
            let src = xml_escape(p["source"].as_str().unwrap_or(""));
            format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><rect x="2" y="2" width="{}" height="{}" rx="14" fill="{surface}" stroke="{accent}" stroke-width="3"/><text x="20" y="{}" fill="{accent}" font-family="Inter" font-weight="800" font-size="34">{val}</text><text x="20" y="{}" fill="{text}" font-family="Inter" font-weight="600" font-size="16">{label}</text><text x="20" y="{}" fill="{text}" opacity="0.7" font-family="Inter" font-size="12">{src}</text></svg>"##,
                w - 4, h - 4, h / 2, (h as f32 * 0.72) as u32, (h as f32 * 0.88) as u32
            )
        }
        "source_citation_pill" => {
            let name = xml_escape(p["sourceName"].as_str().unwrap_or("Source"));
            let date = xml_escape(p["dateLabel"].as_str().unwrap_or(""));
            let excerpt = xml_escape(p["excerpt"].as_str().unwrap_or(""));
            format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><rect x="2" y="2" width="{}" height="{}" rx="12" fill="{surface}" stroke="{accent}" stroke-width="2"/><rect x="10" y="10" width="6" height="{}" rx="3" fill="{accent}"/><text x="28" y="{}" fill="{accent}" font-family="Inter" font-weight="700" font-size="14">{name} · {date}</text><text x="28" y="{}" fill="{text}" font-family="Inter" font-size="15">{excerpt}</text></svg>"##,
                w - 4, h - 4, h.saturating_sub(20), h / 3 + 4, (h as f32 * 0.74) as u32
            )
        }
        "magnifier_callout" => {
            let label = xml_escape(p["label"].as_str().unwrap_or("Détail"));
            format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><circle cx="44" cy="{}" r="28" fill="none" stroke="{accent}" stroke-width="4"/><line x1="68" y1="{}" x2="108" y2="{}" stroke="{accent}" stroke-width="3"/><rect x="108" y="{}" width="{}" height="34" rx="8" fill="{surface}" stroke="{accent}" stroke-width="2"/><text x="120" y="{}" fill="{text}" font-family="Inter" font-weight="700" font-size="15">{label}</text></svg>"##,
                h / 2, h / 2, h / 2, (h / 2).saturating_sub(17), w.saturating_sub(116), h / 2 + 5
            )
        }
        "curved_arrow_note" => {
            let label = xml_escape(p["label"].as_str().unwrap_or("Note"));
            format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><path d="M 16 {} Q {} 8 {} {}" fill="none" stroke="{accent}" stroke-width="4" stroke-linecap="round"/><text x="18" y="{}" fill="{text}" font-family="Inter" font-weight="700" font-size="18">{label}</text></svg>"##,
                h.saturating_sub(18), w / 2, w.saturating_sub(22), h / 2, h.saturating_sub(26)
            )
        }
        "chapter_tag_badge" => {
            let index = xml_escape(p["index"].as_str().unwrap_or("01"));
            let title = xml_escape(p["title"].as_str().unwrap_or("CHAPITRE"));
            format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><rect x="2" y="2" width="{}" height="{}" rx="10" fill="{surface}" stroke="{accent}" stroke-width="2"/><rect x="2" y="2" width="54" height="{}" rx="10" fill="{accent}"/><text x="29" y="{}" text-anchor="middle" fill="{surface}" font-family="Inter" font-weight="800" font-size="22">{index}</text><text x="72" y="{}" fill="{text}" font-family="Inter" font-weight="800" font-size="20">{title}</text></svg>"##,
                w - 4, h - 4, h - 4, h / 2 + 8, h / 2 + 7
            )
        }
        _ => {
            let ll = xml_escape(p["leftLabel"].as_str().unwrap_or("Avant"));
            let lv = xml_escape(p["leftValue"].as_str().unwrap_or("12"));
            let rl = xml_escape(p["rightLabel"].as_str().unwrap_or("Après"));
            let rv = xml_escape(p["rightValue"].as_str().unwrap_or("84"));
            format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><rect x="2" y="2" width="{}" height="{}" rx="12" fill="{surface}" stroke="{accent}" stroke-width="2"/><line x1="{}" y1="12" x2="{}" y2="{}" stroke="{accent}" stroke-width="2" opacity="0.5"/><text x="{}" y="{}" text-anchor="middle" fill="{text}" opacity="0.7" font-family="Inter" font-size="13">{ll}</text><text x="{}" y="{}" text-anchor="middle" fill="{text}" font-family="Inter" font-weight="800" font-size="24">{lv}</text><text x="{}" y="{}" text-anchor="middle" fill="{accent}" font-family="Inter" font-size="13">{rl}</text><text x="{}" y="{}" text-anchor="middle" fill="{accent}" font-family="Inter" font-weight="800" font-size="24">{rv}</text></svg>"##,
                w - 4, h - 4, w / 2, w / 2, h.saturating_sub(12),
                w / 4, h / 3, w / 4, (h as f32 * 0.76) as u32,
                (w * 3) / 4, h / 3, (w * 3) / 4, (h as f32 * 0.76) as u32
            )
        }
    }
}
