# Spécification — Rail Navigateur en overlay dans le panneau droit

## Périmètre et état observé

- Écran : **Sites et médias**, onglet partagé **Navigateur** ouvert dans le dock droit.
- Le dock conserve le bandeau **FLOW / PROJET CIBLE**, ses commandes médias et **Favoris**, le chrome navigateur CEF et le pied d’erreur conditionnel.
- La capture de référence est le diagnostic natif actuel `right-dock-navigator-redesign-2026-10-15/postbuild-final-diagnostics/sites-browser-tabs-wide-dock.png`, 1280 × 820. Son panneau fait 720 px. Le projet **Diagnostic natif — fixture synthétique**, la page en ouverture et le pied sont des données de fixture, pas la session métier de l’utilisateur.
- Cette capture concorde avec `navigator_browser_layout_ui` et `BrowserTabRail::show_navigator_dock`: identité, session, onglets et état d’ouverture occupent actuellement une colonne permanente de 220 px; le contenu Flow/CEF utilise la largeur restante.

## Proposition pré-code

1. **Overlay fermé** — retirer le rail du flux de mise en page du dock. Le bandeau Flow, la zone CEF et le pied gardent leurs propriétaires; le viewport CEF reçoit toute la largeur du dock disponible.
2. Ajouter au bandeau Flow une icône **Navigation**, infobulle et nom accessible **Sessions et onglets**. Elle ouvre/ferme le rail sans changer de page.
3. **Overlay ouvert** — afficher le même rail crème et les mêmes contrôles de session/pages, en panneau latéral de 220 px au premier plan dans les limites du panneau Navigateur. Un voile discret marque la modalité; une croix, Échap ou un clic extérieur la ferme. La rangée de titre du dock et le pied restent visibles et inchangés.
4. Masquer temporairement le moteur navigateur actif tant que l’overlay est ouvert : le CEF reçoit `visible=false`, et la WebView2 classique reçoit `set_visible(false)` sans être détachée de son hôte. Leurs HWND peuvent recouvrir les calques egui. Le rectangle réservé au navigateur reste celui du dock entier. Le masquage tient pendant la frame de fermeture pour laisser l’overlay disparaître avant le retour de la vue native.
5. Les actions terminales ferment l’overlay après leur dispatch : sélection de session, création/enregistrement/renommage de session, choix de page, fermeture de page, création d’onglet, transfert de page vers une autre session et nouvelle tentative du catalogue. Ouvrir le sélecteur, ouvrir le menu contextuel d’une page ou saisir un nom conserve l’overlay jusqu’au choix ou à la validation. **Annuler** ferme l’éditeur et l’overlay.

## Maquettes déterministes

- `navigator-dock-full-width-closed.png` montre le dock sur toute sa largeur, à 1280 × 820, dans le même état de chargement synthétique. La barre Flow, le shell et le pied proviennent du diagnostic actuel; la zone de chargement est recentrée.
- `navigator-dock-overlay-open.png` montre l’overlay ouvert au-dessus de cette même composition, avec le vrai rail de la capture de référence et son état d’ouverture, le voile et la fermeture.
- `render_overlay_mockup.py` reconstruit ces images depuis la capture egui post-build existante. L’aperçu de CEF est un état d’ouverture egui synthétique; l’image ne prétend pas capturer un HWND CEF derrière la modal.

## Correspondance des contrôles

| Élément | Action existante conservée |
|---|---|
| Icône **Sessions et onglets** | Ouvre ou ferme le rail modal; ne navigue pas |
| Session active / liste | `FlowBrowser::switch_browser_session` après sélection |
| **+** onglet | `FlowBrowser::new_page` |
| Sélection d’une page | `FlowBrowser::activate_page` |
| Fermeture d’une page | `FlowBrowser::close_page` |
| Menu de page | Actions réelles de session/page déjà présentes |
| Croix, clic extérieur, Échap | Fermeture seule; état des pages et sessions conservé |
| Sélectionner / importer / Favoris | Contrôles Flow/CEF inchangés dans le bandeau |
| Pied **Fermer** / **Réessayer** | Retour d’erreur local existant, séparé de la modal |

## Revue du mockup

- Le mockup reprend les libellés réellement visibles dans la capture, y compris la session générique **Session**, le compteur d’un onglet, **Ouverture en cours…** et **Chargement de l’accueil**; il n’ajoute ni session ni page métier.
- L’icône Navigation reprend le glyphe déjà fourni par `shell_icons::Icon::Navigation`; seule son action dans le bandeau Dock est proposée.
- Le comportement d’ouverture au clic extérieur / Échap est cohérent avec les modals/drawers egui existants. La capture ne valide pas encore le z-order réel du CEF; la vue native doit être masquée pour que le rail egui reste au premier plan.

## Résultat post-build

L’audit a trouvé que, lorsque `flow_mode` passait à `false`, la WebView2 classique restait visible sous l’overlay. Le correctif la masque avec `set_visible(false)` sans la détacher via `host.suspend()`, qui aurait détruit la vue et rechargé sa page. Elle revient à la même largeur après fermeture. La fermeture garde le masquage pendant le frame où le voile est encore dessiné, puis le dock fermé le lève au frame suivant. Le build `gui-diagnostics` compile avec SHA-256 `22c31475f187cee2968de2818597987888982975b416230e50dd19790ce4dbe0`. Le dock fermé dessine son bandeau Flow et alloue son viewport sur toute la largeur; l’icône de navigation ouvre le rail de 220 px avec son voile et son bouton de fermeture. Le pied ambre reste séparé de l’emprise de l’overlay.

- [Capture egui du dock fermé à 1280 × 820](postbuild-audit-preserved-view-closed-diagnostics/sites-browser-tabs-wide-dock.png), SHA-256 `4d820051e8b1b7a0c3994cf72927415524b527f175f555759d815d98552d1c70`.
- [Capture egui du rail ouvert à 1280 × 820](postbuild-audit-preserved-view-overlay-diagnostics/sites-browser-tabs-wide-dock-overlay.png), SHA-256 `ee96d18baacdd72e5f8a52ec9a6fccf51a91e861e828f8ae723f465a41cd8b01`.

Les deux captures sont des fixtures synthétiques du framebuffer egui; elles ne contiennent pas le HWND CEF et n’exercent pas les clics/saisies. La capture fermée montre l’état egui d’ouverture de page; la page native reste hors framebuffer. L’overlay et le pied restent visibles dans la capture ouverte. `cargo fmt --check` et `git diff --check` passent. Aucun test automatisé ni clic/saisie réel n’a été exécuté; la fenêtre Desktop n’était pas ouverte.
