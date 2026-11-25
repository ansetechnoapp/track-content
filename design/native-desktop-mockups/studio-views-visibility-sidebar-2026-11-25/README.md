# Contrôle de visibilité des vues sur la ligne « VUES DU STUDIO » — 25 novembre 2026

**Demande.** La flèche jaune de la capture utilisateur désigne le bouton d'icône de la barre de
titre, entre la pastille **Enregistré** et **Exporter la timeline** (`Icon::StudioViews`, nom
accessible **Afficher ou masquer les vues du Studio**). L'utilisateur veut un bouton similaire,
avec la même fonctionnalité, sur la même ligne que le titre **VUES DU STUDIO** encadré en jaune
dans la sidebar. Le bouton de la barre de titre reste en place (« je veux **aussi** »).

## Sources et comparaison code / capture

- Capture de référence : `C:\\Users\\kevin\\.qoder\\tmp\\...\\ea84c41e-195a-46be-b7b3-20fa1b4c8d60.png`,
  1919 × 1034 px, DPI 100 % (1 point egui = 1 px), fenêtre **L'énigme de Chevaline**, vue **Texte**,
  fournie par l'utilisateur le 25 novembre 2026. C'est une capture live du build en cours d'exécution,
  pas une image synthétique.
- Code vérifié pour cette capture :
  - `src/app/editing_studio_editor_ui.rs` → `studio_view_visibility_control` (icône 28 × 26, tooltip
    **Afficher ou masquer les vues du Studio**, désactivé sans `project_id`, menu `Popup` de 328 px
    aligné `BOTTOM_END`, cases à cocher des dix vues, ligne de statut par vue, bouton
    **Rétablir les règles automatiques**).
  - `src/app/editing_studio_editor_ui.rs` → `studio_views_sidebar_ui` : le titre **VUES DU STUDIO**
    était peint par `studio_shell_theme::sidebar_section_label`, sans widget, sur une ligne de 18 px.
  - `src/app/shell_ui.rs:1186` : appel du contrôle dans le bloc d'actions de la barre de titre —
    correspond à l'icône visée par la flèche.
- Écarts relevés entre code et capture : aucun sur cette zone. Les dix capsules visibles dans la
  capture (Montage vidéo, Comparaison, Timeline, Texte sélectionné, Audio, Visuels, Rythme,
  Code & Artefacts, Frame sélectionnée, Lecteur vidéo) correspondent à `STUDIO_VIEWS` filtré par
  `visible_studio_views`. La ligne **VUES DU STUDIO** de la capture ne porte aucun contrôle : c'est
  bien l'état du code avant changement.

## Maquettes

| Fichier | Contenu | sha256 (16) |
|---|---|---|
| `proposal-views-row-3x.png` | A — état actuel (annotation jaune retirée) / B — proposition avec le contrôle à droite du titre | `0a7355f9bdb0c3c8` |
| `proposal-views-row-hover-6x.png` | État survolé du bouton | `eaac25bdaf7dae34` |
| `proposal-views-row-open-6x.png` | État menu ouvert (liseré accent conservé) | `c2f6f5cbac189040` |
| `proposal-views-menu-1x.png` | Menu ouvert depuis la sidebar, `BOTTOM_START` | `27ce1fb55e10dc94` |
| `proposal-views-menu-2x.png` | Même état, zoom 2 | `b82abdc9b3c82bec` |

Rendues par `render-mockup.py` à partir des pixels réels de la capture (PIL, Segoe UI, tokens du
thème sombre lus dans `editing_studio_theme.rs`), glyphe reproduit depuis `shell_icons::Icon::StudioViews`.
Ce sont des images de proposition déterministes, pas des captures du logiciel.

**Données synthétiques** : dans `proposal-views-menu-*.png`, le compteur « 9 visibles » et les lignes
de statut par vue sont des fixtures illustratives ; le contenu réel dépend de `view_availability` et
des overrides du projet. Les libellés des dix vues et **Rétablir les règles automatiques** sont, eux,
transcrits du code.

## Décision de design

- Le contrôle est **ajouté**, pas déplacé : la barre de titre garde son icône 28 × 26.
- Sur la ligne du titre, l'icône est posée à droite, dans la zone libre du libellé peint. Le titre
  reste un texte peint (aucun widget), donc le hit-test de la ligne ne change pas de propriétaire.
- La ligne de titre passe de 18 à 22 px pour accueillir une cible de 24 × 22 sans empiéter sur la
  première capsule. Coût : +4 px de hauteur dans la sidebar.
- Taille réduite à 24 × 22 (contre 28 × 26 dans la barre de titre) pour rester secondaire à côté
  d'un titre de section de 10 px ; le tooltip et l'état désactivé sont identiques.
- Le menu s'ouvre en `BOTTOM_START` depuis la sidebar : aligné à gauche du bouton, il se déploie
  vers la droite dans la zone de contenu. En `BOTTOM_END` (réglage barre de titre), un panneau de
  328 px placé à x ≈ 170 dans une sidebar de 205 px sortirait de l'écran par la gauche.
- Aucun mouvement nouveau : le popup réutilise le comportement egui existant de ce contrôle.

## Preuve live — 25 novembre 2026

Le binaire de preuve a été construit dans un `git worktree` détaché à `6004aab6`, avec exactement
les cinq fichiers modifiés de cette fiche : l'arbre principal ne compile pas (refactorisation en
cours d'une autre session). L'application a été lancée avec `target/debug/track-content-desktop.exe`,
fenêtre maximisée, **viewport 1920 × 1028, pixels_per_point = 1**, projet **00000014 · 60 secondes
pour commencer** ouvert. Captures d'écran réelles (`CopyFromScreen`), pas des rendus de maquette.

| Fichier | État observé | sha256 (16) |
|---|---|---|
| `live-proof-2026-11-25/01-sidebar-row-and-list.png` | Ligne « VUES DU STUDIO » avec le contrôle à droite, liste des dix vues dessous | `b565c4a3980a2b8e` |
| `live-proof-2026-11-25/02-trigger-and-menu.png` | Menu ouvert depuis ce bouton : liseré accent sur la cible, panneau ancré à sa gauche | `9d7b2bf0009b6e03` |
| `live-proof-2026-11-25/03-menu-content.png` | Contenu réel : en-tête **Vues du Studio**, **10 visibles**, dix cases, lignes de statut, **Rétablir les règles automatiques** | `6d7118290e185d78` |
| `live-proof-2026-11-25/04-toggle-visuels-hidden.png` | Après décochage de **Visuels** dans ce menu : la vue a disparu de la liste de sidebar (neuf entrées) | `fe04c961f4b1a7c9` |

Mesures relevées sur ces images :

- Glyphe du contrôle à x 179–188, y 172–180, dans le rectangle réservé de 24 × 22 ; la ligne de titre
  mesure bien 22 px et n'empiète pas sur la première capsule (qui commence à y ≈ 205).
- Panneau ouvert à x 172–517, y 189–873 : largeur 328 px, alignement `BOTTOM_START` effectif, aucun
  débordement hors écran. Le déclencheur est peint avec le liseré accent pendant l'ouverture.
- Décocher **Visuels** depuis ce nouveau menu retire la vue de `visible_studio_views`, donc la
  duplication est fonctionnellement identique à l'instance de la barre de titre. Les overrides de
  visibilité sont uniquement mémoire (`app_state.rs:1427`) ; l'instance de preuve a été fermée après
  la capture, il ne reste aucun état résiduel.

## Ce que la preuve live ne couvre pas

- Les instances barre de titre et barre d'actions n'ont **pas** été recapturées dans cette passe :
  les captures précédentes ont été écartées parce que la saisie d'écran attrapait une autre fenêtre
  (perte de premier plan). Leur invariance est établie dans le code : `git show HEAD` pose
  `egui::vec2(28.0, 26.0)` et `RectAlign::BOTTOM_END` en dur dans `studio_view_visibility_control`,
  valeurs désormais passées explicitement par `HEADER_VIEWS_CONTROL_SIZE` + `BOTTOM_END`.
- Le rendu egui réel de la police et de l'anti-aliasing n'est pas comparable pixel à pixel avec la
  maquette déterministe ; l'écart est visuel, pas fonctionnel.
- Outil de pilotage : `agent-control.mjs input click` et l'injection `pointer down/up` n'ont pas
  actionné ce contrôle de façon fiable ; seuls les clics OS réels (`mouse_event`) et la touche
  Échap ont fonctionné. À noter pour les prochaines preuves visuelles natives.
