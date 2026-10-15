# Spécification — style du panneau Sessions du Navigateur

Date : 14 octobre 2026. Surface ciblée : le bloc `SESSION` de `Screen::Browser`, avec le sélecteur **Travail** et son menu ouvert. La maquette montre l’état fourni par l’utilisateur à 1273 × 850.

## Sources et limites de preuve

- [`baseline-user-screen-1273x850.png`](baseline-user-screen-1273x850.png) est la capture utilisateur annotée. Son identité de build n’est pas fournie.
- La vidéo utilisateur dure 19,8 s. Elle montre une page Chromium au départ et le menu de session ensuite; le contenu à droite apparaît blanc dans plusieurs images de la planche-contact. Cette tâche ne modifie ni ne qualifie le comportement de la surface CEF.
- Le code propriétaire est `native/track-content-desktop/src/sites/browser_tab_rail.rs`, `BrowserTabRail::session_controls`, appelé depuis la composition Navigateur de `src/sites.rs`.
- Dans la capture, le code et le contenu concordent : session active **Travail**, choix **Personnel** / **Travail**, action **Renommer** et commande **+ Nouvelle session**. Le bouton **Renommer** est tronqué dans l’image. Le code confirme que **Réessayer le chargement** n’apparaît qu’en état d’erreur, et que les champs **Nom de la session**, **Créer**, **Enregistrer** et **Annuler** n’apparaissent qu’en mode édition.
- **Personnel** et **Travail** sont des noms synthétiques de la fixture de conception; ils ne prouvent aucune connexion utilisateur.

## Proposition visuelle

Image déterministe : [`proposed-session-panel-1273x850.png`](proposed-session-panel-1273x850.png). Source reproductible : [`render_mockup.py`](render_mockup.py).

- Garder les libellés et les actions actuels.
- Conserver le sélecteur blanc de 34 px et renforcer légèrement la hiérarchie du nom de session.
- Présenter le menu dans une carte blanche à bord fin et coins arrondis. Les lignes de session ont une hauteur d’environ 30 px, une sélection prune claire, un repère corail et un point vert cohérent avec le sélecteur actif.
- Garder **Renommer** sur la ligne active, avec une apparence secondaire compacte. Garder **+ Nouvelle session** en action secondaire sous les lignes.
- Réduire la hauteur du menu à son contenu lorsqu’il contient peu de sessions; conserver le défilement au-delà de sa limite actuelle de 184 px. La section **ONGLETS** et ses lignes remontent dans le rail à mesure que le vide disparaît.
- Utiliser les couleurs existantes du shell : fond lin, prune, corail et vert. Aucun contrôle, compte, état ou donnée n’est ajouté.
- Aucun mouvement d’interface n’est proposé. L’ouverture, la sélection, le renommage, la création, la fermeture et leurs gardes gardent leur comportement.

## Correspondance des contrôles

| Élément visible | Comportement conservé |
|---|---|
| **Travail** dans le sélecteur | Ouvre ou ferme le choix de session |
| **Personnel** / **Travail** | Sélectionne cette session; la session active garde son repère visuel |
| **Renommer** | Ouvre le champ de renommage pour la session active |
| **+ Nouvelle session** | Ouvre le champ de création |
| Champs/commandes d’édition | Restent conditionnels et inchangés |
| Catalogue occupé ou bloqué | Les commandes déjà protégées restent désactivées |
| `Échap` / clic extérieur | Ferment le menu selon le comportement existant |

## Revue de l’image

Comparaison effectuée contre le code courant et la capture utilisateur : le mockup garde les mêmes deux noms visibles, la session active **Travail**, les deux commandes existantes, l’en-tête **SESSION** et l’état de menu ouvert. **Renommer** est rendu lisible au complet. La liste d’onglets remonte avec la réduction de hauteur. La capture de référence n’identifie pas le build; l’image reste une proposition de style, pas une preuve du rendu natif post-build.

## Implémentation et validation — 14 octobre 2026

`BrowserTabRail::session_controls` utilise désormais une carte à bord fin, une hauteur de liste auto-ajustée sous le maximum de 184 px, des lignes de 30 px et une commande secondaire **+ Nouvelle session**. `session_menu_row` conserve les mêmes sélections et le renommage, avec le repère actif et le contrôle **Renommer** entièrement visible. Les entrées nombreuses gardent le défilement; les états verrouillés conservent leurs gardes.

Le binaire diagnostique s’est compilé avec SHA-256 `3f3660c0eff079431fc3fd980df94c3ecf2d1e87c10320ae70e1e3c751b2f613`. `rustfmt --edition 2024 --config skip_children=true --check` et `git diff --check` ciblés réussissent. Aucun test n’a été exécuté. Le contrôle source confirme que les actions et états conditionnels restent liés aux mêmes appels. La surface de capture existante ne sait pas ouvrir `Screen::Browser` dans l’état menu visible; l’apparence native post-build dans cet état n’est pas vérifiée. La capture utilisateur du début a un build non identifié.
