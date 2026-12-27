# Commandes agents Desktop — scripts allowlistés

## Projets canoniques — 5 octobre 2026

Les commandes natives fermées `projects preview-create <titre>` et `projects create <titre> --confirm` sont raccordées au gestionnaire partagé `project.dossier-create`. Elles ne demandent pas un projet SQLite préalable. Le titre vient de la demande utilisateur; les identifiants sont attribués par le gestionnaire. Le journal et le reçu signé permettent la reprise; une réponse de succès inclut la synchronisation Desktop. `projects sync/list/show` et `agent context` utilisent le profil physique commun `%USERPROFILE%\.track-content\TrackContent\Desktop`.

`project.capcut-title-reconcile` est une correction explicite du titre d’un brouillon identifié, sous verrous `capcut-write` et `project-registry-write`, avec sauvegarde des JSON et relecture. Son aperçu n’écrit rien; l’application du titre requiert une décision utilisateur déjà connue. Les autres actions protégées conservent leur politique d’approbation.

Le module natif `scripts` lit le même registre que `/tools` et que `tools/agent-script-manager.mjs`. Le binaire lance un pont Node local avec des commandes JSON fermées; le texte reçu ne devient jamais une commande shell.

## Commandes

Les résultats de tous les modules partagent les commandes natives suivantes, également publiées dans `tools.artifact_commands` :

```powershell
track-content-desktop.exe artifacts <project-id>
track-content-desktop.exe artifacts text <project-id> <artifact-id>
track-content-desktop.exe artifacts export <project-id> <artifact-id> <absolute-destination>
```

Les réponses sont des objets JSON `schema_version: 1`. `text` renvoie `content` (UTF-8, maximum 4 Mio). `export` renvoie `destination` après copie en flux et vérification SHA-256. Les deux actions cherchent l’identifiant dans les résultats du projet exact, exigent un fichier sous le stockage Desktop et vérifient son empreinte. Une destination existante est refusée; une copie créée par cette action est retirée si sa vérification échoue. Ces commandes ne lancent aucun moteur et ne modifient pas CapCut.

```powershell
track-content-desktop.exe scripts list
track-content-desktop.exe scripts history <project-id>
track-content-desktop.exe scripts plan .\script-request.json
track-content-desktop.exe scripts run .\script-request.json
track-content-desktop.exe scripts show <project-id> <run-id>
track-content-desktop.exe scripts cancel <project-id> <run-id>
```

`plan` valide l’identifiant et chaque entrée selon le schéma déclaré dans le registre, puis affiche les commandes résolues sans les lancer. `run` accepte seulement les tâches déclarées en lecture seule. Une tâche qui écrit, modifie CapCut ou effectue un rendu doit recevoir une approbation à usage unique liée au projet et aux paramètres exacts, depuis la GUI ou, pour les scripts JavaScript expressément inscrits au registre, depuis `approve-run` avec une autorisation claire de l’utilisateur.

Pour les scripts JavaScript qui déclarent `conversationApprovalAllowed: true` dans `tools/agent-script-registry.mjs`, le gestionnaire `pnpm run agent:scripts -- approve-run <script-id> --project-id <id> --approval-text <autorisation> --input clé=valeur` transmet une autorisation explicite donnée dans la conversation. Le reçu à usage unique consigne le texte, le script, le projet, l’empreinte des paramètres et l’heure; toute modification des paramètres exige une nouvelle autorisation. Cette voie n’élargit pas `track-content-desktop.exe scripts run`, qui reste limité aux tâches en lecture seule.

Exemple de demande :

```json
{
  "schema_version": 1,
  "script_id": "runtime.node-version",
  "project_id": "desktop-global",
  "inputs": {}
}
```

Le contrat d’entrée est [`schemas/agent-script-request.v1.schema.json`](schemas/agent-script-request.v1.schema.json). Les résultats versionnés des commandes utilisent [`schemas/agent-script-response.v1.schema.json`](schemas/agent-script-response.v1.schema.json). Les entrées inconnues, les versions non prises en charge et les paramètres invalides sont refusés.

Si `project_id` est omis, le run est rangé sous `desktop-global`. Les opérations, sorties et journaux de ce module sont conservés dans `%USERPROFILE%\.track-content\TrackContent\Desktop\agent-script-runs`. Le registre, les journaux d’exécution, les reçus de confirmation et les annulations entre processus sont partagés avec l’interface Desktop; les scripts continuent d’utiliser le scheduler RAM/CPU du projet.

Cette commande ne rend pas les autres modules `/tools` exécutables à elle seule. Chaque adaptateur reste bloqué tant que ses précontrôles, ses réglages et ses résultats ne sont pas portés et vérifiés dans le catalogue natif.

## Découverte des schémas, des raccourcis et des séquences

```powershell
track-content-desktop.exe agent schema list
track-content-desktop.exe agent schema show agent-capabilities.v1
track-content-desktop.exe agent shortcuts
track-content-desktop.exe editing-studio timeline sequence .\sequence-request.json
```

`agent schema list` et `agent schema show` impriment les schémas JSON embarqués du binaire : l’identifiant est le nom de fichier sans `.schema.json`. `agent shortcuts` décrit les raccourcis clavier réels par contexte, avec la garde appliquée et la commande CLI équivalente lorsqu’elle existe; il ne remplace pas une commande métier. `timeline sequence` applique un lot atomique de `SequenceEdit` (`create`, `add_clip`, `reorder_clip`, `move_clip`) avec `expected_revision`; le même tableau peut accompagner `timeline edit` dans `sequence_operations`, après les `operations`. Voir le [guide CLI](docs/agent-first-cli.md#construire-une-composition-dans-timeline).

## Recherche B-roll dans le navigateur intégré

`agent-control.mjs broll-search` ouvre les recherches publiques Pexels, Pixabay, Mixkit, Coverr et Openverse dans le profil CEF isolé **Recherche B-roll**. Il attend une confirmation CDP de la page avant de répondre `loaded`; un défi anti-bot, une connexion, une 404 ou un délai est rendu comme un état distinct, jamais comme une page chargée. `--window-session-id` choisit la fenêtre Desktop et `--browser-profile` le profil; la commande s’arrête si le profil manque et ne bascule pas vers **Personnel**. Les filtres URL observés sont l’orientation paysage et le 4K sur Pexels, et le 4K sur Pixabay. Le formulaire Mixkit transforme la recherche en `/free-stock-video/discover/<slug>/`; sa route `/search/?s=` directe renvoie une 404.

`broll-results` lit les cartes déjà présentes dans une page de recherche Pexels, Pixabay, Mixkit ou Coverr. Il renvoie le titre, le lien, la vignette, l’aperçu et le texte visible, avec des indicateurs sponsorisé/premium/IA quand la carte les expose; il n’ouvre pas les fiches et ne télécharge rien. Si plusieurs onglets du même site sont ouverts, fournir le `target_id` affiché par `targets chrome_sites`. Le résultat est limité aux éléments déjà chargés dans la page.

```powershell
$Control = 'C:\Users\kevin\Allproject\track_content\native\track-content-desktop\agent-control.mjs'
node $Control status
node $Control --window-session-id <desktop-session-id> --orientation horizontal broll-search pexels 'forest sunrise wide shot'
node $Control --window-session-id <desktop-session-id> --resolution 4k broll-search pexels 'forest sunrise wide shot'
node $Control --window-session-id <desktop-session-id> --resolution 4k broll-search pixabay 'forest sunrise wide shot'
node $Control targets chrome_sites
node $Control --limit 20 broll-results coverr <target_id>
```

Lire [le guide des sites, licences et méthodes B-roll](../../memory/agents/10-recherche-medias-broll.md) pour les sources adaptées, les règles de sélection et le parcours d’acquisition. Lire [le guide live](docs/agent-first/live-control.md#contrôle-général-du-navigateur) pour le contrat fenêtre/profil et CDP. Openverse sert aux images fixes; YouTube et Clip.Cafe sont des outils de référence, pas des sources de B-roll publiable sans droits établis. Les filtres et les routes changent avec les sites; les nouvelles options ne deviennent automatisables qu’après observation dans le navigateur intégré.

## Frames de conception et retours du Studio de montage

Le parcours groupé `video.studio-review-publish` accepte une planche de frames et des versions MP4, les dépose par les commandes ci-dessous, conserve les demandes idempotentes et révèle la bonne vue dans la fenêtre ouverte. Chaque scène de conception doit contenir exactement douze images distinctes, numérotées de 1 à 12; les versions d’une frame ne comptent pas comme des frames supplémentaires. Le [manifeste v2 et la commande](../../tools/video-production/README.md#dépôt-de-revue-dans-le-studio-ouvert) sont la référence d’exécution. `node native/track-content-desktop/agent-control.mjs studio <project-id> design|frame|video|montage_video|comparison|timeline|text_audio_workbench|audio_workbench|script_visuals|rhythm|code_artefacts` sélectionne le projet canonique et la vue, même si ses anciennes données métier ne sont pas importées. `studio_panels` contrôle les panneaux de montage, l’outil Rythme, les vues visibles par projet et le nombre de colonnes de la planche (1 à 6 via la commande); voir le tableau du [contrat live](docs/agent-first/live-control.md#commandes-du-studio). `desktop status` expose aussi `state.studio`.

```powershell
track-content-desktop.exe editing-studio design board <project-id>
track-content-desktop.exe editing-studio design plan <request.json>
track-content-desktop.exe editing-studio design present <request.json>
track-content-desktop.exe editing-studio design comments <project-id> <revision-id> 0 100
track-content-desktop.exe editing-studio design events <project-id> <after-event-id> 30000
track-content-desktop.exe editing-studio design corrections next <project-id> --claim <agent-id>
track-content-desktop.exe editing-studio design corrections acknowledge <project-id> <claim-id> <agent-id>
track-content-desktop.exe editing-studio design require-approved <project-id>
```

Les compositions de la timeline native se lisent et se modifient par `editing-studio timeline`. Pour continuer les coupes d’une source à partir d’exemples, suivre le [parcours de découpe agent-first](docs/agent-first/timeline-cutting-workflow.md) avant de créer le lot. Les temps sont en microsecondes. `timeline create` accepte `project_id`, un `name` optionnel et un `source_path` optionnel; une source vidéo locale est importée par le service média du Studio. `timeline edit` reçoit un `project_id`, un `composition_id`, la `expected_revision` lue dans `timeline show`, une liste ordonnée d’opérations et, pour toute coupe vidéo, `expected_asset_hashes` (ID média → SHA-256). Le CLI vérifie l’empreinte attendue contre le média de la composition et le fichier avant d’appliquer le lot. La liste est validée avant une seule sauvegarde avec contrôle de révision; une révision périmée exige de relire la composition.

```powershell
track-content-desktop.exe editing-studio timeline list <project-id>
track-content-desktop.exe editing-studio timeline show <project-id> <composition-id>
track-content-desktop.exe editing-studio timeline cut-candidates <request.json>
track-content-desktop.exe editing-studio timeline create <request.json>
track-content-desktop.exe editing-studio timeline edit <request.json>
track-content-desktop.exe editing-studio template show <template-id>
track-content-desktop.exe editing-studio recap plan <request.json>
track-content-desktop.exe editing-studio recap generate <request.json>
```

`timeline cut-candidates` analyse sans mutation les changements visuels du clip vidéo donné avec FFmpeg, vérifie l’empreinte de sa source et refuse une révision périmée. Il retourne au plus 200 candidats; `source_us` est le timestamp brut du détecteur et `timeline_us` est converti puis aligné sur la cadence de la composition. Ce sont des repères de plan, pas des décisions de coupe; l’agent doit vérifier les exemples de l’utilisateur ainsi que l’image et le son avant de préparer le lot `timeline edit`. Le partage **Continuer les découpes** ajoute au bundle local une demande d’exécution, les `example_clip_ids` et les `target_clip_ids`; l’agent inclut aussi le hash source dans `expected_asset_hashes` afin que le CLI refuse d’appliquer un lot si le média a changé.

Le catalogue `agent capabilities editing-studio` décrit aussi les actions du séquenceur d’images (`add_image_sequencer`, `update_image_sequencer`, `edit_image_sequencer_slots`) et `assemble_video_ab`. Elles passent par `timeline edit` et le contrôle de révision habituel; les séquenceurs exigent des images importées et une piste déverrouillée, tandis que A/B exige deux vidéos contiguës dans la même séquence narrative. `template show` affiche les valeurs par défaut, les bornes, les pistes et l’aperçu de recette avant `template apply`; il expose aussi `linked_skill_verification`. N’utiliser comme version contrôlée que l’état `verified`; `mismatch` conserve le Markdown et les règles chargées pour inspection tout en signalant que le pin ne correspond plus.

```json
{
  "project_id": "project-id",
  "composition_id": "composition-id",
  "expected_revision": 12,
  "clip_id": "remaining-video-clip-id",
  "example_clip_ids": ["first-segment-id", "second-segment-id"]
}
```

L’atelier **Texte & audio** se pilote avec `editing-studio text-audio`. Lire son catalogue puis le guide complet de compréhension, calage, composition, animation, écoute et revue dans [le guide CLI agent-first](docs/agent-first-cli.md#atelier-texte--audio). `preview` nécessite une instance Desktop ouverte sur le projet et la composition exacts; le rendu de plage et ses images ciblées restent dans un dossier temporaire de preview.

Pour injecter un lot de recommandations d’agent dans **Visuels du script**, utiliser `editing-studio script-visuals import <request.json>`. Le contrat, les règles de provenance/droits et le schéma v1 sont dans [le guide CLI agent-first](docs/agent-first-cli.md#importer-les-recommandations-de-visuels-du-script) et [`schemas/script-visual-agent-import.v1.schema.json`](schemas/script-visual-agent-import.v1.schema.json). Les placements restent des propositions à revoir et ne sont jamais transférés dans la composition par cette commande.

```powershell
track-content-desktop.exe editing-studio text-audio capabilities
track-content-desktop.exe editing-studio text-audio show <project-id> <composition-id>
track-content-desktop.exe editing-studio text-audio check <project-id> <composition-id>
node native/track-content-desktop/agent-control.mjs studio <project-id> text_audio_workbench
```

Exemple de requête de modification :

```json
{
  "project_id": "project-id",
  "composition_id": "composition-id",
  "expected_revision": 3,
  "expected_asset_hashes": {"asset-id": "sha256-du-fichier-video"},
  "operations": [
    { "action": "split", "clip_id": "clip-id", "at_us": 2500000 },
    { "action": "delete", "clip_id": "other-clip-id", "ripple": false }
  ]
}
```

Les actions disponibles sont `split` (`clip_id`, `at_us`), `trim` (`clip_id`, `source_in_us`, `duration_us`), `set_bounds` (`clip_id`, `start_us`, `source_in_us`, `duration_us`), `move` (`clip_id`, `start_us`), `delete` (`clip_id`, `ripple`, faux par défaut), `keep_range` (`clip_id`, `source_in_us`, `duration_us`), `add_track`, `rename_track`, `move_track`, `delete_track`, `set_clip_track`, `set_keyframe` et `remove_keyframe`. `trim` et `keep_range` changent la plage source sans déplacer le clip; `set_bounds` fixe ses trois bornes audio/vidéo dans une seule validation. Les clips vidéo peuvent se chevaucher sur des calques différents et l’aperçu/export les compose dans l’ordre des calques; deux clips vidéo ne peuvent pas se chevaucher sur le même calque. Les calques image et texte peuvent se superposer.

Les clés utilisent `clip_id`, `property` (`position_x`, `position_y`, `scale_x`, `scale_y`, `rotation_degrees` ou `opacity`) et `frame`, index entier à zéro relatif au début du clip. `set_keyframe` crée ou remplace une clé; l’interpolation est `hold`, `linear` ou `cubic_bezier` avec les poignées `x1/x2` entre 0 et 1 et `y1/y2` entre -8 et 8. Les opérations d’un lot sont validées avant sauvegarde et s’identifient par révision. Une suppression ripple retire l’intervalle choisi de toutes les pistes : elle supprime les clips entièrement contenus, garde les parties avant/après des clips traversants en les scindant au besoin, ajuste leur offset source pour l’audio/vidéo et rapproche d’une même durée tout ce qui suit. Elle conserve les médias importés et coupe les fondus sur les nouvelles jointures. Les fichiers de requête sont limités à 1 Mio.

Les demandes JSON de plan et de présentation sont limitées à 256 Kio, versionnées et liées au `projectId` actif. L’agent fournit des PNG, JPEG ou WebP locaux, leurs descriptions (`intent`, `visual_rationale`, `motion_plan`) et leur SHA-256; Desktop conserve les versions dans `project/<id>/production/design-frames/`. Les commentaires ciblent une révision d’image, pas un numéro de frame vidéo. Les événements durables reprennent depuis leur curseur SQLite, et l’agent réserve les corrections avec un bail renouvelable avant de les accuser réception. Il remet ensuite une nouvelle révision; seul l’utilisateur accepte ou redemande une correction. `require-approved` revalide la révision exacte et toutes les empreintes des images avant une animation.

## Synchronisation du registre projet

```powershell
track-content-desktop.exe projects sync
track-content-desktop.exe projects list 0 25
track-content-desktop.exe projects show <project-id>
```

`projects sync` appelle le script enregistré `project.registry-sync`. Il prend le verrou partagé `project-registry-write`, relit `project/`, Studio/D1 et CapCut deux fois, vérifie les identifiants et titres exacts, puis projette uniquement les identités dans `project_registry` SQLite avec un reçu idempotent. `projects list`, `projects show` et `agent context` font ce rafraîchissement avant leur réponse; l’interface Projets le relance au démarrage et toutes les 60 secondes. Une source absente, une identité divergente ou une cible Desktop configurée pour une autre racine fait échouer le précontrôle.

La projection n’importe ni révisions, plans, historiques ou artefacts métier; elle n’écrit pas dans D1, `Info.md`, CapCut ou l’historique Desktop. Les liaisons CapCut sont vérifiées avec le `draftId` réel et le titre exact. Les états `blocked`, `missing` et `archived_unavailable` sont conservés et affichés; un nom ressemblant ou un autre brouillon ne suffit jamais à réparer une liaison.

## Dossiers de production

```powershell
track-content-desktop.exe dossiers list
track-content-desktop.exe dossiers show <folder-id>
track-content-desktop.exe dossiers preview-create <project-id>
```

La création d’identité Desktop autonome est suspendue. Dans **Projets**, le bouton **Créer un projet** ouvre le même assistant `/tools` dans la WebView de cette fenêtre; l’assistant affiche l’audit partagé et refuse la mutation tant que le coordinateur commun n’est pas prêt.

`DossierStore` lit le registre canonique `project/` directement : `dossiers list` et `dossiers show` ne créent pas de copie. L’import documentaire séparé n’est pas disponible pour cette source canonique; sa tentative d’application est refusée par le code. Ne pas utiliser un aperçu d’import comme étape après l’import métier D1.

`preview-create` est en lecture seule. Il vérifie le titre exact et la liaison `projectId` / `draftId`, calcule le prochain identifiant depuis le compteur de l’Index canonique et les dossiers déjà présents, puis renvoie un aperçu JSON versionné. La création elle-même reste une décision GUI : le bouton confirme l’écriture locale de `Info.md`, `plan.md`, `Prompts.md`, `users.md` et de l’Index Desktop. L’application journalise cette approbation dans SQLite. Cette action complète un dossier pour un projet Desktop déjà importé; elle ne crée aucun nouveau projet Studio ni brouillon CapCut et ne modifie pas l’Index source.

Depuis la décision du 4 octobre 2026, lancer `pnpm run project:registry-audit` avant et après tout travail projet. Le résultat compare le registre source, Studio/D1, SQLite Desktop, la racine canonique Desktop et CapCut; une API ou un cache indisponible signifie « non vérifié ». L’import D1 écrit les données métier dans Desktop; les documents de production sont lus depuis `project/` et ne nécessitent pas d’import séparé. La projection maintient la liste d’identités Desktop à jour.

Les anciennes commandes `project-preview` et `project-create` sont encore reconnues uniquement pour renvoyer un refus explicite; elles ne sont plus publiées dans le catalogue ni utilisables pour écrire une identité autonome. `preview-create` reste une action différente : elle prépare seulement le dossier d’un projet Desktop déjà importé, lié et vérifié. L’audit partagé est read-only; il ne synchronise rien à lui seul. La projection d’identités est exécutée par `project.registry-sync`, distinctement des imports D1 et des dossiers.

## Import métier D1

```powershell
track-content-desktop.exe import-d1-preview <readonly-sqlite-file>
track-content-desktop.exe import-d1-apply <readonly-sqlite-file> <source-fingerprint> --confirm
```

L’aperçu est en lecture seule et décrit l’import global des identités, révisions métier, checkpoints d’historique et liaisons de la base D1 source vers la base Desktop du profil courant. Reprendre exactement `source_fingerprint` depuis le JSON d’aperçu. `--confirm` est requis; avant toute écriture, l’import relit la source en lecture seule et vérifie que son empreinte n’a pas changé. Une différence impose un nouvel aperçu. L’application est transactionnelle, conserve les conflits selon les règles du domaine, enregistre un reçu idempotent et renvoie un rapport JSON. Aucun fichier de `project/` ni projet CapCut n’est modifié. Les documents de production restent accessibles depuis le registre canonique; les imports d’archives navigateur restent distincts.

## Edge TTS

Le catalogue déclare `audio.tts-preflight` comme lecture seule et `audio.tts-generate` comme rendu réservé à une confirmation Desktop à usage unique. Le précontrôle exige `edge-tts` **7.3.0 ou plus** (support du handshake Microsoft actuel), consulte le catalogue de voix sans transmettre le texte, puis vérifie les dépendances locales et l’espace disponible. Une version plus ancienne est refusée avant toute synthèse; le runner ne met pas les dépendances à jour lui-même. Chaque action reçoit le chemin de la demande et son SHA-256 verrouillés ensemble; toute modification du fichier entre préparation, approbation et exécution est refusée. Le précontrôle peut être planifié et exécuté avec `scripts plan/run`. La demande audio conforme à [`schemas/voice-tts-request.v1.schema.json`](schemas/voice-tts-request.v1.schema.json) est créée dans `%USERPROFILE%\.track-content\TrackContent\Desktop\agent-inputs\`. Une audition courte accepte un texte libre, sans forme ni nombre imposés, jusqu’à 1 500 caractères; l’utilisateur ouvre, écoute puis valide explicitement son MP3. La narration complète exige cette validation pour le même projet, la même voix, langue, profil et réglages. Les MP3/SRT et leur rapport sont ensuite inscrits dans SQLite pour le parcours TTS de **Montage vidéo**. Le module natif dédié « Voix · Nettoyage et narration » a été supprimé le 10 novembre 2026.

## Synchronisation voix et mots dans le brouillon CapCut lié

Le module natif dédié « Voix · Nettoyage et narration » qui préparait ce parcours a été supprimé le 10 novembre 2026. Les scripts enregistrés `audio.capcut-sync-preflight` et `audio.capcut-sync-apply` restent accessibles depuis **Scripts agents**. Le contrat fermé se trouve dans [`schemas/capcut-voice-sync-request.v1.schema.json`](schemas/capcut-voice-sync-request.v1.schema.json). Le précontrôle relit SQLite Desktop en lecture seule et vérifie le lien unique, le `projectId`/`draftId`, l’égalité exacte des titres, la révision courante, les empreintes audio/rapport, CapCut fermé, le brouillon unique et ses miroirs, FFmpeg et l’espace libre.

Après le précontrôle, `audio.capcut-sync-apply` demande une approbation dans l’interface Desktop et prend le bail partagé `capcut-write` (512 Mio estimés, un thread CPU). Il ajoute un WAV sous le dossier du brouillon, puis une piste audio et une piste de textes mot par mot. Les pistes et matériaux existants restent présents; les deux fichiers de timeline sont réécrits depuis le même payload et audités. Une sauvegarde des miroirs et métadonnées précède l’écriture; toute erreur déclenche une restauration contrôlée et vérifiée. Le rapport de résultat est conservé comme artefact et opération SQLite du projet.

La CLI permet de planifier l’action avec `pnpm run voice:capcut-sync -- plan audio.capcut-sync-preflight --project-id <project-id> --input requestPath=<chemin> --input requestSha256=<sha256>`. L’écriture est réservée à l’approbation de la GUI; aucun brouillon réel n’est requis pour les tests, qui utilisent des copies temporaires synthétiques.

## Comparaison A/B

```powershell
track-content-desktop.exe comparison validate .\comparison-request.json
track-content-desktop.exe comparison export .\comparison-request.json
track-content-desktop.exe comparison inspect .\comparison-inspect-request.json
```

Le contrat fermé de la demande est [`schemas/comparison-request.v1.schema.json`](schemas/comparison-request.v1.schema.json). Il lie le plan à un `project_id` natif et à son `expected_revision`; une révision dépassée bloque validation et export. Le document `comparison` reprend la fiche de l’application web. Les extensions inconnues à l’intérieur de cette fiche sont conservées lors de la sauvegarde.

La validation vérifie les chemins locaux, les durées, les paramètres et la continuité de la timeline. Les modèles utilisent des curseurs A/B indépendants; le modèle par défaut commence par A[0–3], B[0–3], puis A[3–6] et B[3–6]. Avec des durées connues, un reste partiel final est ajouté. L’export écrit un manifeste JSON et un plan Markdown dans la bibliothèque Desktop, puis enregistre l’opération et les empreintes dans SQLite. La commande n’écrit pas dans CapCut; cette action attend encore un adaptateur natif et sa validation sur copie.

`inspect` reçoit une demande fermée conforme à [`schemas/comparison-inspect-request.v1.schema.json`](schemas/comparison-inspect-request.v1.schema.json). Il exécute FFprobe en lecture seule, limite la sortie à 1 Mio et le temps à 30 secondes, puis renvoie la durée, les dimensions, la cadence, le conteneur et les codecs disponibles. La commande et la GUI calculent aussi SHA-256 en blocs sans charger le média en mémoire; la GUI affiche la progression et peut annuler le calcul. La GUI conserve les mesures et l’empreinte dans la fiche et l’opération SQLite du projet; la CLI les renvoie en JSON v1. Aucun fichier source n’est copié ou modifié.

## Revue speech

```powershell
track-content-desktop.exe speech validate .\speech-review-request.json
track-content-desktop.exe speech export .\speech-review-request.json
```

La GUI importe le rapport d’analyse produit par le moteur existant, puis permet de corriger les bornes et le texte et de choisir `remove` ou `keep` pour chaque segment. La demande v1 fermée est décrite par [`schemas/speech-review-request.v1.schema.json`](schemas/speech-review-request.v1.schema.json); les enveloppes de réponse v1 suivent [`schemas/speech-review-response.v1.schema.json`](schemas/speech-review-response.v1.schema.json). Le précontrôle lie l’export à un `project_id`, `draft_id` et `expected_revision` existants, vérifie la présence de la source et recalcule le SHA-256 lorsqu’il est fourni. `export` inscrit un rapport JSON, son plan Markdown et une opération avec artefacts SQLite. Cette tranche ne lance pas l’analyse speech et ne modifie jamais CapCut.

## Audit du Control Room CapCut

```powershell
track-content-desktop.exe capcut audit <project-id>
```

La commande retrouve dans la base Desktop le `draftId` lié au `projectId`, vérifie l’égalité exacte des titres Studio et CapCut, puis inspecte en lecture seule l’unique brouillon local correspondant. Aucun chemin n’est fourni par l’agent et aucune écriture n’est envoyée à CapCut. Un titre différent, un brouillon manquant ou plusieurs brouillons portant le même `draftId` font échouer l’audit au lieu de choisir une cible approximative. La réponse JSON v1 `track-content-capcut-control-audit-v1` contient l’identité vérifiée, le résumé des raccords, pistes et transitions ainsi que les détails d’inspection. Dans la GUI, le même audit s’affiche dans le module CapCut; son rapport et son opération sont conservés dans Opérations et résultats.

## Aperçu d’un raccord CapCut

```powershell
track-content-desktop.exe capcut cut-preview .\capcut-cut-preview.json
```

La demande v1 fermée est décrite par [`schemas/capcut-cut-preview-request.v1.schema.json`](schemas/capcut-cut-preview-request.v1.schema.json). Elle fournit le `project_id`, le numéro de raccord et éventuellement un index de piste; l’application retrouve le `draftId` et les chemins média depuis le lien Desktop exact. Le runner extrait deux images locales avec FFmpeg; la CLI et la GUI vérifient le dossier autorisé, le type JPEG, la taille et SHA-256 avant d’inscrire les images et l’opération dans SQLite. Cette commande ne modifie pas la timeline.

## Planifier des transitions CapCut

```powershell
track-content-desktop.exe capcut transitions-plan .\capcut-transition-plan.json
```

Exemple JSON v1 pour précontrôler une transition sans écrire :

```json
{"schema_version":1,"project_id":"project-7","action":"apply","transition_slug":"fondu-panneau"}
```

Remplacer `transition_slug` par `transition_sequence` pour un tableau JSON de 1 à 24 slugs; `remove-all` n’accepte pas ces options, et `restore` exige le chemin d’une sauvegarde déjà inscrite dans l’historique Desktop du projet. La réponse `track-content-capcut-transition-plan-v1` lie l’action au `projectId`, au `draftId` persistant, aux titres exacts et à l’empreinte de la timeline. Cette commande reste en lecture seule. L’application, le retrait et la restauration passent par les actions allowlistées de la GUI, le verrou partagé `capcut-write` et une approbation Desktop récente, unique et liée aux paramètres. Le lanceur exige aussi cette approbation pour restaurer et refuse les champs qui ne correspondent pas à l’action. En installation, les adaptateurs utilisent exclusivement le Python embarqué; si ce runtime est absent, le précontrôle échoue avant le traitement. Ils revérifient le lien, CapCut fermé, les miroirs et, pour appliquer, les deux pistes alignées avec des raccords. Les actions qui terminent le post-audit enregistrent un rapport vérifié par taille et SHA-256 comme artefact et opération SQLite; les sauvegardes connues restent sélectionnables pour restauration. L’inspecteur natif permet de conserver une remarque liée au projet/brouillon et d’afficher l’aperçu de part et d’autre du raccord. Les templates locaux sont éditables et importables/exportables en JSON versionné; leur application repasse par le plan puis une approbation distincte. Tests sur fixtures synthétiques; aucun brouillon CapCut réel n’a été modifié. L’import de l’historique web et la validation GUI/installation restent à faire.

## Catalogue et export Motion

```powershell
track-content-desktop.exe motion catalog
track-content-desktop.exe motion show <project-id>
track-content-desktop.exe motion validate .\motion-export-request.json
track-content-desktop.exe motion export .\motion-export-request.json
track-content-desktop.exe motion templates catalog
track-content-desktop.exe motion templates show <project-id>
track-content-desktop.exe motion templates validate .\motion-template-request.json
track-content-desktop.exe motion templates export .\motion-template-request.json
track-content-desktop.exe motion templates recipe .\motion-template-request.json
```

Le catalogue v1 expose les 53 séquences et leurs familles avec palettes, polices, formats, fonds et modes d’animation. `motion show <project-id>` renvoie le brouillon SQLite et la révision courante pour construire une demande à jour. La demande v1 stricte suit [`schemas/motion-export-request.v1.schema.json`](schemas/motion-export-request.v1.schema.json), inclut `project_id`, `expected_revision` et le snapshot project-scoped. `validate` refuse une révision obsolète, une option inconnue ou un média Desktop absent/déplacé/modifié; `export` enregistre le JSON de configuration dans SQLite sous l’opération Motion du projet. Ces commandes ne rendent pas le WebM et n’appellent pas CapCut.

`motion templates catalog` expose les 123 templates HyperFrames embarqués depuis le catalogue généré. `show` lit le brouillon du projet et sa révision; `validate` contrôle une demande v1, les slots et les médias Desktop liés au même `projectId`; `export` enregistre le manifeste JSON et `recipe` enregistre la recette d’automatisation, chacun avec empreinte dans Opérations et résultats. Les rendus MP4 passent par les scripts allowlistés `video.motion-template-preflight` et `video.motion-template-render`; ils exigent le scheduler partagé et une confirmation Desktop pour rendre. Le rendu final reste partiel tant que l’intégration CapCut, les tests de copie et l’installation autonome ne sont pas validés.
