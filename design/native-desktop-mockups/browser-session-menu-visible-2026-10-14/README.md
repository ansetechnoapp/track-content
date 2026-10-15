# Menu de session sans masquer Chromium — 14 octobre 2026

## État

La maquette pré-code corrige le défaut montré dans l’enregistrement utilisateur : sur un rail large, le menu de session reste dans le rail et la page Chromium active reste visible pendant le choix. Elle reprend l’interface Navigateur demandée par l’utilisateur à 1280 × 820. `Travail` est un compte synthétique, comme dans la vidéo; ce n’est pas une donnée de compte réelle.

## Comparaison code–capture

- Capture de référence : [`baseline-user-browser-1280x820.png`](baseline-user-browser-1280x820.png), capture utilisateur du 14 octobre, écran **Navigateur**, sélecteur fermé, deux pages Google et session **Personnel**. L’identité du build n’est pas fournie.
- Code : `sites.rs::navigator_browser_screen_ui` possède la composition pleine fenêtre et le viewport; `browser_tab_rail.rs::BrowserTabRail::show_impl` possède le rail, `session_controls` et la borne du menu; `sites.rs::sync_browser` applique `should_hide_viewport_for_overlay()`, désormais vrai pour un flyout compact qui chevauche le viewport, pas pour le menu d’un rail large contenu.
- Vidéo : à 8,5 s, le menu montre **Personnel**, **Travail** et **+ Nouvelle session**, tandis que le viewport CEF est remplacé par son fond. Après fermeture du menu, la page fixture réapparaît. La sélection de session fonctionne; le masquage de toute la page pendant le choix est le défaut visible.

## Proposition

![Menu de session ouvert avec Chromium visible](proposal-session-menu-browser-visible-1280x820.png)

Le menu ouvert reste entièrement dans le rail large. Les pages existantes descendent dans le flux du rail; le menu ne les recouvre pas. Le HWND CEF demeure visible et interactif à droite. En mode rail compact, le menu continue de déborder vers le viewport et celui-ci reste masqué temporairement pour que le menu egui soit lisible au-dessus de l’enfant natif.

La maquette est composée de façon déterministe depuis la capture utilisateur avec [`render_mockup.py`](render_mockup.py). Le compte **Travail** est synthétique. Aucun autre contrôle, état ou action n’est ajouté.

## État de vérification

Le diff passe `rustfmt --check` et `git diff --check`. La compilation diagnostique est différée par le budget mémoire partagé : le build demande 3 Gio en conservant la réserve de 8 Gio, et le fixture navigateur occupe déjà une réservation active. La capture interactive post-build de l’écran et la sélection alternée des sessions restent à vérifier.

## Sources

- [Spécification d’implémentation](implementation-spec.md)
- [Capture utilisateur](baseline-user-browser-1280x820.png)
- [Vidéo utilisateur](C:/Users/kevin/AppData/Local/Packages/Microsoft.ScreenSketch_8wekyb3d8bbwe/TempState/Recordings/20261014-2033-17.6315649.mp4)
