# Spécification d’implémentation — panneau Séquences

## Tâche

Dans **Montage vidéo**, reconnaître l’ordre courant, retrouver un élément, le sélectionner et le déplacer vers une autre position de la séquence ou une piste. Le résultat reste reflété dans la timeline. En cas de déplacement bloqué, le clip reste à sa place et le motif du blocage reste disponible.

## État existant à conserver

- Les onglets **Séquences**, **Médias** et **Bibliothèque** et leur ordre.
- Le titre **ORDRE NARRATIF** et l’aide **Glisse vers la timeline ou réordonne ici; les liens suivent leur plan.**
- Le nom de chaque séquence, son nombre d’éléments et la liste ordonnée des clips.
- Chaque ligne sélectionne le clip au clic et conserve la zone de glissement. Un dépôt valide réordonne ou déplace l’occurrence existante; il ne crée pas de doublon.
- Les flèches **↑** et **↓** gardent leurs mutations exactes. La flèche haute est désactivée au premier rang et la flèche basse au dernier.
- Les pistes sources verrouillées et les opérations qui bloquent le déplacement ne démarrent pas de glissement. Leurs info-bulles d’explication restent disponibles.
- Sans séquence, **Créer l’ordre depuis le clip sélectionné** conserve son état activé/désactivé. Si le clip sélectionné n’est membre d’aucune séquence, **Ajouter le clip sélectionné à la séquence** garde sa règle et son ajout en fin de liste.
- Un suffixe indique toujours le nombre de clips liés hors de la séquence lorsqu’il existe.

Source de comportement et d’implémentation : `native/track-content-desktop/src/app/editing_studio_composition_ui.rs`, fonctions `sequence_clip_drag_label` et `composition_sequence_list`. Le layout change; les handlers de sélection, glissement, verrouillage et réordonnancement gardent leur logique existante.

## Présentation proposée

1. Garder les trois onglets et l’en-tête statique. Garder chaque nom de séquence dans la zone défilante afin que plusieurs séquences restent toutes identifiables.
2. Présenter le nom de séquence à gauche et son compte **N éléments** dans une petite pastille à droite.
3. Utiliser une ligne de 44 points minimum avec 4 points d’écart. Le numéro d’ordre est accentué; le type (`VIDÉO`, `IMAGE`, `TEXTE`, **Voix off**, **Musique**, **Effet sonore** ou tout libellé existant) et le nom de source sont alignés à gauche sur la première ligne.
4. Séparer les métadonnées sur la deuxième ligne : **DÉBUT** suivi de la position actuelle, puis **DURÉE** suivie de la durée. Ajouter le suffixe de clips liés si le modèle en fournit un.
5. Réserver une zone distincte à droite aux flèches, avec une taille minimale de 26 × 28 points chacune. Garder leur ordre, leurs libellés d’info-bulle et leurs conditions d’activation.
6. Donner aux lignes inactives le fond de surface élevée du thème; donner au clip sélectionné le fond de sélection et une bordure accentuée. Garder un focus perceptible fourni par le composant natif.
7. À largeur de panneau réduite, conserver les flèches à droite. Mesurer le titre avec les styles réellement rendus, puis tronquer le nom de source avec une ellipse pour le maintenir sur une ligne. Le nom complet apparaît au survol uniquement quand son texte est tronqué, même si un déplacement est bloqué; dans ce cas, le motif de blocage est affiché dans la même info-bulle. Garder la liste dans son défilement vertical.

Couleurs de référence : `PANEL_RAISED` `#24242A`, `ROW_SELECTED` `#25252C`, `SEPARATOR` `#2C2C34`, `ACCENT` `#00C1CD`, `TEXT` `#E4E8E8` et `TEXT_MUTED` `#96969E` dans `editing_studio_theme.rs`. Typographie réutilisée : `TEXT_PANEL_TITLE`, `TEXT_BODY` et `TEXT_SMALL`.

L’info-bulle d’action **Sélectionner · glisser vers une piste ou une autre position** est supprimée de la ligne déplaçable : l’aide permanente donne déjà cette instruction et la capture montre que l’info-bulle masque la ligne suivante. Le curseur de déplacement reste visible. Les motifs de piste verrouillée et d’opération bloquante restent accessibles. Une info-bulle qui révèle le nom complet ne s’affiche que si la troncature l’exige; si le déplacement est aussi bloqué, elle contient les deux informations.

## État par état

| État | Résultat attendu |
|---|---|
| Liste au début | Nom et compte de la séquence visibles, puis les premiers éléments dans l’ordre |
| Liste défilée | Le titre de section et son aide restent fixes; la liste continue de défiler verticalement |
| Clip sélectionné | Bordure accentuée et action de sélection inchangée |
| Premier / dernier élément | Flèche inutilisable affichée comme désactivée au bord correspondant |
| Nom long | Une seule ligne tronquée par ellipse; survol de cette ligne révèle le libellé source complet |
| Piste verrouillée | Pas de glissement; curseur interdit et explication existante au survol |
| Déplacements suspendus | Pas de glissement; explication existante au survol |
| Aucune séquence / aucun clip sélectionné | Texte d’état et commande de création existants, sans illustration de données inventées |
| Séquence existante / clip sélectionné hors liste | Commande d’ajout existante sous la liste |

Les boutons natifs sélectionnables et les deux boutons fléchés restent les cibles d’interaction. La maquette ne certifie pas leur ordre Tab, l’annonce du lecteur d’écran ni la correspondance du curseur en fenêtre.

## Dimensions et preuves

- Baseline native : viewport 1920 × 1028 points, `pixels_per_point = 1`; le panneau gauche occupait 489 × 504 pixels dans la capture.
- Proposition large : overlay de 489 × 504 pixels posé sur la capture du Studio, à la même position. La liste montre le début, le premier élément et sa flèche haute désactivée.
- Capture diagnostique finale : panneau d’environ 420 × 504 pixels à 1920 × 1028 points, le dock Projets étant ouvert dans la fixture. Le texte et les commandes restent lisibles à cette largeur.
- Proposition compacte : panneau simulé de 384 × 504 pixels, défilé aux éléments 04–11 avec le 09 sélectionné. Le compte de séquence est sorti de la zone visible comme dans le défilement utilisateur; aucune règle de breakpoint n’est proposée.
- Captures utilisateur : 497 × 506 et 506 × 505 pixels. Leur build et leur échelle egui ne sont pas connus.

La maquette large a été comparée directement à `baseline-live-2026-11-05.png` et au code courant : les contrôles et valeurs visibles correspondent; seul le traitement visuel change. La maquette compacte de 384 × 504 pixels est un exemple de composant recadré, pas le layout compact réel du shell. À 980 × 680, la capture diagnostique post-build montre les commandes compactes existantes **Médias**, **Bibliothèque**, **Aperçu** et **Inspecteur**; le panneau **Séquences** n’y est pas exposé. Cette refonte ne change pas ce comportement existant.

La capture native post-build de 1920 × 1028 points se trouve dans `capture-post-build-large.png`. Elle utilise le bundle diagnostique final `4cc8245292ec8162855a381c88b9cc2acaf71661d1ca94d2b156171a2d5706d1` et la fixture synthétique `composition`; `fixtureRevisionUnchanged` vaut `true`. `capture-post-build-selected.png` utilise ce même bundle avec le clip vidéo synthétique sélectionné. La capture compacte de 980 × 680 est dans `capture-post-build-compact-shell.png`; elle provient du bundle précédent `c0e721dded067ab86d445d5a67d866d9c2cc6158b502724ac81806d832fc0bc1`. Une nouvelle capture compacte finale a échoué sans message d’erreur détaillé du harnais. Les captures montrent le framebuffer natif, pas la fenêtre utilisateur ni des tests d’interaction.

## Critères de revue après modification

- Aucun onglet, clip, champ de valeur, compte, état ou commande ne disparaît.
- Le nom complet n’est jamais perdu lorsque la ligne est tronquée.
- Le clic sur une ligne, le glissement, les flèches, le blocage sur piste verrouillée, le blocage en opération et l’ajout/création gardent leurs règles de code.
- La capture post-build large est comparée à la proposition; la vue compacte du shell est documentée séparément, car elle ne montre pas la liste Séquences.
- L’audit code et la revue visuelle distinguent les observations dans la fenêtre des constats statiques.

État au 5 novembre 2026 : maquettes, implémentation, build diagnostique et captures post-build large/non sélectionnée/sélectionnée réalisés. L’audit de suivi a rendu l’ellipse sensible aux graphèmes et ajouté un test unitaire pour les accents combinés et les séquences emoji; les libellés des compteurs ont aussi été corrigés. Les revues code et visuelle confirment la hiérarchie, l’état sélectionné et la conservation des handlers; elles n’ont pas testé les gestes. Quatre avertissements non liés au panneau subsistent. Les captures finales utilisent des noms courts; l’ellipse reste à confirmer visuellement sur un vrai nom long. Le déplacement au clavier, le lecteur d’écran, les gestes en fenêtre réelle et l’activation du raccourci restent à qualifier.
