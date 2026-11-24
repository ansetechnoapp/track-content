# Spécification — Scripts agents — 24 novembre 2026

## Objectif

Créer une destination native **Scripts agents** qui rassemble catalogue, inspecteur, approbation, console, historique et état des ressources. Supprimer l’ancien panneau partagé `RightPanelTab::Output` et ses quelque 1 050 lignes de rendu dans `script_ui.rs`, tout en gardant isolés les workflows TTS Edge, Gemini, CapCut, Audacity, Motion et Vectorize.

## Preuve de référence

- Build de référence : `cargo build --locked --features gui-diagnostics --manifest-path native/track-content-desktop/Cargo.toml`.
- Binaire ouvert dans un profil temporaire isolé sous `work/agent-scripts-cockpit-2026-11-24/TrackContent/Desktop`; écran initial Studio, puis dock Output.
- Capture entière : 1920 × 1028, SHA-256 `cb1eebb84daba4b9908bf3915e713638e1f6dfc95eb5b66ba9123f7c50535b1f`.
- Dock recadré : [baseline-shared-output-panel-1920x1028.png](implementation-captures-pre-implementation/baseline-shared-output-panel-1920x1028.png).
- Observation : stepper quatre étapes, recherche, filtre Famille, liste et détail sélectionné empilés à droite; 101 actions activées; `runtime.node-version` sélectionné; aucun projet actif. Aucun script lancé.

## Design approuvé pour l’implémentation

Les quatre images du [README](README.md#maquettes-pré-code) sont les références visuelles pré-code. Le shell global, la Sidebar et les onglets de workspace persistent. Le contenu utilise les tokens `ui_theme` de l’application. En vue large (≥ 1100 points de `ui.available_width()`), le cockpit forme deux colonnes : catalogue/filtrage à gauche, inspecteur à droite. En vue compacte, la même largeur disponible détermine l’affichage plein panneau par onglets. Ne jamais décider du mode par la résolution du moniteur.

La vue large garde visibles :

1. Le titre, la portée et les actions **Actualiser** et **Diagnostiquer l’environnement**.
2. Le nombre d’actions activées, workflows/modèles, runs actifs et budget partagé.
3. Les états de Node.js, Python, FFmpeg et outils vidéo, avec une distinction entre non vérifié, disponible et erreur.
4. Le catalogue avec recherche, types, risque, favoris et familles; chaque ligne expose nom, famille, risque et identifiant.
5. L’inspecteur avec résumé, durée/ressources/verrous, champs typés, sorties déclarées, précontrôle et action.
6. La console de logs et les artefacts pour un run sélectionné; l’historique montre le périmètre et l’horodatage.

Dans la vue compacte, les onglets sont **Catalogue**, **Actifs**, **Inspecteur & lancement**, **Console Live** et **Historique**. La saisie des paramètres se fait dans l’onglet Inspecteur; le choix d’une action dans Catalogue ouvre ou conserve l’inspecteur suivant l’état courant et la largeur. Les détails et l’action restent atteignables à 1280 × 820 sans faire défiler le plan de confirmation hors écran.

## Position, route et icône

- Ajouter `Screen::AgentScripts` et l’ouvrir comme un onglet global réutilisable avec `WorkspaceTab::for_screen` / `open_or_focus_tab`.
- Dans `project_selector_ui.rs`, placer **Scripts agents** immédiatement après **Accueil agents** dans la rangée de destinations globales.
- Ajouter `Icon::AgentScripts`, avec un symbole distinct de `Icon::Terminal`; réserver ce dernier à **Code & Artefacts**.
- Retirer le lien Scripts agents en bas de la Sidebar.
- Dans `shell_ui.rs`, ajouter le titre, l’ordre de navigation, l’entrée contextuelle et la reprise profonde nécessaires à la page. Le détail d’un run et les liens provenant d’OpenToonz/Vectorize doivent ouvrir/focaliser la page, sélectionner l’action ou le run visé, et transmettre les paramètres utiles sans exécuter l’action.

## Propriété de l’état et pont IPC

Créer `src/app/agent_scripts/` avec des responsabilités modulaires (état, pont/dispatch, catalogue, inspecteur, console/historique, composition de l’écran). `AgentScriptsWorkspaceState` possède au minimum sa propre copie du catalogue, sélection, filtres, portée, onglet, valeurs de formulaire, précontrôles, demande d’approbation, run sélectionné, défilement et état de rafraîchissement. Ne pas garder le catalogue du hub dans `self.scripts.catalog`.

Le processus `ScriptBridge` peut rester commun. Les appels et réponses de l’écran agent portent le préfixe `hub.*`, avec un identifiant distinct du canal Studio `scripts.*`. Router ces identifiants vers `workspaces.agent_scripts` avant le dispatch historique; une réponse de l’un des canaux ne doit pas modifier l’état ou les attentes de l’autre. Les usages de `ScriptUiState` par TTS Edge, Gemini, CapCut, Audacity, Motion et Vectorize restent inchangés.

Commandes du cockpit :

- Catalogue initial/actualisé, diagnostics de runtimes, précontrôle et démarrage de run selon les contrats Node existants.
- `runs` avec `project_id` pour les vues **Projet actif** et **Bureau**; `runs_all` pour fusionner l’historique multi-projets, ignorer les JSON invalides, vérifier la cohérence du `projectId`, appliquer une limite bornée et trier par `createdAt` récent. Changer le contexte vide l’ancien historique et rend les réponses asynchrones obsolètes inapplicables.
- `scheduler.status` exposant `getResourceSchedulerStatus()` (limites, mémoire disponible et activités/verrous actifs) sans dupliquer un calcul CPU/RAM dans Rust.
- `dry_run: true` uniquement si la valeur reçue est le booléen `true`; aucune coercition de chaîne. Le dry-run valide et journalise le run, mais ne lance pas la commande enfant ni l’action de script. Les effets du journal et du reçu de run sont visibles dans l’historique.

## Approbation d’une exécution réelle

Conserver le flux existant de précontrôle et d’approbation humaine à usage unique. Le bouton d’exécution réelle reste inactif tant que les paramètres ne passent pas le précontrôle et que la personne n’a pas explicitement confirmé. Conserver les vérifications existantes de projet, action, empreinte d’entrées et expiration du jeton. Ne pas annoncer une signature cryptographique si le contrat en place ne signe pas ces données.

Pour chaque exécution, afficher avant confirmation l’action/identifiant, le projet, les entrées, le risque, la commande ou le plan résolu, le temps et ressources estimés, les verrous attendus et les sorties déclarées. Les runs de simulation et écriture dans les images de conception sont exclusivement synthétiques.

## Retrait de `Output` et convergence des parcours

Supprimer `work_panel::Tab::Output` / `RightPanelTab::Output`, les branches de rendu et d’état, l’entrée de menu et les références de layout. Conserver les autres onglets du panneau. L’ancien alias de panneau `output` doit répondre par une erreur explicite indiquant d’utiliser `agent-scripts`; il ne doit pas rouvrir un chemin fantôme.

Retirer dans `script_ui.rs` uniquement l’ancien rendu de catalogue/détail du panneau Output et ses aides devenues orphelines. Garder le pont, les modèles partagés, les messages `scripts.*` et les handlers Studio dont les autres parcours dépendent. Les actions OpenToonz et Vectorize ouvrent la destination et transmettent le contexte; les actions modifiant un projet demandent toujours confirmation. Le détail d’un run depuis Accueil agents, la Sidebar ou un toast ouvre le cockpit sur ce run.

Mettre à jour les contrats et surfaces de diagnostic (`agent-scripts`, variante compacte et éventuellement console), sans créer d’action ou de script réel via une fixture. Les fixtures ne doivent être actives qu’en diagnostic.

## Inventaire de contrôle et comportement attendu

| Contrôle | État/action |
| --- | --- |
| Navigation Sidebar **Scripts agents** | Ouvre ou focalise `Screen::AgentScripts`; deuxième destination globale; annonce l’état sélectionné. |
| Portée | Projet actif, bureau Desktop ou tous les projets; s’applique à l’historique et aux métriques correspondantes. |
| **Actualiser** | Recharge catalogue, runs et scheduler sans bloquer le thread UI; conserve la sélection si l’identifiant existe. |
| **Diagnostiquer l’environnement** | Inspecte les runtimes via le bridge et affiche état, version et erreur sans démarrer un run arbitraire. |
| Recherche/filtres/favoris | Restent locaux au hub; ne réécrivent pas le catalogue Studio. |
| Sélection du catalogue | Met à jour l’inspecteur; ne déclenche pas le script. |
| Champs de paramètres | Générés à partir du schéma; chemins choisis par le picker natif; validation avant précontrôle. |
| Précontrôle | Affiche exigences, empreinte d’entrées, ressources et décision; ne lance pas la commande enfant. |
| Simulation dry-run | Envoie le booléen strict `dry_run: true`; journalise et conserve le run sans lancer l’action. |
| Exécution réelle | Exige précontrôle et approbation explicite à usage unique, puis journalise les sorties. |
| Console Live | Affiche les événements de l’instance/run sélectionné, statut, durée et artefacts; reprise possible avec mêmes paramètres si le contrat le permet. |
| Historique multi-projets | Charge runs locaux persistés, affiche projet et date, supporte reprise/détail selon le modèle existant. |
| Scheduler | Affiche limites, mémoire disponible, threads utilisés/limite et verrous sans bloquer. |
| Liens OpenToonz/Vectorize/run | Ouvrent/focalisent le cockpit avec le contexte attendu; aucun lancement implicite. |

## Vérification et risques ciblés

La revue ciblée a vérifié la séparation des canaux `hub.*` et `scripts.*`, le booléen strict de `dry_run`, l’attribution des runs multi-projets, l’approbation à usage unique des écritures, le seuil fondé sur `ui.available_width()` et l’absence de références `Output` dans `src/`. Les tests du pont couvrent `runs_all`, `scheduler.status`, l’approbation réelle et le dry-run sans commande enfant. Les captures confirment les routes et l’état d’approbation non cochée; elles n’exercent pas les contrôles natifs.

L’audit a trouvé que toutes les portées utilisaient `runs_all`; comme ce chemin limite la réponse globale aux 500 runs les plus récents, le filtre local pouvait écarter l’historique d’un projet plus ancien. **Projet actif** et **Bureau** utilisent maintenant `runs` ciblé par `project_id`; **Tous les projets** conserve `runs_all` et sa limite de 500. Un deuxième défaut laissait les runs actifs de l’ancienne portée en mémoire, et une réponse de statut en vol pouvait les réinjecter. Le changement de contexte vide maintenant la liste active; les réponses de statut ne réintroduisent un run dans le suivi actif que s’il appartient à la portée courante, et les historiques rechargés sont filtrés selon cette portée. Les vérifications de génération et de contexte qui rejettent les anciennes réponses d’historique étaient déjà correctes.

Les captures après correction couvrent thème sombre et clair, la page large et compacte, la console, l’historique et les arrivées par OpenToonz et Vectorize. Les sept manifestes identifient le même binaire diagnostique (`a099d153b702dcffb29d31236d36344bef80fff0c1a134f12700cff47a13b20f`), utilisent des profils isolés, portent `fixtureRevisionUnchanged: true` et ont été inspectés visuellement. La fixture GUI affiche cinq actions synthétiques; le registre contient 108 entrées, dont 101 activées. Le plan de run est représenté par la console synthétique et le plan d’écriture compact non confirmé; aucun bouton n’a été activé.

## État final de l’implémentation — 24 novembre 2026

- Build diagnostique réussi avec `cargo build --locked --features gui-diagnostics --bin track-content-desktop --manifest-path native/track-content-desktop/Cargo.toml`; neuf avertissements `dead_code` subsistent dans des modules partagés préexistants.
- Vérifications du pont : `node --test tests/native-script-bridge.test.mjs tests/native-script-bridge-policy.test.mjs` passe avec 11 tests et 0 échec, notamment l’approbation à usage unique, `runs_all`, `scheduler.status` et le dry-run sans commande enfant.
- Le test multi-projets vérifie que `hub.runs` ne renvoie que le projet demandé tandis que `hub.runs_all` peut agréger plusieurs projets; la régression du plafond global ne peut donc plus masquer les runs dans une portée ciblée.
- Le test Rust ciblé `active_runs_respect_the_selected_history_scope` passe (1/1) pour Projet actif, Bureau et Tous les projets.
- `rustfmt --edition 2024 --check` passe sur les neuf modules `src/app/agent_scripts/*.rs`; `node --check` passe sur le pont, le runner et le harnais de captures; `git diff --check` passe.
- La recherche des variantes `RightPanelTab::Output`, `work_panel::Tab::Output`, `work_panel_scripts_contents` et `open_studio_script_output` ne trouve aucun reste sous `src/`.
- Les captures n’ont pas activé les contrôles : la parité d’action GUI, l’approbation interactive et le paquet Release restent non vérifiés. Les scénarios Studio ne sont pas pilotés par ces captures diagnostiques.
