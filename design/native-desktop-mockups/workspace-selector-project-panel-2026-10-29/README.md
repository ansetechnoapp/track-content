# Sélecteur « Espace » dans le panneau Projets — 29 octobre 2026

**État :** la décision et le code ont été corrigés après la clarification utilisateur du 29 octobre. Sous Windows, **Espace** apparaît uniquement dans le panneau Projets. Si Projets est masqué, Espace disparaît aussi de la rangée supérieure. Une capture post-build du bundle corrigé montre l’état masqué à 1280 × 820.

## Demande et portée

La demande vise le sélecteur Windows **Espace · Studio de montage**, encadré en rouge dans l’image jointe, et la zone du panneau Projets encadrée en jaune. Les cadres colorés servent à désigner les emplacements; le texte de l’image ne donne aucune consigne produit supplémentaire. L’image jointe montre **Timeline** et le panneau Projets ouvert. Son build est inconnu.

Le sélecteur change la destination principale entre **Atelier natif**, **Studio de montage** et **Navigateur**. Il est distinct du changement de projet qui reste dans le panneau Projets.

## Éléments examinés

- `baseline/user-annotated-reference.png` est la copie de l’image fournie : Studio, **Timeline**, sélecteur dans la rangée des onglets et panneau Projets ouvert.
- `baseline/live-window-open-viewport.png` est une capture de la fenêtre Desktop en fonctionnement, recadrée à son viewport de **1920 × 1032 px**. Le statut rapportait `pixels_per_point: 1`, `screen: editing-studio` et le projet actif **Expérience avec une bouteille Mirinda**. Le panneau Projets était ouvert. La capture indique **Montage vidéo** alors que `desktop status` signalait `text_audio`; cette divergence concerne la sous-vue Studio, pas les commandes déplacées.
- `baseline/live-window-hidden-viewport.png` montre l’ancien comportement avec Projets replié et Espace dans la barre supérieure. Cette image est historique et ne représente plus la décision retenue.
- Les captures Desktop viennent de `target/debug/track-content-desktop.exe`, obtenues avec `PrintWindow` puis recadrées aux 1920 × 1032 points du viewport. Le framebuffer représente le shell egui et montre le lecteur; aucune conclusion sur les pixels CEF n’est tirée. L’exécutable sur disque a ensuite été relevé au SHA-256 `3CE423AF13927788C0CE7C4DB347E72A9D54910B5CF5C7CF776C2710909E5C08`. La correspondance du code source et de cet exécutable reste à confirmer par la capture post-build.

Le code courant explique les contrôles visibles : `shell_ui.rs::primary_section_selector` construit le menu; `shell_ui.rs::top_toolbar` le rend avant les onglets Windows; `project_selector_ui.rs::active_project_sidebar` rend le titre **PROJETS**, le nombre de projets, la recherche, le projet actif et la liste. La capture jointe et la capture actuelle diffèrent sur la sous-vue, mais elles montrent la même rangée de shell et le même panneau partagé.

## Disposition retenue

Placer **Espace** dans son propre rang, en haut du panneau Projets, au-dessus du titre **PROJETS**. Garder le titre et son compteur sur leur ligne actuelle. Le panneau fait 260 points de large; après ses marges, son contenu dispose d’environ 236 points, ce qui permet au contrôle existant de 210 points de garder son libellé complet. Le rang ajouté et son espace inférieur utilisent environ 36 points verticaux. Recherche, projet actif et liste restent dans le même ordre et la liste conserve son défilement.

Quand le panneau Projets est ouvert, afficher **Espace** dans son propre rang, au-dessus du titre **PROJETS**. Retirer le sélecteur de la barre des onglets et commencer les onglets après la marge gauche normale. Cela libère l’espace occupé par le sélecteur pour les onglets ouverts. Quand le panneau Projets est masqué, y compris par le seuil compact existant, ne rendre le sélecteur nulle part dans l’interface Windows. Pour changer d’espace, rouvrir Projets avec la bascule de la barre de titre.

Dans **Navigateur** et **Outils web** Windows, ne pas rendre d’autre instance d’Espace; le sélecteur reste exclusivement dans Projets. Les autres plateformes gardent leur disposition.

## Implémentation et revue post-build

La rangée est intégrée à `active_project_sidebar` au-dessus de **PROJETS**. Sous Windows, `top_toolbar`, **Navigateur** et **Outils web** ne rendent aucune instance d’Espace. Quand le panneau est masqué, aucun sélecteur n’est visible; la bascule Projets de la barre de titre permet de le retrouver. Les actions du sélecteur conservent le routage des espaces et propagent l’autorisation de sortie de `/tools`.

Les captures historiques du premier build conservent les états Projets ouvert et menu ouvert à 1920 × 1032 : [Projets ouvert](post-build/project-panel-open-1920x1032.png) et [menu ouvert](post-build/workspace-menu-open-1920x1032.png). La capture de Projets replié liée à ce premier build montre le comportement ensuite rejeté et n’est plus une preuve du résultat actuel. La preuve post-build corrigée est [Projets masqué, sans sélecteur Espace — 1280 × 820](post-build/project-panel-hidden-no-selector-1280x820.png), réalisée avec le bundle `311ae89c46e89fc0599abefed6eb10abcc8fa117058b112bcdadbecab4d7f19e` (SHA-256 exécutable `12b4ddbfee25a0a1c373f65f8007b6f9cb74a46c8eaba1a018d09e865cb016d3`).

La capture corrigée provient d’un profil temporaire isolé et montre un contexte de projet diagnostique; elle prouve uniquement l’état visuel demandé : le panneau Projets est caché et Espace est absent de la rangée supérieure. Elle ne qualifie pas le projet affiché ni les pixels enfants WebView2/CEF. Les captures historiques d’état ouvert montrent le placement dans Projets, le menu et la liste; elles ne remplacent pas cette preuve post-build pour l’état masqué.

### Pourquoi ce placement

Une ligne séparée exprime que **Espace** change la destination du logiciel, alors que **PROJETS**, la recherche et les cartes servent à choisir un projet. L’insérer à côté de **PROJETS / 12 projets** ferait cohabiter deux tâches indépendantes dans un rang conçu comme titre et compteur. L’insérer sous la recherche le rapprocherait du filtre et du projet actif, ce qui donnerait à la navigation globale l’apparence d’une commande locale de la liste.

## Maquette de proposition initiale

![Proposition : Espace au-dessus du panneau Projets](mockup/workspace-selector-in-project-panel-1920x1032.png)

`mockup/workspace-selector-in-project-panel-1920x1032.png` est une composition déterministe de la capture Desktop avant code. Elle conserve les pixels et libellés existants, enlève le sélecteur de la rangée supérieure, déplace les onglets vers la gauche, ajoute le même sélecteur au-dessus de **PROJETS** et décale le contenu du panneau d’une rangée. `render-mockup.ps1` reproduit cette composition. Le rendu compilé est vérifié par les captures post-build plus haut.

La composition `mockup/workspace-selector-fallback-panel-hidden-1920x1032.png` est conservée comme historique de la première hypothèse de repli. Cette règle a été rejetée après la clarification utilisateur du 29 octobre; le fichier n’est pas une maquette actuelle.

**Revue de conception :** le rang dédié distingue la destination globale du titre, de la recherche et de la liste des projets. Il ajoute environ 36 points de hauteur au panneau; la liste garde son défilement. La clarification utilisateur impose que le sélecteur soit caché avec le panneau, donc il faut rouvrir Projets pour changer d’espace. Aucun résultat d’usage ou d’accessibilité native n’est revendiqué. L’ordre de tabulation et le focus clavier n’ont pas été testés. Le menu peut recouvrir les commandes du panneau sous son ancrage; sa largeur de 210 points reste dans le panneau. Les hauteurs sous 820 points et les autres DPI Windows restent à qualifier.

## Critères retenus

- Le sélecteur garde le libellé courant, les choix et leur routage; le sélecteur de projet ne change pas.
- Projets ouvert : une seule instance dans le panneau, avant **PROJETS**; les onglets commencent à gauche et gardent leur défilement existant.
- Projets masqué ou replié par le mode compact : aucune instance Espace dans l’interface Windows.
- **Navigateur** et **Outils web** n’ajoutent pas d’instance Espace hors du panneau Projets.
- Le garde de départ de `/tools`, le focus clavier et l’état du menu restent raccordés aux contrôles existants.
- Revue post-build du premier build à 1920 × 1032 : placement dans Projets ouvert, libellés, menu et absence de doublon confirmés; les captures d’état masqué de ce build illustrent la règle de repli désormais rejetée.
- La capture corrigée à 1280 × 820 est la preuve de l’état Projets masqué. Elle ne qualifie pas la navigation Outils web.

## Suivi d’implémentation

**Terminé :** code, build, capture de Projets masqué et revue statique du sélecteur sont consignés ci-dessus. La capture isolée montre un contexte diagnostique, pas un projet réel. L’ordre de tabulation, l’accessibilité clavier et les autres DPI Windows restent à qualifier.

## Chargement dans la fenêtre utilisateur — 29 octobre

Le bundle Desktop corrigé `311ae89c46e89fc0599abefed6eb10abcc8fa117058b112bcdadbecab4d7f19e` est publié (SHA-256 exécutable `12b4ddbfee25a0a1c373f65f8007b6f9cb74a46c8eaba1a018d09e865cb016d3`) et le raccourci **Track Content Desktop** du menu Démarrer a été activé pour ce bundle. Il supprime le repli du sélecteur dans les barres Windows.

La fenêtre utilisateur ouverte tourne encore avec le bundle précédent `02435c4362757650b62649c5d98cc263b4f59c710859133b6e369fabd0784fec`. La fermeture normale a été refusée parce que le contrôle de sauvegarde de `/tools?tool=reuse` n’a pas répondu; Desktop indique que le document reste ouvert et qu’une récupération est disponible. La fenêtre utilisateur n’a pas été forcée à fermer. Après enregistrement/fermeture normale et relance depuis le raccourci, la nouvelle règle sera chargée. L’onglet **Studio de montage** reste un onglet distinct du sélecteur Espace.
