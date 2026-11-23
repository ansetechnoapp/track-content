# Piloter la fenêtre ouverte et partager le contexte

> **État au 22 novembre 2026 :** la destination, le profil CEF et le cycle de vie Outils web ont été retirés du Desktop. `/tools` reste utilisable dans le navigateur après lancement manuel de `pnpm dev`; les mentions d’une page Outils intégrée ci-dessous sont historiques.

### Récupération du démarrage CEF — 29 octobre 2026

Le worker attend au plus 30 s le verrou du profil, avec annulation. Les nouveaux reçus `session.json` (schema 5, lecture compatible 3–5) enregistrent le PID et l’heure de création du parent. Si le helper enregistré est encore vivant, la récupération vérifie son exécutable, sa création et l’absence de son propriétaire; elle demande une fermeture gracieuse puis, après 5 s, peut terminer ce seul processus revérifié. Une identité ou un propriétaire incertain bloque cette action. Le profil et les onglets sauvegardés sont conservés.

Le runtime surveille séparément le handle du processus Desktop et la perte définitive du canal IPC. Après demande de fermeture, un délai de 15 s borne également un blocage de l’interface ou de `shutdown()`: le watchdog ne peut terminer que son propre processus. Les logs `cef-profile-lock`, `cef-profile-recovery` et `CEF watchdog` donnent le motif et les délais; ils ne contiennent pas le jeton IPC.

Chaque helper rejoint aussi un Job Object Windows avant la reprise de son thread initial. Le superviseur Desktop garde un handle du job et le helper racine reçoit un duplicata non héritable : une fermeture normale de Desktop conserve ainsi la grâce CEF; à la sortie du helper, les derniers descendants sont terminés à la fermeture du dernier handle. Aucun renderer ne reçoit ce duplicata. La propriété `KILL_ON_JOB_CLOSE` et les jobs imbriqués suivent le [contrat Windows](https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects); la compatibilité du sandbox doit être qualifiée sur le runtime réellement livré.

Régression Windows ciblée, dans le même dépôt et sous bail partagé :

```powershell
node native/track-content-desktop/tests/browser-embedding-smoke.mjs <exe-absolu> <rapport-neuf-absolu> --parent-loss-only
```

Ce scénario exige un bundle construit avec `--diagnostics`. Le harnais d’intégration CEF utilise un profil synthétique de navigateur seul : `TRACK_GUI_BROWSER_ONLY=1`, actif uniquement avec `gui-diagnostics` et `TRACK_GUI_PROJECT_STATE=empty`, suspend l’autodémarrage Tools de ce fixture sans modifier les gardes de sauvegarde. La persistance authentifiée Tools doit être qualifiée séparément; aucun accusé de sauvegarde n’est fabriqué. Le test arrête uniquement le Desktop qu’il vient de créer, relance immédiatement ce profil, vérifie la sortie des anciens descendants, les onglets restaurés, les pixels écran natifs et la fermeture normale. Le rapport conserve les horodatages de lancement, les temps CPU cumulés des processus vérifiés et la mémoire libre du système; ces observations ne mesurent pas un pic mémoire et ne constituent pas à elles seules une comparaison de performances.

Contrat du 28 octobre 2026 — menu « + » : le protocole CEF passe à **7** (le protocole de bundle reste **5**). `Bounds` transporte la zone du menu à découper du conteneur natif. Le status du navigateur expose `local_tools_menu_open`, `trigger_rect_dip` et `occlusion_rect_dip`; ces rectangles sont en DIP, la découpe est relative au viewport et le déclencheur relatif au client parent. Le scénario `--primary-selector-only` couvre aussi quatre cycles du « + », des pixels écran réels et la consommation du clic extérieur par une entrée souris Windows. Reconstruire le runtime puis le bundle ensemble; un runtime protocole 6 est refusé par les validateurs actuels. Voir l’état de qualification dans la [référence UI](../interface-ui-ux-reference.md).

Préparation automatique des espaces — 24 octobre 2026 : Navigateur et Outils web sont préparés dès l’ouverture de Desktop; HyperFrames Studio suit le projet actif restauré ou sélectionné et crée automatiquement son espace manquant. Les pages locales restent chargées lorsqu’elles sont masquées. `desktop status` expose `state.browser_workspaces` : état de session/chargement/contexte Outils, état du démarrage/projet/URL/erreur HyperFrames, et `tools_target_id`/`hyperframes_target_id` issus de la sélection CEF exacte. Utiliser ces identifiants pour CDP même si plusieurs pages ont la même URL. Attendre `project_context_resolved` et le projet attendu avant une opération métier. Les preuves et limites sont consignées dans [la qualification du cycle automatique](../../../../memory/2026-10-24/browser-workspace-autostart.md).

Mise à jour du 24 octobre 2026 : les versions du bundle Desktop et du runtime CEF sont distinctes. `bundle.json` et `latest.json` restent au protocole **5**; `runtime.json` utilise le protocole CEF **6**. Les validateurs, `Build-AgentUpdate.mjs` et `Build-DesktopPackage.ps1` appliquent cette séparation et exigent le build codecs H.264/AAC. Après synchronisation du runtime source (l’ancien protocole 5 est archivé), le bundle de diagnostic `8dd9b8b9b1a810df273e5803bd7ec8b1d9783b595828103df19676d2a9135bf2` est publié dans `target/agent-updates/` et `latest.json` le référence; manifestes et empreintes concordent. La suite Desktop passe 471/471 hors deux ignorés; la suite CEF Release précédente passe 15/15. Le raccourci Windows n’a pas été activé et aucune fenêtre n’a été qualifiée avec cette build.

Mise à jour du 1er novembre 2026 : le contrat CEF reste au protocole **7**. `offscreen_renderer_enabled` est omis du JSON lorsqu’il vaut `false`, pour rester compatible avec l’ancien helper strict; `true` n’est écrit que si le Desktop reçoit l’opt-in et que le manifeste du runtime annonce `offscreen_renderer: true`. Le chemin iframe reste le défaut. OSR est une preview explicite, activée avec `TRACK_CONTENT_CEF_RENDER_MODE=cef_osr` avant le démarrage du Desktop et du runner; un ancien runtime sans cette capacité fait échouer la preview sans interrompre Outils. Le helper OSR source et le bundle de diagnostic `7782e81204c2992050ebbd8234766253a944d617ff957e0548e56499b30b09c2` ont été construits en staging, sans activation. Le smoke sur profil isolé s’arrête avant l’encodage : l’inventaire du service CapCut utilise des racines réelles qui ne correspondent pas au profil synthétique. Il faut un fournisseur de registre/CapCut de fixture pour valider le rendu sans dépendre de l’inventaire CapCut du profil local; le débit, WebGL/WebCodecs, la minimisation et le fichier final ne sont donc pas qualifiés. Garder OSR opt-in. Ne pas activer un bundle contenant d’autres modifications locales non revues.

### Qualification CanvasRenderer OSR — 2 novembre 2026

Le protocole CEF courant est **9**. `DownloadStarted` transporte maintenant la page CEF et l’horodatage du démarrage afin de garder le projet de destination cohérent lorsqu’un événement est traité après un changement d’onglet ou de projet. À la libération du bail, le helper enlève l’autorisation OSR, navigue la cible native windowless vers `about:blank#track-content-offscreen-renderer-v1`, puis accuse réception après le chargement du slot. Le runner ne réinitialise plus cette page lui-même; l’hôte CEF est responsable de la remise au repos. Les previews Studio peuvent attendre jusqu’à trois minutes le démarrage CEF à froid. L’initialisation OSR utilise le CDP nécessaire à la navigation et à `Runtime.evaluate`, sans `Page.enable` ni `Log.enable` optionnels.

Le bundle Desktop staging `1aba85c63cb9651d9882dee4b96e99c4dd3344720c82a82d0ff5c115c26d9481` intègre le runtime CEF au protocole 8 et utilise OSR par défaut. L’hôte réveille la cible windowless au début du bail, avant les commandes DevTools; le contrôleur autorise le run exact avant la navigation, puis attend le retour au slot vide à la libération. Les smokes utilisent chacun un profil et un projet isolés, réduisent Desktop pendant l’encodage, contrôlent le reçu, la sortie MP4, les 240 images, la piste AAC stéréo, le décodage intégral et l’absence de navigation Outils. `work/o22/report.json` et `work/o23/report.json` passent chacun les 24 contrôles et confirment le nettoyage. Les 54 tests JavaScript ciblés et les 745 tests Rust Desktop (4 ignorés) passent. Le test CEF autonome demande CMake, absent de cet environnement.

Pour répéter la qualification après un changement au Desktop, au runtime CEF ou au runner, construire le bundle en staging puis lancer le smoke avec un dossier neuf sous `work/` :

```powershell
node native/track-content-desktop/packaging/Build-AgentUpdate.mjs --runtime-dir native/track-content-desktop/target/agent-updates/<runtime-id>/runtime/cef/154.0.34
node native/track-content-desktop/tests/canvas-osr-render-smoke.mjs <bundle-exe-absolu> C:\Users\kevin\Allproject\track_content\work\osr-<run-unique>
```

Le harnais utilise un profil Desktop, un projet et des médias synthétiques jetables; il ne navigue pas Outils et nettoie seulement les processus du fixture. Le smoke doit finir avec `status: passed` et `cleanup_verified: true`. Si un smoke échoue après staging et que `cleanup_verified` vaut `true`, reprendre le même bundle et le même dossier avec `--resume-staged-app`; le rapport précédent sera archivé. N’abaisser ni la réserve du scheduler ni le budget mémoire pour forcer un résultat. À l’usage, aucun `projectId` dans l’URL Outils ni rafraîchissement de cette page ne sont nécessaires : le Desktop possède la cible OSR et le runner acquiert un bail, l’autorise sur l’URL locale exacte du run et la remet au repos. Choisir `TRACK_CONTENT_CEF_RENDER_MODE=tools_iframe` uniquement pour un dépannage de compatibilité, défini avant le lancement du Desktop et du runner.

Le binaire Desktop et `agent-control.mjs` offrent le même contrat à Codex, Claude Code et aux autres agents locaux. L’agent doit accéder au même profil Windows. Aucun compte de modèle ou API payante n’est nécessaire. Une nouvelle fonction Rust exige une reconstruction puis une relance; ensuite commandes, messages et scripts s’utilisent avec la fenêtre ouverte.

## Démarrage commun

```powershell
$Control = 'C:\Users\kevin\Allproject\track_content\native\track-content-desktop\agent-control.mjs'
node $Control status
node $Control capabilities
node $Control message 'Je prends en charge votre demande.' --agent-id claude-code
node $Control panel home
node $Control navigate module:motion
node $Control studio <project-id-exact> design
node $Control snapshot
```

`panel agents` est conservé comme alias de compatibilité de l’ancien panneau : il ouvre **Accueil**. Il n’existe plus de surface de conversation Agents dans l’interface.

Le helper trouve le binaire debug ou celui du paquet. `--executable <chemin absolu>` choisit une autre build; Node 22 ou le runtime Node embarqué est requis. Le binaire expose aussi `desktop capabilities/status/command/result/events`, en JSON v1. Commencer par `status` pour lire la fenêtre réelle, puis [le bootstrap métier](../agent-first-cli.md) : `agent context`, projet explicite, `tool <module-id>` et précontrôles. La présence d’un module au catalogue ne prouve pas que son moteur est prêt.

Pour observer sans modifier la fenêtre, lire `status`, relever le `session_id` exact, puis exécuter `node $Control snapshot --session-id <session_id>` et ouvrir le PNG du reçu. Le snapshot écrit un fichier et un reçu locaux; il ne clique pas et ne change pas de vue. Si plusieurs fenêtres existent, choisir leur session explicitement. Les pixels des vues CEF et WebView2 demandent une capture CDP distincte; celle-ci ne démontre pas leur composition dans la fenêtre native.

### Repli automatique lorsqu’aucune fenêtre n’est ouverte

Ne demande pas immédiatement à l’utilisateur une capture. Le harnais peut dessiner l’écran natif depuis une fixture isolée, sans ouvrir ni modifier son projet :

```powershell
cargo build --locked --features gui-diagnostics --manifest-path native/track-content-desktop/Cargo.toml
$Exe = (Resolve-Path 'native/track-content-desktop/target/debug/track-content-desktop.exe').Path
$Run = Join-Path (Resolve-Path 'work').Path ('agent-capture-' + [guid]::NewGuid().ToString('N'))
node native/track-content-desktop/packaging/test-gui-snapshots.mjs --executable $Exe --output-dir $Run --working-dir (Get-Location).Path --surface editing-studio-montage-video --studio-fixture missing-media
```

Utiliser le bail du scheduler partagé pour la compilation. Ouvrir ensuite `editing-studio-montage-video.png` dans `$Run` avec l’outil d’image disponible et lire `snapshots.json`. Étiqueter ce résultat **capture diagnostique synthétique** : il vérifie le build et l’état dessiné, pas le projet ou la fenêtre de l’utilisateur. Réutiliser un bundle de diagnostic compatible s’il existe déjà. Le binaire `target/debug` ordinaire peut être compilé sans `gui-diagnostics`; dans ce cas, le smoke signale clairement qu’il faut reconstruire cette fonctionnalité au lieu d’attribuer l’échec au pont live. Solliciter une capture utilisateur uniquement si l’état réel lui-même est indispensable et reste inaccessible après ces deux voies.

Pour ajouter une fonction alors que Windows garde le binaire ouvert :

```powershell
node native/track-content-desktop/packaging/Build-AgentUpdate.mjs
# Avec le diagnostic de fenêtre pour la validation :
node native/track-content-desktop/packaging/Build-AgentUpdate.mjs --diagnostics
# Activation atomique du chemin debug, quand Windows le permet :
node native/track-content-desktop/packaging/Build-AgentUpdate.mjs --diagnostics --activate
```

La commande valide d’abord `runtime.json` (schéma 2, protocole CEF attendu par les sources — **9** —, codecs H.264/AAC et empreintes SHA-256 du helper, de la DLL cliente et de `libcef.dll`), puis prend le bail Cargo partagé et construit la cible `track-content-desktop-agent-update` depuis le même `src/main.rs`. Elle publie un bundle immuable sous `target/agent-updates/<bundle-id>/` avec l’exécutable et tout le runtime CEF correspondant; les fichiers CEF sont copiés, jamais hard-linkés à l’arbre de développement. `bundle.json` et `latest.json` relient et vérifient ces deux parties. Le helper lit `latest.json` et refuse un bundle dont les manifestes ou empreintes ne concordent pas. Aucun second arbre source, arrêt de fenêtre ou remplacement d’un binaire ouvert. Fermer normalement l’ancienne version puis lancer le bundle publié pour charger le code.

Après tout changement de `PROTOCOL_VERSION`, reconstruire le runtime CEF et vérifier que le runtime copié dans le bundle porte le même protocole et les empreintes attendues. Si Windows refuse de remplacer une DLL chargée, fermer normalement les sessions CEF puis relancer le constructeur. Le contrôle du 20 octobre 2026 a trouvé le runtime source au protocole 5 et `latest.json` encore au protocole 4; la publication du nouveau bundle attendait la réparation des erreurs de compilation Desktop consignées dans [l’audit Sites](../sites-integration.md). Le runtime reconstruit le 28 octobre est documenté plus haut.

`--activate` vérifie puis repointe le raccourci du menu Démarrer vers l’exécutable de ce même bundle. Sans cette option, le raccourci n’est pas modifié; le helper utilise tout de même la dernière publication validée. Le verrou Cargo couvre le build et la publication.

`status` donne `session_id`, PID, destination, module, contexte projet, onglets, panneaux, erreurs et viewport. Chaque ouverture crée un nouveau `session_id`. Le helper choisit la seule fenêtre vivante; en présence de plusieurs fenêtres, fournir `--session-id`. Le heartbeat expire après cinq secondes sans traitement GUI.

`state.browser_profiles.runtime` décrit le navigateur natif en mémoire : état `starting/running/closing/open_requested/stopped`, demande explicite de démarrage, identité et empreintes du runtime, PID, connexion IPC, vue attachée, activité de l’espace, phase d’affichage et révision, visibilité du viewport, onglets et profils, raisons du verrouillage et reprise disponible. Le lancement du Desktop ne démarre pas Sites CEF. L’entrée dans Navigateur/Sites, ou une commande explicite d’agent, crée la session et restaure les pages. L’agent peut utiliser CDP quand un autre écran est actif; l’écran courant reste sélectionné et le viewport CEF reste masqué. Le mode manuel est visible uniquement dans Navigateur avec une aire native disponible, ou dans Sites; il est masqué dès le départ vers un autre écran. `Created` confirme le rattachement enfant vérifié, même masqué. La première présentation reste `hidden` puis `preparing` jusqu’à `OnLoadEnd` du cadre principal actif; les métriques natives doivent aussi être prêtes avant `visible`. Un menu peut masquer le viewport d’une surface active sans fermer sa session. Après une fermeture, les URL/profils conservés permettent une reprise; les anciens identifiants de page ne sont jamais transmis au nouveau processus CEF.

## Contrôle du cycle de fenêtres CEF

Sous Windows interactif, depuis le dépôt existant :

```powershell
node native/track-content-desktop/tests/browser-embedding-smoke.mjs <exe-absolu> <dossier-de-rapport-neuf> [raccourci-du-menu-demarrer-absolu]
```

Ce harnais prend les verrous GUI/CEF partagés, observe le lancement sans masquer une éventuelle console, puis ouvre une vraie fenêtre dans un profil synthétique sous `work/`. Le lancement de qualification commence sur **Montage vidéo** avec le panneau **Browser** sélectionné; il vérifie qu’aucun processus Sites CEF ne démarre dans cet état. Il retient ensuite une réponse HTTP pour confirmer que le HWND Chrome reste masqué jusqu’au `OnLoadEnd` initial, que Navigateur révèle ensuite le viewport sans prendre le focus, et que Montage vidéo/Home le remasquent même si le panneau Browser est sélectionné. Il couvre aussi un popup Web, les profils Personnel/Travail, les modes manuel/piloté, la réduction, la fermeture, la relance et le contrat CLI JSON/code de sortie. Un moniteur WinEvent et des lectures périodiques consignent parent, propriétaire, visibilité et éligibilité à la barre des tâches. Depuis le 19 octobre, la preuve de pixels utilise une capture écran du viewport non occulté, sans `WM_PRINT`/`PrintWindow` et sans capture CDP de secours. En mode piloté, le document du `active_target_id` doit être visible; le contrôleur doit suivre cet identifiant exact pendant les changements de pages. L’absence d’exposition observée ne garantit pas l’absence mathématique d’un flash entre deux observations. Les captures CDP restent séparées.

L’option `--restored-startup-only` limite le contrôle à l’ouverture explicite de Navigateur et à l’ouverture manuelle d’un catalogue synthétique de 17 pages réparties sur deux sessions, puis à la fermeture normale. Ses captures doivent contenir les pixels du fixture; ce sous-scénario ne qualifie ni les cookies après relance ni la vidéo.

Pour isoler le routage de visibilité, ajouter `--primary-selector-only` après les arguments requis (ou après le raccourci facultatif). Le scénario démarre CEF uniquement après l’entrée explicite dans Navigateur, passe à Montage vidéo et sélectionne le panneau Browser; il vérifie que les HWND CEF restent masqués, puis que le retour dans Navigateur révèle les pixels natifs du fixture. Le mode complet couvre également le masquage hors écran après sa séquence de relance.

Le profil synthétique force aussi `profile.last_used` sur Travail avant le premier démarrage et avant la relance : Personnel doit rester lié à `Default`. FFmpeg (variable facultative `TRACK_FFMPEG`) génère deux médias synthétiques H.264/AAC et VP9/Opus. `media-qualification.json` rapporte les frames décodées et l’avancement de la lecture; `report.verdicts` sépare `browser_lifecycle` et `inline_media`. Un résultat vert du cycle Windows ne qualifie pas les codecs absents.

Le rapport conserve les empreintes des exécutables, chaque vérification et les événements. Le nettoyage se limite aux processus du fixture vérifiés par naissance et ascendance. Aucun compte réel, projet de production ou cookie d’un autre navigateur n’est utilisé. Les commandes natives et la connexion Google exigent leurs propres essais; un popup déclenché avec `Runtime.evaluate` et `userGesture:true` n’est pas une entrée physique ni une autorisation humaine.

**Preuve historique du préchauffage — 18 octobre 2026, contrat remplacé le 16 novembre :** le bundle `edd32cd847a9bcbab54d1db117f87b3c8659a9004c09029177a21bed64a05600` a passé le [smoke Windows v17 lancé par le vrai raccourci du menu Démarrer](../../../../work/browser-prewarm-20261018-v17/report.json), **70/70**. Ce résultat documente l’ancien démarrage CEF masqué au lancement; il ne décrit plus le comportement courant. Le nouveau contrat démarre CEF à l’entrée Navigateur/Sites ou sur une commande explicite d’agent.

Dans cette preuve historique, CEF a atteint `running`, IPC et vue attachée en restant `hidden`, sans prendre le focus; les transitions rapides vers Navigateur puis Accueil gardaient `workspace_active=false` et `viewport_visible=false`, puis l’entrée Navigateur réutilisait le même PID. Le rapport couvre modes manuel/piloté, deux profils, popup, masquage, réduction/restauration, fermeture, persistance après relance et CLI JSON/code de sortie. Sur 323 sondages et 13 événements WinEvent, aucune frame Chromium autonome/éligible à la barre des tâches ni erreur du callback n’a été observée. La capture du [premier affichage réel](../../../../work/browser-prewarm-20261018-v17/manual-app-printwindow-1-screen.png) contient 43 200 pixels du fixture dans l’application; la capture [après relance](../../../../work/browser-prewarm-20261018-v17/relaunch-app-printwindow-1.png) confirme les pixels dans le HWND hébergé via `PrintWindow`. Les fermetures normales ont laissé sortir les processus fixture en 1,15 s et 1,45 s; `killed_pids` est vide.

Le smoke v16 a exposé une course : `Navigate` changeait l’écran sans demander une nouvelle frame egui, laissant parfois la présentation CEF visible sur Accueil. La commande demande maintenant un repaint, et v17 vérifie l’état masqué après la séquence rapide. Le probe de fenêtres vérifie l’ordre de création sur chaque lien d’ascendance pour empêcher l’adoption d’un processus après réutilisation de PID. Le rapport v13 avait attribué à tort puis arrêté un `vctip.exe` de Visual Studio à cause de cette réutilisation; les rapports finaux ont `killed_pids: []`. Le délai de démarrage/IPC est 90 s, la mesure visuelle demandée 10 s et la fermeture complète 30 s. Les pages de test sont en loopback; Flow, Google et une session utilisateur réelle n’ont pas été qualifiés.

## Régression des créations et relances Chromium

Le harnais Windows ciblé utilise le vrai Desktop, un profil synthétique, le projet canonique existant et le probe de HWND :

```powershell
node native/track-content-desktop/tests/browser-window-storm-smoke.mjs <exe-absolu> <dossier-de-rapport-neuf>
```

Ajouter `--baseline` uniquement pour relever les défauts d’un ancien bundle conservé. Les limites sont 32 processus descendants et quatre fenêtres Chrome autonomes visibles. Chaque helper local Outils/HyperFrames reçoit une panne après vérification de son parent, de son exécutable, de son heure de création et de sa configuration dans le profil synthétique. Le scénario vérifie la stabilité, le trajet Navigateur/HyperFrames/Accueil, quinze secondes sans relance et la fermeture après ces pannes. Il ne fabrique aucun résultat de sauvegarde web et ne qualifie pas la session authentifiée d’Outils web. La [comparaison du 25 octobre](../../../../memory/2026-10-25/chromium-window-creation-loop.md) rapporte l’ancien défaut reproduit et les 18 contrôles du correctif. Les événements des autres applications ne comptent pas dans le verdict.

## Partage de contexte local et backend technique — 28 octobre 2026

Le panneau de conversation **Agents** est retiré. L’ancienne préférence de panneau et `panel agents` restent acceptés pour compatibilité, mais routent vers **Accueil**. L’ancien champ de saisie et le bouton **Envoyer** ne sont plus des contrôles de l’interface.

Dans les vues de revue et du montage, **Partager cet instant** et **Partager cette sélection** produisent un dossier local sous `agent-context-shares/`, dans les données Desktop. Le dossier contient un `summary.md`, un `manifest.json` et, selon le partage, un `frame.png`. Après la création réussie, le presse-papiers reçoit uniquement des références à ces fichiers; l’utilisateur les colle lui-même dans son agent. Ces actions n’envoient ni message ni fichier et ne démarrent pas un agent.

Le backend technique d’événements et de correction reste disponible. `watch` consulte le journal local; `message` enregistre un événement `agent.message` et un avis dans la fenêtre. Ces opérations ne recréent pas l’ancien panneau de conversation. Pour écouter les événements :

```powershell
node $Control watch --agent-id codex
node $Control watch 0 --once
```

Les lignes JSON peuvent contenir `user.message`, `agent.message`, `state.changed`, `command.completed` et `session.opened/closed`. Conserver le dernier `event_id` pour reprendre. Les pages portent `next_event_id` et `has_more`, contiennent cent événements au plus, et l’attente native est bornée à trente secondes. La fermeture termine l’écoute; redécouvrir la session après relance. Le logiciel ne démarre pas automatiquement un modèle.

Pour enregistrer un événement `agent.message`, lancer `node $Control call <fichier.json>` avec une commande de ce type :

```json
{
  "agent_id": "codex",
  "command": {
    "action": "message",
    "text": "La recherche est terminée. Voici les références vérifiées.",
    "project_id": "project-id-exact",
    "reveal": true,
    "links": [{"label": "Consulter la référence", "url": "https://example.com/reference"}]
  }
}
```

Le projet et l’URL sont des exemples à remplacer. La commande ajoute un événement technique; elle ne transforme pas un partage local en envoi automatique. Les médias et rendus restent enregistrés par leurs commandes métier : un message ne crée pas un artefact ou une identité.

## Contrat de commande et reprise

Le helper prépare version, identifiant de demande et session, puis attend le reçu. Un appel direct `desktop command` doit fournir tous les champs du [schéma](../../schemas/desktop-command.v1.schema.json).

| Action | Paramètres |
|---|---|
| `navigate` | `destination`: écran, `module:<id>` ou `reference:<id>` du catalogue |
| `select_project` | `project_id` exact actif dans le registre canonique `project/` |
| `studio_reveal` | `project_id` exact du registre canonique, `view`: `design`, `frame`, `video`, `montage_video`, `timeline`, `text_audio` ou `text_audio_workbench`; `montage_video` ouvre l’éditeur narratif, `timeline` l’éditeur multipiste, les deux derniers alias ouvrent l’atelier **Texte & audio**; `design` ouvre la planche en modal à gauche sur `Frame sélectionnée`, `frame` ferme le modal; conserve les commentaires avant navigation et recharge le Studio |
| `studio_timeline` | `project_id`, `composition_id` exacts; `clip_id`, `playhead_us`, `zoom` et `start_seconds` facultatifs. `zoom` est un multiplicateur de vue compris entre `0.1×` et `1 000 000×`, puis borné selon la cadence de la composition. `1×` ajuste toute la durée; les valeurs inférieures affichent aussi la règle après la fin. La commande pilote la sélection et la fenêtre temporelle du montage déjà chargé du projet actif; elle ne modifie pas le contenu. Le curseur est aligné à l’image. |
| `panel` | `tab`: `browser`, `terminal`, `journal`, `ports`, `output`, `home`, `artifact-preview`, `media-viewer`; l’ancien alias `agents` ouvre `home` |
| `browser_navigate` | `url` HTTP/HTTPS; ouvre le navigateur en mode CDP |
| `browser_navigate_in_session` | `url` HTTP/HTTPS et `browser_session_id` exact; ouvre la page dans le profil CEF choisi |
| `browser_mode` | `controlled:true` pour CDP, `false` pour la connexion manuelle |
| `refresh` | Recharge projets, opérations et résultats |
| `message` | `text`, `project_id` facultatif, `links`, `reveal` |
| `input` | `expected_destination`, événement décrit ci-dessous |
| `snapshot` | PNG natif, chemin, dimensions et SHA-256 |

`expected_project_id` refuse la demande si le contexte a changé; `""` exige un contexte sans projet. `timeout_ms` vaut 15000 par défaut (1000–60000). Une commande expirée avant traitement ne s’exécute pas. La retransmission du même `request_id` et du même contenu retourne son reçu; un autre contenu est refusé. Une commande ancienne ne passe jamais à une nouvelle session. Le helper attend jusqu’au délai du reçu même si une frame lourde suspend temporairement le heartbeat; il ne rejoue jamais une commande commencée. À l’ouverture du Studio, `Frame sélectionnée` est la vue par défaut. `state.studio.view` reste `design` pendant que la planche est ouverte; `main_view` identifie l’écran en arrière-plan, `design_board_open` précise l’état du modal, et `design_board_columns` rapporte le maximum choisi (1, 6 ou 12; 6 par défaut). L’objet expose aussi le projet consulté, les identifiants de rendu/version/frame, la révision de planche et son état de validation.

Le reçu distingue `queued/running/completed/failed` et les heures de demande/début/fin. `completed` avec `disposition:deferred` indique une transition confiée au cycle GUI : vérifier `status` ou `browser cdp`. Une entrée rapporte `delivered_to_native_ui`; vérifier son effet. La capture ne réussit qu’après sauvegarde des pixels. Si l’action a eu lieu mais que son reçu n’a pas pu être écrit avant une interruption, relire reçu, événements et état avant de relancer une mutation. Une commande `running` n’est jamais rejouée automatiquement.

`node $Control cancel <request_id>` ou `desktop cancel <request_id>` annule une commande encore `queued`, avec reçu `cancelled`; une commande commencée conserve son résultat. Cela permet de libérer une file sans simuler une exécution.

## Contrôles natifs sans équivalent CLI

Lorsqu’une page de vérification de sécurité connue est détectée, Sites passe au mode manuel dans le même profil, sans CDP ni reprise automatique de la sélection. Le helper renvoie alors `BROWSER_MANUAL_HANDOFF` et une navigation B-roll peut retourner `human_verification_required`. Laisser l’humain terminer la vérification; reprendre explicitement le pilotage après son succès et redécouvrir les `target_id`, qui changent au redémarrage. Pour un CAPTCHA intégré à une page au titre ordinaire, demander le mode manuel avec `browser-mode manual`. Voir [le diagnostic et les limites](../sites-integration.md#vérification-humaine-et-captcha--15-octobre-2026).

Préférer la commande métier quand elle existe. Sinon, prendre `snapshot`, lire `state.destination/viewport`, puis utiliser `input`. Les coordonnées sont des **points egui**, à convertir depuis le PNG avec `pixels_per_point`; l’entrée reste dans cette fenêtre. Les pages embarquées se pilotent par CDP.

```json
{"command":{"action":"input","expected_destination":"home","event":{"type":"click","x":150,"y":310}}}
```

Coordonnées illustratives. Événements : `click` gauche, `pointer` avec `phase:move|down|up` pour glisser, `text` dans le champ ayant le focus, `key` avec nom de touche egui et `modifiers:{ctrl,shift,alt}`, `scroll` avec position et `delta_x/delta_y`. Les entrées sont séquencées sur les frames et refusées si la destination change. `conversation_controls` est un champ historique : le status courant ne renvoie plus les rectangles de champ et de bouton de l’ancien panneau Agents. Inspecter le status et la capture de l’écran courant avant toute entrée. Les confirmations métier gardent leurs contrats; une entrée injectée ne constitue pas un reçu d’approbation.

La capture décrit le framebuffer egui. Les fenêtres enfants CEF/WebView2 ont une capture CDP séparée. Les PNG natifs vont dans `Desktop/agent-snapshots` sans écraser de capture.

## Contrôle général du navigateur

```powershell
node $Control browser 'https://example.com/'
node $Control --window-session-id <desktop-session-id> broll-search pexels 'forest sunrise wide shot'
node $Control --window-session-id <desktop-session-id> --orientation horizontal broll-search pexels 'forest sunrise wide shot'
node $Control --window-session-id <desktop-session-id> --resolution 4k broll-search pexels 'forest sunrise wide shot'
node $Control --window-session-id <desktop-session-id> --resolution 4k broll-search pixabay 'forest sunrise wide shot'
node $Control targets chrome_sites
node $Control --limit 20 broll-results pixabay <target_id>
node $Control cdp .\cdp-request.json
node $Control screenshot chrome_sites 'C:\chemin\capture.png'
```

`broll-search` construit la route observée, cible le profil CEF **Recherche B-roll**, puis vérifie le chargement sur CDP pendant au plus 20 secondes. `page_load` vaut `loaded`, `challenge`, `login_required`, `not_found`, `navigation_rejected` ou `not_confirmed`; seul `loaded` confirme la page. `--window-session-id` désigne la fenêtre Track Content; `--browser-profile` désigne le profil navigateur et vaut `Recherche B-roll` par défaut. L’outil échoue si le catalogue ou le profil manque; il ne retombe jamais sur **Personnel**. Sources : Pexels et Pixabay vidéo, Mixkit vidéo, Coverr vidéo, Openverse image. Le paramètre d’orientation Pexels a été observé en paysage (`orientation=landscape`); le 4K a été observé sur Pexels (`resolution_name=4K`) et Pixabay (`resolution_4k=1`). Le helper accepte aussi vertical et carré sur Pexels, à confirmer par clic dans le site. Les autres filtres se règlent dans la page. Mixkit doit être ouvert par sa route discover `/free-stock-video/discover/<slug>/`, obtenue par son formulaire; `/search/?s=` en accès direct renvoie une 404.

`broll-results <site> [target_id]` lit jusqu’à 30 cartes par défaut, déjà présentes dans les résultats Pexels, Pixabay, Mixkit ou Coverr. `--limit` accepte 1 à 50 éléments. La sortie donne titre, lien, vignette, aperçu et texte visible; elle relève les indices sponsorisé, premium et IA que la carte expose. Pour éviter une mauvaise page quand plusieurs recherches d’un site sont ouvertes, reprendre le `target_id` depuis `targets chrome_sites`. Le helper n’ouvre pas de fiches, ne télécharge pas et ne remplace pas la vérification de licence. Si `broll-search` renvoie `challenge`, laisser l’utilisateur agir dans le navigateur intégré puis reprendre `targets`/`broll-results`; ne pas automatiser le défi.

```json
{"surface":"chrome_sites","method":"Runtime.evaluate","params":{"expression":"document.title","returnByValue":true}}
```

`browser cdp` découvre `chrome_sites`, `tools`, `editing_studio`, `hyperframes_studio`. Ouvrir la surface; si plusieurs pages existent, fournir le `target_id` retourné par `targets`. Le helper vérifie l’endpoint loopback et expose les méthodes CDP : DOM, saisie, clics, JavaScript, réseau, navigation, captures. Aucune allowlist de domaines ou approbation CDP distincte. Le mode manuel utilise le même profil sans CDP; revenir à `browser-mode controlled` après connexion. Cela ne prouve pas une authentification Google.

`sites open <provider>` utilise désormais le canal de la fenêtre ouverte, même depuis un autre écran. Son reçu `queued_for_desktop` ne signifie pas que la page est déjà affichée.

## Recettes de travail préparées

Pour remettre une proposition vidéo, préparer les frames et les MP4 dans le dossier canonique, puis lancer `video.studio-review-publish` avec le manifeste documenté dans [le guide vidéo](../../../../tools/video-production/README.md#dépôt-de-revue-dans-le-studio-ouvert). Chaque scène comporte exactement douze images distinctes, numérotées de 1 à 12; une nouvelle version de la même frame ne compte pas dans ce nombre. Le dépôt produit des révisions et des reçus durables; `studio <project-id> design|video` affiche les résultats dans la session ouverte. Le logiciel relit les publications pendant son ouverture. La décision de validation de planche reste un geste utilisateur dans le Studio.

| Demande | Parcours |
|---|---|
| Blocage | `status` → captures native/CDP → diagnostic → précontrôle de l’outil → correction → `refresh` → retour vérifié |
| B-roll | [Méthode et scripts médias](../../../../memory/agents/10-recherche-medias-broll.md), `sites preflight/submit/task`, CDP; `video.media-research-review` et `video.media-research-gallery` |
| Motion design | [Méthode commune](../../../../.agents/skills/motion-design/SKILL.md), `motion catalog/show/validate/export`, moteur `video.canvas-webcodecs-manifest-render`, présentation dans le Studio |
| Templates | `editing-studio template list/apply` pour les macros quiz/titre natives; `motion templates catalog/show/validate/export/recipe` pour le catalogue motion design |
| Effets sonores | Cues par scène dans la recette, `tool audio`, scripts et écoute existants, retour sur les choix à valider |
| Nouvelle fonction | Modules propriétaires, contrôles sous scheduler, reconstruction dans le même dépôt, relance pour charger le nouveau code |

Les autorités métier restent [l’index agent](INDEX.md), [le catalogue de parité](../tool-parity.md) et [le guide des scripts](../../../../tools/video-production/README.md). Le pilotage de fenêtre ne rend pas opérationnel un adaptateur absent. Aucun achat ou crédit payant n’est déclenché.
