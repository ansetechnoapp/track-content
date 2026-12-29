//! Neuf cartes courtes des composants LiveScene : de quoi choisir le bon sans charger le catalogue.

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

const CARDS: [LiveSceneCard; 9] = [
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

    #[test]
    fn nine_compact_cards_match_the_real_components() {
        assert_eq!(live_scene_cards().len(), 9);
        for card in live_scene_cards() {
            let size = serde_json::to_string(card).unwrap().len();
            assert!(size < 350, "{} : {size} o", card.id);
            let component = card.id.strip_prefix("mc.").unwrap();
            assert!(
                serde_json::from_value::<MotionCraftComponentId>(component.into()).is_ok(),
                "{component} n'est pas un composant LiveScene"
            );
        }
    }
}
