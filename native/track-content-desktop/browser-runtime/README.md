# Composant navigateur Windows

CEF 154.0.34 / Chromium 154.0.8037.98, Windows x64, bindings Rust publics `cef` 154.5.0. L’atelier reste en Rust/egui. Navigateur, Outils web et HyperFrames Studio utilisent des surfaces CEF avec des profils distincts; le lecteur du Studio de montage conserve WebView2. Sites utilise l’interface Chrome normale créée par ce composant CEF, hébergée dans son propre conteneur enfant Win32 dans le dock.

## Construire

Depuis le dépôt existant :

```powershell
node native/track-content-desktop/browser-runtime/build.mjs
```

Le constructeur vérifie le SDK public, puis prend le bail partagé Cargo (4 096 Mio, deux threads). `--incremental` réutilise le SDK préparé et les dépendances hors ligne avec 1 536 Mio et un thread. Le verrou `native:cef-window-check` évite d’installer le runtime pendant une vérification GUI. MSVC, CMake et Ninja des Visual Studio Build Tools sont requis. Le cache généré `.tmp/cef` évite la limite de longueur de chemin MSVC; ce n’est pas une copie du dépôt. Les fichiers identiques du runtime sont conservés.

Pour le runtime navigateur avec H.264/AAC, `--cef-sdk-dir <dossier>` accepte uniquement le SDK CEF minimal temporaire sous `.tmp/cef-codecs-20261021/build/`. Le constructeur contrôle l’archive CEF/Chromium exacte et les `args.gn` (`proprietary_codecs=true`, `ffmpeg_branding="Chrome"`) avant de compiler le helper. Associer cette option à `--output-dir <dossier>` pour préparer un runtime isolé sous `target/agent-updates/`, puis l’assembler avec `packaging/Build-AgentUpdate.mjs --runtime-dir <dossier>`. Pour garder les artefacts Cargo propres à cette opération, `--cargo-target-dir T:\cef-helper-target` place aussi le cache dans le dossier temporaire Chromium; il sera nettoyé à la fin. Le manifeste du runtime consigne l’archive et les options codecs; l’application, les assembleurs Desktop et agent-update les valident avant usage ou publication.

La sortie est `../runtime/cef/154.0.34` : bootstrap CEF renommé `track-content-browser.exe`, DLL applicative du même nom, bibliothèques Chromium, locales et `runtime.json` avec versions et empreintes. Le constructeur ne ferme aucune application pour remplacer un fichier chargé. Il prépare chaque fichier puis publie son remplacement atomiquement; cela préserve les anciens fichiers que des bundles versionnés peuvent encore partager par hard link. L’assembleur Desktop recopie le runtime dans chaque bundle, sans hard link vers l’arbre de développement ni les caches de compilation. La signature et la distribution restent à qualifier.

## Responsabilités

- `host.rs` : initialisation et boucle CEF, création et sélection de jusqu’à 32 pages, navigation, dimensions en DIPs, visibilité, fenêtres popup et fermeture. Une seule page est visible dans le rectangle; les popups deviennent des pages du même panneau. Fermer la dernière page la remplace par `about:blank`. Les commandes d’import sont acceptées uniquement sur `chrome://bookmarks/`, sérialisées dans le gestionnaire et utilisent l’API native de favoris Chromium.
- `native_chrome.rs` : profil global fixé à `Default` malgré `profile.last_used`, commandes Chrome natives et première activation de sa barre de favoris. Le choix d’affichage ultérieur reste celui de Chromium et de l’utilisateur.
- `native_window_guard.rs` : garde sur le thread CEF avant la création Win32, propriétaire Desktop dès la naissance et affichage interdit avant validation du conteneur. Les menus et dialogues possédés gardent leur cycle Chromium natif.
- `native_commands.rs` : nouveaux onglets/fenêtres, gestionnaires et sélection de page routés vers le rail Desktop et le profil source; les commandes de détachement, navigation privée et cadre plein écran sont indisponibles.
- `native_viewport.rs` : conteneur enfant CEF, contrôle PID/parent/DPI, découpe physique des onglets horizontaux Chrome et placement sur le thread UI CEF. Seule une fenêtre créée par ce composant est rattachée à son propre conteneur.
- `page_targets.rs` : en mode piloté uniquement, associe chaque page admise à son `targetId` DevTools par l’observateur interne CEF. Le contrôleur utilise l’identifiant exact de la page sélectionnée; ni son URL ni `document.visibilityState` ne déterminent son identité. Les identifiants sont renouvelés après redémarrage et ne sont pas persistés.
- `native_metrics.rs` : lecture Windows UI Automation en arrière-plan des dimensions réelles de `ToolbarView` et de la présence de `BookmarkBarView`; mesures du renderer pour popups et plein écran. Aucun décalage de toolbar n’est codé en dur.
- `placement.rs` : validation du HWND enfant et conversion DIP/pixels; position et taille appliquées ensemble sur le thread UI CEF. Le shell ne repositionne plus cette fenêtre en parallèle.
- `ipc.rs` : liaison loopback privée authentifiée par jeton aléatoire; commandes conservées jusqu’à l’initialisation CEF.
- `protocol.rs` : contrat JSON borné partagé avec `sites/flow_browser/embed.rs`; commandes et événements identifient la page, et les métadonnées transmettent titre, adresse et sélection. La restauration envoie les adresses dans des commandes séparées afin de respecter la limite de message; les événements trop grands sont ignorés sans fermer la connexion.
- `lib.rs` : export `RunWinMain` appelé par le bootstrap officiel, qui fournit le sandbox.

Le composant a un profil persistant propre. Le mode de connexion manuelle ne publie pas CDP. « Activer les médias » ferme normalement puis rouvre le même profil avec CDP loopback pour la sélection et l’import natifs. Cette transition conserve les pages et la sélection en restaurant leurs adresses, mais le redémarrage CEF ne conserve pas l’historique arrière/avant ni l’état JavaScript des pages. Les popups conservent leur relation JavaScript avec la page d’origine et restent dans le panneau.

Les champs éditables, le focus, l’IME et les commandes de presse-papiers passent par le BrowserView natif de CEF; aucun script ne simule la frappe ou ne remplace le presse-papiers. Le fonctionnement doit être confirmé dans la fenêtre. Aucun transfert de cookies depuis Chrome/Codex, aucun changement de User-Agent, aucun contournement du sandbox et aucun rattachement `SetParent` d’une fenêtre Chrome existante.

Le Chrome runtime CEF expose un sous-ensemble de capacités d’extensions et les pages `chrome://extensions/` et `chrome://bookmarks/` sont routées dans la vue intégrée. `chrome.bookmarks` et `chrome.bookmarkManagerPrivate` ont été vérifiés sur le gestionnaire M154 du runtime installé; un test isolé a créé, relu puis supprimé un favori via `chrome.bookmarks`. La migration Desktop a ensuite transféré et repris une liste synthétique sans doublons, puis le lecteur a reconnu une suppression et un arbre persistant vide au contrôle suivant. Le cache représente le dernier fichier Chromium enregistré; il ne prétend pas lire un changement qui n’a pas encore atteint `Default/Bookmarks`. Cela ne qualifie pas les extensions tierces ni leurs API générales. Les extensions V8 CEF (`CefRegisterExtension`) constituent une API distincte; leur prise en charge est dépréciée dans M154.

Le dock n’ajoute pas de barre de favoris egui. Le gestionnaire Chromium natif reste accessible via `chrome://bookmarks/`, et le module Desktop synchronise son fichier persistant pour le diagnostic.

La configuration M154 borne la barrière native de démarrage `ImprovedStartupBestEffortDelay` à cinq secondes avec ses paramètres publics. CEF possède sa boucle et ses pages, donc les attentes de session/onglets Chrome ne s’appliquent pas ici. Cela laisse l’écrivain Chromium `BEST_EFFORT` enregistrer les favoris pendant l’exécution; Track Content ne remplace pas cet écrivain. L’essai live observe les mutations sur disque après environ 2,5 secondes, puis la synchronisation périodique. Voir [les résultats et sources exacts](../../../design/native-desktop-mockups/cef-native-bookmark-bar-2026-10-13/validation/README.md).

Le chemin `SetAsChild`, comme le chemin CEF Views avec toolbar explicite, crée un navigateur de type popup qui ne possède pas `BookmarkBarView` dans Chromium 154. Le composant crée donc une interface Chrome de type normal avec `CefWindowInfo.parent_window` nul. Depuis le 17 octobre, cette fenêtre est créée cachée, possédée par Desktop et protégée avant `WM_NCCREATE`; elle ne devient visible qu’après son placement dans le conteneur vérifié. Le type de navigateur normal, les callbacks CEF et le profil restent conservés. La barre d’adresse, l’étoile, les favoris, les dossiers, les menus et leur débordement sont ceux de Chromium. Le conteneur masque physiquement les onglets horizontaux; le rail de pages du dock reste l’accès aux pages. La correction du 13 octobre supprime la bande grise que la découpe par région de fenêtre laissait visible.

## Qualification

Le contrat hôte/composant est le protocole **6**. Il porte les politiques de navigation/téléchargement propres aux surfaces locales, l’exécution JavaScript ciblée et les événements de navigation/téléchargement. Le masquage par région appartient exclusivement à `TrackContent.CefNativeViewport`; ne pas appliquer une région vide au HWND Chrome, dont Chromium possède le cycle de composition. La phase `visible` confirme l’état natif, pas la peinture des pixels. Pour qualifier une disparition de contenu, capturer le viewport réellement affiché sur l’écran sans `PrintWindow` ni capture CDP, puis contrôler séparément le document du `targetId` sélectionné. Plusieurs documents peuvent annoncer `visible`; cela n’autorise jamais un changement de cible implicite.

La compilation ne valide ni la connexion Google, ni les extensions, ni la saisie/copie dans la fenêtre réelle. Google peut refuser CEF : [aide officielle](https://support.google.com/accounts/answer/7675428?hl=en-US). L’état CLI distingue la présence des fichiers du runtime, la création d’un HWND enfant et les usages réellement vérifiés.

Architecture, captures et limites : [Sites et médias](../docs/sites-integration.md), [maquette et comparaison](../../../design/native-desktop-mockups/sites-browser-2026-10-09/README.md).

Le contrôle réutilisable du cycle Windows, avec deux profils synthétiques, popups, changements de mode et relance, est décrit dans [le contrat live](../docs/agent-first/live-control.md#contrôle-du-cycle-de-fenêtres-cef). Ses fixtures ne qualifient aucune connexion Google réelle ni tous les menus natifs.
