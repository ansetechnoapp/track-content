# Thèmes clair, sombre et automatique du Desktop — 6 octobre 2026

## Faits observés

- Les paramètres Desktop existent déjà dans l’écran natif et sont persistés dans la table SQLite `app_settings`.
- `ui_theme::configure` reconstruisait pourtant les visuels avec `Visuals::light()` à chaque image; une préférence de thème ne pouvait donc pas rester appliquée.
- Egui 0.33 reçoit la préférence de thème système depuis l’intégration native eframe/winit. `ThemePreference::System` sélectionne le thème système courant et tient compte de ses mises à jour.

## Cause confirmée

Le thème clair était codé en dur dans la configuration visuelle appelée à chaque image. La persistance seule n’aurait pas suffi : l’application aurait réécrit les couleurs claires au rendu suivant.

## Résolution appliquée

- Ajout des choix Clair, Sombre et Automatique dans les paramètres de l’atelier natif.
- Persistance du choix dans `app_settings` sous `ui_appearance`; les profils existants sans cette clé utilisent Automatique.
- Automatique délègue à `egui::ThemePreference::System`. Un indicateur des préférences système détectées est affiché dans le réglage.
- Configuration de palettes claires et sombres distinctes, appliquées aux deux styles egui; surfaces de navigation, cartes, accueil et espaces de travail suivent maintenant le thème.
- Le terminal conserve son fond sombre et sa palette de console dédiés.

## Prévention à conserver

Ne pas reconstruire systématiquement les visuels depuis `Visuals::light()`. Appliquer d’abord la préférence d’apparence puis configurer séparément les palettes claire et sombre, afin que le mode automatique reste piloté par l’intégration système.

## Validation

- `cargo check --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` réussi sous le scheduler partagé (4 096 Mio, 2 threads, verrou `cargo-target:native-track-content-desktop`). Cinq avertissements `dead_code` préexistants restent affichés.
- `rustfmt --edition 2024 --check native/track-content-desktop/src/ui_theme.rs` réussi.
- `git diff --check` sur `app.rs` et `ui_theme.rs` réussi.
- `rustfmt --check app.rs` n’est pas propre dans le dépôt courant : il relève de nombreux écarts de formatage déjà présents et des changements de navigation préexistants; le fichier n’a pas été reformatté globalement.
- Aucun test ni essai de fenêtre Desktop n’a été lancé; l’application visuelle en fenêtre reste à observer.
