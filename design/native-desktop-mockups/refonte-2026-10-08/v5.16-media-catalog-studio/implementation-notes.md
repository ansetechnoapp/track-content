# Classification des médias — comparaison code, capture et v5.16

## Preuve du build actuel

- Exécutable `gui-diagnostics`, SHA-256 `d5c5aa458fe9df936b15a070d3dc3c0a05f45bcdf3c34a9b4d182d695f0ce021`, viewport 1600 × 1000.
- Propriétaire principal : `native/track-content-desktop/src/app/media_ui.rs::media_module_screen`; calcul et modèle dans `native/track-content-desktop/src/media.rs`; commandes du module et description d’état dans `tool_catalog.rs`.
- Les captures [sans projet](../observations/build-current/module-media-current-v516-empty.png) et [avec le projet synthétique lié](../observations/build-current/module-media-current-v516-active.png) ont été prises sur le même build et comparées au code. Le thème Auto est clair sur l’hôte de capture; les propositions suivent les références natives sombres de l’utilisateur.
- Le seul projet est `gui-fixture`, titre `Diagnostic natif — fixture synthétique`, draft `GUI-FIXTURE-DRAFT`, révision 1, contenu `{"media":[]}`. Zéro média, opération, run ou tâche; aucune commande n’a été déclenchée. Le manifeste indique `actionParityTested: false`.

## Code et capture vérifiés

| État | Interface réelle et valeurs observées |
|---|---|
| Aucun projet actif | Le module affiche `CONTEXTE REQUIS`, `Inventaire non chargé`, `Les médias, filtres et traitements viennent du projet CapCut actif. Choisis un projet pour les afficher.` et `Choisir un projet natif…`, puis retourne avant d’afficher les commandes. Il n’y a pas de carte de projet active séparée. |
| Fixture active | Bandeau `Projet actif`, `projectId`, titre, révision 1 et `draftId`; le bouton `Changer de projet actif…` ouvre Projets. Le contenu du projet est vide. |
| Résumé | `À classer`; 0 média, 0 classé, 0 à classer, 0 original, 0 réutilisé, 0 hybride. `workflow_requirements([])` renvoie le parcours conservateur : `idea`, `niche`, `type`, `rights`, `brief`, `script`, `prompts`, `images`, `animation`, `voice`, `capcut`, `quality`, `publication`; voix optionnelle. |
| Commandes de révision | `Enregistrer la révision locale` est actuellement actif même sans changement; le clic aboutit à `Aucune modification à enregistrer`. `Recharger la révision` est actif tant que le catalogue est propre. `Importer l’inventaire CapCut inspecté` est désactivé sans rapport au draft exact. `Copier le catalogue JSON` est actif. La capture montre « Révision chargée 1 ». |
| Recherche et filtres | `Rechercher` avec l’indication `nom, identifiant, chemin, segment, note, traitement…`, bouton `Effacer`, puis filtres `Origine`, `Classement`, `Détail`, `Surface`, `Traitement`, chacun sur sa valeur « Toutes/Tous ». |
| Catalogue et historique | `Aucun média dans le catalogue du projet actif.`; `Historique de classification · 0 opération(s)` et `Les sauvegardes et leurs résultats apparaîtront ici.`; bouton `Ouvrir l’historique complet des opérations`. Une seule action native est visible : `Inspecter les médias CapCut pour variations`. |

La lecture de l’inventaire CapCut est distincte de son import explicite dans le registre local. Les autres commandes d’édition apparaissent dans les fiches lorsqu’un média est présent : développer la fiche, ajouter/retirer les segments d’origine (existant ou IA), ajouter/déplacer/retirer les traitements, créer un dérivé héritant lignée et traitements. Aucun de ces contrôles de fiche n’apparaît dans la capture vide.

## Comparaison à l’existant et correction de v5

La capture courante active montre une seule colonne : identité projet, résumé avec étapes, quatre commandes de registre, indication de lecture seule, recherche, filtres, état vide, historique, puis action native. À 1600 × 1000, cette séquence remplit presque toute la largeur sous le dock `Infos projet`.

L’ancienne `v5-focus-workspace/native/module-media.png` montre l’état projectless, mais le duplique en deux blocs : un panneau `PROJET NATIF` et un second `Inventaire non chargé`. Elle invente aussi `Changer de projet actif…` à la place de la seule action actuelle `Choisir un projet natif…`. La capture fraîche du build et le code corrigent cette représentation.

La v5.16 répartit l’état actif en trois niveaux : résumé de classification et workflow côte à côte, barre de révision unifiée, puis filtres et registre/historique en deux zones. Les filtres gardent cinq contrôles avec leurs labels; le registre vide ne contient aucune ligne média. L’état projectless comporte une seule garde et un vrai bouton de choix. La proposition conserve le dock natif et ne simule aucun rapport CapCut.

## Correspondance des contrôles et différence proposée

| Contrôle | Propriétaire/comportement | Proposition |
|---|---|---|
| `Choisir un projet natif…` | `media_ui.rs` → `Screen::Projects` lorsqu’aucun projet n’est actif. | Garde projectless autonome, CTA principal. |
| `Changer de projet actif…` | Même routage Projets lorsque le projet est actif. | Action secondaire dans le bandeau d’identité. |
| `Enregistrer la révision locale` | Sauvegarde le catalogue modifié dans une nouvelle révision; sans modification, renvoie un avis de non-opération. | Désactivé tant que `dirty == false`; activé dès qu’une fiche change. C’est une amélioration proposée, pas l’activation actuelle. |
| `Recharger la révision` | Recharge l’état courant et se désactive quand `dirty == true`. | Reste accessible dans le cas propre capturé. |
| `Importer l’inventaire CapCut inspecté` | Activé uniquement quand un rapport correspond au `draftId` actif; fusion explicite, catalogue ensuite sauvegardé. | Reste désactivé faute de rapport. |
| `Copier le catalogue JSON` | Copie le snapshot JSON du catalogue. | Commande secondaire visible. |
| `Ouvrir l’historique complet des opérations` | Ouvre `Screen::History`. | Reste dans le panneau historique vide. |
| `Inspecter les médias CapCut pour variations` | Action allowlistée `capcut.visual-variation-inspect`; lecture seule du draft lié. | Action native clairement séparée de l’import au catalogue. |
| Recherche et cinq filtres | État de module local; les filtres ne modifient pas les fiches. | Un bandeau recherche puis cinq contrôles de même taille, labels au-dessus pour éviter leur compression dans une ligne. |

Les commandes par fiche existent dans le code, mais les captures projectless et active vide ne permettent pas d’en prouver les états, l’ordre ni les valeurs. Ne pas dessiner de média, de lignée, de traitement ou de résultat synthétique pour les représenter.

## Mouvement proposé

- Quand le filtre change, conserver les cartes en place et faire apparaître le résultat de recherche en 100–120 ms; ne pas animer chaque ligne.
- Quand une modification rend le catalogue `dirty`, activer la sauvegarde par une transition d’accent de 120 ms; l’avis de persistance doit venir du vrai résultat de sauvegarde.
- Après import réel, faire apparaître les nouvelles fiches avec un fondu de 120–140 ms et garder une annonce du nombre ajouté. Respecter la réduction du mouvement.

Ces timings décrivent l’intention; aucun comportement animé n’a été ajouté ou vérifié.

## États restant à auditer

Catalogue peuplé avec origines mixtes, fiches développées, source héritée et IA, note, traitements multiples et ordre, dérivé, filtres actifs, recherche sans résultat, dirty state, conflit de révision, import CapCut, erreur de sauvegarde, historique non vide et artefacts restent à capturer et comparer au propriétaire avant implémentation. Le build de production et les pages React métier `/tools` restent hors de cette tranche.
