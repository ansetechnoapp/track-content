# Logiciel de production de bureau

Ce fichier contient uniquement les règles en vigueur. L’ancienne version complète (décisions datées, mesures, interface `egui`) est dans [l’archive du 26 décembre 2026](../2026-12-26/regles-logiciel-de-bureau-historique.md) : elle explique le passé et n’impose rien.

Pour changer une règle, remplacer le texte périmé au lieu d’ajouter une section datée. Les preuves, captures et résultats de tests vont dans `memory/YYYY-MM-DD/` ([05](./05-memoire-et-notes.md)).

## Interface unique UI v2 (WebView2 + Svelte 5) & Doctrine Agent-First

- UI v2 est la seule interface graphique, lancée sans option : `cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop`. La fenêtre Rust (`tao` + `wry`) affiche l’interface Svelte dans WebView2; CEF affiche les pages de l’écran **Navigateur**.
- `egui` a été supprimé le 8 décembre 2026. Ne chercher aucune parité avec lui et ne pas recréer ses écrans.
- **API d’abord :** exposer chaque capacité métier en Rust (`src/agent_cli/`, `src/agent_runtime/`, `src/ui_bridge/`) avant son écran dans `resources/ui-v2/src/`, ou en même temps.
- **Zéro code mort :** après le retrait d’une surface, supprimer aussi ses modules, endpoints et composants orphelins.
- **Frontend synchronisé :** après toute modification de `resources/ui-v2/src/`, lancer `pnpm --dir native/track-content-desktop/resources/ui-v2 check`, puis `pnpm --dir native/track-content-desktop/resources/ui-v2 build`, pour que `resources/ui-v2/dist/` corresponde aux sources.
- Les écrans et les vues du Studio sont déclarés dans `resources/ui-v2/src/lib/catalog.ts`.
- Builds et tests : [02 — vitesse d’exécution](./02-budget-automatisation.md). Découpage du code : [09](./09-modularite.md) et [réforme Rust](../../native/track-content-desktop/docs/rust-quality-reform.md).
- Plans : [architecture agent-first](../../native/track-content-desktop/docs/agent-first-evolution/MASTER-PLAN.md) (clos), [navigateur](../../native/track-content-desktop/docs/browser-ux-evolution/MASTER-PLAN.md). La [référence d’interface](../../native/track-content-desktop/docs/interface-ui-ux-reference.md) pèse 800 Ko : y chercher un mot, ne pas la lire en entier.

## Menus, voiles et messages

- Les menus, sélecteurs et commandes globales passent au-dessus des panneaux. Un voile reste dans son panneau : il ne couvre ni la barre de titre, ni un sélecteur global, ni un panneau voisin.
- Un clic extérieur ferme le voile sans activer le contrôle placé dessous.
- Un voile sur toute l’application est réservé à une décision bloquante : suppression ou écrasement irréversible, perte d’édition, urgence de sécurité, erreur globale. Il explique la situation et propose une sortie sûre.
- Une erreur s’affiche dans le panneau concerné.
- Toute surface flottante qui peut recouvrir le Navigateur est déclarée dans `resources/ui-v2/src/lib/viewportOcclusion.ts`; sinon, la page Chromium la cache.

## Écrans retirés : ne pas réintroduire

Ces écrans ont été retirés du logiciel. Ne les recréer ni comme écran, ni comme formulaire, script ou maquette dédiés.

| Écran retiré | Fonction aujourd’hui | À conserver |
|---|---|---|
| Voix · Nettoyage et narration (10 nov. 2026) | Studio, vue **Audio** | |
| Texte vers voix de `/tools` (12 nov. 2026) | Studio, vue **Audio** | API TTS interne du serveur Speech |
| Quiz vidéo (18 nov. 2026) | Clips natifs du Studio | `src/quiz_video.rs`, lu par le Studio |
| Compilation rapide (18 nov. 2026) | Aucune | |
| Animation des captures CapCut (18 nov. 2026) | Teaser de la vue **Rythme** | Page web `/tools?tool=frame-animation` : la supprimer demande une décision explicite |
| Variations visuelles (18 nov. 2026) | Inspecteur du clip (`ClipVisualVariations`, `TimelineEdit::SetClipVariation`) | Table `visual_variation_watchers` |
| Assembler Vidéo A + Vidéo B (19 nov. 2026) | Assemblage A/B de `src/editing_studio/timeline_edit.rs` | Fonctions partagées de `tools/capcut-comparison-service.mjs` |
| Conversion des légendes CapCut, écran séparé (21 nov. 2026) | Studio, vue **Texte** | Identifiant CLI `reuse` et ses rapports |
| Outils web dans le logiciel (22 nov. 2026) | `/tools` dans le navigateur de l’utilisateur, après `pnpm dev` | Route web, modules et services |
| HyperFrames Studio (21 déc. 2026) | Moteur [NativeUnified](./08-remotion-hyperframes.md) | Réalisations historiques |

- Effacer un historique pour faire disparaître un écran retiré est une erreur : garder les bases, opérations, artefacts et identifiants déjà enregistrés.
- Retirer un module du catalogue touche quatre contrôles qu’un test filtré ne voit pas : `MODULES.len()` et `ids.len()` dans `src/tool_catalog.rs`, `declared.length` dans `tests/tools-cockpit-contract.test.mjs`, la liste de `packaging/test-runtime-package.ps1` et l’aide de `src/agent_cli/mod.rs`. Lancer ensuite toute la suite Rust, sans filtre.

## Studio de montage : règles de données

- **`Composition` est la source temporelle unique** du Studio natif : temps, durée et lecture viennent d’elle. Toutes les vues montrent les mêmes clips et la même tête de lecture.
- **Script** est la transcription de toute la vidéo. Corriger une source garde son identifiant, sa piste, son timecode et sa durée. Ne jamais regrouper automatiquement des clips existants.
- Modifier `narration_text` change le texte associé au clip, pas le fichier audio. Les `TextPassage` servent à la revue et restent distincts du Script.
- Supprimer un passage et ses clips liés est atomique : tout réussit, ou rien ne change.
- La vue **Texte** sert à concevoir l’animation et la présentation des textes à l’écran. Ne pas la recentrer sur les sous-titres ou la voix; vitesse et coupe des silences restent dans les vues de montage.
- Le plafond `MAX_COMPOSITION_TRACKS` est un garde-fou : ne jamais écrire sa valeur dans un message, passer par `track_limit_reached_message()`. Une suppression retire les pistes de gabarit vides, jamais celles de l’utilisateur.

## Navigateur intégré (CEF)

Contrats : [Sites et médias](../../native/track-content-desktop/docs/sites-integration.md), [pilotage live](../../native/track-content-desktop/docs/agent-first/live-control.md).

- CEF démarre à l’entrée dans **Navigateur** ou sur une commande d’agent explicite, jamais avec le logiciel.
- Une page Chromium n’apparaît jamais dans une fenêtre autonome ni dans la barre des tâches, même pendant sa création, sa reprise ou un changement de mode. Vérifier le démarrage, le masquage, le retour et les fenêtres secondaires, pas seulement l’état final.
- Le conteneur `TrackContent.CefNativeViewport` porte les régions de masquage, jamais la fenêtre Chrome. Un menu ouvert ne justifie un masquage que s’il recouvre réellement la page.
- Le placement appartient au thread UI de CEF et passe par `SetWindowPos`. Ne pas appeler `CefWindow::set_bounds` : cette combinaison a produit des pages blanches.
- L’onglet piloté est identifié par le `targetId` de la page sélectionnée dans CEF, jamais par son URL ni par `document.visibilityState`.
- Un helper qui s’arrête de façon inattendue reste bloqué jusqu’à une reprise explicite. Ne jamais supprimer `surface.lock` ni arrêter un processus dont la propriété n’est pas vérifiée.
- Après un changement de `PROTOCOL_VERSION`, reconstruire et vérifier le runtime avec `browser-runtime/build.mjs`, y compris la copie placée dans un bundle.
- Le runtime lit H.264/AAC (`proprietary_codecs=true`, `ffmpeg_branding="Chrome"`). Ne pas ajouter de bouton qui envoie la vidéo vers un autre moteur ou profil.
- Tester les profils persistants avec `profile.last_used` placé sur une session non défaut; le contexte global reste `Default`.
- Un état `visible` ne prouve pas l’affichage : contrôler les pixels dans une vraie capture d’écran.
- Aucune connexion n’est copiée depuis Chrome ou Edge. Pexels et Pixabay passent par leurs API officielles; les images Google Flow suivent la [règle propriétaire](./03-video-capcut-medias.md#génération-dimages--google-flow-obligatoire).

## Processus, services et recettes

- Avant de démarrer un service, attacher celui qui tourne déjà s’il est compatible. Vérifier son identité, sa version et ses chemins de données : un port ouvert ou une réponse HTTP 200 ne suffit pas. Le logiciel n’arrête que ses propres processus, après sauvegarde.
- Ne jamais lancer une seconde copie détachée de `tools/dev-local.mjs`. L’utilisateur démarre la pile web avec `pnpm dev`.
- `project/` est l’autorité des identités : suivre [project/AGENTS.md](../../project/AGENTS.md). Une navigation peut transmettre un identifiant vérifié, jamais créer une liaison ou un import.
- Toute commande destinée aux agents est déclarée dans un registre contrôlé. L’agent intégré reçoit un plan structuré validé par le catalogue, pas un shell libre, et son modèle reste interchangeable sans API payante par défaut.
- Une recette est un manifeste versionné : entrées, dépendances, contrôles, reprise, RAM, CPU et verrous. Sérialiser les écritures sur un même brouillon CapCut.
- Partir de la typologie de [TYPOLOGIE_CONTENU_VIDEO.md](../../project/TYPOLOGIE_CONTENU_VIDEO.md) pour savoir quand une source de l’utilisateur est requise.
- Frontière Rust, Node et Python : [02](./02-budget-automatisation.md). Ne réécrire un moteur média en Rust que si une mesure montre un goulot propre au projet.

## Qualité Rust, SQLite et erreurs secondaires

**Règles générales**

- Copier une base SQLite ouverte avec son [API de sauvegarde](https://www.sqlite.org/backup.html), préparer le fichier hors de la destination, puis le publier. La transaction et la publication du fichier sont deux garanties distinctes.
- Lors d’un retour arrière, garder l’échec primaire et y ajouter chaque échec de restauration ou de nettoyage, avec son chemin et sa cause. Tolérer `NotFound` au nettoyage; `Drop` n’est qu’un filet de sécurité.
- Entre processus, tous les écrivains prennent le même [verrou](https://doc.rust-lang.org/std/fs/struct.File.html#method.try_lock). Distinguer `WouldBlock` d’une erreur d’E/S et garder le fichier de verrou. Ce verrou ne coordonne ni les lecteurs ni les outils externes.
- Tester ces chemins avec des fonctions de fichiers injectées, sans toucher à un profil utilisateur.

**Décisions propres au logiciel**

- Une migration SQLite écrit `migration-<UUID>.db`, le publie avec `hard_link` sans écraser une destination concurrente, puis nettoie. Si seul le nettoyage échoue, le logiciel s’ouvre et signale le résidu.
- Le profil est `%USERPROFILE%\.track-content\TrackContent\Desktop`, ou `TRACK_CONTENT_DESKTOP_DATA_DIR`. Sans base dans le profil, `Database::open()` reprend l’ancienne base `TrackContent/Desktop` de `%LOCALAPPDATA%`, puis `TrackContent/NativePrototype`. Il ne fusionne rien, garde les sources et remonte l’erreur si la source prioritaire est illisible.
- En production, appeler `Database::open()` avant toute ouverture par chemin explicite. `Database::open_at()` sert aux profils explicites et aux tests, pas à migrer.
- `desktop_data::local_root_os()` donne le parent logique du profil, pas forcément `%LOCALAPPDATA%` : une erreur doit nommer la bonne variable.
- Les écritures de dossiers partagent un verrou du profil (`locks/dossiers`), hors de `project/`. Le backend décide, même si l’interface désactive déjà l’action.
- Après une publication confirmée, un nettoyage raté est un avertissement, pas un échec à relancer.
- Garder `Result<_, String>` aux frontières existantes, avec un diagnostic complet. Introduire un type d’erreur lors d’une refonte de frontière.

## Collaboration dans le Studio et navigateur autorisé

- Décision utilisateur du 13 octobre 2026 : déposer les propositions de production directement dans le **Studio de montage vidéo**, dans le projet canonique exact, pour que l’utilisateur puisse les voir, commenter, approuver ou refuser sur place. Demander un contenu ou une correction autorise à préparer les aperçus et à les déposer; l’agent ne délègue pas leur génération, leur import ou leur lancement.
- Tous les agents locaux utilisent le même contrat natif et le même profil. La fenêtre peut rester ouverte pendant un dépôt : les commandes métier créent des versions immuables et des événements durables, puis le Studio recharge son état. Vérifier le reçu, les fichiers enregistrés et le projet affiché avant d’annoncer une remise. Valider la planche et accepter une correction appartient à l’utilisateur; une publication d’agent reste une proposition.
- Décision utilisateur du 4 novembre 2026 : quand `agent-control status` confirme une session vivante, montrer dans le Terminal intégré les commandes de diagnostic dont la sortie intéresse l’utilisateur. Limite relevée dans le code le 26 décembre 2026 : ce Terminal exécute une commande par `cmd /C` et affiche sa sortie à la fin, sans transmettre de touches. Une commande interactive comme `ffplay` n’y fonctionne donc pas; le dire au lieu d’annoncer une exécution intégrée.
- Décision utilisateur du 18 octobre 2026 : chaque scène de la planche de conception présente exactement 12 images distinctes, aux rangs 1 à 12. Les versions d’une même image ne comptent pas. L’approbation et l’animation sont bloquées tant que la règle n’est pas respectée; ne pas créer de doublons ou de vignettes de remplissage.
- Pour un rendu final, publier le fichier dans **Bibliothèque → Rendus**, sélectionner cette version, puis ouvrir **Lecteur vidéo**. Vérifier le nom, la version, le chargement de l’image et le cadrage, car une nouvelle entrée n’est pas toujours sélectionnée automatiquement. Contrat propriétaire : [Terminer dans le Lecteur vidéo du Studio](./03-video-capcut-medias.md#terminer-dans-le-lecteur-vidéo-du-studio).
- Le Studio s’ouvre sur tout projet actif du registre `project/`, même sans anciennes données importées dans SQLite. Employer le `projectId` du registre; ne créer aucune identité de remplacement.
- **Seuls les navigateurs intégrés au logiciel Track Content sont autorisés** pour les agents : CEF et WebView2 hébergés dans sa fenêtre. Chrome et Edge externes, le navigateur de Codex, ceux des plugins et Chrome Headless Shell autonome sont interdits, y compris pour la recherche, l’automatisation de pages et le calcul Canvas. Si aucune surface intégrée ne convient, la corriger ou l’initialiser; aucun repli vers un autre navigateur.
- Le pilotage passe par `browser cdp` et le helper du logiciel, sur un endpoint loopback vérifié. Préférer les API et la CLI aux gestes répétitifs. Une tâche ne ferme que sa page temporaire, jamais le navigateur ou la fenêtre de l’utilisateur.
- Un changement du binaire Rust exige une reconstruction et une relance. Les nouveaux médias, versions et commentaires passent par le canal de dépôt, sans relance.
- Commandes, schémas et exemples : [contrat live](../../native/track-content-desktop/docs/agent-first/live-control.md), [commandes Studio](../../native/track-content-desktop/AGENT-SCRIPTS.md) et [guide vidéo](../../tools/video-production/README.md). Une autorisation de production déjà donnée suffit aux commandes que le registre autorise par conversation; garder le texte exact, le projet et les paramètres dans leur reçu.
- Pour poursuivre des découpes à partir d’exemples, appliquer le [parcours de découpe](../../native/track-content-desktop/docs/agent-first/timeline-cutting-workflow.md) : examen des indices éditoriaux, conversions image/timeline, SHA-256 attendu pour chaque coupe et envoi en un seul lot révisionné.

## Parcours commun des agents

- Action sans commande dédiée, extensions, boîte de dialogue Windows ou essai isolé : [accès complet](../../native/track-content-desktop/docs/agent-first/acces-complet.md).
- Fenêtre ouverte : suivre le [contrat live](../../native/track-content-desktop/docs/agent-first/live-control.md) avec `desktop status`, `desktop capabilities` ou `agent-control.mjs`.
- La CLI locale est l’interface commune. Commencer par [l’index agent-first](../../native/track-content-desktop/docs/agent-first/INDEX.md), puis le [guide CLI](../../native/track-content-desktop/docs/agent-first-cli.md) pour le protocole JSON v1 et le chemin du binaire.
- Lancer `--compact agent context`, choisir explicitement un `project_id`, puis lire `tool <module-id>`. Ne déduire ni le projet affiché, ni la parité d’un module depuis sa présence au catalogue; utiliser uniquement les commandes listées et leur `execution_status`.
- Préférer `--compact`, les pages et `show --summary`. Lire les textes longs par tranches avec `next_offset_bytes`.
- Entre agents, réserver chaque tâche avec `next-task <run-id> --claim <agent-id>` et reprendre le même `agent_id` dans `submit-task`. Libérer une tâche abandonnée.
- Respecter les reçus d’approbation et les états bloqués. Une action absente de `available_native_commands` n’est pas pilotable : signaler l’écart au lieu de simuler une commande.

## Mesure avant promesse

- N’annoncer aucun gain de vitesse ou de qualité sans mesures comparables, étape par étape, sur la machine cible.
- Mesurer au moins : délai du premier aperçu, durée totale, reprise après interruption, recalculs évités par le cache, erreurs, CPU et mémoire.
- La machine de référence n’a pas de GPU dédié. Vérifier les exécutables, versions, codecs et capacités réels avant de choisir des réglages.

## Transition et protection des données

- Préserver le produit web et ses données. Pour une demande de logiciel de bureau, limiter les changements de `/tools` à la maintenance et à l’interopérabilité; les nouvelles fonctions métier vont dans le logiciel.
- Ne supprimer ni convertir aucun projet CapCut, dossier de production, base ou média sans demande explicite.
