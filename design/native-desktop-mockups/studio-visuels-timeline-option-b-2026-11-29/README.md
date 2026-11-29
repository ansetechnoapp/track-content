# Visuels — Timeline Option B (chronologies indépendantes, bloc repliable, galerie projet) — 29 novembre 2026

Maquette de porte de conception pour l’évolution de la timeline de `EditingStudioView::ScriptVisuals`.

## État visé
- **État A (`proposal-visuels-timeline-free-collapsed-1920x1028.png`, `1280x820`) :** sur une chronologie libre/vierge (`Chronologie 04`), la zone `Préparation / Recherche` est auto-repliée en bandeau compact (`24 px`), libérant la hauteur pour `Montage · Chronologie 04`. La `Galerie visuelle` affiche le pool de visuels du projet et le badge qualité passe en `Mode libre`.
- **État B (`proposal-visuels-timeline-expanded-audio-1920x1028.png`) :** en mode déplié, `Voix · Waveform` affiche les vrais clips audio et `peak_profile` de la `Composition` active, et `Visuels · Recherche (V1)` accepte les placements libres sans `passage_id`.

## Revue avant code
- Les libellés métier (`Visuels`, `Script & Passages`, `Skills`, `Galerie visuelle`, `Détails du visuel`, `Script / Passages`, `Voix · Waveform`, `Visuels · Recherche (V1)`, `Montage · Chronologie XX`) correspondent aux propriétaires Rust existants.
