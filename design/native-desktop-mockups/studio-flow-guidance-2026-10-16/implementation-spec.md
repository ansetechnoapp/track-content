# Spécification — parcours d’approbation vers l’animation

**Contrat archivé au 28 octobre 2026 :** les références à l’onglet et à l’ouverture de la conversation Agents décrivent l’ancienne interface. L’action actuelle prépare des fichiers de contexte locaux et n’envoie pas de message. Voir [`agent-context-share-2026-10-28`](../agent-context-share-2026-10-28/README.md).

## Écran et état vérifiés

- Surface : `Screen::EditingStudio`, build natif actuellement chargé, fenêtre 1920 × 1005, `pixels_per_point = 1`.
- Projet observé : « Une minute pour commencer », planche r7, révision approuvée, frame 1 sélectionnée.
- Les captures pré-code [planche approuvée](baseline-board-approved-egui.png) et [frame sélectionnée](baseline-frame-review-egui.png) viennent de `agent-control snapshot`; elles montrent le framebuffer egui natif. La première est capturée après avoir ouvert la planche en modal puis l’état d’origine **Frame sélectionnée** est restauré.
- Les deux captures partagées par l’utilisateur sont également conservées dans l’historique de conversation. Elles montrent la même planche r7 et le même panneau de commentaires; leur empreinte de build n’est pas affichée.

## Comportement actuel confirmé dans le code

- `board_strip_ui` appelle `DesignStore::approve_board`. La commande écrit l’approbation de la révision et affiche ensuite une notification. Elle ne démarre aucun rendu et ne change pas de vue.
- `DesignStore::require_current_approval` protège l’étape de préparation de l’animation. Son point d’entrée CLI, `design_require_approved`, vérifie l’autorisation; le rendu est une opération de production distincte.
- `comments_panel_ui` n’active **Publier le retour** que lorsqu’une révision est sélectionnée et que le texte n’est pas vide. Ce formulaire n’est pas une étape obligatoire de validation. Il sert à transmettre une correction, une reprise ou une remarque.
- L’onglet **Agents** existe déjà dans le panneau partagé. Les captures actuelles n’offrent aucun passage direct depuis l’approbation ou le formulaire.

## Proposition de parcours

1. Après validation, garder l’écran en place et afficher un bloc permanent **Étape suivante** qui dit que la planche est approuvée et que le rendu ne démarre pas automatiquement.
2. Remplacer le bouton de validation par l’état **Planche validée · révision N** quand l’approbation correspond à la version courante. Ajouter **Ouvrir la conversation Agents** dans le bloc. Le texte indique de demander la préparation à l’agent; le clic ferme le modal de planche si nécessaire et ouvre la conversation Agents existante.
3. Renommer visuellement la section commentaires en retour facultatif. Dire clairement qu’un texte vide n’empêche pas la suite.
4. Offrir le même bouton **Ouvrir la conversation Agents** au bas du panneau. Il est activé quand la révision courante est approuvée et mène à la conversation Agents; il ne publie aucun commentaire et ne lance pas le rendu.
5. Garder **Publier le retour** désactivé tant que le texte est vide. Un commentaire ne sera jamais créé implicitement.

## Maquettes déterministes

- [Planche approuvée — prochaine étape visible](proposed-approved-board.png)
- [Frame sélectionnée — retour facultatif et continuité](proposed-optional-feedback.png)
- [Script de composition](render_mockups.py)

Les maquettes utilisent les captures live comme fond et remplacent seulement les zones nécessaires par des contrôles dessinés de façon déterministe. La navigation vers Accueil agents est une proposition raccordée à une destination déjà présente; elle ne lance aucune génération.

## Implémentation et revue post-build

- `board_strip_ui` remplace le bouton répété par **Planche validée · révision N** quand la révision est approuvée. Un encart **ÉTAPE SUIVANTE** demande d’ouvrir Agents et d’y demander la préparation; il précise que le rendu ne démarre pas automatiquement.
- `comments_panel_ui` affiche **FACULTATIF** et dit qu’aucun texte n’est nécessaire pour continuer. Le bouton **Publier le retour** reste désactivé à vide; **Ouvrir la conversation Agents** s’active avec l’approbation courante.
- Les deux boutons ouvrent la conversation Agents existante. Le bouton du panneau de planche ferme son modal; aucun des deux boutons n’envoie un message, ne crée un commentaire ou ne lance un rendu.
- Tant que la planche n’est pas validée pour sa révision courante, le passage vers Agents affiche un état désactivé et une infobulle demandant la validation. Un changement de révision impose une nouvelle approbation.
- Le build diagnostic `Build-AgentUpdate.mjs --diagnostics --activate` compile et active le chemin debug par défaut avec SHA-256 `1262848148cd5b6a25a658aeffb5d5a44f7dab55ca31c85bec0e868e9d440808`. Les captures post-build à 1920 × 1080 sont conservées dans [`postbuild/`](postbuild/). Elles utilisent un projet synthétique sans planche ni approbation : elles confirment le libellé **FACULTATIF**, **Ouvrir la conversation Agents** et la consigne de préparation, mais pas l’état approuvé ni le clic. Les maquettes montrent l’état approuvé proposé.
- Le formatage Rust ciblé et `git diff --check` passent. Aucun test automatisé n’a été lancé. La fenêtre utilisateur n’a pas été redémarrée; le build compilé n’est pas encore chargé dans cette fenêtre.

## Points d’acceptation

- Après **Valider la planche**, le Studio montre ce qui vient d’être validé et où continuer.
- La suite s’ouvre par **Ouvrir la conversation Agents**, depuis le modal ou le panneau de retour.
- Le retour reste facultatif; le champ peut rester vide et **Publier le retour** reste désactivé.
- Une approbation périmée ne permet pas d’afficher le passage comme prêt à préparer l’animation.
- Le flux n’annonce pas que la génération a commencé; la préparation et le rendu restent des actions de production séparées.
