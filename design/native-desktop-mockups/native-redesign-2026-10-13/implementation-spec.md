# Spécification — refonte native du 13 octobre

## Intention

Remplacer la géométrie répétée des cartes par une composition conçue pour chaque tâche. La coque de fenêtre observée reste celle du build courant; seule la zone métier de trois écrans change.

| Écran | Propriétaire UI | Proposition principale |
|---|---|---|
| Vectoriser une illustration | native/track-content-desktop/src/app/vectorize_ui.rs | Bande de contexte, rangée de ressources, grand canevas, puis réglages et commandes sous le canevas |
| Paramètres et informations | native/track-content-desktop/src/app/workspace_screens_ui.rs | Tableau vertical à lignes pleine largeur, avec libellés/descriptions à gauche et commandes alignées à droite |
| Nouvelle production | native/track-content-desktop/src/app/production_ui.rs | Rail vertical des quatre étapes; catalogue en tableau de recettes; brief séquentiel; plan et revue présentés dans la même coque d’étapes |

Le rail global, les menus et onglets du haut, le sélecteur Atelier natif et le panneau partagé sont hors du changement. La route React /tools reste hors périmètre.

## Inventaire initial — code et capture comparés

Toutes les captures avant refonte viennent du même binaire diagnostique (c3f636…), à 1600 × 1000, et d’un profil Desktop créé sous %TEMP%. Le registre de projet était vide; aucune commande métier, lecture de ressource CapCut, modification, rendu, approbation, plan ou décision n’a été déclenché.

### Vectoriser une illustration

Propriétaire actuel : vectorize_ui.rs, écran vectorize_module_screen.

La capture [avant refonte](baseline/vectorize-current.png) montre exactement le contenu projectless du code : le contexte **Projet lié**, projectId absent, draftId sans liaison, le bouton **Changer de projet actif…** et son avertissement; la ressource **Images du brouillon** sans lecture et **Actualiser les images CapCut** désactivé; le canevas vide; le profil **Illustration couleur**, le prompt facultatif à 600 unités et **Copier le prompt**; les trois actions dynamiques observées et leur note de confirmation Desktop. Aucun état conditionnel n’est visible sur cette capture.

Le code expose aussi, mais cette capture ne les active pas :

- liste filtrée aux photos, identifiant, nom, dimensions/disponibilité, copie du nom et copie de l’identifiant;
- aperçu local borné à 24 Mpx et 10 Mio; message d’absence/inaccessibilité;
- profils Illustration couleur, Personnage plat, Logo et Noir et blanc; prompt plafonné à 600 unités UTF-16; changement d’entrée qui invalide le précontrôle;
- formulaires de précontrôle, rendu animé, ajout append-only dans une nouvelle piste CapCut; confirmation Desktop conservée dans les formulaires;
- phase/progression/job, statut et erreur; détails du précontrôle; dernier rendu, prompt, nombre de couleurs, chemins SVG, dimensions/durée MP4;
- artefacts du projet, copie/affichage du chemin, aperçu SVG et lecteur partagé des médias.

### Paramètres et informations

Propriétaire actuel : workspace_screens_ui.rs, settings_screen.

La capture [avant refonte](baseline/settings-current.png) correspond à la source : thème **Automatique**, thème Windows détecté **clair**, densité **Standard**, restauration d’onglets cochée dans le profil diagnostique isolé, bibliothèque et panneau commun masqués, panneau positionné **En bas**, aucun projet actif, chemin Desktop de diagnostic, version 0.1.0 et note de conservation des données. Les contrôles de chemin **Copier le chemin** et **Ouvrir le dossier** sont visibles. Aucun feedback de sauvegarde n’est présent dans cette capture.

État du code observé le 13 octobre : **Thème de l’application** propose Clair/Sombre/Automatique; **Densité de l’interface** propose Standard/Compact; **Navigateur intégré** expose **Restaurer les onglets du Navigateur**, enregistre l’adresse et la page active mais pas l’historique arrière/avant; **Disposition des panneaux** contient les deux cases, **En bas**, **À droite** et **Réinitialiser la disposition**. Avec un projet actif, projectId et draftId lié sont copiables. Les feedbacks d’enregistrement et erreurs de lecture restent affichables.

### Nouvelle production

Propriétaire actuel : production_ui.rs, écran production_screen.

Les captures [Profil](baseline/production-current.png) et [Brief et sources](baseline/production-brief-current.png) confirment le code projectless : contexte requis, projectId absent, changement de projet, avertissement sur le titre exact; quatre étapes avec Profil/Brief accessibles et Plan/Revue désactivées sans plan; recette **Explication de données** v3 sélectionnée; en brief, titre du projet, résultat attendu, fichier de données obligatoire et trois blocages. Le bouton **Construire et enregistrer le plan** est désactivé.

Le catalogue contient neuf recettes v3 ordonnées par titre, chargées de recipes/*.json. Une recette expose son résumé, sa famille, l’approche, le mode de sources, son nombre de tâches/sources et **Continuer vers le brief**. Le brief conserve les entrées de la recette, les validations d’identité/titre, les blocages et la garde de construction. Le plan réel expose son statut, les dépendances/états, les verrous, estimations, durées, erreurs, résultats, contrôles locaux, rechargement, reprise, copie JSON et passage en revue humaine. La revue vérifie les dépendances et le projectId exact avant **Approuver le plan** ou **Refuser cette version**.

Les vues Plan peuplée et Revue humaine n’ont pas de capture diagnostique dans le build courant. Elles sont inventoriées depuis le code, mais leur état rendu n’est pas présenté comme observé et aucune donnée de projet ou de plan fictive ne sert de preuve.

## Contenu des propositions et correspondance fonctionnelle

### Vectorize

proposed/vectorize-workbench-projectless.png montre l’état projectless correspondant à la capture initiale, sans photo, métrique de rendu ou sortie inventée. Le canevas occupe l’essentiel de la zone métier; la rangée de sources apparaît au-dessus et les deux groupes **Réglages du traitement** / **Actions natives déjà raccordées** en dessous. Le profil et la copie de prompt restent proches du texte édité. Le canevas d’état vide est neutre : il ne simule aucun média CapCut.

Quand une lecture est disponible, les éléments de ressource doivent rester sélectionnables sur la rangée horizontale, conserver leur nom/identifiant/dimensions/disponibilité et leurs deux commandes de copie. L’aperçu conserve le fichier choisi et sa limite de décodage. Les sections chargement, précontrôle, progression, résultat et artefacts restent conditionnelles et dans cet ordre sous les commandes. Les erreurs persistent auprès de l’opération correspondante; la confirmation Desktop et l’isolation du projet exact ne changent pas.

### Paramètres

proposed/settings-control-table.png rassemble les options sous forme de lignes de préférence, sans répéter une grille de cartes. La largeur de libellé est fixe dans la proposition; à largeur réduite, libellé et contrôles s’empilent. Les valeurs projectless reproduisent la capture, notamment la préférence Navigateur cochée. Pour un contexte actif, les deux ID et leurs commandes Copier apparaissent à la place de l’état vide. Chemin, feedbacks, erreurs, version et politique de conservation restent disponibles.

### Production

Les propositions proposed/production-recipes-table-projectless.png et proposed/production-brief-projectless.png gardent le contexte du projet en haut et remplacent la rangée d’étapes horizontale par le rail vertical. Les étapes 03/04 restent bloquées sans plan; la navigation vers 02 reste disponible.

Le catalogue devient une liste tabulaire de neuf choix sélectionnables; les résumés et familles viennent des manifestes. La fiche de la recette retenue prend toute la largeur et conserve version, résumé, approche, mode des sources, nombre d’étapes/sources et **Continuer vers le brief**.

Le brief place dans une seule séquence le profil sélectionné, le projet/titre, le résultat attendu, les entrées nécessaires, le contrôle des sources et la garde finale. Aucun précontrôle ne crée le plan : **Construire et enregistrer le plan** garde la validation existante.

Le rail demeure la navigation d’étape des vues Plan et Revue. Dans Plan, le code garde le même plan et ses mêmes commandes; les tâches sont alignées en séquence verticale avec leurs métadonnées de dépendance/résultat. Revue garde ses gardes, sa note et les deux décisions. Aucune donnée n’est ajoutée ou retirée pour faire paraître l’état plus complet. Ces deux compositions ne sont pas visuellement qualifiées faute de capture diagnostique actuelle.

## Direction visuelle et comportement

- Palette claire présentée : fond gris très légèrement vert, surface blanche, texte anthracite, accent forêt cohérent avec le thème egui courant, orange réservé aux blocages. Les valeurs et contrastes de thème suivent l’apparence globale clair/sombre; aucune page ne force un thème.
- Segoe UI, niveaux de titre distincts, alignements réguliers, bordures fines, peu de cadres emboîtés.
- Vectorize : espace de travail du média, pas un tableau de bord.
- Paramètres : lecture en balayage vertical, contrôles toujours attachés à leur libellé et à leur explication.
- Production : l’ordre de travail reste perceptible au changement de phase; Plan/Revue n’imitent pas le catalogue.
- Pas d’animation décorative. Les transitions d’étape restent immédiates et les états de progression lisibles; aucun réglage de mouvement n’est ajouté.
- À 980 × 680 points : le rail Production passe en ligne et se replie selon la largeur (capture : trois étapes puis une); les préférences gardent leurs libellés à gauche et leurs contrôles à droite; le canevas Vectorize conserve une zone exploitable. Les captures réduites sont au dossier `post-build-responsive-verified-980x680/`.

## Revue des maquettes raster

Les images sont produites par render_mockups.py, pas par le moteur imagegen, afin de garantir les libellés et états exacts.

| Vérification | Résultat |
|---|---|
| Vectorize : labels, états projectless, contrôles et actions comparés au code et à la capture courante | Concordants; canevas vide, actualisation désactivée, formulaires d’action visibles |
| Paramètres : valeurs, restauration Navigateur, cases, chemin, version et actions comparés au code et à la capture courante | Concordants; valeurs issues du profil diagnostique temporaire |
| Production Profil : neuf recettes, fiche sélectionnée, contexte et accès d’étape comparés au code et à la capture courante | Concordants; libellés/catalogue issus des manifests natifs |
| Production Brief : champs, source obligatoire, trois blocages et garde comparés au code et à la capture courante | Concordants; aucune donnée projet injectée |
| Images de plan actif/revue humaine | Non produites; ces états n’ont pas de capture de référence dans le build courant |

## Intégration dans le logiciel — 13 octobre 2026

Les quatre maquettes ont été intégrées dans les modules propriétaires, après leur comparaison avec la capture d’avant refonte et les contrôles actuels. Les fonctions métier et leur état source restent la référence; les changements portent sur la structure de présentation et les interactions de sélection existantes.

| Écran | Intégration | Contrôles post-build |
|---|---|---|
| Vectoriser une illustration | `vectorize_module_screen`, `render_vectorize_resources`, `render_vectorize_canvas`, `render_vectorize_inspector` dans `vectorize_ui.rs`. Les ressources forment une rangée sélectionnable; l’aperçu prend toute la largeur; réglages et actions sont placés dessous. Les copies de nom/id, limites de prompt, invalidation du précontrôle et actions du registre sont conservées. | `post-build-verified-2026-10-13/vectorize-post.png`, `post-build-responsive-verified-980x680/vectorize-post-980x680.png` |
| Paramètres et informations | `settings_screen`, `settings_preferences_column`, `settings_information_column` et `settings_preference_row` dans `workspace_screens_ui.rs`. Apparence, densité, restauration Navigateur, visibilité/ancrage/réinitialisation, projet, chemin, version et feedback sont réunis en lignes de préférence. Les écritures sauvegardent les valeurs existantes par leurs fonctions propriétaires. | `post-build-verified-2026-10-13/settings-post.png`, `post-build-responsive-verified-980x680/settings-post-980x680.png` |
| Nouvelle production | `production_screen`, rail d’étapes, `render_recipe_catalog`, `render_recipe_option`, `render_recipe_detail`, brief et contrôles Plan/Revue dans `production_ui.rs`. Le catalogue affiche les neuf recettes de manifestes; choisir une ligne conserve l’invalidation d’un plan existant; le brief et ses gardes sont séquentiels. | `post-build-verified-2026-10-13/production-post.png`, `post-build-verified-2026-10-13/production-brief-post.png`, et leurs variantes dans `post-build-responsive-verified-980x680/` |

Le build final avec `gui-diagnostics` a réussi : SHA-256 `e39c602cd4f29c87888268f8d87baaa74214ca9bc2fd6514fdbfadf5613b1cdb`. Les huit captures utilisent le profil isolé sous `%TEMP%`, sans projet, ressource CapCut, plan, approbation, écriture ni rendu. La fenêtre 1600 × 1000 montre entièrement les quatre vues d’état projectless; à 980 × 680, l’étape de production se replie sur deux rangées et les zones dépassant la fenêtre restent sous le bord de défilement.

Les états projet actif pour les préférences, ressources Vectorize lues, progression/précontrôle/rendu/artefacts, plan peuplé et revue humaine ne sont pas capturés. Les fonctions de contrôle et leurs conditions sont conservées dans le code; leur fidélité visuelle demeure non vérifiée. Le thème sombre n’a pas été capturé. Aucun test n’a été lancé, conformément à la consigne de ne pas exécuter de tests sans demande explicite.

