# Motion web ↔ Motion natif — audit et convergence — 24 octobre 2026

## Décision de portée

L’objectif donné est de pouvoir supprimer à terme **Motion dans `/tools`** après avoir prouvé que Motion natif est meilleur ou au moins supérieur sur chaque parcours pertinent. La précision de l’utilisateur confirme la convergence des **123 templates existants et des 53 séquences** dans Motion natif.

La cible exacte est le module web `tool=motion`, routé dans `app/tools/page.tsx` et rendu par `studio-tool-workspace.tsx`; l’entrée historique `motion-hyperframes` et le shell `/tools` ne sont pas à supprimer dans ce lot. Source web principale : `app/components/motion-studio.tsx`, `motion-template-workspace.tsx`, `motion-hyperframes-preview.tsx`, `app/domain/motion-template-catalog.ts`, `app/store/motion-slice.ts` et `app/lib/motion-export-canvas.ts`. Source native : `native/track-content-desktop/src/app/motion_ui.rs`, `capcut_motion_templates_ui.rs`, `native/track-content-desktop/src/motion.rs`, `motion_templates.rs` et `src/tool_catalog.rs`. Les runners concernés sont `tools/motion-template-desktop-runner.mjs` et `tools/motion-sequence-desktop-runner.mjs`.

Les deux catalogues sont déjà présents dans le binaire natif. La différence `123 − 53 = 70` ne correspond pas à 70 éléments manquants : 53 décrit des séquences, 123 des templates vidéo (121 classiques et 2 chaînes multi-outils). Le total de 176 est informatif; les unités restent distinctes.

## Résumé de l’audit

Le natif dispose déjà des deux éditeurs, de brouillons par projet, d’outils d’import, de préflights et de sorties approuvées avec reçus. Il n’égale cependant pas encore le web sur l’aperçu Motion HyperFrames en ligne, la fidélité de l’aperçu de séquence, la navigation catalogue intégrée et l’interopérabilité des données. Il possède de meilleurs éléments de provenance et de contrôle des opérations, mais aucune mesure comparable n’établit une supériorité de qualité ou de vitesse.

Le lot met les deux catalogues dans une seule destination Motion avec deux modes visibles et conserve séparément les formats de brouillon existants. Le workspace Templates utilise trois contraintes : contrôles catalogue compacts sous 760 pt, éditeur empilé sous 1040 pt, commandes de slot compactes si l’éditeur est empilé ou si la colonne fait moins de 600 pt. La capture e5 (~790 pt) montre les filtres et imports lisibles, plusieurs boutons média repliés à la ligne suivante, puis le début des réglages pleine largeur; le storyboard est sous le cadre. Les captures 420 pt viennent du bundle antérieur `91d58d`. Un correctif de noms média longs est compilé dans `6f7501ca`, sans nouvelle capture de fenêtre.

## État des catalogues et preuves de parité statique

- **123 templates :** le catalogue Rust natif `resources/motion-template-catalog.v1.json` est généré depuis `app/domain/motion-template-catalog.ts`; les 123 objets comparés sont structurellement identiques, sans ID manquant. Répartition : 121 templates classiques et 2 pipelines.
- **53 séquences :** les 53 entrées du code web (`app/components/motion-studio.tsx`) sont structurellement identiques à `resources/motion-catalog.v1.json`; les noms, familles, durées et descriptions correspondent.
- Cela qualifie les **entrées du catalogue**, pas le parcours complet, les rendus, la parité de comportements ou les médias persistés.
- `tool-parity.md` et des entrées de catalogue montrent un état natif encore partiel. Ils contiennent des modifications en cours; ce lot ne les écrase pas.

## Matrice de comparaison fonctionnelle

| Parcours | Web `/tools` | Motion natif | Écart / preuve requise |
|---|---|---|---|
| Trouver les 123 templates | Cartes, recherche, catégories/collections; templates en premier par défaut. | Recherche, catégorie/collection et sélecteur de template dans un workspace séparé. | Découverte à rassembler; aucune grille de miniatures native confirmée. |
| Découvrir les 53 séquences | Onglet Motion avancé dans l’espace Motion à trois onglets. | Éditeur séquence et recherche, séparés de la page des 123. | Le natif demande un changement d’écran; la première tranche remplace le aller/retour par deux modes persistants à l’écran. |
| Prévisualiser les templates | Aperçu HTML/GSAP seekable par iframe et pilotage lecture/pause/curseur. | Aucun aperçu animé en ligne confirmé; aperçu MP4 540p puis résultat consultable. | Écart bloquant. Porter/réutiliser un moteur autorisé puis prouver que preview et sortie utilisent les mêmes frames. |
| Prévisualiser les séquences | Aperçu DOM propre à la famille, lecture temporisée; transport sans véritable scrubbing. | Aperçu egui, dessin générique, lecture et progression. | L’état Notification · YouTube live montre le titre « ATTENDS » coupé; note native indique que les compositions WebM spécialisées restent à porter. Réaliser une vérification famille par famille. |
| Exporter les séquences | WebM local par Canvas/MediaRecorder; configuration JSON exportable. | Préflight, rendu WebM avec reçu de sortie et journal SQLite. | La provenance native est plus complète; la fidélité web aperçu/export n’est pas garantie non plus. Comparer chaque frame/codec, pas seulement le bouton. |
| Exporter un template | MP4 aperçu 540p/final 1080p; résultat enregistré comme artefact de l’outil. | MP4 aperçu 540p/final 1080p, préflight, opération et artefact natifs. | Natif a le flux d’opérations/provenance; comparer l’image, l’audio, le timing, les erreurs et l’ouverture CapCut sur les mêmes entrées. |
| Médias | Templates : médias de projet gérés par service; séquences : `File`/URLs locales temporaires et non réhydratées. | Références locales avec empreinte/taille et reçus dans les espaces natifs. | Avantage de durabilité natif côté séquences; pas de contrat complet d’import/export des brouillons web. |
| Brouillons et projets | Redux + localStorage par projet; formats template et séquences séparés. | SQLite par projet; formats template et séquences séparés. | Pas de migration bidirectionnelle sans perte. Construire un schéma/version et prouver aller-retour avant de déplacer les utilisateurs. |
| Pipelines | Deux entrées multi-outils présentes; exécution bout en bout à confirmer. | Deux entrées listées, mais l’interface avertit que les moteurs spécialisés doivent être validés séparément. | Aucun des deux n’est qualifié comme orchestration complète; pas de promesse d’exécution avant préflight réel de chaque étape. |
| Annulation, reprise, erreur | Opération et artefact structurés pour Templates; téléchargement direct pour séquences. | Jobs/preflight/receipts Desktop, stockage SQLite et annulation dans le flux natif. | Natif semble plus gouverné; il faut comparer interruption, reprise, nettoyage partiel, logs et résultat sur les deux modes. |
| Performance et rendu | Pas de benchmark comparable fourni. | Pas de benchmark comparable fourni. | Mesurer latence premier aperçu, temps rendu, reprise/cache, CPU, mémoire, artefacts et qualité sur la même machine. |
| Clavier et fenêtre étroite | Interface web responsive; la qualité et les parcours clavier restent à capturer sur le même viewport. | Source native : catalogue compact `<760 pt`, éditeur empilé `<1040 pt`; actions de slot compactes si éditeur empilé ou colonne `<600 pt`. IDs texte explicites; ComboBox et slider n’ont pas de preuve focus. | Capture e5 à ~790 pt : filtres/imports lisibles, certains boutons import passent à la ligne, début des réglages pleine largeur. 420 pt vient du bundle antérieur. Aucun parcours clavier/focus, seuil précis ou plein écran qualifié. |

## Principaux écarts qui empêchent de retirer Motion web

1. **Aperçu animé des 123 :** le web montre et pilote une composition dans l’éditeur; le natif doit rendre un aperçu seekable comparable sans attendre un MP4.
2. **Fidélité scène/encodage :** comparer composition, timing et médias entre aperçu et sortie sur un corpus représentatif; mesurer les images normalisées avec une tolérance déclarée. Le web peut aussi diverger entre aperçu DOM et export Canvas.
3. **Données et médias :** migrer les états web réellement présents avec sauvegarde, stockage stable des médias ou relien explicite, et retour arrière vérifiable.
4. **Catalogue et pipelines :** inventorier les comportements et états conditionnels; conserver métadonnées/recettes des deux pipelines sans exiger une orchestration que le web actuel n’offre pas.
5. **Sorties et CapCut :** comparer MP4/WebM, audio, ratios, qualité, noms, présence des médias et import/lecture CapCut sur des cas identiques.
6. **Qualité de produit :** le reflow source est en place; vérifier les transitions 760/1040/600 pt, un nom média de 180 caractères, le focus/clavier, les états de chargement/erreur/annulation/résultat, et obtenir l’acceptation humaine sur les parcours métiers.
7. **Preuve opérationnelle :** faire tourner un corpus commun sur la machine cible; mesurer aperçu/rendu/CPU/RAM et le nombre de processus Chromium/Headless, inclure interruption/reprise, qualifier la distribution et vérifier qu’aucune dépendance web ne reste derrière un parcours natif.

Le moteur vidéo de référence du projet est PixiJS 8 + WebGL 2 + WebCodecs H.264. Les runners natifs des templates et séquences passent encore par les voies HyperFrames historiques; PixiJS n’est pas implémenté ni qualifié. Cette migration d’architecture est distincte du retrait d’interface, mais la politique interdit de créer de nouvelles compositions HyperFrames. Garder les compositions et sorties historiques jusqu’à comparaison normalisée de la composition, du timing, de l’audio et des codecs. Canvas 2D est aussi une voie historique pour l’export des séquences.

## Gates obligatoires avant le retrait de `/tools?tool=motion`

Le mot « meilleur » doit être établi par tâche et par mesure, pas déduit de la présence d’un module natif. Toutes les portes de remplacement restent nécessaires; la migration Pixi/WebGL est suivie comme exigence d’architecture distincte. La route `/tools` générale, l’entrée historique `motion-hyperframes`, les compositions, moteurs et artefacts partagés ne sont pas supprimés implicitement.

| Gate | Critère d’acceptation | État courant |
|---|---|---|
| Couverture catalogue | Inventaire complet des comportements; exercices représentatifs par famille et état conditionnel, y compris les deux pipelines. Pas besoin d’épuiser toutes les combinaisons de champs. | Parité statique des entrées 53/123; parcours représentatifs non exercés. |
| Aperçu des templates | Aperçu animé seekable pour les 123; comparer composition, timing et médias au rendu sur résolution normalisée et tolérance visuelle déclarée. | Bloquant : le web a un iframe animé seekable; aucun aperçu Motion animé natif équivalent n’est confirmé. |
| Séquences | Pour chaque famille et cas représentatif ratio/variante/média, comparer composition, timing et synchronisation entre aperçu et sortie; déclarer la tolérance visuelle. | Bloquant : aperçu natif egui générique; compositions spécialisées non portées et état **ATTENDS** coupé. |
| Moteur cible (architecture) | Qualifier PixiJS 8/WebGL 2/WebCodecs avant toute nouvelle composition; migrer les compositions historiques selon une comparaison de référence. | Bloquant pour l’architecture cible, distinct du retrait d’interface : les deux runners natifs passent encore par HyperFrames. |
| Médias | Migrer les octets vers un stockage stable ou demander explicitement un relien; contrôler empreintes, accès, reprise et portabilité sur un autre profil. | Références natives avec empreinte; aucune migration web/native ou parcours média complet. Les URL Blob web sont temporaires par conception. |
| Brouillons | Migration versionnée, sauvegardée, idempotente et réversible des états web réellement présents; vérifier champs et médias et garder une archive de retour lisible. | Bloquant : schémas/stockages distincts; l’import JSON de configuration natif ne suffit pas; aucun transfert exécuté. |
| Rendus et CapCut | Mêmes corpus et réglages; vérifier codec, dimensions, durée, alpha, audio, lisibilité et import/lecture CapCut sur copie. | Reçus/artefacts natifs existent dans le code; aucun rendu Motion ou essai CapCut de cette comparaison. |
| Pipelines | Préserver les définitions et métadonnées des deux recettes et comparer le rendu courant; ne pas exiger une orchestration multi-outils que le web ne fournit pas. | Web expose les étapes/recettes avec le builder HyperFrames standard; le natif demande un précontrôle distinct des moteurs. Aucun flux comparable exécuté. |
| Erreurs et reprise | Vérifier quelques pannes représentatives (média absent, préflight refusé, arrêt de rendu, échec d’écriture), nettoyage et reprise. | Contrats et reçus existent; aucun cas comparatif exercé. |
| UX et accessibilité | Aucun contenu coupé; focus conservé au reflow; clavier seul; lecteur d’écran/labels; états chargement/erreur; acceptation humaine. | Partiel : un reflow source est compilé; images limitées, focus/clavier et acceptation non validés. |
| Ressources | Mesurer Motion à froid/chaud sur la même machine : qualité/temps rendu, CPU/RAM et processus rattachés au job; répéter et fermer normalement. Isoler les tâches HyperFrames étrangères au cas testé. | Inconnu pour Motion. Une ouverture Desktop a restauré 6 pages CEF; 8 `chrome-headless-shell.exe` de deux arbres `hyperframes.mjs` préexistants restaient après fermeture. Instantané non isolé, pas une mesure Motion. |
| Livraison et retour arrière | Installation fraîche, ressources locales hors réseau, migration rejouable, bascule réversible et validation humaine avant retrait. | Non qualifié; garder la route et les données web jusqu’à une migration réversible démontrée. |

## Maquettes et captures

- [Spécification d’implémentation de la rangée de modes](implementation-spec.md)
- [Proposition Séquences en dock compact](motion-sequences-docked-proposal.png)
- [Proposition Templates vidéo en dock compact](motion-templates-docked-proposal.png)
- [Proposition Templates vidéo pleine largeur](motion-templates-wide-proposal.png)
- [Repli compact Templates implémenté, captures post-build et limites](templates-compact-reflow/README.md)
- Les trois captures source sont conservées dans `baseline/`; leurs empreintes sont dans `capture-metadata.json`.

Les propositions gardent le shell natif et l’état réel de projet/catalogue, remplacent le retour directionnel par deux modes frères et n’ajoutent aucune capacité fictive. Le dossier `templates-compact-reflow/` suit ensuite le repli du contenu principal Templates; sa troisième planche reste une fixture synthétique. La maquette de séquences conserve volontairement l’aperçu tronqué comme défaut à corriger ensuite; le reflow Templates ne résout pas la fidélité de rendu.

## Implémentation et revue post-build

Le natif affiche **Motion** avec deux options `selectable_value` comptées depuis les catalogues : **Séquences · 53** et **Templates vidéo · 123**. Le workspace existant reste choisi par `motion_template_workspace.active`; basculer ne copie ni ne remplace les brouillons SQLite. La sélection active n’est pas sauvegardée au redémarrage; la page s’ouvre encore par défaut sur Séquences.

Dans `capcut_motion_templates_ui.rs::motion_templates_screen`, les contrôles du catalogue passent au compact sous 760 pt, l’éditeur reste empilé sous 1040 pt, et les actions du slot sont compactes si l’éditeur est empilé ou si la colonne fait moins de 600 pt. Les noms média se replient aussi dans la rangée large; le plafond du modèle reste 180 caractères. Les champs recherche/texte/légende ont des identifiants egui explicites pour garder leur identité entre conteneurs; le slider de variante et les ComboBox n’ont pas de preuve focus après changement de layout. Une vérification intermédiaire a montré les actions coupées vers 780 pt avec l’ancien seuil; le [diagnostic](templates-compact-reflow/diagnostics/pre-fix-breakpoint/README.md) explique le seuil séparé de 1040 pt. Le précontrôle suit le mode média; le manifeste conserve son contrat distinct.

Le bundle courant compilé après le correctif de nom long est `6f7501ca0c3fa7983458b2d417c6d28f5a19344c6b38d4a2db15af1f15679b54`; SHA-256 exécutable `f7a214852b6a048831fc4cc360674da7dfa4b0a8587ba00e4b7aa0c421b09d8b`, avec 47 avertissements Rust. L’image à environ 790 pt est du bundle précédent `e5f35c4d…`, SHA `fb6f067c…`; elle montre les contrôles catalogue en disposition large et le début des réglages pleine largeur, pas le storyboard. Les trois images à 420 pt sont du bundle `91d58d…`, antérieur aux breakpoints 1040/600 et aux IDs explicites. Aucune fenêtre n’a été rouverte après le build `6f7501ca` afin de ne pas multiplier les processus; ces captures qualifient des versions et états précis, non le binaire le plus récent. Métadonnées et empreintes sont dans [la preuve reflow](templates-compact-reflow/README.md).

La capture 420 pt montre l’ancien état de précontrôle fixe vide; la capture 790 pt de `e5f35c4d` n’affiche pas le storyboard. **Images fournies**, fond vidéo, transitions exactes autour des trois seuils, largeur pleine, clavier et focus/redimensionnement restent non qualifiés. L’aperçu de séquence **ATTENDS** reste tronqué. Aucun rendu Motion, import, export CapCut, benchmark, migration de brouillon ni test automatisé n’a été effectué. Les PNG egui n’incluent pas le contenu CEF et ne qualifient pas `/tools`.

## Limites de l’analyse

- L’analyse web est statique, à partir de `app/components/motion-studio.tsx`, `motion-template-workspace.tsx`, `motion-hyperframes-preview.tsx`, des services/états associés et du catalogue TypeScript. Il n’y a pas de capture live web actuelle de `/tools` dans ce livrable.
- Le rendu CEF enfant ne figure pas dans le framebuffer egui; les captures natives servent à lire la surface Rust et la largeur du dock, pas la réussite ou l’échec du navigateur.
- Les captures prouvent uniquement les états sélectionnés décrits plus haut. Elles ne prouvent pas l’import, le rendu, la sortie vidéo ou CapCut.
- Aucun benchmark, rendu Motion ou test automatisé n’a été exécuté pour cet audit. Le détail du seul relevé local de processus se trouve dans les métadonnées du [lot reflow](templates-compact-reflow/capture-metadata.json); il ne s’agit pas d’une comparaison performance isolée.
- Aucune décision de suppression de Motion web n’est prise ici. Le web ne doit être retiré qu’après fermeture documentée de tous les écarts, migration/archivage des brouillons et validation humaine des cas de sortie.
