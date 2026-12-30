//! Seize cartes courtes LiveScene (9 composants `mc.*` + 7 presets `mcp.*`) :
//! de quoi choisir le bon sans charger le catalogue complet.

use serde::Serialize;

const CRAFT_RENDER: &str = "editing-studio motion craft-render <request.json>";

#[derive(Clone, Copy, Debug, Serialize)]
pub struct LiveSceneCard {
    pub id: &'static str,
    pub when: &'static str,
    pub required_params: &'static [&'static str],
    pub optional_params: &'static [&'static str],
    pub entry_command: &'static str,
    /// Radicaux sans accent qui rapprochent une intention de la carte.
    #[serde(skip)]
    keywords: &'static [&'static str],
}

const CARDS: [LiveSceneCard; 16] = [
    LiveSceneCard {
        id: "mc.kinetic_stat_hero",
        when: "Un seul chiffre fort à faire monter à l'écran (plein cadre).",
        required_params: &["targetValue", "unitLabel"],
        optional_params: &["eyebrow", "prefix", "suffix", "sourceDate", "brands"],
        entry_command: CRAFT_RENDER,
        keywords: &["chiffre", "stat", "pourcent", "nombre", "compteur", "kpi", "montant", "prix"],
    },
    LiveSceneCard {
        id: "mc.proportional_bar_duel",
        when: "Comparer 2 à 6 valeurs avec des barres proportionnelles.",
        required_params: &["items[].name", "items[].value", "items[].displayValue"],
        optional_params: &["title", "subtitle", "sourceTag"],
        entry_command: CRAFT_RENDER,
        keywords: &["barre", "compar", "classement", "graphique", "duel", "benchmark", "versus"],
    },
    LiveSceneCard {
        id: "mc.workflow_pipeline_flow",
        when: "Montrer des étapes ou un flux qui s'enchaîne.",
        required_params: &["nodes[].label"],
        optional_params: &["title", "counters", "conclusionBanner"],
        entry_command: CRAFT_RENDER,
        keywords: &["etape", "flux", "workflow", "pipeline", "processus", "schema", "diagramme", "fonctionnement"],
    },
    LiveSceneCard {
        id: "mc.ui_zoom_spotlight",
        when: "Zoomer sur une zone d'une vraie capture d'écran.",
        required_params: &["slides[].imagePath"],
        optional_params: &["slides[].targetRectPx", "slides[].zoomScale", "slides[].handNote"],
        entry_command: CRAFT_RENDER,
        keywords: &["capture", "interface", "ecran", "zoom", "screenshot", "site", "surlign"],
    },
    LiveSceneCard {
        id: "mc.clean_typo_punch",
        when: "Phrase choc plein cadre (1-3 lignes ; transparent sur B-roll -> TextClip natif).",
        required_params: &["lines"],
        optional_params: &["kicker", "accentWord", "accentColorHex"],
        entry_command: CRAFT_RENDER,
        keywords: &["phrase", "titre", "texte", "citation", "punch", "accroche", "typographie", "hook"],
    },
    LiveSceneCard {
        id: "mc.stacked_ui_cards",
        when: "Empiler des cartes : outils, offres, arguments.",
        required_params: &["cards[].title"],
        optional_params: &["eyebrow", "title", "cards[].metric", "cards[].logoSlug"],
        entry_command: CRAFT_RENDER,
        keywords: &["carte", "liste", "outil", "offre", "argument", "avantage", "fonctionnalite"],
    },
    LiveSceneCard {
        id: "mc.split_verdict_matrix",
        when: "Tableau critère par critère entre plusieurs options.",
        required_params: &["columns[].name", "rows[].feature", "rows[].cells[].status"],
        optional_params: &["title", "featureHeader"],
        entry_command: CRAFT_RENDER,
        keywords: &["tableau", "verdict", "matrice", "critere", "compar", "oui", "versus"],
    },
    LiveSceneCard {
        id: "mc.chapter_card_clean",
        when: "Carton de chapitre plein cadre (si transparent sur B-roll -> TextClip natif).",
        required_params: &["chapterNumber", "title"],
        optional_params: &["chapterLabel", "subtitle", "logoSlug"],
        entry_command: CRAFT_RENDER,
        keywords: &["chapitre", "partie", "intercalaire", "section", "ouverture"],
    },
    LiveSceneCard {
        id: "mc.custom_html",
        when: "Scène HTML/SVG/GSAP (ou Three.js opt-in useThree + surcouche [data-tc-id]).",
        required_params: &["html"],
        optional_params: &["css", "script", "useGsap", "useThree", "sfxCues"],
        entry_command: CRAFT_RENDER,
        keywords: &["scene", "animation", "anime", "motion", "svg", "html", "gsap", "three", "3d", "webgl", "sur mesure", "illustration"],
    },
    LiveSceneCard {
        id: "mcp.data_curve_storyteller",
        when: "Courbe SVG animée (2-7 points) via custom_html + presetId.",
        required_params: &["presetId", "title", "points[].label", "points[].value"],
        optional_params: &["unit", "sourceCitation", "accentHex"],
        entry_command: CRAFT_RENDER,
        keywords: &["courbe", "tendance", "evolution", "croissance", "krach", "graphique", "serie"],
    },
    LiveSceneCard {
        id: "mcp.bento_ecosystem_focus",
        when: "Grille Bento 2-6 tuiles à focus séquentiel (custom_html + presetId).",
        required_params: &["presetId", "tiles[].title"],
        optional_params: &["title", "tiles[].value", "tiles[].detail"],
        entry_command: CRAFT_RENDER,
        keywords: &["bento", "grille", "tuile", "pilier", "ecosysteme", "synthese"],
    },
    LiveSceneCard {
        id: "mcp.editorial_map_route",
        when: "Carte éditoriale et trajet pointillé SVG (custom_html + presetId).",
        required_params: &["presetId", "waypoints[].name"],
        optional_params: &["title", "subtitle", "waypoints[].xPct"],
        entry_command: CRAFT_RENDER,
        keywords: &["trajet", "itineraire", "geographie", "pays", "hub", "logistique", "route"],
    },
    LiveSceneCard {
        id: "mcp.press_clipping_highlight",
        when: "Coupure de presse 2.5D avec surlignage (custom_html + presetId).",
        required_params: &["presetId", "publicationName", "headline", "excerpt"],
        optional_params: &["dateLabel", "highlightPhrase", "paperTheme"],
        entry_command: CRAFT_RENDER,
        keywords: &["presse", "coupure", "article", "journal", "extrait", "rapport", "surlign"],
    },
    LiveSceneCard {
        id: "mcp.scrolling_chronology_rail",
        when: "Frise chronologique 2-6 jalons datés (custom_html + presetId).",
        required_params: &["presetId", "events[].year", "events[].headline"],
        optional_params: &["title", "events[].detail"],
        entry_command: CRAFT_RENDER,
        keywords: &["frise", "chronolog", "jalon", "historique", "date", "annee", "timeline"],
    },
    LiveSceneCard {
        id: "mcp.layered_blueprint_xray",
        when: "Vue éclatée 2-4 couches blueprint (custom_html + presetId).",
        required_params: &["presetId", "layers[].label"],
        optional_params: &["title", "layers[].detail", "layers[].tag"],
        entry_command: CRAFT_RENDER,
        keywords: &["blueprint", "eclat", "couche", "strate", "architecture", "dissection", "xray"],
    },
    LiveSceneCard {
        id: "mcp.threejs_parametric_stage",
        when: "Scène 3D Three.js déterministe + DOM [data-tc-id] (custom_html + presetId).",
        required_params: &["presetId", "title"],
        optional_params: &["subtitle", "items[].label", "items[].value"],
        entry_command: CRAFT_RENDER,
        keywords: &["threejs", "volume", "orbite", "histogramme", "spatial", "webgl", "3d"],
    },
];

pub fn live_scene_cards() -> &'static [LiveSceneCard] {
    &CARDS
}

/// Cartes les plus proches d'une intention déjà découpée en mots sans accent.
pub fn matching_cards(words: &[String], limit: usize) -> Vec<&'static LiveSceneCard> {
    let mut scored: Vec<(usize, &LiveSceneCard)> = CARDS
        .iter()
        .map(|card| {
            let hits = card
                .keywords
                .iter()
                .filter(|keyword| words.iter().any(|word| word.starts_with(**keyword)))
                .count();
            (hits, card)
        })
        .filter(|(hits, _)| *hits > 0)
        .collect();
    // Tri stable : à égalité, l'ordre du catalogue garde le composant sur mesure en dernier recours.
    scored.sort_by_key(|(hits, _)| std::cmp::Reverse(*hits));
    scored.into_iter().take(limit).map(|(_, card)| card).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::motion_craft::MotionCraftComponentId;
    use crate::editing_studio::motion_craft_presets;

    #[test]
    fn compact_cards_match_real_components_and_presets() {
        assert_eq!(live_scene_cards().len(), 16);
        let mut mc_count = 0usize;
        let mut mcp_count = 0usize;
        for card in live_scene_cards() {
            let size = serde_json::to_string(card).unwrap().len();
            assert!(size < 350, "{} : {size} o", card.id);
            if let Some(component) = card.id.strip_prefix("mc.") {
                assert!(
                    serde_json::from_value::<MotionCraftComponentId>(component.into()).is_ok(),
                    "{component} n'est pas un composant LiveScene"
                );
                mc_count += 1;
            } else if let Some(preset) = card.id.strip_prefix("mcp.") {
                assert!(
                    motion_craft_presets::find_preset(preset).is_some(),
                    "{preset} n'est pas un preset Motion Craft"
                );
                mcp_count += 1;
            } else {
                panic!("Préfixe de carte inconnu : {}", card.id);
            }
        }
        assert_eq!(mc_count, 9);
        assert_eq!(mcp_count, 7);
    }
}
