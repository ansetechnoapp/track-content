# Icônes vectorielles du bureau et infobulles

## Contexte

Track Content Desktop, interface Rust/eframe/egui, 6 octobre 2026. Les captures jointes demandaient des icônes reconnaissables dans le rail et les commandes compactes, avec le texte explicatif au survol.

## Symptôme observé

Le rail utilisait des initiales (A, P, I, N, O, W, S); certains contrôles de barre utilisaient des glyphes isolés qui apparaissaient comme des carrés peu explicites dans les captures fournies. Les commandes d’icônes compactes avaient déjà des infobulles pour la plupart des actions.

## Cause confirmée

Le relevé du 2 octobre ([rendu egui et glyphes](../2026-10-02/native-egui-font-fallback-visual-check.md)) avait établi que la police embarquée ne contenait pas certains glyphes Unicode et les remplaçait par des carrés. L’inspection du code et des ressources Desktop n’a trouvé aucun jeu d’icônes déjà intégré à réutiliser.

## Résolution

Ajout de `native/track-content-desktop/src/shell_icons.rs`, qui trace les symboles du shell directement avec les primitives de peinture egui, sans dépendance ou téléchargement. Le rail affiche maintenant des pictogrammes pour Accueil, Projets, Importer, Nouvelle production, Opérations, Outils web, Sites et Paramètres. Les onglets primaires, leur fermeture, les trois commandes de panneau et le bouton de repli du bandeau `/tools` utilisent aussi ces dessins. Chaque icône interactive expose une infobulle en français avec l’action ou le nom complet.

## Prévention

Pour les icônes du shell, dessiner avec les primitives egui ou utiliser une police/ressource dont les glyphes ont été vérifiés dans le framebuffer. Toute commande sans libellé doit conserver une infobulle descriptive. Ne pas déduire le rendu d’un caractère Unicode depuis le seul code source.

## Validation

- `rustfmt --edition 2024 native/track-content-desktop/src/shell_icons.rs` et `git diff --check` ciblé réussissent.
- `cargo build --locked --jobs 2 --features gui-diagnostics` réussit sous le bail Cargo partagé (4 096 Mio, 2 threads). Il reste cinq avertissements `dead_code` dans `dossiers.rs`, `storage.rs` et `tools_web_workspace.rs`, sans lien avec cette modification.
- Captures framebuffer 1280 × 820 inspectées : [atelier natif](../../native/track-content-desktop/work/desktop-icons-audit/icons-3c58d54c3a9d4d789cb361367a9b2633.png) et [mode `/tools`](../../native/track-content-desktop/work/desktop-icons-audit/tools-101d56e57d724aaf8003a2228a254699.png). Les icônes sont visibles et aucune case de remplacement n’apparaît dans ces contrôles.

## Limites

Le diagnostic neutralise la souris et le clavier; l’apparition effective de l’infobulle après survol n’a donc pas été observée dans la fenêtre. Les chaînes sont reliées via `on_hover_text` et le code compile, mais leur placement visuel au survol reste non vérifié.
