# Contexte actif flottant — 11 octobre 2026

Cette proposition retire l’onglet **Infos projet** du dock droit. L’icône Contexte déjà présente dans la barre d’outils devient le point d’accès discret à la fiche complète. Le dock droit reste réservé aux outils ouverts (Terminal, Navigateur, aperçu vidéo ou Média).

## Maquettes pré-code

Les deux images partent de la capture native récente `../navigation-rail-order-2026-10-11/after-live.png`. La composition masque l’ancien dock de contexte et montre les nouveaux états sous l’icône existante. Le grand espace libre à droite est intentionnel dans cette maquette : le rendu final laisse la zone de travail récupérer cette largeur.

- [Fiche complète au survol ou après clic](hover-context.png)
- [Notification éphémère après un changement de contexte](change-notification.png)
- [Script déterministe de rendu](render-context-mockup.ps1)

## Comportement demandé

- Un changement d’écran, de module ou de projet affiche un bref résumé sous l’icône, sans ouvrir le dock ni prendre le focus. La notification dure environ 3 secondes; un nouveau changement remplace celle qui est visible.
- Cliquer sur l’icône épingle ou ferme la fiche complète. Le survol de l’icône ouvre la même fiche; la fiche reste accessible pendant que le pointeur passe de l’icône à son contenu.
- La fiche reprend le contexte de l’écran, les détails du module lorsqu’il y en a un, le projet actif et l’état d’association CapCut. Les contenus longs restent lisibles dans une zone défilante.
- `Échap` ou un clic en dehors ferme une fiche épinglée. La notification elle-même ouvre également la fiche au clic.
- Le contexte reste accessible sur les écrans natifs et /tools. Le panneau Sites conserve son navigateur dédié; l’accès au contexte reste indépendant du dock.
- Le panneau droit ne conserve aucun onglet ou contenu de contexte. L’ancien réglage `context_visible` est ignoré lors de la normalisation afin que les préférences sauvegardées ne réouvrent pas l’inspecteur.

## Correspondance avec le code

- Icône existante : `shell_icons::Icon::Context` dans les barres supérieures native et /tools; le survol et le clic ouvrent la même fiche.
- Contenu de fiche : reprendre `render_context_panel` de `native/track-content-desktop/src/app/shell_ui.rs` et le placer dans une zone de premier plan ancrée à la réponse de l’icône.
- Dock droit : supprimer `RightPanelTab::Context` de `native/track-content-desktop/src/app.rs` et son bouton de `render_right_panel`; garder les onglets opérationnels.
- Notification : suivre les changements d’écran/module/projet dans l’état transitoire du shell, sans réutiliser les notifications d’erreur ou de succès des opérations.

## Critères d’acceptation

1. Aucun onglet « Infos projet » et aucun panneau de contexte permanent n’apparaissent dans le dock droit.
2. La fiche est lisible au survol, peut être épinglée par clic, se ferme avec `Échap` ou clic extérieur et ne masque pas les contrôles du panneau.
3. Le changement d’écran, de module ou de projet donne une notification brève, non intrusive et cliquable; redimensionner ou ouvrir le dock ne déclenche pas de notification.
4. Les autres onglets du dock, les sessions Terminal et l’aperçu Média restent accessibles.
5. Les anciennes préférences n’affichent pas de panneau vide au démarrage.

## Revue après implémentation

- Le code supprime `RightPanelTab::Context` et le bouton « Infos projet » du dock. L’icône Contexte reste dans la barre native et est aussi disponible dans /tools.
- La [capture native finale de la fiche après audit](after-audit-context-popover.png) montre le shell à 1936 × 1044, thème sombre, avec le contexte épinglé. Elle vient d’un profil temporaire isolé sans projet actif : « Aucun projet actif » est l’état réel de cette fixture, pas une donnée synthétique. La zone principale récupère la largeur libérée et réorganise ses cartes.
- La [capture native de la notification après audit](after-audit-context-notification.png) montre son placement sous l’icône et l’ellipse sur un titre long. La fixture la garde visible 15 secondes pour l’image; en utilisation normale, elle dure 3 secondes.
- Les images `after-diagnostic-context-*-final.png` conservent les captures de la première implémentation; les fichiers `after-audit-*` les remplacent comme références du code corrigé.
- La capture [premier rendu rejeté](after-diagnostic-context-popover.png) est conservée : thème clair et fiche trop haute. La version finale réduit la fiche à la hauteur de son contenu.
- Les propositions pré-code sont comparées avec la capture sombre [après changement du rail](../navigation-rail-order-2026-10-11/after-live.png), où le projet actif et l’onglet à retirer sont visibles. L’image pré-code laisse l’espace droit vide pour isoler la nouvelle fiche; le build final montre la vraie réorganisation du contenu dans cet espace.

### Audit du code

L’audit de suivi a révélé une régression latente dans `LayoutPreferences::effective` : malgré la normalisation au chargement, une préférence héritée `context_visible: true` pouvait encore réserver la largeur du dock si elle atteignait directement le calcul. Le calcul ignore maintenant ce champ dans toutes les surfaces; les tests couvrent aussi sa désactivation après désérialisation. Les clés JSON historiques `context_visible` et `context_width` sont conservées; la largeur devient la largeur mémorisée des panneaux auxiliaires. La notification tronque maintenant sur une seule ligne les noms de projet longs au lieu de déborder hors de sa carte.

La revue des fermetures confirme que le terminal, le navigateur, l’aperçu et le média sélectionnent un onglet restant; le lecteur Média est marqué fermé avant le choix du repli. Le survol garde une courte tolérance pour atteindre la fiche; clic, clic extérieur et `Échap` ferment ou épinglent selon l’état.

### Validation et limites

La suite native complète sous `gui-diagnostics` réussit : **302 réussis, 0 échec, 1 ignoré** (import D1 opt-in). `cargo run --features gui-diagnostics -- --gui-snapshot` reconstruit et capture les deux états; `rustfmt --check` ciblé et `git diff --check` réussissent. Toutes les validations Cargo utilisent le verrou partagé `cargo-target:native-track-content-desktop` (4 096 Mio, 2 threads). L’exécutable habituel était verrouillé par l’application déjà ouverte; les captures utilisent donc le répertoire ignoré `native/track-content-desktop/target/context-active-review` et un profil Desktop temporaire. Les captures [fiche épinglée après audit](after-audit-context-popover.png) et [notification avec titre long tronqué](after-audit-context-notification.png) prouvent le rendu egui natif et le réagencement; elles ne simulent pas le déplacement réel du pointeur ni ne mesurent le délai d’expiration/fondu en fenêtre interactive. Le profil temporaire est sans projet actif; les gestes réels du pointeur restent à qualifier dans la fenêtre interactive.

**Statut :** implémenté. La revue visuelle confirme la suppression de l’onglet, l’accès flottant et le réagencement de l’espace de travail. Le contenu lié à un projet actif a été comparé à la capture de base et au code; la capture finale elle-même utilise un profil projectless.
