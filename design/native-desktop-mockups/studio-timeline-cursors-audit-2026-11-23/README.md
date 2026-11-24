# Audit correctif — curseurs des timelines

Date : 23 novembre 2026  
Périmètre : module partagé et cinq timelines du Studio de montage. Le plan source est `plan-implementation-curseurs-timelines.md`.

## Écarts trouvés et corrigés

- **Texte — verrouillage et lecture seule :** le drag d’un passage pouvait écrire ses horaires directement dans la composition même quand le curseur signalait `NotAllowed`. Le début du drag est maintenant refusé dans ces états et le relâchement annule l’édition si l’état est devenu bloquant pendant le geste.
- **Liaison de clips :** `LinkPending` était défini mais jamais envoyé au résolveur; le clip restait déplaçable et les cibles invalides semblaient actives. La timeline utilise maintenant le mode de liaison, vérifie la cible via `Composition::can_link_clips`, bloque le drag pendant ce mode et refuse les pistes verrouillées.
- **Visuels du script — hit-test trim :** le curseur utilisait une poignée réduite à 25 % des clips étroits, tandis que le drag utilisait toujours 10 px. Le mode de drag est maintenant choisi par le même résolveur et le même rectangle que le curseur.
- **Curseur pendant le drag :** le scrub de la règle Texte et le séparateur des Visuels perdaient leur curseur dès que le pointeur sortait de la zone. Ils utilisent maintenant `on_hover_and_drag_cursor`.
- **Timeline principale — rejet de séquence :** un déplacement bloqué par une séquence narrative gardait l’icône `Grabbing` et le badge normal. L’éditeur expose maintenant l’état de rejet; la timeline affiche `NotAllowed` et le badge d’erreur jusqu’à la prochaine position valide.

Les changements audio précédemment audités conservent le contrôle de verrouillage par clip et le curseur `Grabbing` pour les points d’enveloppe. Les erreurs de `storage.rs` et `work_panel.rs` restent hors du périmètre de cette correction.

## Vérifications

- `cargo fmt --manifest-path native/track-content-desktop/Cargo.toml -- --check` — **réussi**.
- `cargo check --locked --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` — **réussi**, profil `dev` terminé en 50,22 s.
- `git diff --check` sur les fichiers audités — **réussi**. Git signale uniquement que certains fichiers LF seront normalisés en CRLF au prochain accès.
- `cargo check --locked --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --tests --jobs 2` — **bloqué par huit erreurs de tests préexistantes** : `storage.rs:5422` lit le champ inexistant `NativeProjectSummary::source`; `work_panel.rs:211,259,346,349,365,374,381` appelle `open_tabs()` alors que `open_tabs` est un champ. Aucun des huit diagnostics ne cible les fichiers de timeline. Les tests unitaires ajoutés n’ont donc pas pu être exécutés.

## Limite de preuve visuelle

Le statut Desktop en lecture seule indiquait une session ouverte sur un projet existant. Aucune entrée souris ni capture de cette session n’a été faite. Les vérifications ci-dessus établissent le formatage, la compilation du binaire et l’absence d’erreurs de patch; elles ne constituent pas une inspection visuelle dans la fenêtre Desktop.
