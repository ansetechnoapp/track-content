# Studio de montage — proposition d’éditeur

**État au 13 octobre 2026 : structure visuelle intégrée, fonctions de montage proposées.** Les colonnes, onglets, lecteur, panneau de commentaires et timeline du mockup sont visibles dans le Studio natif. Cela ne crée pas un modèle de composition ou de clips : Compositions et Assets montrent un état vide, et la timeline représente le rendu sélectionné comme un segment en lecture seule. Les commandes de montage, d’import et d’export restent désactivées.

## 1. Périmètre et preuves

Écran visé : destination native `Screen::EditingStudio`, accessible par **Studio de montage**. La proposition s’appuie sur le shell natif et le registre canonique des projets.

Sources vérifiées dans le code actuel :

- `native/track-content-desktop/src/app/editing_studio_ui.rs` : sélection du projet, colonne Rendus/versions, lecteur et commandes, timeline de revue, panneau de commentaires, dialogues d’import, d’informations et d’historique.
- `native/track-content-desktop/src/editing_studio/workspace.rs` et `store.rs` : état et persistance des projets sélectionnés, rendus, versions, repères d’images, brouillons de commentaires, preuves PNG et corrections.
- `native/track-content-desktop/src/app/shell_ui.rs` et `layout.rs` : shell partagé et disposition propre au Studio.

Captures actuelles comparées à ce code :

- `design/native-desktop-mockups/studio-de-montage-2026-10-11/bottom-panel-overlap-2026-10-12/post-build-captures/studio-home-panel-1280x820-final-r4/editing-studio-home-panel.png` : état vide, fixture de projet synthétique, zéro rendu et commentaire, dock Accueil ouvert en bas. Les libellés et les contrôles visibles concordent avec les branches d’état vide du code.
- `design/native-desktop-mockups/studio-de-montage-2026-10-11/post-build-captures-2026-10-12/studio-review-1280x820-final-r5/editing-studio.png` : rendu et commentaire de fixture. Les contrôles concordent avec les fonctions du lecteur, le repérage de commentaires et la liste de versions.
- `work/studio-editor-2026-10-13-09/editing-studio.png` : intégration du shell visuel en build `gui-diagnostics`, fenêtre 1600 × 1000. Le profil et le rendu sont synthétiques; la capture montre la disposition, les onglets, les commandes de lecture, les commentaires et les pistes de la timeline. Le rendu coloré provient du média de démonstration généré pour le diagnostic, pas du projet utilisateur.

Les deux captures viennent du build `gui-diagnostics`. Le snapshot egui n’inclut pas les pixels de l’enfant WebView2 : le cadre lecteur noir qualifie uniquement la disposition egui. La lecture vidéo et audio, les gestes en fenêtre interactive et le paquet distribué ne sont pas observés dans ces captures. Le screenshot vide fourni par l’utilisateur concorde sur l’organisation générale, mais son build d’origine n’est pas identifié.

## 2. Comparaison avec les références utilisateur

Les captures HyperFrames fournies montrent une bibliothèque à onglets, un aperçu central, un inspecteur latéral et une timeline séparée avec plusieurs lignes de scène/clips. Le Studio actuel présente plutôt un rendu déjà produit, des outils futurs désactivés et une seule règle de temps avec tête de lecture et marqueurs de remarques.

Les décisions de présentation proposées reprennent la grammaire utile des références :

- **Gauche — navigateur du projet :** onglets **Compositions**, **Assets**, **Rendus** et recherche; le contexte est contenu dans le panneau et ne forme pas une colonne d’actions permanente.
- **Centre — lecteur programme :** aperçu 16:9, timecode, lecture/pause, image précédente/suivante, début/fin, ±1 seconde, entrée de temps, volume, son, ajustement et zoom. Un plein écran et un choix de qualité d’aperçu sont des contrôles proposés; le lecteur actuel ne les expose pas.
- **Droite — commentaires :** filtres d’état existants, cases de sélection groupée, ancrage cliquable, preuve image exacte, commentaire, modification, historique, retrait et demande groupée.
- **Bas — timeline :** règle, tête de lecture, marqueurs liés aux commentaires, plusieurs pistes vidéo/audio, clips et formes d’onde synthétiques; barre compacte d’outils d’édition.

Le shell natif français et l’accent vert existant sont conservés. Le lecteur et la timeline utilisent des surfaces graphite dédiées, avec textes lisibles et bordures discrètes. L’objectif est de transformer les commandes futures en panneaux cohérents; il ne s’agit pas de reprendre le code ou la marque HyperFrames.

## 3. Correspondance fonctionnelle

### Comportements actuels à conserver

- **Projet actif** continue de lire le registre canonique existant; le Studio ne crée pas un second catalogue de projets.
- L’onglet **Rendus** conserve **Ajouter un rendu…**, **Actualiser**, **Masquer les rendus**, les versions, **Ouvrir**, **Enregistrer une copie…** et **Voir les informations**.
- Le lecteur garde la lecture/pause, **Début**, **Fin**, image précédente/suivante, −/+ 1 seconde, timecode et numéro d’image, saisie de temps et **Aller**, réglage du volume, **Son**, **Adapter au cadre** et **100 %**. Les raccourcis documentés restent liés aux mêmes actions.
- Le panneau conserve **Tous**, **À corriger**, **En cours**, **À vérifier** et **Résolus**. Cliquer sur le timecode/image ou la vignette sélectionne le commentaire et place le lecteur à son ancrage. Le composeur conserve la preuve PNG exacte, **Utiliser l’image courante**, la sauvegarde automatique du brouillon, **Enregistrer le commentaire** (Ctrl+Entrée) et **Annuler le commentaire**.
- Chaque remarque conserve sa case de sélection groupée, **Modifier**, **Historique** et **Retirer**. Les actions conditionnelles (**Voir la correction**, **Valider la correction**, **Rouvrir**) et le mode de revue d’une correction restent propres à leur état. Le panneau conserve aussi la demande groupée.
- Les états vide, chargement, erreur, version à vérifier et correction rouverte restent visibles. Les dialogues et les protections du stockage existant ne sont pas remplacés par des contrôles décoratifs.

### Capacités visuellement intégrées et comportements proposés

La présentation est maintenant intégrée; les comportements suivants restent des propositions non exécutables :

- Une liste persistante de **Compositions** représentant des séquences du projet; l’onglet montre pour l’instant un état vide.
- Un panneau **Assets** avec import, recherche et filtres par type de média; l’onglet ne possède pas encore de modèle de médias.
- Une timeline modifiable avec sélection, lame/coupe, aimantation, liaison, pistes V2/V1/A1/A2, visibilité/verrouillage/solo-muet, déplacement de clips, formes d’onde audio et actions Annuler/Rétablir. La structure affiche les lignes de pistes et le rendu sélectionné comme un clip unique en lecture seule.
- Un aperçu programme composite et **Exporter la timeline**.
- Le plein écran et le choix de qualité 1080p du lecteur. L’action visible **Voir l’image** dans la maquette est un nouveau raccourci vers une navigation déjà disponible via la vignette ou le repère cliquable.
- Le panneau de commentaires persistant à droite et des marqueurs dans la timeline.

Les compteurs, noms de fichiers, séquences, clips, niveaux, durée, résolution, marqueurs, statuts et remarques des maquettes sont synthétiques. Les contrôles d’édition visibles dans l’application restent désactivés et ne modifient pas de médias.

## 4. Détail par état de maquette

### 1600 × 1000 — Compositions

- Shell existant à deux bandes en haut, navigation **Studio de montage** sélectionnée.
- Le bandeau de projet montre **La discipline bat la motivation**, nom fourni par la capture utilisateur; la présence du label **MAQUETTE · DONNÉES SYNTHÉTIQUES** empêche d’interpréter les séquences et médias comme réels.
- Bibliothèque à gauche, lecteur 16:9 au centre, commentaires à droite avec une largeur de référence de 508 points.
- Timeline pleine largeur en bas. Le curseur est placé à `00:18.400`; le repère jaune est lié au commentaire sur l’image 553. La séquence illustrée dure `00:58.000` à 30 i/s.
- Le badge **Éditeur proposé** distingue l’état de conception d’un statut de sauvegarde réel.

### 1600 × 1000 — Assets

- Même shell, lecteur, commentaires et timeline que l’état Compositions.
- **Assets** est sélectionné; la recherche, les types et les cinq noms de fichiers sont des données de démonstration.
- **Importer des médias** est une action proposée; aucun média n’a été copié ni lié par la maquette.

### 1600 × 1000 — Rendus

- Le même panneau gauche expose l’aperçu du comportement actuel : ajout, actualisation, masquage, ouverture, copie et informations.
- Le rendu et la version montrés sont synthétiques; ils ne sont pas importés dans SQLite ni dans le registre.

### 980 × 680 — Compact

- Le navigateur devient un tiroir **Bibliothèque**; le panneau des commentaires reste ouvert à 320 points, la largeur minimale documentée du Studio.
- Le lecteur garde son image 16:9 à l’intérieur d’un cadre letterbox et conserve timecode, navigation, entrée de temps et action de commentaire.
- La timeline montre les pistes V1/A1 et les commandes prioritaires. Les pistes détaillées restent dans la zone défilable plutôt que de pousser le lecteur hors écran.
- La maquette compacte montre un commentaire épinglé et un brouillon ouvert; le panneau doit rester défilable pour atteindre les autres remarques et commandes conditionnelles.

## 5. Éléments laissés hors de cette proposition

Les boutons réservés actuels pour titres, sous-titres, transitions, effets, transformations, masques, couleur, étalonnage, animation, comparaison et encodage restent des **fonctions à prévoir**. Leurs interactions ne sont pas inventées ici. Une future revue devra décider si ces fonctions appartiennent à l’inspecteur, à des panneaux contextuels ou à d’autres outils avant de dessiner leurs états.

## 6. Décisions nécessaires avant le code d’édition

Le code actuel ne contient ni entité Composition, ni catalogue d’Assets de projet, ni Clip/Track, ni historique d’édition. Il faut choisir avant l’implémentation :

1. **Composition :** séquence vidéo NLE libre ou assemblage de compositions/scènes de production existantes?
2. **Médias :** formats pris en charge, copie ou référence des sources, reliaison après déplacement, vérification d’intégrité et autorité de stockage.
3. **Montage :** précision temporelle, comportement des coupes et trims, insertion/ripple, aimantation, groupes et ordre vidéo/audio.
4. **Révision :** les commentaires restent-ils attachés à une version MP4 figée, ou un commentaire sur la timeline doit-il suivre les changements d’un clip?
5. **Annuler/rétablir :** portée de l’historique, sauvegarde durable des séquences et synchronisation avec les plans/rendus agents.
6. **Aperçu et export :** manière de prévisualiser et rendre une composition à partir de médias sources, budgets de ressources, codecs et statut de sortie. Le lecteur actuel ouvre un MP4 présenté; il ne produit pas un aperçu composite de plusieurs pistes.

Ces décisions déterminent un modèle et un moteur nouveaux. Les respecter dans le code signifie garder le registre canonique des projets, ne pas modifier les sources, conserver les protections d’intégrité et suivre la stratégie de composition vidéo actuelle du dépôt. La maquette n’est pas une promesse de glisser-déposer, de montage non destructif ou d’export fonctionnel.

## 7. Mouvement et états

- Le changement d’onglet Compositions/Assets/Rendus peut utiliser un fondu très bref de 120–160 ms (ease-out), uniquement pour signifier le remplacement du contenu du navigateur.
- La tête de lecture suit le temps de média réellement décodé; aucune interpolation décorative ne doit fausser son timecode.
- La sélection d’un clip, d’une remarque ou d’une piste change son contour/couleur sans retarder les commandes. Le glisser de clip, l’aimantation et l’autoscroll restent des comportements à définir dans le modèle de timeline.
- Aucun réglage de mouvement réduit n’est affirmé comme existant.

## 8. Revue des images de proposition

L’audit a relevé et corrigé une confusion dans la première passe : **Voir l’image** n’est pas un bouton actuel. C’est un raccourci visuel proposé pour une action déjà possible en cliquant la vignette ou le repère temps/image. Les maquettes affichent maintenant la case de sélection groupée, la preuve exacte, **Utiliser l’image courante**, l’annulation, les actions d’état « À vérifier » et le brouillon ouvert. Le réglage **1080p** et le plein écran sont identifiés comme propositions; aucun d’eux n’est présenté comme un contrôle courant. Le message d’état vide du panneau Commentaires a aussi été corrigé en lui donnant un retour à la ligne explicite, car la capture de référence le coupait au bord droit.

Après correction, les quatre PNG déterministes ont été revus face au code et aux captures actuelles. Les contrôles de navigation et de saisie de temps sont distingués des nouveautés. L’état Rendus garde les libellés actuels **Ajouter un rendu…**, **Actualiser**, **Masquer les rendus**, **Ouvrir**, **Enregistrer une copie…** et **Voir les informations**. Les ajouts propres au nouvel éditeur sont encadrés par le bandeau de maquette synthétique ou qualifiés de proposés.

`cargo check --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` passe sous le verrou Cargo partagé du dépôt. Il reste trois avertissements `unused variable` dans `terminal.rs`; aucune suite de tests n’a été lancée.

La revue des captures build ne qualifie pas l’image décodée WebView2. La revue de la maquette ne qualifie aucune interaction réelle, aucun import, aucune édition et aucun export.
