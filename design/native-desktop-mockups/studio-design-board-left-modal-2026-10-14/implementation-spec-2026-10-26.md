# Planche intégrée et modal pleine largeur — 26 octobre 2026

## Demande

Dans **Frame sélectionnée**, garder l’aperçu principal et afficher aussi la planche de conception dans un panneau intégré à côté. Une icône d’agrandissement ouvre le modal. Le modal doit utiliser toute la largeur disponible du Studio.

## Scénario

Depuis **Frame sélectionnée**, comparer l’image choisie avec les autres images de sa scène, sélectionner une autre frame en gardant l’aperçu et les commentaires à portée, puis agrandir la planche pour examiner les cartes et ses commandes. Fermer le modal avec **Fermer**, Échap, un clic extérieur ou la sélection d’une carte.

## Preuve de départ et comparaison code/capture

- La capture native live de **Frame sélectionnée** est `baseline-frame-selected-live-2026-10-26.png` (1920 × 1032 points, `pixels_per_point = 1`). Le Studio était sur le projet **Pourquoi c’est l’enfer d’être apprentie boulangère à Pompéi**, modal fermé, révision de planche 13 et mode 6 cartes. Le processus utilisait `target/agent-updates/b0bf361070c39d0abdd6f0229d7079a2ffac017403ad35cd8fd6fb1e669332a4/track-content-desktop.exe`, SHA-256 `D593B28747DE56B522D637C4DA06D97D1443703E9F6A305F3C927FEBC3E04D88`.
- `baseline-frame-selected-user-2026-10-26.png` et `baseline-board-modal-user-2026-10-26.png` conservent les deux captures fournies. Elles ne contiennent pas l’empreinte du binaire. La capture native live du premier état montre la même hiérarchie et les mêmes contrôles; la capture du modal montre le panneau actuel étroit.
- Le code source concorde avec les captures : `frame_panel_ui` rend le titre, la révision, **Frames de conception**, **Actualiser**, l’aperçu avec zoom et sa justification; `comments_panel_ui` rend l’inspecteur à droite; `board_strip_ui` rend la validation, l’étape suivante, les scènes, les rangs et les densités 1/6/12.
- L’écart précis est la géométrie : `design_board_panel_rect` plafonne le panneau à `DESIGN_BOARD_PANEL_MAX_WIDTH = 620` points, alors que l’info-bulle du bouton annonce une ouverture « en pleine largeur ». La capture utilisateur confirme ces 620 points environ.

## Proposition visuelle

![Aperçu et planche intégrée côte à côte](proposal-inline-board-2026-10-26.png)

![Modal de planche sur toute la largeur du Studio](proposal-expanded-board-2026-10-26.png)

Les variantes compactes sont présentées à 1280 × 800 : [planche intégrée](proposal-inline-board-compact-2026-10-26.png) et [modal agrandi](proposal-expanded-board-compact-2026-10-26.png). Les compositions réutilisent les libellés et images visibles dans les captures fournies. Les vignettes affichées sont les rangs 7 à 12, comme dans la capture de la planche; la barre de défilement indique que les autres cartes restent accessibles.

## Spécification d’implémentation

### Vue intégrée

- Dans l’espace principal de **Frame sélectionnée**, conserver le lecteur de frame et ajouter un panneau **Frames de conception** à sa droite. La zone de commentaires existante reste à droite du groupe aperçu/planche.
- Donner la priorité à l’image sélectionnée : environ 62 % de la largeur du groupe pour l’aperçu, 38 % pour la planche, avec un rail borné entre 160 et 520 points et une largeur d’aperçu minimale de 200 points. À 1280 × 820, la liste défile verticalement à côté de l’aperçu. Quand le groupe devient trop étroit pour conserver ces deux largeurs, la planche passe sous l’aperçu.
- Afficher la révision de planche, l’état validé/non validé, les scènes, leur compteur `x / 12` et les cartes de frame. La carte de la frame choisie reçoit un traitement sélectionné quand elle est visible. La liste utilise les textures et métadonnées déjà chargées par `Workspace`; aucune miniature de remplissage n’est créée.
- L’icône **⛶ Agrandir** porte le nom/infobulle **Agrandir la planche de conception**. Elle ouvre le modal existant.
- Cliquer une carte intégrée sélectionne sa révision courante et actualise l’aperçu et l’inspecteur de commentaires. Dans la vue intégrée, le panneau reste ouvert et **Frame sélectionnée** reste active. Dans le modal, la sélection conserve le comportement actuel : elle ferme le modal et affiche la frame choisie.
- L’action **Actualiser** reste disponible dans l’en-tête de l’aperçu. Les commandes d’approbation, d’étape suivante et de densité restent dans la vue agrandie.

### Modal

- Étendre le panneau à la largeur de `work_area` moins les marges internes; supprimer le plafond fixe de 620 points. Conserver le calcul depuis le viewport réel du Studio.
- Le panneau commence sous la navigation de vues et suit le bas du viewport Studio. Le voile reste borné au Studio; le shell global et les docks frères restent utilisables conformément à la décision de portée du 26 octobre.
- Garder **Fermer**, Échap, le clic extérieur consommé, la sélection de frame/version et les actions de planche actuelles.
- Les rangées d’actions se réorganisent selon la largeur. La densité 1/6/12 reste un maximum de colonnes; le nombre réel dépend de l’espace utile et de la largeur minimale existante des cartes.

## Revue de la proposition

- **Tâche et hiérarchie :** l’aperçu reste la surface principale; la planche visible à côté rend la comparaison immédiate. Le bouton nommé **Agrandir** révèle sans ambiguïté le modal.
- **Lisibilité et densité :** à 1920 × 1032, les cartes visibles gardent leurs descriptions dans la proposition. À 1280 × 800, l’aperçu reste exploitable et la planche compacte défile verticalement à côté. Le modal utilise six cartes par ligne dans les deux propositions.
- **États préservés :** la maquette présente l’état réellement capturé `Planche validée · révision 13`, `12 / 12`, commentaires vides et frames 7–12. Elle n’ajoute pas d’état métier ni de données de projet fictives.
- **Clavier et sortie :** le modal conserve Échap et **Fermer**; le bouton agrandir garde un libellé visible en plus de son icône.
- **Preuve post-build :** les captures framebuffer finales vérifient les géométries à 1280 × 820 et 1920 × 1032. Elles utilisent la fixture diagnostique `gui-fixture`, qui n’a pas de planche ni d’image dans le registre isolé; les compositions déterministes ci-dessus montrent les cartes remplies à partir des captures utilisateur. Le code relie les sélections aux données existantes, mais aucun clic n’a été injecté dans une fenêtre.

## Points d’acceptation

1. Sur une fenêtre large, aperçu et planche apparaissent côte à côte dans **Frame sélectionnée**.
2. La sélection d’une carte intégrée actualise l’image et les commentaires sans fermer la planche intégrée.
3. Le bouton **⛶ Agrandir** ouvre la planche dans un modal presque bord à bord sur toute la largeur de travail du Studio, y compris l’inspecteur Commentaires, sous le shell global.
4. Le modal garde ses commandes, Échap, **Fermer**, le clic extérieur consommé et la sélection qui ferme le modal.
5. Le shell global et les docks ne sont pas recouverts par le modal.
6. Les cartes et leurs versions continuent d’utiliser les données de planche existantes; la règle des douze images distinctes et l’approbation restent inchangées.

## Implémentation et revue post-build — 26 octobre 2026

`frame_review_layout` place maintenant l’aperçu et la planche dans le même groupe. Le rail réutilise les scènes, cartes et textures existantes; sélectionner une carte ou une version actualise l’aperçu sans fermer la vue intégrée. Sous 372 points de largeur intérieure, le groupe empile la planche sous l’aperçu. L’icône **⛶** ouvre le modal. `design_board_panel_rect` ne plafonne plus la largeur à 620 points : le panneau suit `work_area` avec les seules marges de 8 points, sans recouvrir le shell global.

Le build `Build-AgentUpdate.mjs --diagnostics` a réussi pour le bundle `2ec3cf9c8b58b51c8dca4c4754388e11e2d47bd0026078fbc5d5530598677226`; SHA-256 de l’exécutable : `47f45c996b95bed879b2cf646b5377d47dea2b977cbe29257bd7c4aa69dc43bd`. Il compile avec 48 avertissements Rust non bloquants. Les captures [intégrée 1280 × 820](capture-inline-1280x820-post-build-2026-10-26.png), [intégrée 1920 × 1032](capture-inline-1920x1032-post-build-2026-10-26.png) et [modal 1920 × 1032](capture-modal-1920x1032-post-build-2026-10-26.png) proviennent du framebuffer egui du binaire final et ont été inspectées. Elles confirment la hauteur du rail, le côte-à-côte compact et le modal presque bord à bord. Elles affichent l’état vide de la fixture isolée, sans donnée du projet utilisateur.

Le captureur a écrit les PNG valides puis a signalé un délai à la fermeture de sa fenêtre; le code de mise en page a été compilé et les images relues. La fenêtre de l’utilisateur n’a pas été redémarrée. Aucun test automatisé n’a été exécuté; les sélections ont été vérifiées dans le chemin de code et par audit statique, pas par un clic injecté.

## Audit, corrections et preuve live — 26 octobre 2026

L’audit a relevé deux écarts : le contrôle d’agrandissement n’affichait que le pictogramme **⛶**, malgré le libellé prévu, et la pile aperçu/planche pouvait dépasser la hauteur disponible en vue étroite. Le bouton porte maintenant **⛶ Agrandir**; son titre devient **Planche** dans le rail le plus compact. La disposition empilée garde un aperçu d’au moins 360 points et place l’ensemble dans une zone à défilement vertical. La vue côte à côte conserve un aperçu minimal de 200 points.

Le test ciblé `app::editing_studio_editor_ui::tests` réussit (**2/2**), dont les bornes pleine largeur de la modale et le calcul des tailles côte à côte/empilées. `rustfmt` et `git diff --check` passent sur les deux fichiers Rust touchés. `Build-AgentUpdate.mjs --diagnostics` publie le bundle `988b2fd8c790bbaf2acfa9be99770ccbabe7c7d1c14949143272213c58831786`; SHA-256 de l’exécutable : `51e8ab0c71d93a540f26cc6fbf27fb2baea6378de3c1a4ee5d37b94044111b1f`. Le build réussit avec 48 avertissements Rust non bloquants.

La vérification live a lancé ce binaire sur le projet réel **Pourquoi c’est l’enfer d’être apprentie boulangère à Pompéi** : viewport 1920 × 1032, planche approuvée en révision 13, 12 frames. Le bouton **⛶ Agrandir** a été cliqué dans l’application; l’état live confirme `design_board_open = true`. La [capture réelle de la vue intégrée](capture-inline-real-project-1920x1032-post-build-2026-10-26.png) montre l’aperçu et les cartes côte à côte. La [capture réelle du modal](capture-modal-real-project-1920x1032-post-build-2026-10-26.png) montre sa largeur de 1888 points dans la zone Studio, sous le shell.

La [capture de sélection en ligne](capture-inline-selection-real-project-1920x1032-post-build-2026-10-26.png) prouve qu’un clic sur la deuxième carte change l’image et le texte de scène tout en gardant le rail ouvert; l’état Desktop conserve `design_board_open = false`. Le mode compact a aussi été vérifié dans la fenêtre réelle à 1280 × 820 : la [capture après défilement](capture-compact-scroll-real-project-1280x820-post-build-2026-10-26.png) montre l’aperçu empilé puis les cartes de planche accessibles en faisant défiler le groupe. Les captures synthétiques précédentes restent uniquement des références de géométrie; elles ne remplacent pas ces preuves live.
