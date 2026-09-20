# Gestionnaire de scripts pour agents vidéo

## Contexte

Le 20 septembre 2026, `/tools` devait devenir la surface de pilotage des scripts locaux utilisés par les agents de montage vidéo. L’existant possédait déjà un journal d’opérations et un centre de résultats, mais aucune distinction entre tâche précise, workflow, template et utilitaire, ni registre d’exécution terminal dédié.

## Symptôme observé

Un agent pouvait appeler des scripts projet de façon disparate, sans catalogue commun, sans prévisualisation de commande, sans journal persistant par projet et sans reprise explicite après redémarrage du service local.

## Cause confirmée

Les scripts vidéo étaient uniquement des fichiers autonomes (`.mjs`, `.py`, `.ps1`) et les workflows existaient implicitement dans les composants ou les services. Il n’existait pas de contrat sérialisable décrivant le rôle, le risque, les entrées, les sorties et les étapes d’un script.

## Résolution

- `tools/agent-script-registry.mjs` déclare un registre explicite de scripts `task`, `workflow`, `template` et `utility`, avec entrées, sorties, niveau de risque et commande autorisée. Les premières tâches de production sont `video.prepare-workspace` et `video.render-vertical`.
- `tools/agent-script-runner.mjs` lance uniquement les commandes du registre avec arguments séparés, sans shell arbitraire ; les workflows sont séquentiels, mono-run, annulables et persistés dans `work/agent-script-runs/` par propriétaire et `projectId`.
- `app/api/agent-scripts/` expose le catalogue, les runs et l’annulation via le proxy authentifié de l’application ; l’accès direct au serveur local est refusé sans en-têtes internes.
- `app/components/agent-script-manager.tsx` ajoute à `/tools` un catalogue filtrable, un inspecteur de commande, un mode plan, les entrées, les sorties attendues et le journal de run.
- `package.json` ajoute `pnpm run agent:scripts -- list|show|plan|run` pour le même registre depuis le terminal.

## Prévention

Un nouvel agent ne doit pas construire une commande shell à partir d’un texte utilisateur. Il doit ajouter une définition au registre, déclarer ses entrées et sorties, choisir un niveau de risque, puis être appelé par une tâche ou un workflow. Toute écriture CapCut ou tout rendu doit rester identifié comme opération à risque et conserver la validation humaine finale. Un run `queued` ou `running` retrouvé après redémarrage est marqué échoué avec une cause explicite.

## Validation

- `pnpm run agent:scripts -- list` expose 10 scripts du registre.
- `pnpm run agent:scripts -- plan video.preflight` produit un workflow de 5 étapes sans exécuter de commande.
- Exécution réelle de `runtime.node-version` réussie ; le journal contient `v22.23.2`.
- Contrats gestionnaire + cockpit : 9/9 tests réussis.
- ESLint ciblé réussi.
- `pnpm run typecheck` réussi.
- `pnpm run build` réussi avec `/api/agent-scripts` et `/api/agent-scripts/runs/:runId`.

## Limites / risques

Le catalogue est actuellement déclaré dans le code et l’exécution reste locale, séquentielle et limitée à un seul run actif par service. Les scripts existants doivent être ajoutés progressivement au registre, après vérification de leurs droits d’écriture, de leur préflight CapCut et de leur contrat de sortie. Le contrôle visuel et la décision éditoriale finale restent humains.
