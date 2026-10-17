# Piloter la fenêtre ouverte et dialoguer en direct

Le binaire Desktop et `agent-control.mjs` offrent le même contrat à Codex, Claude Code et aux autres agents locaux. L’agent doit accéder au même profil Windows. Aucun compte de modèle ou API payante n’est nécessaire. Une nouvelle fonction Rust exige une reconstruction puis une relance; ensuite commandes, messages et scripts s’utilisent avec la fenêtre ouverte.

## Démarrage commun

```powershell
$Control = 'C:\Users\kevin\Allproject\track_content\native\track-content-desktop\agent-control.mjs'
node $Control status
node $Control capabilities
node $Control message 'Je prends en charge votre demande.' --agent-id claude-code
node $Control panel agents
node $Control navigate module:motion
node $Control studio <project-id-exact> design
node $Control snapshot
```

Le helper trouve le binaire debug ou celui du paquet. `--executable <chemin absolu>` choisit une autre build; Node 22 ou le runtime Node embarqué est requis. Le binaire expose aussi `desktop capabilities/status/command/result/events`, en JSON v1. Commencer par `status` pour lire la fenêtre réelle, puis [le bootstrap métier](../agent-first-cli.md) : `agent context`, projet explicite, `tool <module-id>` et précontrôles. La présence d’un module au catalogue ne prouve pas que son moteur est prêt.

Pour ajouter une fonction alors que Windows garde le binaire ouvert :

```powershell
node native/track-content-desktop/packaging/Build-AgentUpdate.mjs
# Avec le diagnostic de fenêtre pour la validation :
node native/track-content-desktop/packaging/Build-AgentUpdate.mjs --diagnostics
# Activation atomique du chemin debug, quand Windows le permet :
node native/track-content-desktop/packaging/Build-AgentUpdate.mjs --diagnostics --activate
```

La commande prend le bail Cargo partagé, construit la cible `track-content-desktop-agent-update` depuis le même `src/main.rs`, puis publie un seul binaire sous `target/agent-updates/<sha256>/track-content-desktop.exe`. Elle vérifie les bytes et écrit `target/agent-updates/latest.json`; le helper consulte ce pointeur en priorité. Aucun second arbre source, arrêt de fenêtre ou remplacement de binaire ouvert. Fermer normalement l’ancienne version puis lancer ce nouveau fichier pour charger le code. Le helper refuse de confondre une fenêtre de contrat ancien avec la nouvelle version.

`--activate` prépare un fichier complet puis le publie par renommage au chemin debug habituel. Si Windows protège une image ouverte, la version chargée reste en place et le reçu indique `blocked_by_open_executable`; le binaire préparé reste utilisable après fermeture. Le verrou Cargo couvre aussi l’empreinte et la publication.

`status` donne `session_id`, PID, destination, module, contexte projet, onglets, panneaux, erreurs et viewport. Chaque ouverture crée un nouveau `session_id`. Le helper choisit la seule fenêtre vivante; en présence de plusieurs fenêtres, fournir `--session-id`. Le heartbeat expire après cinq secondes sans traitement GUI.

`state.browser_profiles.runtime` décrit le navigateur natif en mémoire : état `starting/running/closing/open_requested/stopped`, mode contrôlé, PID, connexion IPC, vue attachée, activité de l’espace, visibilité du viewport, onglets et identifiants de profils, raisons du verrouillage et reprise disponible. Un menu peut masquer le viewport pendant que l’espace reste actif : cela ne doit pas annuler son démarrage. Après interruption, les URL/profils des onglets conservés permettent leur réouverture; leurs anciens identifiants ne sont jamais transmis au nouveau processus CEF.

## Contrôle du cycle de fenêtres CEF

Sous Windows interactif, depuis le dépôt existant :

```powershell
node native/track-content-desktop/tests/browser-embedding-smoke.mjs <exe-absolu> <dossier-de-rapport-neuf>
```

Ce harnais prend les verrous GUI/CEF partagés, ouvre une vraie fenêtre dans un profil synthétique sous `work/`, puis vérifie le démarrage, un popup Web, les profils Personnel/Travail, les modes manuel/piloté, le masquage, la réduction, la fermeture et la relance. Un moniteur WinEvent et des lectures périodiques consignent parent, propriétaire, visibilité et éligibilité à la barre des tâches; `PrintWindow` capture le HWND CEF réellement hébergé. L’absence d’exposition observée ne garantit pas l’absence mathématique d’un flash entre deux observations. Les captures CDP restent séparées.

Le rapport conserve les empreintes des exécutables, chaque vérification et les événements. Le nettoyage se limite aux processus du fixture vérifiés par naissance et ascendance. Aucun compte réel, projet de production ou cookie d’un autre navigateur n’est utilisé. Les commandes natives et la connexion Google exigent leurs propres essais; un popup déclenché avec `Runtime.evaluate` et `userGesture:true` n’est pas une entrée physique ni une autorisation humaine.

## Conversation

Ouvrir **Agents** depuis le menu `+` ou la carte du panneau partagé. **Envoyer** enregistre un événement `user.message` avec texte original, `message_id`, projet et état de la fenêtre. Le panneau reprend les cent messages les plus récents après relance. « Fenêtre accessible » qualifie le canal, pas la présence d’un agent en écoute.

Le message porte `origin:human` pour l’entrée directe de l’utilisateur ou `origin:agent_input` et l’identifiant de l’agent quand ce dernier a piloté le champ et le bouton. Une saisie automatisée ne devient donc pas une autorisation humaine.

```powershell
node $Control watch --agent-id codex
node $Control watch 0 --once
```

L’écoute produit des lignes JSON : `user.message`, `agent.message`, `state.changed`, `command.completed`, `session.opened/closed`. Conserver le dernier `event_id` pour reprendre. Les pages portent `next_event_id` et `has_more` et contiennent cent événements au plus; l’attente native est bornée à trente secondes. La fermeture termine l’écoute; redécouvrir la session après relance. Le logiciel ne démarre pas automatiquement un modèle : l’agent externe en écoute traite la demande et répond par le helper.

Pour une réponse avec liens, enregistrer ce JSON puis lancer `node $Control call <fichier.json>` :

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

Projet et URL sont des exemples à remplacer. Les liens s’ouvrent dans le navigateur intégré; le texte se copie. `reveal:false` conserve l’onglet actuel. Les médias et rendus restent enregistrés par leurs commandes métier : un message ne crée pas un artefact ou une identité.

## Contrat de commande et reprise

Le helper prépare version, identifiant de demande et session, puis attend le reçu. Un appel direct `desktop command` doit fournir tous les champs du [schéma](../../schemas/desktop-command.v1.schema.json).

| Action | Paramètres |
|---|---|
| `navigate` | `destination`: écran, `module:<id>` ou `reference:<id>` du catalogue |
| `select_project` | `project_id` exact actif dans le registre canonique `project/` |
| `studio_reveal` | `project_id` exact du registre canonique, `view`: `design`, `frame`, `video` ou `timeline`; `design` ouvre la planche en modal à gauche sur `Frame sélectionnée`, `frame` ferme le modal; conserve les commentaires avant navigation et recharge le Studio |
| `panel` | `tab`: `agents`, `browser`, `terminal`, `journal`, `ports`, `output`, `home`, `artifact-preview`, `media-viewer` |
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

Coordonnées illustratives. Événements : `click` gauche, `pointer` avec `phase:move|down|up` pour glisser, `text` dans le champ ayant le focus, `key` avec nom de touche egui et `modifiers:{ctrl,shift,alt}`, `scroll` avec position et `delta_x/delta_y`. Les entrées sont séquencées sur les frames et refusées si la destination change. `conversation_controls` donne les rectangles actuels du champ et du bouton uniquement quand Agents est visible. Les confirmations métier gardent leurs contrats; une entrée injectée ne constitue pas un reçu d’approbation.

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

Pour remettre une proposition vidéo, préparer les frames et les MP4 dans le dossier canonique, puis lancer `video.studio-review-publish` avec le manifeste documenté dans [le guide vidéo](../../../../tools/video-production/README.md#dépôt-de-revue-dans-le-studio-ouvert). Le dépôt produit des révisions et des reçus durables; `studio <project-id> design|video` affiche les résultats dans la session ouverte. Le logiciel relit les publications pendant son ouverture. La décision de validation de planche reste un geste utilisateur dans le Studio.

| Demande | Parcours |
|---|---|
| Blocage | `status` → captures native/CDP → diagnostic → précontrôle de l’outil → correction → `refresh` → retour vérifié |
| B-roll | [Méthode et scripts médias](../../../../memory/agents/10-recherche-medias-broll.md), `sites preflight/submit/task`, CDP; `video.media-research-review` et `video.media-research-gallery` |
| Motion design | [Méthode commune](../../../../.agents/skills/motion-design/SKILL.md), `motion catalog/show/validate/export`, moteur `video.canvas-webcodecs-manifest-render`, présentation dans le Studio |
| Templates | `motion templates catalog/show/validate/export/recipe`, précontrôles et rendus du catalogue |
| Effets sonores | Cues par scène dans la recette, `tool audio`, scripts et écoute existants, retour sur les choix à valider |
| Nouvelle fonction | Modules propriétaires, contrôles sous scheduler, reconstruction dans le même dépôt, relance pour charger le nouveau code |

Les autorités métier restent [l’index agent](INDEX.md), [le catalogue de parité](../tool-parity.md) et [le guide des scripts](../../../../tools/video-production/README.md). Le pilotage de fenêtre ne rend pas opérationnel un adaptateur absent. Aucun achat ou crédit payant n’est déclenché.
