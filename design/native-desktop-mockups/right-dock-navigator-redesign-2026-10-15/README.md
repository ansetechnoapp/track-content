# Refonte du panneau Navigateur à droite — 15 octobre 2026

## Portée

Refonte ciblée du contenu de l’onglet partagé **Navigateur** lorsqu’il est docké à droite dans **Sites et médias**. Le style s’inspire de l’écran Navigateur encadré en rouge dans la capture utilisateur : bandeau prune Flow, rail latéral crème pour les sessions et pages, navigateur occupant le reste, avertissements dans un bandeau bas. L’en-tête de l’onglet partagé reste la propriété du shell Desktop.

## Preuves avant code

- [Capture egui du build courant](baseline-egui.png) — 1280 × 820, panneau Navigateur ouvert à droite de Sites et médias; SHA-256 `10046a9132bacfa4f9a0c0227a3da7f40a8fd5bc89a97f8910ced378cc4517ae`.
- [Capture CDP CEF de la page active](baseline-cef.png) — page Pexels `https://www.pexels.com/search/videos/forest/`, cible `CB772D3571DE9980634C1E3CD0D70F18`; SHA-256 `3B46EF1635DC5D6568E9CF679321CAA36BE8FE2E62A9A24DB23AB1E1A122DE9B`.
- Binaire courant de la fenêtre : `native/track-content-desktop/target/debug/track-content-desktop.exe`, SHA-256 `9CFB6BF42A53ADBBA5E2BEAEAEA2D3FFBEC6D50B15163B682DFDA8FF36D2ECCF`.

La capture egui montre **Navigateur**, **Favoris**, le contexte **FLOW / PROJET CIBLE**, **Une minute pour commencer**, les actions média désactivées, l’avertissement de données métier, le message d’état rouge, la session **Personnel**, trois pages (**Favoris**, **Favoris**, **Forest…**) et un viewport CEF gris. Le PNG egui n’intègre pas le HWND CEF; la capture CDP distincte montre la page Pexels réellement chargée dans la même session.

Le code concorde avec ces éléments : `app/work_panel_ui.rs::work_panel_contents` possède l’onglet partagé; `sites.rs::compact_browser_ui_impl` compose le dock initial; `sites/browser_tab_rail.rs` possède le sélecteur de session et les pages; `sites/flow_browser/ui.rs` possède le contexte Flow et ses gardes. `sites.rs::navigator_browser_screen_ui` possède déjà le style de référence en plein écran.

## Maquettes déterministes

- [Dock large dans Sites et médias — 1280 × 820](navigator-dock-wide-proposal.png) : panneau droit de 636 px, rail titré de 220 px, projet et page repris de la session capturée.
- [Dock compact — 420 × 780](navigator-dock-compact-proposal.png) : rail réduit aux icônes sous le seuil actuel de 560 px.
- [Script de rendu](render_mockups.py) reconstruit les deux images depuis les captures de référence.

Le contenu Pexels vient de la capture CDP courante. La barre de commandes Chromium visible dans la maquette est une représentation de son chrome, inspirée de la capture Navigateur fournie; elle reste possédée par CEF et ne sera pas dessinée par egui. Le contenu en dessous de la hauteur capturée est laissé blanc; il ne représente pas de faux résultat.

## Contrat visuel et actions à conserver

- Garder la barre de l’onglet partagé avec **Navigateur**, **+**, agrandir et fermer.
- Remplacer dans le dock le titre/carte Flow empilés par le bandeau prune utilisé par l’écran Navigateur : statut **FLOW**, **PROJET CIBLE**, titre réel, **Sélectionner les médias**, **Importer (n)** et **Favoris**. Les actions restent désactivées selon les gardes existantes; l’action retour de l’écran plein format ne s’ajoute pas au dock.
- Reprendre la colonne latérale adaptative existante de l’écran Navigateur : identité, session, compteur/création de pages et actions réelles de chaque page. Sous 560 px, conserver le rail compact de 44 px; à partir de 560 px, ouvrir le rail titré à 220 px, redimensionnable jusqu’à 44 px.
- Laisser adresse, barre de favoris, navigation et page au chrome CEF natif. Ne pas dupliquer ces commandes en egui.
- Déplacer les erreurs et le blocage de données métier dans un bandeau inférieur local au dock avec **Fermer**; conserver **Réessayer** quand le démarrage CEF le permet. Réserver la hauteur du bandeau avant de positionner l’enfant CEF.
- Le titre projet reste tronqué selon la largeur, avec le titre complet accessible au survol. Aucun média, onglet, projet, bouton ou état métier n’est inventé.

## Revue de la maquette avant code

La maquette a été relue contre les contrôles et états visibles de la capture egui et contre le rendu CEF séparé. Elle garde les trois pages présentes, la session **Personnel**, le titre exact du projet, l’état désactivé des deux actions Flow, les deux problèmes visibles, **Fermer**, et la page Pexels réelle. La variante compacte modifie la présentation du rail, pas son contenu ni ses actions. Les boutons de sélection, d’import, favoris et fermeture de pages correspondent aux propriétaires UI déjà existants.

## Implémentation et revue post-build

Le dock Windows réutilise maintenant la disposition de l’écran Navigateur : rail latéral, bandeau Flow prune, contrôles média/Favoris et viewport CEF. Le rail commence à 220 px en largeur large, garde son séparateur redimensionnable, puis passe à 44 px sous le seuil de 560 px. Les messages existants rejoignent un pied ambre local qui réserve sa hauteur avant le calcul du rectangle CEF et garde **Fermer**/**Réessayer** selon l’état réel. Le bouton de retour plein écran reste absent du dock. Le rendu du pied est isolé dans `sites/navigator_error_feedback.rs`.

- Build diagnostic `Build-AgentUpdate.mjs --diagnostics --activate` : réussite, SHA-256 `1e6102933f6f3fb289bec7f6ff27efc1a06365483b9efe7e02832e41659728c0`; l’activation demande une relance pour charger le code. `rustfmt` ciblé et `git diff --check` passent. Aucun test comportemental n’a été lancé.
- [Capture egui large — 1280 × 820](postbuild-final-diagnostics/sites-browser-tabs-wide-dock.png), SHA-256 `443f2c15d6a3be07b5cdf507168a094a1a7e50f39ea0f10efbbbc1c9a262d484`. Capture native du binaire final dans un profil diagnostique isolé. Le fixture choisit un panneau de 720 px, un projet synthétique et une page encore en ouverture; il vérifie le rail large, le bandeau, le viewport réservé et le pied local, mais pas les données métier de la session utilisateur.
- [Capture egui rail compact — 1280 × 820](postbuild-final-compact-diagnostics/sites-browser-dock.png), SHA-256 `1278fbb527ffc812c9fb9127fef91da7f773895b12f6e0c83c7c2c304f57b4c9`. Le fixture emploie un dock de 500 px (< 560), une page en ouverture et un rail de 44 px; le dock exact de 420 × 780 reste représenté par la maquette compacte pré-code.
- [Capture CDP de la page CEF active](postbuild-final-diagnostics/cef-current-live.png), SHA-256 `427b8d873a484d8e277dbac3bb042306f815fc905a3dd64072307ba53ce78aa6` : Pexels est resté ouvert dans le navigateur intégré. Cette image est prise dans la fenêtre déjà ouverte et confirme séparément le contenu Web; elle ne prouve pas le chrome de l’interface egui du nouveau binaire.

La fenêtre Desktop existante n’a pas été redémarrée; son état live était `Screen::Browser` plein écran, panneau partagé masqué. Elle conserve donc l’ancien code en mémoire. Le nouveau build est activé sur le chemin debug et sera visible après la prochaine relance normale. Aucune capture post-build ne montre encore la vraie session utilisateur et ses trois pages dans le dock redessiné; les actions de session, fermeture/réessai et le viewport CEF sous erreur restent à exercer dans cette fenêtre relancée.
