# Nouvelle production — comparaison de la fixture vide

## Sources vérifiées

- Capture du build actuel : [production-current-v52.png](../observations/build-current/production-current-v52.png), 1600 × 1000, feature `gui-diagnostics`, SHA-256 de l’exécutable `655f8e8b3b69c98ba9acd06d5ddd0448d998897e5e377056b6164dc0c480eadd`. Le manifeste confirme `projectState: empty`, aucune révision de fixture modifiée, aucun plan ni décision humaine créés et aucune parité d’action testée.
- Propriétaire de l’écran : `native/track-content-desktop/src/app/production_ui.rs`, `production_screen`.
- Ordre et valeur par défaut du sélecteur : `native/track-content-desktop/src/catalog.rs` trie le catalogue par titre; `src/app/app_state.rs` initialise `selected_recipe` à `0`.
- Profil visible : `native/track-content-desktop/recipes/data-explainer.json`.
- Gardes au clic : `native/track-content-desktop/src/app/run_state.rs::create_plan` et `src/planner.rs::build_plan`.

## Comparaison code ↔ capture

La capture correspond au profil par défaut `Explication de données`, au champ `Projet` vide, au brief vide et à l’entrée requise `Fichier de données` vide. Elle montre la famille, l’approche, la règle des ressources, la description et les libellés/placeholders du code. Le bouton `Construire et enregistrer le plan` est présent et activé : le code appelle `ui.button`, sans `add_enabled`. L’absence de projet est affichée dans le panneau `Infos projet` à droite. La capture est issue du binaire actuel et non de l’ancienne image diagnostique 1440 × 900.

Le clic sur le bouton sans projet renvoie l’erreur exacte « Sélectionne d’abord un projet actif dans « Projets » pour lier le plan à son projectId. » Un plan valide exige aussi le titre exact du projet actif, un résultat attendu non vide et le fichier source existant. Cette erreur n’est pas montrée dans l’image de proposition, qui décrit l’état avant clic. L’action et les retours restent à capturer sur les états correspondants.

## Revue de la proposition v5 précédente

La [v5 `production-empty.png`](../v5-focus-workspace/native/production-empty.png) ne correspond pas à cette capture : elle sélectionne `Tutoriel logiciel`, utilise l’ordre de manifeste au lieu de l’ordre trié du catalogue, marque à tort l’action désactivée et remplace l’entrée réelle par un panneau « Aucune source ajoutée ». Cette proposition n’est pas une référence d’implémentation.

## Proposition v5.2

![Nouvelle production — profil Explication de données, fixture vide](native/production-data-explainer.png)

L’image utilise le même état de profil vide avec une composition proposée pour la refonte native : sélecteur de profil dans une bibliothèque de choix, résumé du profil au-dessus du brief, champs `Projet` et `Résultat attendu` réunis, entrée obligatoire présentée avec sa description, et action activée. Les neuf options reprennent les titres triés par `catalog.rs`; leur numérotation est seulement un repère visuel. Le contexte « Aucun projet actif » est dans le bandeau. Le panneau `Infos projet` qui apparaît dans la capture actuelle est replié pour rendre l’espace au formulaire; l’icône de panneau latéral le rouvre avec `Infos projet`, `Terminal` et `Navigateur`, tandis que l’icône de contexte contrôle séparément l’inspecteur. Le tiroir Bibliothèque reste accessible depuis son icône.

La palette sombre et la hiérarchie sont des propositions, pas le thème actif de la capture Auto claire. Les éléments regroupés sous « Brief de production » sont une organisation visuelle; ils ne créent pas de nouvelle donnée. Aucun état d’erreur, fichier, projet ou plan n’est simulé. Aucune motion décorative n’est proposée; les changements de profil doivent conserver l’effet déjà implémenté qui efface le plan et l’erreur courants.

## Contrôle des libellés et des gardes

| Élément proposé | Source et comportement |
|---|---|
| Neuf profils, `Explication de données` sélectionné | `load_recipes()` trie les titres; l’index initial est zéro. |
| Famille, approche, règle des ressources, description | Valeurs exactes de `data-explainer.json`, affichées par `production_ui.rs`. |
| `Projet` / `Titre du projet` | `shell.project_title`; le titre doit correspondre exactement au projet actif au moment de créer le plan. |
| `Résultat attendu` / « Décris ce que le public doit apprendre, comprendre ou voir. » | `shell.brief`; un brief non vide est requis. |
| `Sources nécessaires`, `À fournir`, `Fichier de données`, description et chemin | Entrée `data_source` obligatoire; le chemin doit désigner un fichier existant. Aucun bouton de sélection de fichier n’existe dans le contrôle actuel. |
| `Construire et enregistrer le plan` | Activé dans l’interface, mais gardé côté commande par la présence d’un projet actif et validé par le planner. |
| Plan, contrôles locaux, résultats et revue humaine | États conditionnels sous le formulaire après création/rechargement; ils ne sont pas représentés ici et demandent leurs propres captures avant handoff. |

## État de validation

Le contenu de la variante v5.2 a été relu contre le propriétaire de code et la capture actuelle. La proposition reste à auditer pour les états de validation, d’erreur, de plan enregistré et de revue humaine. Ce travail ne modifie pas l’interface React `/tools`; le shell natif « Outils web » reste dans le périmètre global.
