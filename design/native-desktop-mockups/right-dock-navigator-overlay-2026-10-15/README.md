# Navigateur du dock — rail en overlay — 15 octobre 2026

Cette itération répond à la demande de garder le rail **Sources / Session / Onglets** tout en le retirant de la largeur permanente du Navigateur. L’icône **Sessions et onglets** ouvre un rail modal au-dessus du contenu du panneau droit; les actions de sélection rendent ensuite toute la largeur au navigateur.

## Référence et comparaison

Le code et la capture diagnostic du build `1e6102933f6f3fb289bec7f6ff27efc1a06365483b9efe7e02832e41659728c0` concordaient avant cette itération : le dock réservait 220 px au rail et dessinait Flow/CEF à droite. La capture fait 1280 × 820, avec un dock de 720 px et un fixture de diagnostic. Le statut d’ouverture, le projet et le pied d’avertissement sont synthétiques. La capture CEF séparée du dossier de refonte précédente ne correspond pas au contenu de cette fixture et n’est pas utilisée ici comme contenu de page.

## Maquettes pré-code

- [Rail fermé, navigateur en pleine largeur](navigator-dock-full-width-closed.png)
- [Rail ouvert en overlay/modal](navigator-dock-overlay-open.png)
- [Spécification et correspondance fonctionnelle](implementation-spec.md)
- [Rendu déterministe](render_overlay_mockup.py)

Les pixels du shell et du pied sont repris du diagnostic courant. Le rail est copié depuis cette même capture; la modal assombrit son arrière-plan. Le chargement reste l’état vide observé, recentré sur la largeur complète. Aucune capture n’inclut un HWND CEF masqué par egui.

## Décisions de mise en œuvre proposées

- Le dock fermé alloue toute sa surface utile au viewport; le plein écran Navigateur garde sa colonne existante.
- La vue CEF est masquée pendant l’overlay car son HWND se dessine au-dessus des calques egui.
- L’icône Navigation ouvre le rail. Échap, clic extérieur et croix ferment la modal; sélectionner ou exécuter une action la ferme après traitement. Les menus et l’éditeur de nom restent ouverts pendant la saisie ou le choix.
- La hauteur réservée au pied, sa fermeture et la nouvelle tentative gardent leur traitement local actuel.

Les images sont une proposition déterministe revue face au code et à la capture pré-code; elles ne prouvent pas le comportement d’exécution. La revue des captures compilées figure ci-dessous.

## Implémentation et revue post-build

Le dock fermé ne crée plus de colonne pour le rail; son rectangle de navigateur s’étend sur toute la largeur. L’icône **Sessions et onglets** du bandeau Flow ouvre un drawer de 220 px au premier plan. Son voile intercepte les clics extérieurs, le bouton de fermeture et Échap ferment l’overlay. La vue du navigateur est masquée pendant l’overlay pour les deux moteurs : le CEF reste dans son profil/page et reçoit `visible=false`; la WebView2 classique reçoit `set_visible(false)` sans être détachée de son hôte, ce qui préserve sa session. Les actions de session/page ferment l’overlay après leur dispatch; l’ouverture des sous-menus et la saisie du nom restent actives jusqu’au choix ou à la validation. Le masquage natif reste actif pendant la frame de fermeture pour éviter qu’une fenêtre enfant recouvre le voile avant le rendu suivant.

Build diagnostic `Build-AgentUpdate.mjs --diagnostics --activate` : réussite, SHA-256 `22c31475f187cee2968de2818597987888982975b416230e50dd19790ce4dbe0`; activation debug confirmée. Le rendu a été revu dans [l’état fermé](postbuild-audit-preserved-view-closed-diagnostics/sites-browser-tabs-wide-dock.png), SHA-256 `4d820051e8b1b7a0c3994cf72927415524b527f175f555759d815d98552d1c70`, et [l’overlay ouvert](postbuild-audit-preserved-view-overlay-diagnostics/sites-browser-tabs-wide-dock-overlay.png), SHA-256 `ee96d18baacdd72e5f8a52ec9a6fccf51a91e861e828f8ae723f465a41cd8b01`. Les deux sont des framebuffers egui 1280 × 820 de fixtures isolés. La capture fermée montre l’état egui d’ouverture sur toute la largeur; comme le HWND CEF est hors framebuffer, elle ne prouve pas le rendu de la page native. L’autre vérifie la modal, son voile, son rail et sa croix. Les captures n’exercent pas les actions ou la frappe.

La surface de diagnostic accepte `sites-browser-tabs-wide-dock-overlay` uniquement sous `gui-diagnostics`; elle démarre l’état ouvert sans toucher aux données utilisateur. Les manifestes confirment que la révision de fixture n’a pas bougé et qu’aucun plan ni décision humaine n’a été créé. L’audit a repéré que le chemin WebView2 classique restait visible quand `flow_mode` était désactivé; il est maintenant masqué sans détacher la vue de son hôte, pour que la page ne soit pas détruite/rechargée. `close_dock_overlay` conserve le masquage jusqu’au frame fermé suivant afin d’éviter un passage du HWND au-dessus du voile. `cargo fmt --check` et `git diff --check` passent; aucun test automatisé ni clic/saisie réel n’a été exécuté. La fenêtre Desktop n’était pas en cours d’exécution et n’a pas été lancée. Le binaire debug activé chargera cette correction au prochain démarrage Desktop.

## Diagnostic CEF isolé — 15 octobre 2026

Après cet audit de l’overlay, le build diagnostic actuel `dbb13dccd082a91d44e6bc0472e2cbf3bf3de632b51d07b52074bf4b6a8185eb` est compilé et activé. [Cette capture](cef-window-diagnostic-2026-10-15/overlay-open-active-build.png) vérifie uniquement l’état visuel egui de l’overlay ouvert sur fixture synthétique; elle ne montre pas la page native CEF.

Le contrôle e58 [de redimensionnement avec CDP](cef-window-diagnostic-2026-10-15/cef-right-resize-cdp.json) confirme le placement du HWND enfant pendant les variations du dock. Le DOM local et la [capture CDP du rendu](cef-window-diagnostic-2026-10-15/cef-renderer-cdp-screenshot.png) montrent le titre, le texte et le fond de la page fixture. Deux essais GDI à froid et un essai sans CDP ont expiré avec la page blanche malgré `foreground=true`; un autre essai a passé après capture CDP. Le [rapport sans CDP](cef-window-diagnostic-2026-10-15/cef-right-resize-no-cdp.json) et les captures GDI [à froid](cef-window-diagnostic-2026-10-15/cef-window-cold-gdi-capture.png) et [après CDP](cef-window-diagnostic-2026-10-15/cef-window-after-cdp-capture.png) conservent une partie de ces résultats.

Sur le build courant, le [rapport de redimensionnement CEF](cef-window-diagnostic-2026-10-15/cef-right-resize-active-build.json) confirme que les bornes CEF demandées et mesurées correspondent; le [rendu CDP local](cef-window-diagnostic-2026-10-15/cef-renderer-cdp-active-build.png) montre le contenu synthétique. Le même diagnostic indique `foreground=false` et expire à l’étape initiale : la capture Windows avait la fenêtre Codex au premier plan et ne mesurait donc pas CEF. Ces captures ne permettent pas de conclure à la visibilité physique dans la fenêtre utilisateur.

Ces éléments qualifient le placement et le rendu Chromium, mais pas encore les gestes réels de l’utilisateur. L’ouverture/fermeture de l’overlay sans perte de page, le focus, la saisie française, le presse-papiers natif et les popups n’ont pas été démontrés par ce diagnostic; il ne s’agit pas non plus d’une preuve de connexion Flow ou Pexels.
