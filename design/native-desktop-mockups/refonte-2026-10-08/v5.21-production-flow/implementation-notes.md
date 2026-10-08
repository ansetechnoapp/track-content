# Notes d’implémentation — Nouvelle production v5.21

## Propriétaires actuels

- `production_ui.rs::production_screen` : choix du profil, brief, source et commande de construction.
- `run_state.rs::create_plan` : validation et enregistrement du plan; `start_checks` : contrôles locaux; `decide_review` : approbation/refus d’une étape humaine; `open_run` : ouverture du plan/exécution.
- `planner.rs::build_plan` : construction déterministe du DAG et vérification des entrées.
- `catalog.rs` et `recipes/data-explainer.json` : profils et définition de « Explication de données » v3.

## Correspondance entre code, build observé et propositions

| État | Code/build actuel | Proposition |
|---|---|---|
| Catalogue | Neuf profils triés par titre; « Explication de données » v3 est le profil initial. | [Catalogue](native/production-profile-catalog.png) transforme le choix en bibliothèque compacte avec une fiche sélectionnée. Les autres profils gardent leurs titres et descriptions du catalogue. |
| Brief avec projet actif | Le contexte doit contenir un `projectId` actif, titre exact, brief non vide et fichier source présent si le profil le demande. La capture actuelle montre un contexte synthétique; rien n’est créé. | [Brief bloqué](native/production-brief-active-blocked.png) organise la préparation par brief, source et contexte, puis désactive le CTA tant qu’une condition manque. Le bouton actuel reste activable et la fonction refuse ensuite; la désactivation est une recommandation d’interface. |
| Plan | Pour cette recette, la fonction génère quatre tâches avec dépendances : inspection source lecture seule → classification → graphiques/cartes → revue humaine CapCut. | [Graphe illustratif](native/production-plan-dependency-map-synthetic.png) donne priorité aux dépendances et aux capacités plutôt qu’à une série de formulaires. Le plan et les IDs affichés sont fictifs; aucun DAG n’a été persisté. |
| Revue humaine | La décision est disponible après progression réelle vers `awaiting_review`; l’approbation doit correspondre au `projectId` actif et le refus exige une note. | [Revue illustrative](native/production-human-review-synthetic.png) montre les responsabilités et les conséquences d’approbation. Aucun résultat d’agent ni accord n’a été enregistré. |
| Sans projet | `build_plan` refuse la création faute de contexte projet. | [Garde dédiée](native/production-projectless-guard.png) explique l’exigence sans remplir l’écran d’un faux formulaire actif. |

## États non représentés comme comportement courant

- Le CTA désactivé à la saisie incomplète est proposé; aujourd’hui, la validation est appliquée au clic.
- Le DAG, le précontrôle positif, le plan enregistré, les tâches, l’artefact, les messages et les états de décision présents dans les maquettes sont des exemples explicitement synthétiques.
- La capture du build courant ne donne pas la preuve des états valides ou des réponses après écriture; la parité d’action reste non testée.
- La surface React `/tools` et ses routes métier ne sont ni redessinées ni modifiées par cette tranche.

## À capturer avant implémentation

Saisie valide et fichier manquant; précontrôle bloquant/non bloquant; sauvegarde et lecture du plan enregistré; contrôles en cours et terminés; dépendance échouée et reprise; arrivée réelle à `awaiting_review`; approbation, refus avec note, projet devenu inactif et exécution après approbation; erreur de persistance. La validation de ces parcours est une étape future, non réalisée par les seules captures de conception.
