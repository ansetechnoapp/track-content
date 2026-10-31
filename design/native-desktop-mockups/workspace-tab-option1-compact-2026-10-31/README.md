# Navigation par onglets — Option 1 compacte et légère — 31 octobre 2026

## Demande utilisateur
L’utilisateur a validé l'Option 1 (Style « Fluent Capsule Studio ») avec deux spécifications explicites :
1. Rendu **compact et léger** (faible encombrement vertical, marges équilibrées, micro-croix de fermeture).
2. **Pas de texte à la ligne** (mono-ligne stricte sans retour à la ligne ni troncature intempestive).

## Diagnostic de l'existant (Deuxième capture utilisateur)
Sur la capture de contrôle envoyée par l'utilisateur :
- L'icône de l'onglet suivant (*Accueil agents*) était directement collée à la bordure droite de l'onglet actif (*Studio de montage*).
- Les onglets inactifs étaient « nus » (sans fond ni bordure au repos) et leur texte en `weak_text_color()` paraissait délavé et inachevé.
- La croix de fermeture était un simple caractère typographique "×" minuscule au lieu d'une pastille vectorielle soignée.

## Corrections de finition appliquées dans `shell_ui.rs`
1. **Espacement entre onglets garanti (8.0 pt)** : `ui.spacing_mut().item_spacing.x = 8.0` déclaré directement à l'intérieur de `ui.horizontal`. Les capsules ne se touchent plus jamais.
2. **Structure de capsule pour tous les onglets** :
   - Onglet actif : fond sélection vert doux + bordure accentuée `1.0 pt`.
   - Onglets inactifs : fond doux `faint_bg_color` + fine bordure `widgets.noninteractive.bg_stroke` (les onglets ont une vraie consistance physique).
   - Onglet au survol : éclairage dynamique `widgets.hovered.bg_fill` et bordure `widgets.hovered.bg_stroke`.
3. **Typographie et contraste** :
   - Remplacement de `weak_text_color` par `text_color` sur les inactifs pour une excellente lisibilité.
   - Poids semi-bold réservé à l'onglet actif.
   - Maintien strict du mono-ligne avec `TextWrapMode::Extend`.
4. **Bouton Fermer vectoriel 16×16 px** :
   - Tracé vectoriel précis avec `crate::shell_icons::Icon::Close`.
   - Pastille douce à bords arrondis (`CornerRadius: 4`) au survol avec changement de curseur en main pointée.

## État de validation — 31 octobre 2026

- `cargo check --message-format short --locked --offline --jobs 2` réussit via le scheduler partagé; Cargo signale 65 avertissements dans le crate, sans avertissement dans le code des onglets modifié.
- `rustfmt --edition 2024 --config skip_children=true --check` et `git diff --check` réussissent.
- Aucune capture post-build de cette finition n’est disponible. `capture-before.png` est la baseline et `mockup-option1-compact.png` reste une proposition; le rendu natif, l’échelle DPI, le survol et l’activation clavier/souris restent à qualifier.
