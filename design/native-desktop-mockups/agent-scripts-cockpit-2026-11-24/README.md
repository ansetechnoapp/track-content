# Scripts agents — cockpit dédié — 24 novembre 2026

## Demande et portée

Promouvoir **Scripts agents** comme destination globale, isoler son état des workflows du Studio, réunir catalogue et suivi des runs dans un espace complet, puis supprimer le panneau **Output** partagé. La portée inclut les appels du pont Node, l’approbation des écritures, les détails de runs et les liens OpenToonz/Vectorize.

## Comparaison au code et à la capture

La capture pré-code vient d’une fenêtre Desktop ouverte sur le build diagnostique du worktree, à 1920 × 1028 points. Le dock **Scripts agents** existant occupe les 330 points de droite : stepper sur quatre étapes, recherche, filtre Famille, catalogue et détail sélectionné sont empilés dans un formulaire. Le catalogue affiché comporte 101 actions activées; **Vérifier Node.js** est sélectionné. Aucun script n’a été lancé. La nouvelle page réutilise ces actions métier, mais gagne une navigation globale, un historique multi-projets, un état indépendant et un espace adapté aux contrôles du scheduler et d’approbation.

La capture historique isolée est [le dock Output avant retrait](implementation-captures-pre-implementation/baseline-shared-output-panel-1920x1028.png). La capture complète conservée dans le profil temporaire mesure 1920 × 1028 et porte le SHA-256 `cb1eebb84daba4b9908bf3915e713638e1f6dfc95eb5b66ba9123f7c50535b1f`. La fenêtre utilisait le profil de diagnostic temporaire `work/agent-scripts-cockpit-2026-11-24/TrackContent/Desktop`; aucune donnée du projet utilisateur n’a servi à cette preuve.

Le code actuel confirme que `ScriptUiState` est partagé entre les surfaces Edge TTS, Gemini, CapCut, Audacity, Motion et Vectorize. `script_ui.rs::work_panel_scripts_contents` possède les contrôles du dock historique; `ScriptBridge` est déjà démarré au niveau application et `poll_script_bridge` traite les réponses asynchrones. Le nouveau cockpit garde le pont et la logique de runs, mais son état et ses identifiants de requête sont séparés (`AgentScriptsWorkspaceState`, `hub.*`).

## Maquettes pré-code

Les rendus déterministes correspondent aux viewports natifs 1920 × 1028 et 1280 × 820. Ils sont des propositions, pas des preuves de comportement interactif.

| État | Maquette |
| --- | --- |
| Thème sombre, portée multi-projets, tâche d’écriture et approbation non cochée | [cockpit-large-dark-approval.png](cockpit-large-dark-approval.png) |
| Thème clair, catalogue d’une action de lecture | [cockpit-large-light-catalogue.png](cockpit-large-light-catalogue.png) |
| Vue compacte, champs et décision visibles sans défilement | [cockpit-compact-dark-approval.png](cockpit-compact-dark-approval.png) |
| Console d’un run dry-run synthétique | [cockpit-large-dark-console-dry-run.png](cockpit-large-dark-console-dry-run.png) |

Le renderer déterministe est [render-mockups.mjs](render-mockups.mjs); les comptes observés et la provenance des vues sont dans [mockup-metadata.json](mockup-metadata.json). Le projet `gui-fixture`, son manifeste, le run de console et ses journaux sont des exemples synthétiques. Aucun chemin n’est créé et aucun script n’est exécuté.

## Décisions de présentation

- **Position :** **Scripts agents** suit **Accueil agents** dans le bloc global supérieur. Son icône de nœuds reliés est distincte de `Icon::Terminal`, réservé à **Code & Artefacts**.
- **Thème :** la page utilise la palette globale Clair / Sombre / Automatique, jamais les couleurs locales du Studio.
- **Vue large :** cartes du catalogue à gauche, inspecteur et plan à droite; métriques, états des runtimes, portée, historique et jauge du scheduler restent visibles.
- **Vue compacte :** le seuil est calculé sur la largeur disponible par `ui.available_width()`, après la Sidebar et le shell. Sous 1100 points disponibles, Catalogue, Actifs, Inspecteur & lancement, Console Live et Historique deviennent des onglets plein panneau. Le plan d’approbation tient dans le viewport 1280 × 820.
- **Sécurité :** les actions de lecture et le dry-run restent disponibles selon leur contrat. Une exécution réelle d’écriture ou de rendu exige encore la confirmation humaine ponctuelle; le bouton est désactivé jusqu’à la décision explicite et au jeton d’approbation valide.
- **État :** catalogue, filtres, sélection, paramètres, onglet courant, défilement et détail de run appartiennent à `AgentScriptsWorkspaceState`. Les réponses `hub.*` ne modifient ni `self.scripts` ni les formulaires de Studio.
- **Runs :** le cockpit peut afficher les runs du projet actif, du bureau Desktop ou de tous les projets; le tri récent et le suivi des runs réutilisent les modèles et journaux existants. `scheduler.status` montre la RAM disponible, le budget CPU et les verrous actifs du scheduler partagé.

## Spécification d’implémentation

Le contrat détaillé, l’inventaire de routes, les états et les cas de revue sont décrits dans [implementation-spec.md](implementation-spec.md). L’implémentation Rust et Node a suivi ces maquettes et cette spécification.

## Captures diagnostiques après audit

Après correction du chargement de l’historique et du suivi des runs actifs, les sept vues ci-dessous ont été recapturées avec le même binaire `gui-diagnostics` (`a099d153b702dcffb29d31236d36344bef80fff0c1a134f12700cff47a13b20f`) et des profils temporaires isolés. Les sept manifestes portent `fixtureRevisionUnchanged: true`, `agentPlansOrHumanDecisionsCreated: false` et `visualInspectionComplete: true`.

| Vue inspectée | Taille | Capture |
| --- | ---: | --- |
| Cockpit sombre, plan d’écriture | 1920 × 1028 | [vue large sombre](implementation-captures-post-build/verified-audit-fix-4-dark-wide/agent-scripts.png) |
| Cockpit clair | 1920 × 1028 | [vue large claire](implementation-captures-post-build/verified-audit-fix-4-light-wide/agent-scripts-light.png) |
| Plan d’approbation compact; décision visible, non cochée | 1280 × 820 | [approbation compacte](implementation-captures-post-build/verified-audit-fix-4-compact-approval/agent-scripts-compact.png) |
| Console du run simulé (`commandsExecuted: 0`) | 1920 × 1028 | [console dry-run](implementation-captures-post-build/verified-audit-fix-4-console-dry-run/agent-scripts-console-dry-run.png) |
| Historique du bureau Desktop, deux statuts | 1280 × 820 | [historique](implementation-captures-post-build/verified-audit-fix-4-history/agent-scripts-history.png) |
| Précontrôle OpenToonz transféré | 1920 × 1028 | [route OpenToonz](implementation-captures-post-build/verified-audit-fix-4-opentoonz/agent-scripts-opentoonz.png) |
| Précontrôle Vectorize transféré | 1920 × 1028 | [route Vectorize](implementation-captures-post-build/verified-audit-fix-4-vectorize/agent-scripts-vectorize.png) |

Les captures emploient la fixture GUI volontairement réduite à cinq actions synthétiques. Le registre Node contient 108 entrées, dont 101 activées; les captures ne prétendent donc pas vérifier visuellement le catalogue complet. Elles démontrent le rendu, les routes et les états synthétiques; elles ne cliquent aucun contrôle. `actionParityTested`, `humanApprovalTested` et `releasePackageTested` restent à `false`. Le bouton d’exécution réelle demeure désactivé tant que la confirmation affichée n’est pas cochée.

## Résultat de l’audit

Le filtrage historique utilisait `runs_all` pour chaque portée, puis limitait les résultats globaux aux 500 plus récents avant filtrage côté UI. Un projet ancien pouvait donc apparaître incomplet. La correction utilise `runs` avec un `project_id` pour **Projet actif** et **Bureau**, et conserve `runs_all` plafonné à 500 pour **Tous les projets**. Un second défaut laissait le suivi des runs actifs de l’ancienne portée en mémoire; une réponse de statut en retard pouvait les réinjecter. Le changement de contexte vide maintenant cette liste, et le suivi n’accepte que les runs correspondant à la portée courante. Les réponses d’historique obsolètes restent rejetées par la génération et le contexte.

Les risques signalés auparavant concernant la réinitialisation de `history_requested` et les réponses d’historique de projets précédents n’étaient pas des défauts : `ensure_agent_scripts_data()` et les gardes de génération/contexte les traitaient déjà. Le cas distinct des runs actifs a, lui, été reproduit, corrigé et couvert par un test Rust ciblé. La suite Node ciblée vérifie aussi que `hub.runs` ne renvoie que le projet demandé.

## État

Maquettes et spécification préparées et inspectées avant tout changement Rust. L’intégration native utilise `Screen::AgentScripts`, un état isolé et le canal `hub.*`; la convergence retire l’ancien panneau Output. L’audit a corrigé le périmètre de l’historique et l’isolation des runs actifs. Le build diagnostique et les sept captures du binaire `a099d153b702dcffb29d31236d36344bef80fff0c1a134f12700cff47a13b20f` ont réussi et ont été inspectés. Les limites des fixtures et les contrôles non exercés sont indiqués ci-dessus.
