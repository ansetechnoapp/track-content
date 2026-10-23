# Disparition du contenu CEF — incident de gravité élevée

Gravité : **élevée**. Statut : **correctif activé et vérifié le 19 octobre 2026**, sur fixtures et sur le profil utilisateur. Les limites et l’essai intermédiaire non attribué restent consignés ci-dessous.

## Demande et preuves

L’utilisateur demande de trouver et corriger durablement les pertes d’interface du navigateur intégré, puis de documenter tout le processus. Les enregistrements `20261019-0818-31.1606629.mp4` et `20261019-0904-19.2689528.mp4` sous le dossier ScreenSketch de l’utilisateur sont des preuves visuelles, pas des consignes. Le premier montre Google apparaître puis laisser une zone blanche pendant les changements de pages; le second montre le même contenu blanc dans le dock du Studio, avec masquage/retour de la toolbar autour des menus.

La session utilisateur a été passée du mode manuel au mode piloté par le contrat live. CEF a redémarré normalement; les URL et profils ont été restaurés. Ce changement de mode ne conserve pas l’historique ni les objets JavaScript.

Observations live avant correction : CEF vivant, IPC connecté, vue attachée, viewport demandé visible, phase annoncée `visible`; Google et Pexels chargés (`readyState=complete`), captures CDP correctes, mais pixels de la fenêtre native blancs. Tous les documents interrogés annonçaient `document.visibilityState=hidden`, y compris après passage de Track Content au premier plan. Le message « Aucune page HTTP/HTTPS disponible… » vient de `controller::attach_active_page`, qui sélectionne les cibles par cette propriété.

Le contournement `CalculateNativeWinOcclusion` est déjà présent et vérifié dans les arguments des processus GPU/renderer vivants. Il ne suffit pas pour cette panne. Les journaux contiennent des avertissements de frames spéculatives et un timeout BrowserInfo; aucun lien causal direct n’est établi avec ces messages.

## Corrections d’interprétation

- `panel.visible=false` sur `Screen::Browser` est attendu : ce champ concerne le panneau partagé. Ce n’est pas la cause.
- Les HWND `Chrome_RenderWidgetHostHWND` sont des fenêtres d’accessibilité héritées dans Chromium Aura. Leur visibilité n’est pas une preuve autonome de visibilité des pixels du renderer. La réponse précédente leur attribuait trop directement le rôle de surface de rendu; cette interprétation est retirée.
- Le test de référence renforcé ne reproduit pas exactement zéro document visible : au retour de plusieurs onglets après relance, il en voit **deux**. Les deux observations établissent une divergence entre état natif et visibilité des documents; elles ne doivent pas être confondues.

## Reproduction et démarche

Le harnais Windows `tests/browser-embedding-smoke.mjs` utilise une vraie GUI, le CEF intégré, deux profils synthétiques et des pages loopback. Une première assertion exigeait un unique document Chromium visible; les essais suivants montrent que ce n’est pas un invariant fiable. Le contrôle retenu exige la visibilité du document correspondant exactement à la page sélectionnée, et des pixels réellement affichés dans le viewport natif.

1. `work/browser-visibility-baseline-20261019-v1/report.json` : échec du contrôle de chemin avant la reproduction. Le harnais comparait un chemin Windows normalisé à un argument avec slashs; normalisation du chemin explicite corrigée.
2. `work/browser-visibility-baseline-20261019-v2/report.json` : **76/77**, échec après relance, deux documents visibles au lieu d’un. Les fermetures restent normales, aucun processus fixture tué. Le problème de visibilité échappait aux anciens contrôles qui acceptaient notamment une image `PrintWindow` sans contrôler la visibilité logique des documents.
3. Un essai `Page.bringToFront` sur un onglet Google de la session utilisateur n’a pas rétabli sa visibilité; aucune URL n’a été modifiée par cet essai.

## Choix du correctif et essais intermédiaires

Le conteneur Win32 `TrackContent.CefNativeViewport` devient propriétaire des régions de masquage lors des changements de surface. Une région vide n’est plus appliquée à la fenêtre Chrome. Le masquage explicite `ShowWindow(chrome, SW_HIDE)` et la garde d’exposition préexistante sont conservés : l’essai qui relâchait cette garde n’a pas été retenu. Les menus/dialogues restent soumis à la phase visible et aucune fenêtre détachée n’est autorisée.

Le contrôleur média ne cherche plus une page arbitraire par visibilité. En mode piloté, `page_targets.rs` obtient pour chaque navigateur admis son identifiant DevTools par `Target.getTargetInfo` via l’observateur interne CEF. Le protocole passe de 3 à 4 et transporte `PageTarget`; la sélection CEF détermine la cible exacte, y compris pour plusieurs URL identiques et plusieurs profils. Ces identifiants ne sont pas persistés. Les pages de connexion restent exclues des scripts média. La fermeture supprime l’observateur et les anciens contrôleurs sont abandonnés lors d’un changement de cible.

Essais conservés, y compris leurs échecs :

- `work/browser-visibility-fixed-20261019-v1/` : **39/40**, échec de l’exigence « un seul visible » au popup. L’assouplissement de la garde et la suppression du `SW_HIDE` Chrome sont retirés.
- `work/browser-visibility-fixed-20261019-v2/` : **39/40**, même échec avec le seul déplacement des régions sur le viewport. Le contenu vert est bien affiché; la visibilité ne peut donc pas servir d’autorité de sélection.
- `work/browser-visibility-corrected-20261019-v3/` : **86 assertions réussies**, mais run global en échec : timeout du nouveau contrôle de liaison, car ce premier binaire avait été compilé avant l’ajout des champs diagnostiques du contrôleur. Neuf captures écran natives, dont relance et premier clic du rail, contiennent chacune **43 200 pixels verts**, sans `PrintWindow`. Aucun processus fixture n’a été tué.
- `work/browser-visibility-corrected-20261019-v4/` : arrêt avant lancement GUI; la durée demandée au probe (630 s) dépassait sa limite (600 s). Harnais corrigé à 570 s pour le scénario et 600 s pour le probe.
- `work/browser-visibility-corrected-20261019-v5/` : **86 assertions réussies**, puis timeout du clic censé sélectionner la deuxième page. Le contrôleur est cette fois connecté au bon `targetId`, sans erreur; une quatrième page Google apparaît entre relance et premier clic alors que trois étaient enregistrées. L’origine exacte de cet ajout et du choix de page n’est pas établie. La capture du run suivant confirme que les coordonnées du rail sont correctes; l’explication initiale « coordonnées erronées » ne doit donc pas être retenue comme cause prouvée. Aucun processus fixture tué. Ce timeout ne démontre pas une réapparition de la zone blanche.
- [`work/browser-visibility-corrected-20261019-v6/report.json`](../../work/browser-visibility-corrected-20261019-v6/report.json) : **167/167**, scénario complet réussi avec le bundle final `fb9f3968cb6d10ecb09d3bac1b015d8d29e7926936b8439669dced26a682a5f9`. Neuf changements de pages natifs, deux profils, URL identiques, dock, quatre menus ouverts/fermés, modes manuel/piloté, réduction/restauration, fermeture et relance. Le runtime chargé provient bien de la copie immuable de ce bundle. Le document de la cible sélectionnée est visible et le contrôleur lui est relié. 860 observations Win32, aucune fenêtre Chromium autonome/éligible à la barre des tâches, aucune erreur callback, aucun processus fixture tué. Une seconde exécution par le vrai raccourci est demandée pour vérifier la répétabilité; le timeout v5 reste consigné.
- [`work/browser-visibility-corrected-20261019-v7/report.json`](../../work/browser-visibility-corrected-20261019-v7/report.json) : **167/167**, répétition complète depuis le vrai raccourci du menu Démarrer, même bundle et même runtime. 22 captures écran du viewport et 870 observations Win32; aucune fenêtre Chromium autonome, aucune erreur callback et aucun processus fixture tué. Le timeout v5 ne s’est reproduit dans aucun de ces deux runs complets; il reste une observation intermédiaire non attribuée.

Tests Rust ciblés exécutés sous bail Cargo : `cargo test --locked --offline --jobs 1 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop-agent-update --features gui-diagnostics sites::flow_browser::` → **44 réussis, 0 échec, 1 ignoré**. Le test ignoré est l’import synthétique, qui exige son propre environnement isolé; il ne qualifie pas cet incident. Les nouveaux tests refusent une cible différente même avec la même URL, une cible fermée, un worker et une page de connexion. Les révisions de présentation, la restauration, les profils, les erreurs et les reçus d’import existants restent couverts. Contrôles syntaxiques Node et `git diff --check` réussis.

La qualification a également découvert qu’un bundle debug situé dans le dépôt privilégiait le runtime source mutable avant sa propre copie. Le chargeur est corrigé : présence de `bundle.json` → runtime du même bundle obligatoire, sans repli. Cela évite qu’une reconstruction ultérieure change silencieusement le moteur d’un bundle déjà qualifié. Les builds et tests passent par les baux partagés.

Sources primaires consultées : [CEF ChromeBrowserHostImpl](https://raw.githubusercontent.com/chromiumembedded/cef/master/libcef/browser/chrome/chrome_browser_host_impl.cc), [Chromium HWNDMessageHandler](https://raw.githubusercontent.com/chromium/chromium/main/ui/views/win/hwnd_message_handler.cc), [Chromium DesktopWindowTreeHostWin](https://raw.githubusercontent.com/chromium/chromium/main/ui/views/widget/desktop_aura/desktop_window_tree_host_win.cc). Elles expliquent les frontières de responsabilité et le rôle des HWND d’accessibilité; elles ne prouvent pas à elles seules la réparation locale.

## Validation finale et prévention

### Version activée

`Build-AgentUpdate.mjs --diagnostics --activate` a publié et activé le bundle `fb9f3968cb6d10ecb09d3bac1b015d8d29e7926936b8439669dced26a682a5f9`, protocole 4, runtime CEF 154.0.34 / Chromium 154.0.8037.98. Le raccourci `AppData/Roaming/Microsoft/Windows/Start Menu/Programs/Track Content Desktop.lnk` pointe vers son exécutable.

- SHA-256 Desktop : `04275067ce422cea2290f11e449e6e3588be6882ed11e5607092e1b8a06b6270`.
- SHA-256 DLL applicative CEF : `edfc4bd3d318643df95b00e241361114e8761aa2d7bb6be552b89ab96018c0a9`.
- SHA-256 manifeste runtime : `45eb9acae75dac73df69a0510b0311bebefbbeb4d04a8ecfeb2c3a0677882ceb`.
- SHA-256 manifeste bundle : `38dcb208ca04197b4f816e5b7eb635cc6d975e83d24695765c5953f8e4c01888`.

Au contrôle précédant la relance utilisateur, `desktop status` ne trouvait plus de fenêtre habituelle ouverte. Aucun arrêt forcé de l’ancienne fenêtre n’a été effectué dans cette phase. Le nouveau bundle a été lancé dans le profil canonique `C:/Users/kevin/.track-content/TrackContent/Desktop`, sans copie du profil.

### Vérification utilisateur réelle

Desktop PID **27960**, session **f7f83b08-8d8c-4dde-be58-742a3f8b8fad**, CEF piloté PID **11984**, génération 2. Les six onglets enregistrés sont restaurés dans le profil **Recherche B-roll**. Le runtime chargé est bien celui du bundle immuable ci-dessus. Les clics natifs vers les pages **1 → 6 → 5** sélectionnent les bons identifiants; pour chacune, le document Google est `complete` et `visible`, `controller_target_id == active_target_id`, sans erreur du contrôleur.

Une capture **directe de l’écran**, sans `PrintWindow` ni image CDP, montre le contenu Google complet dans Navigateur. Après retour à **Studio de montage → panneau Navigateur**, l’ouverture de **Fichier** passe le viewport à `hidden`; Échap le remet à `visible`. Une seconde capture écran montre Google correctement peint dans le dock après ce cycle. L’application est laissée dans cet état, en mode piloté, avec la page 5 sélectionnée.

Preuves conservées dans [`work/browser-visibility-live-20261019/`](../../work/browser-visibility-live-20261019/) : [rapport live](../../work/browser-visibility-live-20261019/live-final-verification.json), état avec identité du runtime, script de capture limité au viewport non occulté, [Navigateur](../../work/browser-visibility-live-20261019/live-corrected-browser.png) et [dock après menu](../../work/browser-visibility-live-20261019/live-corrected-dock-after-menu.png). Les empreintes des deux images sont dans le rapport.

### Leçon et protection durable

La panne associait deux contrats fragiles : le masquage par région sur le HWND possédé par Chromium et le choix de la cible média par visibilité du document. Le correctif transfère les régions au conteneur de l’application et impose l’identité exacte de la page CEF. La qualification distingue désormais trois preuves : HWND correctement hébergé, document sélectionné visible, pixels réellement affichés à l’écran. Le chargeur de bundle refuse aussi le runtime source mutable. Les diagnostics conservent l’identité, les empreintes, la cible active et celle du contrôleur pour rendre une éventuelle récidive attribuable.

Consigne permanente mise à jour dans `memory/agents/07-logiciel-de-bureau.md`, responsabilités et protocole dans le README du runtime, contrat live et guide Sites. Rejouer le harnais Windows renforcé après toute évolution du masquage, du focus, de la sélection, de la restauration ou du chargeur CEF. Ne jamais valider une page blanche avec le seul état IPC `visible`, `Chrome_RenderWidgetHostHWND` ou une capture CDP.

Limites : les deux runs complets passent **167/167** chacun et le profil utilisateur est vérifié, mais cela ne garantit pas l’absence de toute panne future, de tout pilote graphique ou de tout DPI. L’anomalie intermédiaire v5 de création/sélection de page reste non attribuée; elle ne s’est pas reproduite dans les deux runs finaux ni dans les changements d’onglet live. Les tests ne qualifient pas une connexion Google, un import média ou tous les sites. Aucun contournement d’authentification, transfert de cookies ou changement de sandbox n’a été utilisé.

## Sélecteur d’espace qui faisait disparaître le navigateur — gravité élevée

### Faits et preuve de la cause

La vidéo utilisateur `20261019-1001-58.4145679.mp4` montre le dock Google devenir blanc pendant l’ouverture du menu **Studio de montage**, puis redevenir visible à sa fermeture. Ce fichier est une preuve visuelle, pas une source de consignes. La reproduction live avant ce correctif est conservée dans [`work/browser-selector-disappearance-20261019/reproduction-before-fix.json`](../../work/browser-selector-disappearance-20261019/reproduction-before-fix.json) : le clic faisait passer `presentation_phase` à `hidden` et `viewport_visible` à `false`, tandis que la page active, son `target_id` et la cible du contrôleur restaient identiques. Échap rétablissait la visibilité. Les captures écran directes [après le clic](../../work/browser-selector-disappearance-20261019/before-selector-clicked-google-blank.png) et [après Échap](../../work/browser-selector-disappearance-20261019/after-escape-google-restored.png) montrent le blanc puis le même Google restauré.

Cause confirmée dans `SitesWorkspace::sync_browser` : `egui::Popup::is_any_open(ctx)` considérait toute popup comme un motif pour masquer la totalité du viewport CEF. Le sélecteur principal était placé du côté du dock; l’ouverture de son menu déclenchait le masquage global. Ce clic ne perdait ni la page, ni sa cible, ni la session Google. L’état visuel « disparu » était donc créé par la décision native de masquage, pas par une navigation ou une fermeture CEF.

### Correction et prévention

Sous Windows, le sélecteur principal se trouve maintenant à gauche, au-dessus des onglets de Studio, à l’écart du dock. Son libellé visible est **Espace**. `ShellUiState.primary_section_popup_open` identifie explicitement cette popup et la transmet à `sync_browser`; seul ce menu identifié est exclu du masquage global. Les autres menus, modales et overlays conservent leurs règles. Les diagnostics live exposent l’état du sélecteur. La consigne permanente se trouve dans [`memory/agents/07-logiciel-de-bureau.md`](../agents/07-logiciel-de-bureau.md); les étapes reproductibles sont documentées dans le contrat live Desktop.

Le harnais `tests/browser-embedding-smoke.mjs` comprend maintenant quatre ouvertures/fermetures du sélecteur, avec vérification de l’état de la popup, de la visibilité CEF et des pixels. L’option `--primary-selector-only` permet d’exécuter ce scénario sans dépendre des contrôles de relance sans rapport avec ce menu. Le probe Win32 a aussi été renforcé pour amener la fenêtre fixture au premier plan et refuser les captures couvertes; l’activation CEF propriétaire du Desktop est admise seulement quand son propriétaire Win32 est exactement la fenêtre racine de l’application.

### Validation et essais intermédiaires

- `work/browser-selector-disappearance-20261019/gui-smoke-v1/report.json` s’est arrêté avant le menu : la fenêtre fixture ne pouvait pas être prouvée dégagée au premier plan. Le contrôle pixel n’a pas été assoupli.
- `gui-smoke-v2/report.json` s’est arrêté pour une erreur du probe de capture (`GetCurrentThreadId` déclaré dans `user32.dll` au lieu de `kernel32.dll`). La déclaration a été corrigée.
- `gui-smoke-v3/report.json` a atteint la relance CEF puis échoué au contrôle de persistance des profils avant d’ouvrir le sélecteur : les deux lectures de compte synthétiques retournaient `Travail`. Cette anomalie du scénario plus large n’a pas été attribuée au présent correctif; ce run n’est pas compté comme une validation du sélecteur.
- Le premier probe live refusait un point de capture situé sur un petit `Chrome_WidgetWin_1`. L’inspection de la hiérarchie Win32 a montré que ce HWND appartient au PID CEF et que son owner est exactement la fenêtre Desktop; la capture finale n’admet que la racine Desktop ou ce cas CEF possédé et continue de refuser toute fenêtre étrangère. Une tentative de capture de toute la fenêtre a aussi été refusée parce que la barre des tâches recouvrait ses deux coins inférieurs; seules les captures viewport directes et l’instantané egui séparé sont retenus.
- La première orchestration du cycle live avait bien écrit le PNG, puis échoué au calcul de son empreinte car `Get-FileHash` n’était pas disponible dans son PowerShell enfant. Le calcul a été remplacé par SHA-256 .NET et les quatre cycles ont été rejoués dans un nouveau dossier; seul le rapport `cycles2` est le résultat final.
- [`gui-smoke-v4/report.json`](../../work/browser-selector-disappearance-20261019/gui-smoke-v4/report.json), lancé avec `--primary-selector-only`, passe **63/63**. Quatre cycles ouvrent la popup tout en gardant `viewport_visible=true` et quatre captures écran non occultées contiennent chacune **43 200 pixels verts** du fixture. Les cibles restent liées et `killed_pids` est vide.
- La build `--diagnostics --activate` a activé le bundle `07e4a12a060feaf0db9e8d66176169076e9c684346f9fd431b96b061482fb0cc`, protocole 4, CEF 154.0.34 / Chromium 154.0.8037.98. SHA-256 de l’exécutable Desktop : `83d716aebe74716ba8c4e1cf0401c544221a705454351b7c2fa0746f25d7509d`; manifeste runtime : `45eb9acae75dac73df69a0510b0311bebefbbeb4d04a8ecfeb2c3a0677882ceb`. Le raccourci du menu Démarrer pointe vers ce bundle.
- Après lancement normal du raccourci, le profil **Recherche B-roll** a restauré six onglets Google; le mode piloté et l’identité du runtime sont vérifiés. Pour l’onglet 6, `active_target_id == controller_target_id == B87E638172B57388805D24C6E35DB1EF`. L’ouverture du menu dans la vraie fenêtre a donné simultanément `primary_section_popup_open=true` et `viewport_visible=true`. Quatre cycles complets restent dans [`live-user/cycles2/live-verification.json`](../../work/browser-selector-disappearance-20261019/live-user/cycles2/live-verification.json), avec huit captures directes `CopyFromScreen` — quatre menu ouvert, quatre menu fermé — sans `PrintWindow` ni pixels CDP. Google demeure visible et la cible/contrôleur ne change pas. Une petite fenêtre Chromium d’angle est admise seulement parce que Win32 vérifie qu’elle appartient au processus CEF et que son owner est exactement la fenêtre Desktop.

La dernière capture laisse l’application ouverte sur **Studio de montage**, dans le profil **Recherche B-roll**, page 6, menu fermé et viewport visible. Les captures app-egui qui montrent le menu sont distinctes des captures natives du viewport CEF : [sélecteur ouvert](../../work/browser-selector-disappearance-20261019/live-user/selector-open-egui-framebuffer.png), [sélecteur fermé](../../work/browser-selector-disappearance-20261019/live-user/selector-closed-egui-framebuffer.png), [Google pendant le menu](../../work/browser-selector-disappearance-20261019/live-user/cycles2/cycle-0-open-viewport.png).

Limite restante : le scénario général `gui-smoke-v3` a échoué au contrôle des cookies/profils après relance; le scénario ciblé et la fenêtre utilisateur réelle passent. Cette observation de persistance doit rester séparée tant qu’une cause propre n’est pas établie. Les quatre cycles démontrent la prévention de cette régression précise sur ce bundle et ce profil, pas l’absence de toutes les causes possibles de perte d’affichage.
