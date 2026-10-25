# Motion natif — spécification de convergence

## Objectif et état

Réunir l’accès aux deux catalogues Motion natifs dans une seule destination, avec deux modes visibles : **Séquences · 53** et **Templates vidéo · 123**. Le total de 176 désigne deux types de travail différents. Les mélanger dans une seule liste masquerait leur différence de production et de sortie.

La convergence d’interface conserve pour l’instant les deux contrats de brouillon, les formats, les moteurs et les sorties. Une migration de données ou un changement de moteur nécessite un contrat explicite et ses propres portes de validation.

## Parcours principal

1. L’utilisateur ouvre **Motion** depuis le rail natif avec un projet actif.
2. La rangée de modes nomme clairement les deux espaces et leur nombre réel.
3. Le mode sélectionné reste visible pendant la consultation du catalogue.
4. Le changement de mode conserve le brouillon du projet dans son espace d’origine.
5. Les actions existantes, leur préflight et leurs reçus demeurent dans leur espace d’origine.

## Composition et comportements proposés

- Remplacer le couple de navigation directionnelle (« Ouvrir les 123… » / « Retour à Motion… ») par une seule rangée partagée au sommet du module.
- Utiliser le titre **Motion**, puis deux contrôles `selectable_value` avec les libellés exacts **Séquences · 53** et **Templates vidéo · 123**. Le contrôle actif garde le traitement vert déjà employé par le thème egui.
- Garder le mode initial actuel — Séquences — afin de ne pas modifier le parcours courant.
- Sur sélection de Templates vidéo, basculer vers le workspace existant et charger son brouillon, sans réinitialiser le brouillon Séquences.
- Sur sélection de Séquences, revenir à son workspace existant; le chargement/projet SQLite continue selon les règles actuelles.
- Afficher les deux contrôles dans `horizontal_wrapped` pour les largeurs compactes. Les commandes longues du workspace Templates doivent pouvoir passer à la ligne.
- Utiliser des petits boutons d’import sous 760 pt. Quand la place restante l’exige, réduire la largeur du champ de recherche en réservant l’espace du filtre; conserver sa largeur habituelle sur l’écran large.
- Conserver le contexte `projectId` / `draftId CapCut`, les deux compteurs, les filtres, les réglages, les médias, les préflights et les actions de rendu actuels.

## Comparaison code/capture avant changement

Captures natives du binaire courant, fenêtre 1280 × 820, projet **Une minute pour commencer**, projet `projet-3f424433-6d23-4ac7-8b78-56d34be295d7`, brouillon CapCut `94D1C057-99FA-46FE-BF50-E5D052FBC705` :

- Séquences docké : `baseline/sequencesDocked.png`, SHA-256 `a0f6d301283b688fb6151e0267f20160333ea608e932bfdbd763b346320bfbd0`.
- Templates docké : `baseline/templatesDocked.png`, SHA-256 `124258bf80ccfba8596d26b93d58bd2ed14a998d11e1bef24a3c3ab5b3f5af92`.
- Templates pleine largeur : `baseline/templatesWide.png`, SHA-256 `893774203e4183334638029e68b7dda4aaae3f735db7af2d9ed1299cc306dc5e`.
- Exécutable du Desktop observé : SHA-256 `3F2CF4C4D1B9A29DB47F0EF10D5D6BBEB28FFF4BD78CA4A99C269885B725728D`.

L’écran Séquences docké affiche le titre, l’action vers les templates, son contexte de projet, les 53 séquences, le lecteur et ses réglages. Le titre et l’action occupent deux lignes dans la largeur d’environ 420 pt. L’aperçu du titre « ATTENDS » est tronqué dans le canevas de l’état sélectionné; la note de l’éditeur annonce déjà que la composition spécialisée du WebM reste à porter.

L’écran Templates docké affiche le retour, le titre HyperFrames, le contexte projet, le filtre, la catégorie et les importations. Le titre/contexte s’enroulent; le menu de catégorie et le texte du pipeline se font couper sur cette largeur. La page pleine largeur conserve les mêmes commandes sans ce problème de largeur. Ce sont des observations de la capture; la surface CEF enfant blanche dans le framebuffer ne permet pas de juger son rendu.

La proposition statique rapproche les deux modes sur les deux captures dockées et garde l’état du catalogue visible. L’aperçu et les commandes de contenu sous l’en-tête demeuraient inchangés dans cette tranche initiale. Le reflow ultérieur du storyboard et des réglages est suivi séparément dans [Templates compact](templates-compact-reflow/README.md); il améliore l’ergonomie étroite sans résoudre le rendu de séquence tronqué ni l’absence d’aperçu animé des templates.

## Correspondance avec le code source existant

| Surface | Contrôles/comportements observés dans le code |
|---|---|
| Motion · 53 séquences | `motion_module_screen` dans `native/track-content-desktop/src/app/motion_ui.rs`; catalogue `crate::motion::catalog()`; recherche, sélection, montage, contenu/style, aperçu egui, import/export et préflight/rendu WebM. |
| Motion · 123 templates | `motion_templates_screen` dans `native/track-content-desktop/src/app/capcut_motion_templates_ui.rs`; `crate::motion_templates::templates()`; recherche/catégorie/collection, storyboard, images/vidéo/audio, préflight, manifeste/recette et rendu MP4. |
| Routage commun | `module:motion` dans `native/track-content-desktop/src/app/module_router.rs`; le choix de mode reste dans `motion_template_workspace.active`. |
| Persistance | Brouillons Séquences et Templates séparés, par projet, dans SQLite; références et reçus de sortie distincts. |

Cette proposition ne crée pas de nouveaux formats d’export, de données ou d’actions. Elle remplace les deux commandes de navigation par deux modes nommés du même écran.

## Revue de conception avant implémentation

- **Clarté :** les deux types de travail et leurs nombres restent directement visibles; « Motion » devient le titre commun.
- **Hiérarchie :** les modes viennent avant les actions propres à chaque mode; les filtres/rendus restent secondaires à la navigation.
- **Densité :** à 420 pt, les textes tiennent sur la rangée proposée; `horizontal_wrapped` reste la solution de repli.
- **Filtres :** la proposition compacte réserve l’espace du filtre « Toutes les catégories » et garde les trois boutons média dans le panneau.
- **Clavier :** les deux contrôles sont des widgets egui sélectionnables; valider le focus/clavier sur le binaire construit.
- **État :** le mode actif est distingué par le style du thème et ne dépend pas du seul pointeur.
- **Responsive :** le dock ouvert est la variante critique; le filtre de catégorie ne doit pas dépasser le bord de contenu.
- **Limite responsive restante :** le workspace Templates a ensuite reçu des seuils dédiés (760/1040/600 pt), mais les transitions exactes, le storyboard et le build final restent à valider en fenêtre selon la [preuve reflow](templates-compact-reflow/README.md).
- **Mouvement :** aucun mouvement décoratif ajouté; le changement de workspace peut rester immédiat.
- **Limites :** la proposition est un composite statique. La capture du CEF enfant, le clipping egui après changement, le focus réel et la fidélité du nouveau binaire devront être revus après compilation.

## Critères d’acceptation de cette tranche

1. Une seule destination Motion expose les deux espaces avec les nombres exacts 53 et 123.
2. Le passage entre modes n’efface ni ne remplace aucun brouillon, média ou reçu.
3. Chaque commande visible actuelle reste disponible dans son espace, avec les mêmes conditions.
4. À environ 420 pt, les deux modes, le filtre de catégorie et les importations restent accessibles sans être coupés; la preuve historique de cet état vient du bundle `91d58d`, et la preuve plus récente du body à ~790 pt vient du bundle `e5f35c4d`.
5. Le binaire construit montre le mode actif, garde la navigation clavier, et ressemble à la proposition aux largeurs compactes et pleine largeur.

## Résultat post-build

- Bundle diagnostics `13ce89bc961a52a14aedb2e7e0a74716b228d40c99e8ca01f7637c0e2b6a9073`, SHA-256 exécutable `b0f8d1a202e38a359e699dd3d613c108b3146a947c6add8a6280172713e9d8b1`.
- La capture `post-build/sequences-docked-bundle-13ce.png` est un snapshot egui live 1280 × 820 du mode Séquences avec le dock. Elle montre les deux options, Séquences actif et le contenu resserré après le retrait de la commande directionnelle.
- Le mode Templates a une capture post-build du bundle `e5f35c4d…` à environ 790 pt dans [le dossier compact](templates-compact-reflow/post-build/templates-compact-wide-bundle-e5f35c4d.png). Elle montre l’en-tête et le début des réglages pleine largeur; le storyboard est hors du cadre.
- Le dernier build source `6f7501ca0c3fa7983458b2d417c6d28f5a19344c6b38d4a2db15af1f15679b54` (SHA exécutable `f7a214852b6a048831fc4cc360674da7dfa4b0a8587ba00e4b7aa0c421b09d8b`) ajoute le wrap des noms média longs et compile avec 47 avertissements. Il n’a pas été ouvert en fenêtre; l’image e5 ne le qualifie pas.
- La proposition 53 correspond à la capture dans la hiérarchie et au style de sélection actif; elle conserve délibérément le titre « ATTENDS » tronqué. La proposition Templates est un composite déterministe de la baseline actuelle avec l’en-tête et le reflow supérieur prévus; le body deux-colonnes n’est pas déclaré responsive.

Ces critères qualifient la convergence d’accès; ils ne suffisent pas pour retirer Motion web.
