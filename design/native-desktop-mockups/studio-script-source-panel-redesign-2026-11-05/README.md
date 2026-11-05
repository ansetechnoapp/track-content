# Refonte du panneau Script source — 5 novembre 2026

## Portée

Refonte ciblée du panneau **Script source** dans **Texte & audio**. Le lecteur partagé, l’Inspecteur, la timeline, la composition et les règles métier restent hors portée.

Les deux captures utilisateur de référence sont conservées dans [baseline](baseline/). La capture logicielle réelle [Texte & audio — 1920 × 1028](baseline/live-text-audio-1920x1028.png) confirme la structure native et le problème d’encombrement. Dans le binaire ouvert, seuls **SCRIPT SOURCE** et **Bibliothèque** sont présents; le code source local comprend aussi **Mises en scène**. La proposition et l’implémentation suivent le code local pour garder cet onglet, sans prétendre que le binaire capturé contenait déjà cette version.

## Constat

- L’éditeur prend jusqu’à 260 points de haut et repousse la liste des passages.
- Chaque mot occupe une rangée verticale séparée. Les horaires exposent des décimales variables, par exemple `11.428571–12.857142 s`.
- Les passages sont tronqués à 54 caractères dans leur libellé.
- Les trois onglets du code ne peuvent pas tenir sur une seule rangée au minimum de 240 points.
- Le caractère pleine chasse `＋` de l’action de création apparaît comme un carré dans la capture.

## Proposition

- [Maquette plein écran — 1920 × 1028](mockup/script-source-wide.png) replace les contrôles du panneau dans la fenêtre native comme contexte de comparaison. L’écran environnant est une reconstitution visuelle fondée sur la capture live; seule la colonne Script source est la proposition détaillée.
- [Détail large — panneau de 520 × 548](mockup/script-source-pane-detail-520x548.png) montre la hiérarchie des passages et la grille de mots.
- [État vide — panneau de 520 × 300](mockup/script-source-empty-520x300.png) montre l’action indisponible et l’indication qui explique comment la rendre disponible.
- [État en fenêtre basse — panneau de 700 × 220](mockup/script-source-short-height-700x220.png) réduit l’éditeur pour préserver l’accès au premier passage.
- [Stress de largeur — panneau de 240 × 548](mockup/script-source-compact-240x548.png) vérifie les deux colonnes et les onglets enroulés dans une grande fenêtre. Cette largeur forcée n’est pas le mode compact natif; la taille intérieure minimale de fenêtre est 980 × 680 points.

Le champ reste éditable dans un cadre borné à 40–160 points, calculé selon la place disponible. Un défilement propre au champ garde les longs scripts éditables; les passages occupent le reste du panneau et défilent séparément. Chaque passage expose son statut, sa durée, la provenance du minutage et le texte complet; un passage sans jetons indique qu’aucun mot n’est minuté. Le bouton est désactivé si le script est vide, si la limite est atteinte ou si le curseur se trouve à la fin d’un montage de durée positive; chaque cas affiche sa raison. Les mots restent cliquables dans une grille de trois colonnes à partir de 380 points de contenu utile, deux colonnes entre 194 et 379, puis une sous 194. Les plages affichent les secondes et 3 décimales à partir de 380 points de contenu utile, 2 en dessous; si les bornes d’un intervalle court s’arrondissent à la même valeur, la précision augmente jusqu’à 6 décimales. Les infobulles gardent les valeurs exactes à la microseconde. Les groupes restent sélectionnables avec leur compte de mots.

L’action devient **+ Passage** en plus ASCII. Elle conserve le même comportement de création au curseur courant avec une durée visée de quatre secondes.

## Contrat de comportement

- Cliquer un passage le sélectionne, place le curseur à son début et sélectionne son premier clip lié, comme aujourd’hui.
- Cliquer un mot sélectionne son passage et son mot, place le curseur au début du mot et sélectionne le premier clip lié.
- Cliquer un groupe sélectionne le groupe et place le curseur au premier mot du groupe.
- La sélection d’un passage, d’un mot ou d’un groupe choisit son premier clip lié existant; sans clip lié valide, elle efface la sélection de clip précédente plutôt que d’afficher un clip sans rapport.
- À la fin d’un montage de durée positive, `+ Passage` est désactivé et demande de replacer le curseur avant la fin; il ne crée pas un passage hors durée.
- La sélection, la provenance du timing, l’état de revue, les diagnostics et l’édition du script restent accessibles.
- À 240 points, les onglets s’enroulent sur deux rangées; à 190, sur trois. Aucune action n’est retirée.
- Les détails diagnostiques d’un passage sélectionné restent dans la section Revue de l’Inspecteur; la carte n’en duplique pas la liste.

La spécification de traduction vers egui se trouve dans [implementation-spec.md](implementation-spec.md).

## État de vérification

La revue a trouvé trois écarts et les a corrigés : l’éditeur de texte long repoussait les passages; le champ ne remplissait pas la largeur de son panneau; le panneau empilé recevait la hauteur globale au lieu de sa hauteur allouée. L’éditeur et la liste ont maintenant des zones de défilement distinctes, le champ reçoit la largeur mesurée depuis son panneau parent, et le mode empilé transmet `script_height`. Les plages de passage affichent leur unité en secondes. Le générateur consigne le scénario et le clip sélectionné; il limite les largeurs de stress à la fixture Script source en vue large 1920 × 1028, car la disposition empilée ignore ce réglage.

Le build isolé `gui-diagnostics` a réussi avec `node native/track-content-desktop/packaging/Build-AgentUpdate.mjs --diagnostics`. Bundle : `a9596fc6d9633c72988fea939b3820dc7dc607fec73618cbfc58dd687a71ea8c`; SHA-256 de l’exécutable : `68a7ffcc6e05880e8f745d047803ca809422b4aa82ee1f8d1071c4de916a9ac7`. La compilation a émis quatre avertissements sans rapport avec le panneau (`editing_studio/mod.rs`, `video_insert_start`, `sites/flow_browser/embed.rs` et `storage.rs`). Le pointeur local `latest.json` a été actualisé par le constructeur; le raccourci et l’application déjà ouverte n’ont pas été activés ni redémarrés.

Captures synthétiques du build, inspectées et liées à leurs manifestes : [vue large — 1920 × 1028](post-build/audit4-wide-1920x1028/editing-studio-text-audio.png), [fenêtre minimale — 980 × 680](post-build/audit4-default-980x680/editing-studio-text-audio-compact.png), [état vide](post-build/audit4-empty-980x680/editing-studio-text-audio-compact.png), [curseur à la fin du montage](post-build/audit4-endpoint-980x680/editing-studio-text-audio-compact.png), [statuts mixtes et passage sans mots minutés](post-build/audit4-states-wide/editing-studio-text-audio.png), [intervalle d’une milliseconde à largeur locale forcée de 240 points](post-build/audit4-tiny-240-stress/editing-studio-text-audio.png), [texte long à largeur locale forcée de 190 points dans la surface large](post-build/audit4-stress-190-wide/editing-studio-text-audio.png) et [texte long dans la disposition compacte réelle](post-build/audit4-stress-compact-980x680/editing-studio-text-audio-compact.png). À 980 × 680, l’éditeur pleine largeur et le bouton restent visibles; la carte entière apparaît dans l’état par défaut, tandis que le stress long laisse son début dans le viewport. Les largeurs forcées de 240 et 190 points sont des contraintes de stress dans une fenêtre plus large; elles ne représentent pas des tailles de fenêtre prises en charge.

Les huit manifestes portent le SHA-256 du binaire, le scénario réellement demandé et `fixtureRevisionUnchanged: true`. Les profils et projets sont synthétiques. Aucun test automatisé, paquet Release ni essai interactif des clics, du clavier ou du routage de la molette n’a été réalisé; les captures valident le rendu, pas ces gestes. L’état live consulté après le build garde le projet **Expérience avec une bouteille Mirinda**, la vue **Montage vidéo** et `timeline.dirty: false`.
