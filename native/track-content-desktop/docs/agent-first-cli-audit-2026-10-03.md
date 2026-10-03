# Audit de la base agent-first

Date : 2026-10-03
Périmètre : protocole CLI natif, découverte des capacités, économie de contexte et exécution multi-agent. Audit statique de la source et des contrats; aucun build, test, rendu ou appel de commande métier n’a été lancé.

## Verdict

La direction est bonne pour des agents qui travaillent sur le même poste Windows : une CLI fermée, JSON versionné, indépendante du fournisseur de modèle, avec sélection explicite du projet et un ordonnanceur de tâches réclamables. Cette base est plus simple à partager entre agents que des intégrations métier séparées par fournisseur.

Elle ne permet pas encore d’affirmer que chaque agent cité peut accéder au logiciel depuis n’importe quel environnement ou exécuter toutes ses fonctions. Il faut séparer trois garanties : **protocole compatible**, **accès local disponible** et **capacité métier effectivement portée et vérifiée**.

## Ce que la base fait déjà bien

- `agent context` fournit version de protocole, projets, liaisons CapCut exactes, statuts des modules et chemins de découverte. Il ne reprend jamais implicitement la sélection de la GUI (`src/agent_cli.rs`, `print_agent_context`; `schemas/agent-context.v1.schema.json`).
- Les commandes sont énumérées dans le parseur natif; les actions projet demandent un `project_id` explicite. Les sorties réussies sont JSON sur stdout, les erreurs JSON v1 sur stderr avec code de sortie 2 (`src/agent_cli.rs`, `dispatch`; `src/main.rs`, `report_agent_cli_error`).
- Les tâches d’un plan ont un schéma de résultat contextualisé. Une réservation par `agent_id` dure 15 minutes, peut être renouvelée ou libérée, et la soumission revérifie le projet, la tâche et son contrat (`src/agent_cli.rs`, `next_task` et `submit_task`; `docs/agent-first-cli.md`).
- Les résumés, pages d’historique et blocs de texte d’artefact bornés donnent de vrais moyens de limiter le contexte. Une soumission de résultat est plafonnée à 2 Mio (`src/agent_cli.rs`; `schemas/agent-*.v1.schema.json`).
- Les actions de rendu et les écritures protégées restent liées à un reçu Desktop. La CLI générique des scripts n’exécute que des tâches déclarées en lecture seule (`AGENT-SCRIPTS.md`, § Commandes; `src/agent_cli.rs`, aide CLI).

## Limites à présenter honnêtement

### Accès des différents agents

La CLI est utilisable par tout agent qui peut lancer un exécutable local et manipuler du JSON. Cela décrit une compatibilité de protocole, pas une validation de Codex, Claude Code, Aider, Cline, Roo Code, OpenHands, SWE-agent, Goose, Cursor Agent ou Gemini CLI un par un. Il faut que l’agent voie le binaire installé, les fichiers du projet et la base du même profil Windows. WSL, un conteneur ou un hôte distant ne partagent pas nécessairement ces accès. La surface native consultée expose la CLI locale; aucun pont MCP/RPC distant n’y est décrit.

### Capacité à « tout faire »

La matrice déclare la parité complète à **0/18 modules** (`docs/tool-parity.md`, état du 3 octobre). Le catalogue répertorie des modules, leurs scripts allowlistés et, pour 11 familles, des commandes natives dédiées (`src/tool_catalog.rs`, `available_script_ids` et `available_native_commands`). Ces listes décrivent des capacités recensées; elles ne prouvent pas un parcours complet. Les écritures et rendus protégés nécessitent toujours une approbation Desktop. Aujourd’hui, les agents peuvent découvrir, préparer et vérifier un périmètre plus large que celui qu’ils peuvent exécuter sans intervention.

Une petite incohérence d’ergonomie se trouve dans le bootstrap : `agent context` publie `native_command_count`, calculé uniquement depuis `available_native_commands` (`src/agent_cli.rs`, `print_agent_context`). Il ne résume pas les scripts allowlistés. Un agent ne doit donc pas interpréter zéro commande native comme zéro action possible; il doit consulter `tool <module-id>`. Si ce résumé évolue, le schéma v1 refuse les propriétés inconnues (`agent-context.v1.schema.json`, `additionalProperties: false`); ajouter un champ doit suivre une stratégie de compatibilité explicite, par exemple une v2.

### Économie de tokens

`--compact` sélectionne `serde_json::to_string` au lieu de `to_string_pretty` (`src/agent_cli.rs`, `print_json`). Il retire l’indentation JSON : cela réduit les octets transportés, mais ne résume pas les valeurs et ne garantit pas un gain notable en tokens. Les gains les plus utiles viennent du filtrage du besoin : bootstrap compact, `tool <module-id>` ciblé, `show --summary`, pages de 100 éléments au plus, et lecture d’artefacts par blocs de 8192 octets. Le logiciel n’estime ni ne plafonne actuellement les tokens d’un fournisseur.

## Suite recommandée

1. Garder la CLI locale comme contrat canonique pour le prototype Windows. Traiter les agents distants comme un besoin d’adaptateur séparé, à concevoir avec les mêmes allowlists, identifiants de projet et reçus d’approbation.
2. Pour chaque action, exposer un statut machine clair, la surface disponible (CLI, script préparatoire, GUI), ses préconditions, ses effets, son niveau d’approbation et le niveau de preuve. Distinguer « catalogué », « exécuté sur fixture », « vérifié dans un paquet » et « parcours complet vérifié ».
3. Améliorer le résumé de capacité sans charger tous les détails : compter aussi les scripts disponibles, ou retourner des références de capacité légères. Versionner explicitement le schéma avant d’ajouter des champs incompatibles.
4. Définir une vérification par agent client, exécutée seulement quand ce sera demandé : même compte/profil, découverte du binaire, appel compact, parsing JSON stdout/stderr, conservation des IDs et refus correct d’une action non disponible.
5. Pour les gains de contexte, mesurer d’abord les tailles des réponses représentatives. Ne publier des chiffres de tokens qu’avec un tokenizer et un modèle identifiés; ne pas déduire ces chiffres du seul `--compact`.

## Sources inspectées

- `src/agent_cli.rs` : parseur fermé, bootstrap, fiches module, pagination, résumé de run, réservation et soumission.
- `src/tool_catalog.rs` : modules, identifiants de scripts, commandes natives et statuts d’exécution.
- `schemas/agent-context.v1.schema.json` et autres schémas agent v1 : champs et fermetures du contrat.
- `docs/agent-first-cli.md`, `AGENT-SCRIPTS.md` et `docs/tool-parity.md` : parcours, approbations, limites et preuves déclarées.
