# Notes d’implémentation — Nouvelle production v5.21

## Propriétaires fonctionnels

- `production_ui.rs::production_screen` et ses vues privées : catalogue, brief, plan, revue humaine et changement d’étape.
- `app_state.rs::ShellUiState::production_stage` : étape courante du parcours.
- `run_state.rs::create_plan` : validation et persistance du plan; `start_checks` : contrôles locaux; `decide_review` : approbation/refus; `open_run` : ouverture d’un plan existant.
- `planner.rs::build_plan` : validation autoritaire des entrées et construction déterministe du DAG.
- `catalog.rs` et `recipes/data-explainer.json` : neuf profils et définition de « Explication de données » v3.

## Correspondance baseline, proposition et implémentation

| État | Baseline avant v5.21 | Proposition et code livré |
|---|---|---|
| Catalogue | Neuf profils triés par titre dans une liste déroulante; le premier profil est « Explication de données » v3. | Bibliothèque à cartes avec fiche de détails; trois colonnes quand l’espace le permet, liste et fiche à largeur moyenne, cartes empilées sur fenêtre étroite. Une sélection réinitialise les entrées, erreurs, avis et plan précédent. |
| Brief et sources | Le titre, les champs du brief et les chemins de ressources sont exposés dans un formulaire linéaire. Le CTA restait activable et la fonction refusait ensuite les entrées invalides. | Écran de préparation en deux panneaux, contexte projet explicite et erreurs requises visibles. Sans projet actif, les étapes postérieures au profil restent désactivées. Les champs requis non vides commandent l’état prêt; le chemin est revérifié par `build_plan` au clic, sans accès disque à chaque frame. |
| Plan | `build_plan` produit quatre tâches dépendantes pour la recette de démonstration. | Étape séparée qui consomme le vrai plan chargé/enregistré. Cartes par tâche, relations de dépendance, état, identifiants, exécuteur, verrous, budgets, durée, résultats et erreurs, avec commandes existantes de rechargement, contrôles et export JSON. Rien d’illustratif n’est présenté comme une donnée persistée. |
| Revue humaine | La décision n’existe qu’après progression réelle à `awaiting_review`; elle revalide le `projectId`, et le refus exige une note. | Écran distinct accessible depuis le plan. Les boutons n’apparaissent que sur la vraie tâche en attente et après achèvement de ses dépendances; la règle métier existante reste en charge de l’action. |
| Sans projet | La création échoue faute de contexte actif. | Le bandeau de contexte signale explicitement l’absence de projet; la navigation vers le brief reste possible mais la garde liste ses exigences et empêche la création. |

## Responsive et capture visuelle

- Le bandeau des quatre étapes conserve une rangée unique.
- À 1600 × 1000, le catalogue tient en trois colonnes plus une fiche; le brief tient en deux colonnes.
- À 980 × 680, le catalogue se déroule en cartes pleine largeur; le brief devient une seule colonne. Le viewport n’affiche que le début de la page et conserve le reste dans le défilement.
- Captures actives avec `projectId` synthétique `gui-fixture` et état projectless, aux deux étapes qui n’écrivent rien. Voir le [manifeste post-implémentation](../observations/build-current/production-current-v521-implementation-manifest.json).
- Thème `Auto`, rendu clair avec le profil temporaire de la capture; il ne s’agit pas d’une validation visuelle du thème sombre Windows montré par l’utilisateur.

## Limites de validation

`cargo check --features gui-diagnostics`, la compilation ciblée du binaire et la vérification visuelle des six captures ont réussi. Aucun test n’a été lancé. La fixture de diagnostic n’a pas changé et aucun plan, run, tâche, opération, média ou décision humaine n’a été créé.

Les captures couvrent le catalogue et le brief, avec et sans projet, plus leur disposition étroite. Elles ne démontrent pas un plan réellement persisté, les états en cours/terminés/échoués, l’arrivée à `awaiting_review`, la décision humaine, la reprise après erreur, ni la parité complète des actions. Ces parcours et le paquet de publication nécessitent une vérification dédiée avant sortie. La route React métier `/tools` n’est pas concernée.
