# HyperFrames — comparaison du code natif et reprise v5.13

## Captures et état de preuve

- Binaire `gui-diagnostics` après ajout d’une route de capture isolée `motion-templates`, SHA-256 `d5c5aa458fe9df936b15a070d3dc3c0a05f45bcdf3c34a9b4d182d695f0ce021`.
- Viewport 1600 × 1000; thème automatique de l’hôte rendu clair. La proposition utilise le thème sombre des captures natives fournies par l’utilisateur.
- [État actif](../observations/build-current/module-motion-templates-current-v513-active.png) : projet et liaison CapCut synthétiques, draft HyperFrames initial créé en mémoire, aucun média, demande, run ou résultat.
- [Sans projet](../observations/build-current/module-motion-templates-current-v513-empty.png) : le code retourne après l’avertissement et le bouton `Choisir un projet…`.
- [Manifeste de capture](../observations/build-current/module-motion-templates-current-v513-manifest.json) : révision 1 inchangée, zéro run/tâche/plan, aucune action de production et `actionParityTested: false`.
- Les propositions montrent des vues et une chaîne de catalogue qui ne sont pas encore implémentées. Elles ne prouvent aucune interaction.

## Sources du comportement

- Écran et actions : [`capcut_motion_templates_ui.rs`](../../../../native/track-content-desktop/src/app/capcut_motion_templates_ui.rs), `motion_templates_screen` (ligne 747 au moment de la capture).
- Valeurs, catalogue et précontrôle : [`motion_templates.rs`](../../../../native/track-content-desktop/src/motion_templates.rs), catalogue embarqué [`motion-template-catalog.v1.json`](../../../../native/track-content-desktop/resources/motion-template-catalog.v1.json).
- État temporaire du brouillon HyperFrames : `app_state.rs::motion_template_workspace`.
- Route de diagnostic isolée ajoutée pour capturer cet écran : [`app_state.rs`](../../../../native/track-content-desktop/src/app/app_state.rs), [`gui_diagnostics.rs`](../../../../native/track-content-desktop/src/gui_diagnostics.rs), [`test-gui-snapshots.mjs`](../../../../native/track-content-desktop/packaging/test-gui-snapshots.mjs). Cette route n’est compilée que dans la feature `gui-diagnostics`.

## Code et capture actuels

| Zone | Fait vérifié |
|---|---|
| Catalogue | 123 entrées locales : 121 templates Motion classiques et 2 chaînes multi-outils. Les catégories comptent aussi les deux pipelines. Recherche par nom, catégorie, usage et tags; sélecteur de catégorie; trois modes de collection. |
| Draft initial | Premier template `Récit chronologique · images manuelles`; durée 30 s; format 9:16; `fixed-cadence` / `Storyboard · 2 images/s`; série d’images; sous-titre activé et vide; accent `#ff426d`; fond `#101828`; automatisation et repère vides; variante 1. |
| Storyboard | 60 emplacements calculés (2 images/s × 30 s). Les rôles commencent par `départ`, `étape 1`, `étape 2`, `étape 3`, `obstacle`, `avancée`, `résultat`, `leçon`, `suite`, puis se répètent. Aucun média, dimension ou ratio n’est présent dans la fixture. |
| Qualité | `Aperçu · 540p` par défaut; le choix `Final · 1080p` invalide demande et précontrôle existants. |
| Automatisation du template | `Storyboard piloté · direct`; déclencheur `Changement de slot`; série prête; 3 actions manuelles estimées. Entrée : images du storyboard. Sorties : Preview, Manifeste, MP4 prêt pour CapCut. Paramètres : Durée, Cadence, Accent. |
| Précontrôle local | 0 image reçue, cible 60, 30 fps. Deux blocages : `Fournissez au moins une image pour le rendu.` et `60 image(s) manquante(s) pour le storyboard de 30 secondes.` Avertissement : `Le sous-titre est activé mais aucun texte n’est renseigné.` La demande v1 est désactivée. |
| Projet absent | `Sélectionnez un projet natif pour créer un storyboard HyperFrames.` et `Choisir un projet…`. Le code n’affiche alors ni réglages ni catalogue. |

La capture active confirme le modèle vide, le catalogue de 123 éléments, la qualité, la fiche d’automatisation, la grille à deux colonnes Réglages/Storyboard et le début des 60 slots. Les contrôles en dessous du viewport sont vérifiés dans le propriétaire Rust, mais ne sont pas prétendus visibles dans cette capture. La capture sans projet confirme la garde et son espace vide; elle ne montre pas une bibliothèque accessible sans contexte.

## Composition proposée

Les quatre onglets sont une proposition d’organisation :

1. **Catalogue** — recherche, catégorie, collection et cartes de modèles. Le choix reste une sélection de template existant; la vue catalogue dédiée rend ses filtres et métadonnées lisibles.
2. **Modèle** — fiche de données du template et automatisation à gauche/centre; inspecteur de brouillon à droite. Tous les réglages existants restent disponibles, avec leurs valeurs actuelles.
3. **Storyboard** — huit premières cartes visibles dans une liste défilante de 60. Chaque carte conserve le rôle, `Choisir image`, déplacement haut/bas, cadrage `cover · remplir` / `contain · tout voir` et légende. `Enregistrer copie…` reste conditionnel à un média importé. `Retirer` et `Ajouter un emplacement image` ne sont pas montrés dans le mode cadence fixe.
4. **Contrôle & résultats** — précontrôle local, deux blocages et un avertissement exacts; demande désactivée. Copier/enregistrer manifeste et recette ainsi que `Historique Motion >` conservent leurs actions existantes. La zone de résultats vide est une proposition de contenu pour cette fixture, pas un panneau actuellement confirmé.

Les commandes d’import existantes restent accessibles depuis Catalogue et Storyboard : `Importer plusieurs images…`, `Vidéo de fond…`, `Audio / narration…`. Les images et fichiers importés sont vérifiés puis copiés dans la bibliothèque Desktop du projet. Les sorties manifest/recette restent distinctes de la création de demande, du précontrôle moteur et de la préparation d’un plan de rendu allowlisté.

La vue [`templates-pipeline-detail.png`](native/templates-pipeline-detail.png) détaille `Explainer vertical modulaire`, ses 14 étapes catalogue et les sorties déclarées. La chaîne n’a été ni lancée ni précontrôlée; chaque moteur spécialisé reste indépendant. Le modèle `Audio → cartes centrées` constitue la seconde chaîne et comporte 6 étapes.

La garde projectless utilise une composition dédiée et n’expose pas l’éditeur. Elle conserve le bouton de retour vers Motion et demande le choix du projet natif. Le projet est requis pour le brouillon et les médias, qui sont isolés par `projectId`.

## Contrôles du build actuel et changements de présentation

Le build courant empile l’en-tête, la recherche et ses filtres, la fiche automatisation, deux formulaires colonnes et le précontrôle dans un seul scroll. La sélection de template se trouve dans un menu déroulant; les 60 slots affichent chacun un état et plusieurs contrôles. Le dock `Infos projet` ajoute une troisième colonne de contexte et répète la description du module.

La nouvelle structure occupe toute la surface métier et remplace cette pile par une navigation d’atelier et des vues dédiées. Elle n’ajoute aucun aperçu vidéo, média, score, historique ni résultat fictif. Le shell natif et les commandes de dock sont conservés. React métier `/tools` reste exclu.

## Parité des contrôles

| Contrôle actuel | Présentation proposée | Contrat à garder |
|---|---|---|
| Recherche, catégories, collection, modèle sélectionné | Catalogue et cartes défilantes | Même filtre combiné; la sélection utilise `Draft::switch_template`. |
| Qualité, titre, durée, format, mode image, fond, sous-titre, accent, fond, automatisation, repère, variante | Inspecteur Modèle | Garder bornes 5–180 s, 9:16/16:9, deux modes image, fond image/vidéo, limites de texte et validation hexadécimale. |
| Import images multiples, vidéo, audio | Commandes du catalogue/storyboard | Même limite par slots vides; vérifier et copier dans Desktop; ne jamais afficher un faux média. |
| Choisir une image, légende, cadrage, déplacer, retirer si fourni | Cartes du storyboard | Retirer n’apparaît qu’en mode `provided-images`; copie externe seulement pour les médias Desktop vérifiés. |
| Précontrôle local et demande v1 | Vue Contrôle & résultats | Demande désactivée si `draft.preflight()` a un blocage. La qualité Aperçu/Final invalide toute demande/préflight antérieurs. |
| Précontrôle moteur, plan de rendu allowlisté, copies et résultats | Bloc Contrôle conditionnel | Ne montrer le bouton de plan qu’après un précontrôle moteur réel; ne jamais confondre export manifeste, recette et rendu. |
| Retour Motion, Historique Motion, actions de module et consultation d’artefacts | Accès de navigation et zone de résultats | Conserver la route History filtrée sur `motion`, les actions du registre et les affordances d’artefacts; les états avec artefacts n’ont pas été capturés ici. |

## Mouvement proposé

- Sélection d’une carte catalogue : accent de bordure/fond en 120 ms ease-out; garder le focus visible et ne pas déplacer la liste.
- Ouverture d’une vue atelier : fondu de contenu en 100–140 ms sans animer le shell, les IDs ou l’état de précontrôle.
- Réordonnancement d’un slot : transition de position de 140–180 ms seulement si l’implémentation egui reste seek-safe et maintient le focus; sinon échange immédiat avec annonce visuelle de la nouvelle position.
- Import, génération de demande et contrôle moteur : pas d’animation décorative; garder les blocages visibles et afficher le résultat réel à son arrivée.

Ces timings sont une proposition. Le panneau et les transitions devront être vérifiés sur egui 0.33.3 avant d’être promis. Aucune option de réduction de mouvement n’est affirmée.

## Limites et suite

Les captures montrent seulement une fixture active vide et le projectless. Aucun choix de template n’a été actionné; aucune image/audio/vidéo n’a été importée; aucun export, requête, préflight moteur, plan, rendu, artefact ou action CapCut n’a été déclenché. Les états avec médias, mode `Images fournies`, fond vidéo, template audio, qualité finale, préflight réussi, erreur, rendu et résultat restent à examiner avant l’implémentation. Aucune page React `/tools` n’a été refaite.
