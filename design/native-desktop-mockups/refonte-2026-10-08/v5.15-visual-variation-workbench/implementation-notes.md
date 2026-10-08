# Variations visuelles — comparaison code, capture et v5.15

## Preuve du build actuel

- Exécutable `gui-diagnostics`, SHA-256 `d5c5aa458fe9df936b15a070d3dc3c0a05f45bcdf3c34a9b4d182d695f0ce021`, viewport 1600 × 1000.
- Propriétaire principal : `native/track-content-desktop/src/app/visual_variation_ui.rs::visual_variation_module_screen`; actions déclarées dans le registre natif `visual-variation`; gardes de lancement dans `script_ui.rs`.
- Les captures [sans projet](../observations/build-current/module-visual-variation-current-v515-empty.png) et [avec liaison synthétique](../observations/build-current/module-visual-variation-current-v515-active.png) ont été reprises sur ce build, puis relues avec le code. Leur thème automatique est clair sur cet hôte; la proposition sombre suit les références natives fournies par l’utilisateur.
- Projet, draft, titres et profil actif sont de diagnostic synthétique. Révision 1; zéro média, rapport, sélection, reçu watcher, opération ou résultat; aucune action n’a été exécutée. Le manifeste garde `actionParityTested: false`.

## Code et capture vérifiés

| État | Rendu courant et gardes |
|---|---|
| Sans projet | Le panneau `Contexte verrouillé` indique `projectId : aucun`, `draftId : aucune liaison`, le message exact de liaison requise et `Changer de projet actif…`. Les panneaux médias et watcher restent visibles. Les sept raccourcis du registre apparaissent dans cette capture; leur parité d’activation et leurs effets n’ont pas été testés. |
| Liaison synthétique | `gui-fixture` / `GUI-FIXTURE-DRAFT`; les titres Studio et CapCut correspondent exactement. La liaison satisfait le prédicat visible, mais aucun draft réel n’est utilisé. |
| Médias et précontrôle | Aucun rapport : `Aucun rapport chargé. Utilise l’action d’inspection ci-dessous.`; aucune vidéo cochée, aucun précontrôle affiché. Les cases de média n’apparaissent qu’après réception du rapport. |
| Surveillance | Aucun reçu : `État non chargé. Sélectionne « Consulter l’état » dans les actions natives, puis exécute l’action de lecture.` La sélection `Choisir l’action « Consulter l’état »` choisit `capcut.visual-variation-watch-status`; ce choix n’exécute pas la lecture. |

Le lien n’est prêt que si le projet actif contient le même `draftId` non vide et si `capcut_title == title`. Le code place les contrôles dans cet ordre : contexte, inventaire vidéo, éventuel précontrôle, raccourcis natifs, état du watcher, puis éventuels erreurs/avis et artefacts enregistrés. Les raccourcis viennent de `render_module_action_shortcuts(ui, "visual-variation")`.

## Comparaison à l’image de l’existant

La capture du build courant garde le flux vertical d’egui : contexte, médias, éventuel précontrôle, commandes natives et surveillance persistante. La v5 `module-visual-variation.png` ajoutait un panneau de synthèse, tout en conservant une pile de cartes et une grille d’actions similaire; elle ne distinguait pas clairement l’état actif sans rapport.

La v5.15 crée une hiérarchie de travail propre au module. L’identité de liaison est compacte en tête; la grande zone médias et ses quatre actions occupent la colonne principale; les trois commandes de surveillance et le statut de watcher ont un espace séparé. L’état projectless a une composition distincte. Les commandes restent nommées selon le registre; aucune vidéo, ligne de rapport, progression ou sortie n’est dessinée.

## Correspondance des commandes

| Contrôle proposé | Commande/propriétaire | État et limites |
|---|---|---|
| `Changer de projet actif…` | `visual_variation_ui.rs` → `Screen::Projects` | Action de contexte visible avec ou sans liaison. |
| `Inspecter les médias CapCut pour variations` | Raccourci natif `capcut.visual-variation-inspect` | Lecture du draft; aucun rapport n’est présent dans les captures. |
| `Précontrôler une variation visuelle` | Raccourci natif `capcut.visual-variation-preflight` | Dépend du rapport et des médias choisis. |
| `Ajouter ou corriger une piste miroir du brouillon lié` | Raccourci natif `capcut.visual-variation-mirror` | Écriture CapCut soumise aux contrôles et à la confirmation Desktop. |
| `Créer les variantes vidéo image-only` | Raccourci natif `capcut.visual-variation-render` | Rend des fichiers locaux; aucun rendu ni artefact n’est simulé. |
| `Choisir l’action « Consulter l’état »` | Sélection de `capcut.visual-variation-watch-status` | Ne lance pas l’action; elle prépare le choix pour la lecture ultérieure. |
| `Consulter l’état de la surveillance visuelle` | Raccourci natif `capcut.visual-variation-watch-status` | Lit l’état persistant; aucun reçu n’est capturé ici. |
| `Démarrer la surveillance miroir automatique` | Raccourci natif `capcut.visual-variation-watch-start` | Utilise uniquement les médias explicitement choisis; configuration sauvegardée dans SQLite. |
| `Arrêter la surveillance miroir automatique` | Raccourci natif `capcut.visual-variation-watch-stop` | Suit la fin ou la restauration éventuelle de transaction. |

Les sept raccourcis actuels restent visibles dans les deux captures, même sans liaison; la capture seule ne prouve pas que l’action est valide. Le lancement natif applique une garde sur le projet/draft lié et ses titres. Ne pas transformer la maquette en promesse de parité d’activation. Les onglets Médias/Surveillance sont des repères de composition proposés, pas de nouveaux boutons.

## Mouvement proposé

- Au changement de sélection, mettre à jour le résumé de liaison et son état en 120 ms, sans déplacement ni animation des cartes.
- Après inspection réelle, révéler les lignes de médias par un fondu court de 120–140 ms; ne pas précocher les vidéos.
- Après lecture watcher, remplacer uniquement le message vide par le statut reçu. Aucune animation continue ou pulsation décorative; respecter le réglage de réduction du mouvement s’il existe dans l’application.

Ces timings sont une proposition de conception, pas un comportement déjà implémenté ou validé dans egui.

## États restant à auditer avant l’implémentation

Rapport avec plusieurs vidéos, média absent/présent, sélection partielle, précontrôle bloqué et prêt, progression et erreurs de rendu, confirmation de miroir, résultat d’append, watcher démarré/arrêté, heartbeat périmé, liaison devenue obsolète, reprise du worker, erreurs et artefacts restent à capturer. Le code de ces états doit être comparé avant la réalisation de chaque vue. Aucun test n’a été lancé.
