# Index spécialisé · utilisation par les agents

Pour créer une production : `projects preview-create "Titre exact"`, puis `projects create "Titre exact" --confirm` après autorisation utilisateur. Ces commandes utilisent le gestionnaire canonique, son journal et sa projection Desktop automatique. Voir [le guide de création et du profil partagé](../agent-first-cli.md#création-commune-et-profil-partagé--5-octobre-2026).

Ce dossier est le point d’entrée documentaire du parcours agent-first de Track Content Desktop. Il relie les agents locaux — Codex, Claude Code, Aider, Cline, Roo Code, OpenHands, SWE-agent, Goose, Cursor Agent, Gemini CLI et autres — au même contrat CLI/JSON, sans dépendre d’une intégration propre à un fournisseur.

## Démarrer

Pour appeler n’importe quelle action de l’interface, gérer les extensions ou essayer sans risque : [accès complet](acces-complet.md).

Pour travailler avec la fenêtre ouverte, commencer par le [pilotage live et la conversation](live-control.md) : état GUI, entrées natives, écoute durable et CDP général.

1. Lire l’index racine [`AGENTS.md`](../../../../AGENTS.md), puis « Parcours commun des agents » dans [`memory/agents/07-logiciel-de-bureau.md`](../../../../memory/agents/07-logiciel-de-bureau.md).
2. Suivre le [guide CLI agent-first](../agent-first-cli.md) pour trouver le binaire installé et lancer le bootstrap compact.
3. Utiliser `--compact agent context`, choisir explicitement un `project_id`, puis appeler `agent capabilities` pour filtrer les modules avant `tool <module-id>` pour leurs préconditions, actions, sorties et chemins réellement exposés.

## Trouver le contrat adapté

| Besoin de l’agent | Commandes et contrat de référence |
|---|---|
| Découvrir le protocole, les projets et les capacités | `agent context [project-id]`, `agent capabilities [module-id]`, `agent index`, `agent search <query>`, `agent suggest`, `agent history`, `projects list`, `projects show`; schémas [context](../../schemas/agent-context.v1.schema.json), [capacités](../../schemas/agent-capabilities.v1.schema.json), [projets](../../schemas/agent-projects.v1.schema.json), `agent-command-index.v1`, `agent-search-response.v1`, `agent-suggest-response.v1` |
| Observer l'état UI & réglages sans clic | `desktop inspect --depth summary|full`, `settings show`, `settings update`; schéma `desktop-inspect.v1` |
| Plan d'évolution & lots C1–C4 | Dossier [`../agent-control-evolution/`](../agent-control-evolution/MASTER-PLAN.md) (`MASTER-PLAN.md`, `LOT-C1`..`LOT-C4`) |
| Découvrir un schéma JSON exact ou un raccourci clavier | `agent schema list`, `agent schema show <schema-id-or-filename>`, `agent shortcuts`; index embarqué dans [`../../src/agent_cli/schemas.rs`](../../src/agent_cli/schemas.rs) |
| Comprendre les commandes d’un module | `agent capabilities <module-id>` pour l’inventaire court, puis `tool <module-id>` pour `preflight`, `actions`, `outputs`, `native_status`, `available_script_ids` et `available_native_commands` |
| Créer et exécuter un plan | `validate`, `create`, `run-checks`, `next-task`, `submit-task`; schémas [demande](../../schemas/agent-request.v1.schema.json), [tâche suivante](../../schemas/agent-next-task.v1.schema.json) et [soumission](../../schemas/agent-task-submission.v1.schema.json) |
| Répartir le travail entre agents | `next-task <run-id> --claim <agent-id>`, puis `task-claim release` si le travail est abandonné; le bail est documenté dans le [guide CLI](../agent-first-cli.md) |
| Vérifier l’état sans charger les résultats complets | `show <run-id> --summary`, `operations page/show`, `artifacts page`; schémas [résumé de plan](../../schemas/agent-run-summary.v1.schema.json) et [pages d’historique](../../schemas/agent-history-pages.v1.schema.json) |
| Lire ou copier un artefact | `artifacts text` par tranches UTF‑8 ou `artifacts export`; schéma [page de texte](../../schemas/agent-artifact-text.v1.schema.json) |
| Importer les données métier D1 dans Desktop | `import-d1-preview`, puis `import-d1-apply <source.sqlite> <source_fingerprint> --confirm`; procédure et garde d’empreinte dans le [guide CLI](../agent-first-cli.md#import-métier-d1) |
| Traiter une erreur ou une acceptation | JSON structuré sur stderr ou stdout; schémas [erreur CLI](../../schemas/agent-cli-error.v1.schema.json) et [tâche acceptée](../../schemas/agent-task-accepted.v1.schema.json) |
| Vérifier la parité et les validations réelles | [Matrice des 18 modules](../tool-parity.md) et [intégration Sites](../sites-integration.md) |
| Vérifier qu’un écran ou un panneau est pilotable, et connaître les exclusions volontaires | [Matrice de couverture 100 %](coverage-matrix.md) |
| Gérer le catalogue des skills du Studio | `editing-studio skills list/show/render-prompt/edit/delete` et `studio_skills_control`; schémas [édition](../../schemas/skills-edit-request.v1.schema.json) et [prompt](../../schemas/skills-render-prompt.v1.schema.json) |
| Piloter les onglets, sessions et la navigation du navigateur intégré | `desktop command` avec `browser_control`; `page_id` et `session_id` proviennent de `state.browser` |
| Chercher et lire les résultats B-roll dans le navigateur intégré | [`agent-control.mjs broll-search` / `broll-results`](live-control.md#contrôle-général-du-navigateur), [sites, licences et méthode de recherche](../../../../memory/agents/10-recherche-medias-broll.md) |
| Éditer une timeline ou des séquences narratives | `editing-studio timeline edit <request.json>`, `editing-studio timeline sequence <request.json>`; contrat complet dans [le guide CLI](../agent-first-cli.md#construire-une-composition-dans-timeline) |
| Piloter la voix TTS et la parole du Studio | `desktop command` avec `studio_audio_tts`, puis `state.studio.audio_tts` et `composition_speech`; [guide live](live-control.md#contrat-de-commande-et-reprise) et [parcours spécialisé](../agent-first-cli.md#voix-parole-et-révision-spécialisées-dans-le-studio) |
| Piloter les revues Comparaison, Vidéo et Design | `desktop command` avec `studio_review_control`, puis `state.studio.comparison`, `video_review` et `design_review`; [parcours spécialisé](../agent-first-cli.md#voix-parole-et-révision-spécialisées-dans-le-studio) |
| Régler la coque et le panneau de travail | `desktop command` avec `shell_preferences` (apparence, densité, onglets du Navigateur, disposition et override compact) et `work_panel_control` (`close_tab`, `open_dossier`/`select_document` via `active_document`, `open_media`, `open_artifact_preview` vérifié pour vidéo/image/audio/texte, `close_media`), puis `state.shell_preferences` et `state.work_panel`; la galerie du projet s’ouvre par `navigate` avec `project-media` et se vérifie dans `state.work_panel.project_media_gallery`; [contrat live](live-control.md#contrat-de-commande-et-reprise) |
| Lire, classifier ou purger les artefacts de code | `editing-studio script-visuals show`, `editing-studio code-artefacts scan/classify/purge`; [cycle de vie et gardes de purge](../agent-first-cli.md#cycle-de-vie-des-code-artefacts) |
| Comprendre le moteur de composition vidéo officiel | [Décision Canvas 2D + WebCodecs et état de migration](../../../../memory/2026-10-09/canvas-webcodecs-engine-decision.md); le catalogue natif ci-dessous décrit les points d’entrée HyperFrames encore présents dans le binaire |
| Comprendre l’intégration `/tools` et le mode quotidien | [Plan Desktop à deux interfaces](../desktop-hybrid-plan.md) et [rapport de validation](../desktop-hybrid-validation.md) : première tranche de code, contrôles et essais encore requis; aucune nouvelle commande agent n’est ajoutée par la WebView |

## Règles d’usage

Génération d’images : charger le [skill Google Flow](../../../../.agents/skills/google-flow-images/SKILL.md) et son [guide de commandes](../google-flow-images.md). `agent-control.mjs flow-inspect [target_id] --browser-profile Personnel` observe la page intégrée sans générer.

- Utiliser la même CLI JSON depuis le terminal de l’agent; `--compact` réduit les espaces, tandis que les pages et résumés réduisent le contenu transmis.
- `agent context`, `projects list` et `projects show` rafraîchissent automatiquement les identités depuis le registre avant de répondre; `projects sync` déclenche explicitement le même script contrôlé.
- `--compact` ne résume pas les données et ne garantit pas une baisse notable des tokens. Pour limiter réellement le contexte, charger `tool <module-id>` à la demande, choisir `show --summary`, parcourir les pages, puis lire les artefacts par blocs.
- Les noms d’agents listés désignent des clients visés, pas des environnements testés individuellement. La compatibilité locale exige l’accès au binaire, aux fichiers et à la base du même profil Windows; WSL, un conteneur ou un hôte distant n’obtient pas cet accès par le seul protocole CLI.
- Toujours fournir le `project_id` exact. Ne jamais déduire le projet depuis la sélection graphique ou depuis un titre similaire.
- Vérifier `link_status` et `native_business_available` dans l’objet projet. Une identité visible avec données métier natives absentes n’autorise pas à fabriquer une révision ou à cibler CapCut sans précontrôle exact.
- Un module présent dans le catalogue n’est pas nécessairement exécutable. Les agents respectent `execution_status`, `native_status` et les commandes natives réellement listées.
- `agent capabilities` résume les statuts et comptes, et retourne les limites d’accès et d’approbation; il n’effectue pas de précontrôle local. `tool <module-id>` donne les détails du module, puis `scripts plan <request.json>` décide des préconditions et de l’approbation propres à une demande de script.
- Une commande recensée ne prouve pas la parité complète d’un module. Les écritures et rendus protégés qui exigent un reçu restent soumis à l’approbation Desktop; consulter l’état et les preuves dans [l’audit de parité](../tool-parity.md).
- Les commandes métier suivent leur contrat JSON; le [guide live](live-control.md) décrit séparément les entrées GUI et le JavaScript CDP. Les écritures, rendus et imports qui exigent une approbation restent soumis au reçu Desktop.
- Les erreurs CLI ont `code`, `message` et `retryable`; ne pas analyser du texte libre comme un contrat machine.
- Pour les textes d’artefacts, suivre `next_offset_bytes`; le détail du plafond de taille, de la limite par réponse et de l’alignement UTF‑8 figure dans le guide CLI.

## Sources de vérité

| Sujet | Source canonique |
|---|---|
| Parcours, bootstrap, exemples PowerShell et reprises | [`../agent-first-cli.md`](../agent-first-cli.md) |
| Comprendre, composer, animer, écouter et revoir un passage Texte & audio | [`../agent-first-cli.md#atelier-texte--audio`](../agent-first-cli.md#atelier-texte--audio) |
| Piloter TTS/parole et les revues Comparaison, Vidéo et Design | [`../agent-first-cli.md#voix-parole-et-révision-spécialisées-dans-le-studio`](../agent-first-cli.md#voix-parole-et-révision-spécialisées-dans-le-studio); schéma [`desktop-command.v1.schema.json`](../../schemas/desktop-command.v1.schema.json) |
| Lire Visuels du script et gérer les Code Artefacts | [`../agent-first-cli.md#importer-les-recommandations-de-visuels-du-script`](../agent-first-cli.md#importer-les-recommandations-de-visuels-du-script) et [`../agent-first-cli.md#cycle-de-vie-des-code-artefacts`](../agent-first-cli.md#cycle-de-vie-des-code-artefacts) |
| Importer des propositions **Visuels du script** dans le document canonique | [`../agent-first-cli.md#importer-les-recommandations-de-visuels-du-script`](../agent-first-cli.md#importer-les-recommandations-de-visuels-du-script); schéma [`script-visual-agent-import.v1.schema.json`](../../schemas/script-visual-agent-import.v1.schema.json) |
| Commandes, capacités et statuts des modules | [`../../src/tool_catalog.rs`](../../src/tool_catalog.rs), consultable dans l’application par `tools` et `tool <module-id>` |
| Contrats JSON v1 | [`../../schemas/`](../../schemas/) |
| Parité, limites et portes de validation | [`../tool-parity.md`](../tool-parity.md) |
| Architecture hybride et développement dans le dossier unique | [`../desktop-hybrid-plan.md`](../desktop-hybrid-plan.md) |
| Paquet natif et installation | [`../../packaging/README.md`](../../packaging/README.md) |
| Audit de la base agent-first et améliorations recommandées | [`../agent-first-cli-audit-2026-10-03.md`](../agent-first-cli-audit-2026-10-03.md) |

Quand une commande ou un schéma change, mettre à jour sa source, le guide CLI et cet index dans le même lot. Ne pas recopier ici un contrat complet : les schémas et la CLI restent les sources de vérité.
