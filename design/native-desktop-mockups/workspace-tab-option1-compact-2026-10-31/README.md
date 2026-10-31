# Navigation par onglets — Option 1 compacte et légère — 31 octobre 2026

## Demande utilisateur
L’utilisateur a validé l'Option 1 (Style « Fluent Capsule Studio ») avec deux spécifications explicites :
1. Rendu **compact et léger** (faible encombrement vertical, marges équilibrées, micro-croix de fermeture).
2. **Pas de texte à la ligne** (mono-ligne stricte sans retour à la ligne ni troncature intempestive).

## Diagnostic de l'existant
- La capture de départ (`capture-before.png`) montre une double boîte parasite générée par `ui.selectable_label()` à l'intérieur d'un `egui::Frame` vert, un trait de soulignement coupant les arrondis de la pilule, des onglets inactifs sans consistance ni retour de survol, et une croix de fermeture lourde.
- Le code source correspondant se trouve dans `native/track-content-desktop/src/app/shell_ui.rs::workspace_tab_strip`.

## Maquette pré-code
- `mockup-option1-compact.png` illustre la proposition :
  - **Onglet actif** : capsule épurée (radius 6px), fond vert doux sans boîte imbriquée, icône accentuée, texte mono-ligne en 12.5px semi-bold, bouton de fermeture pastille 16×16 px.
  - **Onglets inactifs** : légers et clairs, retour de survol doux au passage de la souris, hitbox active sur l’intégralité de la capsule.
  - **Pas de texte à la ligne** : rendu avec `TextWrapMode::Extend` et conteneur horizontal continu.

## Implémentation Rust egui
- Remplacement de `selectable_label` par un conteneur interactif `ui.interact(rect, tab_id, Sense::click())`.
- Utilisation de `egui::Label::new(...).wrap_mode(egui::TextWrapMode::Extend)` pour interdire tout saut de ligne.
- Création d'un micro-bouton de fermeture compact (hitbox 16×16 px).

## État de validation — 31 octobre 2026

- Le code du survol peint le fond avant les icônes et les libellés; l’effet ne les recouvre donc pas.
- La fermeture conserve une hitbox de 16×16 px, distincte de la hitbox complète de l’onglet.
- La compilation native a été vérifiée par `cargo check --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop`.
- La capture après build n’est pas disponible dans cette session; le rendu réel, l’échelle DPI et la navigation à la souris restent à confirmer.
