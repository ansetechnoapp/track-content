# Gestion centrale des scripts — 29 septembre 2026

## Contexte

L’utilisateur a demandé de rendre la gestion des scripts plus centralisée et plus rapide, avec un dossier dédié, des raccourcis d’exécution et de meilleures automatisations. L’état précédent séparait les commandes `package.json`, le registre agent, les exemples vidéo et la gestion des runs.

## Symptôme observé

- Il fallait connaître `agent:scripts` et les noms des identifiants pour trouver les tâches agents; la liste ne montrait pas les autres commandes `pnpm`.
- Les champs optionnels de certaines tâches étaient transmis avec leur option CLI suivie d’une valeur vide.
- Les entrées de script étaient traitées comme du texte et les fautes de nom de champ pouvaient être ignorées.
- Les workflows pouvaient lister des paramètres d’étape sans contrat de transfert explicite; un template pouvait être lancé par la CLI malgré son rôle de plan dans l’interface.

## Cause confirmée

La logique existante utilisait un registre d’exécution sûr, mais ne fournissait ni point d’entrée documentaire unique, ni raccourcis partagés, ni commande de recherche de tout le dépôt. Le validateur vérifiait uniquement les champs obligatoires et leur longueur; le résolveur de commande ne savait pas omettre une option facultative.

## Résolution

- Création de `scripts/` avec le guide central, `quick-actions.json` et `doctor.mjs`; le registre autorisé et les implémentations métier restent à leur emplacement existant.
- Ajout de raccourcis `pnpm run scripts:*` pour l’inventaire, la recherche, les préflights, l’audit de projet et la régénération d’index.
- Ajout du workflow lecture seule `project.full-preflight` (audit Studio / CapCut puis préflight vidéo) et du script agent `scripts.catalog-check`.
- Ajout d’entrées numériques bornées, de validation des champs inconnus et de l’omission correcte des options facultatives.
- Ajout du transfert explicite d’entrées parent/enfant aux workflows; les templates restent consultatifs et sont refusés en exécution réelle.
- Mise à jour des points d’entrée `README.md`, `docs/INDEX.md` et du guide `tools/video-production/README.md`.

## Prévention

- Mettre les alias rapides dans `scripts/quick-actions.json` et laisser la commande complète dans le registre; ne pas dupliquer les arguments dans plusieurs catalogues.
- Pour chaque entrée numérique, définir ses limites et son caractère entier lorsque nécessaire.
- Pour chaque transfert dans un workflow, déclarer `inputs` sur l’étape et vérifier que les champs existent chez le parent et l’enfant.
- Garder les templates en mode plan; ajouter une tâche exécutable distincte pour une opération qui rend ou écrit.
- Documenter les nouvelles étapes vidéo dans `tools/video-production/README.md` et garder les valeurs spécifiques aux projets dans leurs dossiers.

## Validation

- `node --check` réussi sur le registre, le runner, le gestionnaire et le diagnostic.
- `package.json` et `scripts/quick-actions.json` se lisent comme JSON valides.
- `pnpm run scripts:doctor` confirme 23 scripts agent, 4 raccourcis et 45 commandes `pnpm`; aucune référence, option ou étape incohérente.
- `pnpm run scripts:find -- capcut` affiche les scripts agents et les commandes `pnpm` correspondants; le séparateur `--` transmis par pnpm est accepté.
- Les plans en lecture seule résolvent le workflow complet, omettent `--voice/--speed/--pause` vides pour Kokoro et omettent `--scene` facultatif pour le rendu overlay.
- Audit complémentaire : les 3 tests de `tests/agent-script-manager-contract.test.mjs`, `pnpm run typecheck` et ESLint ciblé sur les fichiers modifiés réussissent.
- Aucun rendu ni script métier vidéo/CapCut n’a été lancé; la suite complète de tests et le build n’ont pas été exécutés.

## Limites / risques

- Les commandes directes de `package.json` et les tâches du registre gardent des responsabilités distinctes; `scripts:commands` et `scripts:find` les rendent visibles ensemble sans les convertir toutes automatiquement en commandes agent.
- Les journaux restent persistants sous `work/agent-script-runs/`; ce changement n’ajoute pas de purge automatique.
