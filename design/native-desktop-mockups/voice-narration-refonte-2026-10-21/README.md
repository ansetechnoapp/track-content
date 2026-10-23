# Voix · Nettoyage et narration — proposition de refonte — 21 octobre 2026

Proposition visuelle pour le seul écran natif **Nettoyage voix off** (`module:voice`). Elle repart de l’interface claire en cartes et met la revue en attente au premier plan, avec un panneau de revue sombre, des surfaces de travail ivoire et des accents ambre/vert. Les onglets et le rail du logiciel restent ceux du shell natif.

## Maquettes

- [État chargé, décision en attente](proposal-main-loaded.png) — 1920 × 1080.
- [Lecture partagée en cours et session locale indisponible](proposal-main-session-error.png) — 1920 × 1080.
- [Défilement bas, aucune audition disponible](proposal-lower-scroll.png) — 1920 × 1080.
- [Spécification des contrôles, preuves et mouvements](implementation-spec.md).
- [Exploration ImageGen archivée](explorations/imagegen-concept-v1.png) et [prompt exact](imagegen-prompt.md).
- [Trois captures utilisateur fournies](references/).

La proposition déterministe reprend le `projectId` et les états visibles dans les captures. La capture 1 montre une composition antérieure où le nettoyage importé est une carte principale; les captures 2 et 3 montrent la carte plus récente **Créer deux versions de ma voix**, le nettoyage avancé replié et la partie basse de la page. Cette différence est consignée dans la spécification.

## Comparaison des preuves

Le code courant a été lu dans `voice_ui.rs`, `voice_tts_editor_ui.rs`, `voice_review.rs` et `script_ui.rs`. Les captures 2 et 3 correspondent aux contrôles actuellement rendus par ces propriétaires; les valeurs et gardes sous la ligne de flottaison sont vérifiées dans le code. Les trois captures n’identifient pas leur build. `agent-control status` renvoie `running: false`, donc aucune capture fraîche du build courant n’a pu être obtenue. Les PNG de proposition restent des maquettes de travail; ils ne sont pas une revue de fidélité native ni un feu vert d’implémentation.

L’image ImageGen est conservée comme exploration, pas comme maquette finale : elle place le message de session indisponible après la carte de revue, alors que le code l’affiche dans `À écouter et valider` avant l’élément en attente. Sa mise en page reste aussi proche de la composition claire antérieure. La proposition finale a été composée en SVG et rendue en PNG pour garder le texte, les valeurs, l’état désactivé et la position de l’erreur vérifiables.

## État du travail

Les maquettes, leur spécification et la référence canonique ont été préparées. Aucun fichier Rust n’a été modifié, aucune action audio n’a été lancée et aucun test n’a été exécuté. La revue visuelle d’une fenêtre native compilée reste à faire lorsque le build et une fenêtre correspondante seront disponibles.
